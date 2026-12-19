use super::text::{brand_key, extract_brand, latinize, utf16_len};
use crate::db::{Db, Product};
use crate::units::normalize;
use regex::Regex;
use rusqlite::Connection;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

const SCRIPT_ARMENIAN: u8 = 0;
const SCRIPT_CYRILLIC: u8 = 1;
const SCRIPT_LATIN: u8 = 2;
const NO_BRAND: u32 = u32::MAX;
const CACHE_TTL: Duration = Duration::from_secs(60);

const STOP: [&str; 20] = ["the", "a", "an", "of", "and", "or", "for", "with", "in", "и", "с", "для", "в", "из", "և", "ու", "հետ", "brand", "бренд", "product"];
const STOP_EXTRA: &str = "buy";

static WORD_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}\p{N}]+\.?").unwrap());

fn script_of(w: &str) -> u8 {
    if w.chars().any(|c| ('\u{0530}'..='\u{058F}').contains(&c)) {
        SCRIPT_ARMENIAN
    } else if w.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c)) {
        SCRIPT_CYRILLIC
    } else {
        SCRIPT_LATIN
    }
}

fn is_with_suffix(w: &str) -> bool {
    w.ends_with("ով")
}

fn is_stop(w: &str) -> bool {
    w == STOP_EXTRA || STOP.contains(&w)
}

fn is_plain_number(w: &str) -> bool {
    !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit())
}

struct QueryWord {
    w: String,
    lat: String,
    w16: usize,
    lat16: usize,
    script: u8,
}

impl QueryWord {
    fn new(w: &str) -> QueryWord {
        let lat = latinize(w);
        QueryWord { w16: utf16_len(w), lat16: utf16_len(&lat), script: script_of(w), w: w.to_string(), lat }
    }
}

fn split_words(name: &str) -> Vec<(String, bool)> {
    let lowered = normalize(name).to_lowercase();
    WORD_RE
        .find_iter(&lowered)
        .map(|m| {
            let s = m.as_str();
            match s.strip_suffix('.') {
                Some(w) => (w.to_string(), true),
                None => (s.to_string(), false),
            }
        })
        .collect()
}

struct VocabWord {
    w: (u32, u32),
    lat: (u32, u32),
    w16: u16,
    lat16: u16,
    script: u8,
    abbr: bool,
    with_x: bool,
}

struct Catalogue {
    _keep_alive: Db,
    conn_addr: usize,
    sig: (i64, Option<String>),
    products: Vec<Arc<Product>>,
    word_start: Vec<u32>,
    word_ids: Vec<u32>,
    brands: Vec<u32>,
    brand_ids: HashMap<Box<str>, u32>,
    vocab: Vec<VocabWord>,
    arena: String,
}

impl Catalogue {
    fn text(&self, span: (u32, u32)) -> &str {
        &self.arena[span.0 as usize..(span.0 + span.1) as usize]
    }

    fn ids(&self, entry: usize) -> &[u32] {
        &self.word_ids[self.word_start[entry] as usize..self.word_start[entry + 1] as usize]
    }

    fn word_matches(&self, q: &QueryWord, n: &VocabWord) -> bool {
        let nw = self.text(n.w);
        let slack = if q.w16 >= 4 { 4 } else { 2 };
        if nw.starts_with(q.w.as_str()) && (n.w16 as usize) - q.w16 <= slack {
            return true;
        }
        if q.script == n.script {
            return n.abbr && n.w16 >= 3 && q.w.starts_with(nw);
        }
        let slack = if q.script == SCRIPT_LATIN { 1 } else { 2 };
        self.text(n.lat).starts_with(q.lat.as_str()) && (n.lat16 as usize) - q.lat16 <= slack
    }

    fn matching_set(&self, q: &QueryWord) -> WordSet {
        let mut set = WordSet::new(self.vocab.len());
        for (i, n) in self.vocab.iter().enumerate() {
            if self.word_matches(q, n) {
                set.insert(i);
            }
        }
        set
    }
}

struct WordSet {
    bits: Vec<u64>,
}

