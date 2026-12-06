use std::{future::Future, pin::Pin, time::Duration};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait Verifier: Send + Sync + 'static {
    fn verify(&self, token: &str, ip: &str) -> BoxFuture<'_, bool>;
}

pub struct CloudflareVerifier {
    client: reqwest::Client,
    secret: String,
    url: String,
    hostname: String,
}

impl CloudflareVerifier {
    pub fn new(secret: String, url: String, hostname: String) -> Self {
        Self { client: reqwest::Client::new(), secret, url, hostname }
    }
}

#[derive(serde::Deserialize)]
struct SiteVerify {
    success: bool,
    hostname: Option<String>,
}

impl Verifier for CloudflareVerifier {
    fn verify(&self, token: &str, ip: &str) -> BoxFuture<'_, bool> {
        let token = token.to_string();
        let ip = ip.to_string();
        Box::pin(async move {
            if token.is_empty() {
                return false;
            }
            let mut form = vec![("secret", self.secret.as_str()), ("response", token.as_str())];
            if !ip.is_empty() {
                form.push(("remoteip", ip.as_str()));
            }
            let res = async {
                let r = self
                    .client
                    .post(&self.url)
                    .form(&form)
                    .timeout(Duration::from_secs(10))
                    .send()
                    .await?
                    .error_for_status()?;
                r.json::<SiteVerify>().await
            }
            .await;
            match res {
                Ok(v) => v.success && v.hostname.as_deref() == Some(self.hostname.as_str()),
                Err(e) => {
                    tracing::warn!("turnstile verification failed: {e}");
                    false
                }
            }
        })
    }
}

/// Test double with a fixed outcome.
#[cfg(any(test, feature = "testutil"))]
pub struct FakeVerifier(pub bool);

#[cfg(any(test, feature = "testutil"))]
impl Verifier for FakeVerifier {
    fn verify(&self, _token: &str, _ip: &str) -> BoxFuture<'_, bool> {
        let ok = self.0;
        Box::pin(async move { ok })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, routing::post};

    async fn stub(hostname: &'static str) -> String {
        let app = Router::new().route(
            "/siteverify",
            post(move || async move { Json(serde_json::json!({"success": true, "hostname": hostname})) }),
        );
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        format!("http://{addr}/siteverify")
    }

    fn cf(url: String) -> CloudflareVerifier {
        CloudflareVerifier::new("secret".into(), url, "dfanso.github.io".into())
    }

    #[tokio::test]
    async fn accepts_matching_hostname() {
        assert!(cf(stub("dfanso.github.io").await).verify("tok", "1.2.3.4").await);
    }

    #[tokio::test]
    async fn rejects_wrong_hostname() {
        assert!(!cf(stub("evil.example").await).verify("tok", "1.2.3.4").await);
    }

    #[tokio::test]
    async fn unreachable_is_false() {
        assert!(!cf("http://127.0.0.1:1/siteverify".into()).verify("tok", "").await);
    }

    #[tokio::test]
    async fn empty_token_is_false() {
        assert!(!cf(stub("dfanso.github.io").await).verify("", "1.2.3.4").await);
    }
}
