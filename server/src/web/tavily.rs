use crate::db::{now_ms, Db};
use anyhow::{anyhow, Result};
use futures::future::BoxFuture;
use regex::Regex;
use rusqlite::OptionalExtension;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct FetchRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
    pub timeout_ms: u64,
}

impl FetchRequest {
    pub fn get(url: impl Into<String>, timeout_ms: u64) -> FetchRequest {
        FetchRequest { method: "GET".into(), url: url.into(), headers: vec![], body: None, timeout_ms }
    }
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FetchResponse {
    pub status: u16,
    pub body: String,
}

impl FetchResponse {
    pub fn new(status: u16, body: impl Into<String>) -> FetchResponse {
        FetchResponse { status, body: body.into() }
    }
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
    pub fn json(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.body)?)
    }
}

pub type Fetcher = Arc<dyn Fn(FetchRequest) -> BoxFuture<'static, Result<FetchResponse>> + Send + Sync>;

pub fn default_fetcher() -> Fetcher {
    Arc::new(|r: FetchRequest| Box::pin(fetch(r)))
}

pub fn fetcher_fn<F>(f: F) -> Fetcher
where
    F: Fn(&FetchRequest) -> Result<FetchResponse> + Send + Sync + 'static,
{
    let f = Arc::new(f);
    Arc::new(move |r: FetchRequest| {
        let f = f.clone();
        Box::pin(async move { f(&r) })
    })
}

pub async fn fetch(r: FetchRequest) -> Result<FetchResponse> {
    let method = reqwest::Method::from_bytes(r.method.as_bytes())?;
    let mut req = crate::http::client().request(method, &r.url).timeout(Duration::from_millis(r.timeout_ms));
    for (k, v) in &r.headers {
        req = req.header(k.as_str(), v.as_str());
    }
    if let Some(b) = r.body {
        req = req.body(b);
    }
    let as_err = |e: reqwest::Error| if e.is_timeout() { anyhow!("timeout") } else { anyhow!(e) };
    let res = req.send().await.map_err(as_err)?;
    let status = res.status().as_u16();
    let body = res.text().await.map_err(as_err)?;
    Ok(FetchResponse { status, body })
}

#[derive(Clone, Default)]
pub struct WebOpts {
    pub fetch: Option<Fetcher>,
    pub keys: Option<Vec<String>>,
    pub max_results: Option<usize>,
    pub topic: Option<String>,
    pub time_range: Option<String>,
    pub include_domains: Option<Vec<String>>,
    pub query: Option<String>,
    pub instructions: Option<String>,
    pub limit: Option<f64>,
    pub depth: Option<f64>,
    pub poll_ms: Option<u64>,
    pub wait_ms: Option<u64>,
}

const DAY_MS: i64 = 24 * 3600_000;
const TTL_SEARCH: i64 = 7 * DAY_MS;
const TTL_PAGES: i64 = DAY_MS;
const PAGE_CHARS: usize = 4000;
const BASE: &str = "https://api.tavily.com";
const NO_KEY_REASON: &str = "web access is not configured (no TAVILY_API_KEY)";
const RESEARCH_WAIT_MS: u64 = 100_000;
const POLL_MS: u64 = 3_000;

static KEY_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^TAVILY_API_KEY(_\d+)?$").unwrap());
static TURN: AtomicUsize = AtomicUsize::new(0);

pub fn tavily_keys() -> Vec<String> {
    let mut vars: Vec<(String, String)> = std::env::vars().filter(|(k, v)| !v.is_empty() && KEY_NAME.is_match(k)).collect();
    vars.sort_by_key(|(k, _)| k.strip_prefix("TAVILY_API_KEY_").and_then(|n| n.parse::<u64>().ok()).map(|n| n + 1).unwrap_or(0));
    vars.into_iter().map(|(_, v)| v).collect()
}

fn keys_of(o: &WebOpts) -> Vec<String> {
    o.keys.clone().unwrap_or_else(tavily_keys)
}

