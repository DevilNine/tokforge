use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub const EMBEDDED_DEFAULT_CSS: &str = include_str!("../themes/default.css");
pub const EMBEDDED_OLED_CSS: &str = include_str!("../themes/oled-obsidian.css");
pub const EMBEDDED_CINEMA_CSS: &str = include_str!("../themes/cinema-minimal.css");

const BUILT_INS: [(&str, &str); 3] = [
    ("cinema-minimal", EMBEDDED_CINEMA_CSS),
    ("default", EMBEDDED_DEFAULT_CSS),
    ("oled-obsidian", EMBEDDED_OLED_CSS),
];

pub fn ensure_default_themes(themes_dir: &Path) {
    let _ = fs::create_dir_all(themes_dir);
    for (name, content) in BUILT_INS {
        // Never truncate a user's existing stylesheet, even if two windows start at once.
        if let Ok(mut file) = fs::File::create_new(themes_dir.join(format!("{name}.css"))) {
            let _ = file.write_all(content.as_bytes());
        }
    }
}

fn css_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("css"))
}

pub fn list_available_themes(themes_dir: &Path) -> Vec<String> {
    // The embedded fallbacks work even in a read-only or partially populated directory.
    let mut names: Vec<String> = BUILT_INS
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .collect();
    if let Ok(entries) = fs::read_dir(themes_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if css_path(&path)
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                && sanitize_theme_name(stem) == stem
                && path.is_file()
            {
                names.push(stem.to_string());
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

pub fn sanitize_theme_name(name: &str) -> String {
    let clean: String = name
        .trim()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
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

    BUILT_INS
        .iter()
        .find(|(name, _)| *name == safe_name)
        .map_or(EMBEDDED_DEFAULT_CSS, |(_, css)| *css)
        .to_string()
}

// Wait for the final save in a burst, without starving live preview during sustained writes.
const QUIET: Duration = Duration::from_millis(180);
const MAX_BURST: Duration = Duration::from_secs(1);

fn reload_deadline(first: Instant, last: Instant) -> Instant {
    (last + QUIET).min(first + MAX_BURST)
}

fn theme_changed(event: &Event) -> bool {
    event.need_rescan()
        || (!matches!(event.kind, EventKind::Access(_)) && event.paths.iter().any(|p| css_path(p)))
}

/// Notices only CSS changes. One queued wake-up is sufficient: reloading reads current files.
pub fn spawn_theme_watcher<F>(themes_dir: PathBuf, on_change: F) -> Option<RecommendedWatcher>
where
    F: Fn() + Send + 'static,
{
    let (tx, rx) = mpsc::sync_channel(1);
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<Event>| {
        if result.as_ref().is_ok_and(theme_changed) {
            let _ = tx.try_send(());
        }
    })
    .ok()?;

    watcher
        .watch(&themes_dir, RecursiveMode::NonRecursive)
        .ok()?;
    std::thread::spawn(move || {
        while rx.recv().is_ok() {
            let first = Instant::now();
            let mut deadline = reload_deadline(first, first);
            loop {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break;
                }
                match rx.recv_timeout(remaining) {
                    Ok(()) => deadline = reload_deadline(first, Instant::now()),
                    Err(mpsc::RecvTimeoutError::Timeout) => break,
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
            on_change();
        }
    });
    Some(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempThemes(PathBuf);

    impl TempThemes {
        fn new() -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            use std::time::{SystemTime, UNIX_EPOCH};

            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let time = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!(
                "tokforge-theme-test-{}-{time}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempThemes {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn listed_names_roundtrip_and_preserve_user_styles() {
        let t = TempThemes::new();
        fs::write(t.0.join("default.css"), "/* custom */").unwrap();
        fs::write(t.0.join("Café noturno.css"), "/* café */").unwrap();
        fs::write(t.0.join("not selectable!.css"), "ignored").unwrap();
        let names = list_available_themes(&t.0);
        assert_eq!(
            names,
            ["Café noturno", "cinema-minimal", "default", "oled-obsidian"]
        );
        assert_eq!(load_theme_css(&t.0, "Café noturno"), "/* café */");
        assert_eq!(load_theme_css(&t.0, "cinema-minimal"), EMBEDDED_CINEMA_CSS);
        ensure_default_themes(&t.0);
        assert_eq!(load_theme_css(&t.0, "default"), "/* custom */");
    }

    #[test]
    fn filters_events_and_handles_atomic_rename_and_rescan() {
        use notify::event::{AccessKind, Flag, ModifyKind, RenameMode};
        let css = PathBuf::from("theme.CSS");
        let swap = PathBuf::from("theme.tmp");
        let rename = Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::Both)));
        assert!(theme_changed(
            &rename.clone().add_path(swap.clone()).add_path(css.clone())
        ));
        assert!(theme_changed(
            &rename.clone().add_path(css.clone()).add_path(swap.clone())
        ));
        assert!(!theme_changed(&rename.add_path(swap)));
        assert!(!theme_changed(
            &Event::new(EventKind::Access(AccessKind::Read)).add_path(css)
        ));
        assert!(theme_changed(
            &Event::new(EventKind::Any).set_flag(Flag::Rescan)
        ));
    }

    #[test]
    fn debounce_extends_to_final_save_but_bounds_wait() {
        let t = Instant::now();
        let last = t + Duration::from_millis(90);
        assert_eq!(reload_deadline(t, t), t + QUIET);
        assert_eq!(reload_deadline(t, last), last + QUIET);
        assert_eq!(
            reload_deadline(t, t + MAX_BURST - Duration::from_millis(10)),
            t + MAX_BURST
        );
    }

    #[test]
    fn sanitize_blocks_path_traversal() {
        assert_eq!(sanitize_theme_name("../../etc/passwd"), "etcpasswd");
        assert_eq!(sanitize_theme_name("oled-obsidian"), "oled-obsidian");
        assert_eq!(sanitize_theme_name("///"), "default");
    }
}
