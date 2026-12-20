use crate::agent::agent::{run_agent, AgentResult, ChatTurn};
use crate::agent::context::parse_context;
use crate::agent::llm::{speeds_available, Effort, LlmError, Speed};
use crate::agent::stream::{run_agent_stream, AgentEvent, Emit, StreamOpts};
use crate::agent::tools::{js_truthy, js_number, run_tool, to_js_json, utf16_slice, TOOL_DEFS};
use crate::db::Db;
use crate::plugins::city::{card_getter, clean_ids, product_cards, city_confirm_code, city_fill_cart, city_request_code, city_status, clean_lines, now_ms, sms_allowed, valid_code, valid_phone};
use crate::plugins::host::{plugin_host, PluginHost, PluginStatus};
use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::handler::HandlerWithoutStateExt;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use futures::future::BoxFuture;
use futures::StreamExt;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use tokio_util::sync::CancellationToken;
use tower_http::services::ServeDir;

pub const MAX_IMAGES: usize = 3;
pub const SMALL_LIMIT: usize = 20 * 1024;
pub const BIG_LIMIT: usize = 9 * 1024 * 1024;
pub const TTS_LIMIT: usize = 64 * 1024;

static IMAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^data:image/(?:jpeg|png|webp);base64,[A-Za-z0-9+/]+={0,2}$").unwrap());

pub fn clean_images(raw: &Value) -> Vec<String> {
    raw.as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter_map(|u| u.as_str())
        .filter(|u| u.encode_utf16().count() <= 2_500_000 && IMAGE.is_match(u))
        .take(MAX_IMAGES)
        .map(String::from)
        .collect()
}

pub fn clean_plugin_ids(raw: &Value, host: &PluginHost) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for x in raw.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        if let Some(s) = x.as_str() {
            if host.has(s) && !out.iter().any(|o| o == s) {
                out.push(s.to_string());
            }
        }
    }
    out
}

pub fn clean_messages(raw: &Value) -> Vec<ChatTurn> {
    let kept: Vec<&Value> = raw
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter(|m| {
            let role = m.get("role").and_then(|r| r.as_str());
            (role == Some("user") || role == Some("assistant")) && m.get("content").and_then(|c| c.as_str()).is_some_and(|c| !c.trim().is_empty())
        })
        .collect();
    let last = kept.len().saturating_sub(1);
    kept.iter()
        .enumerate()
        .map(|(i, m)| {
            let role = m.get("role").and_then(|r| r.as_str()).unwrap_or("user").to_string();
            let images = if role == "user" && i == last { clean_images(m.get("images").unwrap_or(&Value::Null)) } else { vec![] };
            ChatTurn { role, content: utf16_slice(m.get("content").and_then(|c| c.as_str()).unwrap_or(""), 1000), images }
        })
        .collect()
}

pub fn messages_json(messages: &[ChatTurn]) -> Value {
    Value::Array(
        messages
            .iter()
            .map(|m| {
                let mut o = Map::new();
                o.insert("role".into(), json!(m.role));
                o.insert("content".into(), json!(m.content));
                if !m.images.is_empty() {
                    o.insert("images".into(), json!(m.images));
                }
                Value::Object(o)
            })
            .collect(),
    )
}

pub type AgentRunner = Arc<dyn Fn(Db, Vec<ChatTurn>) -> BoxFuture<'static, Result<AgentResult, LlmError>> + Send + Sync>;
pub type StreamRunner = Arc<dyn Fn(Db, Vec<ChatTurn>, Emit, StreamOpts) -> BoxFuture<'static, ()> + Send + Sync>;

pub fn default_agent() -> AgentRunner {
    Arc::new(|db: Db, messages: Vec<ChatTurn>| Box::pin(async move { run_agent(&db, &messages, None, None).await }))
}

pub fn default_stream() -> StreamRunner {
    Arc::new(|db: Db, messages: Vec<ChatTurn>, emit: Emit, opts: StreamOpts| Box::pin(async move { run_agent_stream(&db, &messages, emit, opts).await }))
}

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub agent: AgentRunner,
    pub stream: StreamRunner,
    pub host: Arc<PluginHost>,
}

