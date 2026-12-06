use std::net::SocketAddr;
use std::sync::Arc;

use reel_api::{AppState, app, config::Config, jobs::Jobs, limit::RateLimiter, turnstile::CloudflareVerifier};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();
    let config = Config::from_env()?;
    let bind = config.bind;
    let state = AppState {
        jobs: Arc::new(Jobs::new(config.data_dir.clone(), config.max_queue)),
        limiter: Arc::new(RateLimiter::new(config.renders_per_hour)),
        verifier: Arc::new(CloudflareVerifier::new(
            config.turnstile_secret.clone(),
            config.turnstile_verify_url.clone(),
            config.turnstile_hostname.clone(),
        )),
        cooldown: Arc::new(reel_api::worker::Cooldown::default()),
        config: Arc::new(config),
    };
    tokio::spawn(reel_api::worker::run_worker(state.clone()));
    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!(%bind, "reel-api listening");
    axum::serve(listener, app(state).into_make_service_with_connect_info::<SocketAddr>()).await?;
    Ok(())
}
