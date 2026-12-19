use crate::db::{now_ms, Db, Product};
use crate::http::{default_getter, Getter};
use crate::scrapers::branches::js;
use regex::Regex;
use rusqlite::{params, OptionalExtension};
use scraper::{ElementRef, Html, Selector};
use serde_json::{Map, Value};
use std::sync::LazyLock;
use std::time::Duration;

pub type Nutrition = Map<String, Value>;
pub type PartialDetails = Map<String, Value>;

const TTL_MS: i64 = 7 * 24 * 3_600_000;

static WS_RUN: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("{}+", js::WS_CLASS)).unwrap());
static READ_MORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("{ws}*Կարդալ ավելին{ws}*$", ws = js::WS_CLASS)).unwrap());
static LABEL_TAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"(?:[:]|{})+$", js::WS_CLASS)).unwrap());
static BARCODE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9]{8,14}$").unwrap());
static NUTRISCORE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-e]$").unwrap());
static TAG_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_][A-Za-z0-9_]:").unwrap());
static INGREDIENTS_RE: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fancy_regex::Regex::new(&format!(
        r"(?i)Բաղադրություն(?:ը)?{ws}*[՝`':-]*{ws}*({any}+?)(?=[:։]|{ws}*(?:Սպիտակուց|Ճարպ|Ածխաջր|Կիլոկալորիա|Էներգետիկ|Պահման|Պահել)|$)",
        ws = js::WS_CLASS,
        any = js::NOT_LINE_END
    ))
    .unwrap()
});
static NUTRIENT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"(\p{{L}}+){ws}*(?:100{ws}*գ(?:{ws}*-?ում)?)?{ws}*[-–:՝]{ws}*([0-9]+(?:[.,][0-9]+)?)", ws = js::WS_CLASS)).unwrap()
});
static TEXT_NUTRI: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    [
        (r"^սպիտակուց", "protein_g"),
        (r"^ճարպ", "fat_g"),
        (r"^ածխաջր", "carbs_g"),
        (r"^(կիլոկալորիա|կկալ|էներգետիկ)", "kcal"),
        (r"^շաքար", "sugars_g"),
        (r"^աղ$", "salt_g"),
        (r"^բջջանյութ", "fiber_g"),
    ]
    .into_iter()
    .map(|(re, k)| (Regex::new(re).unwrap(), k))
    .collect()
});
const SAS_NUTRI: [(&[&str], &str); 7] = [
    (&["կկալ"], "kcal"),
    (&["սպիտակուց"], "protein_g"),
    (&["ճարպ"], "fat_g"),
    (&["ածխաջր"], "carbs_g"),
    (&["շաքար"], "sugars_g"),
    (&["բջջանյութ", "մանրաթել"], "fiber_g"),
    (&["աղ"], "salt_g"),
];

fn sel(s: &str) -> Selector {
    Selector::parse(s).unwrap()
}

static PARMA_INGREDIENTS: LazyLock<Selector> = LazyLock::new(|| sel(".ingredients"));
static PARMA_ITEM: LazyLock<Selector> = LazyLock::new(|| sel(".description-item"));
static SPAN: LazyLock<Selector> = LazyLock::new(|| sel("span"));
static SPAN_OR_A: LazyLock<Selector> = LazyLock::new(|| sel("span, a"));
static SAS_SUBTITLE: LazyLock<Selector> = LazyLock::new(|| sel(".js-card-subtitle"));
static SAS_SUBTITLE_WRAPPER: LazyLock<Selector> = LazyLock::new(|| sel(".card__subtitle-wrapper"));
static SAS_DETAIL: LazyLock<Selector> = LazyLock::new(|| sel(".card__detail-item"));
static SAS_DETAIL_TITLE: LazyLock<Selector> = LazyLock::new(|| sel(".card__detail-item-title"));
static SAS_DETAIL_VALUE: LazyLock<Selector> = LazyLock::new(|| sel(".card__detail-item-value"));
static SAS_COMPOSITION: LazyLock<Selector> = LazyLock::new(|| sel(".composition__item"));
static SAS_COMPOSITION_LABEL: LazyLock<Selector> = LazyLock::new(|| sel(".composition__item-header-label"));
static SAS_COMPOSITION_VALUE: LazyLock<Selector> = LazyLock::new(|| sel(".composition__item-body-value"));