pub fn json_response(status: StatusCode, v: &Value) -> Response {
    let mut res = Response::new(Body::from(to_js_json(v)));
    *res.status_mut() = status;
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json; charset=utf-8"));
    res
}

fn ok_json(v: &Value) -> Response {
    json_response(StatusCode::OK, v)
}

fn error_json(status: u16, message: &str) -> Response {
    json_response(StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR), &json!({"error": message}))
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

pub fn html_error(status: StatusCode, text: &str) -> Response {
    let body = format!("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>Error</title>\n</head>\n<body>\n<pre>{}</pre>\n</body>\n</html>\n", escape_html(text));
    let mut res = Response::new(Body::from(body));
    *res.status_mut() = status;
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    h.insert("content-security-policy", HeaderValue::from_static("default-src 'none'"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    res
}

fn is_json_type(headers: &HeaderMap) -> bool {
    let Some(ct) = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()) else { return false };
    let mime = ct.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    mime == "application/json" || (mime.starts_with("application/") && mime.ends_with("+json"))
}

fn has_body(headers: &HeaderMap) -> bool {
    headers.contains_key(header::TRANSFER_ENCODING) || headers.get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).is_some_and(|v| v.trim() != "0")
}

async fn read_json(req: Request, limit: usize) -> Result<Value, Response> {
    let (parts, body) = req.into_parts();
    if !is_json_type(&parts.headers) {
        return Ok(Value::Null);
    }
    let declared = parts.headers.get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<usize>().ok());
    if declared.is_some_and(|n| n > limit) {
        return Err(html_error(StatusCode::PAYLOAD_TOO_LARGE, "PayloadTooLargeError: request entity too large"));
    }
    let bytes: Bytes = match axum::body::to_bytes(body, limit).await {
        Ok(b) => b,
        Err(_) => return Err(html_error(StatusCode::PAYLOAD_TOO_LARGE, "PayloadTooLargeError: request entity too large")),
    };
    if bytes.is_empty() && !has_body(&parts.headers) {
        return Ok(Value::Null);
    }
    let text = String::from_utf8_lossy(&bytes);
    let first = text.trim_start_matches([' ', '\t', '\n', '\r']).chars().next();
    if text.trim().is_empty() {
        return Ok(json!({}));
    }
    if first != Some('{') && first != Some('[') {
        return Err(html_error(StatusCode::BAD_REQUEST, &format!("SyntaxError: Unexpected token '{}', \"{}\" is not valid JSON", first.unwrap_or(' '), utf16_slice(&text, 30))));
    }
    serde_json::from_str::<Value>(&text).map_err(|e| html_error(StatusCode::BAD_REQUEST, &format!("SyntaxError: {e}")))
}

fn body_or_empty(v: &Value) -> Value {
    if v.is_null() {
        json!({})
    } else {
        v.clone()
    }
}

async fn cors(req: Request, next: Next) -> Response {
    let origin = crate::gate::cors_origin(req.headers(), crate::gate::is_public(req.headers()));
    let mut res = if req.method() == Method::OPTIONS {
        let mut r = Response::new(Body::empty());
        *r.status_mut() = StatusCode::NO_CONTENT;
        r
    } else {
        next.run(req).await
    };
    let h = res.headers_mut();
    if h.get(header::CONTENT_TYPE).is_some_and(|v| v == "application/json") {
        h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json; charset=utf-8"));
    }
    if let Some(o) = origin.and_then(|o| HeaderValue::from_str(&o).ok()) {
        h.insert("access-control-allow-origin", o);
        h.insert("vary", HeaderValue::from_static("Origin"));
    }
    h.insert("access-control-allow-headers", HeaderValue::from_static("Content-Type, ngrok-skip-browser-warning"));
    h.insert("access-control-allow-methods", HeaderValue::from_static("GET,POST,OPTIONS"));
    res
}

