use crate::db::{Branch, Db};
use crate::geo::{distance_matrix, haversine_km, LatLon, Matrix};
use crate::matching::types::serialize_js_number;
use crate::units::js_round;
use serde::Serialize;
use std::collections::HashMap;
use std::future::Future;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Auto,
    Walk,
    Bus,
    Taxi,
    Car,
}

impl Mode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Mode::Auto => "auto",
            Mode::Walk => "walk",
            Mode::Bus => "bus",
            Mode::Taxi => "taxi",
            Mode::Car => "car",
        }
    }

    pub fn parse(s: &str) -> Mode {
        match s {
            "walk" => Mode::Walk,
            "bus" => Mode::Bus,
            "taxi" => Mode::Taxi,
            "car" => Mode::Car,
            _ => Mode::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Assumptions {
    pub bus_fare_amd: f64,
    pub taxi_min_amd: f64,
    pub taxi_included_km: f64,
    pub taxi_included_min: f64,
    pub taxi_per_km_amd: f64,
    pub taxi_per_min_amd: f64,
    pub taxi_round_amd: f64,
    pub taxi_typical: f64,
    pub car_fuel_per_km_amd: f64,
    pub walk_max_leg_km: f64,
}

fn env_number(key: &str, default: f64) -> f64 {
    std::env::var(key)
        .ok()
        .filter(|v| !v.is_empty())
        .and_then(|v| {
            let t = v.trim();
            if t.is_empty() {
                Some(0.0)
            } else {
                t.parse::<f64>().ok()
            }
        })
        .filter(|n| n.is_finite())
        .unwrap_or(default)
}

pub static ASSUMPTIONS: LazyLock<Assumptions> = LazyLock::new(|| Assumptions {
    bus_fare_amd: env_number("BUS_FARE_AMD", 150.0),
    taxi_min_amd: env_number("TAXI_MIN_AMD", 300.0),
    taxi_included_km: env_number("TAXI_INCLUDED_KM", 1.0),
    taxi_included_min: env_number("TAXI_INCLUDED_MIN", 2.5),
    taxi_per_km_amd: env_number("TAXI_PER_KM_AMD", 60.0),
    taxi_per_min_amd: env_number("TAXI_PER_MIN_AMD", 15.0),
    taxi_round_amd: env_number("TAXI_ROUND_AMD", 100.0),
    taxi_typical: env_number("TAXI_TYPICAL", 1.3),
    car_fuel_per_km_amd: env_number("CAR_FUEL_PER_KM_AMD", 40.0),
    walk_max_leg_km: 1.0,
});

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VisitBranch {
    pub name: String,
    pub address: Option<String>,
    pub hours: Option<String>,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Visit {
    pub store: String,
    pub branch: VisitBranch,
    pub km: f64,
    pub minutes: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LegHow {
    Walk,
    Bus,
    Taxi,
    Car,
}

impl LegHow {
    pub fn as_str(&self) -> &'static str {
        match self {
            LegHow::Walk => "walk",
            LegHow::Bus => "bus",
            LegHow::Taxi => "taxi",
            LegHow::Car => "car",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Leg {
    pub from: String,
    pub to: String,
    #[serde(serialize_with = "serialize_js_number")]
    pub km: f64,
    pub how: LegHow,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TripDetail {
    pub stores: Vec<String>,
    pub order: Vec<String>,
    #[serde(serialize_with = "serialize_js_number")]
    pub km: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub minutes: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub cost: f64,
    pub legs: Vec<Leg>,
}

#[derive(Debug, Clone)]
pub struct TripPlanner {
    pub mode: Mode,
    pub source: &'static str,
    pub visits: Vec<Visit>,
    pub assumptions: String,
    matrix: Matrix,
    index: HashMap<String, usize>,
}

fn permutations(xs: &[usize]) -> Vec<Vec<usize>> {
    if xs.len() <= 1 {
        return vec![xs.to_vec()];
    }
    let mut out = Vec::new();
    for i in 0..xs.len() {
        let rest: Vec<usize> = xs[..i].iter().chain(&xs[i + 1..]).copied().collect();
        for mut tail in permutations(&rest) {
            tail.insert(0, xs[i]);
            out.push(tail);
        }
    }
    out
}

pub fn taxi_fare(km: f64, car_minutes: f64) -> f64 {
    let a = &*ASSUMPTIONS;
    let raw = (a.taxi_min_amd + a.taxi_per_km_amd * (km - a.taxi_included_km).max(0.0) + a.taxi_per_min_amd * (car_minutes - a.taxi_included_min).max(0.0)) * a.taxi_typical;
    (raw / a.taxi_round_amd - 1e-9).ceil() * a.taxi_round_amd
}

struct LegCost {
    cost: f64,
    how: LegHow,
    km: f64,
}

impl LegCost {
    fn minutes(&self, car_minutes: f64) -> f64 {
        match self.how {
            LegHow::Walk => (self.km / 5.0) * 60.0,
            LegHow::Bus => car_minutes * 1.7 + 7.0,
            LegHow::Taxi => car_minutes + 4.0,
            LegHow::Car => car_minutes + 2.0,
        }
    }
}

fn leg_cost(mode: Mode, km: f64, car_min: f64) -> LegCost {
    let a = &*ASSUMPTIONS;
    let walk = LegCost { cost: 0.0, how: LegHow::Walk, km };
    let bus = LegCost { cost: a.bus_fare_amd, how: LegHow::Bus, km };
    match mode {
        Mode::Walk => walk,
        Mode::Bus => bus,
        Mode::Taxi => LegCost { cost: taxi_fare(km, car_min), how: LegHow::Taxi, km },
        Mode::Car => LegCost { cost: js_round(a.car_fuel_per_km_amd * km), how: LegHow::Car, km },
        Mode::Auto => {
            if km <= a.walk_max_leg_km {
                walk
            } else {
                bus
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundTrip {
    pub cost: f64,
    pub minutes: f64,
}

pub fn round_trip(mode: Mode, km_out: f64, km_back: f64, min_out: f64, min_back: f64) -> RoundTrip {
    let a = leg_cost(mode, km_out, min_out);
    let b = leg_cost(mode, km_back, min_back);
    RoundTrip { cost: a.cost + b.cost, minutes: js_round(a.minutes(min_out) + b.minutes(min_back)) }
}

pub fn describe_assumptions(mode: Mode) -> String {
    let a = &*ASSUMPTIONS;
    let by = match mode {
        Mode::Auto => format!("walk legs up to {} km (free), otherwise bus {} AMD per leg", a.walk_max_leg_km, a.bus_fare_amd),
        Mode::Walk => "on foot (free)".to_string(),
        Mode::Bus => format!("bus {} AMD per leg", a.bus_fare_amd),
        Mode::Taxi => format!(
            "typical Yandex Go Start ride per leg (published rates: min {}, then {} AMD/km + {} AMD/min, times about {} for usual demand, rounded up to {}; real price varies)",
            a.taxi_min_amd, a.taxi_per_km_amd, a.taxi_per_min_amd, a.taxi_typical, a.taxi_round_amd
        ),
        Mode::Car => format!("own car, fuel {} AMD/km", a.car_fuel_per_km_amd),
    };
    format!("Estimate: {by}; round trip from the given location; nearest branch of each store; time not valued.")
}

fn nearest_supermarket(db: &Db, origin: LatLon, store: &str) -> Option<Branch> {
    let conn = db.conn();
    let mut st = conn.prepare_cached("SELECT * FROM branches WHERE store=? AND kind='supermarket'").ok()?;
    let rows: Vec<Branch> = st.query_map([store], Branch::from_row).ok()?.filter_map(Result::ok).collect();
    rows.into_iter().reduce(|a, b| {
        if haversine_km(origin, LatLon { lat: a.lat, lon: a.lon }) <= haversine_km(origin, LatLon { lat: b.lat, lon: b.lon }) {
            a
        } else {
            b
        }
    })
}

pub async fn plan_trips_with<F, Fut>(db: &Db, origin: LatLon, stores: &[String], mode: Mode, matrix_fn: F) -> TripPlanner
where
    F: FnOnce(Vec<LatLon>) -> Fut,
    Fut: Future<Output = Matrix>,
{
    let mut chosen: Vec<(String, Branch)> = Vec::new();
    for store in stores {
        if let Some(b) = nearest_supermarket(db, origin, store) {
            chosen.push((store.clone(), b));
        }
    }
    let mut points = vec![origin];
    points.extend(chosen.iter().map(|(_, b)| LatLon { lat: b.lat, lon: b.lon }));
    let matrix = matrix_fn(points).await;
    let index: HashMap<String, usize> = chosen.iter().enumerate().map(|(i, (s, _))| (s.clone(), i + 1)).collect();
    let visits = chosen
        .into_iter()
        .enumerate()
        .map(|(i, (store, b))| Visit {
            store,
            branch: VisitBranch { name: b.name, address: b.address, hours: b.hours, lat: b.lat, lon: b.lon },
            km: matrix.km[0][i + 1],
            minutes: matrix.min[0][i + 1],
        })
        .collect();
    TripPlanner { mode, source: matrix.source, visits, assumptions: describe_assumptions(mode), matrix, index }
}

pub async fn plan_trips(db: &Db, origin: LatLon, stores: &[String], mode: Mode) -> TripPlanner {
    plan_trips_with(db, origin, stores, mode, |pts| async move { distance_matrix(&pts).await }).await
}

impl TripPlanner {
    pub fn detail(&self, set: &[String]) -> TripDetail {
        let m = &self.matrix;
        let known: Vec<String> = set.iter().filter(|s| self.index.contains_key(*s)).cloned().collect();
        let known_idx: Vec<usize> = (0..known.len()).collect();
        let route = |order: &[usize]| -> Vec<usize> {
            let mut pts = vec![0];
            pts.extend(order.iter().map(|&k| self.index[&known[k]]));
            pts.push(0);
            pts
        };
        let mut best: Option<(Vec<usize>, f64)> = None;
        for order in permutations(&known_idx) {
            let pts = route(&order);
            let km: f64 = pts.windows(2).fold(0.0, |s, w| s + m.km[w[0]][w[1]]);
            if best.as_ref().map_or(true, |(_, b)| km < *b) {
                best = Some((order, km));
            }
        }
        let order_idx = best.as_ref().map(|(o, _)| o.clone()).unwrap_or_default();
        let order: Vec<String> = order_idx.iter().map(|&k| known[k].clone()).collect();
        let pts = route(&order_idx);
        let mut names = vec!["home".to_string()];
        names.extend(order.iter().cloned());
        names.push("home".to_string());
        let mut legs = Vec::new();
        let mut cost = 0.0;
        let mut minutes = 0.0;
        if !order.is_empty() {
            for i in 0..pts.len() - 1 {
                let km = m.km[pts[i]][pts[i + 1]];
                let car_min = m.min[pts[i]][pts[i + 1]];
                let lc = leg_cost(self.mode, km, car_min);
                cost += lc.cost;
                minutes += lc.minutes(car_min);
                legs.push(Leg { from: names[i].clone(), to: names[i + 1].clone(), km: js_round(km * 10.0) / 10.0, how: lc.how });
            }
        }
        let total_km = best.map_or(0.0, |(_, km)| km);
        TripDetail { stores: known, order, km: js_round(total_km * 10.0) / 10.0, minutes: js_round(minutes), cost, legs }
    }

    pub fn cost(&self, set: &[String]) -> f64 {
        self.detail(set).cost
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::upsert_branches;

    const TS: &str = "2026-11-11T00:00:00Z";

    fn br(store: &str, id: &str, lat: f64, lon: f64, kind: &str) -> Branch {
        Branch { store: store.into(), branch_id: id.into(), name: id.into(), address: Some(id.into()), lat, lon, hours: Some("24/7".into()), phone: None, kind: kind.into(), scraped_at: TS.into() }
    }

    const HOME: LatLon = LatLon { lat: 40.18, lon: 44.5 };

    fn trip_db() -> Db {
        let db = Db::memory();
        upsert_branches(&db, &[br("sas", "near", 40.185, 44.5, "supermarket"), br("sas", "far", 40.3, 44.7, "supermarket"), br("parma", "p1", 40.1, 44.4, "supermarket"), br("yerevancity", "bakery-only", 40.18, 44.5, "bakery")]).unwrap();
        db
    }

    async fn matrix(pts: Vec<LatLon>) -> Matrix {
        let n = pts.len();
        let km: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| if i == j { 0.0 } else if i == 0 || j == 0 { if i + j == 1 { 1.0 } else { 3.0 } } else { 2.5 }).collect()).collect();
        let min = km.iter().map(|r| r.iter().map(|d| d * 3.0).collect()).collect();
        Matrix { km, min, source: "osrm" }
    }

    fn stores(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[tokio::test]
    async fn picks_the_nearest_branch_per_store_and_ignores_bakeries() {
        let db = trip_db();
        let p = plan_trips_with(&db, HOME, &stores(&["sas", "parma", "yerevancity"]), Mode::Auto, matrix).await;
        let v: Vec<(&str, &str)> = p.visits.iter().map(|v| (v.store.as_str(), v.branch.name.as_str())).collect();
        assert_eq!(v, [("sas", "near"), ("parma", "p1")]);
    }

    #[tokio::test]
    async fn auto_walks_a_1_km_leg_for_free_rides_the_bus_for_longer_ones() {
        let db = trip_db();
        let p = plan_trips_with(&db, HOME, &stores(&["sas", "parma"]), Mode::Auto, matrix).await;
        let one = p.detail(&stores(&["sas"]));
        assert_eq!(one.cost, 0.0);
        assert_eq!(one.km, 2.0);
        assert_eq!(p.detail(&stores(&["parma"])).cost, 300.0);
    }

    #[tokio::test]
    async fn tour_visits_stores_in_the_cheapest_order_and_costs_every_leg() {
        let db = trip_db();
        let p = plan_trips_with(&db, HOME, &stores(&["sas", "parma"]), Mode::Taxi, matrix).await;
        let d = p.detail(&stores(&["sas", "parma"]));
        assert_eq!(d.order.len(), 2);
        assert_eq!(d.km, 1.0 + 2.5 + 3.0);
        assert_eq!(d.legs.len(), 3);
        assert_eq!(d.cost, 400.0 + 700.0 + 700.0);
        assert!(p.assumptions.contains("Yandex Go Start"));
        let v = serde_json::to_value(&d).unwrap();
        assert_eq!(v["cost"], serde_json::json!(1800));
        assert_eq!(v["legs"][0]["how"], serde_json::json!("taxi"));
    }

    #[tokio::test]
    async fn falls_back_to_an_estimate_when_routing_is_down() {
        let db = trip_db();
        let down = |pts: Vec<LatLon>| async move {
            let n = pts.len();
            Matrix { km: vec![vec![1.0; n]; n], min: vec![vec![3.0; n]; n], source: "estimate" }
        };
        assert_eq!(plan_trips_with(&db, HOME, &stores(&["sas"]), Mode::Bus, down).await.source, "estimate");
    }

    #[test]
    fn the_minimum_covers_the_first_km_and_a_typical_ride_costs_1_3x() {
        assert_eq!(taxi_fare(1.0, 2.5), 400.0);
        assert_eq!(taxi_fare(2.0, 6.0), 600.0);
    }

    #[test]
    fn km_and_minutes_beyond_the_minimum_add_up_then_round_up_to_100() {
        assert_eq!(taxi_fare(5.0, 12.0), 900.0);
        assert_eq!(taxi_fare(8.0, 20.0), 1300.0);
        assert_eq!(taxi_fare(10.0, 25.0), 1600.0);
    }

    #[test]
    fn assumptions_text_prints_numbers_like_javascript() {
        assert_eq!(describe_assumptions(Mode::Auto), "Estimate: walk legs up to 1 km (free), otherwise bus 150 AMD per leg; round trip from the given location; nearest branch of each store; time not valued.");
    }
}
