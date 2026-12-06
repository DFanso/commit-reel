//! HTTP handlers for the job API.
use std::{
    net::{IpAddr, Ipv6Addr, SocketAddr},
    time::{Duration, Instant},
};

use axum::{
    Json,
    body::Body,
    extract::{ConnectInfo, Extension, Path, State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, Request, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::json;
use tower::ServiceExt;
use tower_http::services::ServeFile;

use crate::{
    AppState,
    jobs::{Status, Submit},
    validate,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewJob {
    login: String,
    music: String,
    turnstile_token: String,
}

fn err(code: StatusCode, msg: &str) -> Response {
    (code, Json(json!({ "error": msg }))).into_response()
}

/// Rate-limit key: IPv6 addresses collapse to their /64, IPv4 and unparseable values are kept.
fn limit_key(ip: &str) -> String {
    match ip.trim().parse::<IpAddr>() {
        Ok(IpAddr::V6(v6)) => {
            let masked = Ipv6Addr::from(u128::from(v6) & (!0u128 << 64));
            format!("{masked}/64")
        }
        Ok(IpAddr::V4(v4)) => v4.to_string(),
        Err(_) => ip.trim().to_string(),
    }
}

fn client_ip(headers: &HeaderMap, peer: Option<Extension<ConnectInfo<SocketAddr>>>) -> String {
    headers
        .get("cf-connecting-ip")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| peer.map(|Extension(ConnectInfo(a))| a.ip().to_string()))
        .unwrap_or_else(|| "unknown".into())
}

fn retry_secs(d: Duration) -> u64 {
    (d.as_secs() + u64::from(d.subsec_nanos() > 0)).max(1)
}

pub async fn create_job(
    State(state): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    body: Result<Json<NewJob>, JsonRejection>,
) -> Response {
    let Ok(Json(req)) = body else {
        return err(StatusCode::BAD_REQUEST, "invalid request");
    };
    if !validate::login(&req.login) {
        return err(StatusCode::BAD_REQUEST, "invalid username");
    }
    if !validate::music(&req.music) {
        return err(StatusCode::BAD_REQUEST, "invalid music");
    }
    let year = validate::render_year(chrono::Utc::now().date_naive());

    // Cache hits and in-flight duplicates are free: no Turnstile, cooldown or limiter
    // check. They start no work, and a client retrying a submit whose response was lost
    // resends a Turnstile token the first attempt already spent.
    if let Some(found) = state.jobs.lookup(&req.login, year, &req.music) {
        log_reuse(&state, &req, year, &found);
        return submit_response(found);
    }
    let ip = client_ip(&headers, peer);
    if !state.verifier.verify(&req.turnstile_token, &ip).await {
        note(&state, "rejected: verification", &req, Some(year), None);
        return err(StatusCode::FORBIDDEN, "verification failed, please retry");
    }
    let key = limit_key(&ip);
    let now = Instant::now();
    let busy = || err(StatusCode::SERVICE_UNAVAILABLE, "busy, try again in a few minutes");
    if state.cooldown.active(now) {
        note(&state, "rejected: cooldown", &req, Some(year), None);
        return busy();
    }
    if let Err(wait) = state.limiter.check(&key, now) {
        note(&state, "rejected: rate limited", &req, Some(year), None);
        let mut resp = err(
            StatusCode::TOO_MANY_REQUESTS,
            "too many renders from your network, try again later",
        );
        if let Ok(v) = HeaderValue::from_str(&retry_secs(wait).to_string()) {
            resp.headers_mut().insert(header::RETRY_AFTER, v);
        }
        return resp;
    }
    match state.jobs.submit(&req.login, year, &req.music, now) {
        Submit::Full => {
            note(&state, "rejected: queue full", &req, Some(year), None);
            busy()
        }
        Submit::New(v) => {
            state.limiter.record(&key, now);
            note(&state, "submitted", &req, Some(year), Some(&v.id));
            (StatusCode::ACCEPTED, Json(v)).into_response()
        }
        other => {
            log_reuse(&state, &req, year, &other);
            submit_response(other)
        }
    }
}

/// Records a job request outcome in the process log and the durable job log.
fn note(state: &AppState, event: &'static str, req: &NewJob, year: Option<i32>, job: Option<&str>) {
    tracing::info!(login = %req.login, year, music = %req.music, job, "job {event}");
    state.joblog.record(event, &req.login, year, Some(&req.music), job);
}

/// Records a request answered by an existing job (cached or already rendering).
fn log_reuse(state: &AppState, req: &NewJob, year: i32, s: &Submit) {
    let (event, v) = match s {
        Submit::Hit(v) => ("reused: cached", v),
        Submit::InFlight(v) => ("reused: in flight", v),
        _ => return,
    };
    note(state, event, req, Some(year), Some(&v.id));
}

fn submit_response(s: Submit) -> Response {
    match s {
        Submit::Hit(v) => (StatusCode::OK, Json(v)).into_response(),
        Submit::InFlight(v) | Submit::New(v) => (StatusCode::ACCEPTED, Json(v)).into_response(),
        Submit::Full => err(StatusCode::SERVICE_UNAVAILABLE, "busy, try again in a few minutes"),
    }
}

pub async fn get_job(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    match state.jobs.get(&id) {
        Some(v) => Json(v).into_response(),
        None => err(StatusCode::NOT_FOUND, "job not found or expired"),
    }
}

pub async fn video(state: State<AppState>, id: Path<String>, req: Request<Body>) -> Response {
    download(state, id, req, false).await
}

pub async fn poster(state: State<AppState>, id: Path<String>, req: Request<Body>) -> Response {
    download(state, id, req, true).await
}

async fn download(
    State(state): State<AppState>,
    Path(id): Path<String>,
    req: Request<Body>,
    poster: bool,
) -> Response {
    let (Some(view), Some(dir)) = (state.jobs.get(&id), state.jobs.dir(&id)) else {
        return err(StatusCode::NOT_FOUND, "job not found or expired");
    };
    let ready = if poster { view.poster_ready } else { view.status == Status::Done };
    if !ready {
        return err(StatusCode::CONFLICT, "not ready");
    }
    let (file, mime, name) = if poster {
        ("poster.png", "image/png", format!("{}-{}-poster.png", view.login, view.year))
    } else {
        ("video.mp4", "video/mp4", format!("{}-{}.mp4", view.login, view.year))
    };
    let Ok(resp) = ServeFile::new(dir.join(file)).oneshot(req).await;
    let mut resp = resp.map(Body::new);
    if !matches!(resp.status(), StatusCode::OK | StatusCode::PARTIAL_CONTENT) {
        return resp;
    }
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename=\"{name}\"")) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::limit_key;

    #[test]
    fn ipv6_same_64_same_key() {
        assert_eq!(limit_key("2001:db8:1:2::1"), limit_key("2001:db8:1:2:ffff:aaaa:bbbb:cccc"));
        assert_eq!(limit_key("2001:db8:1:2::1"), "2001:db8:1:2::/64");
    }

    #[test]
    fn ipv6_different_64_different_key() {
        assert_ne!(limit_key("2001:db8:1:2::1"), limit_key("2001:db8:1:3::1"));
    }

    #[test]
    fn ipv4_and_garbage_unchanged() {
        assert_eq!(limit_key("1.2.3.4"), "1.2.3.4");
        assert_eq!(limit_key(" not-an-ip "), "not-an-ip");
    }
}