async fn not_found(method: Method, uri: axum::http::Uri) -> Response {
    html_error(StatusCode::NOT_FOUND, &format!("Cannot {} {}", method, uri.path()))
}

async fn health(State(s): State<AppState>) -> Response {
    let n: i64 = s.db.conn().query_row("SELECT COUNT(*) c FROM products", [], |r| r.get(0)).unwrap_or(0);
    ok_json(&json!({"ok": true, "products": n, "speeds": speeds_available(), "voice": crate::tts::configured()}))
}

async fn tts(State(s): State<AppState>, req: Request) -> Response {
    let body = match read_json(req, TTS_LIMIT).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let lang = body.get("lang").and_then(|v| v.as_str()).unwrap_or("en");
    let text = crate::tts::speakable(body.get("text").and_then(|v| v.as_str()).unwrap_or(""), lang);
    if text.is_empty() {
        return error_json(400, "nothing to read aloud");
    }
    if !crate::tts::configured() {
        return error_json(503, "The voice is not set up on this server.");
    }
    match crate::tts::speak(&s.db, &text).await {
        Ok(audio) => {
            let mut res = Response::new(Body::from(audio));
            let h = res.headers_mut();
            h.insert(header::CONTENT_TYPE, HeaderValue::from_static("audio/mpeg"));
            h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400"));
            res
        }
        Err(e) => {
            crate::ops::warn("tts", format!("read aloud failed: {e}"));
            error_json(502, "The voice is unavailable right now. Please try again.")
        }
    }
}

async fn tools_list() -> Response {
    ok_json(&Value::Array(TOOL_DEFS.iter().map(|t| t.get("function").cloned().unwrap_or(Value::Null)).collect()))
}

async fn tool_call(State(s): State<AppState>, Path(name): Path<String>, req: Request) -> Response {
    let body = match read_json(req, SMALL_LIMIT).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    match run_tool(&s.db, &name, &body_or_empty(&body)).await {
        Ok(v) => ok_json(&v),
        Err(e) => error_json(502, &e.to_string()),
    }
}

async fn plugins_list(State(s): State<AppState>) -> Response {
    ok_json(&json!({"plugins": s.host.list().iter().map(|p| p.to_json()).collect::<Vec<_>>()}))
}

async fn plugin_connect(State(s): State<AppState>, Path(id): Path<String>) -> Response {
    if !s.host.has(&id) {
        return error_json(404, "unknown plugin");
    }
    match s.host.connect(&id).await {
        Ok(info) => ok_json(&info.to_json()),
        Err(e) => html_error(StatusCode::INTERNAL_SERVER_ERROR, &format!("Error: {e}")),
    }
}

async fn plugin_disconnect(State(s): State<AppState>, Path(id): Path<String>) -> Response {
    if !s.host.has(&id) {
        return error_json(404, "unknown plugin");
    }
    match s.host.disconnect(&id).await {
        Ok(info) => ok_json(&info.to_json()),
        Err(e) => html_error(StatusCode::INTERNAL_SERVER_ERROR, &format!("Error: {e}")),
    }
}

fn city_ready(s: &AppState) -> Option<Response> {
    if s.host.status("yerevan-city") != Some(PluginStatus::Connected) {
        return Some(error_json(409, "Connect the Yerevan City plugin first."));
    }
    None
}

fn city_result(r: anyhow::Result<Value>) -> Response {
    match r {
        Ok(v) => ok_json(&v),
        Err(e) => error_json(502, &utf16_slice(&e.to_string(), 200)),
    }
}

async fn city_session(State(s): State<AppState>) -> Response {
    match city_status(Some(s.host.clone())).await {
        Ok(v) => ok_json(&v),
        Err(e) => html_error(StatusCode::INTERNAL_SERVER_ERROR, &format!("Error: {e}")),
    }
}

async fn city_products(State(s): State<AppState>, Query(q): Query<HashMap<String, String>>) -> Response {
    let ids = clean_ids(q.get("ids").map(String::as_str).unwrap_or(""));
    if ids.is_empty() {
        return ok_json(&json!({"products": []}));
    }
    ok_json(&json!({"products": product_cards(&s.db, &ids, &card_getter()).await}))
}

