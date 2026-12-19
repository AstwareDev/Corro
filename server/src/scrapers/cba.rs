use crate::config::USER_AGENT;
use crate::db::{now, Db};
use crate::scrapers::branches::js;
use anyhow::{anyhow, Result};
use regex::Regex;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::Value;
use std::sync::LazyLock;

const CBA_URL: &str = "https://api.cba.am/exchangerates.asmx";
const BODY: &str = r#"<?xml version="1.0" encoding="utf-8"?><soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/"><soap:Body><ExchangeRatesLatest xmlns="http://www.cba.am/"/></soap:Body></soap:Envelope>"#;

static DATE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<CurrentDate>([0-9]{4}-[0-9]{2}-[0-9]{2})").unwrap());
static RATE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<ExchangeRate><ISO>([A-Z]{3})</ISO><Amount>([0-9.]+)</Amount><Rate>([0-9.]+)</Rate>").unwrap());

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CbaRate {
    pub currency: String,
    pub date: String,
    #[serde(serialize_with = "js::serialize_number")]
    pub rate: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CentralRate {
    #[serde(serialize_with = "js::serialize_number")]
    pub rate: f64,
    pub date: String,
}

pub fn parse_cba(xml: &str) -> Vec<CbaRate> {
    let Some(date) = DATE_RE.captures(xml).map(|c| c[1].to_string()) else { return Vec::new() };
    RATE_RE
        .captures_iter(xml)
        .filter_map(|m| {
            let amount = js::parse_float(&m[2]);
            let rate = js::parse_float(&m[3]);
            (amount > 0.0 && rate > 0.0).then(|| CbaRate { currency: m[1].to_string(), date: date.clone(), rate: rate / amount })
        })
        .collect()
}

pub fn store_rates(db: &Db, rates: &[CbaRate]) -> Result<()> {
    let conn = db.conn();
    let mut ins = conn.prepare_cached("INSERT OR REPLACE INTO cba_rates(currency,date,rate,scraped_at) VALUES(?1,?2,?3,?4)")?;
    let ts = now();
    for r in rates {
        ins.execute(params![r.currency, r.date, r.rate, ts])?;
    }
    Ok(())
}

pub async fn run(db: &Db, _args: Option<Vec<String>>) -> Result<Value> {
    let res = crate::http::client()
        .post(CBA_URL)
        .header("Content-Type", "text/xml; charset=utf-8")
        .header("SOAPAction", "\"http://www.cba.am/ExchangeRatesLatest\"")
        .header("User-Agent", USER_AGENT)
        .body(BODY)
        .send()
        .await?;
    if !res.status().is_success() {
        return Err(anyhow!("cba HTTP {}", res.status().as_u16()));
    }
    let rates = parse_cba(&res.text().await?);
    store_rates(db, &rates)?;
    Ok(Value::from(rates.len()))
}

pub fn central_rate(db: &Db, currency: &str) -> Option<CentralRate> {
    let conn = db.conn();
    let mut st = conn.prepare_cached("SELECT rate, date FROM cba_rates WHERE currency=? ORDER BY date DESC LIMIT 1").ok()?;
    st.query_row([currency.to_uppercase()], |r| Ok(CentralRate { rate: r.get(0)?, date: r.get(1)? })).optional().ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_soap_response_and_normalises_amount() {
        let xml = "<CurrentDate>2026-11-11T00:00:00</CurrentDate><Rates><ExchangeRate><ISO>USD</ISO><Amount>1</Amount><Rate>360.48</Rate></ExchangeRate><ExchangeRate><ISO>IRR</ISO><Amount>100</Amount><Rate>0.018917</Rate></ExchangeRate></Rates>";
        let r = parse_cba(xml);
        assert_eq!(r[0], CbaRate { currency: "USD".into(), date: "2026-11-11".into(), rate: 360.48 });
        assert!((r[1].rate - 0.00018917).abs() < 0.5e-8);
    }

    #[test]
    fn central_rate_reads_the_latest_date() {
        let db = Db::memory();
        store_rates(&db, &[CbaRate { currency: "USD".into(), date: "2026-11-10".into(), rate: 380.0 }, CbaRate { currency: "USD".into(), date: "2026-11-11".into(), rate: 381.5 }]).unwrap();
        assert_eq!(central_rate(&db, "usd"), Some(CentralRate { rate: 381.5, date: "2026-11-11".into() }));
        assert_eq!(central_rate(&db, "EUR"), None);
    }
}
