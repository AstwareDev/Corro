use crate::agent::tools::{js_number, utf16_slice};
use crate::db::Db;
use crate::http::Getter;
use crate::plugins::host::{plugin_host, PluginHost, PluginStatus};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::VecDeque;
use std::sync::{Arc, LazyLock, Mutex};

const ID: &str = "yerevan-city";

fn allowed() -> Vec<String> {
    vec![ID.to_string()]
}

static NO_SESSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)no active .*session|log ?in|sign ?in").unwrap());
static PHONE_STRIP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\s()-]").unwrap());
static PHONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\+?\d{8,15}$").unwrap());
static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{3,8}$").unwrap());

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CartLine {
    pub product_id: i64,
    pub count: Option<i64>,
    pub grams: Option<i64>,
}

impl CartLine {
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("productId".into(), json!(self.product_id));
        if let Some(c) = self.count {
            m.insert("count".into(), json!(c));
        }
        if let Some(g) = self.grams {
            m.insert("grams".into(), json!(g));
        }
        Value::Object(m)
    }
}

fn error_of(r: &Value) -> Option<String> {
    r.get("error").and_then(|e| e.as_str()).filter(|e| !e.is_empty()).map(String::from)
}

pub fn valid_phone(s: &Value) -> bool {
    s.as_str().is_some_and(|x| PHONE.is_match(&PHONE_STRIP.replace_all(x, "")))
}

pub fn clean_phone(s: &str) -> String {
    PHONE_STRIP.replace_all(s, "").to_string()
}

pub fn valid_code(s: &Value) -> bool {
    s.as_str().is_some_and(|x| CODE.is_match(x.trim()))
}

static SENT: LazyLock<Mutex<VecDeque<i64>>> = LazyLock::new(|| Mutex::new(VecDeque::new()));

pub fn sms_allowed(now: i64) -> bool {
    let mut sent = SENT.lock().unwrap_or_else(|e| e.into_inner());
    while sent.front().is_some_and(|t| now - t > 600_000) {
        sent.pop_front();
    }
    if sent.len() >= 3 {
        return false;
    }
    sent.push_back(now);
    true
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn connected(host: &PluginHost) -> bool {
    host.status(ID) == Some(PluginStatus::Connected)
}

pub async fn city_status(host: Option<Arc<PluginHost>>) -> anyhow::Result<Value> {
    let host = host.unwrap_or_else(plugin_host);
    if !connected(&host) {
        return Ok(json!({"connected": false, "signedIn": false}));
    }
    let r = host.call("ycity__list_addresses", &json!({}), &allowed(), false).await?;
    match error_of(&r) {
        Some(e) if NO_SESSION.is_match(&e) => Ok(json!({"connected": true, "signedIn": false})),
        Some(e) => Ok(json!({"connected": true, "signedIn": false, "error": utf16_slice(&e, 200)})),
        None => Ok(json!({"connected": true, "signedIn": true})),
    }
}

pub async fn city_request_code(phone: &str, host: Option<Arc<PluginHost>>) -> anyhow::Result<Value> {
    let host = host.unwrap_or_else(plugin_host);
    let r = host.call("ycity__request_login_code", &json!({"phone": clean_phone(phone)}), &allowed(), false).await?;
    Ok(match error_of(&r) {
        Some(e) => json!({"ok": false, "error": utf16_slice(&e, 200)}),
        None => json!({"ok": true}),
    })
}

pub async fn city_confirm_code(phone: &str, code: &str, host: Option<Arc<PluginHost>>) -> anyhow::Result<Value> {
    let host = host.unwrap_or_else(plugin_host);
    let r = host.call("ycity__confirm_login_code", &json!({"phone": clean_phone(phone), "code": code.trim()}), &allowed(), false).await?;
    Ok(match error_of(&r) {
        Some(e) => json!({"ok": false, "error": utf16_slice(&e, 200)}),
        None => json!({"ok": true}),
    })
}

fn js_integer(x: f64) -> bool {
    x.is_finite() && x.fract() == 0.0
}

pub fn clean_lines(raw: &Value) -> Vec<CartLine> {
    let mut out = vec![];
    for x in raw.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        let field = |k: &str| match x {
            Value::Object(o) => o.get(k),
            _ => None,
        };
        let product_id = js_number(Some(field("productId").unwrap_or(&Value::String("x".into()))));
        let count = match field("count") {
            None | Some(Value::Null) => None,
            v => Some(js_number(v)),
        };
        let grams = match field("grams") {
            None | Some(Value::Null) => None,
            v => Some(js_number(v)),
        };
        if !js_integer(product_id) || product_id <= 0.0 {
            continue;
        }
        if let Some(c) = count.filter(|c| js_integer(*c) && *c >= 1.0 && *c <= 99.0) {
            out.push(CartLine { product_id: product_id as i64, count: Some(c as i64), grams: None });
        } else if let Some(g) = grams.filter(|g| js_integer(*g) && *g >= 50.0 && *g <= 20_000.0) {
            out.push(CartLine { product_id: product_id as i64, count: None, grams: Some(g as i64) });
        }
    }
    out.truncate(40);
    out
}

