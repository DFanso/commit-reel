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
    assert!((get("duration") - 96.1).abs() < 0.5, "{s}");
}
