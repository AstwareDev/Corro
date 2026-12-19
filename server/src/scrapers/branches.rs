use crate::db::{now, upsert_branches, Branch, Db};
use crate::http::get;
use anyhow::Result;
use scraper::{Html, Selector};
use serde_json::Value;
use std::sync::LazyLock;

pub mod js {
    use regex::Regex;
    use serde_json::Value;
    use std::sync::LazyLock;

    pub const WS_CLASS: &str = r"[\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]";
    pub const NOT_LINE_END: &str = r"[^\n\r\x{2028}\x{2029}]";

    static WS_RUN: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("{WS_CLASS}+")).unwrap());
    static FLOAT_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[+-]?(?:Infinity|(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)").unwrap());
    static INT_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[+-]?[0-9]+").unwrap());

    pub fn is_ws(c: char) -> bool {
        matches!(c, '\t' | '\n' | '\x0B' | '\x0C' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
    }

    pub fn trim(s: &str) -> &str {
        s.trim_matches(is_ws)
    }

    pub fn collapse_ws(s: &str) -> String {
        trim(&WS_RUN.replace_all(s, " ")).to_string()
    }

    pub fn parse_float(s: &str) -> f64 {
        let t = s.trim_start_matches(is_ws);
        let Some(m) = FLOAT_PREFIX.find(t) else { return f64::NAN };
        let lit = m.as_str();
        match lit.trim_start_matches(['+', '-']) {
            "Infinity" => {
                if lit.starts_with('-') {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                }
            }
            _ => lit.parse().unwrap_or(f64::NAN),
        }
    }

    pub fn parse_int(s: &str) -> f64 {
        let t = s.trim_start_matches(is_ws);
        INT_PREFIX.find(t).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(f64::NAN)
    }

    pub fn number_string(n: f64) -> String {
        if n.is_nan() {
            "NaN".into()
        } else if n.is_infinite() {
            if n > 0.0 { "Infinity".into() } else { "-Infinity".into() }
        } else if n == n.trunc() && n.abs() < 1e21 {
            format!("{}", n as i128)
        } else {
            format!("{n}")
        }
    }

    pub fn number(n: f64) -> Value {
        if n.is_finite() && n == n.trunc() && n.abs() < 9_007_199_254_740_992.0 {
            Value::from(n as i64)
        } else {
            Value::from(n)
        }
    }

    pub fn serialize_number<S: serde::Serializer>(n: &f64, s: S) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize(&number(*n), s)
    }

    pub fn to_string(v: &Value) -> String {
        match v {
            Value::Null => "null".into(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => match (n.as_i64(), n.as_u64()) {
                (Some(i), _) => i.to_string(),
                (_, Some(u)) => u.to_string(),
                _ => number_string(n.as_f64().unwrap_or(f64::NAN)),
            },
            Value::String(s) => s.clone(),
            Value::Array(a) => a.iter().map(|x| if x.is_null() { String::new() } else { to_string(x) }).collect::<Vec<_>>().join(","),
            Value::Object(_) => "[object Object]".into(),
        }
    }

    pub fn truthy(v: &Value) -> bool {
        match v {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
            Value::String(s) => !s.is_empty(),
            _ => true,
        }
    }

    fn array_index(k: &str) -> Option<u64> {
        if k == "0" {
            return Some(0);
        }
        if k.is_empty() || k.starts_with('0') || !k.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        k.parse::<u64>().ok().filter(|n| *n < u32::MAX as u64)
    }

    pub fn entries(m: &serde_json::Map<String, Value>) -> Vec<(&String, &Value)> {
        let mut idx: Vec<(u64, &String, &Value)> = Vec::new();
        let mut rest: Vec<(&String, &Value)> = Vec::new();
        for (k, v) in m {
            match array_index(k) {
                Some(n) => idx.push((n, k, v)),
                None => rest.push((k, v)),
            }
        }
        if idx.is_empty() {
            return rest;
        }
        idx.sort_by_key(|x| x.0);
        idx.into_iter().map(|(_, k, v)| (k, v)).chain(rest).collect()
    }
}

static PARMA_MARKERS: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"markersData\s*=\s*JSON\.parse\(JSON\.stringify\((\[[\s\S]*?\])\)\)").unwrap());
static SAS_POINT: LazyLock<Selector> = LazyLock::new(|| Selector::parse(".shops__point.js-map-point").unwrap());
static SAS_LABEL: LazyLock<Selector> = LazyLock::new(|| Selector::parse(".shops__point-list-label").unwrap());
static SAS_ADDRESS: LazyLock<Selector> = LazyLock::new(|| Selector::parse(".js-map-address .shops__point-list-label").unwrap());
static PHONE_RE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^[0-9+ ()-]{6,}$").unwrap());
static HOURS_RE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"[0-9]{1,2}:[0-9]{2}|24/7").unwrap());

