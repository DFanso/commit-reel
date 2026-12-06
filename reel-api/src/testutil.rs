//! Test helpers, compiled for unit tests and under the `testutil` feature
//! (enabled for integration tests via a self dev-dependency).
use std::{sync::Arc, time::Duration};

use crate::{
    AppState,
    jobs::Jobs,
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
    }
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
    }
}
