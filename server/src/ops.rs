use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::Instant;
use tokio::sync::broadcast;

pub const LOG_CAP: usize = 1000;
const WINDOW_MIN: i64 = 60;
const BUCKET_CAP: usize = 180;
const LATENCY_SAMPLES: usize = 300;

#[derive(Clone)]
pub struct LogLine {
    pub id: u64,
    pub at: String,
    pub level: &'static str,
    pub source: String,
    pub msg: String,
}

impl LogLine {
    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "at": self.at, "level": self.level, "source": self.source, "msg": self.msg})
    }
}

#[derive(Clone, Copy, Default)]
struct Bucket {
    minute: i64,
    requests: u32,
    errors: u32,
    chats: u32,
}

#[derive(Default)]
struct Totals {
    count: u64,
    errors: u64,
    ms: u64,
}

#[derive(Default)]
struct Chats {
    started: u64,
    done: u64,
    failed: u64,
    cancelled: u64,
    ms: u64,
    steps: u64,
}

#[derive(Default)]
struct Inner {
    logs: VecDeque<LogLine>,
    buckets: VecDeque<Bucket>,
    latencies: VecDeque<u32>,
    routes: HashMap<String, Totals>,
    tools: HashMap<String, Totals>,
    chats: Chats,
    requests: u64,
    errors: u64,
    public: u64,
    tunnel: Option<String>,
}

impl Inner {
    fn bucket(&mut self, minute: i64) -> &mut Bucket {
        if self.buckets.back().is_none_or(|b| b.minute != minute) {
            self.buckets.push_back(Bucket { minute, ..Default::default() });
            while self.buckets.len() > BUCKET_CAP {
                self.buckets.pop_front();
            }
        }
        self.buckets.back_mut().expect("bucket just pushed")
    }

    fn add_request(&mut self, minute: i64, route: &str, status: u16, ms: u64, public: bool, timed: bool) {
        let failed = status >= 500;
        self.requests += 1;
        if failed {
            self.errors += 1;
        }
        if public {
            self.public += 1;
        }
        let b = self.bucket(minute);
        b.requests += 1;
        if failed {
            b.errors += 1;
        }
        let r = self.routes.entry(route.to_string()).or_default();
        r.count += 1;
        r.ms += ms;
        if failed {
            r.errors += 1;
        }
        if timed {
            self.latencies.push_back(ms.min(u32::MAX as u64) as u32);
            while self.latencies.len() > LATENCY_SAMPLES {
                self.latencies.pop_front();
            }
        }
    }

    fn series(&self, now_min: i64) -> (Vec<u32>, Vec<u32>, Vec<u32>) {
        let mut req = vec![0u32; WINDOW_MIN as usize];
        let mut err = req.clone();
        let mut chat = req.clone();
        for b in &self.buckets {
            let age = now_min - b.minute;
            if (0..WINDOW_MIN).contains(&age) {
                let i = (WINDOW_MIN - 1 - age) as usize;
                req[i] += b.requests;
                err[i] += b.errors;
                chat[i] += b.chats;
            }
        }
        (req, err, chat)
    }
}

struct Ops {
    inner: Mutex<Inner>,
    tx: broadcast::Sender<(&'static str, String)>,
    started: Instant,
    started_at: String,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

static OPS: LazyLock<Ops> = LazyLock::new(|| Ops {
    inner: Mutex::new(Inner::default()),
    tx: broadcast::channel(512).0,
    started: Instant::now(),
    started_at: crate::db::now_ms(),
});

fn lock() -> MutexGuard<'static, Inner> {
    OPS.inner.lock().unwrap_or_else(|e| e.into_inner())
}

fn minute_now() -> i64 {
    chrono::Utc::now().timestamp() / 60
}

pub fn start_clock() {
    LazyLock::force(&OPS);
}

pub fn publish(kind: &'static str, data: Value) {
    let _ = OPS.tx.send((kind, data.to_string()));
}

pub fn subscribe() -> broadcast::Receiver<(&'static str, String)> {
    OPS.tx.subscribe()
}

pub fn log(level: &'static str, source: &str, msg: impl Into<String>) {
    let msg = msg.into();
    let at = crate::db::now_ms();
    if level == "info" {
        println!("{at} {source}: {msg}");
    } else {
        eprintln!("{at} {level} {source}: {msg}");
    }
    let line = LogLine { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), at, level, source: source.to_string(), msg };
    let json = line.to_json();
    {
        let mut g = lock();
        g.logs.push_back(line);
        while g.logs.len() > LOG_CAP {
            g.logs.pop_front();
        }
    }
    publish("log", json);
}

