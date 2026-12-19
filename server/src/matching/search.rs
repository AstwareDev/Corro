use super::freetext::catalogue_products;
use super::text::{brand_key, extract_brand, js_cmp, token_matches, tokens};
use super::types::ProductType;
use crate::db::{Db, Product};
use crate::units::parse_size;
use serde::Serialize;
use std::cmp::Ordering;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

pub type Row = Product;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchOpts {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stores: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_qty: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_qty: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fat: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
}

impl SearchOpts {
    pub fn brand(brand: &str) -> SearchOpts {
        SearchOpts { brand: Some(brand.to_string()), ..Default::default() }
    }
}

static RAW_TOKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}\p{N}.\x{2024}]+").unwrap());

fn leads_with_stem(name: &str, t: &ProductType) -> bool {
    let want = if t.also.is_some() { 2 } else { 1 };
    RAW_TOKEN
        .find_iter(name)
        .map(|m| m.as_str().replace('\u{2024}', ".").to_lowercase())
        .filter_map(|tok| {
            let trimmed = tok.trim_matches('.');
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        })
        .take(want)
        .any(|x| t.stems.iter().any(|s| token_matches(&x, s, 2)))
}

pub fn is_of_type(name: &str, t: &ProductType) -> bool {
    if !leads_with_stem(name, t) {
        return false;
    }
    let toks = tokens(name, true);
    let lead = &toks[..toks.len().min(if t.also.is_some() { 2 } else { 1 })];
    if lead.is_empty() || !lead.iter().any(|x| t.stems.iter().any(|s| token_matches(x, s, 2))) {
        return false;
    }
    if let Some(also) = &t.also {
        if !also.iter().any(|a| toks.iter().any(|x| x.starts_with(a))) {
            return false;
        }
    }
    if let Some(exclude) = &t.exclude {
        if exclude.iter().any(|e| toks.iter().any(|x| x.starts_with(e))) {
            return false;
        }
    }
    true
}

fn num_cmp(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}

pub fn search_type(db: &Db, t: &ProductType, o: &SearchOpts) -> Vec<Row> {
    let min_qty = o.min_qty.or(t.min_qty).unwrap_or(0.0);
    let want_brand = o.brand.as_deref().filter(|b| !b.is_empty()).and_then(|b| brand_key(Some(b)));
    let stores = o.stores.as_ref().filter(|s| !s.is_empty());
    let unit = t.unit.as_str();
    let mut out: Vec<Row> = Vec::new();
    for p in catalogue_products(db).iter() {
        if p.unit.as_deref() != Some(unit) || p.unit_price.is_none() {
            continue;
        }
        if let Some(stores) = stores {
            if !stores.iter().any(|s| *s == p.store) {
                continue;
            }
        }
        if !is_of_type(&p.name, t) {
            continue;
        }
        if let Some(q) = p.qty {
            if q < min_qty || o.max_qty.is_some_and(|m| q > m) {
                continue;
            }
        }
        if let Some(f) = o.fat {
            if p.fat != Some(f) {
                continue;
            }
        }
        if let Some(wb) = &want_brand {
            if brand_key(extract_brand(&p.name).as_deref()).as_ref() != Some(wb) {
                continue;
            }
        }
        out.push(Product::clone(p));
    }
    out.sort_by(|a, b| num_cmp(a.unit_price.unwrap_or(0.0), b.unit_price.unwrap_or(0.0)).then_with(|| num_cmp(a.price, b.price)));
    let mut clean = drop_implausible(out);
    if let Some(limit) = o.limit.filter(|l| *l > 0) {
        clean.truncate(limit);
    }
    clean
}

fn small_pack(r: &Row) -> bool {
    match r.qty {
        None => true,
        Some(q) => q == 0.0 || q.is_nan() || q <= 50.0,
    }
}

pub fn drop_implausible(sorted: Vec<Row>) -> Vec<Row> {
    if sorted.len() < 5 {
        return sorted.into_iter().filter(small_pack).collect();
    }
    let median = sorted[sorted.len() / 2].unit_price.unwrap_or(0.0);
    sorted.into_iter().filter(|r| r.unit_price.unwrap_or(0.0) >= median * 0.25 && small_pack(r)).collect()
}

pub fn best_per_store(rows: &[Row]) -> Vec<Row> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for r in rows {
        if !seen.contains(&r.store.as_str()) {
            seen.push(&r.store);
            out.push(r.clone());
        }
    }
    out
}

const NOISE: [&str; 17] = ["յուղայնությունը", "յուղայնություն", "յուղայն", "յուղ", "հատ", "լ", "մլ", "գ", "գր", "կգ", "l", "ml", "g", "kg", "ց", "պարկ", "տոպրակ"];

