use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use serde_json::json;
use std::collections::{HashMap, VecDeque};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Public(pub bool);

const WINDOW: Duration = Duration::from_secs(600);
const DEFAULT_ORIGINS: [&str; 2] = ["http://localhost:3000", "http://127.0.0.1:3000"];

static HITS: LazyLock<Mutex<HashMap<(String, &'static str), VecDeque<Instant>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn is_public(headers: &HeaderMap) -> bool {
    std::env::var("CORRO_PUBLIC").is_ok_and(|v| v == "1") || headers.contains_key("x-forwarded-for") || headers.contains_key("cf-connecting-ip")
}

pub fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("cf-connecting-ip")
        .and_then(|v| v.to_str().ok())
        .or_else(|| headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()).and_then(|v| v.split(',').next()))
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "local".into())
}

pub fn blocked(path: &str) -> bool {
    path.starts_with("/api/db/")
        || path.starts_with("/api/ops/")
        || path.starts_with("/api/tool/")
        || path == "/api/chat"
        || (path.starts_with("/api/plugins/") && (path.ends_with("/connect") || path.ends_with("/disconnect")))
        || path.starts_with("/api/plugins/yerevan-city/login")
        || path == "/api/plugins/yerevan-city/cart"
}

pub fn limit_for(path: &str) -> (&'static str, usize) {
    match path {
        "/api/chat/stream" => ("chat", 20),
        "/api/taxi/quote" => ("quote", 10),
        "/api/tts" => ("tts", 15),
        "/api/suggest" => ("suggest", 30),
        _ => ("other", 300),
    }
}

pub fn allow(ip: &str, bucket: &'static str, max: usize, now: Instant) -> bool {
    let mut hits = HITS.lock().unwrap_or_else(|e| e.into_inner());
    let q = hits.entry((ip.to_string(), bucket)).or_default();
    while q.front().is_some_and(|t| now.duration_since(*t) >= WINDOW) {
        q.pop_front();
    }
    if q.len() >= max {
        return false;
    }
    q.push_back(now);
    true
}

pub fn allowed_origins() -> Vec<String> {
    match std::env::var("CORS_ORIGIN") {
        Ok(v) if !v.trim().is_empty() => v.split(',').map(|s| s.trim().trim_end_matches('/').to_string()).filter(|s| !s.is_empty()).collect(),
        _ => DEFAULT_ORIGINS.iter().map(|s| s.to_string()).collect(),
    }
}

pub fn cors_origin(headers: &HeaderMap, public: bool) -> Option<String> {
    let configured = std::env::var("CORS_ORIGIN").ok().filter(|v| !v.trim().is_empty());
    if !public && configured.is_none() {
        return Some("*".into());
    }
    if configured.as_deref() == Some("*") {
        return Some("*".into());
    }
    let origin = headers.get("origin").and_then(|v| v.to_str().ok())?.trim_end_matches('/').to_string();
    allowed_origins().into_iter().find(|o| *o == origin)
}

fn deny(status: StatusCode, msg: &str) -> Response {
    let mut r = Response::new(Body::from(json!({"error": msg}).to_string()));
    *r.status_mut() = status;
    r.headers_mut().insert("content-type", "application/json; charset=utf-8".parse().unwrap());
    r
}

pub async fn gate(mut req: Request, next: Next) -> Response {
    let public = is_public(req.headers());
    req.extensions_mut().insert(Public(public));
    if public && req.method() != axum::http::Method::OPTIONS {
        let path = req.uri().path().to_string();
        if blocked(&path) {
            return deny(StatusCode::FORBIDDEN, "Not available on the public server.");
        }
        let (bucket, max) = limit_for(&path);
        if !allow(&client_ip(req.headers()), bucket, max, Instant::now()) {
            return deny(StatusCode::TOO_MANY_REQUESTS, "Too many requests. Try again in a few minutes.");
        }
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_requests_lose_the_admin_routes() {
        for p in ["/api/db/summary", "/api/ops/state", "/api/ops/stream", "/api/ops/jobs/parma/run", "/api/tool/find_product", "/api/chat", "/api/plugins/yerevan-aqi/connect", "/api/plugins/yerevan-aqi/disconnect", "/api/plugins/yerevan-city/login", "/api/plugins/yerevan-city/login/confirm", "/api/plugins/yerevan-city/cart"] {
            assert!(blocked(p), "{p}");
        }
        for p in ["/api/health", "/api/city/products", "/api/tools", "/api/chat/stream", "/api/plugins", "/api/plugins/yerevan-city/session", "/api/taxi/quote", "/api/tts", "/api/suggest", "/"] {
            assert!(!blocked(p), "{p}");
        }
    }

    #[test]
    fn rate_limit_is_per_ip_and_per_bucket_and_slides() {
        let t0 = Instant::now();
        for _ in 0..20 {
            assert!(allow("1.1.1.1", "chat", 20, t0));
        }
        assert!(!allow("1.1.1.1", "chat", 20, t0));
        assert!(allow("2.2.2.2", "chat", 20, t0));
        assert!(allow("1.1.1.1", "quote", 10, t0));
        assert!(allow("1.1.1.1", "chat", 20, t0 + WINDOW));
    }

    #[test]
    fn forwarded_requests_are_public_and_keep_the_visitor_ip() {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", "198.51.100.7, 10.0.0.1".parse().unwrap());
        assert!(is_public(&h));
        assert_eq!(client_ip(&h), "198.51.100.7");
    }

    #[test]
    fn tunnel_header_marks_a_request_public() {
        let mut h = HeaderMap::new();
        assert!(!is_public(&h));
        h.insert("cf-connecting-ip", "203.0.113.9".parse().unwrap());
        assert!(is_public(&h));
        assert_eq!(client_ip(&h), "203.0.113.9");
    }
}
