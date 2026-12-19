use crate::agent::agent::{parse_json_args, ChatTurn, RESEARCH_PROMPT, SYSTEM_PROMPT};
use crate::agent::context::{context_block, UserContext};
use crate::agent::llm::{self, Delta, Effort, LlmError, Speed};
use crate::agent::tools::{auto_widget, for_model, js_truthy, run_tool, to_js_json, tool_defs, widget_sources};
use crate::db::Db;
use crate::plugins::host::{model_view, plugin_host, PluginHost};
use fancy_regex::Regex as FancyRegex;
use futures::stream::{BoxStream, StreamExt};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, PartialEq)]
pub enum AgentEvent {
    Step { n: usize },
    Thinking { text: String },
    Text { text: String },
    Replace { text: String },
    ToolStart { id: String, name: String },
    ToolArgs { id: String, delta: String },
    ToolResult { id: String, name: String, args: Value, result: Value, ms: u64 },
    Done { reply: String, steps: usize, ms: u64 },
    Notice { message: String },
    Error { message: String },
}

impl AgentEvent {
    pub fn kind(&self) -> &'static str {
        match self {
            AgentEvent::Step { .. } => "step",
            AgentEvent::Thinking { .. } => "thinking",
            AgentEvent::Text { .. } => "text",
            AgentEvent::Replace { .. } => "replace",
            AgentEvent::ToolStart { .. } => "tool_start",
            AgentEvent::ToolArgs { .. } => "tool_args",
            AgentEvent::ToolResult { .. } => "tool_result",
            AgentEvent::Done { .. } => "done",
            AgentEvent::Notice { .. } => "notice",
            AgentEvent::Error { .. } => "error",
        }
    }

    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("type".into(), json!(self.kind()));
        match self {
            AgentEvent::Step { n } => {
                m.insert("n".into(), json!(n));
            }
            AgentEvent::Thinking { text } | AgentEvent::Text { text } | AgentEvent::Replace { text } => {
                m.insert("text".into(), json!(text));
            }
            AgentEvent::ToolStart { id, name } => {
                m.insert("id".into(), json!(id));
                m.insert("name".into(), json!(name));
            }
            AgentEvent::ToolArgs { id, delta } => {
                m.insert("id".into(), json!(id));
                m.insert("delta".into(), json!(delta));
            }
            AgentEvent::ToolResult { id, name, args, result, ms } => {
                m.insert("id".into(), json!(id));
                m.insert("name".into(), json!(name));
                m.insert("args".into(), args.clone());
                m.insert("result".into(), result.clone());
                m.insert("ms".into(), json!(ms));
            }
            AgentEvent::Done { reply, steps, ms } => {
                m.insert("reply".into(), json!(reply));
                m.insert("steps".into(), json!(steps));
                m.insert("ms".into(), json!(ms));
            }
            AgentEvent::Notice { message } | AgentEvent::Error { message } => {
                m.insert("message".into(), json!(message));
            }
        }
        Value::Object(m)
    }
}

pub type Emit = Arc<dyn Fn(AgentEvent) + Send + Sync>;

#[derive(Clone, Default)]
pub struct CompleteOpts {
    pub thinking: bool,
    pub effort: Option<Effort>,
    pub speed: Option<Speed>,
    pub tools: bool,
    pub research: bool,
    pub extra_tools: Vec<Value>,
    pub signal: Option<CancellationToken>,
}

pub type StreamComplete = Arc<dyn Fn(&[Value], &CompleteOpts) -> BoxStream<'static, Result<Delta, LlmError>> + Send + Sync>;

pub fn llm_stream() -> StreamComplete {
    Arc::new(|messages: &[Value], o: &CompleteOpts| {
        let route = llm::route_for(o.speed);
        let e = o.effort.unwrap_or(Effort::from_flag(o.thinking));
        let client = match llm::llm_client(route.clone()) {
            Ok(c) => c,
            Err(err) => {
                let err = llm::friendly(err, &route);
                return futures::stream::once(async move { Err(err) }).boxed();
            }
        };
        let defs: Vec<&Value> = if o.tools { tool_defs(o.research).into_iter().chain(o.extra_tools.iter()).collect() } else { vec![] };
        let body = llm::stream_body_bytes(&route.model, messages, llm::max_tokens(e, route.provider), o.tools.then_some(defs.as_slice()), llm::provider_params(e, route.provider));
        let r2 = route.clone();
        client.stream(body, o.signal.clone()).map(move |x| x.map_err(|err| llm::friendly(err, &r2))).boxed()
    })
}

async fn sleep(ms: f64, signal: Option<&CancellationToken>) {
    let d = Duration::from_micros((ms.max(0.0) * 1000.0) as u64);
    match signal {
        Some(s) => {
            tokio::select! {
                _ = tokio::time::sleep(d) => {}
                _ = s.cancelled() => {}
            }
        }
        None => tokio::time::sleep(d).await,
    }
}