impl WordSet {
    fn new(n: usize) -> WordSet {
        WordSet { bits: vec![0; n.div_ceil(64)] }
    }
    fn insert(&mut self, i: usize) {
        self.bits[i >> 6] |= 1 << (i & 63);
    }
    fn has(&self, i: u32) -> bool {
        let i = i as usize;
        self.bits[i >> 6] & (1 << (i & 63)) != 0
    }
}

fn conn_addr(db: &Db) -> usize {
    let guard = db.conn();
    &*guard as *const Connection as usize
}

fn signature(conn: &Connection) -> (i64, Option<String>) {
    conn.prepare_cached("SELECT count(*) n, max(scraped_at) m FROM products")
        .and_then(|mut st| st.query_row([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?))))
        .unwrap_or((0, None))
}

fn build(db: &Db, conn_addr: usize, sig: (i64, Option<String>), conn: &Connection) -> Catalogue {
    let mut products: Vec<Arc<Product>> = Vec::new();
    if let Ok(mut st) = conn.prepare_cached("SELECT * FROM products") {
        if let Ok(rows) = st.query_map([], Product::from_row) {
            products = rows.filter_map(Result::ok).map(Arc::new).collect();
        }
    }
    let mut arena = String::new();
    let mut vocab: Vec<VocabWord> = Vec::new();
    let mut index: HashMap<(Box<str>, bool), u32> = HashMap::new();
    let mut brand_ids: HashMap<Box<str>, u32> = HashMap::new();
    let mut word_start = Vec::with_capacity(products.len() + 1);
    let mut word_ids = Vec::with_capacity(products.len() * 6);
    let mut brands = Vec::with_capacity(products.len());
    word_start.push(0u32);
    for p in &products {
        let brand = match brand_key(extract_brand(&p.name).as_deref()) {
            Some(k) => {
                let next = brand_ids.len() as u32;
                *brand_ids.entry(k.into_boxed_str()).or_insert(next)
            }
            None => NO_BRAND,
        };
        brands.push(brand);
        for (w, abbr) in split_words(&p.name) {
            let key = (w.into_boxed_str(), abbr);
            let id = match index.get(&key) {
                Some(&id) => id,
                None => {
                    let w = &*key.0;
                    let lat = latinize(w);
                    let ws = arena.len() as u32;
                    arena.push_str(w);
                    let ls = arena.len() as u32;
                    arena.push_str(&lat);
                    vocab.push(VocabWord {
                        w: (ws, w.len() as u32),
                        lat: (ls, lat.len() as u32),
                        w16: utf16_len(w).min(u16::MAX as usize) as u16,
                        lat16: utf16_len(&lat).min(u16::MAX as usize) as u16,
                        script: script_of(w),
                        abbr,
                        with_x: is_with_suffix(w),
                    });
                    let id = (vocab.len() - 1) as u32;
                    index.insert(key, id);
                    id
                }
            };
            word_ids.push(id);
        }
        word_start.push(word_ids.len() as u32);
    }
    arena.shrink_to_fit();
    word_ids.shrink_to_fit();
    brand_ids.shrink_to_fit();
    Catalogue { _keep_alive: db.clone(), conn_addr, sig, products, word_start, word_ids, brands, brand_ids, vocab, arena }
}

static CACHE: Mutex<Option<(Instant, Arc<Catalogue>)>> = Mutex::new(None);

fn catalogue(db: &Db) -> Arc<Catalogue> {
    let addr = conn_addr(db);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, cat)) = cache.as_ref() {
        if cat.conn_addr == addr && at.elapsed() < CACHE_TTL {
            return cat.clone();
        }
    }
    let conn = db.conn();
    let sig = signature(&conn);
    if let Some((at, cat)) = cache.as_mut() {
        if cat.conn_addr == addr && cat.sig == sig {
            *at = Instant::now();
            return cat.clone();
        }
    }
    let previous = cache.take();
    drop(previous);
    let cat = Arc::new(build(db, addr, sig, &conn));
    drop(conn);
    *cache = Some((Instant::now(), cat.clone()));
    cat
}

pub fn invalidate_catalogue() {
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).take();
}

pub fn warm_up(db: &Db) {
    catalogue(db);
}

pub struct CatalogueProducts(Arc<Catalogue>);

