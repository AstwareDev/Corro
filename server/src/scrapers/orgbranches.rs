use crate::db::{now, upsert_org_branches, Db, OrgBranch};
use crate::http::get;
use crate::scrapers::branches::{in_armenia, js};
use crate::scrapers::rateam::parse_flight;
use anyhow::Result;
use chrono::{DateTime, Datelike, Timelike, Utc};
use serde_json::{json, Value};

const DAYS: [&str; 7] = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];

fn find_branches(node: &Value, depth: u32) -> Option<&Vec<Value>> {
    if depth > 14 {
        return None;
    }
    match node {
        Value::Object(o) => {
            if let Some(Value::Array(list)) = o.get("organizationBranches") {
                return Some(list);
            }
            js::entries(o).into_iter().find_map(|(_, v)| find_branches(v, depth + 1))
        }
        Value::Array(a) => a.iter().find_map(|v| find_branches(v, depth + 1)),
        _ => None,
    }
}

fn str_field<'a>(b: &'a Value, key: &str) -> Option<&'a str> {
    b.get(key).and_then(Value::as_str)
}

fn truthy_field(b: &Value, key: &str) -> Option<String> {
    b.get(key).filter(|v| js::truthy(v)).map(js::to_string)
}

fn to_branch(b: &Value, provider: &str, kind: &str, ts: &str) -> Option<OrgBranch> {
    if let Some(status) = b.get("status").filter(|s| js::truthy(s)) {
        if status.as_str() != Some("ACTIVE") {
            return None;
        }
    }
    let lat = b.get("latitude").and_then(Value::as_f64);
    let lon = b.get("longitude").and_then(Value::as_f64);
    if !in_armenia(lat, lon) {
        return None;
    }
    let empty = Vec::new();
    let hours: Vec<Value> = b
        .get("workHours")
        .and_then(Value::as_array)
        .unwrap_or(&empty)
        .iter()
        .filter(|h| str_field(h, "schemaName") != Some("specialDays") && str_field(h, "day") != Some("specialDays"))
        .map(|h| {
            let mut o = serde_json::Map::new();
            for k in ["day", "open", "close"] {
                if let Some(v) = h.get(k) {
                    o.insert(k.to_string(), v.clone());
                }
            }
            o.insert("enabled".into(), json!(h.get("enabled") != Some(&Value::Bool(false))));
            Value::Object(o)
        })
        .collect();
    let address = js::trim(str_field(b, "address").unwrap_or("")).to_string();
    Some(OrgBranch {
        provider: provider.to_string(),
        kind: kind.to_string(),
        branch_id: b.get("id").map(js::to_string).unwrap_or_else(|| "undefined".into()),
        name: js::trim(str_field(b, "name").unwrap_or("")).to_string(),
        address: (!address.is_empty()).then_some(address),
        city: b.get("city").filter(|c| !c.is_null()).map(js::to_string),
        lat: lat?,
        lon: lon?,
        phone: truthy_field(b, "phone1").or_else(|| truthy_field(b, "phone2")),
        round_the_clock: i64::from(b.get("roundTheClock").is_some_and(js::truthy)),
        hours_json: (!hours.is_empty()).then(|| Value::Array(hours).to_string()),
        scraped_at: ts.to_string(),
    })
}

pub fn parse_org_branches(html: &str, provider: &str, kind: &str, ts: &str) -> Vec<OrgBranch> {
    let rows = parse_flight(html);
    for row in rows.values() {
        let Some(list) = find_branches(row, 0) else { continue };
        return list.iter().filter_map(|b| to_branch(b, provider, kind, ts)).collect();
    }
    Vec::new()
}

fn to_minutes(s: &str) -> f64 {
    let mut parts = s.split(':').map(|p| {
        let t = js::trim(p);
        if t.is_empty() {
            0.0
        } else {
            t.parse::<f64>().unwrap_or(f64::NAN)
        }
    });
    let h = parts.next().unwrap_or(f64::NAN);
    let m = parts.next().filter(|m| *m != 0.0 && !m.is_nan()).unwrap_or(0.0);
    h * 60.0 + m
}

pub fn is_open_at(round_the_clock: i64, hours_json: Option<&str>, at: DateTime<Utc>) -> Option<bool> {
    if round_the_clock != 0 {
        return Some(true);
    }
    let hours_json = hours_json.filter(|h| !h.is_empty())?;
    let local = at + chrono::Duration::hours(4);
    let day = DAYS[local.weekday().num_days_from_sunday() as usize];
    let mins = f64::from(local.hour() * 60 + local.minute());
    let list: Vec<Value> = serde_json::from_str(hours_json).unwrap_or_default();
    let Some(today) = list.iter().find(|h| str_field(h, "day") == Some(day)) else { return Some(false) };
    if !today.get("enabled").is_some_and(js::truthy) {
        return Some(false);
    }
    let open = to_minutes(str_field(today, "open").unwrap_or(""));
    let close = to_minutes(str_field(today, "close").unwrap_or(""));
    Some(if close > open { mins >= open && mins < close } else { mins >= open || mins < close })
}