fn clean_value(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => js::collapse_ws(s),
        _ => String::new(),
    }
}

fn num(v: Option<&Value>) -> Option<f64> {
    let n = match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(other) => js::parse_float(&js::to_string(other)),
        None => f64::NAN,
    };
    n.is_finite().then_some(n)
}

fn num_str(v: Option<&str>) -> Option<f64> {
    let n = js::parse_float(v.unwrap_or("undefined"));
    n.is_finite().then_some(n)
}

pub fn in_armenia(lat: Option<f64>, lon: Option<f64>) -> bool {
    match (lat, lon) {
        (Some(lat), Some(lon)) => lat > 38.8 && lat < 41.4 && lon > 43.4 && lon < 46.7,
        _ => false,
    }
}

pub fn parse_parma(html: &str) -> Result<Vec<Branch>> {
    let Some(m) = PARMA_MARKERS.captures(html) else { return Ok(Vec::new()) };
    let ts = now();
    let list: Vec<Value> = serde_json::from_str(&m[1])?;
    Ok(list
        .iter()
        .filter_map(|p| {
            let lat = num(p.get("lat"));
            let lon = num(p.get("lng"));
            if !in_armenia(lat, lon) {
                return None;
            }
            let address = p.get("address").filter(|a| js::truthy(a)).or(p.get("name"));
            Some(Branch {
                store: "parma".into(),
                branch_id: clean_value(address),
                name: clean_value(p.get("name")),
                address: Some(clean_value(p.get("address"))),
                lat: lat?,
                lon: lon?,
                hours: None,
                phone: None,
                kind: "supermarket".into(),
                scraped_at: ts.clone(),
            })
        })
        .collect())
}

pub fn parse_sas(html: &str) -> Vec<Branch> {
    let doc = Html::parse_document(html);
    let ts = now();
    let mut out = Vec::new();
    for el in doc.select(&SAS_POINT) {
        let lat = num_str(el.value().attr("data-lat"));
        let lon = num_str(el.value().attr("data-lon"));
        let (Some(lat_v), Some(lon_v)) = (lat, lon) else { continue };
        if !in_armenia(lat, lon) {
            continue;
        }
        let labels: Vec<String> = el.select(&SAS_LABEL).map(|l| js::collapse_ws(&l.text().collect::<String>())).collect();
        let address = js::collapse_ws(&el.select(&SAS_ADDRESS).flat_map(|a| a.text()).collect::<String>());
        let phone = labels.iter().find(|l| PHONE_RE.is_match(l)).cloned();
        let hours = labels.iter().find(|l| HOURS_RE.is_match(l)).cloned();
        out.push(Branch {
            store: "sas".into(),
            branch_id: el.value().attr("data-point-id").map(str::to_string).unwrap_or_else(|| address.clone()),
            name: address.clone(),
            address: Some(address),
            lat: lat_v,
            lon: lon_v,
            hours,
            phone,
            kind: "supermarket".into(),
            scraped_at: ts.clone(),
        });
    }
    out
}

fn first5(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).map(|s| s.chars().take(5).collect()).unwrap_or_default()
}

pub fn parse_yc(json: &str) -> Result<Vec<Branch>> {
    let r: Value = serde_json::from_str(json)?;
    let ts = now();
    let empty = Vec::new();
    let stores = r.get("data").and_then(|d| d.get("stores")).and_then(Value::as_array).unwrap_or(&empty);
    Ok(stores
        .iter()
        .filter_map(|s| {
            let lat = s.get("lat").and_then(Value::as_f64);
            let lon = s.get("lng").and_then(Value::as_f64);
            if !in_armenia(lat, lon) {
                return None;
            }
            let (lat, lon) = (lat?, lon?);
            let start = s.get("startTime");
            let end = s.get("endTime");
            let truthy = |k: &str| s.get(k).is_some_and(js::truthy);
            Some(Branch {
                store: "yerevancity".into(),
                branch_id: format!("{lat:.5},{lon:.5}"),
                name: clean_value(s.get("name")),
                address: Some(clean_value(s.get("address"))),
                lat,
                lon,
                hours: if start != end { Some(format!("{}-{}", first5(start), first5(end))) } else { None },
                phone: s.get("phoneNumber").filter(|p| js::truthy(p)).map(js::to_string),
                kind: if truthy("isBakery") && !truthy("isInMall") { "bakery" } else { "supermarket" }.into(),
                scraped_at: ts.clone(),
            })
        })
        .collect())
}

async fn fetch_source(name: &str) -> Result<Vec<Branch>> {
    match name {
        "parma" => parse_parma(&get("https://parma.am/hy/map").await?),
        "sas" => Ok(parse_sas(&get("https://www.sas.am/en/about/our-supermarkets/").await?)),
        _ => parse_yc(&get("https://apishopv2.yerevan-city.am/api/Store/GetAllWeb").await?),
    }
}

