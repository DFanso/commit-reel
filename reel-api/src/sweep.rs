//! Periodic cleanup: TTL expiry and data-dir size cap.
use std::{
    path::Path,
    time::{Duration, Instant},
};

use crate::AppState;

fn dir_size(p: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else { return 0 };
    rd.flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

pub fn sweep_once(state: &AppState, now: Instant) {
    for dir in state.jobs.expire(now, state.config.ttl) {
        let _ = std::fs::remove_dir_all(dir);
    }
    if dir_size(&state.config.data_dir) <= state.config.data_cap_bytes {
        return;
    }
    for (id, dir) in state.jobs.finished_oldest_first() {
        state.jobs.remove(&id);
        let _ = std::fs::remove_dir_all(dir);
        if dir_size(&state.config.data_dir) <= state.config.data_cap_bytes {
            break;
        }
    }
}

pub async fn run_sweeper(state: AppState) {
    let mut tick = tokio::time::interval(Duration::from_secs(600));
    loop {
        tick.tick().await;
        sweep_once(&state, Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{jobs::Submit, testutil::{test_config, test_state_with}, turnstile::FakeVerifier};
    use std::sync::Arc;

    fn finished(state: &AppState, login: &str) -> std::path::PathBuf {
        let Submit::New(v) = state.jobs.submit(login, 2025, "chill", Instant::now()) else { panic!() };
        let dir = state.jobs.dir(&v.id).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("video.mp4"), b"0123456789").unwrap();
        state.jobs.finish_ok(&v.id);
        dir
    }

    #[test]
    fn sweeper_removes_expired_and_enforces_cap() {
        let tmp = tempfile::tempdir().unwrap();
        let mut c = test_config();
        c.data_dir = tmp.path().to_path_buf();
        c.ttl = Duration::from_secs(0);
        c.data_cap_bytes = 1;
        let state = test_state_with(Arc::new(FakeVerifier(true)), c);
        let d1 = finished(&state, "aa");
        sweep_once(&state, Instant::now() + Duration::from_secs(1));
        assert!(!d1.exists());

        // Cap: with a long ttl, finished jobs are evicted oldest first; queued ones are kept.
        let mut c = test_config();
        c.data_dir = tmp.path().to_path_buf();
        c.data_cap_bytes = 15;
        let state = test_state_with(Arc::new(FakeVerifier(true)), c);
        let a = finished(&state, "aa");
        std::thread::sleep(Duration::from_millis(5));
        let b = finished(&state, "bb");
        let Submit::New(q) = state.jobs.submit("cc", 2025, "chill", Instant::now()) else { panic!() };
        let qdir = state.jobs.dir(&q.id).unwrap();
        std::fs::create_dir_all(&qdir).unwrap();
        std::fs::write(qdir.join("x"), vec![0u8; 100]).unwrap();
        sweep_once(&state, Instant::now());
        assert!(!a.exists());
        assert!(!b.exists());
        assert!(qdir.exists());
        assert!(state.jobs.get(&q.id).is_some());
    }
}
