use crate::db::{now, upsert_rates, Db, Rate};
use crate::http::get;
use crate::scrapers::branches::js;
use anyhow::Result;
use regex::Regex;
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::sync::LazyLock;

const BASE: &str = "https://www.rate.am/hy/armenian-dram-exchange-rates";
const PAGES: [(&str, &str); 2] = [("bank", "/banks"), ("exchange_point", "/exchange-points")];

pub type Rows = Map<String, Value>;
type CodeMap = Vec<(String, Value)>;

static PUSH_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"self\.__next_f\.push\(\[1,("(?:[^"\\]|\\[^\n\r\x{2028}\x{2029}])*")\]\)"#).unwrap());
static ROW_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([0-9a-f]+):([\[{][^\n\r\x{2028}\x{2029}]*)$").unwrap());
static REF_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\$[0-9a-f]+$").unwrap());

fn channel_of(ch: &str) -> Option<&'static str> {
    match ch {
        "CASH" | "RETAIL" => Some("cash"),
        "CARD" => Some("card"),
        "CLEARING" => Some("clearing"),
        "CORPORATE" => Some("corporate"),
        _ => None,
    }
}

pub fn parse_flight(html: &str) -> Rows {
    let mut stream = String::new();
    for m in PUSH_RE.captures_iter(html) {
        if let Ok(chunk) = serde_json::from_str::<String>(&m[1]) {
            stream.push_str(&chunk);
        }
    }
    let mut rows = Rows::new();
    for line in stream.split('\n') {
        let Some(m) = ROW_RE.captures(line) else { continue };
        if let Ok(v) = serde_json::from_str::<Value>(&m[2]) {
            rows.insert(m[1].to_string(), v);
        }
    }
    rows
}

fn ref_target(v: &Value) -> Option<&str> {
    match v {
        Value::String(s) if REF_RE.is_match(s) => Some(&s[1..]),
        _ => None,
    }
}

fn resolve(rows: &Rows, v: &Value, depth: u32) -> Value {
    if depth > 12 {
        return v.clone();
    }
    if let Some(target) = ref_target(v).and_then(|id| rows.get(id)) {
        return resolve(rows, target, depth + 1);
    }
    match v {
        Value::Array(a) => Value::Array(a.iter().map(|x| resolve(rows, x, depth + 1)).collect()),
        Value::Object(o) => Value::Object(js::entries(o).into_iter().map(|(k, x)| (k.clone(), resolve(rows, x, depth + 1))).collect()),
        _ => v.clone(),
    }
}

fn find_maps(rows: &Rows) -> (CodeMap, CodeMap) {
    let mut orgs: CodeMap = Vec::new();
    let mut rate_blocks: CodeMap = Vec::new();
    for v in rows.values() {
        let Value::Object(obj) = v else { continue };
        let entries = js::entries(obj);
        if entries.len() < 3 || !entries.iter().all(|(_, x)| ref_target(x).is_some()) {
            continue;
        }
        let Some(Value::Object(first)) = ref_target(entries[0].1).and_then(|id| rows.get(id)) else { continue };
        let lookup = |r: &Value| ref_target(r).and_then(|id| rows.get(id)).cloned().unwrap_or(Value::Null);
        if first.contains_key("organizationType") && first.contains_key("name") && entries.len() > orgs.len() {
            orgs = entries.iter().map(|(k, r)| ((*k).clone(), lookup(r))).collect();
        } else if first.contains_key("lastUpdated") && first.contains_key("rates") && entries.len() > rate_blocks.len() {
            rate_blocks = entries.iter().map(|(k, r)| ((*k).clone(), resolve(rows, &lookup(r), 0))).collect();
        }
    }
    (orgs, rate_blocks)
}

fn quote_num(v: Option<&Value>) -> Option<f64> {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => js::to_string(x),
    };
    let n = js::parse_float(&s);
    (n.is_finite() && n > 0.0).then_some(n)
}

