use anyhow::{Context, Result, anyhow, bail};
use rayon::prelude::*;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::stats::Stats;
use crate::timeline;

use resvg::{tiny_skia, usvg};

fn parse(svg: &str) -> Result<usvg::Tree> {
    let opt = usvg::Options {
        fontdb: crate::fonts::db().clone(),
        ..Default::default()
    };
    usvg::Tree::from_str(svg, &opt).context("parsing svg")
}

/// Rasterise an SVG string to a pixmap using the bundled fonts.
pub fn rasterize(svg: &str) -> Result<tiny_skia::Pixmap> {
    let tree = parse(svg)?;
    let size = tree.size().to_int_size();
    let mut pm = tiny_skia::Pixmap::new(size.width(), size.height()).context("allocating pixmap")?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pm.as_mut());
    Ok(pm)
}

/// Draw an SVG string over an existing pixmap.
fn rasterize_onto(svg: &str, pm: &mut tiny_skia::Pixmap) -> Result<()> {
    let tree = parse(svg)?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pm.as_mut());
    Ok(())
}

/// Each slide's still backdrop, rendered once (`theme::backdrop`), indexed by slide.
fn backdrops() -> Result<Vec<tiny_skia::Pixmap>> {
    timeline::Slide::ALL
        .par_iter()
        .map(|s| rasterize(&crate::svg::doc(&(crate::theme::defs() + &crate::theme::backdrop(*s)))))
        .collect()
}

/// The video frame at reel time `t`: its slide's cached backdrop with the frame drawn over it.
fn video_frame(s: &Stats, t: f32, backs: &[tiny_skia::Pixmap]) -> Result<tiny_skia::Pixmap> {
    let (back, over) = crate::scene::overlay(s, t);
    let mut pm = backs[back as usize].clone();
    rasterize_onto(&over, &mut pm)?;
    Ok(pm)
}


#[derive(Debug, Clone, Copy, Default)]
pub struct Timings {
    pub fetch: Duration,
    pub render: Duration,
    pub encode: Duration,
}

const CHUNK: usize = 64;

