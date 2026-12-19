use anyhow::Result;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone)]
pub struct Db(Arc<Mutex<Connection>>);

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let c = Connection::open(path)?;
        c.busy_timeout(std::time::Duration::from_millis(15000))?;
        c.pragma_update(None, "journal_mode", "WAL")?;
        init(&c)?;
        Ok(Db(Arc::new(Mutex::new(c))))
    }
    pub fn open_default() -> Result<Db> {
        Db::open(&crate::config::db_path())
    }
    pub fn memory() -> Db {
        let c = Connection::open_in_memory().expect("sqlite memory");
        init(&c).expect("schema");
        Db(Arc::new(Mutex::new(c)))
    }
    pub fn conn(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS products (
  store TEXT NOT NULL, store_id TEXT NOT NULL, name TEXT NOT NULL, category TEXT,
  price INTEGER NOT NULL, qty REAL, unit TEXT, unit_price INTEGER, fat REAL, url TEXT,
  scraped_at TEXT NOT NULL, PRIMARY KEY (store, store_id)
);
CREATE INDEX IF NOT EXISTS idx_products_name ON products(name);
CREATE TABLE IF NOT EXISTS rates (
  provider TEXT NOT NULL, name TEXT NOT NULL, kind TEXT NOT NULL, currency TEXT NOT NULL, channel TEXT NOT NULL,
  buy REAL, sell REAL, updated_at TEXT, scraped_at TEXT NOT NULL,
  PRIMARY KEY (provider, kind, currency, channel)
);
CREATE TABLE IF NOT EXISTS rate_snapshots (
  provider TEXT NOT NULL, kind TEXT NOT NULL, currency TEXT NOT NULL, channel TEXT NOT NULL,
  buy REAL, sell REAL, scraped_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_snap ON rate_snapshots(currency, channel, scraped_at);
CREATE TABLE IF NOT EXISTS branches (
  store TEXT NOT NULL, branch_id TEXT NOT NULL, name TEXT NOT NULL, address TEXT,
  lat REAL NOT NULL, lon REAL NOT NULL, hours TEXT, phone TEXT, kind TEXT NOT NULL DEFAULT 'supermarket',
  scraped_at TEXT NOT NULL, PRIMARY KEY (store, branch_id)
);
CREATE TABLE IF NOT EXISTS org_branches (
  provider TEXT NOT NULL, kind TEXT NOT NULL, branch_id TEXT NOT NULL, name TEXT NOT NULL, address TEXT, city TEXT,
  lat REAL NOT NULL, lon REAL NOT NULL, phone TEXT, round_the_clock INTEGER NOT NULL DEFAULT 0, hours_json TEXT,
  scraped_at TEXT NOT NULL, PRIMARY KEY (provider, kind, branch_id)
);
CREATE INDEX IF NOT EXISTS idx_orgb_provider ON org_branches(provider, kind);
CREATE TABLE IF NOT EXISTS geo_cache (query TEXT PRIMARY KEY, lat REAL, lon REAL, label TEXT, fetched_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS company_cache (id TEXT PRIMARY KEY, json TEXT NOT NULL, fetched_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS web_cache (key TEXT PRIMARY KEY, json TEXT NOT NULL, fetched_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS tts_cache (key TEXT PRIMARY KEY, audio BLOB NOT NULL, created_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS taxi_quotes (
  id INTEGER PRIMARY KEY AUTOINCREMENT, at TEXT NOT NULL, class TEXT NOT NULL, km REAL NOT NULL, km_out REAL NOT NULL, minutes REAL NOT NULL,
  hour INTEGER, dow INTEGER, base_amd INTEGER NOT NULL, price_amd INTEGER NOT NULL, source TEXT NOT NULL DEFAULT 'user', traffic TEXT
);
CREATE TABLE IF NOT EXISTS product_details (store TEXT NOT NULL, store_id TEXT NOT NULL, json TEXT NOT NULL, fetched_at TEXT NOT NULL, PRIMARY KEY (store, store_id));
CREATE TABLE IF NOT EXISTS cba_rates (
  currency TEXT NOT NULL, date TEXT NOT NULL, rate REAL NOT NULL, scraped_at TEXT NOT NULL,
  PRIMARY KEY (currency, date)
);
CREATE TABLE IF NOT EXISTS job_runs (
  id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, via TEXT NOT NULL,
  started_ms INTEGER NOT NULL, ended_ms INTEGER NOT NULL, ok INTEGER NOT NULL, summary TEXT NOT NULL DEFAULT ''
);";

fn columns(c: &Connection, table: &str) -> Result<Vec<String>> {
    let mut st = c.prepare(&format!("PRAGMA table_info({table})"))?;
    let v = st.query_map([], |r| r.get::<_, String>(1))?.collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

fn init(c: &Connection) -> Result<()> {
    let cols = columns(c, "rates")?;
    if !cols.is_empty() && !cols.iter().any(|n| n == "channel") {
        c.execute_batch("DROP TABLE rates")?;
    }
    c.execute_batch(SCHEMA)?;
    let tq = columns(c, "taxi_quotes")?;
    if !tq.is_empty() && !tq.iter().any(|n| n == "traffic") {
        c.execute_batch("ALTER TABLE taxi_quotes ADD COLUMN traffic TEXT")?;
    }
    Ok(())
}

pub fn js_number(n: f64) -> serde_json::Value {
    if n.is_finite() && n == n.trunc() && n.abs() < 9_007_199_254_740_992.0 {
        serde_json::Value::from(n as i64)
    } else {
        serde_json::Value::from(n)
    }
}

fn ser_num<S: serde::Serializer>(n: &f64, s: S) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(&js_number(*n), s)
}

fn ser_opt_num<S: serde::Serializer>(n: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(&n.map(js_number), s)
}

pub fn now() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn now_ms() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Product {
    pub store: String,
    pub store_id: String,
    pub name: String,
    pub category: Option<String>,
    #[serde(serialize_with = "ser_num")]
    pub price: f64,
    #[serde(serialize_with = "ser_opt_num")]
    pub qty: Option<f64>,
    pub unit: Option<String>,
    #[serde(serialize_with = "ser_opt_num")]
    pub unit_price: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub fat: Option<f64>,
    pub url: Option<String>,
    pub scraped_at: String,
}

impl Product {
    pub fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Product> {
        Ok(Product {
            store: r.get("store")?,
            store_id: r.get("store_id")?,
            name: r.get("name")?,
            category: r.get("category")?,
            price: r.get::<_, f64>("price")?,
            qty: r.get("qty")?,
            unit: r.get("unit")?,
            unit_price: r.get::<_, Option<f64>>("unit_price")?,
            fat: r.get("fat")?,
            url: r.get("url")?,
            scraped_at: r.get("scraped_at")?,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Rate {
    pub provider: String,
    pub name: String,
    pub kind: String,
    pub currency: String,
    pub channel: String,
    #[serde(serialize_with = "ser_opt_num")]
    pub buy: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub sell: Option<f64>,
    pub updated_at: Option<String>,
    pub scraped_at: String,
}

impl Rate {
    pub fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Rate> {
        Ok(Rate {
            provider: r.get("provider")?,
            name: r.get("name")?,
            kind: r.get("kind")?,
            currency: r.get("currency")?,
            channel: r.get("channel")?,
            buy: r.get("buy")?,
            sell: r.get("sell")?,
            updated_at: r.get("updated_at")?,
            scraped_at: r.get("scraped_at")?,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Branch {
    pub store: String,
    pub branch_id: String,
    pub name: String,
    pub address: Option<String>,
    #[serde(serialize_with = "ser_num")]
    pub lat: f64,
    #[serde(serialize_with = "ser_num")]
    pub lon: f64,
    pub hours: Option<String>,
    pub phone: Option<String>,
    pub kind: String,
    pub scraped_at: String,
}

impl Branch {
    pub fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Branch> {
        Ok(Branch {
            store: r.get("store")?,
            branch_id: r.get("branch_id")?,
            name: r.get("name")?,
            address: r.get("address")?,
            lat: r.get("lat")?,
            lon: r.get("lon")?,
            hours: r.get("hours")?,
            phone: r.get("phone")?,
            kind: r.get("kind")?,
            scraped_at: r.get("scraped_at")?,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct OrgBranch {
    pub provider: String,
    pub kind: String,
    pub branch_id: String,
    pub name: String,
    pub address: Option<String>,
    pub city: Option<String>,
    #[serde(serialize_with = "ser_num")]
    pub lat: f64,
    #[serde(serialize_with = "ser_num")]
    pub lon: f64,
    pub phone: Option<String>,
    pub round_the_clock: i64,
    pub hours_json: Option<String>,
    pub scraped_at: String,
}

impl OrgBranch {
    pub fn from_row(r: &rusqlite::Row) -> rusqlite::Result<OrgBranch> {
        Ok(OrgBranch {
            provider: r.get("provider")?,
            kind: r.get("kind")?,
            branch_id: r.get("branch_id")?,
            name: r.get("name")?,
            address: r.get("address")?,
            city: r.get("city")?,
            lat: r.get("lat")?,
            lon: r.get("lon")?,
            phone: r.get("phone")?,
            round_the_clock: r.get("round_the_clock")?,
            hours_json: r.get("hours_json")?,
            scraped_at: r.get("scraped_at")?,
        })
    }
}

pub fn upsert_products(db: &Db, rows: &[Product]) -> Result<()> {
    let mut c = db.conn();
    let tx = c.transaction()?;
    {
        let mut st = tx.prepare_cached(
            "INSERT INTO products(store,store_id,name,category,price,qty,unit,unit_price,fat,url,scraped_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
             ON CONFLICT(store,store_id) DO UPDATE SET name=excluded.name,category=excluded.category,
               price=excluded.price,qty=excluded.qty,unit=excluded.unit,unit_price=excluded.unit_price,
               fat=excluded.fat,url=excluded.url,scraped_at=excluded.scraped_at",
        )?;
        for r in rows {
            st.execute(params![r.store, r.store_id, r.name, r.category, r.price as i64, r.qty, r.unit, r.unit_price.map(|v| v as i64), r.fat, r.url, r.scraped_at])?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn upsert_rates(db: &Db, rows: &[Rate]) -> Result<()> {
    let mut c = db.conn();
    let tx = c.transaction()?;
    {
        let mut up = tx.prepare_cached(
            "INSERT INTO rates(provider,name,kind,currency,channel,buy,sell,updated_at,scraped_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
             ON CONFLICT(provider,kind,currency,channel) DO UPDATE SET name=excluded.name,buy=excluded.buy,
               sell=excluded.sell,updated_at=excluded.updated_at,scraped_at=excluded.scraped_at",
        )?;
        let mut snap = tx.prepare_cached("INSERT INTO rate_snapshots(provider,kind,currency,channel,buy,sell,scraped_at) VALUES(?1,?2,?3,?4,?5,?6,?7)")?;
        for r in rows {
            up.execute(params![r.provider, r.name, r.kind, r.currency, r.channel, r.buy, r.sell, r.updated_at, r.scraped_at])?;
            snap.execute(params![r.provider, r.kind, r.currency, r.channel, r.buy, r.sell, r.scraped_at])?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn upsert_branches(db: &Db, rows: &[Branch]) -> Result<()> {
    let mut c = db.conn();
    let tx = c.transaction()?;
    {
        let mut st = tx.prepare_cached(
            "INSERT INTO branches(store,branch_id,name,address,lat,lon,hours,phone,kind,scraped_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(store,branch_id) DO UPDATE SET name=excluded.name,address=excluded.address,lat=excluded.lat,lon=excluded.lon,
               hours=excluded.hours,phone=excluded.phone,kind=excluded.kind,scraped_at=excluded.scraped_at",
        )?;
        for r in rows {
            st.execute(params![r.store, r.branch_id, r.name, r.address, r.lat, r.lon, r.hours, r.phone, r.kind, r.scraped_at])?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn upsert_org_branches(db: &Db, rows: &[OrgBranch]) -> Result<()> {
    let mut c = db.conn();
    let tx = c.transaction()?;
    {
        let mut st = tx.prepare_cached(
            "INSERT OR REPLACE INTO org_branches(provider,kind,branch_id,name,address,city,lat,lon,phone,round_the_clock,hours_json,scraped_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
        )?;
        for r in rows {
            st.execute(params![r.provider, r.kind, r.branch_id, r.name, r.address, r.city, r.lat, r.lon, r.phone, r.round_the_clock, r.hours_json, r.scraped_at])?;
        }
    }
    tx.commit()?;
    Ok(())
}
