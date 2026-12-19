use crate::db::Db;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use rusqlite::types::{ToSql, ValueRef};
use rusqlite::{Connection, Statement};
use serde_json::{json, Map, Value};

type Params = Vec<(String, String)>;
type Named<'a> = Vec<(&'a str, &'a dyn ToSql)>;

fn param<'a>(p: &'a Params, key: &str) -> Option<&'a str> {
    let mut found = p.iter().filter(|(k, _)| k == key);
    let first = found.next()?;
    if found.next().is_some() {
        return None;
    }
    Some(first.1.as_str())
}

fn str_param(p: &Params, key: &str) -> Option<String> {
    param(p, key).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn js_number(s: Option<&str>) -> f64 {
    match s.map(str::trim) {
        None => f64::NAN,
        Some("") => 0.0,
        Some(t) => t.parse::<f64>().ok().filter(|_| !t.contains(|c: char| c.is_alphabetic() && c != 'e' && c != 'E')).unwrap_or(f64::NAN),
    }
}

fn num(p: &Params, key: &str, def: f64, min: f64, max: f64) -> SqlNumber {
    let v = js_number(param(p, key));
    let v = if v.is_nan() || v == 0.0 { def } else { v };
    SqlNumber(v.max(min).min(max))
}

struct SqlNumber(f64);

impl ToSql for SqlNumber {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        if self.0.fract() == 0.0 {
            Ok((self.0 as i64).into())
        } else {
            Ok(self.0.into())
        }
    }
}

fn cell(v: ValueRef) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 9.007_199_254_740_992e15 => json!(f as i64),
        ValueRef::Real(f) => json!(f),
        ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(b) => Value::Object(b.iter().enumerate().map(|(i, x)| (i.to_string(), json!(x))).collect()),
    }
}

fn rows_of(st: &mut Statement, params: &[(&str, &dyn ToSql)]) -> rusqlite::Result<Vec<Value>> {
    let names: Vec<String> = st.column_names().into_iter().map(String::from).collect();
    let mut rows = st.query(params)?;
    let mut out = vec![];
    while let Some(r) = rows.next()? {
        let mut m = Map::with_capacity(names.len());
        for (i, n) in names.iter().enumerate() {
            m.insert(n.clone(), cell(r.get_ref(i)?));
        }
        out.push(Value::Object(m));
    }
    Ok(out)
}

fn all(c: &Connection, sql: &str, params: &[(&str, &dyn ToSql)]) -> rusqlite::Result<Vec<Value>> {
    let mut st = c.prepare_cached(sql)?;
    rows_of(&mut st, params)
}

fn one(c: &Connection, sql: &str, params: &[(&str, &dyn ToSql)]) -> rusqlite::Result<Value> {
    Ok(all(c, sql, params)?.into_iter().next().unwrap_or(Value::Null))
}

fn reply(r: rusqlite::Result<Value>) -> Response {
    match r {
        Ok(v) => Json(v).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response(),
    }
}

async fn summary(State(db): State<Db>) -> Response {
    let c = db.conn();
    reply((|| -> rusqlite::Result<Value> {
        Ok(json!({
            "stores": all(&c, "SELECT store, COUNT(*) products, SUM(unit_price IS NOT NULL) with_unit_price, MIN(scraped_at) oldest, MAX(scraped_at) newest FROM products GROUP BY store ORDER BY store", &[])?,
            "rates": all(&c, "SELECT kind, COUNT(*) quotes, COUNT(DISTINCT provider) providers, MAX(scraped_at) newest FROM rates GROUP BY kind", &[])?,
            "cba": all(&c, "SELECT currency, rate, date FROM cba_rates WHERE currency IN ('USD','EUR','RUB','GBP') AND date=(SELECT MAX(date) FROM cba_rates)", &[])?,
            "snapshots": one(&c, "SELECT COUNT(*) c, MIN(scraped_at) first FROM rate_snapshots", &[])?,
            "branches": all(&c, "SELECT store, kind, COUNT(*) n, MAX(scraped_at) newest FROM branches GROUP BY store, kind ORDER BY store", &[])?,
            "orgBranches": all(&c, "SELECT kind, COUNT(*) branches, COUNT(DISTINCT provider) providers, MAX(scraped_at) newest FROM org_branches GROUP BY kind", &[])?,
        }))
    })())
}

