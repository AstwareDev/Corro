use crate::db::{js_number, now_ms, Db};
use crate::http::{qs, Getter};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Map, Value};

const PRODUCT_TTL_HOURS: i64 = 24 * 7;
const SEARCH_TTL_HOURS: i64 = 24;
const FIELDS: &str = "code,product_name,product_name_en,brands,quantity,nutriscore_grade,nova_group,nutrient_levels,image_front_url,image_front_small_url,ingredients_text_en,ingredients_text,allergens_tags,additives_tags,labels_tags,nutriments,ecoscore_grade";
const NUTRIENTS: [(&str, &str); 9] = [
    ("kcal", "energy-kcal_100g"),
    ("fat_g", "fat_100g"),
    ("saturated_fat_g", "saturated-fat_100g"),
    ("carbs_g", "carbohydrates_100g"),
    ("sugars_g", "sugars_100g"),
    ("fiber_g", "fiber_100g"),
    ("protein_g", "proteins_100g"),
    ("salt_g", "salt_100g"),
    ("added_sugars_g", "added-sugars_100g"),
];
pub const NOTE: &str = "Community data from Open Food Facts (world.openfoodfacts.org). Recipes differ by country: check the pack.";

pub(crate) fn cache_get(db: &Db, key: &str, ttl_hours: i64) -> Option<Value> {
    let row: Option<(String, String)> = db
        .conn()
        .query_row("SELECT json, fetched_at FROM web_cache WHERE key=?1", [key], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .ok()
        .flatten();
    let (json, at) = row?;
    let at = chrono::DateTime::parse_from_rfc3339(&at).ok()?;
    if chrono::Utc::now().signed_duration_since(at).num_hours() >= ttl_hours {
        return None;
    }
    serde_json::from_str(&json).ok()
}

pub(crate) fn cache_put(db: &Db, key: &str, v: &Value) {
    let _ = db.conn().execute("INSERT OR REPLACE INTO web_cache(key,json,fetched_at) VALUES(?1,?2,?3)", params![key, v.to_string(), now_ms()]);
}

fn tag_words(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(|t| t.split_once(':').map(|(_, w)| w).unwrap_or(t).replace('-', " "))
                .filter(|w| !w.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn grade(v: Option<&Value>) -> Value {
    match v.and_then(Value::as_str).map(|s| s.to_lowercase()) {
        Some(g) if ["a", "b", "c", "d", "e"].contains(&g.as_str()) => Value::String(g.to_uppercase()),
        _ => Value::Null,
    }
}

fn text(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str).map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty())
}

fn brands_of(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) => text(Some(&Value::String(s.clone()))),
        Some(Value::Array(a)) => {
            let names: Vec<String> = a.iter().filter_map(Value::as_str).map(|b| b.split_once(':').map(|(_, w)| w).unwrap_or(b).to_string()).collect();
            if names.is_empty() { None } else { Some(names.join(", ")) }
        }
        _ => None,
    }
}

pub fn shape_product(code: &str, p: &Value) -> Value {
    let mut per = Map::new();
    if let Some(m) = p.get("nutriments") {
        for (key, src) in NUTRIENTS {
            if let Some(x) = m.get(src).and_then(Value::as_f64) {
                per.insert(key.into(), js_number((x * 10.0).round() / 10.0));
            }
        }
    }
    let mut levels = Map::new();
    if let Some(l) = p.get("nutrient_levels").and_then(Value::as_object) {
        for (src, key) in [("fat", "fat"), ("saturated-fat", "saturated_fat"), ("sugars", "sugars"), ("salt", "salt")] {
            if let Some(v) = l.get(src).and_then(Value::as_str) {
                levels.insert(key.into(), Value::String(v.to_string()));
            }
        }
    }
    let nova = p.get("nova_group").and_then(Value::as_f64).filter(|n| (1.0..=4.0).contains(n)).map(js_number).unwrap_or(Value::Null);
    let additives: Vec<String> = tag_words(p.get("additives_tags")).into_iter().map(|a| a.to_uppercase()).collect();
    json!({
        "found": true,
        "source": "Open Food Facts",
        "url": format!("https://world.openfoodfacts.org/product/{code}"),
        "code": code,
        "name": text(p.get("product_name_en")).or_else(|| text(p.get("product_name"))),
        "brands": brands_of(p.get("brands")),
        "quantity": text(p.get("quantity")),
        "image": text(p.get("image_front_url")).or_else(|| text(p.get("image_front_small_url"))),
        "nutriscore": grade(p.get("nutriscore_grade")),
        "nova": nova,
        "green_score": grade(p.get("ecoscore_grade")),
        "levels": levels,
        "per_100g": per,
        "ingredients": text(p.get("ingredients_text_en")).or_else(|| text(p.get("ingredients_text"))),
        "allergens": tag_words(p.get("allergens_tags")),
        "additives": additives,
        "labels": tag_words(p.get("labels_tags")),
    })
}

