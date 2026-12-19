use crate::db::{now_ms, Db};
use crate::geo::{self, haversine_km, parse_coords, LatLon, Place};
use crate::http::{self, Getter};
use crate::units::js_round;
use crate::web::tavily::{default_fetcher, FetchRequest, Fetcher};
use anyhow::Result;
use chrono::{DateTime, Datelike, FixedOffset, Timelike, Utc};
use regex::Regex;
use rusqlite::OptionalExtension;
use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxiClass {
    pub id: String,
    pub name: String,
    pub min_amd: f64,
    pub included_km: f64,
    pub included_min: f64,
    pub per_km: f64,
    pub per_min: f64,
    pub per_km_out: f64,
    pub per_min_out: f64,
}

fn class(id: &str, name: &str, min_amd: f64, per_km: f64, per_min: f64, per_km_out: f64, per_min_out: f64) -> TaxiClass {
    TaxiClass { id: id.into(), name: name.into(), min_amd, included_km: 1.0, included_min: 2.5, per_km, per_min, per_km_out, per_min_out }
}

pub static BUILT_IN: LazyLock<Vec<TaxiClass>> = LazyLock::new(|| {
    vec![
        class("start", "Start", 300.0, 60.0, 15.0, 130.0, 15.0),
        class("business", "Comfort", 400.0, 80.0, 20.0, 170.0, 20.0),
        class("comfortplus", "Comfort+", 500.0, 100.0, 25.0, 220.0, 25.0),
        class("standart", "Electro", 600.0, 115.0, 27.0, 220.0, 27.0),
        class("vip", "Business", 700.0, 130.0, 30.0, 220.0, 30.0),
        class("ultimate", "Premier", 1400.0, 260.0, 60.0, 440.0, 60.0),
        class("minivan", "Minivan", 500.0, 80.0, 15.0, 170.0, 15.0),
    ]
});

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tariffs {
    pub classes: Vec<TaxiClass>,
    pub source: String,
    pub valid_until: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedTariff {
    pub min_amd: f64,
    pub included_min: f64,
    pub included_km: f64,
    pub per_km: f64,
    pub per_min: f64,
    pub per_km_out: f64,
    pub per_min_out: f64,
    pub valid_until: Option<String>,
}

pub type Ring = Vec<[f64; 2]>;

const ROUND: f64 = 100.0;
const DAY_MS: i64 = 24 * 3600_000;

fn page_url(id: &str) -> String {
    format!("https://taxi.yandex.com/en_am/yerevan/tariff/{id}/")
}

fn num(s: &str) -> f64 {
    s.replace(',', "").parse().unwrap_or(f64::NAN)
}

pub fn js_num(x: f64) -> Value {
    if x.is_finite() && x.fract() == 0.0 && x.abs() < 9.007_199_254_740_992e15 {
        json!(x as i64)
    } else if x.is_finite() {
        json!(x)
    } else {
        Value::Null
    }
}

pub fn to_fixed(x: f64, digits: usize) -> String {
    let exact = format!("{:.*}", digits + 40, x.abs());
    let tail = &exact[exact.len() - 40..];
    let is_tie = tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0');
    let y = if is_tie { if x > 0.0 { x.next_up() } else { x.next_down() } } else { x };
    format!("{:.*}", digits, y)
}

fn search_params(pairs: &[(&str, &str)]) -> String {
    let enc = |s: &str| {
        let mut out = String::new();
        for b in s.bytes() {
            match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => out.push(b as char),
                b' ' => out.push('+'),
                _ => out.push_str(&format!("%{b:02X}")),
            }
        }
        out
    };
    pairs.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&")
}

fn page_text(html: &str) -> String {
    let doc = scraper::Html::parse_document(html);
    let body = scraper::Selector::parse("body").unwrap();
    let mut out = String::new();
    if let Some(b) = doc.select(&body).next() {
        for node in b.descendants() {
            if let Some(t) = node.value().as_text() {
                let hidden = node.ancestors().any(|a| a.value().as_element().is_some_and(|e| matches!(e.name(), "script" | "style" | "noscript")));
                if !hidden {
                    out.push_str(t);
                }
            }
        }
    }
    WS.replace_all(&out, " ").into_owned()
}

static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static VALID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"valid until ([0-9]{2})\.([0-9]{2})\.([0-9]{4})").unwrap());
static CITY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:inside city|Fare inside city)[^0-9]{0,10}?not more than[^0-9]{0,6}?([0-9,]+)\s*/km\s*,\s*not more than[^0-9]{0,6}?([0-9,]+)\s*/min").unwrap()
});
static MINIMUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Minimum price \(([0-9.]+) min and ([0-9.]+) km included\)[^0-9]{0,12}?([0-9,]+)").unwrap());
static SUBURB_KM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"in suburbs not more than[^0-9]{0,6}?([0-9,]+)\s*/km").unwrap());
static SUBURB_MIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"in suburbs not more than[^0-9]{0,6}?([0-9,]+)\s*/min").unwrap());

pub fn parse_tariff_page(html: &str) -> Option<ParsedTariff> {
    let t = page_text(html);
    let valid_until = VALID.captures(&t).map(|v| format!("{}-{}-{}", &v[3], &v[2], &v[1]));
    let city = CITY.captures(&t)?;
    let min = MINIMUM.captures(&t)?;
    let s_km = SUBURB_KM.captures(&t);
    let s_min = SUBURB_MIN.captures(&t);
    Some(ParsedTariff {
        min_amd: num(&min[3]),
        included_min: num(&min[1]),
        included_km: num(&min[2]),
        per_km: num(&city[1]),
        per_min: num(&city[2]),
        per_km_out: s_km.map(|c| num(&c[1])).unwrap_or_else(|| num(&city[1])),
        per_min_out: s_min.map(|c| num(&c[1])).unwrap_or_else(|| num(&city[2])),
        valid_until,
    })
}

fn with_all_classes(mut t: Tariffs) -> Tariffs {
    let have = std::mem::take(&mut t.classes);
    t.classes = BUILT_IN.iter().map(|b| have.iter().find(|c| c.id == b.id).unwrap_or(b).clone()).collect();
    t
}