fn descriptors(name: &str) -> Vec<String> {
    let mut d: Vec<String> = tokens(name, false).into_iter().filter(|t| !t.as_bytes()[0].is_ascii_digit() && !NOISE.contains(&t.as_str())).collect();
    d.sort_by(|a, b| js_cmp(a, b));
    d
}

pub fn js_to_fixed(x: f64, digits: usize) -> String {
    if !x.is_finite() {
        return x.to_string();
    }
    let exact = format!("{:.*}", 1100, x.abs());
    let (int_part, frac_part) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut kept: Vec<u8> = int_part.bytes().chain(frac_part.bytes().take(digits)).collect();
    let round_up = frac_part.as_bytes().get(digits).is_some_and(|d| *d >= b'5');
    if round_up {
        let mut i = kept.len();
        loop {
            if i == 0 {
                kept.insert(0, b'1');
                break;
            }
            i -= 1;
            if kept[i] == b'9' {
                kept[i] = b'0';
            } else {
                kept[i] += 1;
                break;
            }
        }
    }
    let int_len = kept.len() - digits;
    let mut s = String::from_utf8(kept[..int_len].to_vec()).unwrap();
    if digits > 0 {
        s.push('.');
        s.push_str(std::str::from_utf8(&kept[int_len..]).unwrap());
    }
    let is_zero = s.bytes().all(|b| b == b'0' || b == b'.');
    if x < 0.0 && !is_zero {
        s.insert(0, '-');
    }
    s
}

pub fn product_key(p: &Product) -> Option<String> {
    let bk = brand_key(extract_brand(&p.name).as_deref())?;
    let qty = p.qty.filter(|q| *q != 0.0 && !q.is_nan())?;
    let fat = p.fat.map(|f| f.to_string()).unwrap_or_else(|| "-".to_string());
    Some([bk, js_to_fixed(qty, 3), fat, descriptors(&p.name).join(" ")].join("|"))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SameProductGroup {
    pub key: String,
    pub items: Vec<Row>,
    pub cheapest: Row,
    pub priciest: Row,
    #[serde(serialize_with = "super::types::serialize_js_number")]
    pub saving: f64,
}

pub fn cross_store_groups(db: &Db, t: &ProductType, o: &SearchOpts) -> Vec<SameProductGroup> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<Row>> = HashMap::new();
    for r in search_type(db, t, o) {
        let Some(k) = product_key(&r) else { continue };
        match groups.get_mut(&k) {
            Some(g) => g.push(r),
            None => {
                order.push(k.clone());
                groups.insert(k, vec![r]);
            }
        }
    }
    let mut out = Vec::new();
    for key in order {
        let mut rows = groups.remove(&key).unwrap();
        rows.sort_by(|a, b| num_cmp(a.price, b.price));
        let mut items = best_per_store(&rows);
        if items.len() < 2 {
            continue;
        }
        items.sort_by(|a, b| num_cmp(a.price, b.price));
        let cheapest = items[0].clone();
        let priciest = items[items.len() - 1].clone();
        let saving = priciest.price - cheapest.price;
        out.push(SameProductGroup { key, items, cheapest, priciest, saving });
    }
    out.sort_by(|a, b| num_cmp(b.saving, a.saving));
    out
}