pub fn is_open_now(b: &OrgBranch, at: DateTime<Utc>) -> Option<bool> {
    is_open_at(b.round_the_clock, b.hours_json.as_deref(), at)
}

pub fn page_url(provider: &str, kind: &str) -> String {
    format!("https://www.rate.am/en/{}/{provider}", if kind == "bank" { "bank" } else { "exchange-point" })
}

fn providers(db: &Db) -> Result<Vec<(String, String)>> {
    let conn = db.conn();
    let mut st = conn.prepare_cached("SELECT DISTINCT provider, kind FROM rates ORDER BY kind, provider")?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn replace_provider(db: &Db, provider: &str, kind: &str, rows: &[OrgBranch]) -> Result<()> {
    db.conn().prepare_cached("DELETE FROM org_branches WHERE provider=?1 AND kind=?2")?.execute([provider, kind])?;
    upsert_org_branches(db, rows)
}

pub async fn run(db: &Db, args: Option<Vec<String>>) -> Result<Value> {
    let providers = providers(db)?;
    let only = args.unwrap_or_default();
    let mut total = 0usize;
    let mut ok = 0usize;
    for (provider, kind) in &providers {
        if !only.is_empty() && !only.contains(provider) {
            continue;
        }
        let result = match get(&page_url(provider, kind)).await {
            Ok(html) => {
                let rows = parse_org_branches(&html, provider, kind, &now());
                if rows.is_empty() {
                    Ok(0)
                } else {
                    replace_provider(db, provider, kind, &rows).map(|_| {
                        ok += 1;
                        rows.len()
                    })
                }
            }
            Err(e) => Err(e),
        };
        match result {
            Ok(n) => total += n,
            Err(e) => crate::ops::warn("scraper", format!("org branches {kind} {provider}: {e}")),
        }
    }
    crate::ops::info("scraper", format!("org branches: {total} branches for {ok}/{} providers", providers.len()));
    Ok(Value::from(total))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TS: &str = "2026-11-11T08:00:00Z";

    fn at(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    fn weekday_hours() -> String {
        let days = ["monday", "tuesday", "wednesday", "thursday", "friday"];
        Value::Array(days.iter().map(|d| json!({ "day": d, "open": "09:30", "close": "17:30", "enabled": true })).collect()).to_string()
    }

    #[test]
    fn uses_yerevan_time_and_weekdays() {
        let h = weekday_hours();
        assert_eq!(is_open_at(0, Some(&h), at("2026-11-11T05:30:00Z")), Some(true));
        assert_eq!(is_open_at(0, Some(&h), at("2026-11-11T04:00:00Z")), Some(false));
        assert_eq!(is_open_at(0, Some(&h), at("2026-11-14T08:00:00Z")), Some(false));
    }

    #[test]
    fn round_the_clock_unknown_hours_and_midnight_close() {
        assert_eq!(is_open_at(1, None, Utc::now()), Some(true));
        assert_eq!(is_open_at(0, None, Utc::now()), None);
        let late = json!([{ "day": "wednesday", "open": "09:00", "close": "00:00", "enabled": true }]).to_string();
        assert_eq!(is_open_at(0, Some(&late), at("2026-11-11T18:00:00Z")), Some(true));
    }

    #[test]
    fn reads_organization_branches_and_skips_bad_coordinates() {
        let data = json!({ "children": ["$", "div", null, { "organizationBranches": [
            { "id": "a", "name": "Main", "address": "Amiryan 15", "phone1": "+37491324747", "latitude": 40.168, "longitude": 44.5, "status": "ACTIVE", "roundTheClock": null, "city": "Yerevan",
              "workHours": [{ "day": "monday", "open": "09:00", "close": "23:00", "enabled": true, "schemaName": "workday" }, { "day": "specialDays", "open": "09:00", "close": "23:00", "enabled": true, "schemaName": "specialDays" }] },
            { "id": "b", "name": "Broken", "address": "x", "latitude": 0, "longitude": 0, "status": "ACTIVE" },
            { "id": "c", "name": "Closed", "address": "y", "latitude": 40.1, "longitude": 44.4, "status": "CLOSED" }
        ] }] });
        let chunk = format!("1a:{data}\n");
        let html = format!("<script>self.__next_f.push([1,{}])</script>", serde_json::to_string(&chunk).unwrap());
        let rows = parse_org_branches(&html, "zovq", "exchange_point", TS);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].provider, "zovq");
        assert_eq!(rows[0].branch_id, "a");
        assert_eq!(rows[0].address.as_deref(), Some("Amiryan 15"));
        assert_eq!(rows[0].phone.as_deref(), Some("+37491324747"));
        let hours: Vec<Value> = serde_json::from_str(rows[0].hours_json.as_deref().unwrap()).unwrap();
        assert_eq!(hours.len(), 1);
        assert_eq!(rows[0].hours_json.as_deref(), Some(r#"[{"day":"monday","open":"09:00","close":"23:00","enabled":true}]"#));
    }
}