fn cached_json(db: &Db, key: &str, max_age_ms: i64) -> Option<String> {
    let row: Option<(String, String)> = db
        .conn()
        .prepare_cached("SELECT json, fetched_at FROM web_cache WHERE key=?1")
        .ok()?
        .query_row([key], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .ok()?;
    let (body, at) = row?;
    let at = DateTime::parse_from_rfc3339(&at).ok()?;
    (Utc::now().timestamp_millis() - at.timestamp_millis() < max_age_ms).then_some(body)
}

fn write_cache(db: &Db, key: &str, body: &str) {
    let c = db.conn();
    if let Ok(mut st) = c.prepare_cached("INSERT OR REPLACE INTO web_cache(key,json,fetched_at) VALUES(?1,?2,?3)") {
        let _ = st.execute(rusqlite::params![key, body, now_ms()]);
    };
}

pub fn built_in_tariffs() -> Tariffs {
    Tariffs { classes: BUILT_IN.clone(), source: "built-in".into(), valid_until: None }
}

pub async fn get_tariffs(db: &Db) -> Tariffs {
    get_tariffs_with(db, &http::default_getter()).await
}

pub async fn get_tariffs_with(db: &Db, fetch_page: &Getter) -> Tariffs {
    if let Some(body) = cached_json(db, "taxi:tariffs:v2", DAY_MS) {
        if let Ok(t) = serde_json::from_str::<Tariffs>(&body) {
            return with_all_classes(t);
        }
    }
    let pages = futures::future::join_all(BUILT_IN.iter().map(|c| fetch_page(page_url(&c.id)))).await;
    let mut parsed: Vec<Option<ParsedTariff>> = Vec::with_capacity(pages.len());
    for p in pages {
        match p {
            Ok(html) => parsed.push(parse_tariff_page(&html)),
            Err(_) => return built_in_tariffs(),
        }
    }
    let start_read = BUILT_IN.iter().zip(&parsed).any(|(c, p)| c.id == "start" && p.is_some());
    if !start_read {
        return built_in_tariffs();
    }
    let classes = BUILT_IN
        .iter()
        .zip(&parsed)
        .map(|(c, p)| match p {
            None => c.clone(),
            Some(p) => TaxiClass {
                id: c.id.clone(),
                name: c.name.clone(),
                min_amd: p.min_amd,
                included_km: p.included_km,
                included_min: p.included_min,
                per_km: p.per_km,
                per_min: p.per_min,
                per_km_out: p.per_km_out,
                per_min_out: p.per_min_out,
            },
        })
        .collect();
    let valid_until = parsed.iter().find_map(|p| p.as_ref().and_then(|p| p.valid_until.clone()).filter(|v| !v.is_empty()));
    let out = Tariffs { classes, source: "live".into(), valid_until };
    if let Ok(s) = serde_json::to_string(&out) {
        write_cache(db, "taxi:tariffs:v2", &s);
    }
    out
}

pub fn base_fare(c: &TaxiClass, km_in: f64, km_out: f64, minutes: f64) -> f64 {
    let raw = c.min_amd + c.per_km * (km_in - c.included_km).max(0.0) + c.per_km_out * km_out + c.per_min * (minutes - c.included_min).max(0.0);
    (raw / ROUND - 1e-9).ceil() * ROUND
}

pub fn inside_rings(lon: f64, lat: f64, rings: &[Ring]) -> bool {
    let mut inside = false;
    for ring in rings {
        let n = ring.len();
        if n == 0 {
            continue;
        }
        let mut j = n - 1;
        for i in 0..n {
            let [xi, yi] = ring[i];
            let [xj, yj] = ring[j];
            if (yi > lat) != (yj > lat) && lon < ((xj - xi) * (lat - yi)) / (yj - yi) + xi {
                inside = !inside;
            }
            j = i;
        }
    }
    inside
}

pub async fn get_boundary(db: &Db) -> Option<Vec<Ring>> {
    get_boundary_with(db, &http::default_getter()).await
}

pub async fn get_boundary_with(db: &Db, get_json: &Getter) -> Option<Vec<Ring>> {
    if let Some(body) = cached_json(db, "geo:yerevan-boundary", 30 * DAY_MS) {
        if let Ok(r) = serde_json::from_str::<Vec<Ring>>(&body) {
            return Some(r);
        }
    }
    let url = format!(
        "https://nominatim.openstreetmap.org/search?{}",
        search_params(&[("q", "Yerevan"), ("format", "jsonv2"), ("polygon_geojson", "1"), ("limit", "3"), ("countrycodes", "am"), ("featuretype", "city")])
    );
    let body = get_json(url).await.ok()?;
    let r: Value = serde_json::from_str(&body).ok()?;
    let g = r.as_array()?.iter().find_map(|x| {
        let g = x.get("geojson")?;
        (x.get("category").and_then(|c| c.as_str()) == Some("boundary") && g.get("type").and_then(|t| t.as_str()).is_some_and(|t| t.contains("Polygon"))).then_some(g)
    })?;
    let coords = g.get("coordinates")?.clone();
    let polys: Vec<Vec<Ring>> = if g.get("type").and_then(|t| t.as_str()) == Some("MultiPolygon") {
        serde_json::from_value(coords).ok()?
    } else {
        vec![serde_json::from_value(coords).ok()?]
    };
    let rings: Vec<Ring> = polys.into_iter().map(|p| p.into_iter().next()).collect::<Option<Vec<_>>>()?;
    if let Ok(s) = serde_json::to_string(&rings) {
        write_cache(db, "geo:yerevan-boundary", &s);
    }
    Some(rings)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KmSplit {
    pub km_in: f64,
    pub km_out: f64,
}

pub fn split_km(line: &[[f64; 2]], rings: Option<&[Ring]>) -> KmSplit {
    let mut s = KmSplit { km_in: 0.0, km_out: 0.0 };
    for w in line.windows(2) {
        let a = LatLon { lat: w[0][0], lon: w[0][1] };
        let b = LatLon { lat: w[1][0], lon: w[1][1] };
        let d = haversine_km(a, b);
        match rings {
            Some(r) if !inside_rings((a.lon + b.lon) / 2.0, (a.lat + b.lat) / 2.0, r) => s.km_out += d,
            _ => s.km_in += d,
        }
    }
    s
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Traffic {
    pub source: &'static str,
    pub live_min: f64,
    pub typical_min: f64,
    pub free_flow_min: Option<f64>,
    pub level: &'static str,
    pub delay_min: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Route {
    pub km: f64,
    pub minutes: f64,
    pub full: Vec<[f64; 2]>,
    pub source: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub traffic: Option<Traffic>,
}

pub fn thin(line: &[[f64; 2]], max: usize) -> Vec<[f64; 2]> {
    if line.len() <= max {
        return line.to_vec();
    }
    (0..max).map(|i| line[js_round((i * (line.len() - 1)) as f64 / (max - 1) as f64) as usize]).collect()
}

fn swap_line(coords: &Value) -> Option<Vec<[f64; 2]>> {
    coords.as_array()?.iter().map(|p| Some([p.get(1)?.as_f64()?, p.get(0)?.as_f64()?])).collect()
}

fn number(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(|x| x.as_f64()).unwrap_or(f64::NAN)
}

pub async fn osrm_route(a: LatLon, b: LatLon, get_json: &Getter) -> Route {
    let url = format!("https://router.project-osrm.org/route/v1/driving/{:.6},{:.6};{:.6},{:.6}?overview=full&geometries=geojson", a.lon, a.lat, b.lon, b.lat);
    if let Ok(body) = get_json(url).await {
        if let Ok(r) = serde_json::from_str::<Value>(&body) {
            if let Some(x) = r.get("routes").and_then(|v| v.get(0)) {
                if r.get("code").and_then(|c| c.as_str()) == Some("Ok") {
                    if let Some(full) = x.get("geometry").and_then(|g| g.get("coordinates")).and_then(swap_line) {
                        return Route { km: number(x, "distance") / 1000.0, minutes: number(x, "duration") / 60.0, full, source: "osrm", traffic: None };
                    }
                }
            }
        }
    }
    let km = haversine_km(a, b) * 1.35;
    Route { km, minutes: km / 25.0 * 60.0, full: vec![[a.lat, a.lon], [b.lat, b.lon]], source: "estimate", traffic: None }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapboxRoute {
    pub km: f64,
    pub live_min: f64,
    pub typical_min: f64,
    pub full: Vec<[f64; 2]>,
}

pub async fn mapbox_route(a: LatLon, b: LatLon, fetch: &Fetcher) -> Option<MapboxRoute> {
    mapbox_route_with_token(a, b, crate::config::env("MAPBOX_TOKEN").as_deref(), fetch).await
}

pub async fn mapbox_route_with_token(a: LatLon, b: LatLon, token: Option<&str>, fetch: &Fetcher) -> Option<MapboxRoute> {
    let token = token.filter(|t| !t.is_empty())?;
    let url = format!(
        "https://api.mapbox.com/directions/v5/mapbox/driving-traffic/{:.6},{:.6};{:.6},{:.6}?{}",
        a.lon,
        a.lat,
        b.lon,
        b.lat,
        search_params(&[("geometries", "geojson"), ("overview", "full"), ("access_token", token)])
    );
    let res = fetch(FetchRequest::get(url, 8000)).await.ok()?;
    if !res.ok() {
        return None;
    }
    let j = res.json().ok()?;
    let r = j.get("routes").and_then(|v| v.get(0))?;
    let duration = r.get("duration").and_then(|d| d.as_f64()).filter(|d| d.is_finite());
    if j.get("code").and_then(|c| c.as_str()) != Some("Ok") {
        return None;
    }
    let duration = duration?;
    let typical = r.get("duration_typical").and_then(|d| d.as_f64()).filter(|d| d.is_finite()).unwrap_or(duration);
    let full = swap_line(r.get("geometry")?.get("coordinates")?)?;
    Some(MapboxRoute { km: number(r, "distance") / 1000.0, live_min: duration / 60.0, typical_min: typical / 60.0, full })
}

pub async fn drive_route(a: LatLon, b: LatLon, get_json: &Getter, fetch: &Fetcher) -> Route {
    drive_route_with_token(a, b, get_json, fetch, crate::config::env("MAPBOX_TOKEN").as_deref()).await
}

pub async fn drive_route_with_token(a: LatLon, b: LatLon, get_json: &Getter, fetch: &Fetcher, token: Option<&str>) -> Route {
    let (free, live) = tokio::join!(osrm_route(a, b, get_json), mapbox_route_with_token(a, b, token, fetch));
    let Some(live) = live else { return free };
    let comparable = free.source == "osrm" && (free.km - live.km).abs() / live.km < 0.2;
    let ratio = live.live_min / live.typical_min.max(0.5);
    let level = if ratio < 0.95 {
        "light"
    } else if ratio <= 1.1 {
        "usual"
    } else if ratio < 1.3 {
        "busy"
    } else {
        "heavy"
    };
    Route {
        km: live.km,
        minutes: live.live_min,
        full: live.full,
        source: "mapbox",
        traffic: Some(Traffic {
            source: "mapbox",
            live_min: live.live_min,
            typical_min: live.typical_min,
            free_flow_min: comparable.then_some(free.minutes),
            level,
            delay_min: live.live_min - live.typical_min,
        }),
    }
}

pub fn yandex_go_link(a: LatLon, b: LatLon) -> String {
    let (alat, alon, blat, blon) = (format!("{:.6}", a.lat), format!("{:.6}", a.lon), format!("{:.6}", b.lat), format!("{:.6}", b.lon));
    format!(
        "https://3.redirect.appmetrica.yandex.com/route?{}",
        search_params(&[("start-lat", &alat), ("start-lon", &alon), ("end-lat", &blat), ("end-lon", &blon), ("appmetrica_tracking_id", "1178268795219780156"), ("lang", "en")])
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Multiplier {
    pub low: f64,
    pub likely: f64,
    pub high: f64,
    pub n: usize,
    pub basis: &'static str,
}

pub const PRIOR_LOW: f64 = 1.0;
pub const PRIOR_LIKELY: f64 = 1.3;
pub const PRIOR_HIGH: f64 = 2.0;
const SHRINK: f64 = 2.0;

pub fn prior() -> Multiplier {
    Multiplier { low: PRIOR_LOW, likely: PRIOR_LIKELY, high: PRIOR_HIGH, n: 0, basis: "prior" }
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    let i = (sorted.len() - 1) as f64 * q;
    let (lo, hi) = (i.floor() as usize, i.ceil() as usize);
    sorted[lo] + (sorted[hi] - sorted[lo]) * (i - lo as f64)
}

pub fn multiplier(db: &Db, class_id: &str) -> Multiplier {
    let rows: Vec<(f64, f64, Option<i64>)> = {
        let c = db.conn();
        let Ok(mut st) = c.prepare_cached("SELECT price_amd, base_amd, hour FROM taxi_quotes WHERE source='user' AND class=?1") else { return prior() };
        st.query_map([class_id], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, f64>(1)?, r.get::<_, Option<i64>>(2)?)))
            .map(|it| it.filter_map(|x| x.ok()).collect())
            .unwrap_or_default()
    };
    let n = rows.len();
    if n == 0 {
        return prior();
    }
    let mut ratios: Vec<f64> = rows.iter().map(|(p, b, _)| p / b).collect();
    ratios.sort_by(|a, b| a.total_cmp(b));
    let w = n as f64 / (n as f64 + SHRINK);
    let mix = |emp: f64, prior: f64| w * emp + (1.0 - w) * prior;
    let likely = mix(quantile(&ratios, 0.5), PRIOR_LIKELY);
    let hours = rows.iter().map(|r| r.2).collect::<HashSet<_>>().len();
    let spread_known = n >= 8 && hours >= 3;
    let low = if spread_known { mix(quantile(&ratios, 0.1), PRIOR_LOW).min(likely) } else { PRIOR_LOW.min(likely) };
    let high = if spread_known { mix(quantile(&ratios, 0.9), PRIOR_HIGH).max(likely) } else { PRIOR_HIGH.max(likely) };
    Multiplier { low, likely, high, n, basis: if spread_known && n >= 15 { "calibrated" } else { "blended" } }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct QuoteIn {
    pub class: String,
    pub km: f64,
    pub km_out: f64,
    pub minutes: f64,
    pub base_amd: f64,
    pub price_amd: f64,
    pub traffic: Option<String>,
    pub at: Option<DateTime<Utc>>,
}

pub fn built_in_ids() -> Vec<String> {
    BUILT_IN.iter().map(|c| c.id.clone()).collect()
}

pub fn record_quote(db: &Db, q: &QuoteIn) -> Value {
    record_quote_for(db, q, &built_in_ids())
}

pub fn record_quote_for(db: &Db, q: &QuoteIn, class_ids: &[String]) -> Value {
    let bad = |e: &str| json!({ "ok": false, "error": e });
    if !class_ids.iter().any(|c| *c == q.class) {
        return bad("unknown class");
    }
    let within = |v: f64, a: f64, b: f64| v.is_finite() && v >= a && v <= b;
    if !within(q.km, 0.2, 400.0) || !within(q.km_out, 0.0, q.km + 0.001) || !within(q.minutes, 1.0, 600.0) {
        return bad("route numbers out of range");
    }
    if !within(q.base_amd, 100.0, 200_000.0) || !within(q.price_amd, 100.0, 300_000.0) {
        return bad("price out of range");
    }
    let ratio = q.price_amd / q.base_amd;
    if !(0.5..=15.0).contains(&ratio) {
        return bad("price is implausible for this route");
    }
    let at = q.at.unwrap_or_else(Utc::now);
    let local = at.with_timezone(&FixedOffset::east_opt(4 * 3600).unwrap());
    let hour = local.hour() as i64;
    let dow = local.weekday().num_days_from_monday() as i64;
    let traffic = match q.traffic.as_deref() {
        Some(t @ ("mapbox" | "yandex")) => t,
        _ => "none",
    };
    let c = db.conn();
    let res = c
        .prepare_cached("INSERT INTO taxi_quotes(at,class,km,km_out,minutes,hour,dow,base_amd,price_amd,source,traffic) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9, 'user', ?10)")
        .and_then(|mut st| {
            st.execute(rusqlite::params![
                at.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
                q.class,
                js_round(q.km * 10.0) / 10.0,
                js_round(q.km_out * 10.0) / 10.0,
                js_round(q.minutes),
                hour,
                dow,
                js_round(q.base_amd) as i64,
                js_round(q.price_amd) as i64,
                traffic
            ])
        });
    match res {
        Ok(_) => json!({ "ok": true }),
        Err(e) => bad(&e.to_string()),
    }
}

const API_CLASS: [(&str, &str); 5] = [("econom", "start"), ("business", "business"), ("comfortplus", "comfortplus"), ("vip", "vip"), ("minivan", "minivan")];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LiveClass {
    pub price_amd: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_price_amd: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eta_min: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    pub currency: String,
    pub classes: Vec<(String, LiveClass)>,
}

impl Live {
    pub fn class(&self, id: &str) -> Option<&LiveClass> {
        self.classes.iter().find(|(k, _)| k == id).map(|(_, v)| v)
    }
}

struct LiveClasses<'a>(&'a [(String, LiveClass)]);

impl Serialize for LiveClasses<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let mut m = s.serialize_map(Some(self.0.len()))?;
        for (k, v) in self.0 {
            m.serialize_entry(k, v)?;
        }
        m.end()
    }
}

impl Serialize for Live {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let mut m = s.serialize_map(Some(2))?;
        m.serialize_entry("currency", &self.currency)?;
        m.serialize_entry("classes", &LiveClasses(&self.classes))?;
        m.end()
    }
}

pub async fn yandex_live(from: LatLon, to: LatLon, fetch: &Fetcher) -> Option<Live> {
    let clid = crate::config::env("YANDEX_TAXI_CLID");
    let key = crate::config::env("YANDEX_TAXI_APIKEY");
    yandex_live_with(from, to, clid.as_deref().zip(key.as_deref()), fetch).await
}

pub async fn yandex_live_with(from: LatLon, to: LatLon, credentials: Option<(&str, &str)>, fetch: &Fetcher) -> Option<Live> {
    let (clid, key) = credentials.filter(|(c, k)| !c.is_empty() && !k.is_empty())?;
    let rll = format!("{:.6},{:.6}~{:.6},{:.6}", from.lon, from.lat, to.lon, to.lat);
    let classes_param = API_CLASS.iter().map(|(k, _)| *k).collect::<Vec<_>>().join(",");
    let url = format!("https://taxi-routeinfo.taxi.yandex.net/taxi_info?{}", search_params(&[("clid", clid), ("rll", &rll), ("class", &classes_param), ("lang", "en")]));
    let mut req = FetchRequest::get(url, 8000);
    req.headers.push(("YaTaxi-Api-Key".into(), key.into()));
    let res = fetch(req).await.ok()?;
    if res.status != 200 {
        return None;
    }
    let j = res.json().ok()?;
    let finite = |o: &Value, k: &str| o.get(k).and_then(|x| x.as_f64()).filter(|x| x.is_finite());
    let mut classes: Vec<(String, LiveClass)> = vec![];
    for o in j.get("options").and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[]) {
        let name = o.get("class_name").and_then(|x| x.as_str()).unwrap_or("");
        let Some((_, id)) = API_CLASS.iter().find(|(k, _)| *k == name) else { continue };
        let Some(price) = finite(o, "price") else { continue };
        let lc = LiveClass {
            price_amd: js_round(price) as i64,
            min_price_amd: finite(o, "min_price").map(|m| js_round(m) as i64),
            eta_min: finite(o, "waiting_time").map(|w| js_round(w / 60.0).max(1.0) as i64),
        };
        match classes.iter_mut().find(|(k, _)| k == id) {
            Some(slot) => slot.1 = lc,
            None => classes.push((id.to_string(), lc)),
        }
    }
    if classes.is_empty() {
        return None;
    }
    Some(Live { currency: j.get("currency").and_then(|c| c.as_str()).unwrap_or("AMD").to_string(), classes })
}

fn round50(n: f64) -> f64 {
    js_round(n / 50.0) * 50.0
}

#[derive(Clone, Default)]
pub struct TaxiDeps {
    pub tariffs: Option<Tariffs>,
    pub route: Option<Route>,
    pub boundary: Option<Option<Vec<Ring>>>,
    pub live: Option<Option<Live>>,
    pub getter: Option<Getter>,
    pub fetcher: Option<Fetcher>,
}

static HAS_DIGIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]").unwrap());