/// Build an ffmpeg command, checking first that the binary can be run.
fn ffmpeg_cmd(bin: &str) -> Result<Command> {
    match Command::new(bin).arg("-version").output() {
        Ok(_) => Ok(Command::new(bin)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => bail!("ffmpeg not found on PATH"),
        Err(e) => Err(anyhow!(e).context("running ffmpeg")),
    }
}

/// Fail with "ffmpeg not found on PATH" unless ffmpeg can be run.
pub fn check_ffmpeg() -> Result<()> {
    ffmpeg_cmd("ffmpeg").map(|_| ())
}

pub fn frame_png(s: &Stats, t: f32, out: &Path) -> Result<()> {
    let pm = rasterize(&crate::scene::frame(s, t))?;
    pm.save_png(out).with_context(|| format!("writing {}", out.display()))
}

pub fn still(s: &Stats, out: &Path) -> Result<()> {
    let pm = rasterize(&crate::scene::frame(s, timeline::total() - 0.001))?;
    pm.save_png(out).with_context(|| format!("writing {}", out.display()))
}

pub fn video(s: &Stats, fps: u32, music: Option<&Path>, out: &Path) -> Result<Timings> {
    video_with_progress(s, fps, music, out, &mut |_, _| {})
}

/// Like `video`, calling `on_progress(done, total)` after each chunk of frames is written.
pub fn video_with_progress(
    s: &Stats,
    fps: u32,
    music: Option<&Path>,
    out: &Path,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Result<Timings> {
    let part = part_path(out);
    match video_to(s, fps, music, &part, on_progress) {
        Ok(t) => finish(&part, out).map(|_| t),
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

fn part_path(out: &Path) -> PathBuf {
    let mut p = out.as_os_str().to_owned();
    p.push(".part");
    PathBuf::from(p)
}

/// Relative paths get a `./` prefix so a name starting with `-` isn't read as an option.
fn ffmpeg_path(p: &Path) -> PathBuf {
    if p.is_relative() { Path::new(".").join(p) } else { p.to_path_buf() }
}

/// Move the finished `.part` file to `out`; if that fails, remove the `.part` file too.
fn finish(part: &Path, out: &Path) -> Result<()> {
    std::fs::rename(part, out).map_err(|e| {
        let _ = std::fs::remove_file(part);
        anyhow!(e).context(format!("renaming {} to {}", part.display(), out.display()))
    })
}

/// The error for a failed encode: exit status, the frame-write error if any, then the
/// tail of ffmpeg's log.
fn failure_message(status: impl std::fmt::Display, write_err: Option<&std::io::Error>, tail: &str) -> String {
    let write = write_err.map(|e| format!("; writing frames: {e}")).unwrap_or_default();
    format!("ffmpeg failed ({status}){write}:\n{tail}")
}

fn video_to(
    s: &Stats,
    fps: u32,
    music: Option<&Path>,
    part: &Path,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Result<Timings> {
    anyhow::ensure!(fps > 0, "--fps must be at least 1");
    let total = timeline::video_secs();
    let frames = (total * fps as f32).ceil() as usize;

    let mut cmd = ffmpeg_cmd("ffmpeg")?;
    cmd.args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", "1080x1920", "-r"])
        .arg(fps.to_string())
        .args(["-i", "-"]);
    if let Some(m) = music {
        // map explicitly: a music file with a video stream must not become the output video
        cmd.args(["-stream_loop", "-1", "-i"])
            .arg(ffmpeg_path(m))
            .args(["-map", "0:v:0", "-map", "1:a:0"])
            .arg("-af")
            .arg(format!("afade=t=out:st={}:d=2", total - 2.0))
            .args(["-c:a", "aac", "-b:a", "192k", "-shortest"]);
    } else {
        cmd.args(["-map", "0:v:0"]);
    }
    cmd.args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p", "-movflags", "+faststart", "-f", "mp4"])
        .arg(ffmpeg_path(part))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().context("spawning ffmpeg")?;
    let mut stdin = child.stdin.take().context("ffmpeg stdin")?;
    let mut stderr = child.stderr.take().context("ffmpeg stderr")?;
    let err_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf);
        String::from_utf8_lossy(&buf).into_owned()
    });

    let mut timings = Timings::default();
    let t0 = Instant::now();
    let backs = match backdrops() {
        Ok(b) => b,
        Err(e) => {
            drop(stdin);
            let _ = child.kill();
            let _ = child.wait();
            let _ = err_thread.join();
            return Err(e);
        }
    };
    timings.render += t0.elapsed();
    let mut write_err = None;
    let mut start = 0;
    while start < frames && write_err.is_none() {
        let end = (start + CHUNK).min(frames);
        let t0 = Instant::now();
        let pixmaps: Result<Vec<_>> = (start..end)
            .into_par_iter()
            .map(|i| video_frame(s, timeline::at_video(i as f32 / fps as f32), &backs))
            .collect();
        timings.render += t0.elapsed();
        let pixmaps = match pixmaps {
            Ok(p) => p,
            Err(e) => {
                drop(stdin);
                let _ = child.kill();
                let _ = child.wait();
                let _ = err_thread.join();
                return Err(e);
            }
        };
        let t1 = Instant::now();
        for pm in &pixmaps {
            if let Err(e) = stdin.write_all(pm.data()) {
                write_err = Some(e);
                break;
            }
        }
        timings.encode += t1.elapsed();
        if write_err.is_none() {
            on_progress(end, frames);
        }
        start = end;
    }
    drop(stdin);
    let t2 = Instant::now();
    let status = child.wait().context("waiting for ffmpeg")?;
    timings.encode += t2.elapsed();
    let log = err_thread.join().unwrap_or_default();
    if !status.success() || write_err.is_some() {
        let tail: Vec<&str> = log.lines().rev().take(15).collect();
        let tail = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
        bail!(failure_message(status, write_err.as_ref(), &tail));
    }
    Ok(timings)
}
#[cfg(test)]
mod tests {
    use super::*;

    fn dark(stretch: u32) -> usize {
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='1080' height='1920' viewBox='0 0 1080 1920'><rect width='1080' height='1920' fill='white'/><text x='20' y='300' font-family='Archivo' font-weight='800' font-size='120' font-stretch='{stretch}%' font-variation-settings=\"'wdth' {stretch}, 'wght' 800\" fill='black'>WWWW</text></svg>"
        );
        let pm = rasterize(&svg).unwrap();
        pm.pixels().iter().filter(|p| p.red() < 128).count()
    }

    #[test]
    fn ffmpeg_missing_message() {
        let e = ffmpeg_cmd("definitely-not-ffmpeg").unwrap_err().to_string();
        assert!(e.contains("ffmpeg not found on PATH"), "{e}");
    }

    #[test]
    fn failed_rename_removes_part() {
        let d = tempfile::tempdir().unwrap();
        let part = d.path().join("out.mp4.part");
        std::fs::write(&part, b"x").unwrap();
        // the destination is a non-empty directory, so the rename fails
        let out = d.path().join("out.mp4");
        std::fs::create_dir(&out).unwrap();
        std::fs::write(out.join("keep"), b"x").unwrap();
        let e = finish(&part, &out).unwrap_err().to_string();
        assert!(e.contains("renaming"), "{e}");
        assert!(!part.exists(), ".part left behind");
    }

    #[test]
    fn part_path_appends_and_dash_is_safe() {
        assert_eq!(part_path(Path::new("a/b.mp4")), PathBuf::from("a/b.mp4.part"));
        assert_eq!(ffmpeg_path(Path::new("-x.mp4")), PathBuf::from("./-x.mp4"));
        assert_eq!(ffmpeg_path(Path::new("/tmp/-x.mp4")), PathBuf::from("/tmp/-x.mp4"));
    }

    #[test]
    fn rename_moves_part() {
        let d = tempfile::tempdir().unwrap();
        let part = d.path().join("out.mp4.part");
        std::fs::write(&part, b"x").unwrap();
        let out = d.path().join("out.mp4");
        finish(&part, &out).unwrap();
        assert!(out.is_file() && !part.exists());
    }

    #[test]
    fn failure_message_includes_write_error() {
        let e = std::io::Error::new(std::io::ErrorKind::BrokenPipe, "Broken pipe");
        let m = failure_message("exit status: 1", Some(&e), "a\nb");
        assert!(m.contains("ffmpeg failed (exit status: 1)"), "{m}");
        assert!(m.contains("writing frames: Broken pipe"), "{m}");
        assert!(m.ends_with("a\nb"), "{m}");
        let m = failure_message("exit status: 1", None, "log");
        assert!(!m.contains("writing frames"), "{m}");
    }

    #[test]
    fn variable_axes_render() {
        let a = dark(125) as f64;
        let b = dark(100) as f64;
        assert!((a - b).abs() / b > 0.10, "125%={a} 100%={b}");
    }

    #[test]
    fn music_with_video_stream_is_ignored() {
        use std::process::Command;
        if Command::new("ffmpeg").arg("-version").output().is_err() {
            eprintln!("ffmpeg absent, skipping");
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let music = d.path().join("music.mp4");
        let ok = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=size=1200x2100:rate=2:duration=2", "-f", "lavfi", "-i", "sine=duration=2", "-c:v", "libx264", "-c:a", "aac", "-shortest"])
            .arg(&music)
            .status()
            .unwrap()
            .success();
        assert!(ok, "could not generate test music");
        let stats = crate::stats::Stats::load("fixtures/sample.json").unwrap();
        let out = d.path().join("out.mp4");
        video(&stats, 1, Some(&music), &out).unwrap();
        let probe = Command::new("ffprobe")
            .args(["-v", "error", "-select_streams", "v", "-show_entries", "stream=width,height", "-of", "csv=p=0"])
            .arg(&out)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&probe.stdout);
        assert_eq!(text.trim(), "1080,1920", "{text}");
    }
}
