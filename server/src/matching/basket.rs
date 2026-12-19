use super::freetext::{search_free, top_tier, FreeQuery};
use super::search::{is_loose, search_type, Row, SearchOpts};
use super::text::js_cmp;
use super::types::{resolve_type, serialize_js_number, serialize_js_number_opt, staple_for};
use crate::db::Db;
use crate::units::js_round;
use serde::Serialize;
use std::cmp::Ordering;

pub use super::search::best_per_store;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct BasketItem {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qty: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opts: Option<SearchOpts>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub names: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pick {
    pub store: String,
    pub product: Row,
    #[serde(serialize_with = "serialize_js_number")]
    pub packs: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub cost: f64,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "serialize_js_number_opt")]
    pub need: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemPlan {
    pub item: BasketItem,
    #[serde(rename = "type")]
    pub type_id: Option<String>,
    #[serde(serialize_with = "serialize_js_number")]
    pub need: f64,
    pub picks: Vec<Pick>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoreTotal {
    pub store: String,
    pub covers: usize,
    #[serde(serialize_with = "serialize_js_number")]
    pub total: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub trip: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub grand: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartialStore {
    pub store: String,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BestSingle {
    pub store: String,
    #[serde(serialize_with = "serialize_js_number")]
    pub total: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub trip: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub grand: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SplitItem {
    pub text: String,
    pub pick: Pick,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Split {
    #[serde(serialize_with = "serialize_js_number")]
    pub total: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub items_total: f64,
    #[serde(serialize_with = "serialize_js_number")]
    pub trip_cost: f64,
    pub stores: Vec<String>,
    pub by_item: Vec<SplitItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BasketPlan {
    pub items: Vec<ItemPlan>,
    pub unmatched: Vec<String>,
    pub stores: Vec<StoreTotal>,
    pub partial_stores: Vec<PartialStore>,
    pub best_single: Option<BestSingle>,
    pub split: Option<Split>,
    #[serde(serialize_with = "serialize_js_number_opt")]
    pub saving_vs_single: Option<f64>,
    pub as_of: Option<String>,
}

pub struct PackCost {
    pub packs: f64,
    pub cost: f64,
}

pub fn cost_for(r: &Row, need: f64) -> PackCost {
    let qty = r.qty.filter(|q| *q != 0.0 && !q.is_nan());
    match qty {
        Some(q) if !is_loose(r) => {
            let packs = 1f64.max((need / q - 1e-9).ceil());
            PackCost { packs, cost: packs * r.price }
        }
        _ => PackCost { packs: 0.0, cost: js_round(r.unit_price.unwrap_or(0.0) * need) },
    }
}

pub type TripCost<'a> = &'a dyn Fn(&[String]) -> f64;

#[derive(Clone, Copy)]
pub enum Trip<'a> {
    PerExtraStore(f64),
    Cost(TripCost<'a>),
}

impl Trip<'_> {
    pub fn of(&self, stores: &[String]) -> f64 {
        match self {
            Trip::PerExtraStore(amd) => amd * (stores.len() as f64 - 1.0).max(0.0),
            Trip::Cost(f) => f(stores),
        }
    }
}

fn num_cmp(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}

pub fn plan_basket(db: &Db, items: &[BasketItem], stores: Option<&[String]>, trip: Trip) -> BasketPlan {
    let mut plans: Vec<ItemPlan> = Vec::new();
    let mut unmatched: Vec<String> = Vec::new();

    for item in items {
        let need = item.qty.unwrap_or(1.0);
        let has_names = item.names.as_ref().is_some_and(|n| !n.is_empty());
        let t = staple_for(&item.text).or_else(|| if has_names { None } else { resolve_type(&item.text) });
        let mut by_store: Vec<Pick> = Vec::new();
        if let Some(t) = t {
            let mut opts = item.opts.clone().unwrap_or_default();
            if opts.stores.is_none() {
                opts.stores = stores.map(<[String]>::to_vec);
            }
            for r in search_type(db, t, &opts) {
                let pc = cost_for(&r, need);
                match by_store.iter_mut().find(|k| k.store == r.store) {
                    Some(cur) => {
                        if pc.cost < cur.cost {
                            *cur = Pick { store: r.store.clone(), product: r, packs: pc.packs, cost: pc.cost, need: Some(need) };
                        }
                    }
                    None => by_store.push(Pick { store: r.store.clone(), product: r, packs: pc.packs, cost: pc.cost, need: Some(need) }),
                }
            }
        }
        let free = by_store.is_empty();
        if free {
            let packs = 1f64.max(js_round(need));
            let mut names = vec![item.text.clone()];
            names.extend(item.names.iter().flatten().cloned());
            let q = FreeQuery { names, brand: item.opts.as_ref().and_then(|o| o.brand.clone()), stores: stores.map(<[String]>::to_vec), max_price: None };
            for hit in top_tier(search_free(db, &q), 0.01) {
                if !by_store.iter().any(|k| k.store == hit.p.store) {
                    by_store.push(Pick { store: hit.p.store.clone(), product: (*hit.p).clone(), packs, cost: packs * hit.p.price, need: None });
                }
            }
        }
        by_store.sort_by(|a, b| num_cmp(a.cost, b.cost));
        if by_store.is_empty() {
            unmatched.push(item.text.clone());
            continue;
        }
        plans.push(ItemPlan { item: item.clone(), type_id: if free { None } else { t.map(|t| t.id.to_string()) }, need, picks: by_store });
    }

    let mut all_stores: Vec<String> = Vec::new();
    for p in &plans {
        for k in &p.picks {
            if !all_stores.contains(&k.store) {
                all_stores.push(k.store.clone());
            }
        }
    }
    let mut store_totals: Vec<StoreTotal> = all_stores
        .iter()
        .map(|store| {
            let picks: Vec<Option<&Pick>> = plans.iter().map(|p| p.picks.iter().find(|k| &k.store == store)).collect();
            let total = picks.iter().fold(0.0, |s, k| s + k.map_or(0.0, |k| k.cost));
            let trip = trip.of(std::slice::from_ref(store));
            StoreTotal { store: store.clone(), covers: picks.iter().filter(|k| k.is_some()).count(), total, trip, grand: total + trip }
        })
        .filter(|s| s.covers == plans.len())
        .collect();
    store_totals.sort_by(|a, b| num_cmp(a.grand, b.grand).then_with(|| num_cmp(a.total, b.total)));

    let partial_stores: Vec<PartialStore> = all_stores
        .iter()
        .filter(|store| !store_totals.iter().any(|s| &s.store == *store))
        .map(|store| PartialStore {
            store: store.clone(),
            missing: plans.iter().filter(|p| !p.picks.iter().any(|k| &k.store == store)).map(|p| p.item.text.clone()).collect(),
        })
        .collect();

    let split = if plans.is_empty() { None } else { best_split(&plans, &all_stores, trip) };

    let as_of = plans.iter().flat_map(|p| p.picks.iter().map(|k| k.product.scraped_at.as_str())).min_by(|a, b| js_cmp(a, b)).map(str::to_string);
    let best_single = store_totals.first().map(|s| BestSingle { store: s.store.clone(), total: s.total, trip: s.trip, grand: s.grand });
    let saving_vs_single = match (&split, store_totals.first()) {
        (Some(sp), Some(s)) => Some(s.grand - sp.total),
        _ => None,
    };
    BasketPlan { items: plans, unmatched, stores: store_totals, partial_stores, best_single, split, saving_vs_single, as_of }
}

fn best_split(plans: &[ItemPlan], all_stores: &[String], trip: Trip) -> Option<Split> {
    let mut best: Option<Split> = None;
    let n = all_stores.len();
    if n >= 31 {
        return None;
    }
    for mask in 1u32..(1u32 << n) {
        let subset: Vec<&String> = all_stores.iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, s)| s).collect();
        let mut by_item: Vec<(&str, &Pick)> = Vec::with_capacity(plans.len());
        for p in plans {
            let Some(pick) = p.picks.iter().find(|k| subset.contains(&&k.store)) else { break };
            by_item.push((&p.item.text, pick));
        }
        if by_item.len() < plans.len() {
            continue;
        }
        let mut used: Vec<String> = Vec::new();
        for (_, pick) in &by_item {
            if !used.contains(&pick.store) {
                used.push(pick.store.clone());
            }
        }
        let items_total = by_item.iter().fold(0.0, |s, (_, k)| s + k.cost);
        let trips = trip.of(&used);
        let better = match &best {
            None => true,
            Some(b) => items_total + trips < b.total || (items_total + trips == b.total && used.len() < b.stores.len()),
        };
        if better {
            best = Some(Split {
                total: items_total + trips,
                items_total,
                trip_cost: trips,
                stores: used,
                by_item: by_item.into_iter().map(|(text, pick)| SplitItem { text: text.to_string(), pick: pick.clone() }).collect(),
            });
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matching::search::tests::{db_with, p};

    fn item(text: &str, qty: Option<f64>) -> BasketItem {
        BasketItem { text: text.into(), qty, ..Default::default() }
    }

    fn basket_db() -> Db {
        db_with(&[
            p("parma", "Կաթ «Բոնիլատ» 1լ", 600.0),
            p("sas", "Կաթ «Բոնիլատ» 1լ", 650.0),
            p("parma", "Ձեթ արևածաղկի «Благо» 1լ", 1100.0),
            p("sas", "Ձեթ արևածաղկի «Благо» 1լ", 970.0),
            p("sas", "Կարագ «X» 200գ", 1000.0),
        ])
    }

    #[test]
    fn whole_packs_for_packaged_goods_pro_rata_for_loose() {
        let mut pack = p("a", "Կաթ 1լ", 600.0);
        pack.unit_price = Some(600.0);
        let c = cost_for(&pack, 2.5);
        assert_eq!((c.packs, c.cost), (3.0, 1800.0));
        let mut loose = p("a", "Լոլիկ", 1630.0);
        loose.unit = Some("kg".into());
        loose.qty = Some(1.0);
        loose.unit_price = Some(1630.0);
        let c = cost_for(&loose, 0.5);
        assert_eq!((c.packs, c.cost), (0.0, 815.0));
    }

    #[test]
    fn compares_single_stores_with_a_split_basket() {
        let db = basket_db();
        let plan = plan_basket(&db, &[item("milk", Some(2.0)), item("oil", None), item("unobtainium", None)], None, Trip::PerExtraStore(0.0));
        assert_eq!(plan.unmatched, ["unobtainium"]);
        let totals: Vec<(&str, f64)> = plan.stores.iter().map(|s| (s.store.as_str(), s.total)).collect();
        assert_eq!(totals, [("sas", 1300.0 + 970.0), ("parma", 1200.0 + 1100.0)]);
        assert_eq!(plan.best_single, Some(BestSingle { store: "sas".into(), total: 2270.0, trip: 0.0, grand: 2270.0 }));
        let split = plan.split.unwrap();
        assert_eq!(split.total, 1200.0 + 970.0);
        assert_eq!(plan.saving_vs_single, Some(100.0));
        let mut stores = split.stores.clone();
        stores.sort();
        assert_eq!(stores, ["parma", "sas"]);
    }

    #[test]
    fn drops_the_split_when_the_extra_trip_costs_more_than_it_saves() {
        let db = basket_db();
        let items = [item("milk", Some(2.0)), item("oil", None)];
        let cheap = plan_basket(&db, &items, None, Trip::PerExtraStore(50.0));
        let split = cheap.split.unwrap();
        assert_eq!(split.stores.len(), 2);
        assert_eq!(split.total, 1200.0 + 970.0 + 50.0);
        assert_eq!(cheap.saving_vs_single, Some(50.0));
        let dear = plan_basket(&db, &items, None, Trip::PerExtraStore(150.0));
        assert_eq!(dear.split.unwrap().stores, ["sas"]);
        assert_eq!(dear.saving_vs_single, Some(0.0));
    }

    #[test]
    fn prices_eggs_per_piece() {
        let edb = db_with(&[p("parma", "Հավկիթ «ԵԹՖ» 10հատ", 990.0), p("sas", "Հավկիթ «ԵԹՖ» 10 հատ", 1090.0), p("sas", "Հավկիթ «Արաքս» 1 հատ", 95.0)]);
        let plan = plan_basket(&edb, &[item("eggs", Some(12.0))], None, Trip::PerExtraStore(0.0));
        let first = &plan.items[0].picks[0];
        assert_eq!((first.store.as_str(), first.packs, first.cost), ("sas", 12.0, 1140.0));
        assert_eq!(plan.items[0].picks.iter().find(|k| k.store == "parma").unwrap().cost, 1980.0);
    }

    #[test]
    fn only_counts_stores_that_stock_every_matched_item_as_complete() {
        let db = basket_db();
        let plan = plan_basket(&db, &[item("milk", None), item("butter", Some(0.2))], None, Trip::PerExtraStore(0.0));
        let stores: Vec<&str> = plan.stores.iter().map(|s| s.store.as_str()).collect();
        assert_eq!(stores, ["sas"]);
        assert_eq!(plan.partial_stores, [PartialStore { store: "parma".into(), missing: vec!["butter".into()] }]);
    }

    #[test]
    fn plan_serializes_with_typescript_keys() {
        let db = basket_db();
        let plan = plan_basket(&db, &[item("milk", Some(2.0))], None, Trip::PerExtraStore(0.0));
        let v = serde_json::to_value(&plan).unwrap();
        let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["items", "unmatched", "stores", "partialStores", "bestSingle", "split", "savingVsSingle", "asOf"]);
        assert_eq!(v["split"]["itemsTotal"], serde_json::json!(1200));
        assert_eq!(v["items"][0]["type"], serde_json::json!("milk"));
    }

    fn trip_db() -> Db {
        db_with(&[p("sas", "Կաթ «Բոնիլատ» 1լ", 700.0), p("parma", "Կաթ «Բոնիլատ» 1լ", 600.0), p("sas", "Ձեթ արևածաղկի «Благо» 1լ", 900.0), p("parma", "Ձեթ արևածաղկի «Благо» 1լ", 1100.0)])
    }

    #[test]
    fn charges_the_single_store_trip_too_so_a_far_cheap_store_does_not_win_for_free() {
        let db = trip_db();
        let cost = |set: &[String]| set.iter().fold(0.0, |s, x| s + if x == "parma" { 400.0 } else { 0.0 });
        let plan = plan_basket(&db, &[item("milk", None), item("oil", None)], None, Trip::Cost(&cost));
        assert_eq!(plan.best_single, Some(BestSingle { store: "sas".into(), total: 1600.0, trip: 0.0, grand: 1600.0 }));
        let parma = plan.stores.iter().find(|s| s.store == "parma").unwrap();
        assert_eq!((parma.total, parma.trip, parma.grand), (1700.0, 400.0, 2100.0));
        assert_eq!(plan.split.unwrap().stores, ["sas"]);
        assert_eq!(plan.saving_vs_single, Some(0.0));
    }

    #[test]
    fn splits_when_the_saving_beats_the_trip() {
        let db = trip_db();
        let cost = |set: &[String]| set.iter().fold(0.0, |s, x| s + if x == "parma" { 50.0 } else { 0.0 });
        let plan = plan_basket(&db, &[item("milk", None), item("oil", None)], None, Trip::Cost(&cost));
        let split = plan.split.unwrap();
        let mut stores = split.stores.clone();
        stores.sort();
        assert_eq!(stores, ["parma", "sas"]);
        assert_eq!(split.total, 1500.0 + 50.0);
        assert_eq!(plan.saving_vs_single, Some(1600.0 - 1550.0));
    }
}
