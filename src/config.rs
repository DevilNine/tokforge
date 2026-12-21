use crate::catalog::ThemePreset;
use crate::net_filter::FilterMode;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub const DEFAULT_CONFIG_TOML: &str = r##"# TokForge — Default Configuration
[window]
title = "TokForge"
start_url = "https://www.tiktok.com/"
width = 1360
height = 860
mini_width = 430
mini_height = 780
always_on_top = false
dark_titlebar = true
frameless = false
backdrop_material = "none"
opacity = 1.0

[profile]
active_profile = "default"
user_data_dir = "data/webview2-profile"
purge_cache_on_exit = false
disk_cache_mb = 0

[network]
filter_mode = "off"
disable_chromium_telemetry = true
monitor_engagement_sync = true

[performance]
experimental_chromium_flags = false
low_memory_when_minimized = false
enable_devtools = true
game_mode_auto = false
game_mode_processes = ["obs64.exe", "DaVinci Resolve.exe", "Adobe Premiere Pro.exe", "GTA5.exe", "cs2.exe", "VALORANT-Win64-Shipping.exe"]
perf_hud = false

[windows_native]
enable_tray = true
minimize_to_tray_on_close = false
enable_global_hotkeys = false
clipboard_clean_urls = false

[engine]
enable_clean_engine = true
enable_player_hud = true
active_theme = "oled-obsidian"
default_playback_rate = 1.0
default_loop = false
preserves_pitch = true
safe_mode = false

[appearance]
preset_id = "oled-obsidian"
font_family = "Segoe UI Variable"
text_color = "#f4f4f5"
accent_color = "#22d3ee"
font_scale = 1.0
text_shadow = false
background = "none"
bg_dim = 0.42
bg_blur = 0
surface_opacity = 0.92
remove_video_pillarbox = true
cursor_effect = "none"
sticker = "none"
sticker_corner = "bottom-left"
sticker_size = 110
shader = "none"
cinema_auto_hide_sidebar = false
floating_comments_drawer = false

[audio]
normalizer_enabled = false
eq_enabled = false
eq_bands = [0.0, 0.0, 0.0, 0.0, 0.0]
output_device_id = ""

[video_filters]
brightness = 1.0
contrast = 1.0
saturate = 1.0

