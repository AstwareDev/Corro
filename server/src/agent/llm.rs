use futures::stream::{BoxStream, StreamExt};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Nim,
    Local,
    Groq,
    Custom,
}

impl Provider {
    pub fn parse(s: &str) -> Option<Provider> {
        match s {
            "nim" => Some(Provider::Nim),
            "local" => Some(Provider::Local),
            "groq" => Some(Provider::Groq),
            "custom" => Some(Provider::Custom),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Provider::Nim => "nim",
            Provider::Local => "local",
            Provider::Groq => "groq",
            Provider::Custom => "custom",
        }
    }
}

fn raw_env(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

fn default_url(p: Provider) -> String {
    match p {
        Provider::Nim => "https://nvidia-nim.astware.dev/v1".into(),
        Provider::Local => "http://127.0.0.1:1234/v1".into(),
        Provider::Groq => "https://api.groq.com/openai/v1".into(),
        Provider::Custom => String::new(),
    }
}

fn default_model(p: Provider) -> String {
    match p {
        Provider::Nim => "moonshotai/kimi-k3.1-pro".into(),
        Provider::Local => "google/gemma-4-e2b".into(),
        Provider::Groq => raw_env("GROQ_MODEL").unwrap_or_else(|| "qwen/qwen3.8-27b".into()),
        Provider::Custom => "moonshotai/Kimi-K3.1-Pro".into(),
    }
}

pub static PROVIDER: LazyLock<Provider> = LazyLock::new(|| raw_env("LLM_PROVIDER").and_then(|p| Provider::parse(&p)).unwrap_or(Provider::Nim));
pub static BASE_URL: LazyLock<String> = LazyLock::new(|| raw_env("LLM_BASE_URL").unwrap_or_else(|| default_url(*PROVIDER)));
pub static MODEL: LazyLock<String> = LazyLock::new(|| raw_env("LLM_MODEL").unwrap_or_else(|| default_model(*PROVIDER)));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    Standard,
    Ultrafast,
}