async fn products(State(db): State<Db>, Query(p): Query<Params>) -> Response {
    let store = str_param(&p, "store");
    let q = str_param(&p, "q").map(|q| format!("%{q}%"));
    let unit = str_param(&p, "unit");
    let mut wh: Vec<&str> = vec![];
    let mut named: Named = vec![];
    if let Some(s) = &store {
        wh.push("store = :store");
        named.push((":store", s));
    }
    if let Some(s) = &q {
        wh.push("name LIKE :q");
        named.push((":q", s));
    }
    if let Some(s) = &unit {
        wh.push("unit = :unit");
        named.push((":unit", s));
    }
    let w = if wh.is_empty() { String::new() } else { format!("WHERE {}", wh.join(" AND ")) };
    let order = if param(&p, "sort") == Some("unit_price") { "unit_price IS NULL, unit_price" } else { "name" };
    let limit = num(&p, "limit", 25.0, 1.0, 200.0);
    let offset = num(&p, "offset", 0.0, 0.0, 1e7);
    let c = db.conn();
    reply((|| -> rusqlite::Result<Value> {
        let total = one(&c, &format!("SELECT COUNT(*) c FROM products {w}"), &named)?.get("c").cloned().unwrap_or(json!(0));
        let mut with_page = named.clone();
        with_page.push((":limit", &limit));
        with_page.push((":offset", &offset));
        let rows = all(&c, &format!("SELECT store, store_id, name, category, price, qty, unit, unit_price, fat, url, scraped_at FROM products {w} ORDER BY {order} LIMIT :limit OFFSET :offset"), &with_page)?;
        Ok(json!({ "total": total, "rows": rows }))
    })())
}

async fn branches(State(db): State<Db>, Query(p): Query<Params>) -> Response {
    let store = str_param(&p, "store");
    let mut named: Named = vec![];
    if let Some(s) = &store {
        named.push((":store", s));
    }
    let sql = format!("SELECT store, name, address, lat, lon, hours, phone, kind FROM branches {} ORDER BY store, name LIMIT 500", if store.is_some() { "WHERE store = :store" } else { "" });
    let c = db.conn();
    reply(all(&c, &sql, &named).map(|rows| json!({ "rows": rows })))
}

async fn org_branches(State(db): State<Db>, Query(p): Query<Params>) -> Response {
    let provider = str_param(&p, "provider");
    let kind = str_param(&p, "kind");
    let wh = [if provider.is_some() { "provider = :provider" } else { "1=1" }, if kind.is_some() { "kind = :kind" } else { "1=1" }].join(" AND ");
    let mut named: Named = vec![];
    if let Some(s) = &provider {
        named.push((":provider", s));
    }
    if let Some(s) = &kind {
        named.push((":kind", s));
    }
    let sql = format!("SELECT provider, kind, name, address, city, lat, lon, phone, round_the_clock, hours_json FROM org_branches WHERE {wh} ORDER BY provider, name LIMIT 500");
    let c = db.conn();
    reply(all(&c, &sql, &named).map(|rows| json!({ "rows": rows })))
}

async fn rates(State(db): State<Db>, Query(p): Query<Params>) -> Response {
    let currency = str_param(&p, "currency").map(|c| c.to_uppercase());
    let kind = str_param(&p, "kind");
    let channel = str_param(&p, "channel");
    let mut wh: Vec<&str> = vec!["1=1"];
    let mut named: Named = vec![];
    if let Some(s) = &currency {
        wh.push("currency = :currency");
        named.push((":currency", s));
    }
    if let Some(s) = &kind {
        wh.push("kind = :kind");
        named.push((":kind", s));
    }
    if let Some(s) = &channel {
        wh.push("channel = :channel");
        named.push((":channel", s));
    }
    let limit = num(&p, "limit", 50.0, 1.0, 500.0);
    named.push((":limit", &limit));
    let sql = format!("SELECT provider, name, kind, currency, channel, buy, sell, updated_at, scraped_at FROM rates WHERE {} ORDER BY currency, provider LIMIT :limit", wh.join(" AND "));
    let c = db.conn();
    reply(all(&c, &sql, &named).map(|rows| json!({ "rows": rows })))
}