static WAIT_HINT: LazyLock<FancyRegex> = LazyLock::new(|| FancyRegex::new(r"(?i)try again in (?:(\d+)m(?!s))?(?:(\d+(?:\.\d+)?)s)?(?:(\d+(?:\.\d+)?)ms)?").unwrap());
static TOOL_CALL_400: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)tool call|tool_call|function").unwrap());

fn parse_float_prefix(s: &str) -> f64 {
    s.parse::<f64>().unwrap_or(0.0)
}

pub fn retry_delay_ms(e: &LlmError, attempt: u32) -> Option<f64> {
    if e.status == Some(429) && attempt < 3 {
        let caps = WAIT_HINT.captures(&e.message).ok().flatten();
        let ms = match caps {
            Some(c) if c.get(1).is_some() || c.get(2).is_some() || c.get(3).is_some() => {
                let m = c.get(1).map(|x| x.as_str().parse::<f64>().unwrap_or(0.0)).unwrap_or(0.0);
                let s = c.get(2).map(|x| parse_float_prefix(x.as_str())).unwrap_or(0.0);
                let ms = c.get(3).map(|x| parse_float_prefix(x.as_str())).unwrap_or(0.0);
                (m * 60.0 + s) * 1000.0 + ms
            }
            _ => 5000.0,
        };
        return Some((ms.max(1000.0) + 250.0).min(30_000.0));
    }
    if e.status == Some(400) && TOOL_CALL_400.is_match(&e.message) && attempt < 1 {
        return Some(200.0);
    }
    None
}

fn notice_for(e: &LlmError, ms: f64) -> String {
    if e.status == Some(429) {
        format!("Groq rate limit reached; waiting {:.1}s then retrying", ms / 1000.0)
    } else {
        "Model produced an invalid tool call; retrying once".into()
    }
}

pub fn is_question(s: &str) -> bool {
    let t = s.trim();
    let n = t.encode_utf16().count();
    n > 0 && n <= 400 && (t.ends_with('?') || t.ends_with('？'))
}

pub fn to_msg(h: &ChatTurn) -> Value {
    if h.role == "user" && !h.images.is_empty() {
        let mut parts = vec![json!({"type": "text", "text": h.content})];
        parts.extend(h.images.iter().map(|url| json!({"type": "image_url", "image_url": {"url": url}})));
        return json!({"role": "user", "content": parts});
    }
    json!({"role": h.role, "content": h.content})
}

#[derive(Clone, Default)]
pub struct StreamOpts {
    pub thinking: bool,
    pub effort: Option<Effort>,
    pub speed: Option<Speed>,
    pub research: bool,
    pub context: Option<UserContext>,
    pub signal: Option<CancellationToken>,
    pub complete: Option<StreamComplete>,
    pub max_steps: Option<usize>,
    pub plugins: Vec<String>,
    pub host: Option<Arc<PluginHost>>,
}

struct Call {
    index: usize,
    id: String,
    name: String,
    args: String,
}

fn elapsed_ms(t: Instant) -> u64 {
    t.elapsed().as_millis() as u64
}

const WEB_BUDGET: usize = 6;
const WEB_BUDGET_RESEARCH: usize = 12;

#[derive(Default)]
struct Guard {
    seen: std::collections::HashSet<String>,
    web_used: usize,
    web_cap: usize,
}

impl Guard {
    fn new(research: bool) -> Guard {
        Guard { web_cap: if research { WEB_BUDGET_RESEARCH } else { WEB_BUDGET }, ..Default::default() }
    }

    fn repeatable(name: &str) -> bool {
        matches!(name, "show_widget" | "ask_user" | "web_research" | "ycity__add_to_cart" | "ycity__remove_from_cart" | "ycity__get_cart")
    }

    fn check(&mut self, name: &str, args: &Value) -> Option<String> {
        if !Self::repeatable(name) {
            let key = format!("{name}:{}", to_js_json(args));
            if !self.seen.insert(key) {
                return Some("You already ran this exact lookup in this answer. Use the earlier result instead of repeating it.".to_string());
            }
        }
        if name.starts_with("web_") && name != "web_research" {
            if self.web_used >= self.web_cap {
                return Some(format!("The web lookup budget for this answer ({}) is used up, each lookup costs a search credit. Answer with what you have and say what you could not check.", self.web_cap));
            }
            self.web_used += 1;
        }
        None
    }
}

