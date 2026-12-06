pub mod config;
pub mod jobs;
pub mod limit;
pub mod turnstile;
pub mod validate;
#[cfg(any(test, feature = "testutil"))]
pub mod testutil;

use std::sync::Arc;

use axum::{Router, routing::get};

use config::Config;
use jobs::Jobs;
use limit::RateLimiter;
use turnstile::Verifier;

/// Shared application state; cheap to clone. Later tasks add more `Arc` fields.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub limiter: Arc<RateLimiter>,
    pub verifier: Arc<dyn Verifier>,
    pub jobs: Arc<Jobs>,
}

pub fn app(state: AppState) -> Router {
    Router::new().route("/api/health", get(|| async { "ok" })).with_state(state)
}