impl Speed {
    pub fn parse(s: &str) -> Option<Speed> {
        match s {
            "standard" => Some(Speed::Standard),
            "ultrafast" => Some(Speed::Ultrafast),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effort {
    Off,
    Low,
    High,
    Max,
}

pub const EFFORTS: [Effort; 4] = [Effort::Off, Effort::Low, Effort::High, Effort::Max];

impl Effort {
    pub fn parse(s: &str) -> Option<Effort> {
        match s {
            "off" => Some(Effort::Off),
            "low" => Some(Effort::Low),
            "high" => Some(Effort::High),
            "max" => Some(Effort::Max),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Effort::Off => "off",
            Effort::Low => "low",
            Effort::High => "high",
            Effort::Max => "max",
        }
    }
    pub fn from_flag(thinking: bool) -> Effort {
        if thinking {
            Effort::Low
        } else {
            Effort::Off
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub provider: Provider,
    pub url: String,
    pub model: String,
}

fn ultrafast_ready() -> bool {
    raw_env("LLM_BASE_URL").is_some_and(|v| !v.is_empty()) && raw_env("LLM_API_KEY").is_some_and(|v| !v.is_empty())
}

pub fn speeds_available() -> Vec<&'static str> {
    if ultrafast_ready() {
        vec!["standard", "ultrafast"]
    } else {
        vec!["standard"]
    }
}

pub fn route_for(speed: Option<Speed>) -> Route {
    let mut p = *PROVIDER;
    if speed == Some(Speed::Standard) {
        p = Provider::Nim;
    } else if speed == Some(Speed::Ultrafast) && ultrafast_ready() {
        p = Provider::Custom;
    }
    if p == *PROVIDER {
        return Route { provider: p, url: BASE_URL.clone(), model: MODEL.clone() };
    }
    let url = if p == Provider::Custom { raw_env("LLM_BASE_URL").unwrap_or_default() } else { default_url(p) };
    Route { provider: p, url, model: default_model(p) }
}

fn api_key(p: Provider) -> Option<String> {
    match p {
        Provider::Groq => raw_env("GROQ_API_KEY"),
        Provider::Custom => raw_env("LLM_API_KEY"),
        Provider::Nim => Some("not-required".into()),
        Provider::Local => Some("lm-studio".into()),
    }
}

pub fn provider_params(effort: Effort, p: Provider) -> Map<String, Value> {
    let mut m = Map::new();
    match p {
        Provider::Groq => {
            m.insert("reasoning_format".into(), json!("parsed"));
            m.insert("reasoning_effort".into(), json!(if effort != Effort::Off { "high" } else { "default" }));
        }
        Provider::Nim | Provider::Custom => {
            let v = if effort == Effort::Off { raw_env("LLM_EFFORT").unwrap_or_else(|| "none".into()) } else { effort.as_str().to_string() };
            m.insert("reasoning_effort".into(), json!(v));
        }
        Provider::Local => {
            if effort == Effort::Off {
                m.insert("reasoning_effort".into(), json!("none"));
            }
        }
    }
    m
}

pub fn max_tokens(effort: Effort, p: Provider) -> u32 {
    if p == Provider::Groq {
        return if effort != Effort::Off { 1000 } else { 600 };
    }
    match effort {
        Effort::Off => 1500,
        Effort::Low => 4000,
        Effort::High => 8000,
        Effort::Max => 16000,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LlmError {
    pub status: Option<u16>,
    pub message: String,
    pub connection: bool,
}

impl LlmError {
    pub fn new(message: impl Into<String>) -> LlmError {
        LlmError { status: None, message: message.into(), connection: false }
    }
    pub fn with_status(status: u16, message: impl Into<String>) -> LlmError {
        LlmError { status: Some(status), message: message.into(), connection: false }
    }
}

impl std::fmt::Display for LlmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for LlmError {}

static DOWN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)ECONNREFUSED|fetch failed|Connection error").unwrap());

pub fn friendly(e: LlmError, r: &Route) -> LlmError {
    let down = e.connection || DOWN.is_match(&e.message);
    let replaced = |m: String| LlmError { status: e.status, message: m, connection: e.connection };
    if r.provider == Provider::Local && down {
        return replaced(format!("The local model server is not reachable at {}. Start LM Studio's server (Developer tab) and load a model.", r.url));
    }
    if r.provider == Provider::Nim && down {
        return replaced(format!("The model gateway is not reachable at {}. Check the internet connection and that the gateway is up.", r.url));
    }
    if r.provider == Provider::Local && e.status == Some(404) {
        return replaced(format!("The local server has no model \"{}\". Load it in LM Studio or set LLM_MODEL.", r.model));
    }
    e
}

static HTTP: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_millis(300_000))
        .pool_idle_timeout(Duration::from_secs(60))
        .build()
        .expect("llm http client")
});

#[derive(Clone, Debug)]
pub struct LlmClient {
    pub route: Route,
    key: Option<String>,
}

pub fn llm_client(r: Route) -> Result<LlmClient, LlmError> {
    if r.provider == Provider::Custom && r.url.is_empty() {
        return Err(LlmError::new("LLM_PROVIDER=custom needs LLM_BASE_URL (and LLM_API_KEY) in important.env."));
    }
    if api_key(r.provider).is_none_or(|k| k.is_empty()) {
        return Err(LlmError::new("The OPENAI_API_KEY environment variable is missing or empty; either provide it, or instantiate the OpenAI client with an apiKey option, like new OpenAI({ apiKey: 'My API Key' })."));
    }
    Ok(LlmClient { key: api_key(r.provider), route: r })
}

pub fn llm_client_keyed(r: Route, key: Option<String>) -> LlmClient {
    LlmClient { route: r, key: key.filter(|k| !k.is_empty()) }
}

fn api_error(status: u16, body: &str) -> LlmError {
    let parsed: Option<Value> = serde_json::from_str(body).ok();
    let err = parsed.as_ref().and_then(|v| v.get("error").cloned()).or(parsed.clone());
    let msg = match &err {
        Some(Value::Object(o)) if o.get("message").is_some_and(|m| m.is_string()) => o["message"].as_str().unwrap_or_default().to_string(),
        Some(v) => v.to_string(),
        None if !body.is_empty() => body.to_string(),
        None => String::new(),
    };
    if msg.is_empty() {
        LlmError::with_status(status, format!("{status} status code (no body)"))
    } else {
        LlmError::with_status(status, format!("{status} {msg}"))
    }
}

fn connection_error(e: reqwest::Error) -> LlmError {
    if e.is_timeout() {
        LlmError { status: None, message: "Request timed out.".into(), connection: true }
    } else {
        LlmError { status: None, message: "Connection error.".into(), connection: true }
    }
}

impl LlmClient {
    fn endpoint(&self) -> String {
        format!("{}/chat/completions", self.route.url.trim_end_matches('/'))
    }

    async fn send(&self, body: Vec<u8>) -> Result<reqwest::Response, LlmError> {
        let mut req = HTTP.post(self.endpoint()).header("content-type", "application/json").body(body);
        if let Some(k) = &self.key {
            req = req.bearer_auth(k);
        }
        let res = req.send().await.map_err(connection_error)?;
        let status = res.status().as_u16();
        if !(200..300).contains(&status) {
            let text = res.text().await.unwrap_or_default();
            return Err(api_error(status, &text));
        }
        Ok(res)
    }

    pub async fn complete(&self, body: &Value, signal: Option<CancellationToken>) -> Result<Value, LlmError> {
        let bytes = serde_json::to_vec(body).map_err(|e| LlmError::new(e.to_string()))?;
        let work = async {
            let res = self.send(bytes).await?;
            let text = res.text().await.map_err(connection_error)?;
            serde_json::from_str::<Value>(&text).map_err(|e| LlmError::new(e.to_string()))
        };
        match signal {
            Some(s) => tokio::select! {
                r = work => r,
                _ = s.cancelled() => Err(LlmError::new("Request was aborted.")),
            },
            None => work.await,
        }
    }

    pub fn stream(&self, body: Vec<u8>, signal: Option<CancellationToken>) -> BoxStream<'static, Result<Delta, LlmError>> {
        let me = self.clone();
        let signal = signal.unwrap_or_default();
        Box::pin(async_stream::stream! {
            let res = tokio::select! {
                r = me.send(body) => r,
                _ = signal.cancelled() => Err(LlmError::new("Request was aborted.")),
            };
            let res = match res {
                Ok(r) => r,
                Err(e) => { yield Err(e); return; }
            };
            let mut bytes = res.bytes_stream();
            let mut parser = SseParser::default();
            loop {
                let chunk = tokio::select! {
                    c = bytes.next() => c,
                    _ = signal.cancelled() => { yield Err(LlmError::new("Request was aborted.")); return; }
                };
                let chunk = match chunk {
                    None => break,
                    Some(Err(e)) => { yield Err(connection_error(e)); return; }
                    Some(Ok(c)) => c,
                };
                for data in parser.push(&chunk) {
                    if data.trim() == "[DONE]" {
                        return;
                    }
                    match parse_chunk(&data) {
                        Ok(Some(d)) => yield Ok(d),
                        Ok(None) => {}
                        Err(e) => { yield Err(e); return; }
                    }
                }
            }
            for data in parser.finish() {
                if data.trim() == "[DONE]" {
                    return;
                }
                match parse_chunk(&data) {
                    Ok(Some(d)) => yield Ok(d),
                    Ok(None) => {}
                    Err(e) => { yield Err(e); return; }
                }
            }
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolCallDelta {
    pub index: usize,
    pub id: Option<String>,
    pub name: Option<String>,
    pub arguments: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Delta {
    pub content: Option<String>,
    pub reasoning: Option<String>,
    pub tool_calls: Vec<ToolCallDelta>,
}

impl Delta {
    pub fn content(s: &str) -> Delta {
        Delta { content: Some(s.to_string()), ..Default::default() }
    }
    pub fn reasoning(s: &str) -> Delta {
        Delta { reasoning: Some(s.to_string()), ..Default::default() }
    }
    pub fn tool_call(index: usize, id: Option<&str>, name: Option<&str>, arguments: Option<&str>) -> Delta {
        Delta {
            tool_calls: vec![ToolCallDelta { index, id: id.map(String::from), name: name.map(String::from), arguments: arguments.map(String::from) }],
            ..Default::default()
        }
    }
}

fn str_field(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(|x| x.as_str()).map(String::from)
}

pub fn delta_from_json(d: &Value) -> Delta {
    let reasoning = match d.get("reasoning") {
        Some(Value::Null) | None => str_field(d, "reasoning_content"),
        Some(x) => x.as_str().map(String::from),
    };
    let tool_calls = d
        .get("tool_calls")
        .and_then(|t| t.as_array())
        .map(|arr| {
            arr.iter()
                .map(|tc| ToolCallDelta {
                    index: tc.get("index").and_then(|i| i.as_u64()).unwrap_or(0) as usize,
                    id: str_field(tc, "id"),
                    name: tc.get("function").and_then(|f| str_field(f, "name")),
                    arguments: tc.get("function").and_then(|f| str_field(f, "arguments")),
                })
                .collect()
        })
        .unwrap_or_default();
    Delta { content: str_field(d, "content"), reasoning, tool_calls }
}

fn parse_chunk(data: &str) -> Result<Option<Delta>, LlmError> {
    let v: Value = match serde_json::from_str(data) {
        Ok(v) => v,
        Err(_) => return Ok(None),
    };
    if let Some(err) = v.get("error").filter(|e| !e.is_null()) {
        let msg = err.get("message").and_then(|m| m.as_str()).map(String::from).unwrap_or_else(|| err.to_string());
        return Err(LlmError::new(msg));
    }
    Ok(v.get("choices").and_then(|c| c.get(0)).and_then(|c| c.get("delta")).filter(|d| d.is_object()).map(delta_from_json))
}

#[derive(Default)]
pub struct SseParser {
    buf: Vec<u8>,
    data: Vec<String>,
}

impl SseParser {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        self.buf.extend_from_slice(chunk);
        let mut out = vec![];
        while let Some(pos) = self.buf.iter().position(|b| *b == b'\n') {
            let mut line: Vec<u8> = self.buf.drain(..=pos).collect();
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            self.line(&String::from_utf8_lossy(&line), &mut out);
        }
        out
    }
    fn line(&mut self, line: &str, out: &mut Vec<String>) {
        if line.is_empty() {
            if !self.data.is_empty() {
                out.push(self.data.join("\n"));
                self.data.clear();
            }
            return;
        }
        if line.starts_with(':') {
            return;
        }
        let (field, value) = match line.find(':') {
            Some(i) => (&line[..i], line[i + 1..].strip_prefix(' ').unwrap_or(&line[i + 1..])),
            None => (line, ""),
        };
        if field == "data" {
            self.data.push(value.to_string());
        }
    }
    pub fn finish(&mut self) -> Vec<String> {
        let mut out = vec![];
        if !self.buf.is_empty() {
            let rest = String::from_utf8_lossy(&std::mem::take(&mut self.buf)).to_string();
            self.line(rest.trim_end_matches('\r'), &mut out);
        }
        if !self.data.is_empty() {
            out.push(self.data.join("\n"));
            self.data.clear();
        }
        out
    }
}

pub fn chat_body(model: &str, messages: &[Value], stream: bool, max_tokens: u32, tools: Option<Vec<Value>>, params: Map<String, Value>) -> Map<String, Value> {
    let mut b = Map::new();
    b.insert("model".into(), json!(model));
    b.insert("messages".into(), Value::Array(messages.to_vec()));
    if stream {
        b.insert("stream".into(), json!(true));
    }
    b.insert("temperature".into(), json!(0.2));
    b.insert("max_tokens".into(), json!(max_tokens));
    if let Some(t) = tools {
        b.insert("tools".into(), Value::Array(t));
        b.insert("tool_choice".into(), json!("auto"));
    }
    for (k, v) in params {
        b.insert(k, v);
    }
    b
}

pub fn stream_body_bytes(model: &str, messages: &[Value], max_tokens: u32, tools: Option<&[&Value]>, params: Map<String, Value>) -> Vec<u8> {
    use serde::ser::{SerializeMap, Serializer};
    let mut out = Vec::with_capacity(4096);
    let mut ser = serde_json::Serializer::new(&mut out);
    let mut m = ser.serialize_map(None).expect("map");
    m.serialize_entry("model", model).expect("model");
    m.serialize_entry("messages", messages).expect("messages");
    m.serialize_entry("stream", &true).expect("stream");
    m.serialize_entry("temperature", &0.2).expect("temperature");
    m.serialize_entry("max_tokens", &max_tokens).expect("max_tokens");
    if let Some(t) = tools {
        m.serialize_entry("tools", t).expect("tools");
        m.serialize_entry("tool_choice", "auto").expect("tool_choice");
    }
    for (k, v) in &params {
        m.serialize_entry(k, v).expect("param");
    }
    m.end().expect("end");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effort_params_per_provider() {
        assert_eq!(Value::Object(provider_params(Effort::Off, Provider::Groq)), json!({"reasoning_format": "parsed", "reasoning_effort": "default"}));
        assert_eq!(Value::Object(provider_params(Effort::High, Provider::Groq)), json!({"reasoning_format": "parsed", "reasoning_effort": "high"}));
        assert_eq!(Value::Object(provider_params(Effort::Max, Provider::Nim)), json!({"reasoning_effort": "max"}));
        assert_eq!(Value::Object(provider_params(Effort::Low, Provider::Local)), json!({}));
        assert_eq!(Value::Object(provider_params(Effort::Off, Provider::Local)), json!({"reasoning_effort": "none"}));
        assert_eq!(max_tokens(Effort::Off, Provider::Groq), 600);
        assert_eq!(max_tokens(Effort::Low, Provider::Groq), 1000);
        assert_eq!(max_tokens(Effort::High, Provider::Nim), 8000);
    }

    #[test]
    fn sse_parser_splits_events_and_merges_chunks() {
        let mut p = SseParser::default();
        let mut got = p.push(b"data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\nda");
        got.extend(p.push(b"ta: {\"choices\":[{\"delta\":{\"reasoning_content\":\"x\",\"tool_calls\":[{\"index\":1,\"id\":\"c\",\"function\":{\"name\":\"f\",\"arguments\":\"{\"}}]}}]}\r\n\r\n: ping\n\ndata: [DONE]\n\n"));
        assert_eq!(got.len(), 3);
        assert_eq!(parse_chunk(&got[0]).unwrap(), Some(Delta::content("Hi")));
        let d = parse_chunk(&got[1]).unwrap().unwrap();
        assert_eq!(d.reasoning.as_deref(), Some("x"));
        assert_eq!(d.tool_calls, vec![ToolCallDelta { index: 1, id: Some("c".into()), name: Some("f".into()), arguments: Some("{".into()) }]);
        assert_eq!(got[2], "[DONE]");
        assert!(parse_chunk("{\"error\":{\"message\":\"bad\"}}").is_err());
    }

    #[test]
    fn friendly_errors() {
        let r = Route { provider: Provider::Local, url: "http://127.0.0.1:1234/v1".into(), model: "m".into() };
        let e = friendly(LlmError { status: None, message: "Connection error.".into(), connection: true }, &r);
        assert!(e.message.contains("LM Studio"));
        let e = friendly(LlmError::with_status(404, "404 nope"), &r);
        assert!(e.message.contains("no model \"m\""));
        assert_eq!(api_error(429, "{\"error\":{\"message\":\"Please try again in 4.5s\"}}").message, "429 Please try again in 4.5s");
    }
}
