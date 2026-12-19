use crate::db::{now, Db};
use crate::http::{self, qs, Getter};
use anyhow::Result;
use regex::Regex;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub lat: f64,
    pub lon: f64,
    pub label: String,
}

impl Place {
    pub fn ll(&self) -> LatLon {
        LatLon { lat: self.lat, lon: self.lon }
    }
}

const AM_VIEWBOX: &str = "43.4,41.4,46.7,38.8";

pub fn haversine_km(a: LatLon, b: LatLon) -> f64 {
    let r = 6371.0;
    let rad = |d: f64| d.to_radians();
    let h = (rad(b.lat - a.lat) / 2.0).sin().powi(2) + rad(a.lat).cos() * rad(b.lat).cos() * (rad(b.lon - a.lon) / 2.0).sin().powi(2);
    2.0 * r * h.sqrt().asin()
}

static COORDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(-?\d{1,2}\.\d+)\s*[, ]\s*(-?\d{1,3}\.\d+)\s*$").unwrap());
static NUM_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+\p{L}?$").unwrap());
static STREET_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(street|st|str|avenue|ave|district|улица|ул|проспект|пр|փողոց|պողոտա)\.?$").unwrap());

pub fn parse_coords(text: &str) -> Option<LatLon> {
    let c = COORDS.captures(text)?;
    let lat: f64 = c[1].parse().ok()?;
    let lon: f64 = c[2].parse().ok()?;
    (lat > 38.8 && lat < 41.4 && lon > 43.4 && lon < 46.7).then_some(LatLon { lat, lon })
}

pub async fn geocode(db: &Db, text: &str) -> Result<Option<Place>> {
    geocode_with(db, text, &http::default_getter()).await
}

pub async fn geocode_with(db: &Db, text: &str, get: &Getter) -> Result<Option<Place>> {
    if let Some(p) = geocode_once(db, text, get).await? {
        return Ok(Some(p));
    }
    let cleaned: String = text.chars().map(|c| if ",/#№".contains(c) { ' ' } else { c }).collect();
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let no_num = words.iter().filter(|w| !NUM_WORD.is_match(w)).cloned().collect::<Vec<_>>().join(" ");
    let no_street = no_num.split(' ').filter(|w| !STREET_WORD.is_match(w)).collect::<Vec<_>>().join(" ");
    let first = no_street.split(' ').next().unwrap_or("").to_string();
    let mut tried: HashSet<String> = HashSet::from([text.trim().to_lowercase()]);
    for v in [no_num, no_street.clone(), first] {
        if v.chars().count() < 3 || tried.contains(&v.to_lowercase()) {
            continue;
        }
        tried.insert(v.to_lowercase());
        if let Some(p) = geocode_once(db, &v, get).await? {
            return Ok(Some(p));
        }
    }
    Ok(None)
}

