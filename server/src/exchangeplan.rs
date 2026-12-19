use crate::db::{Db, OrgBranch};
use crate::geo::{distance_matrix, haversine_km, LatLon, Matrix};
use crate::matching::types::{serialize_js_number, serialize_js_number_opt};
use crate::rates::{best_rates, BestRateOpts, RateQuote};
use crate::scrapers::orgbranches::is_open_now;
use crate::trip::{describe_assumptions, round_trip, Mode};
use crate::units::js_round;
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::future::Future;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExchangeOption {
    pub provider: String,
    pub name: String,
    pub kind: String,
    #[serde(serialize_with = "serialize_js_number")]
    pub rate_amd: f64,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub open_now: Option<bool>,
    #[serde(serialize_with = "serialize_js_number")]
    pub km_one_way: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub minutes_by_car_one_way: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub trip_cost_amd: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub trip_minutes: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub gross_amd: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub net_amd: f64,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExchangePlan {
    pub currency: String,
    pub action: String,
    #[serde(serialize_with = "serialize_js_number")]
    pub amount: f64,
    pub amount_assumed: bool,
    pub mode: Mode,
    pub distance_source: &'static str,
    pub assumptions: String,
    pub ranking: Vec<ExchangeOption>,
    pub best: Option<ExchangeOption>,
    pub nearest: Option<ExchangeOption>,
    #[serde(serialize_with = "serialize_js_number_opt")]
    pub net_saving_vs_nearest_amd: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct ExchangeQuery {
    pub currency: String,
    pub action: String,
    pub amount: Option<f64>,
    pub origin: LatLon,
    pub mode: Option<Mode>,
    pub at: Option<DateTime<Utc>>,
    pub top: Option<usize>,
}

struct Candidate {
    quote: RateQuote,
    branch: OrgBranch,
    open: Option<bool>,
    straight: f64,
}

fn num_cmp(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}

fn load_branches(db: &Db) -> Vec<OrgBranch> {
    let conn = db.conn();
    let Ok(mut st) = conn.prepare_cached("SELECT * FROM org_branches") else { return Vec::new() };
    let Ok(rows) = st.query_map([], OrgBranch::from_row) else { return Vec::new() };
    rows.filter_map(Result::ok).collect()
}

fn better_order(selling: bool, a: &ExchangeOption, b: &ExchangeOption) -> f64 {
    let by_net = if selling { b.net_amd - a.net_amd } else { a.net_amd - b.net_amd };
    if by_net != 0.0 && !by_net.is_nan() {
        by_net
    } else {
        a.km_one_way - b.km_one_way
    }
}

fn as_ordering(x: f64) -> Ordering {
    if x < 0.0 {
        Ordering::Less
    } else if x > 0.0 {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

pub async fn rank_exchange_with<F, Fut>(db: &Db, o: &ExchangeQuery, matrix_fn: F) -> ExchangePlan
where
    F: FnOnce(Vec<LatLon>) -> Fut,
    Fut: Future<Output = Matrix>,
{
    let mode = o.mode.unwrap_or_default();
    let amount_given = o.amount.is_some_and(|a| a > 0.0);
    let amount = if amount_given { o.amount.unwrap() } else { 100.0 };
    let at = o.at.unwrap_or_else(Utc::now);
    let selling = o.action == "sell";
    let quotes = best_rates(db, &BestRateOpts { currency: o.currency.clone(), action: o.action.clone(), limit: Some(500), ..Default::default() });
    let mut by_provider: HashMap<String, Vec<OrgBranch>> = HashMap::new();
    for b in load_branches(db) {
        by_provider.entry(format!("{}|{}", b.kind, b.provider)).or_default().push(b);
    }

    let mut cands: Vec<Candidate> = Vec::new();
    for q in quotes {
        let Some(list) = by_provider.get(&format!("{}|{}", q.kind, q.provider)).filter(|l| !l.is_empty()) else { continue };
        let mut scored: Vec<(&OrgBranch, Option<bool>, f64)> = list.iter().map(|b| (b, is_open_now(b, at), haversine_km(o.origin, LatLon { lat: b.lat, lon: b.lon }))).collect();
        scored.sort_by(|x, y| num_cmp(x.2, y.2));
        let pick = scored.iter().find(|s| s.1 != Some(false)).unwrap_or(&scored[0]);
        cands.push(Candidate { branch: pick.0.clone(), open: pick.1, straight: pick.2, quote: q });
    }

    let mut best_rate: Vec<usize> = (0..cands.len()).collect();
    best_rate.sort_by(|&a, &b| {
        let (ra, rb) = (cands[a].quote.amd_per_unit, cands[b].quote.amd_per_unit);
        if o.action == "buy" {
            num_cmp(ra, rb)
        } else {
            num_cmp(rb, ra)
        }
    });
    best_rate.truncate(12);
    let mut closest: Vec<usize> = (0..cands.len()).filter(|&i| cands[i].open != Some(false)).collect();
    closest.sort_by(|&a, &b| num_cmp(cands[a].straight, cands[b].straight));
    closest.truncate(5);
    let mut chosen: Vec<usize> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for i in best_rate.into_iter().chain(closest) {
        let key = format!("{}|{}", cands[i].quote.kind, cands[i].quote.provider);
        if !seen.contains(&key) {
            seen.push(key);
            chosen.push(i);
        }
    }
    let mut points = vec![o.origin];
    points.extend(chosen.iter().map(|&i| LatLon { lat: cands[i].branch.lat, lon: cands[i].branch.lon }));
    let m = matrix_fn(points).await;

    let mut options: Vec<ExchangeOption> = chosen
        .iter()
        .enumerate()
        .map(|(idx, &i)| {
            let c = &cands[i];
            let j = idx + 1;
            let rt = round_trip(mode, m.km[0][j], m.km[j][0], m.min[0][j], m.min[j][0]);
            let gross = js_round(amount * c.quote.amd_per_unit);
            ExchangeOption {
                provider: c.quote.provider.clone(),
                name: c.quote.name.clone(),
                kind: c.quote.kind.clone(),
                rate_amd: c.quote.amd_per_unit,
                address: c.branch.address.clone(),
                phone: c.branch.phone.clone(),
                open_now: c.open,
                km_one_way: js_round(m.km[0][j] * 10.0) / 10.0,
                minutes_by_car_one_way: js_round(m.min[0][j]),
                trip_cost_amd: rt.cost,
                trip_minutes: rt.minutes,
                gross_amd: gross,
                net_amd: if selling { gross - rt.cost } else { gross + rt.cost },
                lat: c.branch.lat,
                lon: c.branch.lon,
            }
        })
        .collect();
    options.sort_by(|a, b| as_ordering(better_order(selling, a, b)));
    let open_ones: Vec<&ExchangeOption> = options.iter().filter(|x| x.open_now != Some(false)).collect();
    let best = open_ones.first().copied().or(options.first()).cloned();
    let mut by_distance = open_ones.clone();
    by_distance.sort_by(|a, b| num_cmp(a.km_one_way, b.km_one_way));
    let nearest = by_distance.first().map(|x| (*x).clone());
    let net_saving_vs_nearest_amd = match (&best, &nearest) {
        (Some(b), Some(n)) => Some((b.net_amd - n.net_amd).abs() * if better_order(selling, b, n) <= 0.0 { 1.0 } else { 0.0 }),
        _ => None,
    };
    options.truncate(o.top.unwrap_or(5));
    ExchangePlan {
        currency: o.currency.to_uppercase(),
        action: o.action.clone(),
        amount,
        amount_assumed: !amount_given,
        mode,
        distance_source: m.source,
        assumptions: describe_assumptions(mode),
        ranking: options,
        best,
        nearest,
        net_saving_vs_nearest_amd,
    }
}

pub async fn rank_exchange(db: &Db, o: &ExchangeQuery) -> ExchangePlan {
    rank_exchange_with(db, o, |pts| async move { distance_matrix(&pts).await }).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{upsert_org_branches, upsert_rates, Rate};

    const TS: &str = "2026-11-11T08:00:00Z";

    fn rate(provider: &str, kind: &str, buy: f64, sell: f64) -> Rate {
        Rate { provider: provider.into(), name: provider.to_uppercase(), kind: kind.into(), currency: "USD".into(), channel: "cash".into(), buy: Some(buy), sell: Some(sell), updated_at: Some(TS.into()), scraped_at: TS.into() }
    }

    fn branch(provider: &str, kind: &str, lat: f64, lon: f64) -> OrgBranch {
        OrgBranch {
            provider: provider.into(),
            kind: kind.into(),
            branch_id: format!("{provider}1"),
            name: provider.into(),
            address: Some(format!("{provider} street")),
            city: Some("Yerevan".into()),
            lat,
            lon,
            phone: None,
            round_the_clock: 1,
            hours_json: None,
            scraped_at: TS.into(),
        }
    }

    fn exchange_db() -> Db {
        let db = Db::memory();
        upsert_rates(&db, &[rate("near-bank", "bank", 359.0, 362.0), rate("far-point", "exchange_point", 361.0, 361.5), rate("closed-point", "exchange_point", 362.0, 361.0)]).unwrap();
        let mut closed = branch("closed-point", "exchange_point", 40.181, 44.511);
        closed.round_the_clock = 0;
        closed.hours_json = Some(serde_json::json!([{ "day": "wednesday", "open": "09:00", "close": "10:00", "enabled": true }]).to_string());
        upsert_org_branches(&db, &[branch("near-bank", "bank", 40.18, 44.51), branch("far-point", "exchange_point", 40.23, 44.58), closed]).unwrap();
        db
    }

    const ORIGIN: LatLon = LatLon { lat: 40.18, lon: 44.5 };

    async fn matrix(pts: Vec<LatLon>) -> Matrix {
        let km: Vec<Vec<f64>> = pts.iter().map(|a| pts.iter().map(|b| (a.lat - b.lat).abs() * 111.0 + (a.lon - b.lon).abs() * 85.0).collect()).collect();
        let min = km.iter().map(|r| r.iter().map(|d| d * 3.0).collect()).collect();
        Matrix { km, min, source: "osrm" }
    }

    fn noon() -> DateTime<Utc> {
        "2026-11-11T08:00:00Z".parse().unwrap()
    }

    fn query(action: &str, amount: Option<f64>, mode: Mode) -> ExchangeQuery {
        ExchangeQuery { currency: "USD".into(), action: action.into(), amount, origin: ORIGIN, mode: Some(mode), at: Some(noon()), top: None }
    }

    #[tokio::test]
    async fn selling_200_a_slightly_better_rate_does_not_justify_a_taxi_across_town() {
        let db = exchange_db();
        let plan = rank_exchange_with(&db, &query("sell", Some(200.0), Mode::Taxi), matrix).await;
        assert!(plan.ranking.iter().any(|x| x.provider == "closed-point"));
        assert_eq!(plan.best.as_ref().unwrap().provider, "near-bank");
        assert_eq!(plan.nearest.as_ref().unwrap().provider, "near-bank");
        let far = plan.ranking.iter().find(|x| x.provider == "far-point").unwrap();
        assert_eq!(far.gross_amd, 72200.0);
        assert_eq!(far.net_amd, far.gross_amd - far.trip_cost_amd);
        assert!(far.net_amd < plan.best.as_ref().unwrap().net_amd);
    }

    #[tokio::test]
    async fn selling_a_large_sum_makes_the_far_place_worth_the_trip() {
        let db = exchange_db();
        let plan = rank_exchange_with(&db, &query("sell", Some(20000.0), Mode::Taxi), matrix).await;
        assert_eq!(plan.best.as_ref().unwrap().provider, "far-point");
        assert!(plan.net_saving_vs_nearest_amd.unwrap() > 0.0);
    }

    #[tokio::test]
    async fn buying_lowest_rate_wins_trip_added_amount_defaults_to_100() {
        let db = exchange_db();
        let plan = rank_exchange_with(&db, &query("buy", None, Mode::Walk), matrix).await;
        assert_eq!(plan.amount, 100.0);
        assert!(plan.amount_assumed);
        let best = plan.best.as_ref().unwrap();
        assert_ne!(best.provider, "closed-point");
        assert_ne!(best.open_now, Some(false));
        assert_eq!(best.net_amd, best.gross_amd + best.trip_cost_amd);
        let v = serde_json::to_value(&plan).unwrap();
        let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["currency", "action", "amount", "amount_assumed", "mode", "distance_source", "assumptions", "ranking", "best", "nearest", "net_saving_vs_nearest_amd"]);
        assert_eq!(v["amount"], serde_json::json!(100));
        assert_eq!(v["mode"], serde_json::json!("walk"));
    }
}