pub async fn city_fill_cart(lines: &[CartLine], host: Option<Arc<PluginHost>>) -> anyhow::Result<Value> {
    let host = host.unwrap_or_else(plugin_host);
    let base = |added: &[Value], missing: &[Value], failed: &[Value]| {
        let mut m = Map::new();
        m.insert("ok".into(), json!(false));
        m.insert("added".into(), Value::Array(added.to_vec()));
        m.insert("missing".into(), Value::Array(missing.to_vec()));
        m.insert("failed".into(), Value::Array(failed.to_vec()));
        m
    };
    if !connected(&host) {
        let mut m = base(&[], &[], &[]);
        m.insert("error".into(), json!("The Yerevan City plugin is not connected."));
        return Ok(Value::Object(m));
    }
    if lines.is_empty() {
        let mut m = base(&[], &[], &[]);
        m.insert("error".into(), json!("Nothing to add."));
        return Ok(Value::Object(m));
    }
    let mut added: Vec<Value> = vec![];
    let mut missing: Vec<Value> = vec![];
    let mut failed: Vec<Value> = vec![];
    for l in lines {
        let mut args = Map::new();
        args.insert("productId".into(), json!(l.product_id));
        match l.count.filter(|c| *c != 0) {
            Some(c) => {
                args.insert("count".into(), json!(c));
            }
            None => {
                if let Some(g) = l.grams {
                    args.insert("grams".into(), json!(g));
                }
            }
        }
        let r = host.call("ycity__add_to_cart", &Value::Object(args), &allowed(), false).await?;
        if let Some(e) = error_of(&r) {
            if NO_SESSION.is_match(&e) {
                let mut m = base(&added, &missing, &failed);
                m.insert("needs_login".into(), json!(true));
                m.insert("error".into(), json!("Sign in to yerevan-city.am first."));
                return Ok(Value::Object(m));
            }
            failed.push(json!({"productId": l.product_id, "error": utf16_slice(&e, 160)}));
            continue;
        }
        let item = r.get("data").and_then(|d| d.get("addedItem"));
        if item.is_some_and(|i| crate::agent::tools::js_truthy(i.get("isMissing"))) {
            let item = item.cloned().unwrap_or(Value::Null);
            host.call("ycity__remove_from_cart", &json!({"productId": l.product_id}), &allowed(), false).await?;
            let mut m = Map::new();
            m.insert("productId".into(), json!(l.product_id));
            if let Some(v) = item.get("availableCount") {
                m.insert("availableCount".into(), v.clone());
            }
            if let Some(v) = item.get("availableWeight") {
                m.insert("availableWeight".into(), v.clone());
            }
            missing.push(Value::Object(m));
        } else {
            added.push(l.to_json());
        }
    }
    let cart = host.call("ycity__get_cart", &json!({}), &allowed(), false).await?;
    let mut m = base(&added, &missing, &failed);
    if error_of(&cart).is_none() {
        if let Some(d) = cart.get("data").filter(|d| d.is_object() || d.is_array()) {
            m.insert("cart".into(), d.clone());
        }
    }
    m.insert("ok".into(), json!(!added.is_empty()));
    Ok(Value::Object(m))
}

const CARD_TTL_HOURS: i64 = 24;
const CARD_MAX: usize = 12;
const CITY_SITE: &str = "https://yerevan-city.am";
const CARD_API: &str = "https://apishopv2.yerevan-city.am/api/Product/GetPublic/";

static TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());

pub fn clean_ids(raw: &str) -> Vec<i64> {
    let mut out: Vec<i64> = vec![];
    for part in raw.split(',') {
        if let Ok(n) = part.trim().parse::<i64>() {
            if (1..=9_999_999_999).contains(&n) && !out.contains(&n) {
                out.push(n);
            }
        }
        if out.len() >= CARD_MAX {
            break;
        }
    }
    out
}

pub fn short_text(raw: Option<&str>, max: usize) -> String {
    let stripped = TAGS.replace_all(raw.unwrap_or(""), " ");
    let plain = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
    if plain.chars().count() <= max {
        return plain;
    }
    let cut: String = plain.chars().take(max).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > max / 2 => cut[..i].to_string(),
        _ => cut,
    };
    format!("{}…", cut.trim_end_matches(|c: char| matches!(c, ',' | ';' | ':' | '.' | '-' | ' ')))
}