[creator]
downloads_dir = "downloads"
captures_dir = "captures"
# Optional: set to your local Obsidian vault inbox path (e.g. "C:\\Vault\\Inbox")
obsidian_inbox_dir = "data/notes"
"##;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherConfig {
    pub window: WindowConfig,
    pub profile: ProfileConfig,
    pub network: NetworkConfig,
    pub performance: PerformanceConfig,
    pub windows_native: WindowsNativeConfig,
    pub engine: EngineConfig,
    pub appearance: AppearanceConfig,
    pub audio: AudioConfig,
    pub video_filters: VideoFilterConfig,
    pub creator: CreatorConfig,
    #[serde(default)]
    pub custom_presets: Vec<ThemePreset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub title: String,
    pub start_url: String,
    pub width: u32,
    pub height: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub mini_width: u32,
    pub mini_height: u32,
    pub always_on_top: bool,
    pub dark_titlebar: bool,
    pub frameless: bool,
    /// "none" | "mica" | "acrylic" | "tabbed"
    pub backdrop_material: String,
    /// 0.35..=1.0
    pub opacity: f32,
    pub split_view_enabled: bool,
    pub split_view_url: String,
    pub split_view_ratio: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileConfig {
    pub active_profile: String,
    pub user_data_dir: String,
    pub purge_cache_on_exit: bool,
    /// 0 = Chromium default; >0 limits disk cache in MB to protect DRAM-less NVMe
    pub disk_cache_mb: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkConfig {
    pub filter_mode: FilterMode,
    pub disable_chromium_telemetry: bool,
    pub monitor_engagement_sync: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformanceConfig {
    pub experimental_chromium_flags: bool,
    pub low_memory_when_minimized: bool,
    pub enable_devtools: bool,
    pub game_mode_auto: bool,
    pub game_mode_processes: Vec<String>,
    pub perf_hud: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowsNativeConfig {
    pub enable_tray: bool,
    pub minimize_to_tray_on_close: bool,
    pub enable_global_hotkeys: bool,
    pub enable_smtc: bool,
    pub clipboard_clean_urls: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineConfig {
    pub enable_clean_engine: bool,
    pub enable_player_hud: bool,
    pub active_theme: String,
    pub default_playback_rate: f64,
    pub default_loop: bool,
    pub auto_advance: bool,
    pub preserves_pitch: bool,
    pub safe_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceConfig {
    pub preset_id: String,
    pub font_family: String,
    pub text_color: String,
    pub accent_color: String,
    pub font_scale: f32,
    pub text_shadow: bool,
    pub background: String,
    pub bg_dim: f32,
    pub bg_blur: u8,
    pub surface_opacity: f32,
    pub remove_video_pillarbox: bool,
    pub cursor_effect: String,
    pub sticker: String,
    pub sticker_corner: String,
    pub sticker_size: u16,
    pub shader: String,
    pub cinema_auto_hide_sidebar: bool,
    pub floating_comments_drawer: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioConfig {
    pub normalizer_enabled: bool,
    pub eq_enabled: bool,
    /// 5 bands (60Hz, 230Hz, 910Hz, 3.6kHz, 14kHz) in dB (-12.0..=12.0)
    pub eq_bands: [f32; 5],
    pub output_device_id: String,
    pub audio_reactive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoFilterConfig {
    pub brightness: f32,
    pub contrast: f32,
    pub saturate: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CreatorConfig {
    pub downloads_dir: String,
    pub captures_dir: String,
    pub obsidian_inbox_dir: String,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "TokForge".to_string(),
            start_url: "https://www.tiktok.com/".to_string(),
            width: 1360,
            height: 860,
            x: None,
            y: None,
            mini_width: 430,
            mini_height: 780,
            always_on_top: false,
            dark_titlebar: true,
            frameless: false,
            backdrop_material: "none".to_string(),
            opacity: 1.0,
            split_view_enabled: false,
            split_view_url: "https://www.tiktok.com/explore".to_string(),
            split_view_ratio: 0.62,
        }
    }
}

impl Default for ProfileConfig {
    fn default() -> Self {
        Self {
            active_profile: "default".to_string(),
            user_data_dir: "data/webview2-profile".to_string(),
            purge_cache_on_exit: false,
            disk_cache_mb: 0,
        }
    }
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            filter_mode: FilterMode::Off,
            disable_chromium_telemetry: true,
            monitor_engagement_sync: true,
        }
    }
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            experimental_chromium_flags: false,
            low_memory_when_minimized: false,
            enable_devtools: true,
            game_mode_auto: false,
            game_mode_processes: vec![
                "obs64.exe".into(),
                "DaVinci Resolve.exe".into(),
                "Adobe Premiere Pro.exe".into(),
                "GTA5.exe".into(),
                "cs2.exe".into(),
                "VALORANT-Win64-Shipping.exe".into(),
            ],
            perf_hud: false,
        }
    }
}

impl Default for WindowsNativeConfig {
    fn default() -> Self {
        Self {
            enable_tray: true,
            minimize_to_tray_on_close: false,
            enable_global_hotkeys: false,
            enable_smtc: true,
            clipboard_clean_urls: false,
        }
    }
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            enable_clean_engine: true,
            enable_player_hud: true,
            active_theme: "oled-obsidian".to_string(),
            default_playback_rate: 1.0,
            default_loop: false,
            auto_advance: false,
            preserves_pitch: true,
            safe_mode: false,
        }
    }
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            preset_id: "oled-obsidian".to_string(),
            font_family: "Segoe UI Variable".to_string(),
            text_color: "#f4f4f5".to_string(),
            accent_color: "#22d3ee".to_string(),
            font_scale: 1.0,
            text_shadow: false,
            background: "none".to_string(),
            bg_dim: 0.42,
            bg_blur: 0,
            surface_opacity: 0.92,
            remove_video_pillarbox: true,
            cursor_effect: "none".to_string(),
            sticker: "none".to_string(),
            sticker_corner: "bottom-left".to_string(),
            sticker_size: 110,
            shader: "none".to_string(),
            cinema_auto_hide_sidebar: false,
            floating_comments_drawer: false,
        }
    }
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            normalizer_enabled: false,
            eq_enabled: false,
            eq_bands: [0.0; 5],
            output_device_id: String::new(),
            audio_reactive: false,
        }
    }
}

