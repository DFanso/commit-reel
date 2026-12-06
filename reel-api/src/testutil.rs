//! Test helpers, compiled for unit tests and under the `testutil` feature
//! (enabled for integration tests via a self dev-dependency).
use std::{sync::Arc, time::Duration};

use crate::{
    AppState,
    jobs::Jobs,
    worker::Cooldown,
    config::Config,
    limit::RateLimiter,
    turnstile::{FakeVerifier, Verifier},
};

pub fn test_config() -> Config {
    Config {
        bind: "127.0.0.1:0".parse().unwrap(),
        data_dir: std::env::temp_dir(),
        render_cmd: vec!["commit-reel".into()],
        github_token: "dummy-gh-token-xyz".into(),
        turnstile_secret: "dummy-turnstile-secret-xyz".into(),
        turnstile_verify_url: "http://127.0.0.1:1/siteverify".into(),
        turnstile_hostname: "dfanso.github.io".into(),
        allowed_origins: vec!["https://dfanso.github.io".into()],
        render_timeout: Duration::from_secs(180),
        max_queue: 20,
        renders_per_hour: 3,
        ttl: Duration::from_secs(24 * 3600),
        data_cap_bytes: 20_000_000_000,
        app_dir: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".."),
        extra_env: Vec::new(),
        d1: None,
    }
}

/// `RENDER_CMD` for the fake CLI in `tests/fake-render.sh`. Outside Unix a script can't
/// be run directly, so it goes through `bash` (Git Bash on Windows).
pub fn fake_render_cmd() -> Vec<String> {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake-render.sh");
    if cfg!(unix) { vec![script.into()] } else { vec!["bash".into(), script.into()] }
}

pub fn test_state() -> AppState {
    test_state_with(Arc::new(FakeVerifier(true)), test_config())
}

pub fn test_state_with(verifier: Arc<dyn Verifier>, config: Config) -> AppState {
    AppState {
        jobs: Arc::new(Jobs::new(config.data_dir.clone(), config.max_queue)),
        limiter: Arc::new(RateLimiter::new(config.renders_per_hour)),
        config: Arc::new(config),
        verifier,
        cooldown: Arc::new(Cooldown::default()),
        joblog: Arc::new(crate::joblog::JobLog::disabled()),
    }
}
