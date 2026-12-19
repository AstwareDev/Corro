use crate::db::Db;
use crate::geo::{self, LatLon};
use chrono::{DateTime, Datelike, Offset, TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use futures::future::BoxFuture;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    pub lat: f64,
    pub lon: f64,
    pub acc: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UserContext {
    pub tz: Option<String>,
    pub lang: Option<String>,
    pub location: Option<Location>,
}

impl UserContext {
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        if let Some(t) = &self.tz {
            m.insert("tz".into(), json!(t));
        }
        if let Some(l) = &self.lang {
            m.insert("lang".into(), json!(l));
        }
        if let Some(l) = &self.location {
            let mut o = Map::new();
            o.insert("lat".into(), json!(l.lat));
            o.insert("lon".into(), json!(l.lon));
            if let Some(a) = l.acc {
                o.insert("acc".into(), json!(a));
            }
            m.insert("location".into(), Value::Object(o));
        }
        Value::Object(m)
    }
}

fn in_armenia(lat: f64, lon: f64) -> bool {
    lat > 38.8 && lat < 41.4 && lon > 43.4 && lon < 46.7
}

static ZONE_CHARS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_+\-/]+$").unwrap());

fn zone(tz: &str) -> Option<Tz> {
    tz.parse::<Tz>().ok().or_else(|| Tz::from_str_insensitive(tz).ok())
}

fn js_round(x: f64) -> f64 {
    crate::units::js_round(x)
}

fn finite(v: Option<&Value>) -> Option<f64> {
    v.and_then(|x| x.as_f64()).filter(|x| x.is_finite())
}

pub fn parse_context(raw: &Value) -> Option<UserContext> {
    let r = raw.as_object()?;
    let mut out = UserContext::default();
    if let Some(tz) = r.get("tz").and_then(|v| v.as_str()) {
        if tz.chars().count() <= 64 && ZONE_CHARS.is_match(tz) && zone(tz).is_some() {
            out.tz = Some(tz.to_string());
        }
    }
    if let Some(l) = r.get("lang").and_then(|v| v.as_str()) {
        if l == "en" || l == "ru" || l == "hy" {
            out.lang = Some(l.to_string());
        }
    }
    if let Some(l) = r.get("location").filter(|l| l.is_object()) {
        if let (Some(lat), Some(lon)) = (finite(l.get("lat")), finite(l.get("lon"))) {
            if lat.abs() <= 90.0 && lon.abs() <= 180.0 {
                out.location = Some(Location {
                    lat: js_round(lat * 1000.0) / 1000.0,
                    lon: js_round(lon * 1000.0) / 1000.0,
                    acc: finite(l.get("acc")).map(js_round),
                });
            }
        }
    }
    if out.tz.is_some() || out.lang.is_some() || out.location.is_some() {
        Some(out)
    } else {
        None
    }
}

fn part_of_day(h: u32) -> &'static str {
    if h < 5 {
        "night"
    } else if h < 12 {
        "morning"
    } else if h < 17 {
        "afternoon"
    } else if h < 22 {
        "evening"
    } else {
        "night"
    }
}

const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

pub struct LocalTime {
    pub text: String,
    pub hour: u32,
}

pub fn local_time(tz: &str, now: DateTime<Utc>) -> LocalTime {
    let z = zone(tz).unwrap_or(chrono_tz::UTC);
    let t = z.from_utc_datetime(&now.naive_utc());
    let secs = t.offset().fix().local_minus_utc();
    let offset = if secs == 0 {
        "UTC+00:00".to_string()
    } else {
        let sign = if secs < 0 { '-' } else { '+' };
        let a = secs.abs();
        let (h, m, s) = (a / 3600, (a % 3600) / 60, a % 60);
        if s != 0 {
            format!("UTC{sign}{h:02}:{m:02}:{s:02}")
        } else {
            format!("UTC{sign}{h:02}:{m:02}")
        }
    };
    let hour = t.hour();
    let text = format!(
        "{} {} {} {}, {:02}:{:02} ({}, {}), {}",
        WEEKDAYS[t.weekday().num_days_from_monday() as usize],
        t.day(),
        MONTHS[t.month0() as usize],
        t.year(),
        hour,
        t.minute(),
        tz,
        offset,
        part_of_day(hour)
    );
    LocalTime { text, hour }
}

pub type ReverseFn = Arc<dyn Fn(Db, LatLon) -> BoxFuture<'static, anyhow::Result<Option<String>>> + Send + Sync>;

