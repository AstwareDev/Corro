use crate::db::{now, upsert_products, Db, Product};
use crate::http::get;
use crate::scrapers::branches::js;
use crate::units::{normalize, parse_fat, parse_size, unit_price, Size};
use anyhow::Result;
use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use serde_json::Value;
use std::collections::{HashSet, VecDeque};
use std::sync::LazyLock;

const BASE: &str = "https://www.sas.am";
const PAGE: usize = 24;
const STORE: &str = "sas";
const SKIP: [&str; 3] = ["favorite", "new_products", "sas_product"];

static BASIS_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*/\s*([^\n\r\x{2028}\x{2029}]+)$").unwrap());
static ID_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/catalog/[^/]+/([0-9]+)/?").unwrap());
static CATEGORY_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"href="(?:https://www\.sas\.am)?/catalog/([a-z0-9_]+)/""#).unwrap());
static NON_DIGIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^0-9]").unwrap());
static CARD: LazyLock<Selector> = LazyLock::new(|| Selector::parse("div.product.js-product").unwrap());
static COVER_LINK: LazyLock<Selector> = LazyLock::new(|| Selector::parse("a.product__cover-link").unwrap());
static IMAGE: LazyLock<Selector> = LazyLock::new(|| Selector::parse("img.product__image").unwrap());
static NAME: LazyLock<Selector> = LazyLock::new(|| Selector::parse(".product__name").unwrap());
static PRICE_NEW: LazyLock<Selector> = LazyLock::new(|| Selector::parse(".price__new").unwrap());
static PRICE_TEXT: LazyLock<Selector> = LazyLock::new(|| Selector::parse(".price__text").unwrap());
static PRICE_CURRENCY: LazyLock<Selector> = LazyLock::new(|| Selector::parse(".price__currency").unwrap());
static KG_PRICE: LazyLock<Selector> = LazyLock::new(|| Selector::parse(".card__kg-price").unwrap());
static BASE_URL: LazyLock<url::Url> = LazyLock::new(|| url::Url::parse(BASE).unwrap());

fn digits(s: &str) -> f64 {
    js::parse_int(&NON_DIGIT.replace_all(s, ""))
}

fn parse_basis(text: &str) -> Option<Size> {
    let m = BASIS_RE.captures(text)?;
    parse_size(&m[1])
}

fn first_text(el: &ElementRef, sel: &Selector) -> String {
    el.select(sel).next().map(|e| e.text().collect()).unwrap_or_default()
}

fn last_child_text(el: Option<ElementRef>, sel: &Selector) -> String {
    el.and_then(|p| p.children().filter_map(ElementRef::wrap).filter(|c| sel.matches(c)).last()).map(|c| c.text().collect()).unwrap_or_default()
}

pub fn parse_page(html: &str, category: Option<&str>) -> Vec<Product> {
    let doc = Html::parse_document(html);
    let ts = now();
    let mut rows = Vec::new();
    for card in doc.select(&CARD) {
        let href = card.select(&COVER_LINK).next().and_then(|a| a.value().attr("href")).unwrap_or("");
        let id = ID_RE.captures(href).map(|c| c[1].to_string());
        let raw_name = match card.select(&IMAGE).next().and_then(|i| i.value().attr("alt")) {
            Some(alt) => alt.to_string(),
            None => first_text(&card, &NAME),
        };
        let name = normalize(&raw_name);
        let price_new = card.select(&PRICE_NEW).next();
        let price = price_new.map(|p| digits(&first_text(&p, &PRICE_TEXT))).unwrap_or(f64::NAN);
        let Some(id) = id else { continue };
        if name.is_empty() || price.is_nan() || price == 0.0 {
            continue;
        }
        let basis = parse_basis(&last_child_text(price_new, &PRICE_CURRENCY));
        let kg_price_text = first_text(&card, &KG_PRICE);
        let site_kg_price = if kg_price_text.is_empty() { f64::NAN } else { digits(kg_price_text.split("դր").next().unwrap_or("")) };
        let size = basis.or_else(|| parse_size(&name));
        let qty = size.map(|s| s.qty);
        let up = if site_kg_price.is_finite() { Some(site_kg_price) } else { unit_price(price, qty).map(|v| v as f64) };
        let Ok(full) = BASE_URL.join(href) else { continue };
        rows.push(Product {
            store: STORE.into(),
            store_id: id,
            name: name.clone(),
            category: category.map(str::to_string),
            price,
            qty,
            unit: size.map(|s| s.unit.as_str().to_string()),
            unit_price: up,
            fat: parse_fat(&name),
            url: Some(full.to_string()),
            scraped_at: ts.clone(),
        });
    }
    rows
}

