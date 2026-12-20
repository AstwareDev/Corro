use crate::agent::agent::ChatTurn;
use crate::agent::llm::{self, Effort, LlmClient, LlmError, Provider, Route};
use crate::agent::tools::utf16_slice;
use crate::config::env;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;
use std::time::Duration;

pub const DEFAULT_MODEL: &str = "qwen4-35b-a3b";
pub const COUNT: usize = 3;
const MAX_CHARS: usize = 90;
const TURNS: usize = 4;
const MAX_TOKENS: u32 = 600;
const WAIT: Duration = Duration::from_secs(25);

static THINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<think>.*?(?:</think>|$)").unwrap());
static MARKER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:[-*•]|\d{1,2}[.)])\s+").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

pub fn dedicated() -> bool {
    env("SUGGEST_BASE_URL").is_some()
}

pub fn model_name() -> String {
    if dedicated() {
        env("SUGGEST_MODEL").unwrap_or_else(|| DEFAULT_MODEL.into())
    } else {
        llm::route_for(None).model
    }
}

fn language(code: &str) -> &'static str {
    match code {
        "ru" => "Russian",
        "hy" => "Armenian",
        _ => "English",
    }
}

const EXAMPLES: [[&str; COUNT]; 3] = [
    ["Is there a cheaper store for the whole list?", "How much is a taxi to Yerevan City?", "Check the reputation of this brand"],
    ["Есть ли магазин дешевле для всего списка?", "Сколько стоит такси до Yerevan City?", "Проверь репутацию этого бренда"],
    ["Կա՞ ավելի էժան խանութ ամբողջ ցանկի համար", "Որքա՞ն արժե տաքսին մինչև Yerevan City", "Ստուգիր այս ապրանքանիշի հեղինակությունը"],
];

const ECHOES: [&str; 6] = ["json array", "one line", "no numbering", "reply with", "never repeat", "corro can act"];

fn examples(lang: &str) -> &'static [&'static str; COUNT] {
    match lang {
        "ru" => &EXAMPLES[1],
        "hy" => &EXAMPLES[2],
        _ => &EXAMPLES[0],
    }
}

pub fn system_prompt(lang: &str) -> String {
    let sample = json!(examples(lang));
    format!(
        "You write the next message a user could send to Corro, an assistant that helps people in Armenia spend less: grocery prices across Parma, SAS and Yerevan City, currency exchange rates, taxi fares, company register checks, product labels and nearby places.\n\
Read the conversation and propose {COUNT} different follow-up messages the user is most likely to want to send next.\n\
Rules:\n\
- Write as the user, in the first person, in the language of the user's last message ({} if unclear).\n\
- Each message is one line under {MAX_CHARS} characters and something Corro can act on.\n\
- Build on what Corro just answered: a cheaper or healthier alternative, another store, a nearby place, the same plan for another day, a taxi or bus comparison, a label or reputation check. Never generic.\n\
- Never repeat the user's last message. No numbering, no quotes, no emoji.\n\
- Reply with only a JSON array of {COUNT} strings, shaped like this example (the example only shows the format and language, never reuse its wording): {sample}",
        language(lang)
    )
}

