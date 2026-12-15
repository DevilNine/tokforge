use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub const EMBEDDED_DEFAULT_CSS: &str = include_str!("../themes/default.css");
pub const EMBEDDED_OLED_CSS: &str = include_str!("../themes/oled-obsidian.css");
pub const EMBEDDED_CINEMA_CSS: &str = include_str!("../themes/cinema-minimal.css");

pub fn ensure_default_themes(themes_dir: &Path) {
    let _ = fs::create_dir_all(themes_dir);
    let defaults = [
        ("default.css", EMBEDDED_DEFAULT_CSS),
        ("oled-obsidian.css", EMBEDDED_OLED_CSS),
        ("cinema-minimal.css", EMBEDDED_CINEMA_CSS),
    ];
    for (name, content) in defaults {
        let p = themes_dir.join(name);
        if !p.exists() {
            let _ = fs::write(p, content);
        }
    }
}

pub fn list_available_themes(themes_dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    if let Ok(entries) = fs::read_dir(themes_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("css"))
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            {
                names.push(stem.to_string());
            }
        }
    }
    if names.is_empty() {
        names.extend([
            "cinema-minimal".to_string(),
            "default".to_string(),
            "oled-obsidian".to_string(),
        ]);
    }
    names.sort();
    names.dedup();
    names
}

pub fn sanitize_theme_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if clean.is_empty() {
        "default".to_string()
    } else {
        clean
    }
}

pub fn load_theme_css(themes_dir: &Path, theme_name: &str) -> String {
    let safe_name = sanitize_theme_name(theme_name);
    let candidate = themes_dir.join(format!("{safe_name}.css"));
    if let Ok(css) = fs::read_to_string(&candidate) {
        return css;
    }

    match safe_name.as_str() {
        "oled-obsidian" => EMBEDDED_OLED_CSS.to_string(),
        "cinema-minimal" => EMBEDDED_CINEMA_CSS.to_string(),
        _ => EMBEDDED_DEFAULT_CSS.to_string(),
    }
}

/// Spawns a debounced filesystem watcher on `themes/` and invokes `on_change` whenever a CSS file updates.
pub fn spawn_theme_watcher<F>(themes_dir: PathBuf, on_change: F) -> Option<RecommendedWatcher>
where
    F: Fn() + Send + 'static,
{
    let (tx, rx) = mpsc::channel::<notify::Result<Event>>();
    let mut watcher = notify::recommended_watcher(move |res| {
        let _ = tx.send(res);
    })
    .ok()?;

    if watcher.watch(&themes_dir, RecursiveMode::NonRecursive).is_err() {
        return None;
    }

    std::thread::spawn(move || {
        let mut last_fire = Instant::now() - Duration::from_secs(5);
        while let Ok(evt_res) = rx.recv() {
            if let Ok(evt) = evt_res {
                let touches_css = evt.paths.iter().any(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("css"))
                });
                if touches_css && last_fire.elapsed() >= Duration::from_millis(180) {
                    last_fire = Instant::now();
                    // Short settle delay for editors writing atomically
                    std::thread::sleep(Duration::from_millis(40));
                    on_change();
                }
            }
        }
    });

    Some(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_blocks_path_traversal() {
        assert_eq!(sanitize_theme_name("../../etc/passwd"), "etcpasswd");
        assert_eq!(sanitize_theme_name("oled-obsidian"), "oled-obsidian");
        assert_eq!(sanitize_theme_name("///"), "default");
    }
}