async fn city_login(State(s): State<AppState>, req: Request) -> Response {
    let body = match read_json(req, SMALL_LIMIT).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    if let Some(r) = city_ready(&s) {
        return r;
    }
    let phone = body.get("phone").cloned().unwrap_or(Value::Null);
    if !valid_phone(&phone) {
        return error_json(400, "Enter an Armenian phone number, e.g. +37441234567.");
    }
    if !sms_allowed(now_ms()) {
        return error_json(429, "Too many code requests. Wait a few minutes.");
    }
    city_result(city_request_code(phone.as_str().unwrap_or(""), Some(s.host.clone())).await)
}

async fn city_login_confirm(State(s): State<AppState>, req: Request) -> Response {
    let body = match read_json(req, SMALL_LIMIT).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    if let Some(r) = city_ready(&s) {
        return r;
    }
    let phone = body.get("phone").cloned().unwrap_or(Value::Null);
    let code = body.get("code").cloned().unwrap_or(Value::Null);
    if !valid_phone(&phone) || !valid_code(&code) {
        return error_json(400, "Enter the phone number and the SMS code.");
    }
    city_result(city_confirm_code(phone.as_str().unwrap_or(""), code.as_str().unwrap_or(""), Some(s.host.clone())).await)
}

async fn city_cart(State(s): State<AppState>, req: Request) -> Response {
    let body = match read_json(req, SMALL_LIMIT).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    if let Some(r) = city_ready(&s) {
        return r;
    }
    let lines = clean_lines(body.get("items").unwrap_or(&Value::Null));
    city_result(city_fill_cart(&lines, Some(s.host.clone())).await)
}

fn bad_messages() -> Response {
    error_json(400, "send messages ending with a user message")
}

async fn chat_stream(State(s): State<AppState>, req: Request) -> Response {
    let public = req.extensions().get::<crate::gate::Public>().is_some_and(|p| p.0);
    let body = match read_json(req, BIG_LIMIT).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let messages = clean_messages(body.get("messages").unwrap_or(&Value::Null));
    if messages.last().is_none_or(|m| m.role != "user") {
        return bad_messages();
    }
    let effort = body.get("effort").and_then(|e| e.as_str()).and_then(Effort::parse);
    let speed = body.get("speed").and_then(|e| e.as_str()).and_then(Speed::parse);
    let token = CancellationToken::new();
    let opts = StreamOpts {
        thinking: js_truthy(body.get("thinking")),
        effort,
        speed,
        research: js_truthy(body.get("research")),
        plugins: if public { vec![] } else { clean_plugin_ids(body.get("plugins").unwrap_or(&Value::Null), &s.host) },
        context: parse_context(body.get("context").unwrap_or(&Value::Null)),
        signal: Some(token.clone()),
        ..Default::default()
    };
    drop(body);
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Bytes>();
    let tx_emit = tx.clone();
    let finished = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = finished.clone();
    crate::ops::chat_started();
    crate::ops::info("chat", format!("question received{}", if opts.research { " (research)" } else { "" }));
    let emit: Emit = Arc::new(move |e: AgentEvent| {
        match &e {
            AgentEvent::ToolResult { name, result, ms, .. } => {
                crate::ops::record_tool(name, *ms, result.get("error").is_some());
                crate::ops::info("tool", format!("{name} took {ms} ms{}", if result.get("error").is_some() { " and returned an error" } else { "" }));
            }
            AgentEvent::Done { ms, steps, .. } => {
                seen.store(true, std::sync::atomic::Ordering::Relaxed);
                crate::ops::chat_done(*ms, *steps);
                crate::ops::info("chat", format!("answered in {:.1} s, {steps} step{}", *ms as f64 / 1000.0, if *steps == 1 { "" } else { "s" }));
            }
            AgentEvent::Error { message } => {
                seen.store(true, std::sync::atomic::Ordering::Relaxed);
                crate::ops::chat_failed();
                crate::ops::error("chat", format!("answer failed: {}", utf16_slice(message, 200)));
            }
            _ => {}
        }
        let frame = format!("event: {}\ndata: {}\n\n", e.kind(), to_js_json(&e.to_json()));
        let _ = tx_emit.send(Bytes::from(frame));
    });
    let run = (s.stream)(s.db.clone(), messages, emit, opts);
    tokio::spawn(async move {
        let mut run = std::pin::pin!(run);
        tokio::select! {
            _ = &mut run => {}
            _ = tx.closed() => {
                token.cancel();
                run.await;
            }
        }
        if !finished.load(std::sync::atomic::Ordering::Relaxed) {
            crate::ops::chat_cancelled();
            crate::ops::info("chat", "visitor left before the answer finished");
        }
    });
    let stream = tokio_stream::wrappers::UnboundedReceiverStream::new(rx).map(Ok::<Bytes, std::convert::Infallible>);
    let mut res = Response::new(Body::from_stream(stream));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/event-stream; charset=utf-8"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache, no-transform"));
    h.insert(header::CONNECTION, HeaderValue::from_static("keep-alive"));
    h.insert("x-accel-buffering", HeaderValue::from_static("no"));
    res
}

