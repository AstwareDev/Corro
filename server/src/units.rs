use fancy_regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Unit {
    L,
    #[serde(rename = "kg")]
    Kg,
    #[serde(rename = "pc")]
    Pc,
}

impl Unit {
    pub fn as_str(&self) -> &'static str {
        match self {
            Unit::L => "L",
            Unit::Kg => "kg",
            Unit::Pc => "pc",
        }
    }
    pub fn parse(s: &str) -> Option<Unit> {
        match s {
            "L" => Some(Unit::L),
            "kg" => Some(Unit::Kg),
            "pc" => Some(Unit::Pc),
            _ => None,
        }
    }
}

static SIZE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+(?:[.,]\d+)?)\s*(մլ|ml|мл|լ|l|л|գր|գ|g|гр|г|կգ|kg|кг)(?![\p{L}\p{N}_])").unwrap());
static COUNT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+)\s*(հատ|հտ|шт|pcs|pc)(?![\p{L}\p{N}_])").unwrap());
static FAT_RE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(\d(?:[.,]\d)?)\s*%").unwrap());

fn unit_of(s: &str) -> (Unit, f64) {
    match s {
        "մլ" | "ml" | "мл" => (Unit::L, 1e-3),
        "լ" | "l" | "л" => (Unit::L, 1.0),
        "գր" | "գ" | "g" | "гр" | "г" => (Unit::Kg, 1e-3),
        _ => (Unit::Kg, 1.0),
    }
}

pub fn normalize(name: &str) -> String {
    name.replace('\u{2024}', ".").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub qty: f64,
    pub unit: Unit,
}

pub fn parse_size(name: &str) -> Option<Size> {
    let norm = normalize(name).to_lowercase();
    let last = SIZE_RE.captures_iter(&norm).filter_map(|c| c.ok()).last();
    match last {
        Some(c) => {
            let (unit, mult) = unit_of(c.get(2).unwrap().as_str());
            let n: f64 = c.get(1).unwrap().as_str().replace(',', ".").parse().ok()?;
            Some(Size { qty: ((n * mult) * 1e4).round() / 1e4, unit })
        }
        None => {
            let c = COUNT_RE.captures_iter(&norm).filter_map(|c| c.ok()).last()?;
            Some(Size { qty: c.get(1).unwrap().as_str().parse().ok()?, unit: Unit::Pc })
        }
    }
}

pub fn parse_fat(name: &str) -> Option<f64> {
    let n = normalize(name);
    let c = FAT_RE.captures(&n)?;
    c.get(1)?.as_str().replace(',', ".").parse().ok()
}

pub fn unit_price(price: f64, qty: Option<f64>) -> Option<i64> {
    match qty {
        Some(q) if q != 0.0 => Some((price / q).round() as i64),
        _ => None,
    }
}

pub fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}
