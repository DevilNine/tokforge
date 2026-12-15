use crate::batch_dl::BatchDownloadSnapshot;
use crate::cache::CacheReport;
use crate::catalog::{CatalogSnapshot, ThemePreset};
use crate::config::{AppearanceConfig, AudioConfig, VideoFilterConfig};
use crate::feed_rules::FeedRulesConfig;
use crate::library::{
    CollectionRecord, LibrarySummary, PendingFavoriteRecord, VideoRecord, WatchQueueItem,
    WatchlistCreator,
};
use crate::net_filter::{FilterMode, NetworkStatsSnapshot};
use crate::plugins::{LoadedPluginPayload, PluginInfo};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
pub struct MonitorInfo {
    pub index: usize,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum IpcCommand {
    Ready,
    GetState,
    // Appearance & TokForge Studio
    SetTheme { name: String },
    ApplyPreset { preset_id: String },
    UpdateAppearance { appearance: AppearanceConfig },
    SaveCustomPreset { name: String },
    DeleteCustomPreset { preset_id: String },
    UploadCustomBg { filename: String, data_url: String },
    UploadCustomSticker { filename: String, data_url: String },
    // Plugins & SDK v2 (Fase 3 + v0.4)
    SetPluginEnabled { id: String, enabled: bool },
    SavePluginStorage { id: String, storage: Value },
    InstallPluginZip { zip_path: String },
    OpenPluginsFolder,
    // Window Win32, Split View & Monitor Presets (Fase 3 + Fase 4 + v0.4)
    SetWindowOptions {
        always_on_top: bool,
        frameless: bool,
        backdrop_material: String,
        opacity: f32,
        minimize_to_tray_on_close: bool,
        enable_global_hotkeys: bool,
        #[serde(default = "default_true_ipc")]
        enable_smtc: bool,
    },
    SetSplitView {
        enabled: bool,
        url: String,
        ratio: f32,
    },
    ApplyMonitorPreset {
        monitor_index: usize,
        preset: String,
    },
    ToggleMiniPlayer,
    WindowDrag,
    WindowMinimize,
    WindowClose,
    RegisterProtocol { enable: bool },
    // Player Pro, SMTC & Audio (Fase 4 + v0.4)
    SetPlayerPrefs {
        enable_player_hud: bool,
        default_playback_rate: f64,
        default_loop: bool,
        #[serde(default)]
        auto_advance: bool,
        preserves_pitch: bool,
    },
    UpdateNowPlaying {
        title: String,
        author: String,
        playing: bool,
    },
    UpdateAudio { audio: AudioConfig },
    UpdateVideoFilters { filters: VideoFilterConfig },
    OpenInMpv { url: String },
    SaveSnapshot { video_id: String, data_url: String },
    // Creator, SQLite Library v2, Queue, Watchlist & Batch DL (Fase 5 + v0.4)
    RecordWatchedVideo {
        video_id: String,
        url: String,
        author: String,
        description: String,
        kind: String,
    },
    ToggleLocalFavorite {
        video_id: String,
        url: String,
        author: String,
        description: String,
    },
    SetVideoTags { video_id: String, tags: String },
    SetVideoNotes { video_id: String, notes: String },
    SearchLibrary {
        query: String,
        only_favorites: bool,
        #[serde(default)]
        collection_id: Option<i64>,
    },
    CreateCollection { name: String },
    DeleteCollection { id: i64 },
    AddToCollection { collection_id: i64, video_id: String },
    ExportLibrary { format: String },
    ImportOfficialJson { path: String },
    BackupLibraryZstd,
    EnqueueWatch {
        video_id: String,
        url: String,
        author: String,
        description: String,
    },
    PlayNextWatchQueue,
    RemoveWatchQueue { id: i64 },
    UpsertWatchlist { author: String, notes: String },
    MarkWatchlistSeen { author: String, video_id: String },
    RemoveWatchlist { author: String },
    EnqueueBatchDownload {
        source: String,
        mode: String,
        #[serde(default)]
        collection_id: Option<i64>,
    },
    ClearBatchFinished,
    ResolvePendingFavorite { id: i64 },
    NavigateUrl { url: String },
    DownloadMedia {
        url: String,
        mode: String,
        a_sec: Option<f64>,
        b_sec: Option<f64>,
        #[serde(default)]
        copy_to_clipboard: bool,
    },
    ClipToObsidian {
        author: String,
        video_id: String,
        url: String,
        description: String,
        note: String,
        tags: String,
    },
    OpenDownloadsFolder,
    // Feed Rules, Selectors Override & Hardware Guard (Fase 6 + v0.4)
    UpdateFeedRules { rules: FeedRulesConfig },
    OpenFeedRulesFile,
    OpenSelectorsOverrideFile,
    ReloadSelectorsOverride,
    SetFilterMode { mode: FilterMode },
    ToggleDiagnosticBypass,
    ClearEngagementLog,
    OpenNetRulesFile,
    UpdateHardwareGuard {
        disk_cache_mb: u32,
        game_mode_auto: bool,
        perf_hud: bool,
        purge_cache_on_exit: bool,
        low_memory_when_minimized: bool,
    },
    SwitchProfile { name: String },
    CreateProfile { name: String },
    // Utilities
    CopyClipboard { text: String },
    PurgeCache,
    OpenDevTools,
    OpenThemesFolder,
    ReloadPage,
}

fn default_true_ipc() -> bool {
    true
}

#[derive(Debug, Serialize)]
pub struct AppearanceBundlePayload {
    pub appearance: AppearanceConfig,
    pub font_data_uri: Option<String>,
    pub font_weight: Option<String>,
    pub bg_image_data_uri: Option<String>,
    pub bg_shader_id: Option<String>,
    pub bg_shader_frag: Option<String>,
    pub sticker_data_uri: Option<String>,
    pub shader_frag: Option<String>,
    pub bg_color: String,
}

#[derive(Debug, Serialize)]
pub struct LauncherStatePayload {
    pub version: &'static str,
    pub safe_mode: bool,
    pub active_theme: String,
    pub available_themes: Vec<String>,
    pub active_profile: String,
    pub available_profiles: Vec<String>,
    pub appearance: AppearanceConfig,
    pub audio: AudioConfig,
    pub video_filters: VideoFilterConfig,
    pub feed_rules: FeedRulesConfig,
    pub custom_presets: Vec<ThemePreset>,
    pub catalog: CatalogSnapshot,
    pub plugins: Vec<PluginInfo>,
    pub monitors: Vec<MonitorInfo>,
    pub always_on_top: bool,
    pub frameless: bool,
    pub backdrop_material: String,
    pub window_opacity: f32,
    pub split_view_enabled: bool,
    pub split_view_url: String,
    pub split_view_ratio: f32,
    pub mini_player: bool,
    pub minimize_to_tray_on_close: bool,
    pub enable_global_hotkeys: bool,
    pub enable_smtc: bool,
    pub enable_player_hud: bool,
    pub default_playback_rate: f64,
    pub default_loop: bool,
    pub auto_advance: bool,
    pub preserves_pitch: bool,
    pub disk_cache_mb: u32,
    pub game_mode_auto: bool,
    pub game_mode_active_process: Option<String>,
    pub perf_hud: bool,
    pub rust_ram_mb: f64,
    pub experimental_chromium_flags: bool,
    pub low_memory_when_minimized: bool,
    pub purge_cache_on_exit: bool,
    pub network: NetworkStatsSnapshot,
    pub cache: CacheReport,
    pub library_summary: LibrarySummary,
    pub collections: Vec<CollectionRecord>,
    pub watch_queue: Vec<WatchQueueItem>,
    pub watchlist: Vec<WatchlistCreator>,
    pub batch_downloads: BatchDownloadSnapshot,
    pub pending_favorites: Vec<PendingFavoriteRecord>,
}

pub fn build_state_push_js(payload: &LauncherStatePayload) -> String {
    let json = serde_json::to_string(payload).unwrap_or_else(|_| "{}".to_string());
    format!("window.__TTRL_ON_STATE__ && window.__TTRL_ON_STATE__({json});")
}

pub fn build_library_results_js(items: &[VideoRecord]) -> String {
    let json = serde_json::to_string(items).unwrap_or_else(|_| "[]".to_string());
    format!("window.__TTRL_ON_LIBRARY__ && window.__TTRL_ON_LIBRARY__({json});")
}

pub fn build_plugins_push_js(plugins: &[LoadedPluginPayload]) -> String {
    let json = serde_json::to_string(plugins).unwrap_or_else(|_| "[]".to_string());
    format!("window.__TTRL_APPLY_PLUGINS__ && window.__TTRL_APPLY_PLUGINS__({json});")
}

pub fn build_selectors_override_js(css: &str) -> String {
    let css_json = serde_json::to_string(css).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        "window.__TTRL_APPLY_SELECTORS_OVERRIDE__ && window.__TTRL_APPLY_SELECTORS_OVERRIDE__({css_json});"
    )
}