impl Default for VideoFilterConfig {
    fn default() -> Self {
        Self {
            brightness: 1.0,
            contrast: 1.0,
            saturate: 1.0,
        }
    }
}

impl Default for CreatorConfig {
    fn default() -> Self {
        Self {
            downloads_dir: "downloads".to_string(),
            captures_dir: "captures".to_string(),
            obsidian_inbox_dir: "data/notes".to_string(),
        }
    }
}

pub fn is_valid_hex_color(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

impl LauncherConfig {
    pub fn sanitize(&mut self) {
        self.window.width = self.window.width.clamp(380, 3840);
        self.window.height = self.window.height.clamp(500, 2160);
        self.window.mini_width = self.window.mini_width.clamp(320, 900);
        self.window.mini_height = self.window.mini_height.clamp(480, 1400);
        if !self.window.opacity.is_finite() {
            self.window.opacity = 1.0;
        } else {
            self.window.opacity = self.window.opacity.clamp(0.35, 1.0);
        }
        if !matches!(
            self.window.backdrop_material.as_str(),
            "none" | "mica" | "acrylic" | "tabbed"
        ) {
            self.window.backdrop_material = "none".to_string();
        }
        if !crate::win32_native::is_valid_https_tiktok_url(&self.window.start_url) {
            self.window.start_url = "https://www.tiktok.com/".to_string();
        }
        if !crate::win32_native::is_valid_https_tiktok_url(&self.window.split_view_url) {
            self.window.split_view_url = "https://www.tiktok.com/explore".to_string();
        }
        if !self.window.split_view_ratio.is_finite() {
            self.window.split_view_ratio = 0.62;
        } else {
            self.window.split_view_ratio = self.window.split_view_ratio.clamp(0.25, 0.75);
        }
        if self.creator.obsidian_inbox_dir.trim().is_empty() {
            self.creator.obsidian_inbox_dir = "data/notes".to_string();
        }

        if !self.engine.default_playback_rate.is_finite() {
            self.engine.default_playback_rate = 1.0;
        } else {
            self.engine.default_playback_rate = self.engine.default_playback_rate.clamp(0.25, 4.0);
        }

        if self.profile.user_data_dir.trim().is_empty() {
            self.profile.user_data_dir = "data/webview2-profile".to_string();
        }
        if self.profile.active_profile.trim().is_empty() {
            self.profile.active_profile = "default".to_string();
        }
        if self.profile.disk_cache_mb > 4096 {
            self.profile.disk_cache_mb = 4096;
        }

        if !self.appearance.text_color.is_empty()
            && !is_valid_hex_color(&self.appearance.text_color)
        {
            self.appearance.text_color.clear();
        }
        if !is_valid_hex_color(&self.appearance.accent_color) {
            self.appearance.accent_color = "#22d3ee".to_string();
        }
        if !self.appearance.font_scale.is_finite() {
            self.appearance.font_scale = 1.0;
        } else {
            self.appearance.font_scale = self.appearance.font_scale.clamp(0.85, 1.25);
        }
        if !self.appearance.bg_dim.is_finite() {
            self.appearance.bg_dim = 0.42;
        } else {
            self.appearance.bg_dim = self.appearance.bg_dim.clamp(0.0, 0.85);
        }
        self.appearance.bg_blur = self.appearance.bg_blur.min(24);
        if !self.appearance.surface_opacity.is_finite() {
            self.appearance.surface_opacity = 0.92;
        } else {
            self.appearance.surface_opacity = self.appearance.surface_opacity.clamp(0.35, 1.0);
        }
        if self.appearance.background.trim().is_empty() {
            self.appearance.background = "none".to_string();
        }
        self.appearance.sticker_size = self.appearance.sticker_size.clamp(48, 260);
        if !matches!(
            self.appearance.sticker_corner.as_str(),
            "bottom-left" | "bottom-right" | "top-left" | "top-right"
        ) {
            self.appearance.sticker_corner = "bottom-left".to_string();
        }

        for b in &mut self.audio.eq_bands {
            if !b.is_finite() {
                *b = 0.0;
            } else {
                *b = b.clamp(-12.0, 12.0);
            }
        }

        let clamp_vf = |v: &mut f32| {
            if !v.is_finite() {
                *v = 1.0;
            } else {
                *v = v.clamp(0.5, 1.8);
            }
        };
        clamp_vf(&mut self.video_filters.brightness);
        clamp_vf(&mut self.video_filters.contrast);
        clamp_vf(&mut self.video_filters.saturate);
    }

    pub fn build_chromium_args(&self) -> String {
        let mut args: Vec<String> = Vec::new();

        if self.network.disable_chromium_telemetry {
            for a in [
                "--disable-metrics",
                "--disable-metrics-reporting",
                "--disable-breakpad",
                "--disable-crash-reporter",
                "--disable-component-update",
                "--disable-sync",
                "--disable-background-networking",
                "--disable-domain-reliability",
                "--disable-client-side-phishing-detection",
                "--no-pings",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-features=msEdgeTelemetry,OptimizationHints,MediaRouter,InterestFeedContentSuggestions,PrivacySandboxAdsAPIsOverride,Topics,Fledge,BrowsingTopics,AdInterestGroupAPI",
            ] {
                args.push(a.to_string());
            }
        }

        if self.profile.disk_cache_mb > 0 {
            let bytes: u64 = (self.profile.disk_cache_mb as u64) * 1024 * 1024;
            args.push(format!("--disk-cache-size={bytes}"));
            args.push(format!("--media-cache-size={bytes}"));
        }

        if self.performance.experimental_chromium_flags {
            for a in [
                "--enable-gpu-rasterization",
                "--enable-zero-copy",
                "--disable-background-timer-throttling",
                "--disable-renderer-backgrounding",
            ] {
                args.push(a.to_string());
            }
        }

        args.join(" ")
    }
}

pub fn resolve_base_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        if exe_dir.join("config.toml").exists() || exe_dir.join("themes").is_dir() {
            return exe_dir.to_path_buf();
        }
        if let Some(parent) = exe_dir.parent().and_then(|p| p.parent())
            && (parent.join("config.toml").exists() || parent.join("themes").is_dir())
        {
            return parent.to_path_buf();
        }
        return exe_dir.to_path_buf();
    }

    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn load_or_create_config(base_dir: &Path) -> (LauncherConfig, PathBuf) {
    let path = base_dir.join("config.toml");
    let raw = match fs::read_to_string(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            // Never truncate a file another instance created after our initial read.
            match fs::File::create_new(&path) {
                Ok(mut file) => file
                    .write_all(DEFAULT_CONFIG_TOML.as_bytes())
                    .map(|_| DEFAULT_CONFIG_TOML.to_owned()),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => fs::read_to_string(&path),
                Err(e) => Err(e),
            }
        }
        other => other,
    };
    let mut cfg = match raw {
        Ok(raw) => toml::from_str(&raw).unwrap_or_else(|_| {
            eprintln!(
                "Invalid config at {}; using temporary defaults. Repair the file before saving.",
                path.display()
            );
            LauncherConfig::default()
        }),
        Err(e) => {
            eprintln!(
                "Cannot load {}: {e}; using temporary defaults.",
                path.display()
            );
            LauncherConfig::default()
        }
    };
    cfg.sanitize();
    (cfg, path)
}

