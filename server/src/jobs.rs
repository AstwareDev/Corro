use crate::db::Db;
use crate::scrapers;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const HOUR_MS: i64 = 3_600_000;
const RETRY_MS: i64 = 30 * 60_000;
const HISTORY_KEEP: i64 = 300;
const TICK: Duration = Duration::from_secs(30);

pub struct JobSpec {
    pub name: &'static str,
    pub label: &'static str,
    pub detail: &'static str,
    pub unit: &'static str,
    pub every_ms: i64,
    pub lane: &'static str,
    pub heavy: bool,
    pub fallback_sql: &'static str,
}

pub const JOBS: [JobSpec; 7] = [
    JobSpec {
        name: "rateam",
        label: "Exchange rates",
        detail: "Banks and exchange points on rate.am",
        unit: "quotes",
        every_ms: 3 * HOUR_MS,
        lane: "rateam",
        heavy: false,
        fallback_sql: "SELECT MAX(scraped_at) FROM rates",
    },
    JobSpec {
        name: "cba",
        label: "Central Bank rate",
        detail: "Official rates from the Central Bank of Armenia",
        unit: "rates",
        every_ms: 3 * HOUR_MS,
        lane: "cba",
        heavy: false,
        fallback_sql: "SELECT MAX(scraped_at) FROM cba_rates",
    },
    JobSpec {
        name: "branches",
        label: "Store locations",
        detail: "Parma, SAS Market and Yerevan City branches",
        unit: "locations",
        every_ms: 7 * 24 * HOUR_MS,
        lane: "branches",
        heavy: false,
        fallback_sql: "SELECT MAX(scraped_at) FROM branches",
    },
    JobSpec {
        name: "orgbranches",
        label: "Bank and exchange locations",
        detail: "Addresses and opening hours from rate.am",
        unit: "locations",
        every_ms: 7 * 24 * HOUR_MS,
        lane: "orgbranches",
        heavy: false,
        fallback_sql: "SELECT MAX(scraped_at) FROM org_branches",
    },
    JobSpec {
        name: "yerevancity",
        label: "Yerevan City catalogue",
        detail: "Every product on yerevan-city.am",
        unit: "products",
        every_ms: 3 * 24 * HOUR_MS,
        lane: "stores",
        heavy: true,
        fallback_sql: "SELECT MAX(scraped_at) FROM products WHERE store = 'yerevancity'",
    },
    JobSpec {
        name: "parma",
        label: "Parma catalogue",
        detail: "Every product on parma.am",
        unit: "products",
        every_ms: 3 * 24 * HOUR_MS,
        lane: "stores",
        heavy: true,
        fallback_sql: "SELECT MAX(scraped_at) FROM products WHERE store = 'parma'",
    },
    JobSpec {
        name: "sas",
        label: "SAS Market catalogue",
        detail: "Every product on sas.am",
        unit: "products",
        every_ms: 3 * 24 * HOUR_MS,
        lane: "stores",
        heavy: true,
        fallback_sql: "SELECT MAX(scraped_at) FROM products WHERE store = 'sas'",
    },
];

#[derive(Clone, Default)]
struct JobState {
    running: bool,
    last_start: Option<i64>,
    last_end: Option<i64>,
    last_ok: Option<bool>,
    last_summary: String,
    last_ms: Option<i64>,
    last_via: &'static str,
    runs: u32,
    fails: u32,
}

static STATE: LazyLock<Mutex<HashMap<&'static str, JobState>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static SCHEDULER_ON: AtomicBool = AtomicBool::new(false);
static SCHEDULER_SINCE: AtomicI64 = AtomicI64::new(0);

fn state() -> MutexGuard<'static, HashMap<&'static str, JobState>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn find(name: &str) -> Option<&'static JobSpec> {
    JOBS.iter().find(|j| j.name == name)
}

pub fn due(every_ms: i64, last_start: Option<i64>, last_ok: Option<bool>, now: i64) -> bool {
    let wait = if last_ok == Some(false) { every_ms.min(RETRY_MS) } else { every_ms };
    last_start.is_none_or(|t| now - t >= wait)
}

