use crate::db::Db;
use crate::jobs;
use crate::ops;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::broadcast::error::RecvError;

const DATA_TTL: Duration = Duration::from_secs(30);

static DATA: LazyLock<Mutex<Option<(Instant, Value)>>> = LazyLock::new(|| Mutex::new(None));

fn data_section(db: &Db) -> Value {
    if let Some((at, v)) = DATA.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if at.elapsed() < DATA_TTL {
            return v.clone();
        }
    }
    let c = db.conn();
    let stores: Vec<Value> = c
        .prepare("SELECT store, COUNT(*), SUM(unit_price IS NOT NULL), MAX(scraped_at) FROM products GROUP BY store ORDER BY store")
        .and_then(|mut st| {
            st.query_map([], |r| Ok(json!({"store": r.get::<_, String>(0)?, "products": r.get::<_, i64>(1)?, "priced": r.get::<_, i64>(2)?, "newest": r.get::<_, String>(3)?})))
                .map(|it| it.filter_map(Result::ok).collect())
        })
        .unwrap_or_default();
    let one = |sql: &str| -> Value { c.query_row(sql, [], |r| r.get::<_, Option<String>>(0)).ok().flatten().map(Value::from).unwrap_or(Value::Null) };
    let count = |sql: &str| -> i64 { c.query_row(sql, [], |r| r.get(0)).unwrap_or(0) };
    let size = std::fs::metadata(crate::config::db_path()).map(|m| m.len()).unwrap_or(0);
    let v = json!({
        "stores": stores,
        "rates": {"quotes": count("SELECT COUNT(*) FROM rates"), "providers": count("SELECT COUNT(DISTINCT provider) FROM rates"), "newest": one("SELECT MAX(scraped_at) FROM rates")},
        "central_bank": {"date": one("SELECT MAX(date) FROM cba_rates"), "scraped": one("SELECT MAX(scraped_at) FROM cba_rates")},
        "locations": {"stores": count("SELECT COUNT(*) FROM branches"), "banks": count("SELECT COUNT(*) FROM org_branches")},
        "snapshots": count("SELECT COUNT(*) FROM rate_snapshots"),
        "taxi_quotes": count("SELECT COUNT(*) FROM taxi_quotes"),
        "size_bytes": size,
    });
    *DATA.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), v.clone()));
    v
}

fn services() -> Vec<Value> {
    let set = |k: &str| crate::config::env(k).is_some();
    let tavily = crate::web::tavily::tavily_keys().len();
    let speeds = crate::agent::llm::speeds_available();
    vec![
        json!({"name": "Ultrafast model", "on": speeds.contains(&"ultrafast"), "detail": if speeds.contains(&"ultrafast") { "Kimi K3.1 Pro on Modal" } else { "Add LLM_BASE_URL and LLM_API_KEY" }}),
        json!({"name": "Standard model", "on": true, "detail": "Kimi K3.1 Pro on NVIDIA NIM"}),
        json!({"name": "Prompt suggestions", "on": true, "detail": if crate::suggest::dedicated() { crate::suggest::model_name() } else { format!("{} (set SUGGEST_BASE_URL for {})", crate::suggest::model_name(), crate::suggest::DEFAULT_MODEL) }}),
        json!({"name": "Web search", "on": tavily > 0, "detail": if tavily > 0 { format!("Tavily, {tavily} key{}", if tavily == 1 { "" } else { "s" }) } else { "Add TAVILY_API_KEY".into() }}),
        json!({"name": "Live traffic", "on": set("MAPBOX_TOKEN"), "detail": if set("MAPBOX_TOKEN") { "Mapbox" } else { "Add MAPBOX_TOKEN" }}),
        json!({"name": "Read aloud", "on": crate::tts::configured(), "detail": if crate::tts::configured() { "ElevenLabs" } else { "Add ELEVENLABS_API_KEY" }}),
    ]
}

pub fn full_snapshot(db: &Db) -> Value {
    let now = jobs::now_ms();
    let mut v = ops::snapshot();
    let port = std::env::var("PORT").ok().and_then(|p| p.trim().parse::<u16>().ok()).unwrap_or(4000);
    if let Some(o) = v.as_object_mut() {
        o.insert("now".into(), json!(now));
        o.insert("port".into(), json!(port));
        o.insert("scheduler".into(), jobs::scheduler_view());
        o.insert("jobs".into(), Value::Array(jobs::view(now)));
        o.insert("data".into(), data_section(db));
        o.insert("services".into(), Value::Array(services()));
    }
    v
}

