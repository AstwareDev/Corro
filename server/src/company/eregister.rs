use crate::db::{now, Db};
use crate::http::{self, Getter};
use anyhow::Result;
use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use regex::Regex;
use rusqlite::OptionalExtension;
use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::LazyLock;

const BASE: &str = "https://e-register.moj.am";
const TTL_MS: i64 = 24 * 3600_000;
const MONTH_MS: f64 = 30.44 * 86400_000.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompanyHit {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchResult {
    pub total: i64,
    pub hits: Vec<CompanyHit>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Company {
    pub id: String,
    pub name: String,
    pub status_text: String,
    pub status_kind: String,
    pub restricted: bool,
    pub restriction_note: Option<String>,
    pub registration_number: Option<String>,
    pub registration_date: Option<String>,
    pub registration_body: Option<String>,
    pub tax_id: Option<String>,
    pub address: Option<String>,
    pub declarations: Vec<String>,
    pub url: String,
    #[serde(rename = "fetched_at")]
    pub fetched_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Signal {
    pub level: String,
    pub text: String,
}

static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static NOT_AVAILABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\(The company name is not available in the current language\.?\)").unwrap());
static TOTAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Search results \(([0-9]+)\)").unwrap());
static COMPANY_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/companies/([0-9]+)").unwrap());
static DMY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([0-9]{2})-([0-9]{2})-([0-9]{4})$").unwrap());
static NO_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"no information recorded.*(liquidation|termination)").unwrap());
static LIQUIDATION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"liquidat|bankrupt").unwrap());
static TERMINATED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"terminat|ceased|dissolved").unwrap());

fn sel(s: &str) -> Selector {
    Selector::parse(s).unwrap()
}

fn clean(s: &str) -> String {
    let s = WS.replace_all(s, " ");
    NOT_AVAILABLE.replacen(&s, 1, "").trim().to_string()
}

fn text_of(e: ElementRef) -> String {
    e.text().collect()
}

fn search_params(pairs: &[(&str, &str)]) -> String {
    let enc = |s: &str| {
        let mut out = String::new();
        for b in s.bytes() {
            match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => out.push(b as char),
                b' ' => out.push('+'),
                _ => out.push_str(&format!("%{b:02X}")),
            }
        }
        out
    };
    pairs.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&")
}

pub fn parse_search(html: &str) -> SearchResult {
    let doc = Html::parse_document(html);
    let h2: String = doc.select(&sel("h2")).map(text_of).collect();
    let total = TOTAL.captures(&h2).and_then(|c| c[1].parse().ok()).unwrap_or(0);
    let hits = doc
        .select(&sel("article.company-search-result a[href^='/en/companies/']"))
        .filter_map(|a| {
            let id = COMPANY_ID.captures(a.value().attr("href").unwrap_or(""))?[1].to_string();
            let name: String = a.select(&sel("h4")).map(text_of).collect();
            Some(CompanyHit { id, name: clean(&name) })
        })
        .collect();
    SearchResult { total, hits }
}

fn iso_date(d: Option<&String>) -> Option<String> {
    let c = DMY.captures(d?)?;
    Some(format!("{}-{}-{}", &c[3], &c[2], &c[1]))
}

pub fn status_kind(text: &str) -> &'static str {
    let t = text.to_lowercase();
    if NO_END.is_match(&t) {
        "active"
    } else if LIQUIDATION.is_match(&t) {
        "liquidation"
    } else if TERMINATED.is_match(&t) {
        "terminated"
    } else {
        "unknown"
    }
}

pub fn parse_company(html: &str, id: &str) -> Option<Company> {
    let doc = Html::parse_document(html);
    let name = clean(&doc.select(&sel(".company-title h4")).next().map(text_of).unwrap_or_default());
    if name.is_empty() {
        return None;
    }
    let mut fields: HashMap<String, String> = HashMap::new();
    let dt = sel("dt");
    for dl in doc.select(&sel("dl.detail-list")) {
        for d in dl.select(&dt) {
            let key = clean(&text_of(d)).to_lowercase();
            if fields.contains_key(&key) {
                continue;
            }
            let next = d.next_siblings().find_map(ElementRef::wrap).filter(|e| e.value().name() == "dd");
            fields.insert(key, clean(&next.map(text_of).unwrap_or_default()));
        }
    }
    let status_text = fields.get("company status").cloned().unwrap_or_default();
    let restriction = clean(&doc.select(&sel(".company-blocked")).next().map(text_of).unwrap_or_default());
    let mut declarations: Vec<String> = doc.select(&sel(".company-declarations li a")).map(|a| clean(&text_of(a))).collect();
    declarations.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    Some(Company {
        id: id.to_string(),
        name,
        status_kind: status_kind(&status_text).to_string(),
        status_text,
        restricted: !restriction.is_empty(),
        restriction_note: (!restriction.is_empty()).then_some(restriction),
        registration_number: fields.get("registration number").cloned(),
        registration_date: iso_date(fields.get("registration date")),
        registration_body: fields.get("registration body").cloned(),
        tax_id: fields.get("tax id").cloned(),
        address: fields.get("address").cloned(),
        declarations,
        url: format!("{BASE}/en/companies/{id}"),
        fetched_at: now(),
    })
}