pub fn clean(s: Option<&str>) -> Option<String> {
    let collapsed = WS_RUN.replace_all(s.unwrap_or(""), " ");
    let stripped = READ_MORE.replace(&collapsed, "");
    let t = js::trim(&stripped);
    (!t.is_empty()).then(|| t.to_string())
}

fn num(s: &str) -> Option<f64> {
    let v = js::parse_float(&s.replacen(',', ".", 1));
    v.is_finite().then_some(v)
}

fn first_text(root: &ElementRef, sel: &Selector) -> String {
    root.select(sel).next().map(|e| e.text().collect()).unwrap_or_default()
}

fn all_text(root: &ElementRef, sel: &Selector) -> String {
    root.select(sel).flat_map(|e| e.text()).collect()
}

fn put(out: &mut PartialDetails, key: &str, v: Option<String>) {
    out.insert(key.to_string(), v.map(Value::String).unwrap_or(Value::Null));
}

pub fn parse_parma(html: &str) -> PartialDetails {
    let doc = Html::parse_document(html);
    let root = doc.root_element();
    let mut out = PartialDetails::new();
    put(&mut out, "description", clean(Some(&first_text(&root, &PARMA_INGREDIENTS))));
    for el in root.select(&PARMA_ITEM) {
        let label_raw = first_text(&el, &SPAN);
        let label = js::trim(&LABEL_TAIL.replace(&label_raw, "")).to_string();
        let Some(value) = clean(Some(&el.select(&SPAN_OR_A).last().map(|e| e.text().collect::<String>()).unwrap_or_default())) else { continue };
        if label.starts_with("Արտադրող երկիր") {
            put(&mut out, "country", Some(value));
        } else if label.starts_with("Արտադրող") {
            put(&mut out, "manufacturer", Some(value));
        } else if label.starts_with("Բրենդ") {
            put(&mut out, "brand", Some(value));
        }
    }
    out
}

pub fn parse_sas(html: &str) -> PartialDetails {
    let doc = Html::parse_document(html);
    let root = doc.root_element();
    let mut out = PartialDetails::new();
    let subtitle = first_text(&root, &SAS_SUBTITLE);
    let description = if subtitle.is_empty() { first_text(&root, &SAS_SUBTITLE_WRAPPER) } else { subtitle };
    put(&mut out, "description", clean(Some(&description)));
    for el in root.select(&SAS_DETAIL) {
        let label = js::trim(&all_text(&el, &SAS_DETAIL_TITLE)).to_string();
        let Some(value) = clean(Some(&all_text(&el, &SAS_DETAIL_VALUE))) else { continue };
        let lower = label.to_lowercase();
        if label.contains("երկիր") {
            put(&mut out, "country", Some(value));
        } else if lower.contains("ապրանքանիշ") {
            put(&mut out, "brand", Some(value));
        } else if lower.contains("արտադրող") {
            put(&mut out, "manufacturer", Some(value));
        }
    }
    let mut n = Nutrition::new();
    for el in root.select(&SAS_COMPOSITION) {
        let label = js::trim(&all_text(&el, &SAS_COMPOSITION_LABEL)).to_lowercase();
        let v = num(&all_text(&el, &SAS_COMPOSITION_VALUE));
        let hit = SAS_NUTRI.iter().find(|(words, _)| words.iter().any(|w| label.contains(w)));
        if let (Some((_, key)), Some(v)) = (hit, v) {
            n.insert(key.to_string(), js::number(v));
        }
    }
    if !n.is_empty() {
        out.insert("nutrition_per_100g".into(), Value::Object(n));
    }
    out
}