pub fn summarize(v: &Value, unit: &str) -> String {
    match v {
        Value::Number(n) => format!("{n} {unit}"),
        Value::String(s) => s.chars().take(160).collect(),
        other => crate::agent::tools::to_js_json(other).chars().take(160).collect(),
    }
}

pub async fn run_scraper(name: &str, db: &Db, args: Option<Vec<String>>) -> anyhow::Result<Value> {
    let out = match name {
        "parma" => scrapers::parma::run(db, args).await,
        "sas" => scrapers::sas::run(db, args).await,
        "yerevancity" => scrapers::yerevancity::run(db, args).await,
        "rateam" => scrapers::rateam::run(db, args).await,
        "cba" => scrapers::cba::run(db, args).await,
        "branches" => scrapers::branches::run(db, args).await,
        "orgbranches" => scrapers::orgbranches::run(db, args).await,
        _ => anyhow::bail!("unknown scraper {name}"),
    };
    crate::matching::freetext::invalidate_catalogue();
    out
}

pub fn scraper_names() -> Vec<&'static str> {
    JOBS.iter().map(|j| j.name).collect()
}

pub fn load_history(db: &Db) {
    let rows: Vec<(String, String, i64, i64, bool, String)> = {
        let c = db.conn();
        let Ok(mut st) = c.prepare("SELECT name, via, started_ms, ended_ms, ok, summary FROM job_runs ORDER BY id DESC LIMIT 400") else {
            return;
        };
        let Ok(it) = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, i64>(4)? != 0, r.get(5)?))) else {
            return;
        };
        it.filter_map(Result::ok).collect()
    };
    let mut fresh: HashMap<&'static str, JobState> = HashMap::new();
    for (name, via, started, ended, ok, summary) in rows {
        let Some(spec) = find(&name) else { continue };
        let s = fresh.entry(spec.name).or_default();
        s.runs += 1;
        if !ok {
            s.fails += 1;
        }
        if s.last_start.is_none() {
            s.last_start = Some(started);
            s.last_end = Some(ended);
            s.last_ok = Some(ok);
            s.last_summary = summary;
            s.last_ms = Some(ended - started);
            s.last_via = if via == "manual" { "manual" } else { "schedule" };
        }
    }
    for spec in &JOBS {
        let s = fresh.entry(spec.name).or_default();
        if s.last_start.is_none() {
            let stamp: Option<String> = db.conn().query_row(spec.fallback_sql, [], |r| r.get(0)).unwrap_or(None);
            if let Some(t) = stamp.and_then(|t| chrono::DateTime::parse_from_rfc3339(&t).ok()) {
                s.last_start = Some(t.timestamp_millis());
                s.last_end = Some(t.timestamp_millis());
                s.last_ok = Some(true);
                s.last_summary = "From the stored data".into();
            }
        }
    }
    let mut st = state();
    for (name, loaded) in fresh {
        let s = st.entry(name).or_default();
        if s.running {
            continue;
        }
        *s = loaded;
    }
}

pub fn history(db: &Db, limit: i64) -> Vec<Value> {
    let c = db.conn();
    let Ok(mut st) = c.prepare("SELECT name, via, started_ms, ended_ms, ok, summary FROM job_runs ORDER BY id DESC LIMIT ?1") else {
        return vec![];
    };
    let Ok(it) = st.query_map([limit.clamp(1, HISTORY_KEEP)], |r| {
        let name: String = r.get(0)?;
        Ok(json!({
            "name": name,
            "label": find(&name).map(|j| j.label).unwrap_or("Unknown job"),
            "via": r.get::<_, String>(1)?,
            "started": r.get::<_, i64>(2)?,
            "ended": r.get::<_, i64>(3)?,
            "ok": r.get::<_, i64>(4)? != 0,
            "summary": r.get::<_, String>(5)?,
        }))
    }) else {
        return vec![];
    };
    it.filter_map(Result::ok).collect()
}