pub fn search_url(query: &str) -> String {
    format!("{BASE}/en/search/companies?{}", search_params(&[("query", query)]))
}

pub async fn search_companies(query: &str) -> Result<SearchResult> {
    search_companies_with(query, &http::default_getter()).await
}

pub async fn search_companies_with(query: &str, get: &Getter) -> Result<SearchResult> {
    Ok(parse_search(&get(search_url(query)).await?))
}

pub async fn get_company(db: &Db, id: &str) -> Result<Option<Company>> {
    get_company_with(db, id, &http::default_getter()).await
}

pub async fn get_company_with(db: &Db, id: &str, get: &Getter) -> Result<Option<Company>> {
    let row: Option<(String, String)> = db
        .conn()
        .prepare_cached("SELECT json, fetched_at FROM company_cache WHERE id=?1")?
        .query_row([id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    if let Some((body, fetched_at)) = row {
        let fresh = DateTime::parse_from_rfc3339(&fetched_at).is_ok_and(|at| Utc::now().timestamp_millis() - at.timestamp_millis() < TTL_MS);
        if fresh {
            return Ok(Some(serde_json::from_str(&body)?));
        }
    }
    let html = get(format!("{BASE}/en/companies/{id}")).await?;
    let c = parse_company(&html, id);
    if let Some(c) = &c {
        db.conn()
            .prepare_cached("INSERT OR REPLACE INTO company_cache(id,json,fetched_at) VALUES(?1,?2,?3)")?
            .execute(rusqlite::params![id, serde_json::to_string(c)?, c.fetched_at])?;
    }
    Ok(c)
}

fn date_ms(d: &str) -> f64 {
    NaiveDate::parse_from_str(d, "%Y-%m-%d").map(|n| n.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp_millis() as f64).unwrap_or(f64::NAN)
}

fn local_date_time_ms(d: &str) -> f64 {
    ["%Y-%m-%dT%H:%M", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M:%S%.f"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(d, f).ok())
        .and_then(|n| chrono::Local.from_local_datetime(&n).earliest())
        .map(|t| t.timestamp_millis() as f64)
        .or_else(|| DateTime::parse_from_rfc3339(d).ok().map(|t| t.timestamp_millis() as f64))
        .or_else(|| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok().map(|_| date_ms(d)))
        .unwrap_or(f64::NAN)
}

fn signal(level: &str, text: String) -> Signal {
    Signal { level: level.to_string(), text }
}

pub fn assess(c: &Company, today: DateTime<Utc>) -> Vec<Signal> {
    let mut out = vec![];
    match c.status_kind.as_str() {
        "active" => out.push(signal("ok", "Registered, and no liquidation or termination is recorded.".into())),
        "terminated" => out.push(signal("bad", "The register says this entity's activity is terminated.".into())),
        "liquidation" => out.push(signal("bad", format!("The register shows liquidation or bankruptcy: \"{}\"", c.status_text))),
        _ => out.push(signal("warn", format!("Unusual status in the register: \"{}\"", c.status_text))),
    }
    if c.restricted {
        let note = c.restriction_note.as_deref().unwrap_or("null");
        out.push(signal("warn", format!("The register flags: \"{note}\" (what exactly is restricted is not shown here).")));
    }
    if let Some(reg) = c.registration_date.as_deref().filter(|d| !d.is_empty()) {
        let now_ms = today.timestamp_millis() as f64;
        let months = (now_ms - date_ms(reg)) / MONTH_MS;
        if months < 12.0 {
            out.push(signal("warn", format!("Registered only {} month(s) ago ({reg}). New companies have no track record.", months.floor().max(0.0))));
        } else {
            out.push(signal("ok", format!("Registered since {reg} ({} year(s)).", (months / 12.0).floor())));
        }
        let last = c.declarations.last().filter(|d| !d.is_empty());
        let stale = match last {
            None => true,
            Some(l) => (now_ms - local_date_time_ms(&l.replacen(' ', "T", 1))) / MONTH_MS > 18.0,
        };
        if c.status_kind == "active" && months > 18.0 && stale {
            out.push(signal("warn", "No beneficial-owner declaration filed in the last 18 months; the filings may be out of date.".into()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::getter_fn;
    use std::sync::{Arc, Mutex};

    fn fx(name: &str) -> String {
        std::fs::read_to_string(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    fn today() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 11, 0, 0, 0).unwrap()
    }

    #[test]
    fn parses_search_results_and_cleans_names() {
        let r = parse_search(&fx("er_search.html"));
        assert_eq!(r.total, 4);
        assert_eq!(r.hits[0], CompanyHit { id: "37191802".into(), name: "\"UCOM\" CJSC".into() });
    }

    #[test]
    fn parses_an_active_company_with_restriction_and_declarations() {
        let c = parse_company(&fx("er_company_restricted.html"), "37191802").unwrap();
        assert_eq!(c.name, "\"UCOM\" CJSC");
        assert_eq!(c.status_kind, "active");
        assert!(c.restricted);
        assert_eq!(c.tax_id.as_deref(), Some("00024873"));
        assert_eq!(c.registration_number.as_deref(), Some("286.120.1110041"));
        assert_eq!(c.registration_date.as_deref(), Some("2020-01-15"));
        assert!(c.restriction_note.as_deref().unwrap().contains("Restriction is applied"));
        assert_eq!(c.declarations.len(), 5);
        assert!(c.address.as_deref().unwrap().contains("ԵՐԵՎԱՆ"));
    }

    #[test]
    fn recognises_active_vs_terminated_and_clean_companies() {
        let a = parse_company(&fx("er_company_active.html"), "53237674").unwrap();
        assert_eq!((a.status_kind.as_str(), a.restricted), ("active", false));
        let t = parse_company(&fx("er_company_terminated.html"), "39382259").unwrap();
        assert_eq!(t.status_kind, "terminated");
        assert_eq!(status_kind("In the process of liquidation"), "liquidation");
        assert_eq!(status_kind("something new"), "unknown");
        assert_eq!(parse_company("<html></html>", "1"), None);
    }

    fn base() -> Company {
        parse_company(&fx("er_company_active.html"), "53237674").unwrap()
    }

    #[test]
    fn ok_for_an_established_active_company() {
        assert!(assess(&base(), today()).iter().all(|s| s.level == "ok"));
    }

    #[test]
    fn bad_for_terminated_warn_for_restricted_and_brand_new() {
        assert_eq!(assess(&parse_company(&fx("er_company_terminated.html"), "39382259").unwrap(), today())[0].level, "bad");
        assert!(assess(&parse_company(&fx("er_company_restricted.html"), "37191802").unwrap(), today()).iter().any(|s| s.level == "warn" && s.text.contains("flags")));
        let fresh = Company { registration_date: Some("2026-09-01".into()), ..base() };
        assert!(assess(&fresh, today()).iter().any(|s| s.level == "warn" && s.text.contains("month")));
    }

    #[test]
    fn warns_when_declarations_are_stale() {
        let stale = Company { declarations: vec!["2023-01-01 10:00".into()], ..base() };
        assert!(assess(&stale, today()).iter().any(|s| s.text.contains("declaration")));
    }

    fn fake_site(pages: Vec<(&'static str, String)>) -> (Getter, Arc<Mutex<Vec<String>>>) {
        let fetched = Arc::new(Mutex::new(vec![]));
        let f = fetched.clone();
        let g = getter_fn(move |url| {
            f.lock().unwrap().push(url.to_string());
            pages.iter().find(|(k, _)| url.contains(k)).map(|(_, v)| v.clone()).ok_or_else(|| anyhow::anyhow!("unexpected url {url}"))
        });
        (g, fetched)
    }

    #[tokio::test]
    async fn search_then_details_are_cached_for_24h() {
        let db = Db::memory();
        let (g, fetched) = fake_site(vec![
            ("/search/companies", "<h2>Search results (1)</h2><article class=\"company-search-result\"><a href=\"/en/companies/37191802\"><h4>&quot;UCOM&quot; CJSC</h4></a></article>".into()),
            ("/companies/37191802", fx("er_company_restricted.html")),
        ]);
        let s = search_companies_with("Ucom", &g).await.unwrap();
        assert_eq!(s.total, 1);
        assert_eq!(s.hits[0].name, "\"UCOM\" CJSC");
        assert!(fetched.lock().unwrap()[0].ends_with("/en/search/companies?query=Ucom"));
        let c = get_company_with(&db, &s.hits[0].id, &g).await.unwrap().unwrap();
        assert!(assess(&c, Utc::now()).len() > 1);
        let n = fetched.lock().unwrap().len();
        let again = get_company_with(&db, "37191802", &g).await.unwrap().unwrap();
        assert_eq!(fetched.lock().unwrap().len(), n);
        assert_eq!(again, c);
    }

    #[tokio::test]
    async fn no_match_has_zero_total() {
        let (g, _) = fake_site(vec![("/search/companies", "<h2>Search results (0)</h2>".into())]);
        let s = search_companies_with("Acme Trading", &g).await.unwrap();
        assert_eq!((s.total, s.hits.len()), (0, 0));
        assert_eq!(search_url("\"UCOM\" CJSC"), "https://e-register.moj.am/en/search/companies?query=%22UCOM%22+CJSC");
    }
}
