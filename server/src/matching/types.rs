use super::text::{js_trim, utf16_len};
use crate::units::Unit;
use regex::Regex;
use serde::Serializer;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub struct ProductType {
    pub id: &'static str,
    pub unit: Unit,
    pub aliases: Vec<&'static str>,
    pub stems: Vec<&'static str>,
    pub also: Option<Vec<&'static str>>,
    pub exclude: Option<Vec<&'static str>>,
    pub min_qty: Option<f64>,
}

const SWEET_OR_ALT: [&str; 16] = ["շոկոլադ", "կակաո", "կոկոս", "նուշ", "սոյա", "վարսակ", "բրնձի", "խտացված", "չոր", "ըմպելիք", "կոկտեյլ", "պաղպաղակ", "աղանդեր", "թխվածք", "սուրճ", "թեյ"];

fn staple(id: &'static str, unit: Unit, aliases: &[&'static str], stems: &[&'static str], also: Option<&[&'static str]>, exclude: Option<&[&'static str]>, min_qty: f64) -> ProductType {
    ProductType { id, unit, aliases: aliases.to_vec(), stems: stems.to_vec(), also: also.map(<[_]>::to_vec), exclude: exclude.map(<[_]>::to_vec), min_qty: Some(min_qty) }
}

pub static TYPES: LazyLock<Vec<ProductType>> = LazyLock::new(|| {
    let milk_exclude: Vec<&'static str> = SWEET_OR_ALT.iter().copied().chain(["փոշի", "համեմ", "ելակ", "բանան", "վանիլ"]).collect();
    use Unit::{Kg, Pc, L};
    vec![
        staple("milk", L, &["milk", "молоко", "կաթ"], &["կաթ"], None, Some(&milk_exclude), 0.45),
        staple("kefir", L, &["kefir", "кефир", "կեֆիր"], &["կեֆիր"], None, None, 0.45),
        staple("matsun", Kg, &["matsun", "yogurt drink", "мацони", "մածուն", "tan", "тан", "թան"], &["մածուն", "թան"], None, None, 0.3),
        staple("yogurt", Kg, &["yogurt", "yoghurt", "йогурт", "յոգուրտ"], &["յոգուրտ"], None, Some(&["պաղպաղակ", "շոկոլադ"]), 0.1),
        staple("sour_cream", Kg, &["sour cream", "сметана", "թթվասեր"], &["թթվասեր"], None, None, 0.15),
        staple("cottage_cheese", Kg, &["cottage cheese", "творог", "կաթնաշոռ"], &["կաթնաշոռ"], None, Some(&["շոկոլադ", "աղանդեր", "դոնդող"]), 0.15),
        staple("butter", Kg, &["butter", "масло сливочное", "сливочное масло", "կարագ"], &["կարագ"], None, Some(&["արևածաղկի", "ձեթ", "գետնանուշ", "նուշ", "շոկոլադ", "սերուցքային-բուսական"]), 0.1),
        staple("cheese", Kg, &["cheese", "сыр", "պանիր"], &["պանիր"], None, Some(&["հալած", "պանրիկ"]), 0.15),
        staple("sunflower_oil", L, &["sunflower oil", "vegetable oil", "oil", "масло подсолнечное", "подсолнечное масло", "растительное масло", "масло", "ձեթ", "արևածաղկի ձեթ", "յուղ"], &["ձեթ"], Some(&["արևածաղկ"]), None, 0.45),
        staple("olive_oil", L, &["olive oil", "оливковое масло", "ձիթապտղի ձեթ"], &["ձեթ"], Some(&["ձիթապտղի", "օլիվ"]), None, 0.2),
        staple("sugar", Kg, &["sugar", "сахар", "շաքարավազ", "շաքար"], &["շաքարավազ", "շաքար"], None, Some(&["փոշի", "շաքարաջուր", "շաքարեղ", "շաքարի", "շաքարային", "անտաքար"]), 0.45),
        staple("flour", Kg, &["flour", "мука", "ալյուր"], &["ալյուր"], None, None, 0.9),
        staple("rice", Kg, &["rice", "рис", "բրինձ"], &["բրինձ"], None, Some(&["թխվածք", "վաֆլի", "չիպս", "փաթիլ", "թաղանթ"]), 0.45),
        staple("buckwheat", Kg, &["buckwheat", "гречка", "гречневая крупа", "հնդկաձավար"], &["հնդկաձավար"], None, None, 0.45),
        staple("pasta", Kg, &["pasta", "macaroni", "спагетти", "макароны", "մակարոն"], &["մակարոն", "սպագետտի"], None, Some(&["պատրաստի", "ապուր"]), 0.35),
        staple("tea", Kg, &["tea", "чай", "թեյ"], &["թեյ"], None, None, 0.04),
        staple("coffee", Kg, &["coffee", "кофе", "սուրճ"], &["սուրճ"], None, Some(&["խմիչք", "ըմպելիք", "3-ը-1-ում", "կապուչինո", "սառը"]), 0.1),
        staple("salt", Kg, &["salt", "соль", "աղ"], &["աղ"], None, Some(&["աղցան", "աղանդեր", "սպասք", "լվ", "լոգ", "ոտքի", "սուրճ"]), 0.4),
        staple("chicken", Kg, &["chicken", "курица", "հավ", "հավի միս"], &["հավ", "հավի"], None, Some(&["երշիկ", "նրբերշիկ", "պատրաստի", "կոնսերվ", "ապուր", "բուլիոն", "վիզ", "մեջք", "ոտնաթաթ", "փորոտիք", "լյարդ", "սիրտ", "ոսկոր"]), 0.4),
        staple("potato", Kg, &["potato", "potatoes", "картофель", "картошка", "կարտոֆիլ"], &["կարտոֆիլ"], None, Some(&["չիպս", "ֆրի", "պյուրե", "փաթիլ"]), 0.4),
        staple("onion", Kg, &["onion", "лук", "սոխ"], &["սոխ"], None, None, 0.4),
        staple("tomato", Kg, &["tomato", "tomatoes", "помидор", "томат", "լոլիկ"], &["լոլիկ"], None, Some(&["մածուկ", "սոուս", "կետչուպ", "հյութ", "պահածո", "չորացրած"]), 0.4),
        staple("cucumber", Kg, &["cucumber", "огурец", "վարունգ"], &["վարունգ"], None, Some(&["թթու", "պահածո", "մարինադ"]), 0.4),
        staple("apple", Kg, &["apple", "apples", "яблоко", "яблоки", "խնձոր"], &["խնձոր"], None, Some(&["հյութ", "չիպս", "չորացրած", "պյուրե", "քացախ"]), 0.4),
        staple("banana", Kg, &["banana", "bananas", "банан", "բանան"], &["բանան"], None, Some(&["չիպս", "չորացրած", "հյութ"]), 0.4),
        staple("eggs", Pc, &["egg", "eggs", "яйцо", "яйца", "հավկիթ"], &["հավկիթ"], None, None, 1.0),
        staple("bread", Kg, &["bread", "хлеб", "հաց"], &["հաց", "բատոն"], None, Some(&["հացահատիկ", "հացթխ"]), 0.2),
    ]
});

