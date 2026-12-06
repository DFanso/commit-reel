use std::path::Path;
use std::process::Command;

use resvg::tiny_skia::Pixmap;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_commit-reel"))
}

fn fixture() -> String {
    format!("{}/fixtures/sample.json", env!("CARGO_MANIFEST_DIR"))
}

fn have(tool: &str) -> bool {
    Command::new(tool)
        .arg("-version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[test]
fn still_from_fixture() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.png");
    let o = bin()
        .args(["--data", &fixture(), "--still"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let pm = Pixmap::load_png(&out).unwrap();
    assert_eq!((pm.width(), pm.height()), (1080, 1920));
}

#[test]
fn video_from_fixture() {
    if !have("ffmpeg") || !have("ffprobe") {
        eprintln!("skipping: ffmpeg/ffprobe not on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.mp4");
    let o = bin()
        .args(["--data", &fixture(), "--music", "off", "--fps", "5", "-o"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(Path::new(&out).exists());
    let p = Command::new("ffprobe")
        .args([
            "-v", "error", "-select_streams", "v:0", "-show_entries",
            "stream=width,height:format=duration", "-of", "default=nw=1",
        ])
        .arg(&out)
        .output()
        .unwrap();
    let s = String::from_utf8_lossy(&p.stdout);
    let get = |k: &str| -> f32 {
        s.lines()
            .find_map(|l| l.strip_prefix(&format!("{k}=")))
            .unwrap_or_else(|| panic!("no {k} in {s}"))
            .parse()
            .unwrap()
    };
    assert_eq!(get("width") as u32, 1080);
    assert_eq!(get("height") as u32, 1920);
    assert!((get("duration") - 73.9).abs() < 0.5, "{s}");
}

/// Run the binary in an empty cwd with no token and nothing on PATH (no `gh`, no ffmpeg),
/// so any attempt to reach GitHub fails with a token error instead of touching the network.
fn run_offline(args: &[&str]) -> (bool, String) {
    let cwd = tempfile::tempdir().unwrap();
    let path = tempfile::tempdir().unwrap();
    let o = bin()
        .args(args)
        .current_dir(cwd.path())
        .env("PATH", path.path())
        .env_remove("GITHUB_TOKEN")
        .output()
        .unwrap();
    (o.status.success(), String::from_utf8_lossy(&o.stderr).into_owned())
}

#[test]
fn missing_music_fails_before_fetch() {
    let (ok, err) = run_offline(&["--user", "x", "--music", "lofi"]);
    assert!(!ok);
    assert!(err.contains("music preset 'lofi' not found") && err.contains("--music <path>"), "{err}");
    assert!(!err.to_lowercase().contains("token"), "{err}");
}

#[test]
fn missing_ffmpeg_fails_before_fetch() {
    let (ok, err) = run_offline(&["--user", "x", "--music", "off"]);
    assert!(!ok);
    assert!(err.contains("ffmpeg not found on PATH"), "{err}");
    assert!(!err.to_lowercase().contains("token"), "{err}");
}

#[test]
fn progress_and_poster_with_video() {
    if !have("ffmpeg") { return; }
    let dir = tempfile::tempdir().unwrap();
    let (mp4, png) = (dir.path().join("o.mp4"), dir.path().join("p.png"));
    let o = bin().args(["--data", &fixture(), "--music", "off", "--fps", "5", "--progress", "--poster"])
        .arg(&png).arg("-o").arg(&mp4).output().unwrap();
    assert!(o.status.success());
    let err = String::from_utf8_lossy(&o.stderr);
    let lines: Vec<&str> = err.lines().collect();
    let poster_at = lines.iter().position(|l| *l == "poster ready").unwrap();
    let first_prog = lines.iter().position(|l| l.starts_with("progress ")).unwrap();
    assert!(poster_at < first_prog);
    assert_eq!(*lines.iter().rev().find(|l| l.starts_with("progress ")).unwrap(), "progress 370/370"); // ceil(96.1 / 1.3 * 5)
    assert_eq!(Pixmap::load_png(&png).unwrap().width(), 1080);
    assert!(mp4.exists());
}