pub async fn run_agent_stream(db: &Db, history: &[ChatTurn], emit: Emit, o: StreamOpts) -> () {
    let complete = o.complete.clone().unwrap_or_else(llm_stream);
    let t0 = Instant::now();
    let ctx_text = context_block(db, o.context.as_ref(), chrono::Utc::now(), None).await;
    let host = o.host.clone().unwrap_or_else(plugin_host);
    let plugins = if o.plugins.is_empty() { vec![] } else { host.ensure(&o.plugins).await };
    let extra_tools = host.tool_defs(&plugins);
    for id in &o.plugins {
        if !plugins.contains(id) && host.has(id) {
            emit(AgentEvent::Notice { message: format!("Plugin {id} could not start; continuing without it") });
        }
    }
    let research_prompt = if o.research { RESEARCH_PROMPT.to_string() } else { String::new() };
    let system = [SYSTEM_PROMPT.to_string(), research_prompt, host.prompts(&plugins), ctx_text].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n");
    let mut messages: Vec<Value> = vec![json!({"role": "system", "content": system})];
    let start = history.len().saturating_sub(12);
    messages.extend(history[start..].iter().map(to_msg));
    let max_steps = o.max_steps.unwrap_or(if o.research { 80 } else { 25 });
    let mut have: Vec<String> = vec![];
    let mut latest: Vec<(String, Value)> = vec![];
    let mut widget_shown = false;
    let mut guard = Guard::new(o.research);
    let thinking = match o.effort {
        Some(e) => e != Effort::Off,
        None => o.thinking,
    };
    let aborted = || o.signal.as_ref().is_some_and(|s| s.is_cancelled());
    let copts = CompleteOpts { thinking, effort: o.effort, speed: o.speed, tools: true, research: o.research, extra_tools, signal: o.signal.clone() };
    for step in 1..=max_steps {
        emit(AgentEvent::Step { n: step });
        let mut text = String::new();
        let mut calls: Vec<Call> = vec![];
        let mut attempt: u32 = 0;
        loop {
            let mut s = complete(&messages, &copts);
            let mut failure: Option<LlmError> = None;
            while let Some(item) = s.next().await {
                let d = match item {
                    Ok(d) => d,
                    Err(e) => {
                        failure = Some(e);
                        break;
                    }
                };
                if let Some(r) = d.reasoning.as_deref().filter(|r| !r.is_empty()) {
                    emit(AgentEvent::Thinking { text: r.to_string() });
                }
                if let Some(c) = d.content.as_deref().filter(|c| !c.is_empty()) {
                    text.push_str(c);
                    emit(AgentEvent::Text { text: c.to_string() });
                }
                for tc in &d.tool_calls {
                    let pos = match calls.iter().position(|c| c.index == tc.index) {
                        Some(p) => p,
                        None => {
                            calls.push(Call { index: tc.index, id: tc.id.clone().unwrap_or_else(|| format!("call_{step}_{}", tc.index)), name: String::new(), args: String::new() });
                            calls.len() - 1
                        }
                    };
                    let c = &mut calls[pos];
                    if let Some(n) = tc.name.as_deref().filter(|n| !n.is_empty()) {
                        let first = c.name.is_empty();
                        c.name.push_str(n);
                        if first {
                            emit(AgentEvent::ToolStart { id: c.id.clone(), name: c.name.clone() });
                        }
                    }
                    if let Some(a) = tc.arguments.as_deref().filter(|a| !a.is_empty()) {
                        c.args.push_str(a);
                        emit(AgentEvent::ToolArgs { id: c.id.clone(), delta: a.to_string() });
                    }
                }
            }
            drop(s);
            let Some(e) = failure else { break };
            let wait = retry_delay_ms(&e, attempt);
            match wait {
                Some(w) if !aborted() => {
                    emit(AgentEvent::Notice { message: notice_for(&e, w) });
                    text.clear();
                    calls.clear();
                    sleep(w, o.signal.as_ref()).await;
                    attempt += 1;
                }
                _ => {
                    if aborted() {
                        return;
                    }
                    emit(AgentEvent::Error { message: e.message });
                    return;
                }
            }
        }
        if calls.is_empty() {
            let w = if widget_shown { None } else { auto_widget(&latest) };
            if let Some(w) = w {
                emit(AgentEvent::ToolResult {
                    id: format!("auto_{step}"),
                    name: "show_widget".into(),
                    args: json!({"widget": w, "auto": true}),
                    result: json!({"ok": true, "widget": w, "sources": widget_sources(w).unwrap_or(&[]), "auto": true}),
                    ms: 0,
                });
            }
            if latest.is_empty() && is_question(&text) {
                emit(AgentEvent::ToolResult {
                    id: format!("auto_ask_{step}"),
                    name: "ask_user".into(),
                    args: json!({"auto": true}),
                    result: json!({"ok": true, "question": text.trim(), "options": [], "auto": true}),
                    ms: 0,
                });
            }
            emit(AgentEvent::Done { reply: text.trim().to_string(), steps: step, ms: elapsed_ms(t0) });
            return;
        }
        let tool_calls: Vec<Value> = calls
            .iter()
            .map(|c| json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": if c.args.is_empty() { "{}" } else { c.args.as_str() }}}))
            .collect();
        messages.push(json!({"role": "assistant", "content": text, "tool_calls": tool_calls}));
        let mut shown_ok: Vec<bool> = vec![];
        let mut results: Vec<Value> = vec![];
        for c in &calls {
            let t1 = Instant::now();
            let mut args = json!({});
            let mut result = match parse_json_args(&c.args) {
                Err(e) => json!({"error": e}),
                Ok(a) => {
                    args = a;
                    let r = if let Some(why) = guard.check(&c.name, &args) {
                        Ok(json!({"error": why}))
                    } else if c.name == "web_research" && !o.research {
                        Ok(json!({"error": "web_research is only available in Research mode; use web_search instead"}))
                    } else if host.owner(&c.name).is_some() {
                        host.call(&c.name, &args, &plugins, true).await
                    } else {
                        run_tool(db, &c.name, &args).await
                    };
                    r.unwrap_or_else(|e| json!({"error": e.to_string()}))
                }
            };
            let widget = result.get("widget").and_then(|w| w.as_str()).filter(|w| !w.is_empty()).map(String::from);
            if c.name == "show_widget" && js_truthy(result.get("ok")) && widget.is_some() {
                let need = widget_sources(widget.as_deref().unwrap_or("")).unwrap_or(&[]);
                if !need.iter().any(|n| have.iter().any(|h| h == n)) {
                    result = json!({"error": format!("nothing to show yet: call {} first", need.join(" or "))});
                } else {
                    widget_shown = true;
                }
            } else if !js_truthy(result.get("error")) && result.get("ok") != Some(&Value::Bool(false)) {
                if !have.contains(&c.name) {
                    have.push(c.name.clone());
                }
                match latest.iter_mut().find(|(n, _)| *n == c.name) {
                    Some(slot) => slot.1 = result.clone(),
                    None => latest.push((c.name.clone(), result.clone())),
                }
            }
            let failed = js_truthy(result.get("error"));
            shown_ok.push(c.name == "show_widget" && !failed);
            let content = if host.owner(&c.name).is_some() && !failed { to_js_json(&model_view(&result)) } else { to_js_json(&for_model(&c.name, &result)) };
            results.push(result.clone());
            emit(AgentEvent::ToolResult { id: c.id.clone(), name: c.name.clone(), args, result, ms: elapsed_ms(t1) });
            messages.push(json!({"role": "tool", "tool_call_id": c.id, "content": content}));
        }
        let asked = calls.iter().zip(results.iter()).find(|(c, r)| c.name == "ask_user" && js_truthy(r.get("ok")) && js_truthy(r.get("question")));
        if let Some((_, r)) = asked {
            let q = r.get("question").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let t = text.trim();
            if t != q {
                emit(if !t.is_empty() { AgentEvent::Replace { text: q.clone() } } else { AgentEvent::Text { text: q.clone() } });
            }
            emit(AgentEvent::Done { reply: q, steps: step, ms: elapsed_ms(t0) });
            return;
        }
        if !text.trim().is_empty() && shown_ok.iter().all(|b| *b) {
            emit(AgentEvent::Done { reply: text.trim().to_string(), steps: step, ms: elapsed_ms(t0) });
            return;
        }
    }
    emit(AgentEvent::Error { message: "Stopped after too many tool steps.".into() });
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::agent::tools::tests::{milk_db, norm};
    use std::sync::Mutex;

    pub type Events = Arc<Mutex<Vec<AgentEvent>>>;

    pub fn collector() -> (Events, Emit) {
        let events: Events = Arc::new(Mutex::new(vec![]));
        let e2 = events.clone();
        (events, Arc::new(move |e: AgentEvent| e2.lock().unwrap().push(e)))
    }

    pub fn model<F>(f: F) -> StreamComplete
    where
        F: Fn(&[Value], &CompleteOpts) -> Vec<Result<Delta, LlmError>> + Send + Sync + 'static,
    {
        Arc::new(move |m: &[Value], o: &CompleteOpts| futures::stream::iter(f(m, o)).boxed())
    }

    pub fn deltas(ds: Vec<Delta>) -> Vec<Result<Delta, LlmError>> {
        ds.into_iter().map(Ok).collect()
    }

    pub fn call(i: usize, id: &str, name: &str, args: Value) -> Delta {
        Delta::tool_call(i, Some(id), Some(name), Some(&args.to_string()))
    }

    pub fn has_tool(m: &[Value]) -> bool {
        m.iter().any(|x| x["role"] == "tool")
    }

    pub fn scripted() -> StreamComplete {
        model(|m, _| {
            if has_tool(m) {
                deltas(vec![Delta::content("Yerevan "), Delta::content("City, 520 AMD.")])
            } else {
                deltas(vec![
                    Delta::reasoning("User wants milk. "),
                    Delta::reasoning("Use find_product."),
                    Delta::tool_call(0, Some("c1"), Some("find_product"), Some("")),
                    Delta::tool_call(0, None, None, Some("{\"item\":")),
                    Delta::tool_call(0, None, None, Some("\"milk\"}")),
                ])
            }
        })
    }

    fn user(content: &str) -> Vec<ChatTurn> {
        vec![ChatTurn::new("user", content)]
    }

    async fn run(db: &Db, history: &[ChatTurn], o: StreamOpts) -> Vec<AgentEvent> {
        let (events, emit) = collector();
        run_agent_stream(db, history, emit, o).await;
        let out = events.lock().unwrap().clone();
        out
    }

    fn with(complete: StreamComplete) -> StreamOpts {
        StreamOpts { complete: Some(complete), host: Some(Arc::new(PluginHost::new(vec![]))), ..Default::default() }
    }

    fn kinds(ev: &[AgentEvent]) -> Vec<&'static str> {
        ev.iter().map(|e| e.kind()).collect()
    }

    fn tool_results(ev: &[AgentEvent]) -> Vec<(String, Value, Value)> {
        ev.iter()
            .filter_map(|e| match e {
                AgentEvent::ToolResult { name, args, result, .. } => Some((name.clone(), args.clone(), result.clone())),
                _ => None,
            })
            .collect()
    }

    fn counter() -> Arc<Mutex<usize>> {
        Arc::new(Mutex::new(0))
    }

    fn bump(c: &Arc<Mutex<usize>>) -> usize {
        let mut n = c.lock().unwrap();
        *n += 1;
        *n
    }

    #[tokio::test]
    async fn emits_thinking_streamed_tool_call_result_text_done_in_order() {
        let db = milk_db("2026-11-11T00:00:00Z", false);
        let ev = run(&db, &user("cheapest milk?"), StreamOpts { thinking: true, ..with(scripted()) }).await;
        assert_eq!(kinds(&ev), vec!["step", "thinking", "thinking", "tool_start", "tool_args", "tool_args", "tool_result", "step", "text", "text", "done"]);
        let (_, args, result) = tool_results(&ev)[0].clone();
        assert_eq!(args, json!({"item": "milk"}));
        assert_eq!(norm(&result)["cheapest_overall"][0]["price_amd"], json!(520));
        assert!(matches!(ev.last().unwrap(), AgentEvent::Done { reply, steps: 2, .. } if reply == "Yerevan City, 520 AMD."));
    }

    #[tokio::test]
    async fn reports_model_failures_and_survives_bad_tool_json() {
        let db = milk_db("2026-11-11T00:00:00Z", false);
        let bad = model(|_, _| deltas(vec![Delta::tool_call(0, Some("x"), Some("find_product"), Some("{oops"))]));
        let ev = run(&db, &user("hi"), StreamOpts { max_steps: Some(1), ..with(bad) }).await;
        assert!(js_truthy(tool_results(&ev)[0].2.get("error")));
        assert_eq!(ev.last().unwrap().kind(), "error");
        let boom = model(|_, _| vec![Err(LlmError::new("groq down"))]);
        let ev = run(&db, &user("hi"), with(boom)).await;
        assert_eq!(ev.last().unwrap(), &AgentEvent::Error { message: "groq down".into() });
    }

    #[test]
    fn parses_groq_wait_hints_and_only_retries_what_is_retryable() {
        let e429 = |m: &str| LlmError::with_status(429, m);
        assert_eq!(retry_delay_ms(&e429("Rate limit reached. Please try again in 4.5s."), 0), Some(4750.0));
        assert_eq!(retry_delay_ms(&e429("Please try again in 1m2.5s"), 0), Some(30000.0));
        assert_eq!(retry_delay_ms(&e429("Please try again in 850ms"), 0), Some(1250.0));
        assert_eq!(retry_delay_ms(&e429("x"), 3), None);
        assert_eq!(retry_delay_ms(&LlmError::with_status(400, "tool call validation failed: missing"), 0), Some(200.0));
        assert_eq!(retry_delay_ms(&LlmError::with_status(400, "tool call validation failed"), 1), None);
        assert_eq!(retry_delay_ms(&LlmError::with_status(500, "boom"), 0), None);
    }

    #[tokio::test]
    async fn emits_a_notice_waits_retries_the_step_and_succeeds() {
        let db = milk_db("2026-11-11T00:00:00Z", false);
        let calls = counter();
        let flaky = model(move |_, _| if bump(&calls) == 1 { vec![Err(LlmError::with_status(429, "Please try again in 10ms"))] } else { deltas(vec![Delta::content("ok")]) });
        let ev = run(&db, &user("hi"), with(flaky)).await;
        assert_eq!(kinds(&ev), vec!["step", "notice", "text", "done"]);
    }

    fn ask(args: Value) -> Vec<Result<Delta, LlmError>> {
        deltas(vec![call(0, "q1", "ask_user", args)])
    }

    fn rates_db() -> Db {
        let db = Db::memory();
        crate::db::upsert_rates(&db, &[crate::db::Rate { provider: "a".into(), name: "A".into(), kind: "bank".into(), currency: "USD".into(), channel: "cash".into(), buy: Some(385.0), sell: Some(392.0), updated_at: Some("2026-12-01T08:00:00Z".into()), scraped_at: "2026-12-01T08:00:00Z".into() }]).unwrap();
        db
    }

    #[tokio::test]
    async fn a_clarifying_question_ends_the_turn() {
        let db = rates_db();
        let rounds = counter();
        let r2 = rounds.clone();
        let complete = model(move |_, _| {
            bump(&r2);
            ask(json!({"question": "Sell or buy dollars?", "options": ["Sell", "Buy"]}))
        });
        let ev = run(&db, &user("change 200 dollars"), with(complete)).await;
        assert_eq!(*rounds.lock().unwrap(), 1);
        let (name, _, result) = tool_results(&ev)[0].clone();
        assert_eq!(name, "ask_user");
        assert_eq!(result["options"], json!(["Sell", "Buy"]));
        let text: String = ev.iter().filter_map(|e| if let AgentEvent::Text { text } = e { Some(text.clone()) } else { None }).collect();
        assert_eq!(text, "Sell or buy dollars?");
        assert!(matches!(ev.last().unwrap(), AgentEvent::Done { reply, .. } if reply == "Sell or buy dollars?"));
    }

    #[tokio::test]
    async fn the_question_replaces_planning_notes() {
        let db = rates_db();
        let complete = model(|_, _| deltas(vec![Delta::content("I should ask the user. Quick check."), call(0, "q", "ask_user", json!({"question": "Sell or buy?"}))]));
        let ev = run(&db, &user("dollars"), with(complete)).await;
        assert!(ev.contains(&AgentEvent::Replace { text: "Sell or buy?".into() }));
        assert!(matches!(ev.last().unwrap(), AgentEvent::Done { reply, .. } if reply == "Sell or buy?"));
        let same = model(|_, _| deltas(vec![Delta::content("Sell or buy?"), call(0, "q", "ask_user", json!({"question": "Sell or buy?"}))]));
        let ev = run(&db, &user("dollars"), with(same)).await;
        assert!(!ev.iter().any(|e| e.kind() == "replace"));
    }

    #[tokio::test]
    async fn a_plain_text_question_without_tool_data_is_a_clarifying_question() {
        let db = rates_db();
        let asks = |reply: &'static str, tool: bool| {
            let db = db.clone();
            async move {
                let complete = model(move |m, _| {
                    if tool && !has_tool(m) {
                        deltas(vec![call(0, "t", "best_exchange_rate", json!({"currency": "USD", "action": "sell"}))])
                    } else {
                        deltas(vec![Delta::content(reply)])
                    }
                });
                let ev = run(&db, &user("x"), with(complete)).await;
                tool_results(&ev).into_iter().filter(|(n, _, _)| n == "ask_user").map(|(_, _, r)| r).collect::<Vec<_>>()
            }
        };
        let first = asks("Where are you going from and to?", false).await;
        assert_eq!(first[0], json!({"ok": true, "question": "Where are you going from and to?", "options": [], "auto": true}));
        assert!(asks("Yerevan City is cheapest.", false).await.is_empty());
        let essay: &'static str = Box::leak(format!("{}?", "x".repeat(500)).into_boxed_str());
        assert!(asks(essay, false).await.is_empty());
        assert!(asks("Anything else?", true).await.is_empty());
    }

    #[tokio::test]
    async fn a_malformed_question_falls_back_to_the_normal_flow() {
        let db = rates_db();
        let n = counter();
        let complete = model(move |_, _| if bump(&n) == 1 { ask(json!({"question": ""})) } else { deltas(vec![Delta::content("Done.")]) });
        let ev = run(&db, &user("hi"), with(complete)).await;
        assert!(js_truthy(tool_results(&ev)[0].2.get("error")));
        assert!(matches!(ev.last().unwrap(), AgentEvent::Done { reply, .. } if reply == "Done."));
    }

    fn widget_db() -> Db {
        milk_db("2026-12-01T00:00:00Z", false)
    }

    #[tokio::test]
    async fn refuses_a_widget_with_no_data_and_the_model_recovers() {
        let db = widget_db();
        let round = counter();
        let r2 = round.clone();
        let complete = model(move |_, _| {
            if bump(&r2) == 1 {
                deltas(vec![Delta::content("Here it is. "), call(0, "w", "show_widget", json!({"widget": "taxi_ride"}))])
            } else {
                deltas(vec![Delta::content("Sorry, no ride data.")])
            }
        });
        let ev = run(&db, &user("taxi?"), with(complete)).await;
        assert!(tool_results(&ev)[0].2["error"].as_str().unwrap().contains("call taxi_price first"));
        assert_eq!(*round.lock().unwrap(), 2);
    }

    #[tokio::test]
    async fn text_plus_show_widget_finishes_without_an_extra_round() {
        let db = widget_db();
        let round = counter();
        let r2 = round.clone();
        let complete = model(move |_, _| {
            if bump(&r2) == 1 {
                deltas(vec![call(0, "a", "find_product", json!({"item": "milk"}))])
            } else {
                deltas(vec![Delta::content("Yerevan City, 520 AMD."), call(0, "w", "show_widget", json!({"widget": "products"}))])
            }
        });
        let ev = run(&db, &user("milk?"), with(complete)).await;
        assert_eq!(*round.lock().unwrap(), 2);
        assert_eq!(tool_results(&ev).last().unwrap().2, json!({"ok": true, "widget": "products", "sources": ["find_product"]}));
        assert!(matches!(ev.last().unwrap(), AgentEvent::Done { reply, steps: 2, .. } if reply == "Yerevan City, 520 AMD."));
    }

    #[tokio::test]
    async fn data_tool_and_widget_in_the_same_step_still_get_a_text_round() {
        let db = widget_db();
        let round = counter();
        let r2 = round.clone();
        let complete = model(move |_, _| {
            if bump(&r2) == 1 {
                deltas(vec![call(0, "a", "find_product", json!({"item": "milk"})), call(1, "w", "show_widget", json!({"widget": "products"}))])
            } else {
                deltas(vec![Delta::content("Cheapest is Yerevan City.")])
            }
        });
        let ev = run(&db, &user("milk?"), with(complete)).await;
        assert_eq!(tool_results(&ev)[1].2, json!({"ok": true, "widget": "products", "sources": ["find_product"]}));
        assert_eq!(*round.lock().unwrap(), 2);
    }

    #[tokio::test]
    async fn the_server_shows_a_forgotten_headline_widget_once() {
        let db = widget_db();
        let round = counter();
        let complete = model(move |_, _| {
            if bump(&round) == 1 {
                deltas(vec![call(0, "a", "compare_basket", json!({"items": [{"item": "milk"}]}))])
            } else {
                deltas(vec![Delta::content("Yerevan City is cheapest.")])
            }
        });
        let ev = run(&db, &user("milk basket"), with(complete)).await;
        let w: Vec<Value> = tool_results(&ev).into_iter().filter(|(n, _, _)| n == "show_widget").map(|(_, _, r)| r).collect();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0]["ok"], json!(true));
        assert_eq!(w[0]["auto"], json!(true));
        assert_eq!(w[0]["sources"], json!(["compare_basket"]));
        assert_eq!(ev.last().unwrap().kind(), "done");
    }

    #[tokio::test]
    async fn no_automatic_widget_when_the_model_chose_one_or_the_data_failed() {
        let db = widget_db();
        let round = counter();
        let chose = model(move |_, _| match bump(&round) {
            1 => deltas(vec![call(0, "a", "compare_basket", json!({"items": [{"item": "milk"}]}))]),
            2 => deltas(vec![Delta::content("ok "), call(0, "w", "show_widget", json!({"widget": "basket"}))]),
            _ => vec![],
        });
        let ev = run(&db, &user("x"), with(chose)).await;
        let w: Vec<Value> = tool_results(&ev).into_iter().filter(|(n, _, _)| n == "show_widget").map(|(_, _, r)| r).collect();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0]["widget"], json!("basket"));
        assert!(!to_js_json(&Value::Array(ev.iter().map(|e| e.to_json()).collect())).contains("\"auto\":true"));

        let r2 = counter();
        let failing = model(move |_, _| if bump(&r2) == 1 { deltas(vec![call(0, "a", "compare_basket", json!({"items": []}))]) } else { deltas(vec![Delta::content("No items.")]) });
        let ev = run(&db, &user("x"), with(failing)).await;
        assert!(!tool_results(&ev).iter().any(|(n, _, _)| n == "show_widget"));
    }

    #[tokio::test]
    async fn the_context_block_goes_into_the_system_prompt_only_when_given() {
        let db = Db::memory();
        let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
        let s2 = seen.clone();
        let m = model(move |messages, _| {
            s2.lock().unwrap().push(messages[0]["content"].as_str().unwrap().to_string());
            deltas(vec![Delta::content("ok")])
        });
        let ctx = UserContext { tz: Some("Asia/Yerevan".into()), lang: Some("en".into()), location: None };
        run(&db, &user("hi"), StreamOpts { context: Some(ctx), ..with(m.clone()) }).await;
        run(&db, &user("hi"), with(m)).await;
        let seen = seen.lock().unwrap();
        assert!(seen[0].contains("## USER CONTEXT"));
        assert!(seen[0].contains("Asia/Yerevan"));
        assert!(!seen[1].contains("USER CONTEXT"));
    }

    pub const PNG: &str = "data:image/png;base64,iVBORw0KGgo=";

    #[test]
    fn a_user_turn_with_photos_becomes_text_and_image_parts() {
        let t = ChatTurn { role: "user".into(), content: "this receipt".into(), images: vec![PNG.into()] };
        assert_eq!(to_msg(&t), json!({"role": "user", "content": [{"type": "text", "text": "this receipt"}, {"type": "image_url", "image_url": {"url": PNG}}]}));
        assert_eq!(to_msg(&ChatTurn::new("user", "hi")), json!({"role": "user", "content": "hi"}));
        assert_eq!(to_msg(&ChatTurn::new("assistant", "ok")), json!({"role": "assistant", "content": "ok"}));
    }

    #[tokio::test]
    async fn the_model_receives_the_photo() {
        let db = widget_db();
        let seen: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(vec![]));
        let s2 = seen.clone();
        let spy = model(move |messages, _| {
            *s2.lock().unwrap() = messages.to_vec();
            deltas(vec![Delta::content("ok")])
        });
        let history = vec![
            ChatTurn { role: "user".into(), content: "old".into(), images: vec![PNG.into()] },
            ChatTurn::new("assistant", "a"),
            ChatTurn { role: "user".into(), content: "new".into(), images: vec![PNG.into()] },
        ];
        let ev = run(&db, &history, with(spy)).await;
        let users: Vec<Value> = seen.lock().unwrap().iter().filter(|m| m["role"] == "user").cloned().collect();
        assert!(users[1]["content"].is_array());
        assert_eq!(ev.last().unwrap().kind(), "done");
    }

    #[tokio::test]
    async fn offers_plugin_tools_runs_them_and_adds_the_plugin_rules() {
        let host = crate::plugins::host::tests::fake_host("FAKE-PLUGIN-RULES");
        let seen: Arc<Mutex<Vec<(String, Vec<String>)>>> = Arc::new(Mutex::new(vec![]));
        let s2 = seen.clone();
        let complete = model(move |messages, o| {
            s2.lock().unwrap().push((messages[0]["content"].as_str().unwrap().to_string(), o.extra_tools.iter().map(|t| t["function"]["name"].as_str().unwrap().to_string()).collect()));
            if has_tool(messages) {
                deltas(vec![Delta::content("AQI 42.")])
            } else {
                deltas(vec![Delta::tool_call(0, Some("c1"), Some("fk__echo"), Some("{\"word\":\"air\"}"))])
            }
        });
        let ev = run(&Db::memory(), &user("air?"), StreamOpts { complete: Some(complete), plugins: vec!["fake".into()], host: Some(host.clone()), ..Default::default() }).await;
        let seen = seen.lock().unwrap().clone();
        assert!(seen[0].1.contains(&"fk__echo".to_string()) && seen[0].1.contains(&"fk__big".to_string()));
        assert!(seen[0].0.contains("FAKE-PLUGIN-RULES"));
        assert_eq!(tool_results(&ev)[0].2["data"], json!({"word": "air", "aqi": 42}));
        assert!(matches!(ev.last().unwrap(), AgentEvent::Done { reply, .. } if reply == "AQI 42."));

        let offered: Arc<Mutex<Vec<Vec<String>>>> = Arc::new(Mutex::new(vec![]));
        let o2 = offered.clone();
        let plain = model(move |_, o| {
            o2.lock().unwrap().push(o.extra_tools.iter().map(|t| t["function"]["name"].as_str().unwrap().to_string()).collect());
            deltas(vec![Delta::content("ok")])
        });
        run(&Db::memory(), &user("hi"), StreamOpts { complete: Some(plain), plugins: vec![], host: Some(host.clone()), ..Default::default() }).await;
        assert!(offered.lock().unwrap()[0].is_empty());
        host.close_all().await;
    }

    #[test]
    fn the_guard_blocks_repeated_reads_but_not_writes_or_widgets() {
        let mut g = Guard::new(false);
        let a = json!({"query": "milk"});
        assert!(g.check("find_product", &a).is_none());
        assert!(g.check("find_product", &a).unwrap().contains("already ran"));
        assert!(g.check("find_product", &json!({"query": "eggs"})).is_none());
        for _ in 0..3 {
            assert!(g.check("ycity__add_to_cart", &json!({"productId": 5, "count": 2})).is_none());
            assert!(g.check("show_widget", &json!({"widget": "cart"})).is_none());
            assert!(g.check("ycity__get_cart", &json!({})).is_none());
        }
    }

    #[test]
    fn the_guard_caps_web_lookups_per_answer_and_research_gets_more() {
        let mut g = Guard::new(false);
        for i in 0..WEB_BUDGET {
            assert!(g.check("web_search", &json!({"query": format!("q{i}")})).is_none(), "{i}");
        }
        assert!(g.check("web_search", &json!({"query": "one more"})).unwrap().contains("budget"));
        assert!(g.check("web_extract", &json!({"urls": ["https://a.example"]})).unwrap().contains("budget"));
        assert!(g.check("find_product", &json!({"query": "milk"})).is_none());
        let mut r = Guard::new(true);
        for i in 0..WEB_BUDGET_RESEARCH {
            assert!(r.check("web_search", &json!({"query": format!("q{i}")})).is_none(), "{i}");
        }
        assert!(r.check("web_search", &json!({"query": "x"})).unwrap().contains("budget"));
        assert!(r.check("web_research", &json!({"question": "deep"})).is_none());
    }

    #[tokio::test]
    async fn an_identical_lookup_in_one_answer_is_not_run_twice() {
        let db = milk_db("2026-12-11T10:00:00Z", true);
        let round = counter();
        let r2 = round.clone();
        let model = model(move |_, _| match bump(&r2) {
            1 => deltas(vec![call(0, "a", "find_product", json!({"item": "milk"})), call(1, "b", "find_product", json!({"item": "milk"}))]),
            _ => deltas(vec![Delta::content("Done.")]),
        });
        let ev = run(&db, &user("milk"), with(model)).await;
        let res = tool_results(&ev);
        assert_eq!(res.len(), 2);
        assert!(res[0].2.get("error").is_none());
        assert!(res[1].2["error"].as_str().unwrap().contains("already ran"));
    }
}