struct AliasIndex {
    ordered: Vec<(&'static str, usize)>,
    direct: HashMap<&'static str, usize>,
}

static BY_ALIAS: LazyLock<AliasIndex> = LazyLock::new(|| {
    let mut ordered = Vec::new();
    let mut direct = HashMap::new();
    for (i, t) in TYPES.iter().enumerate() {
        for &a in &t.aliases {
            if !direct.contains_key(a) {
                direct.insert(a, i);
                ordered.push((a, i));
            }
        }
    }
    AliasIndex { ordered, direct }
});

static STAPLE_NOISE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(ml|мл|kg|кг|литр\p{L}*|liter\p{L}*|litre\p{L}*|pack\p{L}*|fresh|cheap\p{L}*|дешев\p{L}*)$").unwrap());
static NON_LETTERS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}]+").unwrap());

pub fn type_by_id(id: &str) -> Option<&'static ProductType> {
    TYPES.iter().find(|t| t.id == id)
}

pub fn resolve_type(text: &str) -> Option<&'static ProductType> {
    let lowered = text.to_lowercase();
    let s = js_trim(&lowered);
    if let Some(&i) = BY_ALIAS.direct.get(s) {
        return Some(&TYPES[i]);
    }
    let mut best: Option<(usize, usize)> = None;
    for &(alias, i) in &BY_ALIAS.ordered {
        let len = utf16_len(alias);
        if len >= 3 && s.contains(alias) && best.map_or(true, |(l, _)| len > l) {
            best = Some((len, i));
        }
    }
    best.map(|(_, i)| &TYPES[i])
}

pub fn staple_for(text: &str) -> Option<&'static ProductType> {
    let t = resolve_type(text)?;
    let mut rest = text.to_lowercase();
    let mut aliases = t.aliases.clone();
    aliases.sort_by(|a, b| utf16_len(b).cmp(&utf16_len(a)));
    if let Some(alias) = aliases.iter().find(|a| rest.contains(**a)) {
        rest = rest.replacen(alias, " ", 1);
    }
    let has_extra = NON_LETTERS.split(&rest).any(|w| utf16_len(w) >= 3 && !STAPLE_NOISE.is_match(w));
    if has_extra {
        None
    } else {
        Some(t)
    }
}

pub fn js_number(x: f64) -> serde_json::Value {
    if x.is_finite() && x.fract() == 0.0 && x.abs() < 9.007_199_254_740_992e15 {
        serde_json::Value::from(x as i64)
    } else if x.is_finite() {
        serde_json::Value::from(x)
    } else {
        serde_json::Value::Null
    }
}

pub fn serialize_js_number<S: Serializer>(x: &f64, s: S) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(&js_number(*x), s)
}

pub fn serialize_js_number_opt<S: Serializer>(x: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match x {
        Some(v) => serialize_js_number(v, s),
        None => s.serialize_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_en_ru_hy_and_picks_the_most_specific_alias() {
        assert_eq!(resolve_type("Milk").map(|t| t.id), Some("milk"));
        assert_eq!(resolve_type("молоко 2л").map(|t| t.id), Some("milk"));
        assert_eq!(resolve_type("կաթ").map(|t| t.id), Some("milk"));
        assert_eq!(resolve_type("sunflower oil 1l").map(|t| t.id), Some("sunflower_oil"));
        assert_eq!(resolve_type("olive oil").map(|t| t.id), Some("olive_oil"));
        assert!(resolve_type("unobtainium").is_none());
    }

    #[test]
    fn only_treats_bare_staples_as_staples() {
        assert_eq!(staple_for("milk").map(|t| t.id), Some("milk"));
        assert_eq!(staple_for("молоко 2л").map(|t| t.id), Some("milk"));
        assert!(staple_for("cocoa milk drink").is_none());
    }

    #[test]
    fn js_numbers_print_like_javascript() {
        assert_eq!(js_number(1300.0).to_string(), "1300");
        assert_eq!(js_number(2.5).to_string(), "2.5");
    }
}