fn frame(kind: &str, data: &str) -> Bytes {
    Bytes::from(format!("event: {kind}\ndata: {data}\n\n"))
}

async fn state(State(db): State<Db>) -> Response {
    let db2 = db.clone();
    match tokio::task::spawn_blocking(move || full_snapshot(&db2)).await {
        Ok(v) => Json(v).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": "Could not read the server state."}))).into_response(),
    }
}

async fn history(State(db): State<Db>, Query(q): Query<HashMap<String, String>>) -> Response {
    let limit = q.get("limit").and_then(|l| l.parse::<i64>().ok()).unwrap_or(30);
    Json(json!({"runs": jobs::history(&db, limit)})).into_response()
}

async fn run_job(Path(name): Path<String>) -> Response {
    match jobs::start(&name, "manual") {
        Ok(()) => (StatusCode::ACCEPTED, Json(json!({"ok": true}))).into_response(),
        Err(e) if e == "Unknown job" => (StatusCode::NOT_FOUND, Json(json!({"error": e}))).into_response(),
        Err(e) => (StatusCode::CONFLICT, Json(json!({"error": e}))).into_response(),
    }
}

async fn stream(State(db): State<Db>) -> Response {
    let mut rx = ops::subscribe();
    let db2 = db.clone();
    let body = async_stream::stream! {
        let first = tokio::task::spawn_blocking({
            let db = db2.clone();
            move || json!({"logs": ops::recent_logs(400), "state": full_snapshot(&db)})
        })
        .await
        .unwrap_or(Value::Null);
        yield Ok::<Bytes, Infallible>(frame("hello", &first.to_string()));
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        tick.tick().await;
        loop {
            tokio::select! {
                _ = tick.tick() => {
                    let snap = tokio::task::spawn_blocking({
                        let db = db2.clone();
                        move || full_snapshot(&db)
                    })
                    .await
                    .unwrap_or(Value::Null);
                    yield Ok(frame("state", &snap.to_string()));
                }
                msg = rx.recv() => match msg {
                    Ok((kind, data)) => yield Ok(frame(kind, &data)),
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => break,
                },
            }
        }
    };
    let mut res = Response::new(axum::body::Body::from_stream(body));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/event-stream; charset=utf-8"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache, no-transform"));
    h.insert("x-accel-buffering", HeaderValue::from_static("no"));
    res
}

pub fn routes(db: Db) -> Router {
    Router::new()
        .route("/api/ops/state", get(state))
        .route("/api/ops/stream", get(stream))
        .route("/api/ops/history", get(history))
        .route("/api/ops/jobs/{name}/run", post(run_job))
        .with_state(db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn call(app: Router, method: &str, uri: &str) -> (StatusCode, Value) {
        let res = app.oneshot(Request::builder().method(method).uri(uri).body(Body::empty()).unwrap()).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn state_reports_jobs_stats_data_and_services() {
        let db = Db::memory();
        let (status, v) = call(routes(db), "GET", "/api/ops/state").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["jobs"].as_array().unwrap().len(), jobs::JOBS.len());
        assert_eq!(v["http"]["per_minute"]["requests"].as_array().unwrap().len(), 60);
        assert!(v["services"].as_array().unwrap().len() >= 4);
        assert!(v["data"]["stores"].is_array());
        assert!(v["scheduler"]["running"].is_boolean());
        assert!(v["uptime_s"].is_u64());
    }

    #[tokio::test]
    async fn an_unknown_job_is_a_404_and_history_is_a_list() {
        let db = Db::memory();
        let (status, v) = call(routes(db.clone()), "POST", "/api/ops/jobs/nope/run").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(v["error"], "Unknown job");
        let (status, v) = call(routes(db), "GET", "/api/ops/history?limit=5").await;
        assert_eq!(status, StatusCode::OK);
        assert!(v["runs"].is_array());
    }

    #[test]
    fn services_never_expose_key_values() {
        let text = serde_json::to_string(&services()).unwrap();
        for k in ["TAVILY_API_KEY", "LLM_API_KEY", "ELEVENLABS_API_KEY", "MAPBOX_TOKEN"] {
            if let Some(v) = crate::config::env(k) {
                assert!(!text.contains(&v), "{k} value leaked");
            }
        }
    }
}