pub fn scheduler_view() -> Value {
    let on = SCHEDULER_ON.load(Ordering::Relaxed);
    json!({"running": on, "since": if on { json!(SCHEDULER_SINCE.load(Ordering::Relaxed)) } else { Value::Null }, "tick_s": TICK.as_secs()})
}

pub fn view(now: i64) -> Vec<Value> {
    let scheduled = SCHEDULER_ON.load(Ordering::Relaxed);
    let st = state();
    JOBS.iter()
        .map(|spec| {
            let s = st.get(spec.name).cloned().unwrap_or_default();
            let next = if scheduled && !s.running {
                let wait = if s.last_ok == Some(false) { spec.every_ms.min(RETRY_MS) } else { spec.every_ms };
                Some(s.last_start.map_or(now, |t| (t + wait).max(now)))
            } else {
                None
            };
            json!({
                "name": spec.name,
                "label": spec.label,
                "detail": spec.detail,
                "every_ms": spec.every_ms,
                "heavy": spec.heavy,
                "lane": spec.lane,
                "running": s.running,
                "started": if s.running { json!(s.last_start) } else { Value::Null },
                "last_start": s.last_start,
                "last_end": s.last_end,
                "last_ok": s.last_ok,
                "last_summary": s.last_summary,
                "last_ms": s.last_ms,
                "via": s.last_via,
                "runs": s.runs,
                "fails": s.fails,
                "next": next,
            })
        })
        .collect()
}

pub fn publish_job(name: &str) {
    let now = now_ms();
    if let Some(v) = view(now).into_iter().find(|v| v["name"] == name) {
        crate::ops::publish("job", v);
    }
}

pub fn start(name: &str, via: &'static str) -> Result<(), String> {
    let spec = find(name).ok_or_else(|| "Unknown job".to_string())?;
    {
        let mut st = state();
        if let Some(busy) = JOBS.iter().find(|j| j.lane == spec.lane && st.get(j.name).is_some_and(|s| s.running)) {
            return Err(if busy.name == spec.name {
                format!("{} is already running.", spec.label)
            } else {
                format!("{} is running. Wait for it to finish.", busy.label)
            });
        }
        let s = st.entry(spec.name).or_default();
        s.running = true;
        s.last_start = Some(now_ms());
        s.last_via = via;
    }
    crate::ops::info("scheduler", format!("{} started ({})", spec.label, if via == "manual" { "run by hand" } else { "on schedule" }));
    publish_job(spec.name);
    tokio::spawn(run_tracked(spec, via));
    Ok(())
}

async fn run_tracked(spec: &'static JobSpec, via: &'static str) {
    let began = Instant::now();
    let started = state().get(spec.name).and_then(|s| s.last_start).unwrap_or_else(now_ms);
    let outcome: Result<String, String> = match Db::open_default() {
        Err(e) => Err(e.to_string()),
        Ok(db) => {
            let name = spec.name;
            match tokio::spawn(async move { run_scraper(name, &db, None).await }).await {
                Ok(Ok(v)) => Ok(summarize(&v, spec.unit)),
                Ok(Err(e)) => Err(e.to_string()),
                Err(e) => Err(format!("crashed: {e}")),
            }
        }
    };
    let ended = now_ms();
    let ms = began.elapsed().as_millis() as i64;
    let (ok, summary) = match &outcome {
        Ok(s) => (true, s.clone()),
        Err(e) => (false, e.chars().take(300).collect::<String>()),
    };
    {
        let mut st = state();
        let s = st.entry(spec.name).or_default();
        s.running = false;
        s.last_end = Some(ended);
        s.last_ok = Some(ok);
        s.last_summary = summary.clone();
        s.last_ms = Some(ms);
        s.runs += 1;
        if !ok {
            s.fails += 1;
        }
    }
    if let Ok(db) = Db::open_default() {
        let c = db.conn();
        let _ = c.execute("INSERT INTO job_runs (name, via, started_ms, ended_ms, ok, summary) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", rusqlite::params![spec.name, via, started, ended, ok as i64, summary]);
        let _ = c.execute("DELETE FROM job_runs WHERE id NOT IN (SELECT id FROM job_runs ORDER BY id DESC LIMIT ?1)", [HISTORY_KEEP]);
    }
    if ok {
        crate::ops::info("scheduler", format!("{} finished in {:.1} s: {}", spec.label, ms as f64 / 1000.0, summary));
    } else {
        crate::ops::error("scheduler", format!("{} failed after {:.1} s: {}", spec.label, ms as f64 / 1000.0, summary));
    }
    publish_job(spec.name);
}