pub fn parse_yc(json: &str) -> anyhow::Result<PartialDetails> {
    let root: Value = serde_json::from_str(json)?;
    let mut out = PartialDetails::new();
    let Some(d) = root.get("data").filter(|d| js::truthy(d)) else { return Ok(out) };
    let text = |k: &str| clean(d.get(k).and_then(Value::as_str));
    put(&mut out, "description", text("description"));
    put(&mut out, "category", text("category"));
    put(&mut out, "brand", text("brandName"));
    let barcode = match d.get("barcode") {
        None | Some(Value::Null) => String::new(),
        Some(v) => js::to_string(v),
    };
    put(&mut out, "barcode", BARCODE_RE.is_match(&barcode).then_some(barcode));
    Ok(out)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLabel {
    pub ingredients: Option<String>,
    pub nutrition: Option<Nutrition>,
}

pub fn label_from_text(text: Option<&str>) -> TextLabel {
    let Some(text) = text.filter(|t| !t.is_empty()) else { return TextLabel::default() };
    let t = text.replace('\u{2024}', ".");
    let ingredients = INGREDIENTS_RE.captures(&t).ok().flatten().and_then(|c| c.get(1).map(|m| js::trim(m.as_str()).to_string()));
    let mut n = Nutrition::new();
    for m in NUTRIENT_RE.captures_iter(&t) {
        let word = m[1].to_lowercase();
        if let Some((_, key)) = TEXT_NUTRI.iter().find(|(re, _)| re.is_match(&word)) {
            if !n.contains_key(*key) {
                if let Some(v) = num(&m[2]) {
                    n.insert(key.to_string(), js::number(v));
                }
            }
        }
    }
    TextLabel { ingredients, nutrition: (!n.is_empty()).then_some(n) }
}

fn tags(v: Option<&Value>) -> Option<Value> {
    let Value::Array(a) = v? else { return None };
    Some(Value::Array(a.iter().map(|t| Value::String(TAG_PREFIX.replace(&js::to_string(t), "").into_owned())).collect()))
}

pub fn off_info(j: &Value, barcode: &str) -> Option<Value> {
    if j.get("status").and_then(Value::as_f64) != Some(1.0) {
        return None;
    }
    let p = j.get("product").filter(|p| js::truthy(p))?;
    let empty = Value::Object(Map::new());
    let m = p.get("nutriments").filter(|m| !m.is_null()).unwrap_or(&empty);
    let mut per = Nutrition::new();
    for (key, src) in [
        ("kcal", "energy-kcal_100g"),
        ("protein_g", "proteins_100g"),
        ("fat_g", "fat_100g"),
        ("saturated_fat_g", "saturated-fat_100g"),
        ("carbs_g", "carbohydrates_100g"),
        ("sugars_g", "sugars_100g"),
        ("fiber_g", "fiber_100g"),
        ("salt_g", "salt_100g"),
    ] {
        if let Some(v @ Value::Number(_)) = m.get(src) {
            per.insert(key.into(), v.clone());
        }
    }
    let grade = match p.get("nutriscore_grade") {
        None | Some(Value::Null) => String::new(),
        Some(v) => js::to_string(v),
    };
    let ingredients_src = p.get("ingredients_text_en").filter(|v| js::truthy(v)).or_else(|| p.get("ingredients_text"));
    let ingredients = match ingredients_src {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => clean(Some(s)),
        Some(v) if !js::truthy(v) => None,
        Some(_) => return None,
    };
    let mut out = Map::new();
    if NUTRISCORE_RE.is_match(&grade) {
        out.insert("nutriscore".into(), Value::String(grade.to_uppercase()));
    }
    if let Some(nova) = p.get("nova_group").filter(|v| !v.is_null()) {
        out.insert("nova_group".into(), nova.clone());
    }
    if let Some(i) = ingredients {
        out.insert("ingredients".into(), Value::String(i));
    }
    if let Some(a) = tags(p.get("additives_tags")) {
        out.insert("additives".into(), a);
    }
    if let Some(a) = tags(p.get("allergens_tags")) {
        out.insert("allergens".into(), a);
    }
    if !per.is_empty() {
        out.insert("per_100g".into(), Value::Object(per));
    }
    out.insert("url".into(), Value::String(format!("https://world.openfoodfacts.org/product/{barcode}")));
    Some(Value::Object(out))
}

pub async fn open_food_facts(barcode: &str) -> Option<Value> {
    let fields = "nutriscore_grade,nova_group,ingredients_text_en,ingredients_text,additives_tags,allergens_tags,nutriments";
    let url = format!("https://world.openfoodfacts.org/api/v2/product/{barcode}.json?fields={fields}");
    let res = crate::http::client().get(&url).header("User-Agent", crate::config::USER_AGENT).timeout(Duration::from_millis(6000)).send().await.ok()?;
    if !res.status().is_success() {
        return None;
    }
    let j: Value = res.json().await.ok()?;
    off_info(&j, barcode)
}

fn encode_uri_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn cached(db: &Db, p: &Product) -> Option<Value> {
    let conn = db.conn();
    let mut st = conn.prepare_cached("SELECT json, fetched_at FROM product_details WHERE store=? AND store_id=?").ok()?;
    let (json, fetched_at): (String, String) = st.query_row(params![p.store, p.store_id], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok()??;
    let fetched = chrono::DateTime::parse_from_rfc3339(&fetched_at).ok()?;
    if chrono::Utc::now().timestamp_millis() - fetched.timestamp_millis() < TTL_MS {
        serde_json::from_str(&json).ok()
    } else {
        None
    }
}

fn store_details(db: &Db, p: &Product, json: &str, fetched_at: &str) {
    let conn = db.conn();
    let stmt = conn.prepare_cached("INSERT OR REPLACE INTO product_details(store,store_id,json,fetched_at) VALUES(?,?,?,?)");
    if let Ok(mut st) = stmt {
        let _ = st.execute(params![p.store, p.store_id, json, fetched_at]);
    }
}

fn with_error(mut base: Map<String, Value>, error: String) -> Value {
    base.insert("error".into(), Value::String(error));
    Value::Object(base)
}

pub async fn product_details(db: &Db, p: &Product) -> Value {
    product_details_with(db, p, &default_getter()).await
}

pub async fn product_details_with(db: &Db, p: &Product, get: &Getter) -> Value {
    if let Some(v) = cached(db, p) {
        return v;
    }
    let mut base = Map::new();
    base.insert("store".into(), Value::String(p.store.clone()));
    base.insert("store_id".into(), Value::String(p.store_id.clone()));
    base.insert("name".into(), Value::String(p.name.clone()));
    base.insert("url".into(), p.url.clone().map(Value::String).unwrap_or(Value::Null));
    base.insert("fetched_at".into(), Value::String(now_ms()));
    let page_url = p.url.clone().filter(|_| p.store == "parma" || p.store == "sas");
    let fetched: anyhow::Result<PartialDetails> = match (p.store.as_str(), page_url) {
        ("parma", Some(u)) => get(u).await.map(|h| parse_parma(&h)),
        ("sas", Some(u)) => get(u).await.map(|h| parse_sas(&h)),
        ("yerevancity", _) => match get(format!("https://apishopv2.yerevan-city.am/api/Product/GetPublic/{}", encode_uri_component(&p.store_id))).await {
            Ok(body) => parse_yc(&body),
            Err(e) => Err(e),
        },
        _ => return with_error(base, "no product page".into()),
    };
    let mut parsed = match fetched {
        Ok(x) => x,
        Err(e) => return with_error(base, format!("store page unavailable: {e}")),
    };
    let from_text = label_from_text(parsed.get("description").and_then(Value::as_str));
    if parsed.get("ingredients").is_none_or(Value::is_null) {
        parsed.insert("ingredients".into(), from_text.ingredients.map(Value::String).unwrap_or(Value::Null));
    }
    if let Some(mut merged) = from_text.nutrition {
        if let Some(Value::Object(existing)) = parsed.get("nutrition_per_100g") {
            for (k, v) in existing {
                merged.insert(k.clone(), v.clone());
            }
        }
        parsed.insert("nutrition_per_100g".into(), Value::Object(merged));
    }
    let barcode = parsed.get("barcode").and_then(Value::as_str).filter(|b| !b.is_empty()).map(str::to_string);
    let off = match barcode {
        Some(b) => open_food_facts(&b).await,
        None => None,
    };
    let mut d = base;
    for (k, v) in parsed {
        if !v.is_null() {
            d.insert(k, v);
        }
    }
    if let Some(off) = off {
        d.insert("open_food_facts".into(), off);
    }
    let fetched_at = d.get("fetched_at").and_then(Value::as_str).unwrap_or_default().to_string();
    let json = Value::Object(d);
    store_details(db, p, &json.to_string(), &fetched_at);
    json
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::getter_fn;
    use serde_json::json;

    #[test]
    fn parses_parma_and_sas_pages_and_label_text() {
        let parma = parse_parma("<p class=\"description-item\"><span>Արտադրող երկիր: </span> <span>Հայաստան</span></p><p class=\"brand_ description-item\"><span>Բրենդ: </span> <a>Բոնիլատ</a></p><div class=\"ingredients\">Կաթ` կակաոյով:Բաղադրություն՝ կովի կաթ, շաքարավազ:Սպիտակուցներ 100գ - 2.5Ճարպեր 100գ - 1.4</div>");
        assert_eq!(parma.get("country"), Some(&json!("Հայաստան")));
        assert_eq!(parma.get("brand"), Some(&json!("Բոնիլատ")));
        let label = label_from_text(parma.get("description").and_then(Value::as_str));
        let expected_nutrition: Nutrition = serde_json::from_value(json!({ "protein_g": 2.5, "fat_g": 1.4 })).unwrap();
        assert_eq!(label, TextLabel { ingredients: Some("կովի կաթ, շաքարավազ".into()), nutrition: Some(expected_nutrition) });
        let sas = parse_sas(r#"<div class="js-card-subtitle">Պուդինգ Կարդալ ավելին</div><div class="card__detail-item"><div class="card__detail-item-title">Արտադրման երկիր</div><div class="card__detail-item-value">Իտալիա</div></div>
      <div class="composition__item"><span class="composition__item-header-label">կկալ</span><span class="composition__item-body-value">92</span></div>
      <div class="composition__item"><span class="composition__item-header-label">ճարպեր</span><span class="composition__item-body-value">1.5</span></div>"#);
        assert_eq!(Value::Object(sas), json!({ "description": "Պուդինգ", "country": "Իտալիա", "nutrition_per_100g": { "kcal": 92, "fat_g": 1.5 } }));
    }

    #[test]
    fn yerevan_city_json_and_open_food_facts_mapping() {
        let yc = parse_yc(r#"{"data":{"description":"  Կաթ  ","category":"Կաթ","brandName":null,"barcode":4850001234567}}"#).unwrap();
        assert_eq!(Value::Object(yc), json!({ "description": "Կաթ", "category": "Կաթ", "brand": null, "barcode": "4850001234567" }));
        assert!(parse_yc(r#"{"data":null}"#).unwrap().is_empty());
        let off = off_info(&json!({ "status": 1, "product": { "nutriscore_grade": "b", "nova_group": 4, "ingredients_text": "milk", "additives_tags": ["en:e330"], "nutriments": { "fat_100g": 3.2, "salt_100g": "x" } } }), "123").unwrap();
        assert_eq!(off, json!({ "nutriscore": "B", "nova_group": 4, "ingredients": "milk", "additives": ["e330"], "per_100g": { "fat_g": 3.2 }, "url": "https://world.openfoodfacts.org/product/123" }));
        assert_eq!(off_info(&json!({ "status": 0 }), "1"), None);
    }

    #[tokio::test]
    async fn product_details_fetches_merges_and_caches() {
        let db = Db::memory();
        let p = Product {
            store: "parma".into(),
            store_id: "x".into(),
            name: "Կաթ".into(),
            category: None,
            price: 500.0,
            qty: None,
            unit: None,
            unit_price: None,
            fat: None,
            url: Some("https://parma.am/hy/product/product?slug=x".into()),
            scraped_at: "2026-11-11T00:00:00Z".into(),
        };
        let page = "<div class=\"ingredients\">Բաղադրություն՝ կովի կաթ:Սպիտակուցներ 100գ - 3</div><p class=\"description-item\"><span>Բրենդ:</span><a>Բոնիլատ</a></p>";
        let d = product_details_with(&db, &p, &getter_fn(move |_| Ok(page.to_string()))).await;
        let keys: Vec<&str> = d.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["store", "store_id", "name", "url", "fetched_at", "description", "brand", "ingredients", "nutrition_per_100g"]);
        assert_eq!(d["nutrition_per_100g"], json!({ "protein_g": 3 }));
        let again = product_details_with(&db, &p, &getter_fn(|_| Err(anyhow::anyhow!("offline")))).await;
        assert_eq!(again, d);
        let other = Product { store: "sas".into(), store_id: "y".into(), ..p.clone() };
        let failed = product_details_with(&db, &other, &getter_fn(|u| Err(anyhow::anyhow!("HTTP 500 {u}")))).await;
        assert_eq!(failed["error"], json!("store page unavailable: HTTP 500 https://parma.am/hy/product/product?slug=x"));
        let none = product_details_with(&db, &Product { store: "carrefour".into(), ..p }, &default_getter()).await;
        assert_eq!(none["error"], json!("no product page"));
    }
}
