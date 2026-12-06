use std::net::SocketAddr;
use std::sync::Arc;

use reel_api::{AppState, app, config::Config, jobs::Jobs, limit::RateLimiter, turnstile::CloudflareVerifier};
use tracing_subscriber::EnvFilter;

#[cfg(unix)]
async fn shutdown_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).expect("sigterm handler");
    tokio::select! {
        _ = term.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
    tracing::info!("shutting down");
}

/// No SIGTERM outside Unix: Ctrl+C only.
#[cfg(not(unix))]
async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down");
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();
    // Jobs from before a restart are gone; clear their dirs (guarded against a bad DATA_DIR).
    if let Err(e) = reel_api::sweep::clear_stale_jobs(&config.data_dir) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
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
        joblog: Arc::new(match config.d1.clone() {
            Some(d1) => reel_api::joblog::JobLog::d1(d1),
            None => reel_api::joblog::JobLog::disabled(),
        }),
        config: Arc::new(config),
    };
    tokio::spawn(reel_api::worker::run_worker(state.clone()));
    tokio::spawn(reel_api::sweep::run_sweeper(state.clone()));
    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!(%bind, "reel-api listening");
    axum::serve(listener, app(state).into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}