fn fail(reason: impl Into<String>) -> Value {
    json!({ "ok": false, "reason": reason.into() })
}

pub fn cut(s: &str, n: usize) -> String {
    let units: usize = s.chars().map(char::len_utf16).sum();
    if units <= n {
        return s.to_string();
    }
    let mut used = 0;
    let mut end = 0;
    for (i, c) in s.char_indices() {
        if used + c.len_utf16() > n {
            break;
        }
        used += c.len_utf16();
        end = i + c.len_utf8();
    }
    format!("{}…", s[..end].trim_end())
}

pub fn domain(u: &str) -> String {
    match url::Url::parse(u) {
        Ok(p) => {
            let h = p.host_str().unwrap_or("");
            h.strip_prefix("www.").unwrap_or(h).to_string()
        }
        Err(_) => u.to_string(),
    }
}

static MD_IMAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[[^\]]*\]\([^)]*\)").unwrap());
static MD_LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]*)\]\([^)]*\)").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]+").unwrap());
static BLANK_LINES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n{3,}").unwrap());
static WHITESPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

pub fn tidy(s: &str) -> String {
    let s = MD_IMAGE.replace_all(s, "");
    let s = MD_LINK.replace_all(&s, "$1");
    let s = s.replace('\r', "");
    let s = SPACES.replace_all(&s, " ");
    let s = BLANK_LINES.replace_all(&s, "\n\n");
    s.trim().to_string()
}

fn why(e: &anyhow::Error, what: &str) -> String {
    format!("{what} failed ({e})")
}

async fn call(method: &str, path: &str, body: Option<&Value>, timeout_ms: u64, o: &WebOpts, only_key: Option<&str>) -> Result<(FetchResponse, String)> {
    let keys = match only_key {
        Some(k) => vec![k.to_string()],
        None => keys_of(o),
    };
    if keys.is_empty() {
        return Err(anyhow!("no key"));
    }
    let fetcher = o.fetch.clone().unwrap_or_else(default_fetcher);
    let start = TURN.fetch_add(1, Ordering::Relaxed);
    let mut last: Option<(FetchResponse, String)> = None;
    for i in 0..keys.len() {
        let key = keys[(start + i) % keys.len()].clone();
        let req = FetchRequest {
            method: method.to_string(),
            url: format!("{BASE}{path}"),
            headers: vec![("content-type".into(), "application/json".into()), ("authorization".into(), format!("Bearer {key}"))],
            body: if method == "POST" { Some(serde_json::to_string(body.unwrap_or(&Value::Null))?) } else { None },
            timeout_ms,
        };
        let res = fetcher(req).await?;
        let retry = [401, 429, 432, 433].contains(&res.status);
        last = Some((res, key));
        if !retry {
            break;
        }
    }
    last.ok_or_else(|| anyhow!("no key"))
}