pub fn info(source: &str, msg: impl Into<String>) {
    log("info", source, msg);
}

pub fn warn(source: &str, msg: impl Into<String>) {
    log("warn", source, msg);
}

pub fn error(source: &str, msg: impl Into<String>) {
    log("error", source, msg);
}

pub fn recent_logs(n: usize) -> Vec<Value> {
    let g = lock();
    let skip = g.logs.len().saturating_sub(n);
    g.logs.iter().skip(skip).map(LogLine::to_json).collect()
}

pub fn set_tunnel(url: Option<String>) {
    lock().tunnel = url;
}

pub fn record_request(route: &str, status: u16, ms: u64, public: bool, timed: bool) {
    lock().add_request(minute_now(), route, status, ms, public, timed);
}

pub fn record_tool(name: &str, ms: u64, failed: bool) {
    let mut g = lock();
    let t = g.tools.entry(name.to_string()).or_default();
    t.count += 1;
    t.ms += ms;
    if failed {
        t.errors += 1;
    }
}

pub fn chat_started() {
    let mut g = lock();
    g.chats.started += 1;
    let m = minute_now();
    g.bucket(m).chats += 1;
}

pub fn chat_done(ms: u64, steps: usize) {
    let mut g = lock();
    g.chats.done += 1;
    g.chats.ms += ms;
    g.chats.steps += steps as u64;
}

pub fn chat_failed() {
    lock().chats.failed += 1;
}

pub fn chat_cancelled() {
    lock().chats.cancelled += 1;
}

pub fn percentile(sorted: &[u32], p: f64) -> Option<u32> {
    if sorted.is_empty() {
        return None;
    }
    let i = ((p / 100.0) * (sorted.len() - 1) as f64).round() as usize;
    sorted.get(i.min(sorted.len() - 1)).copied()
}

pub fn route_key(path: &str) -> String {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    match parts.as_slice() {
        ["api", "tool", _] => "/api/tool/:name".into(),
        ["api", "plugins", id, rest @ ..] if *id != "yerevan-city" => {
            if rest.is_empty() {
                path.to_string()
            } else {
                format!("/api/plugins/:id/{}", rest.join("/"))
            }
        }
        _ => path.trim_end_matches('/').to_string(),
    }
}

pub fn snapshot() -> Value {
    let g = lock();
    let now_min = minute_now();
    let (req, err, chat) = g.series(now_min);
    let mut sorted: Vec<u32> = g.latencies.iter().copied().collect();
    sorted.sort_unstable();
    let mut routes: Vec<(&String, &Totals)> = g.routes.iter().collect();
    routes.sort_by(|a, b| b.1.count.cmp(&a.1.count).then(a.0.cmp(b.0)));
    let mut tools: Vec<(&String, &Totals)> = g.tools.iter().collect();
    tools.sort_by(|a, b| b.1.count.cmp(&a.1.count).then(a.0.cmp(b.0)));
    let c = &g.chats;
    let finished = c.done.max(1);
    let active = c.started.saturating_sub(c.done + c.failed + c.cancelled);
    json!({
        "started_at": OPS.started_at,
        "uptime_s": OPS.started.elapsed().as_secs(),
        "version": env!("CARGO_PKG_VERSION"),
        "tunnel": g.tunnel,
        "http": {
            "total": g.requests,
            "errors": g.errors,
            "public": g.public,
            "p50_ms": percentile(&sorted, 50.0),
            "p95_ms": percentile(&sorted, 95.0),
            "samples": sorted.len(),
            "per_minute": {"requests": req, "errors": err, "chats": chat},
            "last_hour": {"requests": req.iter().sum::<u32>(), "errors": err.iter().sum::<u32>(), "chats": chat.iter().sum::<u32>()},
        },
        "routes": routes.iter().take(8).map(|(k, t)| json!({"route": k, "count": t.count, "errors": t.errors, "avg_ms": t.ms / t.count.max(1)})).collect::<Vec<_>>(),
        "chat": {
            "started": c.started, "done": c.done, "failed": c.failed, "cancelled": c.cancelled, "active": active,
            "avg_ms": if c.done == 0 { Value::Null } else { json!(c.ms / finished) },
            "avg_steps": if c.done == 0 { Value::Null } else { json!((c.steps as f64 / finished as f64 * 10.0).round() / 10.0) },
        },
        "tools": tools.iter().take(10).map(|(k, t)| json!({"name": k, "calls": t.count, "errors": t.errors, "avg_ms": t.ms / t.count.max(1)})).collect::<Vec<_>>(),
    })
}