impl std::ops::Deref for CatalogueProducts {
    type Target = [Arc<Product>];
    fn deref(&self) -> &[Arc<Product>] {
        &self.0.products
    }
}

pub fn catalogue_products(db: &Db) -> CatalogueProducts {
    CatalogueProducts(catalogue(db))
}

#[derive(Debug, Clone)]
pub struct FreeHit {
    pub p: Arc<Product>,
    pub score: f64,
}

#[derive(Debug, Clone, Default)]
pub struct FreeQuery {
    pub names: Vec<String>,
    pub brand: Option<String>,
    pub stores: Option<Vec<String>>,
    pub max_price: Option<f64>,
}

pub fn per_unit(p: &Product) -> f64 {
    p.unit_price.unwrap_or(p.price)
}

pub fn search_free(db: &Db, q: &FreeQuery) -> Vec<FreeHit> {
    let cat = catalogue(db);
    let phrases: Vec<Vec<WordSet>> = q
        .names
        .iter()
        .map(|n| split_words(n).into_iter().filter(|(w, _)| !is_stop(w) && !is_plain_number(w)).collect::<Vec<_>>())
        .filter(|p| !p.is_empty())
        .map(|p| p.iter().map(|(w, _)| cat.matching_set(&QueryWord::new(w))).collect())
        .collect();
    let brand = q.brand.as_deref().filter(|b| !b.is_empty());
    let bk = brand.and_then(|b| brand_key(Some(b)));
    let bk_id = bk.as_deref().map(|k| cat.brand_ids.get(k).copied().unwrap_or(NO_BRAND - 1));
    let brand_words: Vec<WordSet> = brand.map(|b| split_words(b).iter().map(|(w, _)| cat.matching_set(&QueryWord::new(w))).collect()).unwrap_or_default();
    if phrases.is_empty() && bk.is_none() {
        return Vec::new();
    }
    let stores = q.stores.as_ref().filter(|s| !s.is_empty());
    let max_price = q.max_price.filter(|m| *m != 0.0 && !m.is_nan());

    let mut hits: Vec<FreeHit> = Vec::new();
    for (e, p) in cat.products.iter().enumerate() {
        if let Some(stores) = stores {
            if !stores.iter().any(|s| *s == p.store) {
                continue;
            }
        }
        if max_price.is_some_and(|m| p.price > m) {
            continue;
        }
        let ids = cat.ids(e);
        let mut brand_ok = false;
        if brand.is_some() {
            brand_ok = bk_id.is_some_and(|b| cat.brands[e] == b) || (!brand_words.is_empty() && brand_words.iter().all(|s| ids.iter().any(|&id| s.has(id))));
            if !brand_ok {
                continue;
            }
        }
        let mut best: f64 = if phrases.is_empty() { 0.0 } else { -1.0 };
        let mut others = 0u32;
        for ph in &phrases {
            let mut found = 0usize;
            let mut credit = 0.0f64;
            let mut lead = false;
            for set in ph {
                let Some(i) = ids.iter().position(|&id| set.has(id)) else { continue };
                let with_x = cat.vocab[ids[i] as usize].with_x;
                found += 1;
                credit += if with_x { 0.5 } else { 1.0 };
                if i < 2 && !with_x {
                    lead = true;
                }
            }
            if found < 1.max(ph.len().saturating_sub(1)) {
                continue;
            }
            let len = ph.len() as f64;
            let s = credit / len + if credit == len { 0.5 } else { 0.0 } + if lead { 0.3 } else { 0.0 };
            if best >= 0.0 {
                others += 1;
            }
            best = best.max(s);
        }
        if best < 0.0 && !brand_ok {
            continue;
        }
        let score = if best < 0.0 { 0.5 } else { best + 0.25 * others as f64 + if brand_ok { 1.0 } else { 0.0 } };
        hits.push(FreeHit { p: p.clone(), score });
    }
    hits.sort_by(|a, b| {
        let by_score = b.score - a.score;
        if by_score != 0.0 && !by_score.is_nan() {
            return if by_score > 0.0 { Ordering::Greater } else { Ordering::Less };
        }
        per_unit(&a.p).partial_cmp(&per_unit(&b.p)).unwrap_or(Ordering::Equal)
    });
    hits
}