pub fn build_theme_push_js(theme_name: &str, css: &str) -> String {
    let name_json =
        serde_json::to_string(theme_name).unwrap_or_else(|_| "\"default\"".to_string());
    let css_json = serde_json::to_string(css).unwrap_or_else(|_| "\"\"".to_string());
    format!("window.__TTRL_APPLY_THEME__ && window.__TTRL_APPLY_THEME__({name_json}, {css_json});")
}

pub fn build_appearance_push_js(bundle: &AppearanceBundlePayload) -> String {
    let json = serde_json::to_string(bundle).unwrap_or_else(|_| "{}".to_string());
    format!("window.__TTRL_APPLY_APPEARANCE__ && window.__TTRL_APPLY_APPEARANCE__({json});")
}

pub fn build_toast_push_js(message: &str) -> String {
    let msg_json = serde_json::to_string(message).unwrap_or_else(|_| "\"\"".to_string());
    format!("window.__TTRL_TOAST__ && window.__TTRL_TOAST__({msg_json});")
}

pub fn build_favorite_result_js(
    evt: &crate::net_filter::EngagementEvent,
    video_id: &str,
    url: &str,
    author: &str,
) -> String {
    let payload = serde_json::json!({
        "action": evt.action,
        "ok": evt.ok,
        "status_code": evt.status_code,
        "filter_mode": evt.filter_mode,
        "endpoint": evt.endpoint,
        "video_id": video_id,
        "url": url,
        "author": author,
    });
    format!("window.__TTRL_ON_FAVORITE_RESULT__ && window.__TTRL_ON_FAVORITE_RESULT__({payload});")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipc_deserializes_v03_and_v04_commands() {
        let p: IpcCommand =
            serde_json::from_str(r#"{"cmd":"set_plugin_enabled","id":"cinema-focus","enabled":true}"#)
                .expect("plugin cmd");
        assert!(matches!(p, IpcCommand::SetPluginEnabled { enabled: true, .. }));

        let sv: IpcCommand = serde_json::from_str(
            r#"{"cmd":"set_split_view","enabled":true,"url":"https://www.tiktok.com/explore","ratio":0.6}"#,
        )
        .expect("split view cmd");
        assert!(matches!(sv, IpcCommand::SetSplitView { enabled: true, .. }));

        let mon: IpcCommand = serde_json::from_str(
            r#"{"cmd":"apply_monitor_preset","monitor_index":1,"preset":"coluna_direita"}"#,
        )
        .expect("monitor preset cmd");
        assert!(matches!(mon, IpcCommand::ApplyMonitorPreset { monitor_index: 1, .. }));

        let np: IpcCommand = serde_json::from_str(
            r#"{"cmd":"update_now_playing","title":"Edit","author":"@op","playing":true}"#,
        )
        .expect("smtc cmd");
        assert!(matches!(np, IpcCommand::UpdateNowPlaying { playing: true, .. }));
    }
}
