pub mod config;
pub mod joblog;
pub mod jobs;
pub mod limit;
pub mod turnstile;
pub mod routes;
pub mod sweep;
pub mod validate;
pub mod worker;
#[cfg(any(test, feature = "testutil"))]
pub mod testutil;

use std::sync::Arc;

use axum::{
    Router,
    http::{HeaderValue, Method, header},
    routing::{get, post},
};
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    limit::RequestBodyLimitLayer,
};

use config::Config;
use jobs::Jobs;
use limit::RateLimiter;
use turnstile::Verifier;
use worker::Cooldown;

/// Shared application state; cheap to clone. Later tasks add more `Arc` fields.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub limiter: Arc<RateLimiter>,
    pub verifier: Arc<dyn Verifier>,
    pub jobs: Arc<Jobs>,
    pub cooldown: Arc<Cooldown>,
    pub joblog: Arc<joblog::JobLog>,
}

fn origin_allowed(origin: &HeaderValue, allowed: &[String]) -> bool {
    let Ok(o) = origin.to_str() else { return false };
    if allowed.iter().any(|a| a == o) {
        return true;
    }
    let Some(rest) = o.strip_prefix("http://") else { return false };
    let Some(port) = rest.strip_prefix("localhost").or_else(|| rest.strip_prefix("127.0.0.1")) else {
        return false;
    };
    port.is_empty() || port.strip_prefix(':').is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

pub fn app(state: AppState) -> Router {
    let allowed = state.config.allowed_origins.clone();
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |o, _| origin_allowed(o, &allowed)))
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([header::CONTENT_TYPE])
        .expose_headers([header::RETRY_AFTER, header::CONTENT_DISPOSITION]);
    Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/jobs", post(routes::create_job))
        .route("/api/jobs/{id}", get(routes::get_job))
        .route("/api/jobs/{id}/video", get(routes::video))
        .route("/api/jobs/{id}/poster", get(routes::poster))
        .layer(RequestBodyLimitLayer::new(2048))
        .layer(cors)
        .with_state(state)
}
