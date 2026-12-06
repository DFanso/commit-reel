mod anim;
mod fonts;
mod github;
mod music;
mod render;
mod scene;
mod slides;
mod stats;
mod svg;
mod theme;
mod timeline;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use chrono::Datelike;
use clap::Parser;

use stats::Stats;

#[derive(Parser)]
#[command(version, about = "Render a GitHub year-in-code story as a 1080x1920 MP4")]
struct Cli {
    /// GitHub login
    #[arg(long)]
    user: Option<String>,
    /// Year to render (default: current year)
    #[arg(long)]
    year: Option<i32>,
    /// GitHub token (default: GITHUB_TOKEN, then `gh auth token`)
    #[arg(long)]
    token: Option<String>,
    /// Output video (default: {login}-{year}.mp4)
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// techno | acoustic | lofi | off | <path>
    #[arg(long, default_value = "techno")]
    music: String,
    /// Frames per second of the video
    #[arg(long, default_value_t = 30)]
    fps: u32,
    /// Write the final frame as a PNG instead of rendering the video
    #[arg(long)]
    still: Option<PathBuf>,
    /// Load stats from JSON instead of fetching from GitHub
    #[arg(long)]
    data: Option<PathBuf>,
    /// Save the stats JSON after loading
    #[arg(long)]
    dump_data: Option<PathBuf>,
    /// Debug: write the frame at this time (seconds) as a PNG to --still, else -o
    /// (else frame.png), instead of rendering the video
    #[arg(long, hide = true)]
    frame_at: Option<f32>,
    /// Also write the poster frame as a PNG (video mode only)
    #[arg(long)]
    poster: Option<PathBuf>,
    /// Print `poster ready` and `progress <done>/<total>` lines to stderr
    #[arg(long, hide = true)]
    progress: bool,
}

fn secs(d: Duration) -> String {
    format!("{:.1}s", d.as_secs_f32())
}

/// GitHub opened in 2008, so there is no activity before that.
const FIRST_YEAR: i32 = 2008;

fn check_year(year: i32, today: chrono::NaiveDate) -> Result<()> {
    if year < FIRST_YEAR {
        bail!("year {year} is before GitHub existed (pick {FIRST_YEAR} or later)");
    }
    if year > today.year() {
        bail!("year {year} hasn't happened yet");
    }
    Ok(())
}

/// Write one line to stderr and flush it right away.
fn report(line: std::fmt::Arguments) {
    use std::io::Write;
    let mut err = std::io::stderr().lock();
    let _ = writeln!(err, "{line}");
    let _ = err.flush();
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    if let Some(y) = cli.year {
        check_year(y, chrono::Local::now().date_naive())?;
    }
    // A video needs music and ffmpeg: check both before any network call, so a missing
    // preset or ffmpeg fails fast. `--still` and `--frame-at` need neither.
    let video = cli.still.is_none() && cli.frame_at.is_none();
    if video && cli.fps == 0 {
        bail!("--fps must be at least 1");
    }
    let music = if video {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_default();
        let cwd = std::env::current_dir().context("current dir")?;
        let music = music::resolve(&cli.music, &exe_dir, &cwd)?;
        render::check_ffmpeg()?;
        music
    } else {
        None
    };

    let mut fetch_time = Duration::ZERO;
    let stats = match &cli.data {
        Some(p) => Stats::load(p)?,
        None => {
            let Some(user) = &cli.user else {
                bail!("--user <login> is required unless --data is given");
            };
            let today = chrono::Local::now().date_naive();
            let year = cli.year.unwrap_or(today.year());
            let token = github::resolve_token(cli.token.clone())?;
            let t0 = Instant::now();
            let raw = github::fetch(user, year, &token, today)?;
            fetch_time = t0.elapsed();
            Stats::from_raw(&raw)
        }
    };
    if let Some(p) = &cli.dump_data {
        stats.save(p)?;
    }

    if let Some(secs) = cli.frame_at {
        let png = cli
            .still
            .clone()
            .or_else(|| cli.output.clone())
            .unwrap_or_else(|| PathBuf::from("frame.png"));
        render::frame_png(&stats, secs, &png)?;
        println!("wrote {}", png.display());
        return Ok(());
    }

    if let Some(png) = &cli.still {
        render::still(&stats, png)?;
        println!("wrote {}", png.display());
        return Ok(());
    }

    let out = cli
        .output
        .clone()
        .unwrap_or_else(|| PathBuf::from(format!("{}-{}.mp4", stats.login, stats.year)));
    if let Some(png) = &cli.poster {
        render::still(&stats, png)?;
        if cli.progress {
            report(format_args!("poster ready"));
        }
    }
    let mut t = if cli.progress {
        render::video_with_progress(&stats, cli.fps, music.as_deref(), &out, &mut |done, total| {
            report(format_args!("progress {done}/{total}"));
        })?
    } else {
        render::video(&stats, cli.fps, music.as_deref(), &out)?
    };
    t.fetch = fetch_time;
    println!(
        "fetch {} · render {} · encode {}",
        secs(t.fetch),
        secs(t.render),
        secs(t.encode)
    );
    println!("wrote {}", out.display());
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e:#}");
        let code = match e.downcast_ref::<github::FetchError>() {
            Some(github::FetchError::NotFound(_)) => 3,
            Some(github::FetchError::RateLimited { reset }) => {
                if let Some(r) = reset {
                    eprintln!("rate-limit-reset {r}");
                }
                4
            }
            None => 1,
        };
        std::process::exit(code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn out_of_range_years_are_rejected() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        assert!(check_year(2026, today).is_ok());
        assert!(check_year(2020, today).is_ok());
        let e = check_year(2027, today).unwrap_err().to_string();
        assert_eq!(e, "year 2027 hasn't happened yet");
        assert!(check_year(2008, today).is_ok());
        let e = check_year(2007, today).unwrap_err().to_string();
        assert_eq!(e, "year 2007 is before GitHub existed (pick 2008 or later)");
    }
}
