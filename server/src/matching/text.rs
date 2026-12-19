use crate::units::normalize;
use regex::Regex;
use std::sync::LazyLock;

static BRAND_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[«"“„][\s\x{FEFF}]*([^»"”“]+?)[\s\x{FEFF}]*[»"”]"#).unwrap());
static TOKEN_SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}.]+").unwrap());

pub fn utf16_len(s: &str) -> usize {
    if s.is_ascii() {
        s.len()
    } else {
        s.chars().map(char::len_utf16).sum()
    }
}

pub fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}')
}

pub fn js_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

pub fn extract_brand(name: &str) -> Option<String> {
    let n = normalize(name);
    BRAND_RE.captures(&n).map(|c| js_trim(c.get(1).unwrap().as_str()).to_string())
}

pub fn tokens(name: &str, keep_brand: bool) -> Vec<String> {
    let mut s = normalize(name).to_lowercase();
    if !keep_brand {
        s = BRAND_RE.replace(&s, " ").into_owned();
    }
    TOKEN_SPLIT
        .split(&s)
        .map(|t| t.trim_matches('.'))
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn token_matches(token: &str, stem: &str, slack: usize) -> bool {
    token == stem || (token.starts_with(stem) && utf16_len(token) - utf16_len(stem) <= slack)
}

fn translit(c: char) -> Option<&'static str> {
    Some(match c {
        'ա' => "a", 'բ' => "b", 'գ' => "g", 'դ' => "d", 'ե' => "e", 'զ' => "z", 'է' => "e", 'ը' => "e", 'թ' => "t", 'ժ' => "j", 'ի' => "i", 'լ' => "l",
        'խ' => "k", 'ծ' => "c", 'կ' => "k", 'հ' => "h", 'ձ' => "z", 'ղ' => "g", 'ճ' => "c", 'մ' => "m", 'յ' => "y", 'ն' => "n", 'շ' => "s", 'ո' => "o",
        'չ' => "c", 'պ' => "p", 'ջ' => "j", 'ռ' => "r", 'ս' => "s", 'վ' => "v", 'տ' => "t", 'ր' => "r", 'ց' => "c", 'փ' => "p", 'ք' => "k", 'օ' => "o",
        'ֆ' => "f", 'և' => "ev",
        'а' => "a", 'б' => "b", 'в' => "v", 'г' => "g", 'д' => "d", 'е' => "e", 'ё' => "e", 'ж' => "j", 'з' => "z", 'и' => "i", 'й' => "y", 'к' => "k",
        'л' => "l", 'м' => "m", 'н' => "n", 'о' => "o", 'п' => "p", 'р' => "r", 'с' => "s", 'т' => "t", 'у' => "u", 'ф' => "f", 'х' => "k", 'ц' => "c",
        'ч' => "c", 'ш' => "s", 'щ' => "s", 'ъ' => "", 'ы' => "i", 'ь' => "", 'э' => "e", 'ю' => "u", 'я' => "a",
        _ => return None,
    })
}

fn digraph(a: char, b: char) -> Option<char> {
    Some(match (a, b) {
        ('s', 'h') => 's',
        ('c', 'h') => 'c',
        ('z', 'h') => 'j',
        ('t', 's') => 'c',
        ('d', 'z') => 'z',
        ('g', 'h') => 'g',
        ('k', 'h') => 'k',
        ('p', 'h') => 'p',
        ('t', 'h') => 't',
        ('c', 'k') => 'k',
        ('o', 'u') => 'u',
        _ => return None,
    })
}

fn fold(c: char) -> Option<char> {
    Some(match c {
        'b' | 'p' | 'f' | 'v' | 'w' => 'P',
        'd' | 't' => 'T',
        'g' | 'k' | 'q' | 'x' | 'h' => 'K',
        'z' | 's' | 'c' | 'j' => 'S',
        'l' => 'L',
        'm' => 'M',
        'n' => 'N',
        'r' => 'R',
        '0'..='9' => c,
        _ => return None,
    })
}

pub fn latinize(s: &str) -> String {
    let lowered = normalize(s).to_lowercase().replace("ու", "u");
    let mut mapped = String::with_capacity(lowered.len());
    for ch in lowered.chars() {
        match translit(ch) {
            Some(l) => mapped.push_str(l),
            None => mapped.push(ch),
        }
    }
    let chars: Vec<char> = mapped.chars().collect();
    let mut out = String::with_capacity(mapped.len());
    let mut i = 0;
    while i < chars.len() {
        if i + 1 < chars.len() {
            if let Some(d) = digraph(chars[i], chars[i + 1]) {
                out.push(d);
                i += 2;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn brand_key(brand: Option<&str>) -> Option<String> {
    let brand = brand.filter(|b| !b.is_empty())?;
    let mut key = String::new();
    let mut last: Option<char> = None;
    for ch in latinize(brand).chars() {
        if let Some(f) = fold(ch) {
            if last != Some(f) {
                key.push(f);
                last = Some(f);
            }
        }
    }
    (key.len() >= 2).then_some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_quoted_brand() {
        assert_eq!(extract_brand("Կաթ «Մարիաննա» 3.2% 1լ").as_deref(), Some("Մարիաննա"));
        assert_eq!(extract_brand("Milk \"Dili\" 1l").as_deref(), Some("Dili"));
        assert_eq!(extract_brand("Հաց"), None);
    }

    #[test]
    fn same_brand_in_hy_ru_en_spelling_gets_the_same_key() {
        let k = |s: &str| brand_key(Some(s));
        assert_eq!(k("Մարիաննա"), k("Marianna"));
        assert_eq!(k("Մարիաննա"), k("Марианна"));
        assert_eq!(k("Բոնիլատ"), k("Bonilat"));
        assert_eq!(k("Աշտարակ Կաթ"), k("Ashtarak Kat"));
        assert_eq!(k("Բլագո"), k("Благо"));
        assert_eq!(k("Սլոբոդա"), k("Слобода"));
        assert_ne!(k("Մարիաննա"), k("Բոնիլատ"));
    }

    #[test]
    fn word_match_tolerates_inflection_but_not_compounds() {
        assert!(token_matches("կաթի", "կաթ", 2));
        assert!(!token_matches("կաթնաշոռ", "կաթ", 2));
    }
}