// Apply changes to recognized fields, retaining keys from other versions. In
// particular, removing an optional known field is not the same as retaining it.
fn merge_config(raw: &mut toml::Value, old: &toml::Value, new: &toml::Value) -> Result<(), String> {
    if old == new {
        return Ok(());
    }
    if let (Some(source), Some(before), Some(after)) =
        (raw.as_table_mut(), old.as_table(), new.as_table())
    {
        for key in before.keys() {
            if !after.contains_key(key) {
                source.remove(key);
            }
        }
        for (key, value) in after {
            match (source.get_mut(key), before.get(key)) {
                (Some(slot), Some(orig)) => merge_config(slot, orig, value)?,
                (_, Some(orig)) if orig == value => {}
                _ => {
                    source.insert(key.to_string(), value.clone());
                }
            }
        }
    } else {
        // A changed array may have reordered presets. Do not silently discard or
        // reassign newer-version keys to a different preset.
        if has_unknown_keys(raw, old) {
            return Err("refusing to replace settings with unrecognized nested fields".into());
        }
        *raw = new.clone();
    }
    Ok(())
}

fn has_unknown_keys(raw: &toml::Value, known: &toml::Value) -> bool {
    match (raw, known) {
        (toml::Value::Table(raw), toml::Value::Table(known)) => raw
            .iter()
            .any(|(k, v)| known.get(k).is_none_or(|model| has_unknown_keys(v, model))),
        (toml::Value::Array(raw), toml::Value::Array(known)) => {
            raw.len() != known.len() || raw.iter().zip(known).any(|(v, m)| has_unknown_keys(v, m))
        }
        _ => false,
    }
}