async fn geocode_once(db: &Db, text: &str, get: &Getter) -> Result<Option<Place>> {
    let q = text.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    if q.is_empty() {
        return Ok(None);
    }
    if let Some(d) = parse_coords(&q) {
        return Ok(Some(Place { lat: d.lat, lon: d.lon, label: format!("{:.5}, {:.5}", d.lat, d.lon) }));
    }
    let row: Option<(Option<f64>, Option<f64>, Option<String>)> = db
        .conn()
        .query_row("SELECT lat, lon, label FROM geo_cache WHERE query=?1", [&q], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?;
    if let Some((lat, lon, label)) = row {
        return Ok(match (lat, lon) {
            (Some(lat), Some(lon)) => Some(Place { lat, lon, label: label.unwrap_or(q) }),
            _ => None,
        });
    }
    let url = format!(
        "https://nominatim.openstreetmap.org/search?{}",
        qs(&[("q", text.trim()), ("format", "jsonv2"), ("limit", "1"), ("countrycodes", "am"), ("viewbox", AM_VIEWBOX), ("bounded", "1"), ("accept-language", "en")])
    );
    let body = get(url).await?;
    let v: Value = serde_json::from_str(&body)?;
    let hit = v.get(0).and_then(|h| {
        let lat = h.get("lat")?.as_str()?.parse::<f64>().ok()?;
        let lon = h.get("lon")?.as_str()?.parse::<f64>().ok()?;
        Some(Place { lat, lon, label: h.get("display_name").and_then(|x| x.as_str()).unwrap_or("").to_string() })
    });
    db.conn().execute(
        "INSERT OR REPLACE INTO geo_cache(query,lat,lon,label,fetched_at) VALUES(?1,?2,?3,?4,?5)",
        params![q, hit.as_ref().map(|h| h.lat), hit.as_ref().map(|h| h.lon), hit.as_ref().map(|h| h.label.clone()), now()],
    )?;
    Ok(hit)
}

pub async fn snap_to_frontage(db: &Db, p: LatLon, get: &Getter) -> LatLon {
    let key = format!("front:{:.5},{:.5}", p.lat, p.lon);
    let row: Option<(Option<f64>, Option<f64>)> = db
        .conn()
        .query_row("SELECT lat, lon FROM geo_cache WHERE query=?1", [&key], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .ok()
        .flatten();
    if let Some((lat, lon)) = row {
        return match (lat, lon) {
            (Some(lat), Some(lon)) => LatLon { lat, lon },
            _ => p,
        };
    }
    let found: Result<Option<LatLon>> = async {
        let url = format!(
            "https://nominatim.openstreetmap.org/reverse?{}",
            qs(&[("lat", &p.lat.to_string()), ("lon", &p.lon.to_string()), ("format", "jsonv2"), ("zoom", "18"), ("addressdetails", "1"), ("accept-language", "hy")])
        );
        let rev: Value = serde_json::from_str(&get(url).await?)?;
        let addr = rev.get("address");
        let road = addr.and_then(|a| a.get("road")).and_then(|v| v.as_str()).map(|s| s.to_string());
        let house = addr.and_then(|a| a.get("house_number")).and_then(|v| v.as_str()).filter(|s| !s.is_empty());
        let (Some(road), Some(_)) = (road, house) else { return Ok(None) };
        let url = format!("https://router.project-osrm.org/nearest/v1/driving/{:.6},{:.6}?number=10", p.lon, p.lat);
        let near: Value = serde_json::from_str(&get(url).await?)?;
        if near.get("code").and_then(|c| c.as_str()) != Some("Ok") {
            return Ok(None);
        }
        let hit = near.get("waypoints").and_then(|w| w.as_array()).and_then(|ws| {
            ws.iter().find(|w| w.get("name").and_then(|n| n.as_str()) == Some(road.as_str()) && w.get("distance").and_then(|d| d.as_f64()).unwrap_or(f64::MAX) <= 120.0)
        });
        Ok(hit.and_then(|w| {
            let loc = w.get("location")?.as_array()?;
            Some(LatLon { lat: loc.get(1)?.as_f64()?, lon: loc.first()?.as_f64()? })
        }))
    }
    .await;
    let out = match found {
        Ok(o) => o,
        Err(_) => return p,
    };
    let _ = db.conn().execute(
        "INSERT OR REPLACE INTO geo_cache(query,lat,lon,label,fetched_at) VALUES(?1,?2,?3,?4,?5)",
        params![key, out.map(|o| o.lat), out.map(|o| o.lon), out.map(|_| "frontage"), now()],
    );
    out.unwrap_or(p)
}

pub async fn reverse_geocode(db: &Db, p: LatLon, get: &Getter) -> Option<String> {
    let key = format!("rev:{:.3},{:.3}", p.lat, p.lon);
    let row: Option<Option<String>> = db.conn().query_row("SELECT label FROM geo_cache WHERE query=?1", [&key], |r| r.get(0)).optional().ok().flatten();
    if let Some(l) = row {
        return l;
    }
    let url = format!(
        "https://nominatim.openstreetmap.org/reverse?{}",
        qs(&[("lat", &p.lat.to_string()), ("lon", &p.lon.to_string()), ("format", "jsonv2"), ("zoom", "16"), ("addressdetails", "1"), ("accept-language", "en")])
    );
    let body = get(url).await.ok()?;
    let v: Value = serde_json::from_str(&body).ok()?;
    let a = v.get("address").cloned().unwrap_or(Value::Null);
    let pick = |keys: &[&str]| keys.iter().find_map(|k| a.get(*k).and_then(|x| x.as_str()).map(|s| s.to_string()));
    let area = pick(&["suburb", "neighbourhood", "quarter", "city_district", "village", "hamlet"]);
    let city = pick(&["city", "town", "municipality", "state"]);
    let mut parts: Vec<String> = vec![];
    for x in [area, city].into_iter().flatten() {
        if !x.is_empty() && !parts.contains(&x) {
            parts.push(x);
        }
    }
    let label = if parts.is_empty() { None } else { Some(parts.join(", ")) };
    let _ = db.conn().execute(
        "INSERT OR REPLACE INTO geo_cache(query,lat,lon,label,fetched_at) VALUES(?1,?2,?3,?4,?5)",
        params![key, p.lat, p.lon, label, now()],
    );
    label
}

#[derive(Clone, Debug, Serialize)]
pub struct Matrix {
    pub km: Vec<Vec<f64>>,
    pub min: Vec<Vec<f64>>,
    pub source: &'static str,
}

pub async fn distance_matrix(points: &[LatLon]) -> Matrix {
    let coords = points.iter().map(|p| format!("{:.6},{:.6}", p.lon, p.lat)).collect::<Vec<_>>().join(";");
    let url = format!("https://router.project-osrm.org/table/v1/driving/{coords}?annotations=distance,duration");
    if let Ok(body) = http::get(&url).await {
        if let Ok(v) = serde_json::from_str::<Value>(&body) {
            let grid = |k: &str| -> Option<Vec<Vec<f64>>> {
                v.get(k)?.as_array()?.iter().map(|row| row.as_array()?.iter().map(|x| x.as_f64()).collect::<Option<Vec<f64>>>()).collect()
            };
            if v.get("code").and_then(|c| c.as_str()) == Some("Ok") {
                if let (Some(d), Some(t)) = (grid("distances"), grid("durations")) {
                    return Matrix {
                        km: d.iter().map(|r| r.iter().map(|x| x / 1000.0).collect()).collect(),
                        min: t.iter().map(|r| r.iter().map(|x| x / 60.0).collect()).collect(),
                        source: "osrm",
                    };
                }
            }
        }
    }
    let km: Vec<Vec<f64>> = points.iter().map(|a| points.iter().map(|b| haversine_km(*a, *b) * 1.35).collect()).collect();
    let min = km.iter().map(|r| r.iter().map(|d| d / 25.0 * 60.0).collect()).collect();
    Matrix { km, min, source: "estimate" }
}