fn safe_photo(url: Option<&str>) -> Option<String> {
    let u = url?;
    (u.starts_with("https://media.yerevan-city.am/") || u.starts_with("https://crmmediaapi.yerevan-city.am/")).then(|| u.to_string())
}

pub fn card_from_public(json: &str) -> Option<Value> {
    let root: Value = serde_json::from_str(json).ok()?;
    let d = root.get("data").filter(|d| d.is_object())?;
    let id = d.get("id").and_then(Value::as_i64)?;
    let s = |k: &str| d.get(k).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty());
    Some(json!({
        "id": id,
        "name": s("name"),
        "photo": safe_photo(s("photo")),
        "description": short_text(s("description"), 140),
        "brand": s("brandName"),
        "category": s("category"),
        "url": format!("{CITY_SITE}/shop/product-details/{id}"),
    }))
}

pub fn card_getter() -> Getter {
    Arc::new(|u: String| {
        Box::pin(async move {
            let r = crate::http::client().get(&u).timeout(std::time::Duration::from_secs(8)).send().await?;
            if !r.status().is_success() {
                anyhow::bail!("HTTP {}", r.status().as_u16());
            }
            Ok(r.text().await?)
        })
    })
}

pub async fn product_cards(db: &Db, ids: &[i64], get: &Getter) -> Vec<Value> {
    let tasks = ids.iter().map(|&id| {
        let db = db.clone();
        let get = get.clone();
        async move {
            let key = format!("ycity:card:{id}");
            if let Some(v) = crate::foodfacts::cache_get(&db, &key, CARD_TTL_HOURS) {
                return Some(v);
            }
            let body = get(format!("{CARD_API}{id}")).await.ok()?;
            let card = card_from_public(&body)?;
            crate::foodfacts::cache_put(&db, &key, &card);
            Some(card)
        }
    });
    futures::future::join_all(tasks).await.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::host::tests::{fixture, spec};

    fn host() -> Arc<PluginHost> {
        Arc::new(PluginHost::new(vec![spec("yerevan-city", "ycity", vec![fixture("fake-city-mcp.mjs")], "", &["request_login_code", "confirm_login_code"])]))
    }

    fn line(product_id: i64, count: Option<i64>, grams: Option<i64>) -> CartLine {
        CartLine { product_id, count, grams }
    }

    #[tokio::test]
    async fn yerevan_city_actions_from_signed_out_to_a_filled_cart() {
        let h = host();
        let some = || Some(h.clone());
        assert_eq!(city_status(some()).await.unwrap(), json!({"connected": false, "signedIn": false}));
        assert!(city_fill_cart(&[line(1, Some(1), None)], some()).await.unwrap()["error"].as_str().unwrap().contains("not connected"));

        h.connect("yerevan-city").await.unwrap();
        assert_eq!(city_status(some()).await.unwrap(), json!({"connected": true, "signedIn": false}));
        let r = city_fill_cart(&[line(1, Some(2), None)], some()).await.unwrap();
        assert_eq!(r["ok"], json!(false));
        assert_eq!(r["needs_login"], json!(true));
        assert_eq!(r["added"], json!([]));

        let names: Vec<String> = h.tool_defs(&["yerevan-city".to_string()]).iter().map(|t| t["function"]["name"].as_str().unwrap().to_string()).collect();
        assert!(names.contains(&"ycity__add_to_cart".to_string()));
        assert!(!names.contains(&"ycity__request_login_code".to_string()));
        assert!(!names.contains(&"ycity__confirm_login_code".to_string()));
        assert!(h.call("ycity__confirm_login_code", &json!({"phone": "+37441234567", "code": "1234"}), &["yerevan-city".to_string()], true).await.unwrap().get("error").is_some());

        assert_eq!(city_request_code("+374 41 234567", some()).await.unwrap(), json!({"ok": true}));
        assert_eq!(city_confirm_code("+37441234567", "0000", some()).await.unwrap()["ok"], json!(false));
        assert_eq!(city_confirm_code("+37441234567", "1234", some()).await.unwrap(), json!({"ok": true}));
        assert_eq!(city_status(some()).await.unwrap(), json!({"connected": true, "signedIn": true}));

        let r = city_fill_cart(&[line(11, Some(2), None), line(12, None, Some(500)), line(999, Some(1), None)], some()).await.unwrap();
        assert_eq!(r["ok"], json!(true));
        assert_eq!(r["added"].as_array().unwrap().iter().map(|x| x["productId"].as_i64().unwrap()).collect::<Vec<_>>(), vec![11, 12]);
        assert_eq!(r["missing"], json!([{"productId": 999, "availableCount": 0}]));
        assert_eq!(r["cart"]["items"].as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect::<Vec<_>>(), vec![11, 12]);
        assert_eq!(r["cart"]["deliveryFee"], json!(500));
        assert_eq!(r["cart"]["totalPrice"], json!(3000));
        h.close_all().await;
    }

    #[test]
    fn phone_and_code_validation() {
        assert!(valid_phone(&json!("+37441234567")));
        assert!(valid_phone(&json!("041 234 567")));
        assert!(!valid_phone(&json!("12")));
        assert!(!valid_phone(&json!("+374; rm -rf")));
        assert!(!valid_phone(&json!(5)));
        assert!(valid_code(&json!("1234")));
        assert!(!valid_code(&json!("12 34")));
        assert!(!valid_code(&json!("abcd")));
    }

    #[test]
    fn clean_lines_keeps_only_sane_integer_lines() {
        let raw = json!([{"productId": 5, "count": 2}, {"productId": 6, "grams": 500}, {"productId": 7, "count": 0}, {"productId": "x", "count": 1}, {"productId": 8, "count": 1.5}, {"productId": 9, "grams": 10}, null, {"productId": 10, "count": 100}]);
        assert_eq!(clean_lines(&raw), vec![line(5, Some(2), None), line(6, None, Some(500))]);
        let many: Vec<Value> = (1..=60).map(|i| json!({"productId": i, "count": 1})).collect();
        assert_eq!(clean_lines(&Value::Array(many)).len(), 40);
    }

    #[test]
    fn sms_requests_are_limited_to_three_per_ten_minutes() {
        let t: i64 = 5_000_000_000;
        assert_eq!([sms_allowed(t), sms_allowed(t + 1), sms_allowed(t + 2), sms_allowed(t + 3)], [true, true, true, false]);
        assert!(sms_allowed(t + 700_000));
    }

    const PUBLIC_MILK: &str = r#"{"success":true,"data":{"id":170174,"name":"Կաթ «Իգիթ» 3.2% 1լ","description":"<p>Fresh   milk,\n pasteurised.</p>","photo":"https://media.yerevan-city.am/api/Image/Resize/ProductPhoto/1163909.png","category":"Կաթ","brandName":"Իգիթ","barcode":"4850007260046","price":390.0}}"#;

    #[test]
    fn ids_are_parsed_deduplicated_and_capped() {
        assert_eq!(clean_ids("5, 6,5,x,-3,0,7"), vec![5, 6, 7]);
        assert_eq!(clean_ids(""), Vec::<i64>::new());
        assert_eq!(clean_ids("99999999999,1"), vec![1]);
        let many = (1..=40).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        assert_eq!(clean_ids(&many).len(), 12);
    }

    #[test]
    fn descriptions_lose_markup_and_stay_short() {
        assert_eq!(short_text(Some("<p>Fresh   milk,\n pasteurised.</p>"), 140), "Fresh milk, pasteurised.");
        assert_eq!(short_text(None, 10), "");
        let long = short_text(Some("one two three four five six seven eight nine ten"), 20);
        assert!(long.ends_with('…') && long.chars().count() <= 21, "{long}");
        assert!(!long.contains("  "));
    }

    #[test]
    fn a_public_product_becomes_a_card_with_only_trusted_photo_hosts() {
        let c = card_from_public(PUBLIC_MILK).unwrap();
        assert_eq!(c["id"], json!(170174));
        assert_eq!(c["name"], json!("Կաթ «Իգիթ» 3.2% 1լ"));
        assert_eq!(c["description"], json!("Fresh milk, pasteurised."));
        assert_eq!(c["brand"], json!("Իգիթ"));
        assert_eq!(c["url"], json!("https://yerevan-city.am/shop/product-details/170174"));
        assert_eq!(c["photo"], json!("https://media.yerevan-city.am/api/Image/Resize/ProductPhoto/1163909.png"));
        let evil = PUBLIC_MILK.replace("https://media.yerevan-city.am/", "https://evil.example/");
        assert_eq!(card_from_public(&evil).unwrap()["photo"], Value::Null);
        assert!(card_from_public("not json").is_none());
        assert!(card_from_public(r#"{"success":false,"data":null}"#).is_none());
    }

    #[tokio::test]
    async fn cards_are_fetched_once_cached_and_failures_are_skipped() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let get = crate::http::getter_fn(move |u| {
            seen.fetch_add(1, Ordering::SeqCst);
            if u.ends_with("/170174") {
                Ok(PUBLIC_MILK.to_string())
            } else {
                Err(anyhow::anyhow!("HTTP 500"))
            }
        });
        let db = Db::memory();
        let first = product_cards(&db, &[170174, 999], &get).await;
        assert_eq!(first.len(), 1);
        assert_eq!(first[0]["id"], json!(170174));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        let second = product_cards(&db, &[170174], &get).await;
        assert_eq!(second.len(), 1);
        assert_eq!(calls.load(Ordering::SeqCst), 2, "the cached card is not fetched again");
    }
}