pub fn routes(db: Db) -> Router {
    Router::new()
        .route("/api/db/summary", get(summary))
        .route("/api/db/products", get(products))
        .route("/api/db/branches", get(branches))
        .route("/api/db/orgbranches", get(org_branches))
        .route("/api/db/rates", get(rates))
        .with_state(db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{upsert_products, Product};
    use crate::units::{parse_fat, parse_size, unit_price};
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn product(n: usize, store: &str, name: &str, price: f64) -> Product {
        let s = parse_size(name);
        Product {
            store: store.into(),
            store_id: n.to_string(),
            name: name.into(),
            category: Some("x".into()),
            price,
            qty: s.map(|s| s.qty),
            unit: s.map(|s| s.unit.as_str().to_string()),
            unit_price: unit_price(price, s.map(|s| s.qty)).map(|v| v as f64),
            fat: parse_fat(name),
            url: None,
            scraped_at: "2026-11-11T00:00:00Z".into(),
        }
    }

    async fn get_json(app: &Router, uri: &str) -> Value {
        let res = app.clone().oneshot(Request::get(uri).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK, "{uri}");
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap()
    }

    #[tokio::test]
    async fn database_explorer_summary_filtered_products_injection_safe() {
        let db = Db::memory();
        upsert_products(&db, &[product(1, "parma", "Կաթ «Բոնիլատ» 1լ", 600.0), product(2, "yerevancity", "Կաթ «Բոնիլատ» 1լ", 520.0)]).unwrap();
        let app = routes(db);
        let s = get_json(&app, "/api/db/summary").await;
        let stores: Vec<(String, i64)> = s["stores"].as_array().unwrap().iter().map(|x| (x["store"].as_str().unwrap().to_string(), x["products"].as_i64().unwrap())).collect();
        assert_eq!(stores, [("parma".to_string(), 1), ("yerevancity".to_string(), 1)]);
        let pr = get_json(&app, &format!("/api/db/products?store=parma&q={}", urlencoding::encode("Կաթ"))).await;
        assert_eq!(pr["total"], json!(1));
        let evil = get_json(&app, &format!("/api/db/products?q={}", urlencoding::encode("'; DROP TABLE products;--"))).await;
        assert_eq!(evil["total"], json!(0));
        assert_eq!(get_json(&app, "/api/db/summary").await["stores"].as_array().unwrap().len(), 2);
        assert!(get_json(&app, "/api/db/rates?currency=usd").await["rows"].is_array());
    }

    #[tokio::test]
    async fn rows_keep_column_order_and_paging_is_clamped() {
        let db = Db::memory();
        upsert_products(&db, &[product(1, "parma", "Կաթ 1լ", 600.0), product(2, "parma", "Հաց", 300.0), product(3, "sas", "Կաթ 2լ", 900.0)]).unwrap();
        let app = routes(db);
        let pr = get_json(&app, "/api/db/products?sort=unit_price&limit=0&offset=-5").await;
        assert_eq!(pr["total"], json!(3));
        let first = pr["rows"][0].as_object().unwrap();
        assert_eq!(first.keys().map(String::as_str).collect::<Vec<_>>(), ["store", "store_id", "name", "category", "price", "qty", "unit", "unit_price", "fat", "url", "scraped_at"]);
        assert_eq!(pr["rows"][0]["unit_price"], json!(450));
        assert_eq!(pr["rows"][2]["unit_price"], Value::Null);
        assert_eq!(get_json(&app, "/api/db/products?limit=1").await["rows"].as_array().unwrap().len(), 1);
        assert_eq!(get_json(&app, "/api/db/products?store=parma&store=sas").await["total"], json!(3));
        assert_eq!(get_json(&app, "/api/db/branches?store=parma").await, json!({ "rows": [] }));
        assert_eq!(get_json(&app, "/api/db/orgbranches?provider=x&kind=bank").await, json!({ "rows": [] }));
        let s = get_json(&app, "/api/db/summary").await;
        assert_eq!(s["snapshots"], json!({ "c": 0, "first": null }));
        assert_eq!(s["stores"][0]["with_unit_price"], json!(1));
    }
}