pub async fn scheduler() -> anyhow::Result<()> {
    let db = Db::open_default()?;
    load_history(&db);
    SCHEDULER_SINCE.store(now_ms(), Ordering::Relaxed);
    SCHEDULER_ON.store(true, Ordering::Relaxed);
    crate::ops::info("scheduler", format!("started with {} jobs", JOBS.len()));
    let mut interval = tokio::time::interval(TICK);
    loop {
        interval.tick().await;
        let now = now_ms();
        for spec in &JOBS {
            let ready = {
                let st = state();
                let s = st.get(spec.name).cloned().unwrap_or_default();
                !s.running && due(spec.every_ms, s.last_start, s.last_ok, now)
            };
            if ready {
                let _ = start(spec.name, "schedule");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_is_due_after_its_interval_and_when_never_run() {
        let now = 10 * HOUR_MS;
        assert!(due(3 * HOUR_MS, None, None, now));
        assert!(!due(3 * HOUR_MS, Some(now - HOUR_MS), Some(true), now));
        assert!(due(3 * HOUR_MS, Some(now - 3 * HOUR_MS), Some(true), now));
    }

    #[test]
    fn a_failed_job_retries_after_thirty_minutes() {
        let now = 10 * HOUR_MS;
        assert!(!due(3 * HOUR_MS, Some(now - 10 * 60_000), Some(false), now));
        assert!(due(3 * HOUR_MS, Some(now - 31 * 60_000), Some(false), now));
        assert!(!due(3 * HOUR_MS, Some(now - 31 * 60_000), Some(true), now));
        assert!(due(10 * 60_000, Some(now - 10 * 60_000), Some(false), now));
    }

    #[test]
    fn summaries_name_the_unit_and_stay_short() {
        assert_eq!(summarize(&json!(1078), "quotes"), "1078 quotes");
        assert_eq!(summarize(&json!("done"), "quotes"), "done");
        assert!(summarize(&json!({"a": "x".repeat(500)}), "quotes").chars().count() <= 160);
    }

    #[test]
    fn every_job_has_a_unique_name_and_the_catalogue_crawls_share_a_lane() {
        let mut names: Vec<_> = JOBS.iter().map(|j| j.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), JOBS.len());
        let stores: Vec<_> = JOBS.iter().filter(|j| j.heavy).map(|j| j.lane).collect();
        assert_eq!(stores, ["stores", "stores", "stores"]);
        assert!(find("parma").is_some() && find("nope").is_none());
    }

    #[test]
    fn history_is_read_back_newest_first_and_fills_the_job_state() {
        let db = Db::memory();
        {
            let c = db.conn();
            c.execute("INSERT INTO job_runs (name, via, started_ms, ended_ms, ok, summary) VALUES ('cba', 'schedule', 1000, 2500, 1, '30 rates')", []).unwrap();
            c.execute("INSERT INTO job_runs (name, via, started_ms, ended_ms, ok, summary) VALUES ('cba', 'manual', 5000, 5400, 0, 'boom')", []).unwrap();
        }
        let h = history(&db, 10);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0]["summary"], "boom");
        assert_eq!(h[0]["label"], "Central Bank rate");
        assert_eq!(h[1]["ok"], true);
        load_history(&db);
        let v = view(10_000).into_iter().find(|v| v["name"] == "cba").unwrap();
        assert_eq!(v["runs"], 2);
        assert_eq!(v["fails"], 1);
        assert_eq!(v["last_ok"], false);
        assert_eq!(v["last_ms"], 400);
        assert_eq!(v["via"], "manual");
    }
}