fn replace_store(db: &Db, name: &str, rows: &[Branch]) -> Result<()> {
    db.conn().prepare_cached("DELETE FROM branches WHERE store=?1")?.execute([name])?;
    upsert_branches(db, rows)
}

pub async fn run(db: &Db, _args: Option<Vec<String>>) -> Result<Value> {
    let mut total = 0usize;
    for name in ["parma", "sas", "yerevancity"] {
        let result = match fetch_source(name).await {
            Ok(rows) => {
                if rows.is_empty() {
                    Ok(rows.len())
                } else {
                    replace_store(db, name, &rows).map(|_| rows.len())
                }
            }
            Err(e) => Err(e),
        };
        match result {
            Ok(n) => {
                crate::ops::info("scraper", format!("branches {name}: {n}"));
                total += n;
            }
            Err(e) => crate::ops::warn("scraper", format!("branches {name} failed: {e}")),
        }
    }
    Ok(Value::from(total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_armenia_rejects_zero_and_swapped_coordinates() {
        assert!(in_armenia(Some(40.18), Some(44.5)));
        assert!(!in_armenia(Some(0.0), Some(0.0)));
        assert!(!in_armenia(Some(44.5), Some(40.18)));
    }

    #[test]
    fn parma_markers_data_json() {
        let html = "<script>let markersData = JSON.parse(JSON.stringify([{\"name\":\"Pushkin 49\",\"address\":\"Pushkin 49\",\"lat\":\"40.18533200\",\"lng\":\"44.50857600\"},{\"name\":\"bad\",\"address\":\"x\",\"lat\":\"0\",\"lng\":\"0\"}]))\n\nvar map;</script>";
        let r = parse_parma(html).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].store, "parma");
        assert_eq!(r[0].lat, 40.185332);
        assert_eq!(r[0].lon, 44.508576);
    }

    #[test]
    fn sas_shop_points_with_address_hours_phone() {
        let html = r#"<div class="shops__point js-map-point" data-lat="40.198786" data-lon="44.501183" data-point-id="964389"><div class="shops__point-list">
      <div class="shops__point-list-item"><span class="shops__point-list-label">24/7</span></div>
      <button class="shops__point-list-item js-map-address"><span class="shops__point-list-label">63 Avet Avetisyan St</span></button>
      <a class="shops__point-list-item" href="tel:538888"><span class="shops__point-list-label">538888</span></a></div></div>"#;
        let b = &parse_sas(html)[0];
        assert_eq!(b.store, "sas");
        assert_eq!(b.branch_id, "964389");
        assert_eq!(b.address.as_deref(), Some("63 Avet Avetisyan St"));
        assert_eq!(b.hours.as_deref(), Some("24/7"));
        assert_eq!(b.phone.as_deref(), Some("538888"));
    }

    #[test]
    fn yerevan_city_api_json_null_safe_bakery_typing() {
        let json = serde_json::json!({ "data": { "stores": [
            { "name": "Komitas 60", "address": null, "isInMall": false, "isBakery": false, "phoneNumber": "", "lat": 40.2, "lng": 44.5, "startTime": "08:30:00", "endTime": "00:00:00" },
            { "name": "Counter", "address": "x", "isInMall": false, "isBakery": true, "phoneNumber": "", "lat": 40.1, "lng": 44.4, "startTime": "00:00:00", "endTime": "00:00:00" },
            { "name": "Broken", "address": "x", "isInMall": false, "isBakery": false, "phoneNumber": "", "lat": 0, "lng": 0, "startTime": "", "endTime": "" }
        ] } })
        .to_string();
        let r = parse_yc(&json).unwrap();
        let got: Vec<(String, String, Option<String>)> = r.iter().map(|b| (b.name.clone(), b.kind.clone(), b.hours.clone())).collect();
        assert_eq!(got, vec![("Komitas 60".into(), "supermarket".into(), Some("08:30-00:00".into())), ("Counter".into(), "bakery".into(), None)]);
    }

    #[test]
    fn js_helpers_match_javascript() {
        assert_eq!(js::parse_float(" 12.5abc"), 12.5);
        assert!(js::parse_float("abc").is_nan());
        assert_eq!(js::parse_float("1.2.3"), 1.2);
        assert_eq!(js::parse_int("42px"), 42.0);
        assert_eq!(js::collapse_ws("  a \u{A0}\n b "), "a b");
        let m: serde_json::Map<String, Value> = serde_json::from_str(r#"{"b":1,"2":2,"a":3,"1":4}"#).unwrap();
        let keys: Vec<&str> = js::entries(&m).into_iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["1", "2", "b", "a"]);
    }
}