pub fn is_loose(r: &Product) -> bool {
    r.unit.is_some() && parse_size(&r.name).is_none()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::db::upsert_products;
    use crate::matching::types::type_by_id;
    use crate::units::{parse_fat, unit_price};
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

    static N: AtomicUsize = AtomicUsize::new(0);

    pub fn product(store: &str, name: &str, price: f64, scraped_at: &str) -> Product {
        let s = parse_size(name);
        let qty = s.map(|s| s.qty);
        Product {
            store: store.into(),
            store_id: (N.fetch_add(1, AtomicOrdering::SeqCst) + 1).to_string(),
            name: name.into(),
            category: Some("x".into()),
            price,
            qty,
            unit: s.map(|s| s.unit.as_str().to_string()),
            unit_price: unit_price(price, qty).map(|v| v as f64),
            fat: parse_fat(name),
            url: None,
            scraped_at: scraped_at.into(),
        }
    }

    pub fn p(store: &str, name: &str, price: f64) -> Product {
        product(store, name, price, "2026-11-11T00:00:00Z")
    }

    pub fn db_with(rows: &[Product]) -> Db {
        let db = Db::memory();
        upsert_products(&db, rows).unwrap();
        db
    }

    fn ty(id: &str) -> &'static ProductType {
        type_by_id(id).unwrap()
    }

    #[test]
    fn recognises_products_by_leading_type_word_and_rejects_look_alikes() {
        let milk = ty("milk");
        assert!(is_of_type("Կաթ «Մարիաննա» 3.2% 1լ", milk));
        assert!(!is_of_type("Կաթնաշոռ «Բոնիլատ» 350գ", milk));
        assert!(!is_of_type("Կաթ շոկոլադե «Dili» 200մլ", milk));
        assert!(is_of_type("Ձեթ արևածաղկի «Благо» 1լ", ty("sunflower_oil")));
        assert!(!is_of_type("Ձեթ ձիթապտղի «X» 1լ", ty("sunflower_oil")));
        assert!(is_of_type("Արևածաղկի ձեթ «Բլագո» 1լ", ty("sunflower_oil")));
        assert!(!is_of_type("Թյունոս «Տոպ Սան» արևածաղկի ձեթի մեջ 185գր", ty("sunflower_oil")));
        assert!(!is_of_type("Կարագ «X» 200գ", ty("milk")));
    }

    fn search_db() -> Db {
        db_with(&[
            p("parma", "Կաթ «Մարիաննա» 3.2% 1լ", 630.0),
            p("sas", "Կաթ «Մարիաննա» 1լ, յուղայնությունը` 3.2%", 700.0),
            p("yerevancity", "Կաթ «Marianna» 3.2% 1լ", 650.0),
            p("parma", "Կաթ «Մարիաննա» ուլտրապաստերիզացված 3.2% 1լ", 830.0),
            p("sas", "Կաթ ուլտրապաստերիզացված «Մարիաննա» 1լ, յուղայնությունը` 3.2%", 920.0),
            p("parma", "Կաթ «Բոնիլատ» 3.2% 200մլ", 130.0),
            p("parma", "Կաթնաշոռ «Բոնիլատ» 350գ", 900.0),
            p("parma", "Կաթ «Բոնիլատ» 3.2% 900մլ", 580.0),
        ])
    }

    #[test]
    fn ranks_by_unit_price_and_skips_tiny_packs_and_look_alikes() {
        let db = search_db();
        let rows = search_type(&db, ty("milk"), &SearchOpts::default());
        assert_eq!(rows[0].unit_price, Some(630.0));
        assert_eq!(rows[1].unit_price, Some(644.0));
        assert!(rows.iter().all(|r| r.qty.unwrap() >= 0.45));
        assert!(!rows.iter().any(|r| r.name.starts_with("Կաթնաշոռ")));
    }

    #[test]
    fn filters_by_brand_in_any_script() {
        let db = search_db();
        assert_eq!(search_type(&db, ty("milk"), &SearchOpts::brand("Marianna")).len(), 5);
    }

    #[test]
    fn finds_the_same_product_across_stores_keeping_uht_apart_from_plain() {
        let db = search_db();
        let groups = cross_store_groups(&db, ty("milk"), &SearchOpts::default());
        let plain = groups.iter().find(|g| !g.cheapest.name.contains("ուլտրա")).unwrap();
        let mut stores: Vec<&str> = plain.items.iter().map(|i| i.store.as_str()).collect();
        stores.sort();
        assert_eq!(stores, ["parma", "sas", "yerevancity"]);
        assert_eq!(plain.cheapest.price, 630.0);
        assert_eq!(plain.saving, 70.0);
        let uht = groups.iter().find(|g| g.cheapest.name.contains("ուլտրա")).unwrap();
        let mut stores: Vec<&str> = uht.items.iter().map(|i| i.store.as_str()).collect();
        stores.sort();
        assert_eq!(stores, ["parma", "sas"]);
        assert_eq!(uht.saving, 90.0);
        assert!(product_key(&p("a", "Հաց", 100.0)).is_none());
    }

    #[test]
    fn drops_data_entry_outliers() {
        let mk = |up: f64, qty: f64| -> Row {
            let mut r = p("s", "Աղ «X» 500գ", up * qty);
            r.unit_price = Some(up);
            r.qty = Some(qty);
            r.unit = Some("kg".into());
            r
        };
        let sorted = vec![mk(2.0, 450.0), mk(300.0, 0.5), mk(320.0, 0.5), mk(340.0, 0.5), mk(360.0, 0.5), mk(400.0, 0.5)];
        let kept = drop_implausible(sorted);
        assert!(!kept.iter().any(|r| r.unit_price == Some(2.0)));
        assert_eq!(kept.len(), 5);
    }

    #[test]
    fn to_fixed_rounds_half_up_like_javascript() {
        assert_eq!(js_to_fixed(0.0625, 3), "0.063");
        assert_eq!(js_to_fixed(1.0, 3), "1.000");
        assert_eq!(js_to_fixed(0.45, 3), "0.450");
        assert_eq!(js_to_fixed(1.005, 2), "1.00");
    }
}
