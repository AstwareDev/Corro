use crate::config::env;
use crate::db::Db;
use crate::http::client;
use anyhow::{anyhow, Result};
use regex::Regex;
use serde_json::json;
use std::sync::LazyLock;
use std::time::Duration;

pub const MAX_CHARS: usize = 2500;
const DEFAULT_VOICE: &str = "XrExE9yKIg1WjnnlVkGX";
const DEFAULT_MODEL: &str = "eleven_v4";
const KEEP_CLIPS: usize = 300;

static FENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)```.*?```").unwrap());
static IMAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[[^\]]*\]\([^)]*\)").unwrap());
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]+)\]\([^)]*\)").unwrap());
static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https?://\S+").unwrap());
static RULE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\s|:\-_*=]+$").unwrap());
static LEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:#{1,6}\s+|>\s*|[-*+•]\s+|\d{1,2}[.)]\s+)").unwrap());
static MARKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*+|~~|`").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]{2,}").unwrap());

pub fn configured() -> bool {
    env("ELEVENLABS_API_KEY").is_some()
}

fn voice() -> String {
    env("ELEVENLABS_VOICE_ID").unwrap_or_else(|| DEFAULT_VOICE.into())
}

fn model() -> String {
    env("ELEVENLABS_MODEL").unwrap_or_else(|| DEFAULT_MODEL.into())
}

fn dram_word(lang: &str) -> &'static str {
    match lang {
        "hy" => "դրամ",
        "ru" => "драм",
        _ => "dram",
    }
}

fn cut(text: &str) -> String {
    if text.chars().count() <= MAX_CHARS {
        return text.to_string();
    }
    let head: String = text.chars().take(MAX_CHARS).collect();
    match head.rfind(['.', '!', '?', '։', '\n']) {
        Some(i) if i > MAX_CHARS / 2 => head[..i + head[i..].chars().next().map_or(1, |c| c.len_utf8())].trim().to_string(),
        _ => head.trim().to_string(),
    }
}

pub fn speakable(text: &str, lang: &str) -> String {
    let t = FENCE.replace_all(text, " ");
    let t = IMAGE.replace_all(&t, "");
    let t = LINK.replace_all(&t, "$1");
    let t = URL.replace_all(&t, "");
    let word = dram_word(lang);
    let mut lines: Vec<String> = vec![];
    for raw in t.lines() {
        let mut l = raw.trim().to_string();
        if l.is_empty() || RULE.is_match(&l) {
            continue;
        }
        if l.starts_with('|') {
            l = l.trim_matches('|').split('|').map(str::trim).filter(|c| !c.is_empty()).collect::<Vec<_>>().join(", ");
        }
        l = LEAD.replace(&l, "").to_string();
        l = MARKS.replace_all(&l, "").replace('֏', &format!(" {word}"));
        l = SPACES.replace_all(l.trim(), " ").to_string();
        if l.is_empty() {
            continue;
        }
        if !l.ends_with(['.', '!', '?', '։', ':', ';', '…']) {
            l.push('.');
        }
        lines.push(l);
    }
    cut(&lines.join("\n"))
}

fn cache_key(text: &str) -> String {
    format!("{}|{}|{}", voice(), model(), text)
}

fn cached(db: &Db, key: &str) -> Option<Vec<u8>> {
    db.conn().query_row("SELECT audio FROM tts_cache WHERE key = ?1", [key], |r| r.get::<_, Vec<u8>>(0)).ok()
}

fn remember(db: &Db, key: &str, audio: &[u8]) {
    let c = db.conn();
    let _ = c.execute("INSERT OR REPLACE INTO tts_cache (key, audio, created_at) VALUES (?1, ?2, ?3)", rusqlite::params![key, audio, chrono::Utc::now().to_rfc3339()]);
    let _ = c.execute(
        "DELETE FROM tts_cache WHERE key NOT IN (SELECT key FROM tts_cache ORDER BY created_at DESC LIMIT ?1)",
        [KEEP_CLIPS as i64],
    );
}

async fn synthesize(text: &str) -> Result<Vec<u8>> {
    let key = env("ELEVENLABS_API_KEY").ok_or_else(|| anyhow!("ELEVENLABS_API_KEY is not set"))?;
    let url = format!("https://api.elevenlabs.io/v1/text-to-speech/{}?output_format=mp3_44100_64", urlencoding::encode(&voice()));
    let res = client()
        .post(url)
        .header("xi-api-key", key)
        .timeout(Duration::from_secs(60))
        .json(&json!({"text": text, "model_id": model()}))
        .send()
        .await?;
    let status = res.status();
    if !status.is_success() {
        let body = res.text().await.unwrap_or_default();
        return Err(anyhow!("ElevenLabs HTTP {}: {}", status.as_u16(), body.chars().take(200).collect::<String>()));
    }
    let bytes = res.bytes().await?;
    if bytes.is_empty() {
        return Err(anyhow!("ElevenLabs returned no audio"));
    }
    Ok(bytes.to_vec())
}

pub async fn speak(db: &Db, text: &str) -> Result<Vec<u8>> {
    let key = cache_key(text);
    if let Some(audio) = cached(db, &key) {
        return Ok(audio);
    }
    let audio = synthesize(text).await?;
    remember(db, &key, &audio);
    Ok(audio)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_markdown_and_keeps_the_words() {
        let md = "## Cheapest milk\n\n**Yerevan City** is cheapest at 580 ֏ per litre.\n\n- Parma: 630 ֏\n- SAS: 695 ֏\n\nSee [the store](https://yerevan-city.am/milk) or https://parma.am/x for more.\n\n```json\n{\"a\":1}\n```\n\n---\n| Store | Price |\n|---|---|\n| SAS | 695 |";
        let out = speakable(md, "en");
        assert_eq!(
            out,
            "Cheapest milk.\nYerevan City is cheapest at 580 dram per litre.\nParma: 630 dram.\nSAS: 695 dram.\nSee the store or for more.\nStore, Price.\nSAS, 695."
        );
        assert!(!out.contains('*') && !out.contains('#') && !out.contains("http") && !out.contains("json"));
    }

    #[test]
    fn says_dram_in_the_language_of_the_app() {
        assert_eq!(speakable("Գինը 480 ֏։", "hy"), "Գինը 480 դրամ։");
        assert_eq!(speakable("Цена 480 ֏.", "ru"), "Цена 480 драм.");
    }

    #[test]
    fn empty_or_decoration_only_text_is_nothing_to_say() {
        assert_eq!(speakable("", "en"), "");
        assert_eq!(speakable("  \n---\n```x```\n", "en"), "");
    }

    #[test]
    fn long_answers_are_cut_at_a_sentence_end() {
        let sentence = "The cheapest basket is at Yerevan City today. ";
        let long = sentence.repeat(200);
        let out = speakable(&long, "en");
        assert!(out.chars().count() <= MAX_CHARS);
        assert!(out.ends_with("today."));
        let no_stops = "word ".repeat(1000);
        assert!(speakable(&no_stops, "en").chars().count() <= MAX_CHARS);
    }

    #[test]
    fn cut_never_splits_a_multibyte_character() {
        let arm = "Կաթը էժան է։ ".repeat(400);
        let out = speakable(&arm, "hy");
        assert!(out.chars().count() <= MAX_CHARS);
        assert!(out.ends_with('։'));
    }

    #[tokio::test]
    async fn a_remembered_clip_is_served_without_calling_the_api() {
        let db = Db::memory();
        let text = "Milk costs 580 dram.";
        remember(&db, &cache_key(text), b"ID3fake");
        assert_eq!(speak(&db, text).await.unwrap(), b"ID3fake".to_vec());
    }

    #[test]
    fn only_the_newest_clips_are_kept() {
        let db = Db::memory();
        for i in 0..(KEEP_CLIPS + 5) {
            db.conn()
                .execute("INSERT INTO tts_cache (key, audio, created_at) VALUES (?1, x'00', ?2)", rusqlite::params![format!("k{i}"), format!("2026-12-17T00:{:02}:{:02}Z", i / 60, i % 60)])
                .unwrap();
        }
        remember(&db, "newest", b"x");
        let n: i64 = db.conn().query_row("SELECT COUNT(*) FROM tts_cache", [], |r| r.get(0)).unwrap();
        assert_eq!(n as usize, KEEP_CLIPS);
        assert!(cached(&db, "newest").is_some());
        assert!(cached(&db, "k0").is_none());
    }
}
