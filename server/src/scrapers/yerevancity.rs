use crate::db::{now, upsert_products, Db, Product};
use crate::http::post_json;
use crate::units::{js_round, normalize, parse_fat, parse_size, unit_price, Unit};
use anyhow::{anyhow, Result};
use serde::Deserialize;
use serde_json::{json, Value};

const API: &str = "https://apishopv2.yerevan-city.am/api/";
const SITE: &str = "https://yerevan-city.am";
const STORE: &str = "yerevancity";
const PAGE_SIZE: u32 = 500;
const ADULT_TOP_LEVEL: [i64; 2] = [4, 1563];

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiProduct {
    pub id: i64,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub price: Option<f64>,
    #[serde(default)]
    pub discounted_price: Option<f64>,
    #[serde(default)]
    pub is_kilogram: Option<bool>,
    #[serde(default)]
    pub is_adult: Option<bool>,
    #[serde(default)]
    pub weight: Option<f64>,
    #[serde(default)]
    pub weight_measure: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TopCategory {
    pub id: i64,
    pub name: String,
}

pub fn to_product(p: &ApiProduct, category: Option<&str>, ts: &str) -> Option<Product> {
    if p.is_adult == Some(true) {
        return None;
    }
    let name = normalize(p.name.as_deref().unwrap_or(""));
    let raw = match p.discounted_price {
        Some(d) if d > 0.0 => d,
        _ => p.price.unwrap_or(f64::NAN),
    };
    let price = js_round(raw);
    let positive = price > 0.0;
    if name.is_empty() || !positive {
        return None;
    }
    let (qty, unit) = if p.is_kilogram == Some(true) {
        (Some(1.0), Some(Unit::Kg))
    } else if let Some(size) = parse_size(&name) {
        (Some(size.qty), Some(size.unit))
    } else {
        match (p.weight, p.weight_measure.as_deref()) {
            (Some(w), Some(m @ ("G" | "ML"))) if w > 0.0 => (Some(w / 1000.0), Some(if m == "G" { Unit::Kg } else { Unit::L })),
            _ => (None, None),
        }
    };
    Some(Product {
        store: STORE.into(),
        store_id: p.id.to_string(),
        name: name.clone(),
        category: category.map(str::to_string),
        price,
        qty,
        unit: unit.map(|u| u.as_str().to_string()),
        unit_price: unit_price(price, qty).map(|v| v as f64),
        fat: parse_fat(&name),
        url: Some(format!("{SITE}/shop/product-details/{}", p.id)),
        scraped_at: ts.to_string(),
    })
}

fn list_body(category_id: i64, page: u32) -> Value {
    json!({
        "categoryId": category_id, "parentId": category_id, "page": page, "count": PAGE_SIZE,
        "priceFrom": null, "priceTo": null, "countries": [], "tags": [], "categories": [], "brands": [],
        "search": null, "isDiscounted": false, "sortBy": 0,
    })
}

pub async fn top_categories() -> Result<Vec<TopCategory>> {
    let r = post_json(&format!("{API}Category/GetParentCategories"), &json!({})).await?;
    let cats = r.pointer("/data/categories").cloned().ok_or_else(|| anyhow!("Cannot read properties of undefined (reading 'categories')"))?;
    let cats: Vec<TopCategory> = serde_json::from_value(cats)?;
    Ok(cats.into_iter().filter(|c| !ADULT_TOP_LEVEL.contains(&c.id)).collect())
}

pub async fn crawl_category(id: i64, label: &str) -> Result<Vec<Product>> {
    let mut rows = Vec::new();
    let mut page = 1u32;
    loop {
        let r = post_json(&format!("{API}Product/GetByLastCategory"), &list_body(id, page)).await?;
        let list = r.pointer("/data/list").and_then(Value::as_array).ok_or_else(|| anyhow!("r.data.list is not iterable"))?;
        let ts = now();
        for item in list {
            let p: ApiProduct = serde_json::from_value(item.clone())?;
            if let Some(row) = to_product(&p, Some(label), &ts) {
                rows.push(row);
            }
        }
        let page_count = r.pointer("/data/pageCount").and_then(Value::as_f64);
        if page_count.is_none_or(|n| f64::from(page) >= n) {
            break;
        }
        page += 1;
    }
    Ok(rows)
}

pub async fn run(db: &Db, args: Option<Vec<String>>) -> Result<Value> {
    let all = top_categories().await?;
    let cats: Vec<TopCategory> = match &args {
        Some(only) => all.into_iter().filter(|c| only.contains(&c.id.to_string())).collect(),
        None => all,
    };
    let mut total = 0usize;
    for c in &cats {
        let rows = crawl_category(c.id, &c.id.to_string()).await?;
        upsert_products(db, &rows)?;
        total += rows.len();
        crate::ops::info("scraper", format!("yerevancity {} ({}): {}", c.id, c.name, rows.len()));
    }
    Ok(Value::from(total))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TS: &str = "2026-11-11T00:00:00Z";

    fn product(v: Value) -> ApiProduct {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn by_weight_items_price_is_per_kg() {
        let r = to_product(&product(json!({ "id": 68992, "name": "Պանիր ալպ սվիսս «Մարգոտ Ֆրոմաժ» ալպ.խոտաբույս.կգ", "price": 28990, "discountedPrice": 0, "isKilogram": true })), Some("22"), TS).unwrap();
        assert_eq!((r.price, r.qty, r.unit.as_deref(), r.unit_price, r.store.as_str(), r.store_id.as_str()), (28990.0, Some(1.0), Some("kg"), Some(28990.0), "yerevancity", "68992"));
    }

    #[test]
    fn discount_uses_discounted_price_rounded() {
        let r = to_product(&product(json!({ "id": 1, "name": "Պանիր կապույտ բորբոսով «Գրին Պրոդ» կգ", "price": 11900, "discountedPrice": 4900.42, "isKilogram": true })), Some("22"), TS).unwrap();
        assert_eq!(r.price, 4900.0);
        assert_eq!(r.unit_price, Some(4900.0));
    }

    #[test]
    fn packs_size_from_name() {
        let r = to_product(&product(json!({ "id": 2, "name": "Պանիր ֆետա «Կոլիոս» 400գր", "price": 5990, "weight": 400, "weightMeasure": "G" })), Some("22"), TS).unwrap();
        assert_eq!(r.qty, Some(0.4));
        assert_eq!(r.unit_price, Some(14975.0));
    }

    #[test]
    fn falls_back_to_weight_when_the_name_has_no_size() {
        let r = to_product(&product(json!({ "id": 3, "name": "Աղ սովորական", "price": 300, "weight": 500, "weightMeasure": "G" })), Some("26"), TS).unwrap();
        assert_eq!((r.qty, r.unit.as_deref(), r.unit_price), (Some(0.5), Some("kg"), Some(600.0)));
    }

    #[test]
    fn no_size_anywhere_no_unit_price() {
        let r = to_product(&product(json!({ "id": 4, "name": "Կաթ", "price": 500, "weight": 1000, "weightMeasure": "NO" })), Some("22"), TS).unwrap();
        assert_eq!(r.unit_price, None);
    }

    #[test]
    fn skips_adult_and_priceless_items() {
        assert!(to_product(&product(json!({ "id": 5, "name": "Գինի", "price": 3000, "isAdult": true })), Some("4"), TS).is_none());
        assert!(to_product(&product(json!({ "id": 6, "name": "X", "price": 0 })), Some("4"), TS).is_none());
    }
}