async fn suggest(req: Request) -> Response {
    let body = match read_json(req, SMALL_LIMIT).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let messages = clean_messages(body.get("messages").unwrap_or(&Value::Null));
    if messages.last().is_none_or(|m| m.role != "assistant") {
        return error_json(400, "send messages ending with an assistant answer");
    }
    let lang = body.get("lang").and_then(|v| v.as_str()).unwrap_or("en");
    let started = std::time::Instant::now();
    match crate::suggest::suggest(&messages, lang).await {
        Ok(list) => {
            crate::ops::info("suggest", format!("{} suggestion{} in {:.1} s", list.len(), if list.len() == 1 { "" } else { "s" }, started.elapsed().as_secs_f64()));
            ok_json(&json!({"suggestions": list}))
        }
        Err(e) => {
            crate::ops::warn("suggest", format!("suggestions failed: {}", utf16_slice(&e.message, 200)));
            ok_json(&json!({"suggestions": []}))
        }
    }
}

async fn taxi_quote(State(s): State<AppState>, req: Request) -> Response {
    let body = match read_json(req, SMALL_LIMIT).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let b = body_or_empty(&body);
    let class = match b.get("class") {
        None | Some(Value::Null) => String::new(),
        v => crate::agent::tools::js_str(v),
    };
    let km_out = match b.get("km_out") {
        None | Some(Value::Null) => 0.0,
        v => js_number(v),
    };
    let q = crate::taxi::QuoteIn {
        class,
        km: js_number(b.get("km")),
        km_out,
        minutes: js_number(b.get("minutes")),
        base_amd: js_number(b.get("base_amd")),
        price_amd: js_number(b.get("price_amd")),
        traffic: b.get("traffic").and_then(|t| t.as_str()).map(String::from),
        at: None,
    };
    let out = crate::taxi::record_quote(&s.db, &q);
    if js_truthy(out.get("ok")) {
        let m = serde_json::to_value(crate::taxi::multiplier(&s.db, "start")).unwrap_or(json!({}));
        let mut o = Map::new();
        o.insert("ok".into(), json!(true));
        if let Value::Object(x) = m {
            o.extend(x);
        }
        ok_json(&Value::Object(o))
    } else {
        json_response(StatusCode::BAD_REQUEST, &out)
    }
}

async fn chat(State(s): State<AppState>, req: Request) -> Response {
    let body = match read_json(req, SMALL_LIMIT).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let messages = clean_messages(body.get("messages").unwrap_or(&Value::Null));
    if messages.last().is_none_or(|m| m.role != "user") {
        return bad_messages();
    }
    match (s.agent)(s.db.clone(), messages).await {
        Ok(out) => {
            let tools: Vec<Value> = out.tool_calls.iter().map(|t| json!({"name": t.name, "args": t.args, "result": t.result})).collect();
            ok_json(&json!({"reply": out.reply, "tools": tools}))
        }
        Err(e) => {
            crate::ops::error("chat", format!("answer failed: {}", e.message));
            error_json(502, "The assistant is unavailable right now. Please try again.")
        }
    }
}