pub async fn track(req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    if !path.starts_with("/api/") || path.starts_with("/api/ops") {
        return next.run(req).await;
    }
    let public = crate::gate::is_public(req.headers());
    let began = Instant::now();
    let res = next.run(req).await;
    let status = res.status().as_u16();
    let ms = began.elapsed().as_millis() as u64;
    let route = route_key(&path);
    record_request(&route, status, ms, public, path != "/api/chat/stream");
    if status >= 500 {
        warn("http", format!("{route} answered {status} in {ms} ms"));
    } else if status == 429 {
        warn("http", format!("{route} rate limited a public visitor"));
    } else if status == 403 && public {
        warn("http", format!("{route} refused a public visitor"));
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentile_picks_the_nearest_rank() {
        assert_eq!(percentile(&[], 50.0), None);
        assert_eq!(percentile(&[7], 95.0), Some(7));
        let v: Vec<u32> = (1..=100).collect();
        assert_eq!(percentile(&v, 50.0), Some(51));
        assert_eq!(percentile(&v, 95.0), Some(95));
        assert_eq!(percentile(&v, 100.0), Some(100));
    }

    #[test]
    fn route_keys_group_dynamic_segments() {
        assert_eq!(route_key("/api/tool/find_product"), "/api/tool/:name");
        assert_eq!(route_key("/api/plugins/yerevan-aqi/connect"), "/api/plugins/:id/connect");
        assert_eq!(route_key("/api/plugins/yerevan-city/cart"), "/api/plugins/yerevan-city/cart");
        assert_eq!(route_key("/api/plugins"), "/api/plugins");
        assert_eq!(route_key("/api/health/"), "/api/health");
    }

    #[test]
    fn series_is_aligned_to_the_current_minute_and_drops_old_buckets() {
        let mut i = Inner::default();
        i.add_request(1000, "/api/health", 200, 3, false, true);
        i.add_request(1000, "/api/health", 500, 9, true, true);
        i.add_request(990, "/api/health", 200, 1, false, true);
        i.add_request(900, "/api/health", 200, 1, false, true);
        let (req, err, _) = i.series(1000);
        assert_eq!(req.len(), 60);
        assert_eq!(req[59], 2);
        assert_eq!(err[59], 1);
        assert_eq!(req[49], 1);
        assert_eq!(req.iter().sum::<u32>(), 3);
        assert_eq!(i.requests, 4);
        assert_eq!(i.errors, 1);
        assert_eq!(i.public, 1);
    }

    #[test]
    fn streaming_requests_are_counted_but_not_timed() {
        let mut i = Inner::default();
        i.add_request(5, "/api/chat/stream", 200, 2, false, false);
        i.add_request(5, "/api/health", 200, 4, false, true);
        assert_eq!(i.requests, 2);
        assert_eq!(i.latencies.len(), 1);
    }

    #[test]
    fn latency_samples_and_buckets_are_capped() {
        let mut i = Inner::default();
        for n in 0..(LATENCY_SAMPLES as i64 + 50) {
            i.add_request(n, "/api/health", 200, 1, false, true);
        }
        assert_eq!(i.latencies.len(), LATENCY_SAMPLES);
        assert_eq!(i.buckets.len(), BUCKET_CAP);
    }

    #[test]
    fn the_log_keeps_only_the_newest_lines_and_numbers_them() {
        for n in 0..(LOG_CAP + 25) {
            log("info", "test", format!("line {n}"));
        }
        let lines = recent_logs(LOG_CAP + 100);
        assert!(lines.len() <= LOG_CAP);
        let mine: Vec<&Value> = lines.iter().filter(|l| l["source"] == "test").collect();
        assert_eq!(mine.last().unwrap()["msg"], format!("line {}", LOG_CAP + 24));
        let ids: Vec<u64> = lines.iter().map(|l| l["id"].as_u64().unwrap()).collect();
        assert!(ids.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(recent_logs(3).len(), 3);
    }
}
