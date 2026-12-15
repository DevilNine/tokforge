use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SelectorsOverrideConfig {
    /// Additional CSS selectors to hide as video pillarbox/ambient layers (applied when Pure Video Mode is ON).
    pub extra_pillarbox_selectors: Vec<String>,
    /// Additional CSS selectors to force transparent background (when a custom wallpaper/shader background is active).
    pub extra_transparent_containers: Vec<String>,
    /// Additional CSS selectors to hide globally (e.g. new TikTok promo banners).
    pub extra_hide_selectors: Vec<String>,
    /// Raw emergency CSS override injected without recompiling the Rust binary.
    pub emergency_css: String,
}

pub const DEFAULT_SELECTORS_OVERRIDE_TOML: &str = r#"# TikTok Rust Launcher — Hotfix de Seletores DOM (v0.4.0)
# Permite corrigir quebras visuais quando o TikTok renomear classes CSS
# SEM precisar recompilar o binario Rust. Rode `--doctor` para diagnosticar.

extra_pillarbox_selectors = [
  # "[data-e2e='novo-ambient-layer']",
]

extra_transparent_containers = [
  # "div[class*='NovoBaseBody']",
]

extra_hide_selectors = [
  # "div[class*='PromoBanner']",
]

emergency_css = """
"""
"#;

pub fn selectors_override_path(base_dir: &Path) -> PathBuf {
    base_dir.join("selectors_override.toml")
}

pub fn ensure_default_selectors_override(base_dir: &Path) -> PathBuf {
    let path = selectors_override_path(base_dir);
    if !path.is_file() {
        let _ = fs::write(&path, DEFAULT_SELECTORS_OVERRIDE_TOML);
    }
    path
}

pub fn load_selectors_override(base_dir: &Path) -> SelectorsOverrideConfig {
    let path = selectors_override_path(base_dir);
    let Ok(raw) = fs::read_to_string(path) else {
        return SelectorsOverrideConfig::default();
    };
    toml::from_str::<SelectorsOverrideConfig>(&raw).unwrap_or_default()
}

fn is_safe_emergency_css(css: &str) -> bool {
    let low = css.to_ascii_lowercase();
    let compact: String = low.chars().filter(|c| !c.is_whitespace()).collect();
    !compact.contains("</style")
        && !compact.contains("<script")
        && !compact.contains("</script")
        && !compact.contains("@import")
        && !compact.contains("javascript:")
        && !compact.contains("expression(")
        && !compact.contains("behavior:")
        && !compact.contains("-moz-binding")
        && !compact.contains("url(http:")
        && !compact.contains("url(https:")
        && !compact.contains("url(\"http:")
        && !compact.contains("url(\"https:")
        && !compact.contains("url('http:")
        && !compact.contains("url('https:")
        && !compact.contains("url(//")
        && !compact.contains("url(\"//")
        && !compact.contains("url('//")
}

/// Converts `selectors_override.toml` into safe CSS rules injected into the page.
pub fn build_override_css(cfg: &SelectorsOverrideConfig, remove_pillarbox: bool) -> String {
    let mut css = String::new();
    let clean_sel = |s: &str| -> Option<String> {
        let t = s.trim();
        let low = t.to_ascii_lowercase();
        if t.is_empty()
            || t.len() > 256
            || t.chars().any(|c| c.is_control())
            || t.contains(['{', '}', ';', '<', '@'])
            || t.contains("/*")
            || t.contains("*/")
            || low.contains("</style")
        {
            None
        } else {
            Some(t.to_string())
        }
    };

    if remove_pillarbox {
        let pb: Vec<String> = cfg
            .extra_pillarbox_selectors
            .iter()
            .filter_map(|s| clean_sel(s))
            .collect();
        if !pb.is_empty() {
            css.push_str(&format!(
                "{} {{ display: none !important; opacity: 0 !important; visibility: hidden !important; }}\n",
                pb.join(", ")
            ));
        }
    }

    let trans: Vec<String> = cfg
        .extra_transparent_containers
        .iter()
        .filter_map(|s| clean_sel(s))
        .collect();
    if !trans.is_empty() {
        css.push_str(&format!(
            "html[data-ttrl-has-bg='1'] {} {{ background: transparent !important; background-color: transparent !important; }}\n",
            trans.join(", ")
        ));
    }

    let hide: Vec<String> = cfg
        .extra_hide_selectors
        .iter()
        .filter_map(|s| clean_sel(s))
        .collect();
    if !hide.is_empty() {
        css.push_str(&format!(
            "{} {{ display: none !important; }}\n",
            hide.join(", ")
        ));
    }

    let emerg = cfg.emergency_css.trim();
    if !emerg.is_empty() && is_safe_emergency_css(emerg) {
        css.push_str(emerg);
        css.push('\n');
    }

    css
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectors_override_generates_clean_css_and_rejects_injection() {
        let cfg = SelectorsOverrideConfig {
            extra_pillarbox_selectors: vec![
                "[data-e2e='fake-ambient']".into(),
                "evil { color: red }".into(),
                "div</STYLE><script>alert(1)</script>".into(),
                "@import url('https://evil.com')".into(),
            ],
            extra_transparent_containers: vec!["div.NewShell > div".into()],
            extra_hide_selectors: vec!["div.Promo".into()],
            emergency_css: "body { outline: none; }".into(),
        };
        let css = build_override_css(&cfg, true);
        assert!(css.contains("[data-e2e='fake-ambient']"));
        assert!(!css.contains("evil {"));
        assert!(!css.contains("alert(1)"));
        assert!(!css.contains("@import"));
        assert!(css.contains("div.NewShell > div"));
        assert!(css.contains("div.Promo"));
        assert!(css.contains("outline: none"));

        // Case-insensitive style breakout & exfiltration attempts in emergency_css
        for malicious in [
            "body {} </STYLE><script>alert(1)</script>",
            "@import url('https://evil.com/x.css');",
            "body { background: url(https://evil.com/leak); }",
            "body { background: url(javascript:alert(1)); }",
        ] {
            let bad = SelectorsOverrideConfig {
                emergency_css: malicious.into(),
                ..Default::default()
            };
            assert!(
                build_override_css(&bad, false).is_empty(),
                "Should reject malicious emergency_css: {malicious}"
            );
        }
    }
}
