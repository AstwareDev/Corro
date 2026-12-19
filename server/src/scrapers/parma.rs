use crate::db::{now, upsert_products, Db, Product};
use crate::http::get;
use crate::scrapers::branches::js;
use crate::units::{js_round, normalize, parse_fat, parse_size, unit_price, Size, Unit};
use anyhow::Result;
use regex::Regex;
use scraper::{Html, Selector};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::LazyLock;

const BASE: &str = "https://parma.am";
const PER_PAGE: usize = 60;
const STORE: &str = "parma";

static SITE_UNIT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*1\s*(լ|կգ)\s*/\s*([0-9]+)").unwrap());
static CATEGORY_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/hy/product/category\?slug=([a-z0-9-]+)").unwrap());
static CARD: LazyLock<Selector> = LazyLock::new(|| Selector::parse("div.product_item.product_item_block").unwrap());
static ITEM_NAME: LazyLock<Selector> = LazyLock::new(|| Selector::parse("a.item_name").unwrap());
static PRICE: LazyLock<Selector> = LazyLock::new(|| Selector::parse(".product_price[data-price]").unwrap());
static UNIT_TEXT: LazyLock<Selector> = LazyLock::new(|| Selector::parse(".unitCoefficientText").unwrap());
static BASE_URL: LazyLock<url::Url> = LazyLock::new(|| url::Url::parse(BASE).unwrap());

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SiteUnitPrice {
    pub unit: Unit,
    pub price: f64,
}

pub fn site_unit_price(text: &str) -> Option<SiteUnitPrice> {
    let n = normalize(text);
    let m = SITE_UNIT_RE.captures(&n)?;
    Some(SiteUnitPrice { unit: if &m[1] == "լ" { Unit::L } else { Unit::Kg }, price: js::parse_int(&m[2]) })
}

pub fn parse_page(html: &str, category: Option<&str>) -> Vec<Product> {
    let doc = Html::parse_document(html);
    let ts = now();
    let mut rows = Vec::new();
    for el in doc.select(&CARD) {
        let Some(a) = el.select(&ITEM_NAME).next() else { continue };
        let Some(price_attr) = el.select(&PRICE).next().and_then(|p| p.value().attr("data-price")).filter(|p| !p.is_empty()) else { continue };
        let name = normalize(&a.text().collect::<String>());
        let href = a.value().attr("href").unwrap_or("");
        let Ok(full) = BASE_URL.join(href) else { continue };
        let slug = full.query_pairs().find(|(k, _)| k == "slug").map(|(_, v)| v.into_owned()).unwrap_or_else(|| href.to_string());
        let price = js::parse_int(price_attr);
        if price.is_nan() {
            continue;
        }
        let mut size = parse_size(&name);
        let mut up = unit_price(price, size.map(|s| s.qty)).map(|v| v as f64);
        let unit_text: String = el.select(&UNIT_TEXT).next().map(|u| u.text().collect()).unwrap_or_default();
        if let Some(site) = site_unit_price(&unit_text) {
            let same_unit = size.is_none_or(|s| s.unit == site.unit);
            let disagrees = size.is_none() || (site.price - up.unwrap_or(0.0)).abs() > 0.15 * site.price;
            if same_unit && disagrees {
                size = Some(Size { qty: js_round((price / site.price) * 1e4) / 1e4, unit: site.unit });
                up = Some(site.price);
            }
        }
        rows.push(Product {
            store: STORE.into(),
            store_id: slug,
            name: name.clone(),
            category: category.map(str::to_string),
            price,
            qty: size.map(|s| s.qty),
            unit: size.map(|s| s.unit.as_str().to_string()),
            unit_price: up,
            fat: parse_fat(&name),
            url: Some(full.to_string()),
            scraped_at: ts.clone(),
        });
    }
    rows
}