async fn frontage(db: &Db, text: &str, p: Option<Place>, get: &Getter) -> Option<Place> {
    let p = p?;
    if HAS_DIGIT.is_match(text) && parse_coords(text).is_none() {
        let s = geo::snap_to_frontage(db, p.ll(), get).await;
        return Some(Place { lat: s.lat, lon: s.lon, label: p.label });
    }
    Some(p)
}

async fn nice_name(db: &Db, text: &str, p: LatLon, get: &Getter) -> String {
    if parse_coords(text).is_some() {
        geo::reverse_geocode(db, p, get).await.unwrap_or_else(|| "Your location".to_string())
    } else {
        text.trim().to_string()
    }
}

pub async fn taxi_quote(db: &Db, from_text: &str, to_text: &str, deps: TaxiDeps) -> Result<Value> {
    let get = deps.getter.clone().unwrap_or_else(http::default_getter);
    let fetch = deps.fetcher.clone().unwrap_or_else(default_fetcher);
    let (from0, to0) = tokio::join!(geo::geocode_with(db, from_text, &get), geo::geocode_with(db, to_text, &get));
    let (from0, to0) = (from0?, to0?);
    let (from, to) = tokio::join!(frontage(db, from_text, from0, &get), frontage(db, to_text, to0, &get));
    let Some(from) = from else {
        return Ok(json!({ "error": format!("Could not find \"{from_text}\" in Armenia. Ask for a neighbourhood, street or coordinates.") }));
    };
    let Some(to) = to else {
        return Ok(json!({ "error": format!("Could not find \"{to_text}\" in Armenia. Ask for a neighbourhood, street or coordinates.") }));
    };
    let (a, b) = (from.ll(), to.ll());
    if haversine_km(a, b) < 0.15 {
        return Ok(json!({ "error": "Pickup and destination are the same place." }));
    }
    let (from_name, to_name) = tokio::join!(nice_name(db, from_text, a, &get), nice_name(db, to_text, b, &get));
    let route_fut = async {
        match deps.route {
            Some(r) => r,
            None => drive_route(a, b, &get, &fetch).await,
        }
    };
    let tariffs_fut = async {
        match deps.tariffs {
            Some(t) => t,
            None => get_tariffs_with(db, &get).await,
        }
    };
    let boundary_fut = async {
        match deps.boundary {
            Some(x) => x,
            None => get_boundary_with(db, &get).await,
        }
    };
    let live_fut = async {
        match deps.live {
            Some(x) => x,
            None => yandex_live(a, b, &fetch).await,
        }
    };
    let (route, tariffs, boundary, live) = tokio::join!(route_fut, tariffs_fut, boundary_fut, live_fut);
    let split = split_km(&route.full, boundary.as_deref());
    let scale = route.km / (split.km_in + split.km_out).max(0.001);
    let (km_in, km_out) = (split.km_in * scale, split.km_out * scale);
    let ms = multiplier(db, "start");
    let classes: Vec<Value> = tariffs
        .classes
        .iter()
        .map(|c| {
            let base = base_fare(c, km_in, km_out, route.minutes);
            let m = multiplier(db, &c.id);
            let mut o = Map::new();
            o.insert("id".into(), json!(c.id));
            o.insert("name".into(), json!(c.name));
            o.insert("from_amd".into(), js_num(c.min_amd));
            o.insert("base_amd".into(), js_num(base));
            o.insert("basis".into(), json!(m.basis));
            o.insert("quotes_n".into(), json!(m.n));
            o.insert("typical_low_amd".into(), js_num(round50(base * m.low)));
            o.insert("typical_amd".into(), js_num(round50(base * m.likely)));
            o.insert("typical_high_amd".into(), js_num(round50(base * m.high)));
            if let Some(l) = live.as_ref().and_then(|l| l.class(&c.id)) {
                o.insert("live_amd".into(), json!(l.price_amd));
                if let Some(eta) = l.eta_min.filter(|e| *e != 0) {
                    o.insert("eta_min".into(), json!(eta));
                }
            }
            Value::Object(o)
        })
        .collect();
    let traffic = match &route.traffic {
        Some(t) => json!({
            "source": t.source,
            "level": t.level,
            "live_min": js_num(js_round(t.live_min)),
            "typical_min": js_num(js_round(t.typical_min)),
            "free_flow_min": t.free_flow_min.map(|f| js_num(js_round(f))).unwrap_or(Value::Null),
            "delay_min": js_num(js_round(t.delay_min)),
        }),
        None => Value::Null,
    };
    let assumptions = if live.is_some() {
        "Approximate cost from Yandex's official price API; it can differ with demand and taxi availability.".to_string()
    } else {
        let minutes_note = match &route.traffic {
            Some(t) => format!("minutes from live traffic, {} min now", js_round(t.live_min)),
            None => "minutes WITHOUT traffic data, so rush hour is understated".to_string(),
        };
        let source_note = if tariffs.source == "live" { "read today from taxi.yandex.com" } else { "built-in copy" };
        let basis_note = if ms.basis == "prior" { "not yet calibrated with real prices".to_string() } else { format!("learned from {} real Start prices", ms.n) };
        format!(
            "Estimate: published Yandex Go rates for this route ({minutes_note}; {source_note}), city and suburb kilometres priced separately, times a demand factor (Start: usually {}x, {}-{}x possible; {basis_note}). Very short trips are the least certain: Yandex's own route and pickup point can differ from ours. Only the Yandex Go app shows the real price.",
            to_fixed(ms.likely, 2),
            to_fixed(ms.low, 1),
            to_fixed(ms.high, 1)
        )
    };
    let thinned: Vec<Value> = thin(&route.full, 140).into_iter().map(|[la, lo]| json!([js_num(la), js_num(lo)])).collect();
    Ok(json!({
        "from": { "name": from_name, "address": from.label, "lat": js_num(from.lat), "lon": js_num(from.lon) },
        "to": { "name": to_name, "address": to.label, "lat": js_num(to.lat), "lon": js_num(to.lon) },
        "km": js_num(js_round(route.km * 10.0) / 10.0),
        "km_outside_city": js_num(js_round(km_out * 10.0) / 10.0),
        "minutes": js_num(js_round(route.minutes)),
        "traffic": traffic,
        "route": thinned,
        "route_source": route.source,
        "boundary_known": boundary.is_some(),
        "classes": classes,
        "estimate": if live.is_some() { "yandex_api" } else { ms.basis },
        "quotes_n": ms.n,
        "tariff_source": tariffs.source,
        "tariff_valid_until": tariffs.valid_until,
        "deeplink": yandex_go_link(a, b),
        "assumptions": assumptions,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::getter_fn;
    use crate::web::tavily::{fetcher_fn, FetchResponse};
    use chrono::TimeZone;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    fn by_id(id: &str) -> TaxiClass {
        BUILT_IN.iter().find(|c| c.id == id).unwrap().clone()
    }

    fn new_db() -> Db {
        let db = Db::memory();
        {
            let c = db.conn();
            let put = |q: &str, ll: Option<(f64, f64)>| {
                c.execute(
                    "INSERT INTO geo_cache(query,lat,lon,label,fetched_at) VALUES(?1,?2,?3,?4,?5)",
                    rusqlite::params![q, ll.map(|x| x.0), ll.map(|x| x.1), ll.map(|_| format!("{q}, Yerevan, Armenia")), "2026-12-13"],
                )
                .unwrap();
            };
            put("arabkir", Some((40.2, 44.5)));
            put("kentron", Some((40.18, 44.51)));
            put("atlantis", None);
        }
        db
    }

    fn standard(min: &str, km: u32, mn: u32, s_km: u32, s_min: u32) -> String {
        format!("<html><body><script>var x=1</script><p>Every day Minimum price (2.5 min and 1 km included) ֏ ֏{min} Minimum price ֏ not more than ֏{min} Wait time 3 min Paid wait time not more than ֏25 /min Thereafter inside city ֏ not more than ֏{km} /km , not more than ֏{mn} /min Extra fee to request ride by phone ֏ not more than ֏65 Thereafter in suburbs not more than ֏{s_km} /km Thereafter in suburbs not more than ֏{s_min} /min Pet transport. The rates are valid until 15.12.2026.</p></body></html>")
    }

    fn offline() -> Getter {
        getter_fn(|_| Err(anyhow::anyhow!("offline")))
    }

    fn quote(price: f64, base: f64) -> QuoteIn {
        QuoteIn { class: "start".into(), km: 5.0, km_out: 0.0, minutes: 12.0, base_amd: base, price_amd: price, traffic: None, at: None }
    }

    fn hour_at(h: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 13, h - 4, 30, 0).unwrap()
    }

    #[test]
    fn parses_a_standard_class_with_thousands_separators_and_suburb_rates() {
        assert_eq!(
            parse_tariff_page(&standard("1,400", 260, 60, 440, 60)),
            Some(ParsedTariff { min_amd: 1400.0, included_min: 2.5, included_km: 1.0, per_km: 260.0, per_min: 60.0, per_km_out: 440.0, per_min_out: 60.0, valid_until: Some("2026-12-15".into()) })
        );
    }

    #[test]
    fn rejects_pages_it_does_not_understand() {
        assert_eq!(parse_tariff_page("<body>Page not found</body>"), None);
        assert_eq!(parse_tariff_page("<body>Pickup fee 300 Fare inside city not more than 60 /km , not more than 15 /min</body>"), None);
    }

    #[test]
    fn class_names_and_from_prices_match_the_yandex_go_ui() {
        let ui = [("start", "Start", 300.0), ("business", "Comfort", 400.0), ("comfortplus", "Comfort+", 500.0), ("standart", "Electro", 600.0), ("vip", "Business", 700.0), ("ultimate", "Premier", 1400.0), ("minivan", "Minivan", 500.0)];
        let got: Vec<(&str, &str, f64)> = BUILT_IN.iter().map(|c| (c.id.as_str(), c.name.as_str(), c.min_amd)).collect();
        assert_eq!(got, ui.to_vec());
    }

    #[tokio::test]
    async fn cached_tariffs_from_before_a_class_existed_still_get_that_class() {
        let db = new_db();
        let old = Tariffs {
            classes: BUILT_IN.iter().filter(|c| c.id != "standart").map(|c| if c.id == "start" { TaxiClass { min_amd: 350.0, ..c.clone() } } else { c.clone() }).collect(),
            source: "live".into(),
            valid_until: Some("2026-12-15".into()),
        };
        db.conn()
            .execute("INSERT INTO web_cache(key,json,fetched_at) VALUES('taxi:tariffs:v2', ?1, ?2)", rusqlite::params![serde_json::to_string(&old).unwrap(), now_ms()])
            .unwrap();
        let t = get_tariffs_with(&db, &getter_fn(|_| panic!("must not fetch: the cache is fresh"))).await;
        assert_eq!(t.classes.iter().map(|c| c.id.clone()).collect::<Vec<_>>(), built_in_ids());
        assert_eq!(t.classes.iter().find(|c| c.id == "start").unwrap().min_amd, 350.0);
        assert_eq!(t.classes.iter().find(|c| c.id == "standart").unwrap(), &by_id("standart"));
    }

    #[tokio::test]
    async fn reads_every_class_live_caches_and_keeps_built_in_for_unreadable_pages() {
        let calls = Arc::new(AtomicUsize::new(0));
        let db = new_db();
        let counter = calls.clone();
        let live = getter_fn(move |u| {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok(if u.contains("/start/") { standard("350", 70, 15, 140, 15) } else { "<body>nothing</body>".into() })
        });
        let t = get_tariffs_with(&db, &live).await;
        assert_eq!(t.source, "live");
        assert_eq!(t.valid_until.as_deref(), Some("2026-12-15"));
        let start = t.classes.iter().find(|c| c.id == "start").unwrap();
        assert_eq!((start.min_amd, start.per_km, start.per_km_out), (350.0, 70.0, 140.0));
        assert_eq!(t.classes.iter().find(|c| c.id == "vip").unwrap(), &by_id("vip"));
        let before = calls.load(Ordering::SeqCst);
        get_tariffs_with(&db, &live).await;
        assert_eq!(calls.load(Ordering::SeqCst), before);
        assert_eq!(get_tariffs_with(&new_db(), &offline()).await, built_in_tariffs());
    }

    #[test]
    fn minimum_covers_first_km_and_2_5_min_then_city_rates_rounded_up() {
        assert_eq!(base_fare(&by_id("start"), 0.8, 0.0, 2.0), 300.0);
        assert_eq!(base_fare(&by_id("start"), 2.5, 0.0, 4.0), 500.0);
        assert_eq!(base_fare(&by_id("vip"), 2.5, 0.0, 4.0), 1000.0);
    }

    #[test]
    fn kilometres_outside_the_city_use_the_suburb_rate() {
        assert_eq!(base_fare(&by_id("start"), 8.8, 3.8, 19.0), 1600.0);
        assert!(base_fare(&by_id("start"), 12.6, 0.0, 19.0) < 1600.0);
    }

    fn square() -> Ring {
        vec![[44.4, 40.1], [44.6, 40.1], [44.6, 40.3], [44.4, 40.3], [44.4, 40.1]]
    }

    #[test]
    fn point_in_polygon() {
        assert!(inside_rings(44.5, 40.2, &[square()]));
        assert!(!inside_rings(44.7, 40.2, &[square()]));
    }

    #[test]
    fn splits_a_route_by_segment_midpoint_unknown_boundary_is_all_city() {
        let line = [[40.2, 44.5], [40.2, 44.6], [40.2, 44.7]];
        let rings = [square()];
        let s = split_km(&line, Some(&rings));
        assert!(s.km_in > 8.0);
        assert!(s.km_out > 8.0);
        assert_eq!(split_km(&line, None).km_out, 0.0);
    }

    #[test]
    fn multiplier_starts_from_the_prior() {
        assert_eq!(multiplier(&new_db(), "start"), prior());
    }

    #[test]
    fn real_quotes_pull_toward_the_data_then_calibrate() {
        let db = new_db();
        record_quote(&db, &quote(2500.0, 1000.0));
        let one = multiplier(&db, "start");
        assert_eq!(one.basis, "blended");
        assert!(one.likely > PRIOR_LIKELY);
        assert!(one.likely < 2.5);
        for i in 0..20 {
            record_quote(&db, &QuoteIn { at: Some(hour_at([8, 13, 19, 22][i % 4])), ..quote(2000.0 + (i % 5) as f64 * 100.0, 1000.0) });
        }
        let many = multiplier(&db, "start");
        assert_eq!(many.basis, "calibrated");
        assert_eq!(many.n, 21);
        assert!(many.likely > 1.9 && many.likely < 2.4);
        assert!(many.low <= many.likely);
        assert!(many.likely <= many.high);
    }

    #[test]
    fn prices_in_one_window_move_likely_but_never_narrow_the_spread() {
        let db = new_db();
        for i in 0..12 {
            record_quote(&db, &QuoteIn { at: Some(hour_at(19)), ..quote(1300.0 + (i % 3) as f64 * 20.0, 1000.0) });
        }
        let m = multiplier(&db, "start");
        assert!((m.likely - 1.3).abs() < 0.05);
        assert_eq!(m.low, PRIOR_LOW);
        assert_eq!(m.high, PRIOR_HIGH);
        assert_eq!(m.basis, "blended");
    }

    #[test]
    fn each_class_has_its_own_factor() {
        let db = new_db();
        for _ in 0..6 {
            record_quote(&db, &QuoteIn { class: "comfortplus".into(), at: Some(hour_at(19)), ..quote(1100.0, 1000.0) });
        }
        assert_eq!(multiplier(&db, "comfortplus").n, 6);
        assert!(multiplier(&db, "comfortplus").likely < PRIOR_LIKELY);
        assert_eq!(multiplier(&db, "start"), prior());
    }

    #[test]
    fn rejects_nonsense_and_stores_only_route_statistics() {
        let db = new_db();
        assert_eq!(record_quote(&db, &QuoteIn { class: "limo".into(), ..quote(2500.0, 1000.0) })["ok"], json!(false));
        assert_eq!(record_quote(&db, &quote(50000.0, 1000.0))["ok"], json!(false));
        assert_eq!(record_quote(&db, &quote(10.0, 1000.0))["ok"], json!(false));
        assert_eq!(record_quote(&db, &QuoteIn { km: -1.0, ..quote(2500.0, 1000.0) })["ok"], json!(false));
        assert_eq!(record_quote(&db, &QuoteIn { km_out: 9.0, ..quote(2500.0, 1000.0) })["ok"], json!(false));
        assert_eq!(record_quote(&db, &quote(2500.0, 1000.0)), json!({ "ok": true }));
        let cols: Vec<String> = {
            let c = db.conn();
            let mut st = c.prepare("PRAGMA table_info(taxi_quotes)").unwrap();
            let v = st.query_map([], |r| r.get::<_, String>(1)).unwrap().map(|x| x.unwrap()).collect();
            v
        };
        assert_eq!(cols, ["id", "at", "class", "km", "km_out", "minutes", "hour", "dow", "base_amd", "price_amd", "source", "traffic"]);
    }

    const A: LatLon = LatLon { lat: 40.2, lon: 44.5 };
    const B: LatLon = LatLon { lat: 40.18, lon: 44.51 };

    type Seen = Arc<Mutex<Vec<FetchRequest>>>;

    fn fake(body: Value, status: u16) -> (Fetcher, Seen) {
        let seen: Seen = Arc::new(Mutex::new(vec![]));
        let s = seen.clone();
        let text = body.to_string();
        (
            fetcher_fn(move |r| {
                s.lock().unwrap().push(r.clone());
                Ok(FetchResponse::new(status, text.clone()))
            }),
            seen,
        )
    }

    fn mapbox_ok() -> Value {
        json!({ "code": "Ok", "routes": [{ "distance": 5800, "duration": 960, "duration_typical": 600, "geometry": { "coordinates": [[44.5, 40.2], [44.505, 40.19], [44.51, 40.18]] } }] })
    }

    fn osrm() -> Getter {
        getter_fn(|_| Ok(json!({ "code": "Ok", "routes": [{ "distance": 5750, "duration": 480, "geometry": { "coordinates": [[44.5, 40.2], [44.51, 40.18]] } }] }).to_string()))
    }

    #[tokio::test]
    async fn does_not_call_mapbox_without_a_token_and_falls_back_to_osrm() {
        let (f, seen) = fake(mapbox_ok(), 200);
        assert_eq!(mapbox_route_with_token(A, B, None, &f).await, None);
        assert!(seen.lock().unwrap().is_empty());
        let r = drive_route_with_token(A, B, &osrm(), &f, None).await;
        assert_eq!((r.source, r.minutes), ("osrm", 8.0));
        assert!(r.traffic.is_none());
    }

    #[tokio::test]
    async fn uses_traffic_aware_duration_and_lat_lon_geometry() {
        let (f, seen) = fake(mapbox_ok(), 200);
        let r = drive_route_with_token(A, B, &osrm(), &f, Some("pk.test")).await;
        assert_eq!((r.source, r.km, r.minutes), ("mapbox", 5.8, 16.0));
        assert_eq!(r.full[0], [40.2, 44.5]);
        let t = r.traffic.unwrap();
        assert_eq!((t.level, t.live_min, t.typical_min, t.free_flow_min, t.delay_min), ("heavy", 16.0, 10.0, Some(8.0), 6.0));
        let url = seen.lock().unwrap()[0].url.clone();
        assert!(url.contains("/directions/v5/mapbox/driving-traffic/44.500000,40.200000;44.510000,40.180000"));
        assert!(url.contains("access_token=pk.test"));
    }

    #[tokio::test]
    async fn traffic_level_is_judged_against_what_is_usual() {
        let mk = |live: f64, typical: f64| fake(json!({ "code": "Ok", "routes": [{ "distance": 5800, "duration": live, "duration_typical": typical, "geometry": { "coordinates": [[44.5, 40.2], [44.51, 40.18]] } }] }), 200).0;
        let level = |live: f64, typical: f64| {
            let f = mk(live, typical);
            async move { drive_route_with_token(A, B, &osrm(), &f, Some("pk.test")).await.traffic.map(|t| t.level) }
        };
        assert_eq!(level(900.0, 960.0).await, Some("light"));
        assert_eq!(level(960.0, 960.0).await, Some("usual"));
        assert_eq!(level(1100.0, 960.0).await, Some("busy"));
        assert_eq!(level(1400.0, 960.0).await, Some("heavy"));
        assert_eq!(drive_route_with_token(A, B, &osrm(), &mk(960.0, 960.0), Some("pk.test")).await.traffic.unwrap().delay_min, 0.0);
    }

    #[tokio::test]
    async fn when_osrm_took_a_different_road_free_flow_is_null() {
        let far = getter_fn(|_| Ok(json!({ "code": "Ok", "routes": [{ "distance": 9000, "duration": 400, "geometry": { "coordinates": [[44.5, 40.2], [44.51, 40.18]] } }] }).to_string()));
        let r = drive_route_with_token(A, B, &far, &fake(mapbox_ok(), 200).0, Some("pk.test")).await;
        let t = r.traffic.unwrap();
        assert_eq!(t.free_flow_min, None);
        assert_eq!(t.level, "heavy");
    }

    #[tokio::test]
    async fn any_mapbox_failure_falls_back_to_osrm() {
        let tok = Some("pk.test");
        assert_eq!(drive_route_with_token(A, B, &osrm(), &fake(json!({ "message": "Not Authorized" }), 401).0, tok).await.source, "osrm");
        assert_eq!(drive_route_with_token(A, B, &osrm(), &fake(json!({ "code": "NoRoute", "routes": [] }), 200).0, tok).await.source, "osrm");
        let down = fetcher_fn(|_| Err(anyhow::anyhow!("offline")));
        assert_eq!(drive_route_with_token(A, B, &osrm(), &down, tok).await.source, "osrm");
    }

    #[test]
    fn traffic_raises_the_fare() {
        let start = by_id("start");
        assert!(base_fare(&start, 5.8, 0.0, 16.0) > base_fare(&start, 5.8, 0.0, 8.0));
    }

    fn live_tariffs() -> Tariffs {
        Tariffs { classes: BUILT_IN.clone(), source: "live".into(), valid_until: Some("2026-12-15".into()) }
    }

    fn deps_with(route: Route) -> TaxiDeps {
        TaxiDeps { route: Some(route), tariffs: Some(live_tariffs()), boundary: Some(None), live: Some(None), getter: Some(offline()), fetcher: None }
    }

    fn class_of<'a>(q: &'a Value, id: &str) -> &'a Value {
        q["classes"].as_array().unwrap().iter().find(|c| c["id"] == id).unwrap()
    }

    #[tokio::test]
    async fn taxi_price_exposes_traffic_and_says_so_when_there_is_none() {
        let db = new_db();
        let with_traffic = Route {
            km: 5.8,
            minutes: 16.0,
            full: vec![[40.2, 44.5], [40.18, 44.51]],
            source: "mapbox",
            traffic: Some(Traffic { source: "mapbox", live_min: 16.0, typical_min: 10.0, free_flow_min: Some(8.0), level: "heavy", delay_min: 6.0 }),
        };
        let q = taxi_quote(&db, "Arabkir", "Kentron", deps_with(with_traffic)).await.unwrap();
        assert_eq!(q["traffic"], json!({ "source": "mapbox", "level": "heavy", "live_min": 16, "typical_min": 10, "free_flow_min": 8, "delay_min": 6 }));
        assert!(q["assumptions"].as_str().unwrap().contains("minutes from live traffic, 16 min now"));
        let none = taxi_quote(&db, "Arabkir", "Kentron", deps_with(Route { km: 5.8, minutes: 8.0, full: vec![[40.2, 44.5], [40.18, 44.51]], source: "osrm", traffic: None })).await.unwrap();
        assert_eq!(none["traffic"], Value::Null);
        assert!(none["assumptions"].as_str().unwrap().contains("WITHOUT traffic data"));
        assert!(class_of(&q, "start")["base_amd"].as_f64().unwrap() > class_of(&none, "start")["base_amd"].as_f64().unwrap());
    }

    #[test]
    fn a_reported_quote_remembers_whether_it_was_priced_with_live_traffic() {
        let db = new_db();
        record_quote(&db, &QuoteIn { traffic: Some("mapbox".into()), ..quote(1500.0, 1000.0) });
        record_quote(&db, &quote(1500.0, 1000.0));
        let c = db.conn();
        let mut st = c.prepare("SELECT traffic FROM taxi_quotes ORDER BY id").unwrap();
        let v: Vec<String> = st.query_map([], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect();
        assert_eq!(v, ["mapbox", "none"]);
    }

    #[tokio::test]
    async fn yandex_does_nothing_without_credentials() {
        let (f, seen) = fake(json!({}), 200);
        assert_eq!(yandex_live_with(A, B, None, &f).await, None);
        assert!(seen.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn yandex_maps_classes_rounds_prices_and_sends_the_key_as_a_header() {
        let (f, seen) = fake(
            json!({ "currency": "AMD", "options": [{ "class_name": "econom", "price": 1234.4, "min_price": 300, "waiting_time": 190 }, { "class_name": "vip", "price": 3100, "waiting_time": 30 }, { "class_name": "mystery", "price": 1 }] }),
            200,
        );
        let live = yandex_live_with(A, B, Some(("clid1", "secret")), &f).await.unwrap();
        assert_eq!(
            serde_json::to_value(&live).unwrap(),
            json!({ "currency": "AMD", "classes": { "start": { "price_amd": 1234, "min_price_amd": 300, "eta_min": 3 }, "vip": { "price_amd": 3100, "eta_min": 1 } } })
        );
        let req = seen.lock().unwrap()[0].clone();
        assert!(req.url.starts_with("https://taxi-routeinfo.taxi.yandex.net/taxi_info?"));
        assert!(urlencoding::decode(&req.url).unwrap().contains("rll=44.500000,40.200000~44.510000,40.180000"));
        assert_eq!(req.header("YaTaxi-Api-Key"), Some("secret"));
        assert!(!req.url.contains("secret"));
    }

    #[tokio::test]
    async fn yandex_falls_back_on_204_403_and_network_errors() {
        let creds = Some(("c", "k"));
        assert_eq!(yandex_live_with(A, B, creds, &fake(json!({}), 204).0).await, None);
        assert_eq!(yandex_live_with(A, B, creds, &fake(json!({ "error": { "text": "Bad clid or apikey" } }), 403).0).await, None);
        assert_eq!(yandex_live_with(A, B, creds, &fetcher_fn(|_| Err(anyhow::anyhow!("offline")))).await, None);
    }

    fn short_route() -> Route {
        Route { km: 4.2, minutes: 11.0, full: vec![[40.2, 44.5], [40.19, 44.505], [40.18, 44.51]], source: "osrm", traffic: None }
    }

    #[tokio::test]
    async fn returns_all_classes_with_from_price_base_fare_and_typical_range() {
        let q = taxi_quote(&new_db(), "Arabkir", "Kentron", deps_with(short_route())).await.unwrap();
        let ids: Vec<&str> = q["classes"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["start", "business", "comfortplus", "standart", "vip", "ultimate", "minivan"]);
        let start = class_of(&q, "start");
        assert_eq!((&start["name"], &start["from_amd"], &start["base_amd"]), (&json!("Start"), &json!(300), &json!(700)));
        let f = |k: &str| start[k].as_f64().unwrap();
        assert!(f("typical_low_amd") <= f("typical_amd"));
        assert!(f("typical_amd") <= f("typical_high_amd"));
        assert_eq!((&q["estimate"], &q["quotes_n"], &q["tariff_source"], &q["km"], &q["km_outside_city"], &q["boundary_known"]), (&json!("prior"), &json!(0), &json!("live"), &json!(4.2), &json!(0), &json!(false)));
        assert!(q["deeplink"].as_str().unwrap().contains("start-lat=40.200000"));
        let a = q["assumptions"].as_str().unwrap();
        assert!(a.contains("not yet calibrated with real prices"));
        assert!(a.contains("Only the Yandex Go app shows the real price"));
        assert!(a.contains("usually 1.30x, 1.0-2.0x possible"));
    }

    #[tokio::test]
    async fn when_the_official_api_answered_its_price_and_eta_are_on_the_class() {
        let live = Live { currency: "AMD".into(), classes: vec![("start".into(), LiveClass { price_amd: 2500, min_price_amd: None, eta_min: Some(4) })] };
        let q = taxi_quote(&new_db(), "Arabkir", "Kentron", TaxiDeps { live: Some(Some(live)), ..deps_with(short_route()) }).await.unwrap();
        assert_eq!(q["estimate"], json!("yandex_api"));
        assert_eq!((&class_of(&q, "start")["live_amd"], &class_of(&q, "start")["eta_min"]), (&json!(2500), &json!(4)));
        assert!(class_of(&q, "vip").get("live_amd").is_none());
        assert!(q["assumptions"].as_str().unwrap().contains("official price API"));
    }

    #[tokio::test]
    async fn real_quotes_change_the_estimate_that_comes_back() {
        let db = new_db();
        let before = taxi_quote(&db, "Arabkir", "Kentron", deps_with(short_route())).await.unwrap();
        for i in 0..20 {
            let at = Utc.with_ymd_and_hms(2026, 12, 13, [4, 9, 15, 18][i % 4], 30, 0).unwrap();
            record_quote(&db, &QuoteIn { class: "start".into(), km: 4.0, km_out: 0.0, minutes: 10.0, base_amd: 600.0, price_amd: 1500.0, traffic: None, at: Some(at) });
        }
        let q = taxi_quote(&db, "Arabkir", "Kentron", deps_with(short_route())).await.unwrap();
        assert_eq!(q["estimate"], json!("calibrated"));
        assert_eq!((&class_of(&q, "start")["basis"], &class_of(&q, "start")["quotes_n"]), (&json!("calibrated"), &json!(20)));
        assert_eq!((&class_of(&q, "vip")["basis"], &class_of(&q, "vip")["quotes_n"]), (&json!("prior"), &json!(0)));
        assert!(class_of(&q, "start")["typical_amd"].as_f64().unwrap() > class_of(&before, "start")["typical_amd"].as_f64().unwrap());
    }

    #[tokio::test]
    async fn rejects_unknown_places_and_a_pickup_equal_to_the_destination() {
        let db = new_db();
        let e = taxi_quote(&db, "Atlantis", "Kentron", deps_with(short_route())).await.unwrap();
        assert!(e["error"].as_str().unwrap().contains("Could not find \"Atlantis\""));
        let e = taxi_quote(&db, "Kentron", "kentron", deps_with(short_route())).await.unwrap();
        assert!(e["error"].as_str().unwrap().contains("same place"));
    }

    #[test]
    fn thins_long_routes_but_keeps_both_ends_and_links_to_yandex() {
        let line: Vec<[f64; 2]> = (0..1000).map(|i| [40.0 + i as f64 / 10000.0, 44.0]).collect();
        let t = thin(&line, 100);
        assert_eq!(t.len(), 100);
        assert_eq!(t[0], line[0]);
        assert_eq!(t.last(), line.last());
        assert!(yandex_go_link(LatLon { lat: 1.0, lon: 2.0 }, LatLon { lat: 3.0, lon: 4.0 }).starts_with("https://3.redirect.appmetrica.yandex.com/route?"));
    }

    #[test]
    fn to_fixed_rounds_ties_like_javascript() {
        assert_eq!(to_fixed(1.3, 2), "1.30");
        assert_eq!(to_fixed(0.25, 1), "0.3");
        assert_eq!(to_fixed(2.0, 1), "2.0");
        assert_eq!(to_fixed(1.005, 2), "1.00");
    }

    fn rev(house: Option<&str>, road: &str) -> String {
        json!({ "address": { "house_number": house, "road": road } }).to_string()
    }

    fn near(w: &[(&str, f64, f64, f64)]) -> String {
        json!({ "code": "Ok", "waypoints": w.iter().map(|(name, distance, lon, lat)| json!({ "name": name, "distance": distance, "location": [lon, lat] })).collect::<Vec<_>>() }).to_string()
    }

    fn front_fake(r: String, n: String) -> Getter {
        getter_fn(move |url| Ok(if url.contains("nominatim") { r.clone() } else { n.clone() }))
    }

    const CENTRE: LatLon = LatLon { lat: 40.1941756, lon: 44.4941469 };

    #[tokio::test]
    async fn snap_moves_a_building_centre_onto_the_named_street() {
        let db = Db::memory();
        let p = geo::snap_to_frontage(&db, CENTRE, &front_fake(rev(Some("6"), "Օրբելի"), near(&[("", 14.0, 44.494071, 40.19429), ("Օրբելի", 23.0, 44.494273, 40.193994), ("Երզնկյան", 35.0, 44.493952, 40.194459)]))).await;
        assert_eq!(p, LatLon { lat: 40.193994, lon: 44.494273 });
    }

    #[tokio::test]
    async fn snap_leaves_the_point_alone_without_house_number_close_road_or_network() {
        let db = Db::memory();
        assert_eq!(geo::snap_to_frontage(&db, CENTRE, &front_fake(rev(None, "Օրբելի"), near(&[("Օրբելի", 20.0, 44.49, 40.19)]))).await, CENTRE);
        let p = LatLon { lat: 40.1, lon: 44.1 };
        assert_eq!(geo::snap_to_frontage(&db, p, &front_fake(rev(Some("6"), "Օրբելի"), near(&[("Օրբելի", 300.0, 44.49, 40.19)]))).await, p);
        let p = LatLon { lat: 40.3, lon: 44.3 };
        assert_eq!(geo::snap_to_frontage(&db, p, &offline()).await, p);
        let cached: Option<i64> = db.conn().query_row("SELECT 1 FROM geo_cache WHERE query LIKE 'front:40.30000%'", [], |r| r.get(0)).optional().unwrap();
        assert_eq!(cached, None);
    }

    #[tokio::test]
    async fn snap_caches_the_answer_including_a_miss() {
        let db = Db::memory();
        let calls = Arc::new(AtomicUsize::new(0));
        let c = calls.clone();
        let f = getter_fn(move |url| {
            c.fetch_add(1, Ordering::SeqCst);
            Ok(if url.contains("nominatim") { rev(Some("6"), "Օրբելի") } else { near(&[("Օրբելի", 23.0, 44.494273, 40.193994)]) })
        });
        geo::snap_to_frontage(&db, CENTRE, &f).await;
        geo::snap_to_frontage(&db, CENTRE, &f).await;
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }
}
