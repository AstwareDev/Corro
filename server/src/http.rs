use crate::config::{REQUEST_DELAY_MS, USER_AGENT};
use anyhow::{anyhow, Result};
use futures::future::BoxFuture;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

pub static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(30))
        .pool_idle_timeout(Duration::from_secs(30))
        .build()
        .expect("http client")
});

pub fn client() -> &'static reqwest::Client {
    &CLIENT
}

static LAST: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

async fn polite_wait(url: &str) {
    let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.to_string())).unwrap_or_default();
    let wait = {
        let m = LAST.lock().await;
        m.get(&host).map(|t| Duration::from_millis(REQUEST_DELAY_MS).saturating_sub(t.elapsed())).unwrap_or_default()
    };
    if !wait.is_zero() {
        tokio::time::sleep(wait).await;
    }
}

async fn mark(url: &str) {
    if let Some(h) = url::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.to_string())) {
        LAST.lock().await.insert(h, Instant::now());
    }
}

async fn request(url: &str, body: Option<&Value>) -> Result<String> {
    polite_wait(url).await;
    let mut attempt = 0;
    loop {
        let req = match body {
            Some(b) => CLIENT.post(url).json(b),
            None => CLIENT.get(url),
        };
        let res = req.send().await;
        mark(url).await;
        let out = match res {
            Ok(r) if r.status().is_success() => r.text().await.map_err(|e| anyhow!(e)),
            Ok(r) => Err(anyhow!("HTTP {} {}", r.status().as_u16(), url)),
            Err(e) => Err(anyhow!(e)),
        };
        match out {
            Ok(t) => return Ok(t),
            Err(e) if attempt >= 2 => return Err(e),
            Err(_) => {
                attempt += 1;
                tokio::time::sleep(Duration::from_millis(2000 * attempt)).await;
            }
        }
    }
}

pub async fn get(url: &str) -> Result<String> {
    request(url, None).await
}

pub async fn post_json(url: &str, body: &Value) -> Result<Value> {
    let t = request(url, Some(body)).await?;
    Ok(serde_json::from_str(&t)?)
}

pub type Getter = Arc<dyn Fn(String) -> BoxFuture<'static, Result<String>> + Send + Sync>;

pub fn default_getter() -> Getter {
    Arc::new(|u: String| Box::pin(async move { get(&u).await }))
}

pub fn getter_fn<F>(f: F) -> Getter
where
    F: Fn(&str) -> Result<String> + Send + Sync + 'static,
{
    let f = Arc::new(f);
    Arc::new(move |u: String| {
        let f = f.clone();
        Box::pin(async move { f(&u) })
    })
}

pub fn qs(pairs: &[(&str, &str)]) -> String {
    pairs.iter().map(|(k, v)| format!("{}={}", urlencoding::encode(k), urlencoding::encode(v))).collect::<Vec<_>>().join("&")
}
