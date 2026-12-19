use super::freetext::{search_free, top_tier, FreeQuery, DEFAULT_TIER};
use super::search::{search_type, SearchOpts};
use super::text::{brand_key, extract_brand};
use super::types::staple_for;
use crate::db::{Db, Product};
use serde::Serialize;
use std::cmp::Ordering;
use std::collections::HashMap;

pub use super::freetext::per_unit;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BrandGroup {
    pub key: Option<String>,
    pub named: bool,
    pub brand: String,
    pub products: usize,
    pub stores: Vec<String>,
    pub cheapest: Product,
    pub priciest: Product,
}

#[derive(Debug, Clone, Default)]
pub struct FindOpts {
    pub brand: Option<String>,
    pub max_price: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct FoundRows {
    pub rows: Vec<Product>,
    pub typed: bool,
}

fn by_per_unit(a: &Product, b: &Product) -> Ordering {
    per_unit(a).partial_cmp(&per_unit(b)).unwrap_or(Ordering::Equal)
}

pub fn find_rows(db: &Db, query: &str, names: &[String], opts: &FindOpts) -> FoundRows {
    let max_price = opts.max_price.filter(|m| *m != 0.0 && !m.is_nan());
    let brand = opts.brand.as_deref().filter(|b| !b.is_empty());
    let t = if max_price.is_some() { None } else { staple_for(query) };
    if let Some(t) = t {
        let typed = search_type(db, t, &brand.map(SearchOpts::brand).unwrap_or_default());
        if !typed.is_empty() {
            return FoundRows { rows: typed, typed: true };
        }
    }
    let mut all_names = vec![query.to_string()];
    all_names.extend(names.iter().cloned());
    let q = FreeQuery { names: all_names, brand: brand.map(str::to_string), stores: None, max_price: opts.max_price };
    let mut rows: Vec<Product> = top_tier(search_free(db, &q), DEFAULT_TIER).into_iter().map(|h| (*h.p).clone()).collect();
    rows.sort_by(by_per_unit);
    FoundRows { rows, typed: false }
}

struct Pending<'a> {
    key: Option<String>,
    named: bool,
    spellings: Vec<(String, usize)>,
    rows: Vec<&'a Product>,
}

pub fn group_by_brand(rows: &[Product]) -> Vec<BrandGroup> {
    let mut order: Vec<Pending> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for p in rows {
        let raw = extract_brand(&p.name);
        let key = brand_key(raw.as_deref());
        let id = key.clone().or_else(|| raw.as_ref().map(|r| r.to_lowercase())).unwrap_or_default();
        let slot = *index.entry(id).or_insert_with(|| {
            order.push(Pending { key, named: raw.is_some(), spellings: Vec::new(), rows: Vec::new() });
            order.len() - 1
        });
        let g = &mut order[slot];
        g.rows.push(p);
        if let Some(raw) = raw {
            match g.spellings.iter_mut().find(|(s, _)| *s == raw) {
                Some((_, n)) => *n += 1,
                None => g.spellings.push((raw, 1)),
            }
        }
    }
    let mut out: Vec<BrandGroup> = order
        .into_iter()
        .map(|mut g| {
            let mut sorted = g.rows.clone();
            sorted.sort_by(|a, b| by_per_unit(a, b));
            g.spellings.sort_by(|a, b| b.1.cmp(&a.1));
            let brand = g.spellings.into_iter().next().map(|s| s.0).unwrap_or_else(|| "(no brand)".to_string());
            let mut stores: Vec<String> = Vec::new();
            for r in &g.rows {
                if !stores.contains(&r.store) {
                    stores.push(r.store.clone());
                }
            }
            BrandGroup { key: g.key, named: g.named, brand, products: g.rows.len(), stores, cheapest: sorted[0].clone(), priciest: sorted[sorted.len() - 1].clone() }
        })
        .collect();
    out.sort_by(|a, b| by_per_unit(&a.cheapest, &b.cheapest));
    out
}

pub fn candidate_brands(groups: &[BrandGroup], n: usize) -> Vec<&BrandGroup> {
    let named: Vec<&BrandGroup> = groups.iter().filter(|g| g.named).collect();
    let pick: Vec<&BrandGroup> = named.iter().take(2).copied().collect();
    let mut broad: Vec<&BrandGroup> = named.iter().skip(pick.len()).copied().collect();
    broad.sort_by(|a, b| b.products.cmp(&a.products).then_with(|| b.stores.len().cmp(&a.stores.len())));
    pick.into_iter().chain(broad).take(n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matching::search::tests::{db_with, product};

    fn eggs_db() -> Db {
        let p = |store: &str, name: &str, price: f64| product(store, name, price, "2026-12-01T00:00:00Z");
        db_with(&[
            p("parma", "Հավկիթ «Ավանգարդ» 10 հատ", 900.0),
            p("sas", "Հավկիթ «Ավանգարդ» 10 հատ", 950.0),
            p("yerevancity", "Հավկիթ «Ավանգարդ» 10 հատ", 880.0),
            p("parma", "Հավկիթ «Արմավիր» 10 հատ", 800.0),
            p("sas", "Հավկիթ «Գյուղական» 10 հատ", 1100.0),
            p("yerevancity", "Հավկիթ 10 հատ", 1000.0),
        ])
    }

    fn egg_rows(db: &Db) -> Vec<Product> {
        let conn = db.conn();
        let mut st = conn.prepare("SELECT * FROM products WHERE name LIKE 'Հավկիթ%'").unwrap();
        st.query_map([], Product::from_row).unwrap().map(Result::unwrap).collect()
    }

    #[test]
    fn groups_a_plain_need_by_brand_cheapest_first() {
        let db = eggs_db();
        let found = find_rows(&db, "eggs", &[], &FindOpts::default());
        assert!(found.typed);
        let groups = group_by_brand(&found.rows);
        let named: Vec<&str> = groups.iter().filter(|g| g.named).map(|g| g.brand.as_str()).collect();
        assert_eq!(named, ["Արմավիր", "Ավանգարդ", "Գյուղական"]);
        let av = groups.iter().find(|g| g.brand == "Ավանգարդ").unwrap();
        assert_eq!(av.products, 3);
        let mut stores = av.stores.clone();
        stores.sort();
        assert_eq!(stores, ["parma", "sas", "yerevancity"]);
        assert_eq!(av.cheapest.store, "yerevancity");
        assert_eq!(groups.iter().find(|g| !g.named).unwrap().products, 1);
    }

    #[test]
    fn picks_2_cheapest_plus_widest_range_brands_as_candidates() {
        let db = eggs_db();
        let g = group_by_brand(&egg_rows(&db));
        let names: Vec<&str> = candidate_brands(&g, 3).iter().map(|x| x.brand.as_str()).collect();
        assert_eq!(names, ["Արմավիր", "Ավանգարդ", "Գյուղական"]);
        assert_eq!(candidate_brands(&g, 1).len(), 1);
    }

    #[test]
    fn unknown_product_finds_nothing() {
        let db = eggs_db();
        assert!(find_rows(&db, "unobtainium", &[], &FindOpts::default()).rows.is_empty());
    }
}
