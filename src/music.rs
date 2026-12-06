use anyhow::{Result, bail};
use std::path::{Path, PathBuf};

fn preset_file(name: &str) -> Option<&'static str> {
    match name {
        "techno" => Some("techno-house.mp3"),
        "acoustic" => Some("acoustic-indie.mp3"),
        "lofi" => Some("chill-lofi.mp3"),
        _ => None,
    }
}

/// Resolve the `--music` argument: a preset name, `off`, or a file path.
pub fn resolve(arg: &str, exe_dir: &Path, cwd: &Path) -> Result<Option<PathBuf>> {
    if arg == "off" {
        return Ok(None);
    }
    if let Some(file) = preset_file(arg) {
        let rel = Path::new("assets/music").join(file);
        for base in [cwd, exe_dir] {
            let p = base.join(&rel);
            if p.is_file() {
                return Ok(Some(p));
            }
        }
        bail!(
            "music preset '{arg}' not found (looked for {} under {} and {}); pass --music <path> or --music off",
            rel.display(),
            cwd.display(),
            exe_dir.display()
        );
    }
    let p = PathBuf::from(arg);
    if !p.is_file() {
        bail!("music file '{arg}' does not exist; pass --music <path> or --music off");
    }
    Ok(Some(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_preset_errors_with_hint() {
        let d = tempfile::tempdir().unwrap();
        let e = resolve("lofi", d.path(), d.path()).unwrap_err().to_string();
        assert!(e.contains("--music <path>") && e.contains("off"), "{e}");
    }

    #[test]
    fn off_is_none() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(resolve("off", d.path(), d.path()).unwrap(), None);
    }

    #[test]
    fn path_passthrough() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("x.mp3");
        std::fs::write(&f, b"x").unwrap();
        let got = resolve(f.to_str().unwrap(), d.path(), d.path()).unwrap();
        assert_eq!(got, Some(f));
    }

    #[test]
    fn preset_found_under_cwd() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("assets/music")).unwrap();
        let f = d.path().join("assets/music/chill-lofi.mp3");
        std::fs::write(&f, b"x").unwrap();
        let other = tempfile::tempdir().unwrap();
        assert_eq!(resolve("lofi", other.path(), d.path()).unwrap(), Some(f));
    }
}