pub fn category_slugs(html: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    CATEGORY_RE.captures_iter(html).map(|m| m[1].to_string()).filter(|s| seen.insert(s.clone())).collect()
}

pub async fn crawl_category(slug: &str, max_pages: usize) -> Vec<Product> {
    let mut rows = Vec::new();
    for page in 1..=max_pages {
        let got = match get(&format!("{BASE}/hy/product/category?slug={slug}&page={page}&per-page={PER_PAGE}")).await {
            Ok(html) => parse_page(&html, Some(slug)),
            Err(e) => {
                crate::ops::warn("scraper", format!("parma {slug} page {page}: {e}; keeping {} rows so far", rows.len()));
                break;
            }
        };
        let n = got.len();
        rows.extend(got);
        if n < PER_PAGE {
            break;
        }
    }
    rows
}

pub async fn run(db: &Db, args: Option<Vec<String>>) -> Result<Value> {
    let slugs = match args {
        Some(v) => v,
        None => category_slugs(&get(&format!("{BASE}/hy/product/category?slug=kath")).await?),
    };
    let mut total = 0usize;
    for slug in &slugs {
        let rows = crawl_category(slug, 40).await;
        upsert_products(db, &rows)?;
        total += rows.len();
        crate::ops::info("scraper", format!("parma {slug}: {}", rows.len()));
    }
    Ok(Value::from(total))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str, price: u32, unit: &str) -> String {
        format!(
            r#"<div class="product_item product_item_block"><a class="item_name" href="/hy/product/product?slug=x_{price}">{name}</a><span class="product_price" data-price="{price}">{price}</span><span class="unitCoefficientText">{unit}</span></div>"#
        )
    }

    #[test]
    fn parses_the_saved_milk_page_and_stores_it() {
        let html = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/p_milk.html")).unwrap();
        let rows = parse_page(&html, Some("kath"));
        assert_eq!(rows.len(), 60);
        assert!(rows.iter().all(|r| r.price > 0.0));
        assert!(rows.iter().filter(|r| r.unit_price.is_some_and(|u| u != 0.0)).count() > 40);
        let db = Db::memory();
        upsert_products(&db, &rows).unwrap();
        let c: i64 = db.conn().query_row("SELECT count(*) c FROM products", [], |r| r.get(0)).unwrap();
        assert_eq!(c as usize, rows.len());
    }

    #[test]
    fn trusts_the_shelf_price_per_litre_over_a_wrong_size_in_the_name() {
        let r = &parse_page(&card("Կաթ «Բոնիլատ» 0.5% 1լ", 310, "1 լ/689 ֏"), None)[0];
        assert_eq!(r.unit_price, Some(689.0));
        assert!((r.qty.unwrap() - 0.45).abs() < 0.005);
    }

    #[test]
    fn leaves_a_consistent_name_alone_and_ignores_per_piece_prices() {
        let a = &parse_page(&card("Կաթ «Բոնիլատ» 1լ", 540, "1 լ/540 ֏"), None)[0];
        assert_eq!((a.qty, a.unit_price), (Some(1.0), Some(540.0)));
        let b = &parse_page(&card("Հավկիթ «ԵԹՖ» 10հատ", 990, "1 հատ/99 ֏"), None)[0];
        assert_eq!((b.unit.as_deref(), b.qty, b.unit_price), (Some("pc"), Some(10.0), Some(99.0)));
    }

    #[test]
    fn finds_unique_category_slugs() {
        let html = r#"<a href="/hy/product/category?slug=kath">a</a><a href="/hy/product/category?slug=hats">b</a><a href="/hy/product/category?slug=kath">c</a>"#;
        assert_eq!(category_slugs(html), vec!["kath", "hats"]);
        assert_eq!(site_unit_price("1 կգ/1556 ֏"), Some(SiteUnitPrice { unit: Unit::Kg, price: 1556.0 }));
        assert_eq!(site_unit_price("1 հատ/40 ֏"), None);
    }
}