async fn product(db: &Db, code: &str, get: &Getter) -> anyhow::Result<Option<Value>> {
    let key = format!("off:code:{code}");
    if let Some(v) = cache_get(db, &key, PRODUCT_TTL_HOURS) {
        return Ok(if v.is_null() { None } else { Some(v) });
    }
    let url = format!("https://world.openfoodfacts.org/api/v2/product/{code}.json?{}", qs(&[("fields", FIELDS)]));
    let j: Value = serde_json::from_str(&get(url).await?)?;
    let out = if j.get("status").and_then(Value::as_f64) == Some(1.0) { j.get("product").map(|p| shape_product(code, p)) } else { None };
    cache_put(db, &key, out.as_ref().unwrap_or(&Value::Null));
    Ok(out)
}

async fn search(db: &Db, query: &str, get: &Getter) -> anyhow::Result<Vec<Value>> {
    let key = format!("off:q:{}", query.to_lowercase());
    if let Some(Value::Array(v)) = cache_get(db, &key, SEARCH_TTL_HOURS) {
        return Ok(v);
    }
    let url = format!(
        "https://search.openfoodfacts.org/search?{}",
        qs(&[("q", query), ("page_size", "8"), ("sort_by", "-unique_scans_n"), ("fields", "code,product_name,brands,quantity,nutriscore_grade,unique_scans_n")])
    );
    let j: Value = serde_json::from_str(&get(url).await?)?;
    let hits: Vec<Value> = j
        .get("hits")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter(|h| text(h.get("product_name")).is_some() && h.get("code").and_then(Value::as_str).is_some_and(|c| !c.is_empty()))
                .map(|h| {
                    json!({
                        "code": h.get("code").and_then(Value::as_str).unwrap_or(""),
                        "name": text(h.get("product_name")),
                        "brands": brands_of(h.get("brands")),
                        "quantity": text(h.get("quantity")),
                        "nutriscore": grade(h.get("nutriscore_grade")),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    cache_put(db, &key, &Value::Array(hits.clone()));
    Ok(hits)
}

fn pick(hits: &[Value], query: &str) -> Option<usize> {
    let q = query.to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    let all_words = |h: &Value| {
        let hay = format!("{} {}", h.get("name").and_then(Value::as_str).unwrap_or(""), h.get("brands").and_then(Value::as_str).unwrap_or("")).to_lowercase();
        words.iter().all(|w| hay.contains(w))
    };
    let graded = |h: &Value| !h.get("nutriscore").is_some_and(Value::is_null);
    hits.iter().position(|h| all_words(h) && graded(h)).or_else(|| hits.iter().position(all_words)).or_else(|| hits.iter().position(graded)).or(if hits.is_empty() { None } else { Some(0) })
}

pub fn valid_barcode(s: &str) -> bool {
    (8..=14).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

pub async fn food_facts(db: &Db, query: Option<&str>, barcode: Option<&str>) -> Value {
    food_facts_with(db, query, barcode, &crate::http::default_getter()).await
}

pub async fn food_facts_with(db: &Db, query: Option<&str>, barcode: Option<&str>, get: &Getter) -> Value {
    let barcode = barcode.map(str::trim).filter(|b| !b.is_empty());
    let query = query.map(str::trim).filter(|q| !q.is_empty());
    if let Some(b) = barcode {
        if !valid_barcode(b) {
            return json!({"error": "barcode must be 8-14 digits"});
        }
        return match product(db, b, get).await {
            Ok(Some(mut p)) => {
                p["note"] = Value::String(NOTE.into());
                p
            }
            Ok(None) => json!({"found": false, "barcode": b, "note": "This barcode is not in Open Food Facts."}),
            Err(_) => json!({"error": "Open Food Facts is not reachable right now"}),
        };
    }
    let Some(q) = query.filter(|q| q.chars().count() >= 2) else {
        return json!({"error": "query (brand + product, in English) or barcode required"});
    };
    let hits = match search(db, q, get).await {
        Ok(h) => h,
        Err(_) => return json!({"error": "Open Food Facts is not reachable right now"}),
    };
    let Some(i) = pick(&hits, q) else {
        return json!({"found": false, "query": q, "note": "Not in Open Food Facts. Many Armenian products are not listed; use product_details for the store's own label data."});
    };
    let code = hits[i].get("code").and_then(Value::as_str).unwrap_or("").to_string();
    let alternatives: Vec<Value> = hits.iter().enumerate().filter(|(j, _)| *j != i).take(4).map(|(_, h)| h.clone()).collect();
    match product(db, &code, get).await {
        Ok(Some(mut p)) => {
            p["query"] = Value::String(q.into());
            p["alternatives"] = Value::Array(alternatives);
            p["note"] = Value::String(NOTE.into());
            p
        }
        Ok(None) => json!({"found": false, "query": q, "note": "Not in Open Food Facts."}),
        Err(_) => json!({"error": "Open Food Facts is not reachable right now"}),
    }
}

pub fn for_model(r: &Value) -> Value {
    if r.get("found").and_then(Value::as_bool) != Some(true) {
        return r.clone();
    }
    let mut ing = r.get("ingredients").and_then(Value::as_str).unwrap_or("").to_string();
    if ing.chars().count() > 600 {
        ing = ing.chars().take(600).collect::<String>() + "…";
    }
    json!({
        "name": r["name"], "brands": r["brands"], "quantity": r["quantity"],
        "nutriscore": r["nutriscore"], "nova": r["nova"], "levels": r["levels"], "per_100g": r["per_100g"],
        "ingredients": if ing.is_empty() { Value::Null } else { Value::String(ing) },
        "allergens": r["allergens"], "additives": r["additives"], "labels": r["labels"],
        "other_matches": r.get("alternatives").and_then(Value::as_array).map(|a| a.iter().map(|h| json!(format!("{} ({})", h["name"].as_str().unwrap_or(""), h["brands"].as_str().unwrap_or("")))).collect::<Vec<_>>()).unwrap_or_default(),
        "note": r["note"],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::getter_fn;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn product_json() -> String {
        json!({"status": 1, "product": {"product_name": "Nutella", "brands": "Ferrero, Nutella", "quantity": "400 g", "nutriscore_grade": "e", "nova_group": 4,
            "nutrient_levels": {"fat": "high", "saturated-fat": "high", "sugars": "high", "salt": "low"},
            "nutriments": {"energy-kcal_100g": 539, "fat_100g": 30.9, "saturated-fat_100g": 10.6, "carbohydrates_100g": 57.5, "sugars_100g": 56.3, "fiber_100g": 0, "proteins_100g": 6.3, "salt_100g": 0.107},
            "ingredients_text_en": "sugar, palm oil, HAZELNUTS (13%)", "allergens_tags": ["en:milk", "en:nuts"], "additives_tags": ["en:e322"], "labels_tags": ["en:vegetarian", "en:no-gluten"],
            "image_front_url": "https://images.openfoodfacts.org/x.jpg"}}).to_string()
    }

    fn search_json() -> String {
        json!({"hits": [
            {"code": "80177173", "product_name": "Nutella", "brands": ["xx:Ferrero"], "nutriscore_grade": "unknown"},
            {"code": "3017620422003", "product_name": "Nutella", "brands": ["xx:ferrero", "xx:nutella"], "quantity": "400 g", "nutriscore_grade": "e"},
            {"code": "", "product_name": "No code"},
            {"code": "8000500426494", "product_name": "Nutella Plant-Based", "brands": ["xx:ferrero"], "nutriscore_grade": "e"}
        ]})
        .to_string()
    }

    #[tokio::test]
    async fn finds_a_product_by_name_and_shapes_the_facts() {
        let db = Db::memory();
        let calls = Arc::new(AtomicUsize::new(0));
        let c = calls.clone();
        let get = getter_fn(move |u| {
            c.fetch_add(1, Ordering::SeqCst);
            Ok(if u.contains("search.openfoodfacts.org") { search_json() } else { assert!(u.contains("3017620422003")); product_json() })
        });
        let r = food_facts_with(&db, Some("Nutella"), None, &get).await;
        assert_eq!(r["found"], json!(true));
        assert_eq!(r["code"], json!("3017620422003"));
        assert_eq!(r["nutriscore"], json!("E"));
        assert_eq!(r["nova"], json!(4));
        assert_eq!(r["levels"]["saturated_fat"], json!("high"));
        assert_eq!(r["per_100g"]["kcal"], json!(539));
        assert_eq!(r["per_100g"]["salt_g"], json!(0.1));
        assert_eq!(r["allergens"], json!(["milk", "nuts"]));
        assert_eq!(r["additives"], json!(["E322"]));
        assert_eq!(r["labels"], json!(["vegetarian", "no gluten"]));
        assert_eq!(r["alternatives"].as_array().unwrap().len(), 2);
        assert_eq!(r["url"], json!("https://world.openfoodfacts.org/product/3017620422003"));
        let again = food_facts_with(&db, Some("nutella"), None, &get).await;
        assert_eq!(again["code"], r["code"]);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        let m = for_model(&r);
        assert_eq!(m["nutriscore"], json!("E"));
        assert!(m.get("image").is_none());
    }

    #[tokio::test]
    async fn barcode_lookup_validation_and_misses() {
        let db = Db::memory();
        let get = getter_fn(|u| Ok(if u.contains("/0000000000000.json") { json!({"status": 0}).to_string() } else { product_json() }));
        assert_eq!(food_facts_with(&db, None, Some("3017620422003"), &get).await["name"], json!("Nutella"));
        assert_eq!(food_facts_with(&db, None, Some("0000000000000"), &get).await["found"], json!(false));
        assert!(food_facts_with(&db, None, Some("12ab"), &get).await["error"].is_string());
        assert!(food_facts_with(&db, Some("x"), None, &get).await["error"].is_string());
        let empty = getter_fn(|_| Ok(json!({"hits": []}).to_string()));
        assert_eq!(food_facts_with(&db, Some("Armenian matsun"), None, &empty).await["found"], json!(false));
        let down = getter_fn(|_| Err(anyhow::anyhow!("offline")));
        assert!(food_facts_with(&Db::memory(), Some("Snickers"), None, &down).await["error"].is_string());
    }
}