pub fn app(state: AppState) -> Router {
    let public = crate::config::ROOT.join("public");
    let statics = ServeDir::new(public).call_fallback_on_method_not_allowed(true).fallback(not_found.into_service());
    let db_routes = crate::dbroutes::routes(state.db.clone());
    let ops_routes = crate::opsroutes::routes(state.db.clone());
    Router::new()
        .route("/api/health", get(health))
        .route("/api/tools", get(tools_list))
        .route("/api/tool/{name}", post(tool_call))
        .route("/api/plugins", get(plugins_list))
        .route("/api/plugins/{id}/connect", post(plugin_connect))
        .route("/api/plugins/{id}/disconnect", post(plugin_disconnect))
        .route("/api/city/products", get(city_products))
        .route("/api/plugins/yerevan-city/session", get(city_session))
        .route("/api/plugins/yerevan-city/login", post(city_login))
        .route("/api/plugins/yerevan-city/login/confirm", post(city_login_confirm))
        .route("/api/plugins/yerevan-city/cart", post(city_cart))
        .route("/api/chat/stream", post(chat_stream))
        .route("/api/taxi/quote", post(taxi_quote))
        .route("/api/tts", post(tts))
        .route("/api/suggest", post(suggest))
        .route("/api/chat", post(chat))
        .with_state(state)
        .merge(db_routes)
        .merge(ops_routes)
        .method_not_allowed_fallback(not_found)
        .fallback_service(statics)
        .layer(middleware::from_fn(crate::gate::gate))
        .layer(middleware::from_fn(crate::ops::track))
        .layer(middleware::from_fn(cors))
}

pub fn create_app(db: Db, agent: Option<AgentRunner>, stream: Option<StreamRunner>) -> Router {
    app(AppState { db, agent: agent.unwrap_or_else(default_agent), stream: stream.unwrap_or_else(default_stream), host: plugin_host() })
}

pub fn bind_listener(port: u16) -> std::io::Result<tokio::net::TcpListener> {
    use socket2::{Domain, Protocol, Socket, Type};
    let dual = || -> std::io::Result<std::net::TcpListener> {
        let s = Socket::new(Domain::IPV6, Type::STREAM, Some(Protocol::TCP))?;
        s.set_only_v6(false)?;
        #[cfg(not(windows))]
        s.set_reuse_address(true)?;
        s.bind(&std::net::SocketAddr::from((std::net::Ipv6Addr::UNSPECIFIED, port)).into())?;
        s.listen(1024)?;
        Ok(s.into())
    };
    let std_listener = match dual() {
        Ok(l) => l,
        Err(_) => std::net::TcpListener::bind(("0.0.0.0", port))?,
    };
    std_listener.set_nonblocking(true)?;
    tokio::net::TcpListener::from_std(std_listener)
}

