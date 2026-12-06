//! Durable record of who asked for what: one row per job event in a Cloudflare D1
//! database, written through D1's REST API. Recording never blocks or fails a request;
//! events go through a bounded queue to a background task, and are dropped (with a
//! warning) when the queue is full or D1 is unreachable.

use std::{fmt, time::Duration};

use tokio::sync::mpsc;

#[derive(Clone)]
pub struct D1Config {
    /// e.g. `https://api.cloudflare.com/client/v4`
    pub api_base: String,
    pub account_id: String,
    pub database_id: String,
    pub token: String,
}

impl fmt::Debug for D1Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("D1Config")
            .field("api_base", &self.api_base)
            .field("account_id", &self.account_id)
            .field("database_id", &self.database_id)
            .field("token", &"<redacted>")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// RFC 3339, UTC, seconds precision.
    pub at: String,
    pub event: &'static str,
    pub login: String,
    pub year: Option<i32>,
    pub music: Option<String>,
    pub job: Option<String>,
}

pub const CREATE_TABLE: &str = "CREATE TABLE IF NOT EXISTS jobs (\
    id INTEGER PRIMARY KEY AUTOINCREMENT, \
    at TEXT NOT NULL, \
    event TEXT NOT NULL, \
    login TEXT NOT NULL, \
    year INTEGER, \
    music TEXT, \
    job TEXT)";

pub const INSERT: &str =
    "INSERT INTO jobs (at, event, login, year, music, job) VALUES (?1, ?2, ?3, ?4, ?5, ?6)";

const QUEUE: usize = 256;

pub struct JobLog {
    tx: Option<mpsc::Sender<Event>>,
}

impl JobLog {
    /// A log that records nothing.
    pub fn disabled() -> Self {
        Self { tx: None }
    }

    /// Starts the background writer. Must be called inside a tokio runtime.
    pub fn d1(cfg: D1Config) -> Self {
        let (tx, rx) = mpsc::channel(QUEUE);
        tokio::spawn(run(cfg, rx));
        Self { tx: Some(tx) }
    }

    pub fn record(&self, event: &'static str, login: &str, year: Option<i32>, music: Option<&str>, job: Option<&str>) {
        let Some(tx) = &self.tx else { return };
        let ev = Event {
            at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            event,
            login: login.to_string(),
            year,
            music: music.map(String::from),
            job: job.map(String::from),
        };
        if tx.try_send(ev).is_err() {
            tracing::warn!("job log queue full, dropping event");
        }
    }
}

fn params(ev: &Event) -> Vec<serde_json::Value> {
    use serde_json::Value;
    let opt = |v: &Option<String>| v.as_ref().map_or(Value::Null, |s| Value::String(s.clone()));
    vec![
        Value::String(ev.at.clone()),
        Value::String(ev.event.to_string()),
        Value::String(ev.login.clone()),
        ev.year.map_or(Value::Null, Value::from),
        opt(&ev.music),
        opt(&ev.job),
    ]
}

async fn run(cfg: D1Config, mut rx: mpsc::Receiver<Event>) {
    let client = reqwest::Client::new();
    let url = format!(
        "{}/accounts/{}/d1/database/{}/query",
        cfg.api_base.trim_end_matches('/'),
        cfg.account_id,
        cfg.database_id
    );
    let mut table_ready = false;
    while let Some(ev) = rx.recv().await {
        if !table_ready {
            match query(&client, &url, &cfg.token, CREATE_TABLE, Vec::new()).await {
                Ok(()) => table_ready = true,
                Err(e) => tracing::warn!("job log: creating table failed: {e}"),
            }
        }
        if let Err(e) = query(&client, &url, &cfg.token, INSERT, params(&ev)).await {
            tracing::warn!(login = %ev.login, event = ev.event, "job log: insert failed: {e}");
        }
    }
}

#[derive(serde::Deserialize)]
struct D1Response {
    success: bool,
    #[serde(default)]
    errors: Vec<serde_json::Value>,
}

async fn query(
    client: &reqwest::Client,
    url: &str,
    token: &str,
    sql: &str,
    params: Vec<serde_json::Value>,
) -> anyhow::Result<()> {
    let resp = client
        .post(url)
        .bearer_auth(token)
        .json(&serde_json::json!({ "sql": sql, "params": params }))
        .timeout(Duration::from_secs(10))
        .send()
        .await?;
    let status = resp.status();
    let body: D1Response = resp.json().await?;
    anyhow::ensure!(status.is_success() && body.success, "D1 returned {status}: {:?}", body.errors);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    use axum::{
        Json, Router,
        extract::{Path, State},
        http::HeaderMap,
        routing::post,
    };

    type Seen = Arc<Mutex<Vec<(String, String, serde_json::Value)>>>;

    async fn fake_d1(
        State(seen): State<Seen>,
        Path((acc, db)): Path<(String, String)>,
        headers: HeaderMap,
        Json(body): Json<serde_json::Value>,
    ) -> Json<serde_json::Value> {
        let auth = headers.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        seen.lock().unwrap().push((format!("{acc}/{db}"), auth, body));
        Json(serde_json::json!({ "success": true, "errors": [], "result": [] }))
    }

    #[tokio::test]
    async fn writes_events_to_d1() {
        let seen: Seen = Arc::default();
        let app = Router::new()
            .route("/accounts/{acc}/d1/database/{db}/query", post(fake_d1))
            .with_state(seen.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let log = JobLog::d1(D1Config {
            api_base: format!("http://{addr}/"),
            account_id: "acc".into(),
            database_id: "db".into(),
            token: "tok".into(),
        });
        log.record("submitted", "Octocat", Some(2026), Some("techno"), Some("abc123"));
        log.record("rejected: rate limited", "Mona", None, None, None);

        for _ in 0..100 {
            if seen.lock().unwrap().len() >= 3 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 3, "create table + 2 inserts: {seen:?}");
        for (path, auth, _) in seen.iter() {
            assert_eq!(path, "acc/db");
            assert_eq!(auth, "Bearer tok");
        }
        assert_eq!(seen[0].2["sql"], CREATE_TABLE);
        let p = &seen[1].2["params"];
        assert_eq!(seen[1].2["sql"], INSERT);
        assert_eq!(p[1], "submitted");
        assert_eq!(p[2], "Octocat");
        assert_eq!(p[3], 2026);
        assert_eq!(p[4], "techno");
        assert_eq!(p[5], "abc123");
        let p = &seen[2].2["params"];
        assert_eq!(p[1], "rejected: rate limited");
        assert_eq!(p[2], "Mona");
        assert!(p[3].is_null() && p[4].is_null() && p[5].is_null());
    }

    #[test]
    fn disabled_log_records_nothing_and_does_not_need_a_runtime() {
        JobLog::disabled().record("submitted", "octocat", Some(2026), Some("off"), Some("x"));
    }

    #[test]
    fn debug_redacts_token() {
        let cfg = D1Config {
            api_base: "b".into(),
            account_id: "a".into(),
            database_id: "d".into(),
            token: "secret-token".into(),
        };
        assert!(!format!("{cfg:?}").contains("secret-token"));
    }
}
