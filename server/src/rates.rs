use crate::db::{Db, Rate};
use crate::scrapers::branches::js;
use crate::scrapers::cba::central_rate;
use crate::units::js_round;
use chrono::{DateTime, Utc};
use rusqlite::types::Value as SqlValue;
use serde::Serialize;

#[derive(Clone, Debug, Default)]
pub struct BestRateOpts {
    pub currency: String,
    pub action: String,
    pub channel: Option<String>,
    pub kind: Option<String>,
    pub limit: Option<i64>,
    pub max_age_hours: Option<f64>,
    pub as_of: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RateQuote {
    #[serde(flatten)]
    pub rate: Rate,
    #[serde(serialize_with = "js::serialize_number")]
    pub amd_per_unit: f64,
}

impl std::ops::Deref for RateQuote {
    type Target = Rate;
    fn deref(&self) -> &Rate {
        &self.rate
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct VsCentral {
    #[serde(serialize_with = "js::serialize_number")]
    pub central: f64,
    pub date: String,
    #[serde(serialize_with = "js::serialize_number")]
    pub diff: f64,
    #[serde(serialize_with = "js::serialize_number")]
    pub pct: f64,
}

fn rate_column(col: &str) -> &'static str {
    if col == "sell" {
        "sell"
    } else {
        "buy"
    }
}

pub fn best_rates(db: &Db, o: &BestRateOpts) -> Vec<RateQuote> {
    let buying = o.action == "buy";
    let col = if buying { "sell" } else { "buy" };
    let dir = if buying { "ASC" } else { "DESC" };
    let mut params: Vec<(&str, SqlValue)> = vec![
        (":cur", SqlValue::Text(o.currency.to_uppercase())),
        (":ch", SqlValue::Text(o.channel.clone().unwrap_or_else(|| "cash".into()))),
    ];
    let mut where_sql = format!("currency=:cur AND channel=:ch AND {col} IS NOT NULL");
    if let Some(kind) = o.kind.as_ref().filter(|k| !k.is_empty()) {
        where_sql.push_str(" AND kind=:kind");
        params.push((":kind", SqlValue::Text(kind.clone())));
    }
    if let Some(hours) = o.max_age_hours.filter(|h| *h != 0.0 && !h.is_nan()) {
        where_sql.push_str(" AND updated_at >= :cutoff");
        let at = o.as_of.unwrap_or_else(Utc::now);
        let cutoff = at - chrono::Duration::milliseconds((hours * 3_600_000.0) as i64);
        params.push((":cutoff", SqlValue::Text(cutoff.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())));
    }
    params.push((":lim", SqlValue::Integer(o.limit.unwrap_or(5))));
    let sql = format!("SELECT * FROM rates WHERE {where_sql} ORDER BY {col} {dir}, updated_at DESC LIMIT :lim");
    let conn = db.conn();
    let Ok(mut st) = conn.prepare_cached(&sql) else { return Vec::new() };
    let bound: Vec<(&str, &dyn rusqlite::ToSql)> = params.iter().map(|(k, v)| (*k, v as &dyn rusqlite::ToSql)).collect();
    let Ok(rows) = st.query_map(bound.as_slice(), Rate::from_row) else { return Vec::new() };
    rows.filter_map(Result::ok)
        .map(|r| {
            let amd_per_unit = if buying { r.sell } else { r.buy }.unwrap_or(f64::NAN);
            RateQuote { rate: r, amd_per_unit }
        })
        .collect()
}

pub fn median_rate(db: &Db, currency: &str, col: &str) -> Option<f64> {
    median_rate_on(db, currency, col, "cash")
}

pub fn median_rate_on(db: &Db, currency: &str, col: &str, channel: &str) -> Option<f64> {
    let col = rate_column(col);
    let sql = format!("SELECT {col} v FROM rates WHERE currency=? AND channel=? AND {col} IS NOT NULL ORDER BY v");
    let vals: Vec<f64> = {
        let conn = db.conn();
        let mut st = conn.prepare_cached(&sql).ok()?;
        let rows = st.query_map([currency.to_uppercase(), channel.to_string()], |r| r.get::<_, f64>(0)).ok()?;
        rows.filter_map(Result::ok).collect()
    };
    if vals.is_empty() {
        return None;
    }
    let mid = vals.len() / 2;
    Some(if vals.len() % 2 == 1 { vals[mid] } else { (vals[mid - 1] + vals[mid]) / 2.0 })
}

pub fn vs_central(db: &Db, currency: &str, rate: f64) -> Option<VsCentral> {
    let c = central_rate(db, currency)?;
    Some(VsCentral {
        central: c.rate,
        date: c.date,
        diff: js_round((rate - c.rate) * 100.0) / 100.0,
        pct: js_round(((rate - c.rate) / c.rate) * 1e4) / 100.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::upsert_rates;
    use crate::scrapers::cba::{store_rates, CbaRate};

    fn rate(provider: &str, buy: Option<f64>, sell: Option<f64>, updated: &str) -> Rate {
        Rate {
            provider: provider.into(),
            name: provider.to_uppercase(),
            kind: "bank".into(),
            currency: "USD".into(),
            channel: "cash".into(),
            buy,
            sell,
            updated_at: Some(updated.into()),
            scraped_at: "2026-11-11T12:00:00Z".into(),
        }
    }

    #[test]
    fn ranks_filters_by_age_and_computes_median_and_central_gap() {
        let db = Db::memory();
        upsert_rates(&db, &[rate("a", Some(380.0), Some(385.0), "2026-11-11T11:00:00Z"), rate("b", Some(381.0), Some(384.0), "2026-11-09T11:00:00Z"), rate("c", None, Some(386.0), "2026-11-11T10:00:00Z")]).unwrap();
        let buy = best_rates(&db, &BestRateOpts { currency: "usd".into(), action: "buy".into(), ..Default::default() });
        assert_eq!(buy.iter().map(|q| q.provider.as_str()).collect::<Vec<_>>(), vec!["b", "a", "c"]);
        assert_eq!(buy[0].amd_per_unit, 384.0);
        let sell = best_rates(&db, &BestRateOpts { currency: "USD".into(), action: "sell".into(), ..Default::default() });
        assert_eq!(sell.iter().map(|q| q.provider.as_str()).collect::<Vec<_>>(), vec!["b", "a"]);
        let fresh = best_rates(&db, &BestRateOpts { currency: "USD".into(), action: "buy".into(), max_age_hours: Some(24.0), as_of: Some("2026-11-11T12:00:00Z".parse().unwrap()), ..Default::default() });
        assert_eq!(fresh.iter().map(|q| q.provider.as_str()).collect::<Vec<_>>(), vec!["a", "c"]);
        let json = serde_json::to_value(&buy[0]).unwrap();
        assert_eq!(json.as_object().unwrap().keys().next_back().unwrap(), "amd_per_unit");
        assert_eq!(median_rate(&db, "USD", "sell"), Some(385.0));
        assert_eq!(median_rate(&db, "USD", "buy"), Some(380.5));
        assert_eq!(median_rate(&db, "EUR", "buy"), None);
        assert_eq!(vs_central(&db, "USD", 384.0), None);
        store_rates(&db, &[CbaRate { currency: "USD".into(), date: "2026-11-11".into(), rate: 380.0 }]).unwrap();
        assert_eq!(vs_central(&db, "USD", 384.0), Some(VsCentral { central: 380.0, date: "2026-11-11".into(), diff: 4.0, pct: 1.05 }));
    }
}