pub fn messages_for(turns: &[ChatTurn], lang: &str) -> Vec<Value> {
    let start = turns.len().saturating_sub(TURNS);
    let transcript = turns[start..]
        .iter()
        .map(|t| {
            let (who, cap) = if t.role == "user" { ("User", 300) } else { ("Corro", 600) };
            format!("{who}: {}", utf16_slice(t.content.trim(), cap))
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    vec![
        json!({"role": "system", "content": system_prompt(lang)}),
        json!({"role": "user", "content": format!("Conversation so far:\n\n{transcript}\n\nWrite the {COUNT} messages now.")}),
    ]
}

fn tidy(raw: &str) -> String {
    let s = MARKER.replace(raw.trim(), "");
    let s = s.trim().trim_end_matches(',').trim_matches(|c: char| matches!(c, '"' | '\'' | '“' | '”' | '«' | '»' | '`'));
    SPACES.replace_all(s, " ").trim().to_string()
}

pub fn parse(raw: &str, last_user: &str) -> Vec<String> {
    let text = THINK.replace_all(raw, "");
    let from_json: Vec<String> = match (text.find('['), text.rfind(']')) {
        (Some(a), Some(b)) if a < b => serde_json::from_str::<Vec<Value>>(&text[a..=b])
            .map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default(),
        _ => vec![],
    };
    let candidates: Vec<String> = if from_json.is_empty() {
        text.lines().filter(|l| !l.trim_start().starts_with(['[', ']', '{', '}'])).map(String::from).collect()
    } else {
        from_json
    };
    let last = last_user.trim().to_lowercase();
    let mut out: Vec<String> = vec![];
    for c in candidates {
        let s = tidy(&c);
        let low = s.to_lowercase();
        let n = s.chars().count();
        let copied = EXAMPLES.iter().flatten().any(|e| e.to_lowercase() == low) || ECHOES.iter().any(|e| low.contains(e));
        if n < 3 || n > MAX_CHARS || low == last || copied || out.iter().any(|o| o.to_lowercase() == low) {
            continue;
        }
        out.push(s);
        if out.len() == COUNT {
            break;
        }
    }
    out
}

fn setup() -> Result<(LlmClient, Route, Map<String, Value>), LlmError> {
    let mut params;
    let client;
    let route;
    if let Some(url) = env("SUGGEST_BASE_URL") {
        route = Route { provider: Provider::Custom, url, model: model_name() };
        params = Map::new();
        params.insert("chat_template_kwargs".into(), json!({"enable_thinking": false}));
        client = llm::llm_client_keyed(route.clone(), env("SUGGEST_API_KEY"));
    } else {
        route = llm::route_for(None);
        params = llm::provider_params(Effort::Off, route.provider);
        client = llm::llm_client(route.clone())?;
    }
    params.insert("temperature".into(), json!(0.7));
    Ok((client, route, params))
}

pub async fn suggest(turns: &[ChatTurn], lang: &str) -> Result<Vec<String>, LlmError> {
    let (client, route, params) = setup()?;
    let body = Value::Object(llm::chat_body(&route.model, &messages_for(turns, lang), false, MAX_TOKENS, None, params));
    let res = tokio::time::timeout(WAIT, client.complete(&body, None))
        .await
        .map_err(|_| LlmError::new("Suggestions timed out."))?
        .map_err(|e| llm::friendly(e, &route))?;
    let content = res.pointer("/choices/0/message/content").and_then(|c| c.as_str()).unwrap_or("");
    let last_user = turns.iter().rev().find(|t| t.role == "user").map(|t| t.content.as_str()).unwrap_or("");
    Ok(parse(content, last_user))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(role: &str, content: &str) -> ChatTurn {
        ChatTurn { role: role.into(), content: content.into(), images: vec![] }
    }

    #[test]
    fn reads_a_json_array_even_inside_prose_and_thinking() {
        let raw = "<think>they bought milk</think>Here you go:\n[\"Which store has cheaper eggs?\", \"Is Marianna milk healthy?\", \"Taxi to Parma from Arabkir\"]";
        assert_eq!(parse(raw, "milk"), vec!["Which store has cheaper eggs?", "Is Marianna milk healthy?", "Taxi to Parma from Arabkir"]);
    }

    #[test]
    fn falls_back_to_lines_and_strips_markers_and_quotes() {
        let raw = "1. \"Cheapest bread near me\"\n- Best rate for 200 EUR\n* «Check this company»\n";
        assert_eq!(parse(raw, ""), vec!["Cheapest bread near me", "Best rate for 200 EUR", "Check this company"]);
    }

    #[test]
    fn drops_repeats_empties_and_overlong_lines_and_caps_the_count() {
        let long = "x".repeat(MAX_CHARS + 1);
        let raw = json!(["Same as before", "Milk prices", "milk prices", "", long, "A", "Eggs", "Bread", "Rice"]).to_string();
        assert_eq!(parse(&raw, "same as BEFORE"), vec!["Milk prices", "Eggs", "Bread"]);
    }

    #[test]
    fn rejects_echoed_instructions_and_copied_examples() {
        let raw = json!(["Reply with only a JSON array of 3 strings.", "Never repeat the user's last message.", "Is there a cheaper store for the whole list?", "Rice at Parma"]).to_string();
        assert_eq!(parse(&raw, ""), vec!["Rice at Parma"]);
    }

    #[test]
    fn every_language_has_its_own_example_in_the_prompt() {
        assert!(system_prompt("hy").contains("Կա՞ ավելի էժան"));
        assert!(system_prompt("ru").contains("Есть ли магазин"));
        assert!(system_prompt("en").contains("Is there a cheaper store"));
    }

    #[test]
    fn an_unfinished_thinking_block_yields_nothing() {
        assert!(parse("<think>still deciding which store", "").is_empty());
        assert!(parse("", "").is_empty());
    }

    #[test]
    fn the_prompt_names_the_language_and_keeps_only_the_latest_turns() {
        assert!(system_prompt("hy").contains("Armenian"));
        assert!(system_prompt("ru").contains("Russian"));
        assert!(system_prompt("xx").contains("English"));
        let turns: Vec<ChatTurn> = (0..6).map(|i| turn(if i % 2 == 0 { "user" } else { "assistant" }, &format!("turn {i}"))).collect();
        let m = messages_for(&turns, "en");
        let body = m[1]["content"].as_str().unwrap();
        assert!(!body.contains("turn 1") && body.contains("turn 2") && body.contains("Corro: turn 5"));
        assert_eq!(m[0]["role"], "system");
    }

    #[test]
    fn long_turns_are_cut() {
        let m = messages_for(&[turn("user", &"a".repeat(2000)), turn("assistant", &"b".repeat(2000))], "en");
        assert!(m[1]["content"].as_str().unwrap().len() < 1300);
    }
}