pub fn default_reverse() -> ReverseFn {
    Arc::new(|db: Db, p: LatLon| Box::pin(async move { Ok(geo::reverse_geocode(&db, p, &crate::http::default_getter()).await) }))
}

pub async fn context_block(db: &Db, ctx: Option<&UserContext>, now: DateTime<Utc>, reverse: Option<ReverseFn>) -> String {
    let Some(ctx) = ctx else { return String::new() };
    let mut lines: Vec<String> = vec![];
    if let Some(tz) = &ctx.tz {
        lines.push(format!("- Local time: {}.", local_time(tz, now).text));
        if tz != "Asia/Yerevan" {
            lines.push(format!("- Time in Armenia (where the shops and banks are): {}.", local_time("Asia/Yerevan", now).text));
        }
    }
    if let Some(l) = &ctx.lang {
        lines.push(format!("- App language: {l}."));
    }
    let mut coords: Option<String> = None;
    if let Some(loc) = &ctx.location {
        if in_armenia(loc.lat, loc.lon) {
            let c = format!("{:.3}, {:.3}", loc.lat, loc.lon);
            let reverse = reverse.unwrap_or_else(default_reverse);
            let fut = reverse(db.clone(), LatLon { lat: loc.lat, lon: loc.lon });
            let label = match tokio::time::timeout(Duration::from_millis(3000), fut).await {
                Ok(Ok(l)) => l.filter(|s| !s.is_empty()),
                _ => None,
            };
            lines.push(format!("- Approximate location: {}({c}).", label.map(|l| format!("{l} ")).unwrap_or_default()));
            coords = Some(c);
        } else {
            lines.push("- The device is outside Armenia: do not use its position for store, exchange or taxi lookups; ask where in Armenia they mean.".into());
        }
    }
    if lines.is_empty() {
        return String::new();
    }
    let mut rules: Vec<String> = vec!["Use this quietly. Mention the time or the area only when it matters to the answer.".into()];
    if ctx.tz.is_some() {
        rules.push("Use the time for opening hours, \"open now\", late-night taxi or store availability, and \"today\"/\"tonight\".".into());
    }
    if let Some(c) = &coords {
        rules.push(format!("When the user says \"near me\", \"here\", \"from my place\", or names no place, pass \"{c}\" as the location (nearest_stores, compare_basket, best_exchange_rate) or the pickup `from` (taxi_price). A place the user names always wins. Never read the coordinates back to the user; naming the neighbourhood is fine."));
    }
    format!(
        "## USER CONTEXT (from the user's device; they can switch it off in Settings > Privacy)\n{}\n{}",
        lines.join("\n"),
        rules.iter().map(|r| format!("- {r}")).collect::<Vec<_>>().join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::getter_fn;

    fn now() -> DateTime<Utc> {
        "2026-12-13T10:32:00Z".parse().unwrap()
    }

    fn rev() -> Option<ReverseFn> {
        Some(Arc::new(|_db, _p| Box::pin(async { Ok(Some("Arabkir, Yerevan".to_string())) })))
    }

    fn ctx(tz: Option<&str>, lang: Option<&str>, loc: Option<(f64, f64)>) -> UserContext {
        UserContext { tz: tz.map(String::from), lang: lang.map(String::from), location: loc.map(|(lat, lon)| Location { lat, lon, acc: None }) }
    }

    #[test]
    fn parse_context_keeps_valid_and_rounds() {
        let c = parse_context(&json!({"tz": "Asia/Yerevan", "lang": "hy", "location": {"lat": 40.20549, "lon": 44.50987, "acc": 31.6}})).unwrap();
        assert_eq!(c.to_json(), json!({"tz": "Asia/Yerevan", "lang": "hy", "location": {"lat": 40.205, "lon": 44.51, "acc": 32.0}}));
    }

    #[test]
    fn parse_context_drops_bad_values() {
        assert!(parse_context(&json!({"tz": "Mars/Olympus", "lang": "xx", "location": {"lat": 999, "lon": 1}})).is_none());
        assert_eq!(parse_context(&json!({"tz": "../../etc", "lang": "en"})).unwrap().to_json(), json!({"lang": "en"}));
        assert!(parse_context(&Value::Null).is_none());
        assert!(parse_context(&json!("hi")).is_none());
        assert!(parse_context(&json!({"location": {"lat": "40", "lon": "44"}})).is_none());
    }

    #[test]
    fn local_time_uses_zone_offset_and_part_of_day() {
        assert_eq!(local_time("Asia/Yerevan", now()).text, "Sunday 13 December 2026, 14:32 (Asia/Yerevan, UTC+04:00), afternoon");
        assert!(local_time("America/New_York", now()).text.contains("05:32 (America/New_York, UTC-05:00), morning"));
        assert!(local_time("UTC", now()).text.contains("UTC+00:00"));
        let late = local_time("Asia/Yerevan", "2026-12-13T21:30:00Z".parse().unwrap()).text;
        assert!(Regex::new(r"01:30 .*night$").unwrap().is_match(&late));
    }

    #[tokio::test]
    async fn context_block_tells_time_language_place() {
        let db = Db::memory();
        let b = context_block(&db, Some(&ctx(Some("Asia/Yerevan"), Some("hy"), Some((40.205, 44.51)))), now(), rev()).await;
        assert!(b.contains("Local time: Sunday 13 December 2026, 14:32"));
        assert!(b.contains("App language: hy"));
        assert!(b.contains("Approximate location: Arabkir, Yerevan (40.205, 44.510)"));
        assert!(b.contains("pass \"40.205, 44.510\" as the location"));
        assert!(b.contains("Never read the coordinates back"));
        assert!(b.contains("Settings > Privacy"));
    }

    #[tokio::test]
    async fn context_block_adds_armenia_time() {
        let db = Db::memory();
        let b = context_block(&db, Some(&ctx(Some("America/New_York"), None, None)), now(), rev()).await;
        assert!(b.contains("05:32 (America/New_York"));
        assert!(b.contains("Time in Armenia"));
        assert!(b.contains("14:32 (Asia/Yerevan"));
    }

    #[tokio::test]
    async fn context_block_switches() {
        let db = Db::memory();
        let no_time = context_block(&db, Some(&ctx(None, None, Some((40.205, 44.51)))), now(), rev()).await;
        assert!(!no_time.contains("Local time"));
        assert!(no_time.contains("40.205"));
        let no_loc = context_block(&db, Some(&ctx(Some("Asia/Yerevan"), None, None)), now(), rev()).await;
        assert!(!Regex::new(r"(?i)location|40\.").unwrap().is_match(&no_loc));
        assert_eq!(context_block(&db, None, now(), rev()).await, "");
    }

    #[tokio::test]
    async fn context_block_outside_armenia() {
        let db = Db::memory();
        let b = context_block(&db, Some(&ctx(None, None, Some((48.857, 2.352)))), now(), rev()).await;
        assert!(b.contains("outside Armenia"));
        assert!(!b.contains("48.857"));
    }

    #[tokio::test]
    async fn context_block_failing_reverse_geocoder() {
        let db = Db::memory();
        let boom: ReverseFn = Arc::new(|_db, _p| Box::pin(async { Err(anyhow::anyhow!("offline")) }));
        let b = context_block(&db, Some(&ctx(None, None, Some((40.205, 44.51)))), now(), Some(boom)).await;
        assert!(b.contains("Approximate location: (40.205, 44.510)"));
    }

    #[tokio::test]
    async fn reverse_geocode_caches_per_cell_and_not_outages() {
        let db = Db::memory();
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let c2 = calls.clone();
        let get = getter_fn(move |_u| {
            c2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(json!({"address": {"suburb": "Arabkir", "city": "Yerevan", "country": "Armenia"}}).to_string())
        });
        assert_eq!(geo::reverse_geocode(&db, LatLon { lat: 40.2051, lon: 44.5099 }, &get).await.as_deref(), Some("Arabkir, Yerevan"));
        assert_eq!(geo::reverse_geocode(&db, LatLon { lat: 40.2054, lon: 44.5101 }, &get).await.as_deref(), Some("Arabkir, Yerevan"));
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let down = getter_fn(|_u| Err(anyhow::anyhow!("offline")));
        assert_eq!(geo::reverse_geocode(&db, LatLon { lat: 40.3, lon: 44.6 }, &down).await, None);
        let town = getter_fn(|_u| Ok(json!({"address": {"town": "Abovyan"}}).to_string()));
        assert_eq!(geo::reverse_geocode(&db, LatLon { lat: 40.3, lon: 44.6 }, &town).await.as_deref(), Some("Abovyan"));
    }
}