// The temporary file is in the destination directory, so replacement cannot
// cross volumes. create_new prevents clobbering an unrelated stale temp file.
fn replace_config(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (temp, mut file) = loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = path.with_file_name(format!(".tokforge-config-{}-{n}.tmp", std::process::id()));
        match fs::File::create_new(&temp) {
            Ok(file) => break (temp, file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

pub fn save_config(path: &Path, cfg: &LauncherConfig) -> Result<(), String> {
    let serialize = |cfg: &LauncherConfig| {
        toml::Value::try_from(cfg).map_err(|e| format!("serialize config: {e}"))
    };
    let mut new = serialize(cfg)?;
    match fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_file() || meta.permissions().readonly() => {
            return Err(format!(
                "refusing to replace non-regular or read-only config: {}",
                path.display()
            ));
        }
        Ok(_) => {
            let refuse = || format!("refusing to overwrite invalid config: {}", path.display());
            let text =
                fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
            let mut source: toml::Value = toml::from_str(&text).map_err(|_| refuse())?;
            let old: LauncherConfig = source.clone().try_into().map_err(|_| refuse())?;
            let old = serialize(&old)?;
            if old == new {
                return Ok(());
            } // Preserve comments and avoid a disk write.
            merge_config(&mut source, &old, &new)?;
            new = source;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("inspect {}: {e}", path.display())),
    }
    let rendered = toml::to_string_pretty(&new).map_err(|e| format!("serialize config: {e}"))?;
    replace_config(path, rendered.as_bytes()).map_err(|e| format!("write {}: {e}", path.display()))
}

pub fn resolve_rel_path(base_dir: &Path, raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    let p = PathBuf::from(trimmed);
    if p.is_absolute() {
        p
    } else {
        let mut out = base_dir.to_path_buf();
        for seg in trimmed
            .split(['/', '\\'])
            .filter(|s| !s.is_empty() && *s != "." && *s != "..")
        {
            out.push(seg);
        }
        out
    }
}

pub fn resolve_profile_dir(base_dir: &Path, cfg: &LauncherConfig) -> PathBuf {
    crate::profiles::resolve_named_profile_dir(
        base_dir,
        &cfg.profile.active_profile,
        &cfg.profile.user_data_dir,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            loop {
                let dir = std::env::temp_dir().join(format!(
                    "tokforge-config-test-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match fs::create_dir(&dir) {
                    Ok(()) => return Self(dir),
                    Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(err) => panic!("create fixture: {err}"),
                }
            }
        }
        fn path(&self) -> PathBuf {
            self.0.join("config.toml")
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn autosave_never_overwrites_unusable_config() {
        let dir = Fixture::new();
        let path = dir.path();
        for raw in [
            b"[window".as_slice(),
            b"[window]\nwidth = 'not a number'",
            &[0xff, 0xfe],
        ] {
            fs::write(&path, raw).unwrap();
            let (cfg, _) = load_or_create_config(&dir.0);
            assert!(save_config(&path, &cfg).is_err());
            assert_eq!(fs::read(&path).unwrap(), raw);
        }
    }

    #[test]
    fn unchanged_save_preserves_comments_and_edits_keep_unknown_fields() {
        let dir = Fixture::new();
        let path = dir.path();
        let input = "# handwritten\n[window]\ntitle='Mine'\nx=12\nfuture_option='preserve'\n[upcoming]\nchips = [1, 2, 3]\n";
        fs::write(&path, input).unwrap();
        let (mut cfg, _) = load_or_create_config(&dir.0);
        save_config(&path, &cfg).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), input);
        cfg.window.title = "Edited".into();
        cfg.window.x = None;
        save_config(&path, &cfg).unwrap();
        let result = fs::read_to_string(&path).unwrap();
        let value = toml::from_str::<toml::Value>(&result).unwrap();
        assert_eq!(value["window"]["title"].as_str(), Some("Edited"));
        assert!(value["window"].get("x").is_none());
        assert_eq!(value["window"]["future_option"].as_str(), Some("preserve"));
        assert_eq!(value["upcoming"]["chips"].as_array().unwrap().len(), 3);
        assert_eq!(load_or_create_config(&dir.0).0.window.title, "Edited");
    }

    #[test]
    fn unknown_fields_in_changed_array_are_not_lost_or_reassigned() {
        fn value(s: &str) -> toml::Value {
            toml::from_str(s).unwrap()
        }
        let mut source = value("items=[{id='one',future=true}]");
        let original = source.clone();
        let old = value("items=[{id='one'}]");
        let new = value("items=[]");
        assert!(merge_config(&mut source, &old, &new).is_err());
        assert_eq!(source, original);
    }

    #[cfg(windows)]
    #[test]
    fn locked_destination_survives_failed_replacement_without_temp_files() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = Fixture::new();
        let path = dir.path();
        fs::write(&path, b"previous").unwrap();
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        assert!(replace_config(&path, b"new").is_err());
        drop(lock);
        assert_eq!(fs::read(&path).unwrap(), b"previous");
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }

    #[test]
    fn default_config_keeps_experimental_and_invasive_flags_off() {
        let cfg: LauncherConfig = toml::from_str(DEFAULT_CONFIG_TOML).expect("valid default toml");
        assert_eq!(cfg.network.filter_mode, FilterMode::Off);
        assert!(!cfg.performance.experimental_chromium_flags);
        assert!(!cfg.performance.low_memory_when_minimized);
        assert!(!cfg.performance.game_mode_auto);
        assert!(!cfg.performance.perf_hud);
        assert!(!cfg.profile.purge_cache_on_exit);
        assert_eq!(cfg.profile.disk_cache_mb, 0);
        assert!(!cfg.window.frameless);
        assert_eq!(cfg.window.backdrop_material, "none");
        assert!(!cfg.windows_native.enable_global_hotkeys);
        assert!(!cfg.windows_native.minimize_to_tray_on_close);
        assert!(!cfg.audio.normalizer_enabled);
        assert!(!cfg.audio.eq_enabled);
        assert_eq!(cfg.appearance.cursor_effect, "none");
        assert_eq!(cfg.appearance.sticker, "none");
        assert_eq!(cfg.appearance.shader, "none");
        assert!(!cfg.appearance.cinema_auto_hide_sidebar);
    }

    #[test]
    fn disk_cache_quota_injects_chromium_flags() {
        let mut cfg = LauncherConfig::default();
        assert!(!cfg.build_chromium_args().contains("--disk-cache-size="));
        cfg.profile.disk_cache_mb = 128;
        let args = cfg.build_chromium_args();
        assert!(args.contains("--disk-cache-size=134217728"));
        assert!(args.contains("--media-cache-size=134217728"));
    }

    #[test]
    fn sanitize_clamps_all_ranges() {
        let mut cfg = LauncherConfig::default();
        cfg.window.opacity = 0.01;
        cfg.window.backdrop_material = "invalid".into();
        cfg.engine.default_playback_rate = 99.0;
        cfg.audio.eq_bands = [50.0, -50.0, f32::NAN, 3.0, 0.0];
        cfg.video_filters.brightness = 9.0;
        cfg.sanitize();
        assert!((cfg.window.opacity - 0.35).abs() < 1e-4);
        assert_eq!(cfg.window.backdrop_material, "none");
        assert!((cfg.engine.default_playback_rate - 4.0).abs() < 1e-6);
        assert_eq!(cfg.audio.eq_bands, [12.0, -12.0, 0.0, 3.0, 0.0]);
        assert!((cfg.video_filters.brightness - 1.8).abs() < 1e-4);
    }
}