fn read_cache(db: &Db, key: &str, ttl_ms: i64) -> Option<Value> {
    let row: Option<(String, String)> = db
        .conn()
        .prepare_cached("SELECT json, fetched_at FROM web_cache WHERE key=?1")
        .ok()?
        .query_row([key], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .ok()?;
    let (body, fetched_at) = row?;
    let at = chrono::DateTime::parse_from_rfc3339(&fetched_at).ok()?;
    if chrono::Utc::now().timestamp_millis() - at.timestamp_millis() >= ttl_ms {
        return None;
    }
    let mut v: Value = serde_json::from_str(&body).ok()?;
    v.as_object_mut()?.insert("cached".into(), Value::Bool(true));
    Some(v)
}

fn write_cache(db: &Db, key: &str, v: &Value) {
    let c = db.conn();
    if let Ok(mut st) = c.prepare_cached("INSERT OR REPLACE INTO web_cache(key,json,fetched_at) VALUES(?1,?2,?3)") {
        let _ = st.execute(rusqlite::params![key, v.to_string(), now_ms()]);
    };
}

static SCHEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[a-z][a-z0-9+.-]*://").unwrap());
static PRIVATE_HOST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(localhost|0\.|10\.|127\.|169\.254\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)").unwrap());
static LOCAL_SUFFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(local|internal|localhost)$").unwrap());

pub fn public_url(raw: &str) -> Option<String> {
    let mut s = raw.trim().to_string();
    if s.is_empty() {
        return None;
    }
    if !SCHEME.is_match(&s) {
        s = format!("https://{s}");
    }
    let mut u = url::Url::parse(&s).ok()?;
    if u.scheme() != "http" && u.scheme() != "https" {
        return None;
    }
    let h = u.host_str().unwrap_or("").to_lowercase();
    if !h.contains('.') || PRIVATE_HOST.is_match(&h) || LOCAL_SUFFIX.is_match(&h) || h.starts_with('[') {
        return None;
    }
    let _ = u.set_username("");
    let _ = u.set_password(None);
    Some(u.to_string())
}

pub fn js_string(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(|x| if x.is_null() { String::new() } else { js_string(x) }).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
        other => other.to_string(),
    }
}

pub fn public_url_value(raw: &Value) -> Option<String> {
    public_url(&js_string(raw))
}

fn str_field<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(|x| x.as_str())
}

fn truthy_str<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    str_field(v, k).filter(|s| !s.is_empty())
}

fn array<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[])
}

fn page_list(results: &[Value]) -> impl Iterator<Item = Value> + '_ {
    results.iter().filter_map(|r| {
        let url = truthy_str(r, "url")?;
        let raw = truthy_str(r, "raw_content")?;
        Some(json!({ "url": url, "domain": domain(url), "text": cut(&tidy(raw), PAGE_CHARS) }))
    })
}

