use std::{net::SocketAddr, sync::Arc, time::{Duration, Instant}};

use reel_api::{
    app,
    config::Config,
    testutil::{test_config, test_state_with},
    turnstile::FakeVerifier,
    worker::run_worker,
};
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};

fn fake_config(mode: &str) -> Config {
    let dir = tempfile::tempdir().unwrap().keep();
    let mut c = test_config();
    c.data_dir = dir;
    c.render_cmd = vec![concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake-render.sh").into()];
    c.render_timeout = Duration::from_secs(5);
    c.extra_env = vec![("FAKE_MODE".into(), mode.into())];
    c
}

async fn serve(verifier: bool, config: Config) -> String {
    let state = test_state_with(Arc::new(FakeVerifier(verifier)), config);
    tokio::spawn(run_worker(state.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app(state).into_make_service_with_connect_info::<SocketAddr>())
            .await
            .unwrap();
    });
    format!("http://{addr}")
}

async fn post(c: &Client, base: &str, login: &str, music: &str, ip: &str) -> reqwest::Response {
    c.post(format!("{base}/api/jobs"))
        .header("CF-Connecting-IP", ip)
        .json(&json!({"login": login, "music": music, "turnstile_token": "t"}))
        .send()
        .await
        .unwrap()
}

async fn wait_done(c: &Client, base: &str, id: &str) -> Value {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let v: Value = c.get(format!("{base}/api/jobs/{id}")).send().await.unwrap().json().await.unwrap();
        if v["status"] == "done" || v["status"] == "failed" {
            return v;
        }
        assert!(Instant::now() < deadline, "timeout");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn year() -> i32 {
    reel_api::validate::render_year(chrono::Utc::now().date_naive())
}

#[tokio::test]
async fn post_poll_download_happy_path() {
    let base = serve(true, fake_config("ok")).await;
    let c = Client::new();
    let r = post(&c, &base, "DFanso", "lofi", "1.1.1.1").await;
    assert_eq!(r.status(), StatusCode::ACCEPTED);
    let v: Value = r.json().await.unwrap();
    let id = v["id"].as_str().unwrap().to_string();
    assert!(v.get("position").is_some());
    let done = wait_done(&c, &base, &id).await;
    assert_eq!(done["status"], "done");
    let r = c.get(format!("{base}/api/jobs/{id}/video")).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(r.headers()["content-type"], "video/mp4");
    assert_eq!(
        r.headers()["content-disposition"],
        format!("attachment; filename=\"DFanso-{}.mp4\"", year())
    );
    let r = c.get(format!("{base}/api/jobs/{id}/poster")).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(r.headers()["content-type"], "image/png");
}

#[tokio::test]
async fn real_cli_end_to_end() {
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/debug/commit-reel");
    let ffmpeg = std::process::Command::new("ffmpeg").arg("-version").output().is_ok();
    if !ffmpeg || !bin.exists() {
        eprintln!("skipping real_cli_end_to_end: ffmpeg or commit-reel binary missing");
        return;
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut c = fake_config("ok");
    c.render_cmd = vec![
        bin.to_string_lossy().into_owned(),
        "--data".into(),
        "fixtures/sample.json".into(),
        "--fps".into(),
        "2".into(),
    ];
    c.app_dir = root;
    c.render_timeout = Duration::from_secs(170);
    c.extra_env = vec![];
    let base = serve(true, c).await;
    let cl = Client::new();
    let r = post(&cl, &base, "DFanso", "off", "2.2.2.2").await;
    assert_eq!(r.status(), StatusCode::ACCEPTED);
    let id = r.json::<Value>().await.unwrap()["id"].as_str().unwrap().to_string();
    let done = wait_done(&cl, &base, &id).await;
    assert_eq!(done["status"], "done", "{done}");
    let b = cl.get(format!("{base}/api/jobs/{id}/poster")).send().await.unwrap().bytes().await.unwrap();
    assert_eq!(&b[1..4], b"PNG");
    let w = u32::from_be_bytes(b[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(b[20..24].try_into().unwrap());
    assert_eq!((w, h), (1080, 1920));
}

#[tokio::test]
async fn fourth_render_from_same_ip_is_429_but_cache_hit_is_free() {
    let base = serve(true, fake_config("ok")).await;
    let c = Client::new();
    let mut ids = vec![];
    for l in ["aa", "bb", "cc"] {
        let r = post(&c, &base, l, "lofi", "9.9.9.9").await;
        assert_eq!(r.status(), StatusCode::ACCEPTED);
        ids.push(r.json::<Value>().await.unwrap()["id"].as_str().unwrap().to_string());
    }
    let r = post(&c, &base, "dd", "lofi", "9.9.9.9").await;
    assert_eq!(r.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(r.headers().contains_key("retry-after"));
    for id in &ids {
        wait_done(&c, &base, id).await;
    }
    let r = post(&c, &base, "aa", "lofi", "9.9.9.9").await;
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(r.json::<Value>().await.unwrap()["status"], "done");
    let r = post(&c, &base, "dd", "lofi", "8.8.8.8").await;
    assert_eq!(r.status(), StatusCode::ACCEPTED);
}

#[tokio::test]
async fn turnstile_failure_is_403_and_not_counted() {
    let state = test_state_with(Arc::new(FakeVerifier(false)), fake_config("ok"));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        axum::serve(listener, app(state).into_make_service_with_connect_info::<SocketAddr>()).await.unwrap();
    });
    let c = Client::new();
    let r = post(&c, &base, "aa", "lofi", "3.3.3.3").await;
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    assert_eq!(r.json::<Value>().await.unwrap()["error"], "verification failed, please retry");

    let base = serve(true, fake_config("ok")).await;
    for l in ["aa", "bb", "cc"] {
        assert_eq!(post(&c, &base, l, "lofi", "3.3.3.3").await.status(), StatusCode::ACCEPTED);
    }
}

#[tokio::test]
async fn bad_input_is_400() {
    let base = serve(true, fake_config("ok")).await;
    let c = Client::new();
    let r = post(&c, &base, "a--b", "lofi", "4.4.4.4").await;
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    assert_eq!(r.json::<Value>().await.unwrap()["error"], "invalid username");
    let r = post(&c, &base, "ab", "/etc/passwd", "4.4.4.4").await;
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    assert_eq!(r.json::<Value>().await.unwrap()["error"], "invalid music");
    let r = c
        .post(format!("{base}/api/jobs"))
        .header("content-type", "application/json")
        .body("x".repeat(3000))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let r = c
        .post(format!("{base}/api/jobs"))
        .json(&json!({"login":"ab","music":"lofi","turnstile_token":"t","x":1}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn unknown_job_404() {
    let base = serve(true, fake_config("ok")).await;
    let c = Client::new();
    for p in ["", "/video", "/poster"] {
        let r = c.get(format!("{base}/api/jobs/nope{p}")).send().await.unwrap();
        assert_eq!(r.status(), StatusCode::NOT_FOUND);
    }
    let r = c.get(format!("{base}/api/jobs/nope")).send().await.unwrap();
    assert_eq!(r.json::<Value>().await.unwrap()["error"], "job not found or expired");
}

#[tokio::test]
async fn download_before_done_is_409() {
    let base = serve(true, fake_config("hang")).await;
    let c = Client::new();
    let r = post(&c, &base, "slow", "lofi", "5.5.5.5").await;
    let id = r.json::<Value>().await.unwrap()["id"].as_str().unwrap().to_string();
    let r = c.get(format!("{base}/api/jobs/{id}/video")).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::CONFLICT);
    assert_eq!(r.json::<Value>().await.unwrap()["error"], "not ready");
}

#[tokio::test]
async fn cors_allows_pages_origin_only() {
    let base = serve(true, fake_config("ok")).await;
    let c = Client::new();
    let pre = |origin: &'static str| {
        c.request(reqwest::Method::OPTIONS, format!("{base}/api/jobs"))
            .header("Origin", origin)
            .header("Access-Control-Request-Method", "POST")
            .header("Access-Control-Request-Headers", "content-type")
            .send()
    };
    let r = pre("https://dfanso.github.io").await.unwrap();
    assert_eq!(r.headers()["access-control-allow-origin"], "https://dfanso.github.io");
    let r = pre("https://evil.example").await.unwrap();
    assert!(!r.headers().contains_key("access-control-allow-origin"));
    let r = pre("http://localhost:5173").await.unwrap();
    assert_eq!(r.headers()["access-control-allow-origin"], "http://localhost:5173");
}

#[tokio::test]
async fn poster_after_failure_is_not_a_png() {
    let base = serve(true, fake_config("failposter")).await;
    let c = Client::new();
    let r = post(&c, &base, "dfanso", "lofi", "6.6.6.6").await;
    let id = r.json::<Value>().await.unwrap()["id"].as_str().unwrap().to_string();
    let done = wait_done(&c, &base, &id).await;
    assert_eq!(done["status"], "failed");
    let r = c.get(format!("{base}/api/jobs/{id}/poster")).send().await.unwrap();
    assert!(matches!(r.status(), StatusCode::CONFLICT | StatusCode::NOT_FOUND), "{}", r.status());
    assert!(r.headers().get("content-disposition").is_none());
}

#[tokio::test]
async fn poster_before_ready_is_409() {
    let base = serve(true, fake_config("hang")).await;
    let c = Client::new();
    let r = post(&c, &base, "slow", "lofi", "7.7.7.7").await;
    let id = r.json::<Value>().await.unwrap()["id"].as_str().unwrap().to_string();
    let r = c.get(format!("{base}/api/jobs/{id}/poster")).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::CONFLICT);
    assert_eq!(r.json::<Value>().await.unwrap()["error"], "not ready");
}

/// Passes until switched off, then fails: models a Turnstile token that was already used.
struct SwitchVerifier(Arc<std::sync::atomic::AtomicBool>);

impl reel_api::turnstile::Verifier for SwitchVerifier {
    fn verify(&self, _token: &str, _ip: &str) -> reel_api::turnstile::BoxFuture<'_, bool> {
        let ok = self.0.load(std::sync::atomic::Ordering::SeqCst);
        Box::pin(async move { ok })
    }
}

/// A client that retries a submit whose response was lost resends the same, now spent,
/// Turnstile token. If the first attempt created the job, the retry must get that job
/// back instead of "verification failed"; anything that would start a new render still
/// needs a valid token.
#[tokio::test]
async fn retried_submit_finds_existing_job_without_reverifying() {
    let switch = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let state = test_state_with(Arc::new(SwitchVerifier(switch.clone())), fake_config("ok"));
    tokio::spawn(run_worker(state.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        axum::serve(listener, app(state).into_make_service_with_connect_info::<SocketAddr>()).await.unwrap();
    });
    let c = Client::new();

    let r = post(&c, &base, "retry", "lofi", "4.4.4.4").await;
    assert_eq!(r.status(), StatusCode::ACCEPTED);
    let id = r.json::<Value>().await.unwrap()["id"].as_str().unwrap().to_string();

    switch.store(false, std::sync::atomic::Ordering::SeqCst);
    let r = post(&c, &base, "Retry", "lofi", "4.4.4.4").await;
    assert!(r.status().is_success(), "status {}", r.status());
    assert_eq!(r.json::<Value>().await.unwrap()["id"], id.as_str());

    let r = post(&c, &base, "someone-else", "lofi", "4.4.4.4").await;
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
}
