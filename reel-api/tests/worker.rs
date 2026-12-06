use std::{path::PathBuf, sync::Arc, time::{Duration, Instant}};

use reel_api::{
    AppState,
    jobs::{Status, Submit},
    testutil::{fake_render_cmd, test_config, test_state_with},
    turnstile::FakeVerifier,
};

fn setup(mode: &str, marker: &str) -> (AppState, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut c = test_config();
    c.data_dir = dir.path().to_path_buf();
    c.render_cmd = fake_render_cmd();
    c.render_timeout = Duration::from_secs(2);
    c.extra_env = vec![("FAKE_MODE".into(), mode.into()), ("FAKE_MARKER".into(), marker.into())];
    let state = test_state_with(Arc::new(FakeVerifier(true)), c);
    tokio::spawn(reel_api::worker::run_worker(state.clone()));
    (state, dir)
}

fn submit(state: &AppState, login: &str) -> String {
    match state.jobs.submit(login, 2025, "chill", Instant::now()) {
        Submit::New(v) => v.id,
        o => panic!("unexpected {o:?}"),
    }
}

async fn wait_done(state: &AppState, id: &str, secs: u64) -> reel_api::jobs::JobView {
    let deadline = Instant::now() + Duration::from_secs(secs);
    loop {
        let v = state.jobs.get(id).unwrap();
        if matches!(v.status, Status::Done | Status::Failed) {
            return v;
        }
        assert!(Instant::now() < deadline, "timed out waiting for job");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn ok_job_finishes_with_progress_and_poster() {
    let (state, _d) = setup("ok", "m");
    let id = submit(&state, "alice");
    let v = wait_done(&state, &id, 10).await;
    assert_eq!(v.status, Status::Done);
    assert_eq!(v.progress, 1.0);
    assert!(v.poster_ready);
    let dir: PathBuf = state.jobs.dir(&id).unwrap();
    assert!(dir.join("video.mp4").exists());
}

#[tokio::test]
async fn notfound_maps_to_generic_error() {
    let (state, _d) = setup("notfound", "m");
    let id = submit(&state, "ghost");
    let v = wait_done(&state, &id, 10).await;
    assert_eq!(v.status, Status::Failed);
    assert_eq!(v.error, Some("user not found"));
    assert!(!state.jobs.dir(&id).unwrap().exists(), "job dir removed");
}

#[tokio::test]
async fn active_cooldown_fails_job_without_spawning() {
    let (state, _d) = setup("ok", "m");
    state.cooldown.set_until(Instant::now() + Duration::from_secs(60));
    let id = submit(&state, "carol");
    let v = wait_done(&state, &id, 10).await;
    assert_eq!(v.status, Status::Failed);
    assert_eq!(v.error, Some("busy, try again in a few minutes"));
    assert!(!state.jobs.dir(&id).unwrap().exists(), "renderer never invoked");
}

#[tokio::test]
async fn ratelimit_sets_cooldown() {
    let (state, _d) = setup("ratelimit", "m");
    let id = submit(&state, "bob");
    let v = wait_done(&state, &id, 10).await;
    assert_eq!(v.error, Some("busy, try again in a few minutes"));
    assert!(state.cooldown.active(Instant::now()));
}

#[cfg(unix)]
fn pgrep(marker: &str) -> bool {
    std::process::Command::new("pgrep").args(["-f", marker]).output().unwrap().status.success()
}

// pgrep and process groups are Unix-only.
#[cfg(unix)]
#[tokio::test]
async fn timeout_kills_and_cleans() {
    let marker = format!("reelmark{:032x}", rand::random::<u128>());
    let (state, _d) = setup("hang", &marker);
    let id = submit(&state, "slow");
    let dir = state.jobs.dir(&id).unwrap();
    // Positive control: the marker process exists while the job hangs (before the 2s timeout).
    let t = Instant::now();
    while !pgrep(&marker) {
        assert!(t.elapsed() < Duration::from_millis(1500), "marker process never appeared");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(state.jobs.get(&id).unwrap().status, Status::Rendering);
    let v = wait_done(&state, &id, 5).await;
    assert_eq!(v.status, Status::Failed);
    assert_eq!(v.error, Some("render failed"));
    assert!(!dir.exists());
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!pgrep(&marker), "grandchild survived group kill");
}

#[cfg(unix)]
#[tokio::test]
async fn job_after_timeout_completes() {
    let marker = format!("reelmark{:032x}", rand::random::<u128>());
    let (state, _d) = setup("hang", &marker);
    let a = submit(&state, "slow");
    let b = submit(&state, "fast");
    assert_eq!(wait_done(&state, &a, 5).await.status, Status::Failed);
    assert_eq!(wait_done(&state, &b, 10).await.status, Status::Done);
    assert!(!pgrep(&marker));
}