fn iso_seconds(ms: f64) -> Option<String> {
    chrono::DateTime::from_timestamp_millis(ms.trunc() as i64).map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

fn provider_of(org: &Value, code: &str) -> String {
    for k in ["slug", "code"] {
        match org.get(k) {
            None | Some(Value::Null) => continue,
            Some(v) => return js::to_string(v),
        }
    }
    code.to_string()
}

pub fn parse_rates(html: &str, kind: &str, ts: &str) -> Vec<Rate> {
    let rows = parse_flight(html);
    let (orgs, rate_blocks) = find_maps(&rows);
    let mut out = Vec::new();
    for (code, block) in &rate_blocks {
        let Some(org) = orgs.iter().rev().find(|(k, _)| k == code).map(|(_, o)| o).filter(|o| js::truthy(o)) else { continue };
        let Some(rates) = block.get("rates").filter(|r| js::truthy(r)) else { continue };
        let updated = match block.get("lastUpdated") {
            Some(Value::Number(n)) => n.as_f64().filter(|f| f.is_finite()).and_then(iso_seconds),
            _ => None,
        };
        let Value::Object(rates) = rates else { continue };
        let name = org.get("name").and_then(Value::as_str).map(|s| js::trim(s).to_string()).unwrap_or_default();
        let provider = provider_of(org, code);
        for (currency, by_channel) in js::entries(rates) {
            if currency.contains('/') {
                continue;
            }
            let Value::Object(by_channel) = by_channel else { continue };
            for (ch, q) in js::entries(by_channel) {
                let Some(channel) = channel_of(ch) else { continue };
                let buy = quote_num(q.get("buy"));
                let sell = quote_num(q.get("sell"));
                if buy.is_none() && sell.is_none() {
                    continue;
                }
                out.push(Rate {
                    provider: provider.clone(),
                    name: name.clone(),
                    kind: kind.to_string(),
                    currency: currency.clone(),
                    channel: channel.to_string(),
                    buy,
                    sell,
                    updated_at: updated.clone(),
                    scraped_at: ts.to_string(),
                });
            }
        }
    }
    out
}

pub async fn run(db: &Db, _args: Option<Vec<String>>) -> Result<Value> {
    let ts = now();
    let mut total = 0usize;
    for (kind, path) in PAGES {
        let html = get(&format!("{BASE}{path}")).await?;
        let rows = parse_rates(&html, kind, &ts);
        upsert_rates(db, &rows)?;
        total += rows.len();
        let providers: HashSet<&str> = rows.iter().map(|r| r.provider.as_str()).collect();
        crate::ops::info("scraper", format!("rate.am {kind}: {} quotes from {} providers", rows.len(), providers.len()));
    }
    Ok(Value::from(total))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::upsert_rates;
    use crate::rates::{best_rates, median_rate, BestRateOpts};

    const TS: &str = "2026-11-11T12:00:00Z";

    fn read(f: &str) -> String {
        std::fs::read_to_string(format!("{}/tests/fixtures/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    fn fixtures() -> (Vec<Rate>, Vec<Rate>) {
        (parse_rates(&read("rate_banks.html"), "bank", TS), parse_rates(&read("rate_exch.html"), "exchange_point", TS))
    }

    #[test]
    fn extracts_banks_with_named_providers_and_usd_cash_quotes() {
        let (banks, _) = fixtures();
        assert!(banks.iter().map(|r| &r.provider).collect::<HashSet<_>>().len() >= 15);
        let acba = banks.iter().find(|r| r.provider == "acba-bank" && r.currency == "USD" && r.channel == "cash").unwrap();
        assert!(acba.buy.unwrap() > 300.0);
        assert!(acba.sell.unwrap() > acba.buy.unwrap());
        assert_eq!(acba.name, "Ակբա բանկ");
        assert!(acba.updated_at.as_deref().unwrap().starts_with("2026-"));
    }

    #[test]
    fn extracts_many_exchange_points_retail_is_cash() {
        let (_, points) = fixtures();
        assert!(points.iter().map(|r| &r.provider).collect::<HashSet<_>>().len() > 30);
        assert!(points.iter().any(|r| r.channel == "cash" && r.currency == "USD"));
        assert!(points.iter().any(|r| r.channel == "corporate"));
    }

    #[test]
    fn drops_cross_pairs_and_unquoted_rates() {
        let (banks, points) = fixtures();
        for r in banks.iter().chain(points.iter()) {
            assert!(!r.currency.contains('/'));
            assert!(!(r.buy.is_none() && r.sell.is_none()));
            assert!(r.buy.unwrap_or(1.0) > 0.0);
            assert!(r.sell.unwrap_or(1.0) > 0.0);
        }
    }

    #[test]
    fn stores_quotes_and_ranks_best_places_to_buy_and_sell_usd() {
        let (banks, points) = fixtures();
        let db = Db::memory();
        let all: Vec<Rate> = banks.iter().chain(points.iter()).cloned().collect();
        upsert_rates(&db, &all).unwrap();
        let buy = best_rates(&db, &BestRateOpts { currency: "USD".into(), action: "buy".into(), limit: Some(3), ..Default::default() });
        let sell = best_rates(&db, &BestRateOpts { currency: "USD".into(), action: "sell".into(), limit: Some(3), ..Default::default() });
        assert_eq!(buy.len(), 3);
        assert!(buy[0].amd_per_unit <= buy[2].amd_per_unit);
        assert!(sell[0].amd_per_unit >= sell[2].amd_per_unit);
        let median = median_rate(&db, "USD", "sell").unwrap();
        assert!(buy[0].amd_per_unit <= median);
        upsert_rates(&db, &banks).unwrap();
        let n: i64 = db.conn().query_row("SELECT count(*) c FROM rate_snapshots", [], |r| r.get(0)).unwrap();
        assert_eq!(n as usize, banks.len() * 2 + points.len());
    }

    #[test]
    fn resolves_refs_and_prefers_largest_maps() {
        let stream = "0:{\"x\":1}\n1:{\"a\":\"$2\",\"b\":\"$3\",\"c\":\"$4\"}\n2:{\"organizationType\":\"BANK\",\"name\":\" Bank A \",\"slug\":\"bank-a\"}\n3:{\"organizationType\":\"BANK\",\"name\":\"B\",\"slug\":null,\"code\":\"bcode\"}\n4:{\"organizationType\":\"BANK\",\"name\":\"C\"}\n5:{\"a\":\"$6\",\"b\":\"$7\",\"c\":\"$8\"}\n6:{\"lastUpdated\":1762862400000,\"rates\":\"$9\"}\n7:{\"lastUpdated\":null,\"rates\":{\"USD\":{\"CASH\":{\"buy\":\"0\",\"sell\":\"\"}}}}\n8:{\"lastUpdated\":1,\"rates\":{\"EUR/USD\":{\"CASH\":{\"buy\":\"1\",\"sell\":\"1\"}},\"EUR\":{\"CARD\":{\"buy\":\"400\",\"sell\":\"410\"},\"OTHER\":{\"buy\":\"1\",\"sell\":\"1\"}}}}\n9:{\"USD\":{\"RETAIL\":{\"buy\":\"380.5\",\"sell\":\"385\"}}}\n";
        let html = format!("<script>self.__next_f.push([1,{}])</script>", serde_json::to_string(stream).unwrap());
        let r = parse_rates(&html, "bank", TS);
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].provider.as_str(), r[0].name.as_str(), r[0].channel.as_str(), r[0].buy, r[0].sell), ("bank-a", "Bank A", "cash", Some(380.5), Some(385.0)));
        assert_eq!(r[0].updated_at.as_deref(), Some("2025-11-11T12:00:00Z"));
        assert_eq!((r[1].provider.as_str(), r[1].currency.as_str(), r[1].channel.as_str()), ("c", "EUR", "card"));
        assert_eq!(r[1].updated_at.as_deref(), Some("1970-01-01T00:00:00Z"));
    }
}
