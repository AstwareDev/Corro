use std::path::PathBuf;
use std::sync::LazyLock;

pub static ROOT: LazyLock<PathBuf> = LazyLock::new(|| {
    if let Ok(p) = std::env::var("CORRO_ROOT") {
        return PathBuf::from(p);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
});

pub fn db_path() -> PathBuf {
    ROOT.join("data").join("corro.db")
}

pub const USER_AGENT: &str = "CorroBot/0.1 (student competition project; polite, low-rate)";
pub const REQUEST_DELAY_MS: u64 = 1000;

pub fn load_env() {
    let _ = dotenvy::from_path(ROOT.join("..").join("important.env"));
}

pub fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.is_empty())
}
