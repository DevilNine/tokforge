use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FeedRulesConfig {
    /// OFF by default (Zero DOM overhead unless enabled by the user).
    pub enabled: bool,
    pub blocked_keywords: Vec<String>,
    pub blocked_hashtags: Vec<String>,
    pub blocked_authors: Vec<String>,
    pub skip_sponsored: bool,
    pub skip_live: bool,
    /// 0 = disabled
    pub min_duration_sec: u32,
    /// 0 = disabled
    pub max_duration_sec: u32,
}

pub const DEFAULT_FEED_RULES_TOML: &str = r##"# TikTok Rust Launcher — Filtros de Feed Client-Side (v0.4.0)
# 100% DOM local — zero toque em APIs de rede ou autenticacao.
# Por padrao comeca DESLIGADO (enabled = false).

enabled = false
skip_sponsored = false
skip_live = false
min_duration_sec = 0
max_duration_sec = 0

blocked_keywords = [
  # "aposta",
  # "tigrinho",
]

blocked_hashtags = [
  # "#publi",
  # "#ad",
]

blocked_authors = [
  # "@conta_spam",
]
"##;

pub fn feed_rules_path(base_dir: &Path) -> PathBuf {
    base_dir.join("feed_rules.toml")
}

pub fn ensure_default_feed_rules(base_dir: &Path) -> PathBuf {
    let path = feed_rules_path(base_dir);
    if !path.is_file() {
        let _ = fs::write(&path, DEFAULT_FEED_RULES_TOML);
    }
    path
}

pub fn load_feed_rules(base_dir: &Path) -> FeedRulesConfig {
    let path = feed_rules_path(base_dir);
    let Ok(raw) = fs::read_to_string(path) else {
        return FeedRulesConfig::default();
    };
    toml::from_str::<FeedRulesConfig>(&raw).unwrap_or_default()
}

pub fn save_feed_rules(base_dir: &Path, rules: &FeedRulesConfig) -> Result<(), String> {
    let path = feed_rules_path(base_dir);
    let serialized = toml::to_string_pretty(rules).map_err(|e| format!("serialize feed_rules: {e}"))?;
    fs::write(&path, serialized).map_err(|e| format!("write feed_rules.toml: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn default_feed_rules_are_off_and_roundtrip() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ttrl_feed_rules_{stamp}"));
        fs::create_dir_all(&dir).unwrap();

        ensure_default_feed_rules(&dir);
        let cfg = load_feed_rules(&dir);
        assert!(!cfg.enabled);
        assert!(cfg.blocked_keywords.is_empty());

        let mut custom = cfg;
        custom.enabled = true;
        custom.blocked_keywords = vec!["aposta".into()];
        custom.min_duration_sec = 5;
        save_feed_rules(&dir, &custom).unwrap();

        let reloaded = load_feed_rules(&dir);
        assert!(reloaded.enabled);
        assert_eq!(reloaded.blocked_keywords, vec!["aposta"]);
        assert_eq!(reloaded.min_duration_sec, 5);
        let _ = fs::remove_dir_all(&dir);
    }
}