pub fn category_links(html: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    CATEGORY_RE
        .captures_iter(html)
        .map(|m| m[1].to_string())
        .filter(|s| seen.insert(s.clone()))
        .filter(|s| !SKIP.contains(&s.as_str()))
        .collect()
}

pub struct Leaf {
    pub rows: Vec<Product>,
    pub html: String,
}

pub async fn crawl_leaf(slug: &str, max_pages: usize) -> Leaf {
    let mut rows: Vec<Product> = Vec::new();
    let mut ids: HashSet<String> = HashSet::new();
    let mut first = String::new();
    for page in 0..max_pages {
        let suffix = if page > 0 { format!("?offset={}", page * PAGE) } else { String::new() };
        let html = match get(&format!("{BASE}/catalog/{slug}/{suffix}")).await {
            Ok(h) => h,
            Err(e) => {
                crate::ops::warn("scraper", format!("sas {slug} page {page}: {e}; keeping {} rows so far", rows.len()));
                break;
            }
        };
        let got = parse_page(&html, Some(slug));
        if page == 0 {
            first = html;
        }
        let n = got.len();
        let before = rows.len();
        for g in got {
            if !ids.contains(&g.store_id) {
                rows.push(g);
            }
        }
        for r in &rows[before..] {
            ids.insert(r.store_id.clone());
        }
        if n < PAGE || rows.len() == before {
            break;
        }
    }
    Leaf { rows, html: first }
}

pub async fn run(db: &Db, args: Option<Vec<String>>) -> Result<Value> {
    let only = args.is_some();
    let mut queue: VecDeque<String> = match args {
        Some(v) => v.into(),
        None => category_links(&get(&format!("{BASE}/catalog/")).await?).into(),
    };
    let mut seen: HashSet<String> = HashSet::new();
    let mut total = 0usize;
    while let Some(slug) = queue.pop_front() {
        if !seen.insert(slug.clone()) {
            continue;
        }
        let Leaf { rows, html } = crawl_leaf(&slug, 60).await;
        if !rows.is_empty() {
            upsert_products(db, &rows)?;
            total += rows.len();
            crate::ops::info("scraper", format!("sas {slug}: {}", rows.len()));
        } else if !only {
            queue.extend(category_links(&html).into_iter().filter(|s| !seen.contains(s)));
        }
    }
    Ok(Value::from(total))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(f: &str) -> String {
        std::fs::read_to_string(format!("{}/tests/fixtures/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn weighted_items_use_the_sites_own_per_kg_price() {
        let rows = parse_page(&read("sas_leaf.html"), Some("myasnye_produkty"));
        assert_eq!(rows.len(), 24);
        let pork = &rows[0];
        assert_eq!(pork.price, 680.0);
        assert_eq!(pork.qty, Some(0.1));
        assert_eq!(pork.unit.as_deref(), Some("kg"));
        assert_eq!(pork.unit_price, Some(6800.0));
    }

    #[test]
    fn packaged_items_size_from_name_discounts_use_the_new_price() {
        let rows = parse_page(&read("s_molochnye_produkty.html"), Some("molochnye_produkty"));
        assert!(rows.len() > 100);
        let yeremyan = rows.iter().find(|r| r.name.contains("750մլ") && r.name.contains("Երեմյան")).unwrap();
        assert_eq!(yeremyan.price, 990.0);
        assert_eq!(yeremyan.unit_price, Some(1320.0));
        let parmalat = rows.iter().find(|r| r.name.contains("Parmalat") && r.name.contains("լակտոզայի")).unwrap();
        assert_eq!(parmalat.price, 1520.0);
    }

    #[test]
    fn whole_bird_price_is_for_the_item_weight() {
        let rows = parse_page(&read("s_kuritsa.html"), None);
        let bird = rows.iter().find(|r| r.name.contains("Լուսակերտ") && r.price == 2944.0).unwrap();
        assert_eq!(bird.qty, Some(1.6));
        assert_eq!(bird.unit_price, Some(1840.0));
    }

    #[test]
    fn finds_category_links() {
        assert!(category_links(&read("sas_cat.html")).contains(&"myasnye_produkty".to_string()));
    }
}