pub fn top_tier(hits: Vec<FreeHit>, within: f64) -> Vec<FreeHit> {
    let Some(first) = hits.first() else { return hits };
    let floor = first.score - within;
    hits.into_iter().filter(|h| h.score >= floor).collect()
}

pub const DEFAULT_TIER: f64 = 0.3;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matching::search::tests::{db_with, p};

    fn cocoa_db() -> Db {
        db_with(&[
            p("yerevancity", "Կակաո «Բոնիլատ» 1.5% 0.275լ", 205.0),
            p("parma", "Կակաո «Բոնիլատ» 275մլ", 310.0),
            p("sas", "Պուդինգ պանա-կոտա կակաոյով «Valsoia» 230գ", 900.0),
            p("yerevancity", "Կաթնային ըմպ. «Երեմյան» կակաո 1.5% 330գր", 350.0),
            p("yerevancity", "Պաստառ ինքնակպչուն", 290.0),
            p("yerevancity", "Մակարոն-փետուր «Պաստա Զառա» 500գր", 740.0),
            p("parma", "Կաթ «Բոնիլատ» 1լ", 600.0),
        ])
    }

    fn query(names: &[&str], brand: Option<&str>) -> FreeQuery {
        FreeQuery { names: names.iter().map(|s| s.to_string()).collect(), brand: brand.map(str::to_string), ..Default::default() }
    }

    fn names(h: &[FreeHit]) -> Vec<String> {
        h.iter().map(|x| x.p.name.clone()).collect()
    }

    #[test]
    fn matches_across_scripts_and_brand_spellings_product_before_with_x() {
        let db = cocoa_db();
        let h = names(&search_free(&db, &query(&["cocoa", "կակաո", "какао"], None)));
        assert_eq!(&h[..2], ["Կակաո «Բոնիլատ» 1.5% 0.275լ", "Կակաո «Բոնիլատ» 275մլ"]);
        assert!(h.last().unwrap().contains("Պուդինգ"));
        assert_eq!(top_tier(search_free(&db, &query(&["cocoa", "կակաո"], Some("Bonilat"))), DEFAULT_TIER).len(), 2);
        assert_eq!(search_free(&db, &query(&["cocoa"], Some("Bonilat"))).len(), 3);
        assert!(names(&search_free(&db, &query(&["kakao"], None))).contains(&"Կակաո «Բոնիլատ» 275մլ".to_string()));
    }

    #[test]
    fn expands_store_abbreviations_and_prefers_agreement_across_languages() {
        let db = cocoa_db();
        assert!(names(&search_free(&db, &query(&["ըմպելիք"], None))).contains(&"Կաթնային ըմպ. «Երեմյան» կակաո 1.5% 330գր".to_string()));
        assert!(names(&search_free(&db, &query(&["pasta", "մակարոն", "макароны"], None)))[0].contains("Մակարոն"));
    }

    fn resident_mb() -> String {
        let out = std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {}", std::process::id()), "/FO", "CSV", "/NH"]).output();
        out.map(|o| String::from_utf8_lossy(&o.stdout).trim().rsplit("\",\"").next().unwrap_or("").trim_matches('"').to_string()).unwrap_or_default()
    }

    #[test]
    #[ignore]
    fn benchmark_against_a_real_catalogue() {
        use crate::matching::basket::{plan_basket, BasketItem, Trip};
        use crate::matching::browse::{find_rows, group_by_brand, FindOpts};
        use crate::matching::search::js_to_fixed;
        let path = std::env::var("CORRO_BENCH_DB").expect("CORRO_BENCH_DB");
        let db = Db::open(std::path::Path::new(&path)).unwrap();
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let queries = vec![
            FreeQuery { names: s(&["warmup"]), ..Default::default() },
            FreeQuery { names: s(&["cocoa", "կակաո", "какао"]), ..Default::default() },
            FreeQuery { names: s(&["milk", "կաթ", "молоко"]), ..Default::default() },
            FreeQuery { names: s(&["pasta", "մակարոն", "макароны"]), ..Default::default() },
            FreeQuery { names: s(&["chocolate", "շոկոլադ", "шоколад"]), brand: Some("Alpen Gold".into()), ..Default::default() },
            FreeQuery { names: s(&["kakao"]), ..Default::default() },
            FreeQuery { names: s(&["ըմպելիք"]), ..Default::default() },
            FreeQuery { names: s(&["cheese", "պանիր", "сыр"]), max_price: Some(2000.0), ..Default::default() },
            FreeQuery { names: s(&["coca cola", "կոկա կոլա", "кока кола"]), stores: Some(s(&["sas", "parma"])), ..Default::default() },
            FreeQuery { names: vec![], brand: Some("Bonilat".into()), ..Default::default() },
        ];
        let t = Instant::now();
        search_free(&db, &queries[0]);
        let build = t.elapsed();
        let mut lines = Vec::new();
        let mut total = Duration::ZERO;
        for q in &queries {
            let t = Instant::now();
            let h = search_free(&db, q);
            total += t.elapsed();
            lines.push(format!("Q {:?} n={} tier={}", q.names, h.len(), top_tier(h.clone(), DEFAULT_TIER).len()));
            for x in h.iter().take(12) {
                lines.push(format!("  {}:{} {}", x.p.store, x.p.store_id, js_to_fixed(x.score, 4)));
            }
        }
        for q in ["eggs", "milk", "cocoa drink", "yogurt"] {
            let names = if q == "cocoa drink" { s(&["կակաո"]) } else { vec![] };
            let r = find_rows(&db, q, &names, &FindOpts::default());
            let g = group_by_brand(&r.rows);
            let gs: Vec<String> = g.iter().take(8).map(|x| format!("{}/{}/{}:{}", x.brand, x.products, x.cheapest.store, x.cheapest.store_id)).collect();
            lines.push(format!("F {} typed={} n={} groups={}", q, r.typed, r.rows.len(), gs.join(",")));
        }
        let item = |text: &str, qty: Option<f64>, names: Option<Vec<String>>| BasketItem { text: text.into(), qty, opts: None, names };
        let t = Instant::now();
        let plan = plan_basket(&db, &[item("milk", Some(2.0), None), item("oil", None, None), item("eggs", Some(10.0), None), item("cocoa", None, Some(s(&["կակաո"]))), item("unobtainium", None, None)], None, Trip::PerExtraStore(300.0));
        let plan_time = t.elapsed();
        let split = plan.split.as_ref().map(|sp| {
            let by: Vec<String> = sp.by_item.iter().map(|b| format!("{}:{}x{}", b.pick.store, b.pick.product.store_id, b.pick.packs)).collect();
            serde_json::json!({ "total": crate::matching::types::js_number(sp.total), "stores": sp.stores, "by": by })
        });
        lines.push(format!(
            "P stores={} split={} saving={} asOf={} unmatched={}",
            serde_json::to_string(&plan.stores).unwrap(),
            split.map_or("null".to_string(), |v| v.to_string()),
            plan.saving_vs_single.map_or("null".to_string(), |v| v.to_string()),
            plan.as_of.unwrap_or_default(),
            plan.unmatched.join(",")
        ));
        std::fs::write(std::env::var("CORRO_BENCH_OUT").unwrap_or_else(|_| "bench-rust.txt".into()), lines.join("\n") + "\n").unwrap();
        eprintln!("RUST build_ms={} queries_ms={:.1} plan_basket_ms={:.1} mem={}", build.as_millis(), total.as_secs_f64() * 1000.0, plan_time.as_secs_f64() * 1000.0, resident_mb());
    }

    #[test]
    fn plan_basket_handles_any_product() {
        use crate::matching::basket::{plan_basket, BasketItem, Trip};
        use crate::matching::search::SearchOpts;
        let db = cocoa_db();
        let item = BasketItem { text: "cocoa".into(), qty: Some(2.0), opts: Some(SearchOpts::brand("Bonilat")), names: Some(vec!["կակաո".into()]) };
        let plan = plan_basket(&db, &[item], None, Trip::PerExtraStore(0.0));
        assert!(plan.unmatched.is_empty());
        let best = plan.best_single.unwrap();
        assert_eq!(best.store, "yerevancity");
        assert_eq!(best.total, 410.0);
    }
}