pub async fn web_search(db: &Db, query: &str, o: &WebOpts) -> Value {
    if keys_of(o).is_empty() {
        return fail(NO_KEY_REASON);
    }
    let max = o.max_results.unwrap_or(4);
    let domains = o.include_domains.as_ref().filter(|d| !d.is_empty());
    let extra = [
        o.topic.as_deref().filter(|t| !t.is_empty() && *t != "general").map(|t| format!("t={t}")),
        o.time_range.as_deref().filter(|t| !t.is_empty()).map(|t| format!("r={t}")),
        domains.map(|d| format!("d={}", d.join(","))),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("|");
    let ck = format!("tavily:{max}:{}{}", query.to_lowercase(), if extra.is_empty() { String::new() } else { format!(":{extra}") });
    if let Some(hit) = read_cache(db, &ck, TTL_SEARCH) {
        return hit;
    }
    let result: Result<Value> = async {
        let mut body = json!({ "query": query, "search_depth": "basic", "max_results": max, "include_answer": "basic" });
        let b = body.as_object_mut().unwrap();
        if let Some(t) = o.topic.as_deref().filter(|t| !t.is_empty()) {
            b.insert("topic".into(), json!(t));
        }
        if let Some(t) = o.time_range.as_deref().filter(|t| !t.is_empty()) {
            b.insert("time_range".into(), json!(t));
        }
        if let Some(d) = domains {
            b.insert("include_domains".into(), json!(d));
        }
        let (res, _) = call("POST", "/search", Some(&body), 12_000, o, None).await?;
        if !res.ok() {
            return Ok(fail(format!("web search failed (HTTP {})", res.status)));
        }
        let j = res.json()?;
        let mut out = Map::new();
        out.insert("ok".into(), json!(true));
        if let Some(a) = truthy_str(&j, "answer") {
            out.insert("answer".into(), json!(cut(a, 2000)));
        }
        let hits: Vec<Value> = array(&j, "results")
            .iter()
            .filter_map(|r| {
                let url = truthy_str(r, "url")?;
                let snippet = WHITESPACE.replace_all(str_field(r, "content").unwrap_or(""), " ").trim().to_string();
                Some(json!({ "title": cut(str_field(r, "title").unwrap_or(""), 90), "url": url, "domain": domain(url), "snippet": cut(&snippet, 240) }))
            })
            .collect();
        out.insert("hits".into(), Value::Array(hits));
        out.insert("cached".into(), json!(false));
        let out = Value::Object(out);
        write_cache(db, &ck, &out);
        Ok(out)
    }
    .await;
    result.unwrap_or_else(|e| fail(why(&e, "web search")))
}

pub async fn web_extract(db: &Db, urls: &[String], o: &WebOpts) -> Value {
    if keys_of(o).is_empty() {
        return fail(NO_KEY_REASON);
    }
    let mut seen = HashSet::new();
    let list: Vec<&str> = urls.iter().map(|s| s.as_str()).filter(|u| seen.insert(*u)).take(3).collect();
    if list.is_empty() {
        return fail("no valid public URL");
    }
    let q = o.query.as_deref().map(str::trim).unwrap_or("");
    let ck = format!("extract:{}:{}", q.to_lowercase(), list.join(","));
    if let Some(hit) = read_cache(db, &ck, TTL_PAGES) {
        return hit;
    }
    let result: Result<Value> = async {
        let mut body = json!({ "urls": list, "extract_depth": "basic", "format": "markdown" });
        if !q.is_empty() {
            let b = body.as_object_mut().unwrap();
            b.insert("query".into(), json!(q));
            b.insert("chunks_per_source".into(), json!(3));
        }
        let (res, _) = call("POST", "/extract", Some(&body), 30_000, o, None).await?;
        if !res.ok() {
            return Ok(fail(format!("web extract failed (HTTP {})", res.status)));
        }
        let j = res.json()?;
        let pages: Vec<Value> = page_list(array(&j, "results")).collect();
        let failed: Vec<Value> = array(&j, "failed_results")
            .iter()
            .map(|f| {
                let err = str_field(f, "error").unwrap_or("could not read the page");
                json!({ "url": str_field(f, "url").unwrap_or(""), "error": cut(err, 120) })
            })
            .collect();
        let has_pages = !pages.is_empty();
        let out = json!({ "ok": true, "pages": pages, "failed": failed, "cached": false });
        if has_pages {
            write_cache(db, &ck, &out);
        }
        Ok(out)
    }
    .await;
    result.unwrap_or_else(|e| fail(why(&e, "web extract")))
}

fn clamp_floor(v: Option<f64>, def: f64, min: f64, max: f64) -> i64 {
    v.unwrap_or(def).floor().max(min).min(max) as i64
}

pub async fn web_crawl(db: &Db, url: &str, o: &WebOpts) -> Value {
    if keys_of(o).is_empty() {
        return fail(NO_KEY_REASON);
    }
    let limit = clamp_floor(o.limit, 5.0, 1.0, 8.0);
    let depth = clamp_floor(o.depth, 1.0, 1.0, 2.0);
    let ins = o.instructions.as_deref().map(str::trim).unwrap_or("");
    let ck = format!("crawl:{limit}:{depth}:{}:{url}", ins.to_lowercase());
    if let Some(hit) = read_cache(db, &ck, TTL_PAGES) {
        return hit;
    }
    let result: Result<Value> = async {
        let mut body = json!({ "url": url, "max_depth": depth, "max_breadth": 10, "limit": limit, "allow_external": false, "extract_depth": "basic", "format": "markdown" });
        if !ins.is_empty() {
            let b = body.as_object_mut().unwrap();
            b.insert("instructions".into(), json!(ins));
            b.insert("chunks_per_source".into(), json!(2));
        }
        let (res, _) = call("POST", "/crawl", Some(&body), 60_000, o, None).await?;
        if !res.ok() {
            return Ok(fail(format!("web crawl failed (HTTP {})", res.status)));
        }
        let j = res.json()?;
        let pages: Vec<Value> = page_list(array(&j, "results")).take(limit as usize).collect();
        let has_pages = !pages.is_empty();
        let out = json!({ "ok": true, "base_url": str_field(&j, "base_url").unwrap_or(url), "pages": pages, "cached": false });
        if has_pages {
            write_cache(db, &ck, &out);
        }
        Ok(out)
    }
    .await;
    result.unwrap_or_else(|e| fail(why(&e, "web crawl")))
}

pub async fn web_map(db: &Db, url: &str, o: &WebOpts) -> Value {
    if keys_of(o).is_empty() {
        return fail(NO_KEY_REASON);
    }
    let limit = clamp_floor(o.limit, 30.0, 1.0, 60.0);
    let ins = o.instructions.as_deref().map(str::trim).unwrap_or("");
    let ck = format!("map:{limit}:{}:{url}", ins.to_lowercase());
    if let Some(hit) = read_cache(db, &ck, TTL_PAGES) {
        return hit;
    }
    let result: Result<Value> = async {
        let mut body = json!({ "url": url, "max_depth": 2, "max_breadth": 20, "limit": limit, "allow_external": false });
        if !ins.is_empty() {
            body.as_object_mut().unwrap().insert("instructions".into(), json!(ins));
        }
        let (res, _) = call("POST", "/map", Some(&body), 30_000, o, None).await?;
        if !res.ok() {
            return Ok(fail(format!("web map failed (HTTP {})", res.status)));
        }
        let j = res.json()?;
        let all: Vec<&str> = array(&j, "results").iter().filter_map(|u| u.as_str()).collect();
        let urls: Vec<&str> = all.iter().take(limit as usize).copied().collect();
        let has_urls = !urls.is_empty();
        let out = json!({ "ok": true, "base_url": str_field(&j, "base_url").unwrap_or(url), "urls": urls, "total": all.len(), "cached": false });
        if has_urls {
            write_cache(db, &ck, &out);
        }
        Ok(out)
    }
    .await;
    result.unwrap_or_else(|e| fail(why(&e, "web map")))
}

pub async fn web_research(db: &Db, input: &str, o: &WebOpts) -> Value {
    if keys_of(o).is_empty() {
        return fail(NO_KEY_REASON);
    }
    let ck = format!("research:{}", input.to_lowercase());
    if let Some(hit) = read_cache(db, &ck, TTL_PAGES) {
        return hit;
    }
    let result: Result<Value> = async {
        let body = json!({ "input": input, "model": "mini", "citation_format": "numbered" });
        let (made, key) = call("POST", "/research", Some(&body), 15_000, o, None).await?;
        if !made.ok() {
            return Ok(fail(format!("web research failed (HTTP {})", made.status)));
        }
        let created = made.json()?;
        let Some(id) = truthy_str(&created, "request_id").map(str::to_string) else {
            return Ok(fail("web research failed (no request id)"));
        };
        let t0 = Instant::now();
        let wait = Duration::from_millis(o.wait_ms.unwrap_or(RESEARCH_WAIT_MS));
        let poll = Duration::from_millis(o.poll_ms.unwrap_or(POLL_MS));
        while t0.elapsed() < wait {
            tokio::time::sleep(poll).await;
            let path = format!("/research/{}", urlencoding::encode(&id));
            let (res, _) = call("GET", &path, None, 15_000, o, Some(&key)).await?;
            if res.status == 202 {
                continue;
            }
            if !res.ok() {
                return Ok(fail(format!("web research failed (HTTP {})", res.status)));
            }
            let j = res.json()?;
            let status = str_field(&j, "status");
            if status == Some("failed") {
                return Ok(fail("web research failed (the research task failed)"));
            }
            if status != Some("completed") {
                continue;
            }
            let report = match j.get("content") {
                Some(Value::String(s)) => s.clone(),
                Some(other) => other.to_string(),
                None => String::new(),
            };
            let sources: Vec<Value> = array(&j, "sources")
                .iter()
                .filter_map(|s| {
                    let url = truthy_str(s, "url")?;
                    Some(json!({ "title": cut(str_field(s, "title").unwrap_or(""), 90), "url": url, "domain": domain(url) }))
                })
                .take(8)
                .collect();
            let out = json!({ "ok": true, "report": cut(&tidy(&report), 6000), "sources": sources, "cached": false });
            write_cache(db, &ck, &out);
            return Ok(out);
        }
        Ok(fail("web research timed out (it needs longer than the answer can wait)"))
    }
    .await;
    result.unwrap_or_else(|e| fail(why(&e, "web research")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    type Calls = Arc<Mutex<Vec<FetchRequest>>>;

    fn fake(body: Value, status: u16) -> (Fetcher, Calls) {
        let calls: Calls = Arc::new(Mutex::new(vec![]));
        let seen = calls.clone();
        let text = body.to_string();
        let f = fetcher_fn(move |r| {
            seen.lock().unwrap().push(r.clone());
            Ok(FetchResponse::new(status, text.clone()))
        });
        (f, calls)
    }

    fn body_of(calls: &Calls, i: usize) -> Value {
        serde_json::from_str(calls.lock().unwrap()[i].body.as_deref().unwrap()).unwrap()
    }

    fn opts(f: &Fetcher) -> WebOpts {
        WebOpts { fetch: Some(f.clone()), keys: Some(vec!["tvly-test".into()]), ..Default::default() }
    }

    fn contains(actual: &Value, expected: &Value) -> bool {
        match (actual, expected) {
            (Value::Object(a), Value::Object(e)) => e.iter().all(|(k, v)| a.get(k).is_some_and(|x| contains(x, v))),
            (Value::Array(a), Value::Array(e)) => a.len() == e.len() && a.iter().zip(e).all(|(x, y)| contains(x, y)),
            _ => actual == expected,
        }
    }

    #[test]
    fn public_url_accepts_public_http_urls_and_adds_https() {
        assert_eq!(public_url("example.am/a").as_deref(), Some("https://example.am/a"));
        assert_eq!(public_url("http://www.parma.am").as_deref(), Some("http://www.parma.am/"));
    }

    #[test]
    fn public_url_rejects_other_schemes_and_private_hosts() {
        for bad in ["file:///etc/passwd", "javascript:alert(1)", "http://localhost:3000", "http://127.0.0.1/x", "http://192.168.1.5", "http://10.0.0.1", "http://169.254.169.254/latest", "http://intranet", "http://nas.local", ""] {
            assert_eq!(public_url(bad), None, "{bad}");
        }
        assert_eq!(public_url_value(&Value::Null), None);
    }

    #[test]
    fn public_url_drops_credentials() {
        assert_eq!(public_url("https://user:pw@example.am/x").as_deref(), Some("https://example.am/x"));
    }

    #[tokio::test]
    async fn extract_sends_urls_and_query_trims_caches_reports_failures() {
        let db = Db::memory();
        let (f, calls) = fake(json!({ "results": [{ "url": "https://www.a.am/p", "raw_content": "Delivery   is free\n\n\n\nover 5000 AMD" }], "failed_results": [{ "url": "https://b.am", "error": "timeout" }] }), 200);
        let o = WebOpts { query: Some("delivery".into()), ..opts(&f) };
        let urls = vec!["https://www.a.am/p".to_string(), "https://b.am".to_string()];
        let a = web_extract(&db, &urls, &o).await;
        assert!(contains(&a, &json!({ "ok": true, "cached": false, "failed": [{ "url": "https://b.am", "error": "timeout" }] })), "{a}");
        assert!(contains(&a["pages"][0], &json!({ "domain": "a.am", "text": "Delivery is free\n\nover 5000 AMD" })));
        assert!(contains(&body_of(&calls, 0), &json!({ "urls": ["https://www.a.am/p", "https://b.am"], "query": "delivery", "chunks_per_source": 3, "extract_depth": "basic" })));
        let b = web_extract(&db, &urls, &o).await;
        assert_eq!(b["cached"], json!(true));
        assert_eq!(calls.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn strips_markdown_images_and_link_targets() {
        let db = Db::memory();
        let (f, _) = fake(json!({ "results": [{ "url": "https://a.am/p", "raw_content": "![logo](https://a.am/l.svg) See [our prices](https://a.am/prices) now" }] }), 200);
        let o = WebOpts { query: Some("strip".into()), ..opts(&f) };
        let r = web_extract(&db, &["https://a.am/p".to_string()], &o).await;
        assert_eq!(r["pages"][0]["text"], json!("See our prices now"));
    }

    #[tokio::test]
    async fn extract_never_asks_for_more_than_3_pages_and_omits_chunks_without_query() {
        let db = Db::memory();
        let (f, calls) = fake(json!({ "results": [] }), 200);
        let urls: Vec<String> = ["https://1.am", "https://2.am", "https://3.am", "https://4.am"].iter().map(|s| s.to_string()).collect();
        web_extract(&db, &urls, &opts(&f)).await;
        let body = body_of(&calls, 0);
        assert_eq!(body["urls"].as_array().unwrap().len(), 3);
        assert!(body.get("chunks_per_source").is_none());
    }

    #[tokio::test]
    async fn crawl_clamps_limit_and_depth_and_stays_on_site() {
        let db = Db::memory();
        let (f, calls) = fake(json!({ "base_url": "shop.am", "results": [{ "url": "https://shop.am/delivery", "raw_content": "Free delivery" }] }), 200);
        let o = WebOpts { instructions: Some("delivery".into()), limit: Some(500.0), depth: Some(9.0), ..opts(&f) };
        let r = web_crawl(&db, "https://shop.am", &o).await;
        assert!(contains(&r, &json!({ "ok": true, "base_url": "shop.am" })));
        assert!(contains(&body_of(&calls, 0), &json!({ "url": "https://shop.am", "limit": 8, "max_depth": 2, "allow_external": false, "instructions": "delivery", "chunks_per_source": 2 })));
    }

    #[tokio::test]
    async fn map_returns_urls_and_total() {
        let db = Db::memory();
        let (f, _) = fake(json!({ "base_url": "shop.am", "results": ["https://shop.am/a", "https://shop.am/b"] }), 200);
        let o = WebOpts { limit: Some(1.0), ..opts(&f) };
        let r = web_map(&db, "https://shop.am", &o).await;
        assert!(contains(&r, &json!({ "ok": true, "urls": ["https://shop.am/a"], "total": 2 })));
    }

    #[tokio::test]
    async fn research_creates_task_polls_through_202_and_returns_report() {
        let db = Db::memory();
        let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
        let s = seen.clone();
        let f = fetcher_fn(move |r| {
            let mut s = s.lock().unwrap();
            s.push(format!("{} {}", r.method, r.url.replace("https://api.tavily.com", "")));
            if r.method == "POST" {
                return Ok(FetchResponse::new(201, json!({ "request_id": "r1", "status": "pending" }).to_string()));
            }
            Ok(if s.iter().filter(|x| x.starts_with("GET")).count() < 2 {
                FetchResponse::new(202, json!({ "status": "in_progress" }).to_string())
            } else {
                FetchResponse::new(200, json!({ "status": "completed", "content": "Report [1]", "sources": [{ "title": "T", "url": "https://x.com/1" }] }).to_string())
            })
        });
        let o = WebOpts { poll_ms: Some(1), ..opts(&f) };
        let r = web_research(&db, "how do bank transfers to Georgia compare", &o).await;
        assert!(contains(&r, &json!({ "ok": true, "report": "Report [1]" })), "{r}");
        assert_eq!(r["sources"][0]["domain"], json!("x.com"));
        assert_eq!(*seen.lock().unwrap(), vec!["POST /research", "GET /research/r1", "GET /research/r1"]);
    }

    #[tokio::test]
    async fn research_reports_failed_task_and_timeout() {
        let db = Db::memory();
        let failed = fetcher_fn(|r| Ok(if r.method == "POST" { FetchResponse::new(200, r#"{"request_id":"r2"}"#) } else { FetchResponse::new(200, r#"{"status":"failed"}"#) }));
        let r = web_research(&db, "a question that fails", &WebOpts { poll_ms: Some(1), ..opts(&failed) }).await;
        assert_eq!(r["ok"], json!(false));
        assert!(r["reason"].as_str().unwrap().contains("failed"));
        let slow = fetcher_fn(|r| Ok(if r.method == "POST" { FetchResponse::new(200, r#"{"request_id":"r3"}"#) } else { FetchResponse::new(202, r#"{"status":"pending"}"#) }));
        let r = web_research(&db, "a question that is slow", &WebOpts { poll_ms: Some(1), wait_ms: Some(20), ..opts(&slow) }).await;
        assert_eq!(r["ok"], json!(false));
        assert!(r["reason"].as_str().unwrap().contains("timed out"));
    }

    #[tokio::test]
    async fn without_a_key_every_function_answers_not_configured_without_network() {
        let db = Db::memory();
        let (f, calls) = fake(json!({}), 200);
        let o = WebOpts { fetch: Some(f), keys: Some(vec![]), ..Default::default() };
        let results = [
            web_search(&db, "q", &o).await,
            web_extract(&db, &["https://a.am".to_string()], &o).await,
            web_crawl(&db, "https://a.am", &o).await,
            web_map(&db, "https://a.am", &o).await,
            web_research(&db, "long question here", &o).await,
        ];
        for r in results {
            assert_eq!(r["ok"], json!(false));
            assert!(r["reason"].as_str().unwrap().contains("not configured"));
        }
        assert!(calls.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn search_options_change_request_and_cache_key() {
        let db = Db::memory();
        let (f, calls) = fake(json!({ "results": [] }), 200);
        web_search(&db, "bank news", &opts(&f)).await;
        web_search(&db, "bank news", &WebOpts { topic: Some("news".into()), time_range: Some("week".into()), ..opts(&f) }).await;
        assert_eq!(calls.lock().unwrap().len(), 2);
        assert!(contains(&body_of(&calls, 1), &json!({ "topic": "news", "time_range": "week" })));
        assert!(body_of(&calls, 0).get("topic").is_none());
    }

    #[tokio::test]
    async fn failures_come_back_as_reasons_and_keys_rotate_on_auth_errors() {
        let db = Db::memory();
        let (f, _) = fake(json!({}), 500);
        let r = web_search(&db, "anything at all", &opts(&f)).await;
        assert_eq!(r, json!({ "ok": false, "reason": "web search failed (HTTP 500)" }));
        let (f, calls) = fake(json!({}), 432);
        let o = WebOpts { keys: Some(vec!["k1".into(), "k2".into()]), ..opts(&f) };
        web_search(&db, "rotation", &o).await;
        let auth: HashSet<String> = calls.lock().unwrap().iter().map(|c| c.header("authorization").unwrap().to_string()).collect();
        assert_eq!(auth, HashSet::from(["Bearer k1".to_string(), "Bearer k2".to_string()]));
        let down = fetcher_fn(|_| Err(anyhow!("timeout")));
        assert_eq!(web_map(&db, "https://down.am", &opts(&down)).await["reason"], json!("web map failed (timeout)"));
    }

    #[test]
    fn cut_counts_utf16_and_marks_the_cut() {
        assert_eq!(cut("abc", 5), "abc");
        assert_eq!(cut("abc def", 4), "abc…");
        assert_eq!(cut(&"x".repeat(9000), 4000).chars().count(), 4001);
    }
}
