use std::{fmt, net::SocketAddr, path::PathBuf, time::Duration};

use anyhow::{Context, Result};

pub struct Config {
    pub bind: SocketAddr,
    pub data_dir: PathBuf,
    pub render_cmd: Vec<String>,
    pub github_token: String,
    pub turnstile_secret: String,
    pub turnstile_verify_url: String,
    pub turnstile_hostname: String,
    pub allowed_origins: Vec<String>,
    pub render_timeout: Duration,
    pub max_queue: usize,
    pub renders_per_hour: u32,
    pub ttl: Duration,
    pub data_cap_bytes: u64,
    /// Child process cwd (music presets resolve under `<app_dir>/assets/music`).
    pub app_dir: PathBuf,
    /// Test-only hook: extra env for the render child. Never read from the environment.
    pub extra_env: Vec<(String, String)>,
    /// Where to keep the job log; `None` keeps it in the process log only.
    pub d1: Option<crate::joblog::D1Config>,
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

fn required(name: &str) -> Result<String> {
    var(name).with_context(|| format!("missing required env var {name}"))
}

impl Config {
    pub fn from_env() -> Result<Config> {
        let bind = var("BIND").unwrap_or_else(|| "0.0.0.0:8080".into());
        let render_cmd: Vec<String> = var("RENDER_CMD")
            .unwrap_or_else(|| "commit-reel".into())
            .split_whitespace()
            .map(String::from)
            .collect();
        let allowed_origins = var("ALLOWED_ORIGINS")
            .unwrap_or_else(|| "https://dfanso.github.io".into())
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let timeout: u64 = match var("RENDER_TIMEOUT_SECS") {
            Some(v) => v.trim().parse().context("RENDER_TIMEOUT_SECS")?,
            None => 180,
        };
        let cap_gb: u64 = match var("DATA_CAP_GB") {
            Some(v) => v.trim().parse().context("DATA_CAP_GB")?,
            None => 20,
        };
        let data_cap_bytes = cap_gb
            .checked_mul(1_000_000_000)
            .context("DATA_CAP_GB too large")?;
        let d1 = match (var("CF_ACCOUNT_ID"), var("CF_D1_DATABASE_ID"), var("CF_D1_TOKEN")) {
            (Some(account_id), Some(database_id), Some(token)) => Some(crate::joblog::D1Config {
                api_base: var("CF_API_BASE").unwrap_or_else(|| "https://api.cloudflare.com/client/v4".into()),
                account_id,
                database_id,
                token,
            }),
            (None, None, None) => None,
            _ => anyhow::bail!("set all of CF_ACCOUNT_ID, CF_D1_DATABASE_ID and CF_D1_TOKEN, or none"),
        };
        Ok(Config {
            bind: bind.parse().context("BIND")?,
            data_dir: var("DATA_DIR").unwrap_or_else(|| "/data".into()).into(),
            render_cmd,
            github_token: required("GITHUB_TOKEN")?,
            turnstile_secret: required("TURNSTILE_SECRET")?,
            turnstile_verify_url: var("TURNSTILE_VERIFY_URL")
                .unwrap_or_else(|| "https://challenges.cloudflare.com/turnstile/v0/siteverify".into()),
            turnstile_hostname: var("TURNSTILE_HOSTNAME").unwrap_or_else(|| "dfanso.github.io".into()),
            allowed_origins,
            render_timeout: Duration::from_secs(timeout),
            max_queue: 20,
            renders_per_hour: 3,
            ttl: Duration::from_secs(24 * 3600),
            data_cap_bytes,
            app_dir: var("APP_DIR").unwrap_or_else(|| "/app".into()).into(),
            extra_env: Vec::new(),
            d1,
        })
    }
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("bind", &self.bind)
            .field("data_dir", &self.data_dir)
            .field("render_cmd", &self.render_cmd)
            .field("github_token", &"<redacted>")
            .field("turnstile_secret", &"<redacted>")
            .field("turnstile_verify_url", &self.turnstile_verify_url)
            .field("turnstile_hostname", &self.turnstile_hostname)
            .field("allowed_origins", &self.allowed_origins)
            .field("render_timeout", &self.render_timeout)
            .field("max_queue", &self.max_queue)
            .field("renders_per_hour", &self.renders_per_hour)
            .field("ttl", &self.ttl)
            .field("data_cap_bytes", &self.data_cap_bytes)
            .field("app_dir", &self.app_dir)
            .field("d1", &self.d1)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use crate::testutil::test_config;

    #[test]
    fn debug_redacts_secrets() {
        let c = test_config();
        let s = format!("{c:?}");
        assert!(!s.contains(&c.github_token));
        assert!(!s.contains(&c.turnstile_secret));
        assert!(s.contains("<redacted>"));
    }
}