pub async fn serve(port: u16) -> anyhow::Result<()> {
    let db = Db::open_default()?;
    let listener = bind_listener(port)?;
    crate::ops::start_clock();
    crate::jobs::load_history(&db);
    crate::ops::info("server", format!("Corro API on http://localhost:{port}"));
    let warm = db.clone();
    tokio::task::spawn_blocking(move || crate::matching::freetext::warm_up(&warm));
    let app = create_app(db, None, None);
    let shutdown = async {
        let _ = tokio::signal::ctrl_c().await;
        plugin_host().close_all().await;
    };
    axum::serve(listener, app).with_graceful_shutdown(shutdown).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::agent::ToolCallRecord;
    use crate::agent::stream::tests::{scripted, PNG};
    use crate::agent::tools::tests::milk_db;
    use http_body_util::BodyExt;
    use std::sync::Mutex;
    use tower::ServiceExt;

    async fn send(app: &Router, method: &str, uri: &str, body: Option<String>) -> (StatusCode, HeaderMap, String) {
        let mut b = axum::http::Request::builder().method(method).uri(uri);
        if body.is_some() {
            b = b.header("content-type", "application/json");
        }
        let req = b.body(body.map(Body::from).unwrap_or_else(Body::empty)).unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, headers, String::from_utf8_lossy(&bytes).to_string())
    }

    async fn post(app: &Router, uri: &str, body: Value) -> (StatusCode, HeaderMap, String) {
        send(app, "POST", uri, Some(body.to_string())).await
    }

    fn scripted_stream() -> StreamRunner {
        Arc::new(|db: Db, messages: Vec<ChatTurn>, emit: Emit, opts: StreamOpts| {
            Box::pin(async move { run_agent_stream(&db, &messages, emit, StreamOpts { complete: Some(scripted()), ..opts }).await })
        })
    }

    #[tokio::test]
    async fn validates_chat_input_and_returns_the_reply() {
        let db = milk_db("2026-11-11T00:00:00Z", true);
        let agent: AgentRunner = Arc::new(|_db, _m| Box::pin(async { Ok(AgentResult { reply: "ok".into(), tool_calls: vec![ToolCallRecord { name: "find_product".into(), args: json!({}), result: json!({}) }] }) }));
        let app = create_app(db, Some(agent), None);
        assert_eq!(post(&app, "/api/chat", json!({"messages": []})).await.0, StatusCode::BAD_REQUEST);
        assert_eq!(post(&app, "/api/chat", json!({"messages": [{"role": "assistant", "content": "x"}]})).await.0, StatusCode::BAD_REQUEST);
        let (status, _, body) = post(&app, "/api/chat", json!({"messages": [{"role": "user", "content": "hi"}]})).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap(), json!({"reply": "ok", "tools": [{"name": "find_product", "args": {}, "result": {}}]}));
        let (_, _, health) = send(&app, "GET", "/api/health", None).await;
        assert_eq!(serde_json::from_str::<Value>(&health).unwrap()["ok"], json!(true));
    }

    #[tokio::test]
    async fn voice_route_rejects_empty_text_and_health_reports_the_voice() {
        let app = create_app(milk_db("2026-11-11T00:00:00Z", false), None, None);
        for body in [json!({}), json!({"text": "   "}), json!({"text": "```code```\n---"})] {
            assert_eq!(post(&app, "/api/tts", body).await.0, StatusCode::BAD_REQUEST);
        }
        let (_, _, health) = send(&app, "GET", "/api/health", None).await;
        assert!(serde_json::from_str::<Value>(&health).unwrap()["voice"].is_boolean());
    }

    #[tokio::test]
    async fn suggest_route_needs_a_finished_answer_to_work_from() {
        let app = create_app(milk_db("2026-11-11T00:00:00Z", false), None, None);
        for body in [json!({}), json!({"messages": []}), json!({"messages": [{"role": "user", "content": "milk?"}]})] {
            assert_eq!(post(&app, "/api/suggest", body).await.0, StatusCode::BAD_REQUEST);
        }
    }

    #[tokio::test]
    async fn streams_frames_as_text_event_stream() {
        let app = create_app(milk_db("2026-11-11T00:00:00Z", false), None, Some(scripted_stream()));
        let (status, headers, body) = post(&app, "/api/chat/stream", json!({"messages": [{"role": "user", "content": "milk?"}]})).await;
        assert_eq!(status, StatusCode::OK);
        assert!(headers.get("content-type").unwrap().to_str().unwrap().contains("text/event-stream"));
        assert!(body.contains("event: tool_start"));
        assert!(body.contains("event: tool_result"));
        assert!(Regex::new(r"event: done\ndata: .*Yerevan City").unwrap().is_match(&body));
        let (bad, _, _) = send(&app, "POST", "/api/chat/stream", Some("{}".into())).await;
        assert_eq!(bad, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn serves_tool_schemas_direct_tool_calls_and_cors() {
        let app = create_app(milk_db("2026-11-11T00:00:00Z", false), None, Some(scripted_stream()));
        let (_, _, tools) = send(&app, "GET", "/api/tools", None).await;
        let mut names: Vec<String> = serde_json::from_str::<Vec<Value>>(&tools).unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
        names.sort();
        assert_eq!(
            names,
            vec!["ask_user", "best_exchange_rate", "brand_reputation", "browse_category", "company_lookup", "compare_basket", "find_product", "food_facts", "nearest_stores", "product_details", "show_widget", "taxi_price", "web_crawl", "web_extract", "web_map", "web_research", "web_search"]
        );
        let (_, _, r) = post(&app, "/api/tool/find_product", json!({"item": "milk"})).await;
        assert_eq!(serde_json::from_str::<Value>(&r).unwrap()["cheapest_per_store"].as_array().unwrap().len(), 2);
        let (status, headers, _) = send(&app, "OPTIONS", "/api/health", None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(headers.get("access-control-allow-origin").unwrap(), "*");
    }

    #[test]
    fn accepts_only_small_base64_images_at_most_three() {
        assert_eq!(clean_images(&json!([PNG, "data:image/gif;base64,AAAA", "http://x/y.png", 5, "data:image/jpeg;base64,/9j/4AAQ"])), vec![PNG.to_string(), "data:image/jpeg;base64,/9j/4AAQ".to_string()]);
        assert_eq!(clean_images(&Value::Array(vec![json!(PNG); 6])).len(), MAX_IMAGES);
        assert!(clean_images(&json!([format!("data:image/png;base64,{}", "A".repeat(2_600_000))])).is_empty());
        assert!(clean_images(&json!("nope")).is_empty());
    }

    #[tokio::test]
    async fn only_the_newest_user_message_may_carry_photos_and_limits_differ_per_route() {
        let seen: Arc<Mutex<Value>> = Arc::new(Mutex::new(Value::Null));
        let s2 = seen.clone();
        let stream: StreamRunner = Arc::new(move |_db, history: Vec<ChatTurn>, emit: Emit, _o| {
            *s2.lock().unwrap() = messages_json(&history);
            emit(AgentEvent::Done { reply: "ok".into(), steps: 1, ms: 1 });
            Box::pin(async {})
        });
        let app = create_app(milk_db("2026-12-01T00:00:00Z", false), None, Some(stream));
        let body = json!({"messages": [{"role": "user", "content": "first", "images": [PNG]}, {"role": "assistant", "content": "a"}, {"role": "user", "content": "second", "images": [PNG, "bad"]}]});
        assert_eq!(post(&app, "/api/chat/stream", body).await.0, StatusCode::OK);
        let seen = seen.lock().unwrap().clone();
        assert!(seen[0].get("images").is_none());
        assert_eq!(seen[2]["images"], json!([PNG]));
        let big = json!({"messages": [{"role": "user", "content": "x", "images": [format!("data:image/jpeg;base64,{}", "A".repeat(2_000_000))]}]});
        assert_eq!(post(&app, "/api/chat/stream", big).await.0, StatusCode::OK);
        assert_eq!(post(&app, "/api/taxi/quote", json!({"pad": "A".repeat(30_000)})).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[test]
    fn plugin_ids_are_cleaned_against_the_registry() {
        assert_eq!(clean_plugin_ids(&json!(["yerevan-aqi", "rm -rf", 5, "yerevan-aqi"]), &plugin_host()), vec!["yerevan-aqi".to_string()]);
    }

    #[tokio::test]
    async fn lists_plugins_and_rejects_unknown_ids() {
        let app = create_app(Db::memory(), None, None);
        let (_, _, list) = send(&app, "GET", "/api/plugins", None).await;
        let ids: Vec<String> = serde_json::from_str::<Value>(&list).unwrap()["plugins"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap().to_string()).collect();
        assert_eq!(ids, vec!["yerevan-aqi", "yerevan-city"]);
        assert_eq!(send(&app, "POST", "/api/plugins/evil/connect", None).await.0, StatusCode::NOT_FOUND);
        assert_eq!(send(&app, "POST", "/api/plugins/evil/disconnect", None).await.0, StatusCode::NOT_FOUND);
    }
}
