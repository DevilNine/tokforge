#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod batch_dl;
mod cache;
mod catalog;
mod config;
mod e2e;
mod feed_rules;
mod ipc;
mod library;
mod media_tools;
mod net_filter;
mod plugins;
mod profiles;
mod selectors;
mod smtc;
mod themes;
mod webview_hook;
mod win32_native;

use batch_dl::{BatchDownloadManager, BatchDownloadSnapshot};
use cache::{CacheReport, measure_profile_cache, purge_disposable_cache};
use catalog::{
    CatalogSnapshot, ThemePreset, build_catalog_snapshot, builtin_presets,
    load_background_image_data_uri, load_background_shader_frag, load_font_data_uri,
    load_shader_frag, load_sticker_data_uri, save_custom_bg_data_url,
    save_custom_sticker_data_url, verify_assets_on_disk,
};
use config::{
    LauncherConfig, load_or_create_config, resolve_base_dir, resolve_profile_dir, resolve_rel_path,
    save_config,
};
use feed_rules::{FeedRulesConfig, ensure_default_feed_rules, load_feed_rules, save_feed_rules};
use ipc::{
    AppearanceBundlePayload, IpcCommand, LauncherStatePayload, MonitorInfo,
    build_appearance_push_js, build_favorite_result_js, build_library_results_js,
    build_plugins_push_js, build_selectors_override_js, build_state_push_js, build_theme_push_js,
    build_toast_push_js,
};
use library::LibraryDb;
use net_filter::{
    EngagementEvent, FilterMode, NetworkFilterState, evaluate_url, load_or_create_net_rules,
};
use plugins::{
    PluginInfo, install_plugin_zip, list_plugins, load_active_plugin_payloads, save_plugin_storage,
    set_plugin_enabled, spawn_plugins_watcher,
};
use profiles::{create_profile, list_profiles, sanitize_profile_name};
use selectors::{
    build_override_css, ensure_default_selectors_override, load_selectors_override,
    selectors_override_path,
};
use smtc::{SmtcAction, SmtcController};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::WindowExtWindows;
use tao::window::{Window, WindowBuilder};
use themes::{
    ensure_default_themes, list_available_themes, load_theme_css, sanitize_theme_name,
    spawn_theme_watcher,
};
use webview_hook::{
    NetworkFilterController, apply_native_profile_privacy, attach_passive_engagement_monitor,
};
use win32_native::{
    GlobalHotkeyAction, GlobalHotkeyController, TrayAction, TrayController,
    acquire_single_instance, apply_backdrop_material, apply_dark_titlebar, apply_window_opacity,
    compute_monitor_preset_rect, copy_file_to_clipboard_cf_hdrop, current_process_ram_mb,
    detect_heavy_process_running, load_window_icon, parse_deep_link_url, register_protocol_handler,
    spawn_deep_link_pipe_server, unregister_protocol_handler,
};
use wry::dpi::{PhysicalPosition as WryPhysPos, PhysicalSize as WryPhysSize};
use wry::{
    MemoryUsageLevel, Rect, Theme, WebContext, WebViewBuilder, WebViewBuilderExtWindows,
    WebViewExtWindows,
};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const EMBEDDED_CLEAN_ENGINE_JS: &str = include_str!("../engine/tiktok-clean-engine.user.js");
const EMBEDDED_PRO_MODULES_JS: &str = include_str!("../engine/pro-modules.js");
const EMBEDDED_LAUNCHER_BRIDGE_JS: &str = include_str!("../engine/launcher-bridge.js");

enum UserEvent {
    Ipc(IpcCommand),
    ThemeFilesChanged,
    PluginsChanged,
    EngagementObserved(EngagementEvent),
    Tray(TrayAction),
    GlobalHotkey(GlobalHotkeyAction),
    Smtc(SmtcAction),
    DeepLink(String),
    GameModeTick(Option<String>),
    BackgroundToast(String),
    BatchUpdated(String),
}

fn load_engine_script(base_dir: &Path, filename: &str, fallback: &str) -> String {
    let external = base_dir.join("engine").join(filename);
    fs::read_to_string(external).unwrap_or_else(|_| fallback.to_string())
}

#[derive(Default)]
struct AssetUriCache {
    font: Option<(String, Option<(String, String)>)>,
    bg_image: Option<(String, Option<String>)>,
    bg_shader: Option<(String, Option<(String, String)>)>,
    sticker: Option<(String, Option<String>)>,
    shader: Option<(String, Option<String>)>,
}

impl AssetUriCache {
    fn reset_mounted(&mut self) {
        self.bg_shader = None;
        self.shader = None;
    }

    fn invalidate_bg(&mut self) {
        self.bg_image = None;
        self.bg_shader = None;
    }

    fn invalidate_sticker(&mut self) {
        self.sticker = None;
    }

    fn font_uri(&mut self, assets_dir: &Path, family: &str) -> (Option<String>, Option<String>) {
        if family.is_empty() {
            return (None, None);
        }
        if let Some((k, v)) = &self.font
            && k == family
        {
            return match v {
                Some((u, w)) => (Some(u.clone()), Some(w.clone())),
                None => (None, None),
            };
        }
        let loaded = load_font_data_uri(assets_dir, family);
        let res = match &loaded {
            Some((u, w)) => (Some(u.clone()), Some(w.clone())),
            None => (None, None),
        };
        self.font = Some((family.to_string(), loaded));
        res
    }

    fn bg_image_uri(&mut self, assets_dir: &Path, bg_spec: &str) -> Option<String> {
        if let Some((k, v)) = &self.bg_image
            && k == bg_spec
        {
            return v.clone();
        }
        let loaded = load_background_image_data_uri(assets_dir, bg_spec);
        self.bg_image = Some((bg_spec.to_string(), loaded.clone()));
        loaded
    }

    fn bg_shader_pair(&mut self, assets_dir: &Path, bg_spec: &str) -> (Option<String>, Option<String>) {
        if let Some((k, v)) = &self.bg_shader
            && k == bg_spec
        {
            return match v {
                Some((id, frag)) => (Some(id.clone()), Some(frag.clone())),
                None => (None, None),
            };
        }
        let loaded = load_background_shader_frag(assets_dir, bg_spec);
        let res = match &loaded {
            Some((id, frag)) => (Some(id.clone()), Some(frag.clone())),
            None => (None, None),
        };
        self.bg_shader = Some((bg_spec.to_string(), loaded));
        res
    }

    fn sticker_uri(&mut self, assets_dir: &Path, sticker_spec: &str) -> Option<String> {
        if let Some((k, v)) = &self.sticker
            && k == sticker_spec
        {
            return v.clone();
        }
        let loaded = load_sticker_data_uri(assets_dir, sticker_spec);
        self.sticker = Some((sticker_spec.to_string(), loaded.clone()));
        loaded
    }

    fn shader_frag(&mut self, assets_dir: &Path, shader_id: &str) -> Option<String> {
        if let Some((k, v)) = &self.shader
            && k == shader_id
        {
            return v.clone();
        }
        let loaded = load_shader_frag(assets_dir, shader_id);
        self.shader = Some((shader_id.to_string(), loaded.clone()));
        loaded
    }
}

#[derive(Default)]
struct RuntimeCaches {
    cache_report: Option<(Instant, CacheReport)>,
    catalog: Option<CatalogSnapshot>,
    plugins: Option<Vec<PluginInfo>>,
    themes: Option<Vec<String>>,
    profiles: Option<Vec<String>>,
    feed_rules: Option<FeedRulesConfig>,
    monitors: Option<(Instant, Vec<MonitorInfo>)>,
}

impl RuntimeCaches {
    fn cache_report(&mut self, profile_dir: &Path, ttl_secs: u64) -> CacheReport {
        if let Some((at, rep)) = &self.cache_report
            && at.elapsed() < Duration::from_secs(ttl_secs)
        {
            return rep.clone();
        }
        let fresh = measure_profile_cache(profile_dir);
        self.cache_report = Some((Instant::now(), fresh.clone()));
        fresh
    }

    fn set_cache_report(&mut self, report: CacheReport) {
        self.cache_report = Some((Instant::now(), report));
    }

    fn catalog(&mut self, assets_dir: &Path) -> CatalogSnapshot {
        self.catalog
            .get_or_insert_with(|| build_catalog_snapshot(assets_dir))
            .clone()
    }

    fn plugins(&mut self, plugins_dir: &Path) -> Vec<PluginInfo> {
        self.plugins
            .get_or_insert_with(|| list_plugins(plugins_dir))
            .clone()
    }

    fn themes(&mut self, themes_dir: &Path) -> Vec<String> {
        self.themes
            .get_or_insert_with(|| list_available_themes(themes_dir))
            .clone()
    }

    fn profiles(&mut self, base_dir: &Path) -> Vec<String> {
        self.profiles
            .get_or_insert_with(|| list_profiles(base_dir))
            .clone()
    }

    fn feed_rules(&mut self, base_dir: &Path) -> FeedRulesConfig {
        self.feed_rules
            .get_or_insert_with(|| load_feed_rules(base_dir))
            .clone()
    }

    fn monitors(&mut self, window: &Window) -> Vec<MonitorInfo> {
        if let Some((at, mons)) = &self.monitors
            && at.elapsed() < Duration::from_secs(5)
        {
            return mons.clone();
        }
        let fresh = collect_monitors(window);
        self.monitors = Some((Instant::now(), fresh.clone()));
        fresh
    }
}

fn push_appearance_and_effect_cached(
    webview: &wry::WebView,
    assets_dir: &Path,
    cfg: &LauncherConfig,
    cache: &mut AssetUriCache,
) {
    let app = &cfg.appearance;
    let (font_data_uri, font_weight) = cache.font_uri(assets_dir, &app.font_family);
    let bg_image_data_uri = cache.bg_image_uri(assets_dir, &app.background);
    let (bg_shader_id, bg_shader_frag) = cache.bg_shader_pair(assets_dir, &app.background);
    let sticker_data_uri = cache.sticker_uri(assets_dir, &app.sticker);
    let shader_frag = cache.shader_frag(assets_dir, &app.shader);

    let bundle = AppearanceBundlePayload {
        appearance: app.clone(),
        font_data_uri,
        font_weight,
        bg_image_data_uri,
        bg_shader_id,
        bg_shader_frag,
        sticker_data_uri,
        shader_frag,
        bg_color: "#05060b".to_string(),
    };

    let _ = webview.evaluate_script(&build_appearance_push_js(&bundle));
}

fn build_appearance_bundle(assets_dir: &Path, cfg: &LauncherConfig) -> AppearanceBundlePayload {
    let app = &cfg.appearance;
    let (font_data_uri, font_weight) = if app.font_family.is_empty() {
        (None, None)
    } else {
        match load_font_data_uri(assets_dir, &app.font_family) {
            Some((uri, weight)) => (Some(uri), Some(weight)),
            None => (None, None),
        }
    };

    let bg_image_data_uri = load_background_image_data_uri(assets_dir, &app.background);
    let (bg_shader_id, bg_shader_frag) = match load_background_shader_frag(assets_dir, &app.background) {
        Some((id, frag)) => (Some(id), Some(frag)),
        None => (None, None),
    };
    let sticker_data_uri = load_sticker_data_uri(assets_dir, &app.sticker);
    let shader_frag = load_shader_frag(assets_dir, &app.shader);

    AppearanceBundlePayload {
        appearance: app.clone(),
        font_data_uri,
        font_weight,
        bg_image_data_uri,
        bg_shader_id,
        bg_shader_frag,
        sticker_data_uri,
        shader_frag,
        bg_color: "#05060b".to_string(),
    }
}

pub(crate) fn push_appearance_and_effect(
    webview: &wry::WebView,
    assets_dir: &Path,
    cfg: &LauncherConfig,
) {
    let bundle = build_appearance_bundle(assets_dir, cfg);
    let _ = webview.evaluate_script(&build_appearance_push_js(&bundle));
}

pub(crate) fn build_init_script(
    base_dir: &Path,
    cfg: &LauncherConfig,
    initial_css: &str,
) -> String {
    let mut script = String::with_capacity(260_000);

    let theme_name_json =
        serde_json::to_string(&cfg.engine.active_theme).unwrap_or_else(|_| "\"default\"".into());
    let theme_css_json = serde_json::to_string(initial_css).unwrap_or_else(|_| "\"\"".into());
    let hud_enabled = if cfg.engine.enable_player_hud {
        "true"
    } else {
        "false"
    };
    let rate = cfg.engine.default_playback_rate;
    let loop_on = if cfg.engine.default_loop {
        "true"
    } else {
        "false"
    };
    let pitch = if cfg.engine.preserves_pitch {
        "true"
    } else {
        "false"
    };
    let frameless = if cfg.window.frameless {
        "true"
    } else {
        "false"
    };
    let enable_smtc = if cfg.windows_native.enable_smtc {
        "true"
    } else {
        "false"
    };

    script.push_str("(function() {\n");
    script.push_str("  if (window.top !== window.self) return;\n");
    script.push_str("  var __h = (window.location && window.location.hostname) || '';\n");
    script.push_str("  if (!/(^|\\.)tiktok\\.com$/i.test(__h)) return;\n");
    script.push_str(&format!(
        "  window.__TTRL_BOOT__ = {{ version: '{APP_VERSION}', themeName: {theme_name_json}, themeCss: {theme_css_json}, enablePlayerHud: {hud_enabled}, defaultPlaybackRate: {rate}, defaultLoop: {loop_on}, preservesPitch: {pitch}, frameless: {frameless}, enableSmtc: {enable_smtc} }};\n"
    ));

    // Pro Modules (Player Pro, Audio/EQ, Shaders, Cursors, Stickers, Perf HUD, Frameless Titlebar, Plugin Runner)
    let pro_js = load_engine_script(base_dir, "pro-modules.js", EMBEDDED_PRO_MODULES_JS);
    script.push_str(&pro_js);
    script.push('\n');

    // Main Launcher Bridge + 6-tab Studio UI
    let bridge_js = load_engine_script(base_dir, "launcher-bridge.js", EMBEDDED_LAUNCHER_BRIDGE_JS);
    script.push_str(&bridge_js);
    script.push('\n');

    if cfg.engine.enable_clean_engine && !cfg.engine.safe_mode {
        let clean_js = load_engine_script(
            base_dir,
            "tiktok-clean-engine.user.js",
            EMBEDDED_CLEAN_ENGINE_JS,
        );
        script.push_str(&clean_js);
        script.push('\n');
    }

    script.push_str("})();\n");
    script
}

fn run_cli_if_requested(base_dir: &Path, cfg: &mut LauncherConfig) -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return None;
    }

    // Parse launch modifiers that still launch GUI (--safe-mode, --profile <name>, or deep link URL)
    let mut i = 0;
    let mut saw_cli_cmd = false;
    while i < args.len() {
        match args[i].as_str() {
            "--safe-mode" => {
                cfg.engine.safe_mode = true;
                i += 1;
            }
            "--profile" => {
                if let Some(name) = args.get(i + 1) {
                    cfg.profile.active_profile = sanitize_profile_name(name);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            other if parse_deep_link_url(other).is_some() => {
                if let Some(u) = parse_deep_link_url(other) {
                    cfg.window.start_url = u;
                }
                i += 1;
            }
            _ => {
                saw_cli_cmd = true;
                break;
            }
        }
    }
    if !saw_cli_cmd {
        return None;
    }

    let themes_dir = base_dir.join("themes");
    let assets_dir = base_dir.join("assets");
    let plugins_dir = base_dir.join("plugins");
    ensure_default_themes(&themes_dir);
    let profile_dir = resolve_profile_dir(base_dir, cfg);

    match args[i].as_str() {
        "--help" | "-h" => {
            println!("TokForge v{APP_VERSION} (Rust + Edge WebView2 Desktop Client for TikTok Web)");
            println!("Usage:");
            println!("  tokforge.exe                         Launch GUI");
            println!("  tokforge.exe --safe-mode             Launch without plugins and Clean Engine");
            println!("  tokforge.exe --profile <name>        Launch in an isolated profile");
            println!("  tokforge.exe --check                 Headless self-check JSON");
            println!("  tokforge.exe --print-config          Print effective config.toml");
            println!("  tokforge.exe --list-themes           List presets, plugins, and profiles");
            println!("  tokforge.exe --test-filter URL       Test network filter (off/safe/strict)");
            println!("  tokforge.exe --purge-cache           Purge disposable caches (preserves login)");
            println!("  tokforge.exe --register-protocol     Register tiktok-rust:// in HKCU");
            println!("  tokforge.exe --unregister-protocol   Remove tiktok-rust:// from HKCU");
            println!("  tokforge.exe --e2e [dir]             Headless E2E suite against tiktok.com");
            println!("  tokforge.exe --foryou-audit [dir]    DOM + FPS audit on For You feed");
            println!("  tokforge.exe --doctor                DOM selector health check");
            println!("  tokforge.exe --net-audit             Passive live network host telemetry audit");
            println!("  tokforge.exe --capture-docs [dir]    Capture 4 showcase PNGs off-screen");
            Some(0)
        }
        "--print-config" => match toml::to_string_pretty(cfg) {
            Ok(s) => {
                println!("{s}");
                Some(0)
            }
            Err(e) => {
                eprintln!("Erro ao serializar config: {e}");
                Some(1)
            }
        },
        "--list-themes" => {
            println!("TokForge Presets:");
            for p in builtin_presets() {
                let m = if p.id == cfg.appearance.preset_id { "*" } else { " " };
                println!("{m} {} [font={}, bg={}, shader={}, accent={}]", p.id, p.font, p.background, p.shader, p.accent);
            }
            println!("\nPlugins ({}):", plugins_dir.display());
            for pl in list_plugins(&plugins_dir) {
                println!("  [{}] {} v{} — {}", if pl.enabled { "ON" } else { "OFF" }, pl.id, pl.version, pl.name);
            }
            println!("\nPerfis disponiveis:");
            for pr in list_profiles(base_dir) {
                let m = if pr == cfg.profile.active_profile { "*" } else { " " };
                println!("{m} {pr}");
            }
            Some(0)
        }
        "--test-filter" => {
            let Some(url) = args.get(i + 1) else {
                eprintln!("Informe uma URL: --test-filter <URL>");
                return Some(2);
            };
            println!("URL: {url}");
            println!("Modo atual ({}): {:?}", cfg.network.filter_mode.as_str(), evaluate_url(url, cfg.network.filter_mode, false));
            println!("Modo safe:        {:?}", evaluate_url(url, FilterMode::Safe, false));
            println!("Modo strict:      {:?}", evaluate_url(url, FilterMode::Strict, false));
            Some(0)
        }
        "--purge-cache" => {
            let report = purge_disposable_cache(&profile_dir);
            println!("{}", serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".into()));
            Some(0)
        }
        "--register-protocol" => {
            let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("tiktok-rust-launcher.exe"));
            match register_protocol_handler(&exe) {
                Ok(()) => {
                    println!("Protocolo tiktok-rust:// registrado em HKCU.");
                    Some(0)
                }
                Err(e) => {
                    eprintln!("Erro: {e}");
                    Some(1)
                }
            }
        }
        "--unregister-protocol" => {
            let _ = unregister_protocol_handler();
            println!("Protocolo tiktok-rust:// removido de HKCU.");
            Some(0)
        }
        "--e2e" => {
            let out_dir = args
                .get(i + 1)
                .map(PathBuf::from)
                .unwrap_or_else(|| base_dir.join("e2e-artifacts"));
            Some(e2e::run_e2e_suite(base_dir, cfg, out_dir))
        }
        "--foryou-audit" => {
            let out_dir = args
                .get(i + 1)
                .map(PathBuf::from)
                .unwrap_or_else(|| base_dir.join("e2e-artifacts"));
            Some(e2e::run_foryou_audit(base_dir, cfg, out_dir))
        }
        "--doctor" => Some(e2e::run_dom_doctor(base_dir, cfg)),
        "--net-audit" => Some(e2e::run_net_audit(base_dir, cfg)),
        "--capture-docs" => {
            let out_dir = args
                .get(i + 1)
                .map(PathBuf::from)
                .unwrap_or_else(|| base_dir.join("docs").join("screenshots"));
            Some(e2e::run_capture_docs(base_dir, cfg, out_dir))
        }
        "--check" => {
            let webview2_ver = wry::webview_version().unwrap_or_else(|_| "NOT_FOUND".to_string());
            let themes = list_available_themes(&themes_dir);
            let active_css = load_theme_css(&themes_dir, &cfg.engine.active_theme);
            let init_script = build_init_script(base_dir, cfg, &active_css);
            let cache_info = measure_profile_cache(&profile_dir);
            let assets_counts = verify_assets_on_disk(&assets_dir);
            let plugins_list = list_plugins(&plugins_dir);
            let custom_net = load_or_create_net_rules(base_dir);
            let feed_rules_cfg = load_feed_rules(base_dir);
            let sel_override = load_selectors_override(base_dir);
            let db_ok = LibraryDb::open(&base_dir.join("data").join("library.db"))
                .map(|db| db.summary())
                .ok();

            let check_json = serde_json::json!({
                "status": if webview2_ver != "NOT_FOUND" { "OK" } else { "MISSING_WEBVIEW2" },
                "version": APP_VERSION,
                "icon_embedded": load_window_icon().is_some(),
                "base_dir": base_dir.display().to_string(),
                "active_profile": cfg.profile.active_profile,
                "available_profiles": list_profiles(base_dir),
                "profile_dir": profile_dir.display().to_string(),
                "webview2_runtime": webview2_ver,
                "chromium_args": cfg.build_chromium_args(),
                "network": {
                    "filter_mode": cfg.network.filter_mode,
                    "wildcard_star_used": false,
                    "custom_net_rules": custom_net.len(),
                    "monitor_engagement_sync": cfg.network.monitor_engagement_sync
                },
                "feature_flags": {
                    "frameless": cfg.window.frameless,
                    "backdrop_material": cfg.window.backdrop_material,
                    "split_view_enabled": cfg.window.split_view_enabled,
                    "disk_cache_mb": cfg.profile.disk_cache_mb,
                    "experimental_chromium_flags": cfg.performance.experimental_chromium_flags,
                    "low_memory_when_minimized": cfg.performance.low_memory_when_minimized,
                    "game_mode_auto": cfg.performance.game_mode_auto,
                    "perf_hud": cfg.performance.perf_hud,
                    "enable_global_hotkeys": cfg.windows_native.enable_global_hotkeys,
                    "enable_smtc": cfg.windows_native.enable_smtc,
                    "auto_advance": cfg.engine.auto_advance,
                    "feed_rules_enabled": feed_rules_cfg.enabled,
                    "audio_normalizer": cfg.audio.normalizer_enabled,
                    "audio_eq": cfg.audio.eq_enabled,
                    "audio_reactive": cfg.audio.audio_reactive,
                    "purge_cache_on_exit": cfg.profile.purge_cache_on_exit
                },
                "selectors_override_active": !build_override_css(&sel_override, true).is_empty(),
                "assets_verified": assets_counts,
                "plugins_discovered": plugins_list.len(),
                "sqlite_library": db_ok,
                "themes_available": themes,
                "init_script_bytes": init_script.len(),
                "cache": cache_info
            });
            println!("{}", serde_json::to_string_pretty(&check_json).unwrap_or_else(|_| "{}".into()));
            Some(if webview2_ver != "NOT_FOUND" { 0 } else { 1 })
        }
        unknown => {
            eprintln!("Flag desconhecida: {unknown} (use --help)");
            Some(2)
        }
    }
}

fn collect_monitors(window: &Window) -> Vec<MonitorInfo> {
    window
        .available_monitors()
        .enumerate()
        .map(|(index, m)| {
            let size = m.size();
            let pos = m.position();
            let name = m
                .name()
                .unwrap_or_else(|| format!("Monitor {}", index + 1));
            MonitorInfo {
                index,
                name,
                width: size.width,
                height: size.height,
                x: pos.x,
                y: pos.y,
            }
        })
        .collect()
}

fn sync_webview_layout(
    window: &Window,
    primary: &wry::WebView,
    split: Option<&wry::WebView>,
    split_enabled: bool,
    ratio: f32,
) {
    let size = window.inner_size();
    let w = size.width.max(1);
    let h = size.height.max(1);
    if split_enabled && let Some(s) = split {
        let clamped = ratio.clamp(0.35, 0.80);
        let left_w = ((w as f32) * clamped).round().max(320.0).min((w.saturating_sub(260)).max(1) as f32) as u32;
        let right_w = w.saturating_sub(left_w).max(1);
        let _ = primary.set_bounds(Rect {
            position: WryPhysPos::new(0, 0).into(),
            size: WryPhysSize::new(left_w, h).into(),
        });
        let _ = s.set_bounds(Rect {
            position: WryPhysPos::new(left_w as i32, 0).into(),
            size: WryPhysSize::new(right_w, h).into(),
        });
        let _ = s.set_visible(true);
    } else {
        if let Some(s) = split {
            let _ = s.set_visible(false);
        }
        let _ = primary.set_bounds(Rect {
            position: WryPhysPos::new(0, 0).into(),
            size: WryPhysSize::new(w, h).into(),
        });
    }
}

fn create_split_webview(
    window: &Window,
    web_context: &mut WebContext,
    target_url: &str,
    chromium_args: &str,
) -> Option<wry::WebView> {
    let size = window.inner_size();
    let mut sb = WebViewBuilder::new_with_web_context(web_context)
        .with_url(target_url)
        .with_theme(Theme::Dark)
        .with_devtools(false)
        .with_bounds(Rect {
            position: WryPhysPos::new(0, 0).into(),
            size: WryPhysSize::new((size.width / 2).max(1), size.height.max(1)).into(),
        });
    if !chromium_args.is_empty() {
        sb = sb.with_additional_browser_args(chromium_args);
    }
    sb.build_as_child(window).ok()
}

fn persist_window_geometry(window: &Window, cfg: &mut LauncherConfig, config_path: &Path) {
    if let Ok(pos) = window.outer_position() {
        cfg.window.x = Some(pos.x);
        cfg.window.y = Some(pos.y);
    }
    let scale = window.scale_factor();
    let log = window.inner_size().to_logical::<u32>(scale);
    if log.width >= 380 && log.height >= 500 {
        cfg.window.width = log.width;
        cfg.window.height = log.height;
    }
    let _ = save_config(config_path, cfg);
}

#[allow(clippy::too_many_arguments)]
fn build_state_payload_cached(
    window: &Window,
    base_dir: &Path,
    cfg: &LauncherConfig,
    themes_dir: &Path,
    assets_dir: &Path,
    plugins_dir: &Path,
    profile_dir: &Path,
    mini_player: bool,
    game_mode_proc: Option<String>,
    filter_state: &NetworkFilterState,
    library_db: Option<&LibraryDb>,
    batch_mgr: Option<&BatchDownloadManager>,
    caches: &mut RuntimeCaches,
    cache_ttl_secs: u64,
) -> LauncherStatePayload {
    let (library_summary, pending_favorites, collections, watch_queue, watchlist) = match library_db
    {
        Some(db) => (
            db.summary(),
            db.list_pending_favorites(25),
            db.list_collections(),
            db.list_watch_queue(40),
            db.list_watchlist(),
        ),
        None => (
            library::LibrarySummary {
                total_videos: 0,
                local_favorites: 0,
                pending_favorites: 0,
                collections_count: 0,
                watch_queue_count: 0,
                watchlist_count: 0,
            },
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ),
    };

    let batch_downloads = batch_mgr.map(|b| b.snapshot()).unwrap_or(BatchDownloadSnapshot {
        total: 0,
        queued: 0,
        running: 0,
        done: 0,
        failed: 0,
        items: Vec::new(),
    });

    LauncherStatePayload {
        version: APP_VERSION,
        safe_mode: cfg.engine.safe_mode,
        active_theme: cfg.engine.active_theme.clone(),
        available_themes: caches.themes(themes_dir),
        active_profile: cfg.profile.active_profile.clone(),
        available_profiles: caches.profiles(base_dir),
        appearance: cfg.appearance.clone(),
        audio: cfg.audio.clone(),
        video_filters: cfg.video_filters.clone(),
        feed_rules: caches.feed_rules(base_dir),
        custom_presets: cfg.custom_presets.clone(),
        catalog: caches.catalog(assets_dir),
        plugins: caches.plugins(plugins_dir),
        monitors: caches.monitors(window),
        always_on_top: cfg.window.always_on_top,
        frameless: cfg.window.frameless,
        backdrop_material: cfg.window.backdrop_material.clone(),
        window_opacity: cfg.window.opacity,
        split_view_enabled: cfg.window.split_view_enabled,
        split_view_url: cfg.window.split_view_url.clone(),
        split_view_ratio: cfg.window.split_view_ratio,
        mini_player,
        minimize_to_tray_on_close: cfg.windows_native.minimize_to_tray_on_close,
        enable_global_hotkeys: cfg.windows_native.enable_global_hotkeys,
        enable_smtc: cfg.windows_native.enable_smtc,
        enable_player_hud: cfg.engine.enable_player_hud,
        default_playback_rate: cfg.engine.default_playback_rate,
        default_loop: cfg.engine.default_loop,
        auto_advance: cfg.engine.auto_advance,
        preserves_pitch: cfg.engine.preserves_pitch,
        disk_cache_mb: cfg.profile.disk_cache_mb,
        game_mode_auto: cfg.performance.game_mode_auto,
        game_mode_active_process: game_mode_proc,
        perf_hud: cfg.performance.perf_hud,
        rust_ram_mb: (current_process_ram_mb() * 10.0).round() / 10.0,
        experimental_chromium_flags: cfg.performance.experimental_chromium_flags,
        low_memory_when_minimized: cfg.performance.low_memory_when_minimized,
        purge_cache_on_exit: cfg.profile.purge_cache_on_exit,
        network: filter_state.snapshot(),
        cache: caches.cache_report(profile_dir, cache_ttl_secs),
        library_summary,
        collections,
        watch_queue,
        watchlist,
        batch_downloads,
        pending_favorites,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_state_payload(
    base_dir: &Path,
    cfg: &LauncherConfig,
    themes_dir: &Path,
    assets_dir: &Path,
    plugins_dir: &Path,
    profile_dir: &Path,
    mini_player: bool,
    game_mode_proc: Option<String>,
    filter_state: &NetworkFilterState,
    library_db: Option<&LibraryDb>,
    batch_mgr: Option<&BatchDownloadManager>,
    monitors: Vec<MonitorInfo>,
) -> LauncherStatePayload {
    let (library_summary, pending_favorites, collections, watch_queue, watchlist) = match library_db
    {
        Some(db) => (
            db.summary(),
            db.list_pending_favorites(25),
            db.list_collections(),
            db.list_watch_queue(40),
            db.list_watchlist(),
        ),
        None => (
            library::LibrarySummary {
                total_videos: 0,
                local_favorites: 0,
                pending_favorites: 0,
                collections_count: 0,
                watch_queue_count: 0,
                watchlist_count: 0,
            },
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ),
    };

    let batch_downloads = batch_mgr.map(|b| b.snapshot()).unwrap_or(BatchDownloadSnapshot {
        total: 0,
        queued: 0,
        running: 0,
        done: 0,
        failed: 0,
        items: Vec::new(),
    });

    LauncherStatePayload {
        version: APP_VERSION,
        safe_mode: cfg.engine.safe_mode,
        active_theme: cfg.engine.active_theme.clone(),
        available_themes: list_available_themes(themes_dir),
        active_profile: cfg.profile.active_profile.clone(),
        available_profiles: list_profiles(base_dir),
        appearance: cfg.appearance.clone(),
        audio: cfg.audio.clone(),
        video_filters: cfg.video_filters.clone(),
        feed_rules: load_feed_rules(base_dir),
        custom_presets: cfg.custom_presets.clone(),
        catalog: build_catalog_snapshot(assets_dir),
        plugins: list_plugins(plugins_dir),
        monitors,
        always_on_top: cfg.window.always_on_top,
        frameless: cfg.window.frameless,
        backdrop_material: cfg.window.backdrop_material.clone(),
        window_opacity: cfg.window.opacity,
        split_view_enabled: cfg.window.split_view_enabled,
        split_view_url: cfg.window.split_view_url.clone(),
        split_view_ratio: cfg.window.split_view_ratio,
        mini_player,
        minimize_to_tray_on_close: cfg.windows_native.minimize_to_tray_on_close,
        enable_global_hotkeys: cfg.windows_native.enable_global_hotkeys,
        enable_smtc: cfg.windows_native.enable_smtc,
        enable_player_hud: cfg.engine.enable_player_hud,
        default_playback_rate: cfg.engine.default_playback_rate,
        default_loop: cfg.engine.default_loop,
        auto_advance: cfg.engine.auto_advance,
        preserves_pitch: cfg.engine.preserves_pitch,
        disk_cache_mb: cfg.profile.disk_cache_mb,
        game_mode_auto: cfg.performance.game_mode_auto,
        game_mode_active_process: game_mode_proc,
        perf_hud: cfg.performance.perf_hud,
        rust_ram_mb: (current_process_ram_mb() * 10.0).round() / 10.0,
        experimental_chromium_flags: cfg.performance.experimental_chromium_flags,
        low_memory_when_minimized: cfg.performance.low_memory_when_minimized,
        purge_cache_on_exit: cfg.profile.purge_cache_on_exit,
        network: filter_state.snapshot(),
        cache: measure_profile_cache(profile_dir),
        library_summary,
        collections,
        watch_queue,
        watchlist,
        batch_downloads,
        pending_favorites,
    }
}

pub(crate) fn apply_preset_by_id(cfg: &mut LauncherConfig, preset_id: &str) -> Option<String> {
    let found = builtin_presets()
        .into_iter()
        .chain(cfg.custom_presets.iter().cloned())
        .find(|p| p.id == preset_id)?;

    cfg.appearance.preset_id = found.id;
    cfg.appearance.background = found.background;
    cfg.appearance.shader = if found.shader.is_empty() {
        "none".to_string()
    } else {
        found.shader
    };
    cfg.appearance.font_family = found.font;
    cfg.appearance.text_color = found.text_color;
    cfg.appearance.accent_color = found.accent;
    cfg.appearance.bg_dim = found.bg_dim;
    cfg.appearance.bg_blur = found.bg_blur;
    cfg.appearance.surface_opacity = found.surface_opacity;
    cfg.sanitize();
    Some(found.name)
}

fn main() {
    let base_dir = resolve_base_dir();
    let (mut cfg, config_path) = load_or_create_config(&base_dir);

    if let Some(exit_code) = run_cli_if_requested(&base_dir, &mut cfg) {
        std::process::exit(exit_code);
    }

    let deep_link_arg = std::env::args().skip(1).find_map(|a| parse_deep_link_url(&a));
    let Some(_instance_guard) = acquire_single_instance(&cfg.window.title, deep_link_arg.as_deref())
    else {
        return;
    };

    let themes_dir = base_dir.join("themes");
    let assets_dir = base_dir.join("assets");
    let plugins_dir = base_dir.join("plugins");
    ensure_default_themes(&themes_dir);
    let _ = fs::create_dir_all(&plugins_dir);

    let profile_dir = resolve_profile_dir(&base_dir, &cfg);
    let _ = fs::create_dir_all(&profile_dir);

    let library_db = LibraryDb::open(&base_dir.join("data").join("library.db")).ok();
    let custom_net_hosts = load_or_create_net_rules(&base_dir);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut win_builder = WindowBuilder::new()
        .with_title(&cfg.window.title)
        .with_inner_size(LogicalSize::new(cfg.window.width, cfg.window.height))
        .with_decorations(!cfg.window.frameless)
        .with_always_on_top(cfg.window.always_on_top)
        .with_window_icon(load_window_icon());

    if let (Some(x), Some(y)) = (cfg.window.x, cfg.window.y)
        && x > -4000
        && x < 8000
        && y > -2000
        && y < 4000
    {
        win_builder = win_builder.with_position(PhysicalPosition::new(x, y));
    }

    let window = win_builder
        .build(&event_loop)
        .expect("failed to create launcher window");

    if cfg.window.dark_titlebar {
        apply_dark_titlebar(window.hwnd(), true);
    }
    apply_backdrop_material(window.hwnd(), &cfg.window.backdrop_material);
    apply_window_opacity(window.hwnd(), cfg.window.opacity);

    let initial_css = load_theme_css(&themes_dir, &cfg.engine.active_theme);
    let init_script = build_init_script(&base_dir, &cfg, &initial_css);
    let chromium_args = cfg.build_chromium_args();
    let _ = ensure_default_feed_rules(&base_dir);
    let _ = ensure_default_selectors_override(&base_dir);

    let mut web_context = WebContext::new(Some(profile_dir.clone()));

    let init_size = window.inner_size();
    let ipc_proxy = proxy.clone();
    let mut builder = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(&cfg.window.start_url)
        .with_theme(Theme::Dark)
        .with_devtools(cfg.performance.enable_devtools)
        .with_bounds(Rect {
            position: WryPhysPos::new(0, 0).into(),
            size: WryPhysSize::new(init_size.width.max(1), init_size.height.max(1)).into(),
        })
        .with_initialization_script(&init_script)
        .with_ipc_handler(move |req| {
            if let Ok(cmd) = serde_json::from_str::<IpcCommand>(req.body()) {
                let _ = ipc_proxy.send_event(UserEvent::Ipc(cmd));
            }
        });

    if !chromium_args.is_empty() {
        builder = builder.with_additional_browser_args(&chromium_args);
    }

    let webview = builder
        .build_as_child(&window)
        .expect("failed to build WebView2");
    let mut split_webview: Option<wry::WebView> = if cfg.window.split_view_enabled {
        let target_url = parse_deep_link_url(&cfg.window.split_view_url)
            .unwrap_or_else(|| "https://www.tiktok.com/explore".to_string());
        create_split_webview(&window, &mut web_context, &target_url, &chromium_args)
    } else {
        None
    };
    if split_webview.is_some() {
        sync_webview_layout(
            &window,
            &webview,
            split_webview.as_ref(),
            cfg.window.split_view_enabled,
            cfg.window.split_view_ratio,
        );
    }

    // Windows 11/10 System Media Transport Controls (SMTC — #1)
    let smtc_proxy = proxy.clone();
    let mut smtc = if cfg.windows_native.enable_smtc {
        SmtcController::attach(window.hwnd(), move |act| {
            let _ = smtc_proxy.send_event(UserEvent::Smtc(act));
        })
    } else {
        None
    };

    // Managed Batch Download Worker Pool (#5)
    let batch_proxy = proxy.clone();
    let batch_mgr = BatchDownloadManager::start(2, move |msg| {
        let _ = batch_proxy.send_event(UserEvent::BatchUpdated(msg));
    });

    let filter_state =
        NetworkFilterState::with_custom_hosts(cfg.network.filter_mode, custom_net_hosts);
    let mut filter_controller = NetworkFilterController::attach(&webview, filter_state.clone()).ok();
    if let Some(ctrl) = filter_controller.as_mut() {
        ctrl.sync_patterns(filter_state.active_webview_patterns());
    }
    apply_native_profile_privacy(&webview, cfg.network.filter_mode, false);

    let last_watched_meta: Arc<Mutex<(String, String, String)>> =
        Arc::new(Mutex::new((String::new(), String::new(), String::new())));

    if cfg.network.monitor_engagement_sync {
        let eng_proxy = proxy.clone();
        let _ = attach_passive_engagement_monitor(&webview, filter_state.clone(), move |evt| {
            let _ = eng_proxy.send_event(UserEvent::EngagementObserved(evt));
        });
    }

    // Named Pipe deep-link listener
    let pipe_proxy = proxy.clone();
    spawn_deep_link_pipe_server(move |msg| {
        let _ = pipe_proxy.send_event(UserEvent::DeepLink(msg));
    });

    // System Tray
    let tray_proxy = proxy.clone();
    let _tray = if cfg.windows_native.enable_tray {
        TrayController::create(move |action| {
            let _ = tray_proxy.send_event(UserEvent::Tray(action));
        })
    } else {
        None
    };

    // Global Hotkeys (opt-in, OFF by default)
    let ghk_proxy = proxy.clone();
    let mut global_hotkeys = GlobalHotkeyController::new(move |action| {
        let _ = ghk_proxy.send_event(UserEvent::GlobalHotkey(action));
    });
    if let Some(ghk) = global_hotkeys.as_mut() {
        ghk.set_enabled(cfg.windows_native.enable_global_hotkeys);
    }

    // Game / Render Mode background monitor (0 wakeups/sec when OFF via Condvar; checks every 5s when ON)
    let gm_signal = Arc::new((Mutex::new(cfg.performance.game_mode_auto), Condvar::new()));
    let gm_targets = Arc::new(Mutex::new(cfg.performance.game_mode_processes.clone()));
    {
        let gm_sig = gm_signal.clone();
        let gm_list = gm_targets.clone();
        let gm_proxy = proxy.clone();
        std::thread::spawn(move || {
            let (lock, cvar) = &*gm_sig;
            let mut last_state: Option<String> = None;
            loop {
                let enabled = {
                    let mut guard = match lock.lock() {
                        Ok(g) => g,
                        Err(_) => break,
                    };
                    if !*guard {
                        if last_state.is_some() {
                            last_state = None;
                            let _ = gm_proxy.send_event(UserEvent::GameModeTick(None));
                        }
                        guard = match cvar.wait_while(guard, |on| !*on) {
                            Ok(g) => g,
                            Err(_) => break,
                        };
                    }
                    *guard
                };
                if !enabled {
                    continue;
                }
                let procs = gm_list.lock().map(|g| g.clone()).unwrap_or_default();
                let current = detect_heavy_process_running(&procs);
                if current != last_state {
                    last_state = current.clone();
                    let _ = gm_proxy.send_event(UserEvent::GameModeTick(current));
                }
                if let Ok(guard) = lock.lock() {
                    let _ = cvar.wait_timeout(guard, Duration::from_secs(5));
                }
            }
        });
    }

    // Hot-reload watchers for themes/ and plugins/
    let theme_proxy = proxy.clone();
    let _theme_watcher = spawn_theme_watcher(themes_dir.clone(), move || {
        let _ = theme_proxy.send_event(UserEvent::ThemeFilesChanged);
    });
    let plugin_proxy = proxy.clone();
    let _plugin_watcher = spawn_plugins_watcher(plugins_dir.clone(), move || {
        let _ = plugin_proxy.send_event(UserEvent::PluginsChanged);
    });

    let mut mini_player = false;
    let mut prev_always_on_top = cfg.window.always_on_top;
    let mut window_hidden = false;
    let mut game_mode_active: Option<String> = None;
    let mut prev_normal_size = LogicalSize::new(cfg.window.width, cfg.window.height);
    let mut runtime_caches = RuntimeCaches::default();
    let mut asset_cache = AssetUriCache::default();

    let p_base_dir = base_dir.clone();
    let p_themes_dir = themes_dir.clone();
    let p_assets_dir = assets_dir.clone();
    let p_plugins_dir = plugins_dir.clone();
    let p_profile_dir = profile_dir.clone();
    let p_batch_mgr = batch_mgr.clone();
    let push_full_state = move |win_ref: &Window,
                                wv: &wry::WebView,
                                cfg_ref: &LauncherConfig,
                                mini: bool,
                                gm: Option<String>,
                                fs_ref: &NetworkFilterState,
                                db_ref: Option<&LibraryDb>,
                                caches: &mut RuntimeCaches,
                                cache_ttl_secs: u64| {
        let payload = build_state_payload_cached(
            win_ref,
            &p_base_dir,
            cfg_ref,
            &p_themes_dir,
            &p_assets_dir,
            &p_plugins_dir,
            &p_profile_dir,
            mini,
            gm,
            fs_ref,
            db_ref,
            Some(&p_batch_mgr),
            caches,
            cache_ttl_secs,
        );
        let _ = wv.evaluate_script(&build_state_push_js(&payload));
    };

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                // Persist multi-monitor window position & size
                if !mini_player {
                    persist_window_geometry(&window, &mut cfg, &config_path);
                }

                if cfg.windows_native.minimize_to_tray_on_close && cfg.windows_native.enable_tray {
                    window.set_visible(false);
                    window_hidden = true;
                    return;
                }
                if cfg.profile.purge_cache_on_exit {
                    let _ = purge_disposable_cache(&profile_dir);
                }
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(size),
                ..
            } => {
                runtime_caches.monitors = None;
                sync_webview_layout(
                    &window,
                    &webview,
                    split_webview.as_ref(),
                    cfg.window.split_view_enabled && !mini_player,
                    cfg.window.split_view_ratio,
                );
                if cfg.performance.low_memory_when_minimized {
                    let level = if size.width == 0 || size.height == 0 {
                        MemoryUsageLevel::Low
                    } else {
                        MemoryUsageLevel::Normal
                    };
                    let _ = webview.set_memory_usage_level(level);
                    if let Some(sv) = split_webview.as_ref() {
                        let _ = sv.set_memory_usage_level(level);
                    }
                }
            }
            Event::UserEvent(UserEvent::BackgroundToast(msg)) => {
                let _ = webview.evaluate_script(&build_toast_push_js(&msg));
            }
            Event::UserEvent(UserEvent::BatchUpdated(msg)) => {
                if !msg.is_empty() {
                    let _ = webview.evaluate_script(&build_toast_push_js(&msg));
                }
                push_full_state(
                    &window,
                    &webview,
                    &cfg,
                    mini_player,
                    game_mode_active.clone(),
                    &filter_state,
                    library_db.as_ref(),
                    &mut runtime_caches,
                    30,
                );
            }
            Event::UserEvent(UserEvent::Smtc(action)) => {
                let act = match action {
                    SmtcAction::Play => "play",
                    SmtcAction::Pause => "pause",
                    SmtcAction::Next => "next",
                    SmtcAction::Previous => "prev",
                };
                let _ = webview.evaluate_script(&format!(
                    "window.__TTRL_MEDIA_ACTION__ && window.__TTRL_MEDIA_ACTION__('{act}');"
                ));
            }
            Event::UserEvent(UserEvent::DeepLink(msg)) => {
                window.set_visible(true);
                window_hidden = false;
                window.set_focus();
                if let Some(url) = parse_deep_link_url(&msg) {
                    let _ = webview.load_url(&url);
                    let _ = webview.evaluate_script(&build_toast_push_js("Link aberto via tiktok-rust://"));
                }
            }
            Event::UserEvent(UserEvent::GameModeTick(proc_name)) => {
                game_mode_active = proc_name.clone();
                if let Some(p) = proc_name {
                    let _ = webview.set_memory_usage_level(MemoryUsageLevel::Low);
                    if let Some(sv) = split_webview.as_ref() {
                        let _ = sv.set_memory_usage_level(MemoryUsageLevel::Low);
                    }
                    asset_cache.reset_mounted();
                    let _ = webview.evaluate_script(
                        "window.__TTRL_SET_GAME_MODE__ && window.__TTRL_SET_GAME_MODE__(true);",
                    );
                    let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                        "Game Mode ativo ({p}): efeitos pausados + RAM reduzida"
                    )));
                } else {
                    let _ = webview.set_memory_usage_level(MemoryUsageLevel::Normal);
                    if let Some(sv) = split_webview.as_ref() {
                        let _ = sv.set_memory_usage_level(MemoryUsageLevel::Normal);
                    }
                    let _ = webview.evaluate_script(
                        "window.__TTRL_SET_GAME_MODE__ && window.__TTRL_SET_GAME_MODE__(false);",
                    );
                    asset_cache.reset_mounted();
                    push_appearance_and_effect_cached(&webview, &assets_dir, &cfg, &mut asset_cache);
                }
                push_full_state(
                    &window,
                    &webview,
                    &cfg,
                    mini_player,
                    game_mode_active.clone(),
                    &filter_state,
                    library_db.as_ref(),
                    &mut runtime_caches,
                    30,
                );
            }
            Event::UserEvent(UserEvent::Tray(action)) => match action {
                TrayAction::ToggleShow => {
                    window_hidden = !window_hidden;
                    window.set_visible(!window_hidden);
                    if !window_hidden {
                        window.set_focus();
                    }
                }
                TrayAction::ToggleMiniPlayer => {
                    let _ = proxy.send_event(UserEvent::Ipc(IpcCommand::ToggleMiniPlayer));
                }
                TrayAction::ToggleBypass => {
                    let _ = proxy.send_event(UserEvent::Ipc(IpcCommand::ToggleDiagnosticBypass));
                }
                TrayAction::PurgeCache => {
                    let _ = proxy.send_event(UserEvent::Ipc(IpcCommand::PurgeCache));
                }
                TrayAction::Quit => {
                    if cfg.profile.purge_cache_on_exit {
                        let _ = purge_disposable_cache(&profile_dir);
                    }
                    *control_flow = ControlFlow::Exit;
                }
            },
            Event::UserEvent(UserEvent::GlobalHotkey(action)) => match action {
                GlobalHotkeyAction::BossKey => {
                    window_hidden = !window_hidden;
                    if window_hidden {
                        let _ = webview.evaluate_script(
                            "document.querySelectorAll('video').forEach(v=>{v.pause();v.muted=true;});",
                        );
                        window.set_visible(false);
                    } else {
                        window.set_visible(true);
                        window.set_focus();
                    }
                }
                GlobalHotkeyAction::PlayPause => {
                    let _ = webview.evaluate_script(
                        "window.__TTRL_MEDIA_ACTION__ && window.__TTRL_MEDIA_ACTION__('play_pause');",
                    );
                }
                GlobalHotkeyAction::NextVideo => {
                    let _ = webview.evaluate_script(
                        "window.__TTRL_MEDIA_ACTION__ && window.__TTRL_MEDIA_ACTION__('next');",
                    );
                }
                GlobalHotkeyAction::PrevVideo => {
                    let _ = webview.evaluate_script(
                        "window.__TTRL_MEDIA_ACTION__ && window.__TTRL_MEDIA_ACTION__('prev');",
                    );
                }
                GlobalHotkeyAction::ToggleMute => {
                    let _ = webview.evaluate_script(
                        "window.__TTRL_MEDIA_ACTION__ && window.__TTRL_MEDIA_ACTION__('mute');",
                    );
                }
            },
            Event::UserEvent(UserEvent::EngagementObserved(evt)) => {
                let (last_vid, last_url, last_author) = last_watched_meta
                    .lock()
                    .map(|m| m.clone())
                    .unwrap_or_default();
                let resolved_url = if last_url.is_empty() {
                    "https://www.tiktok.com/".to_string()
                } else {
                    last_url
                };
                if evt.action == "FAVORITO" {
                    let _ = webview.evaluate_script(&build_favorite_result_js(
                        &evt,
                        &last_vid,
                        &resolved_url,
                        &last_author,
                    ));
                }
                if !evt.ok {
                    if evt.action == "FAVORITO"
                        && let Some(db) = library_db.as_ref()
                    {
                        let _ = db.record_pending_favorite(
                            &last_vid,
                            &resolved_url,
                            &last_author,
                            evt.status_code,
                            &evt.filter_mode,
                        );
                    }
                    let msg = format!(
                        "Alerta: {} falhou (HTTP {}, filtro: {}) — salvo na fila anti-perda",
                        evt.action, evt.status_code, evt.filter_mode
                    );
                    let _ = webview.evaluate_script(&build_toast_push_js(&msg));
                }
                push_full_state(
                    &window,
                    &webview,
                    &cfg,
                    mini_player,
                    game_mode_active.clone(),
                    &filter_state,
                    library_db.as_ref(),
                    &mut runtime_caches,
                    30,
                );
            }
            Event::UserEvent(UserEvent::ThemeFilesChanged) => {
                runtime_caches.themes = None;
                let css = load_theme_css(&themes_dir, &cfg.engine.active_theme);
                let _ =
                    webview.evaluate_script(&build_theme_push_js(&cfg.engine.active_theme, &css));
                push_full_state(
                    &window,
                    &webview,
                    &cfg,
                    mini_player,
                    game_mode_active.clone(),
                    &filter_state,
                    library_db.as_ref(),
                    &mut runtime_caches,
                    30,
                );
                let _ = webview.evaluate_script(&build_toast_push_js("Tema CSS recarregado ao vivo"));
            }
            Event::UserEvent(UserEvent::PluginsChanged) => {
                runtime_caches.plugins = None;
                let active_plugins = load_active_plugin_payloads(&plugins_dir, cfg.engine.safe_mode);
                let _ = webview.evaluate_script(&build_plugins_push_js(&active_plugins));
                push_full_state(
                    &window,
                    &webview,
                    &cfg,
                    mini_player,
                    game_mode_active.clone(),
                    &filter_state,
                    library_db.as_ref(),
                    &mut runtime_caches,
                    30,
                );
                let _ = webview.evaluate_script(&build_toast_push_js("Plugins recarregados ao vivo"));
            }
            Event::UserEvent(UserEvent::Ipc(cmd)) => {
                let mut should_push_state = true;
                let mut cache_ttl_secs = 30u64;
                match cmd {
                    IpcCommand::Ready => {
                        asset_cache.reset_mounted();
                        let css = load_theme_css(&themes_dir, &cfg.engine.active_theme);
                        let _ = webview
                            .evaluate_script(&build_theme_push_js(&cfg.engine.active_theme, &css));
                        push_appearance_and_effect_cached(
                            &webview,
                            &assets_dir,
                            &cfg,
                            &mut asset_cache,
                        );
                        let active_plugins =
                            load_active_plugin_payloads(&plugins_dir, cfg.engine.safe_mode);
                        let _ = webview.evaluate_script(&build_plugins_push_js(&active_plugins));
                        let sel_cfg = load_selectors_override(&base_dir);
                        let ov_css = build_override_css(&sel_cfg, cfg.appearance.remove_video_pillarbox);
                        let _ = webview.evaluate_script(&build_selectors_override_js(&ov_css));
                        if let Some(db) = library_db.as_ref() {
                            let recent = db.search("", false, 40);
                            let _ = webview.evaluate_script(&build_library_results_js(&recent));
                        }
                    }
                    IpcCommand::GetState => {
                        runtime_caches.feed_rules = None;
                        runtime_caches.monitors = None;
                        cache_ttl_secs = 15;
                    }
                    IpcCommand::SetTheme { name } => {
                        let clean = sanitize_theme_name(&name);
                        cfg.engine.active_theme = clean.clone();
                        let _ = save_config(&config_path, &cfg);
                        let css = load_theme_css(&themes_dir, &clean);
                        let _ = webview.evaluate_script(&build_theme_push_js(&clean, &css));
                        let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                            "CSS ativo: {clean}"
                        )));
                    }
                    IpcCommand::ApplyPreset { preset_id } => {
                        if let Some(name) = apply_preset_by_id(&mut cfg, &preset_id) {
                            let _ = save_config(&config_path, &cfg);
                            push_appearance_and_effect_cached(
                                &webview,
                                &assets_dir,
                                &cfg,
                                &mut asset_cache,
                            );
                            let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                                "Preset aplicado: {name}"
                            )));
                        }
                    }
                    IpcCommand::UpdateAppearance { mut appearance } => {
                        appearance.preset_id = "custom".to_string();
                        cfg.appearance = appearance;
                        cfg.sanitize();
                        let _ = save_config(&config_path, &cfg);
                        push_appearance_and_effect_cached(
                            &webview,
                            &assets_dir,
                            &cfg,
                            &mut asset_cache,
                        );
                    }
                    IpcCommand::SaveCustomPreset { name } => {
                        let clean_name = name.trim();
                        if !clean_name.is_empty() {
                            let id_slug: String = clean_name
                                .to_ascii_lowercase()
                                .chars()
                                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                                .take(32)
                                .collect();
                            let id = format!("user-{}", id_slug.trim_matches('-'));
                            cfg.custom_presets.retain(|p| p.id != id);
                            cfg.custom_presets.push(ThemePreset {
                                id: id.clone(),
                                name: clean_name.chars().take(36).collect(),
                                background: cfg.appearance.background.clone(),
                                shader: cfg.appearance.shader.clone(),
                                font: cfg.appearance.font_family.clone(),
                                text_color: cfg.appearance.text_color.clone(),
                                accent: cfg.appearance.accent_color.clone(),
                                bg_dim: cfg.appearance.bg_dim,
                                bg_blur: cfg.appearance.bg_blur,
                                surface_opacity: cfg.appearance.surface_opacity,
                                builtin: false,
                            });
                            cfg.appearance.preset_id = id;
                            let msg = if save_config(&config_path, &cfg).is_ok() {
                                format!("Preset salvo: {clean_name}")
                            } else {
                                "Preset mantido só nesta sessão. Verifique o config.toml.".to_string()
                            };
                            let _ = webview.evaluate_script(&build_toast_push_js(&msg));
                        }
                    }
                    IpcCommand::DeleteCustomPreset { preset_id } => {
                        cfg.custom_presets.retain(|p| p.id != preset_id);
                        let msg = if save_config(&config_path, &cfg).is_ok() {
                            "Preset removido"
                        } else {
                            "Preset removido só nesta sessão. Verifique o config.toml."
                        };
                        let _ = webview.evaluate_script(&build_toast_push_js(msg));
                    }
                    IpcCommand::UploadCustomBg { filename, data_url } => {
                        match save_custom_bg_data_url(&assets_dir, &filename, &data_url) {
                            Ok(saved) => {
                                runtime_caches.catalog = None;
                                asset_cache.invalidate_bg();
                                cfg.appearance.preset_id = "custom".to_string();
                                cfg.appearance.background = format!("custom:{saved}");
                                cfg.sanitize();
                                let _ = save_config(&config_path, &cfg);
                                push_appearance_and_effect_cached(
                                    &webview,
                                    &assets_dir,
                                    &cfg,
                                    &mut asset_cache,
                                );
                                let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                                    "Background salvo: {saved}"
                                )));
                            }
                            Err(err) => {
                                let _ = webview.evaluate_script(&build_toast_push_js(&err));
                            }
                        }
                    }
                    IpcCommand::UploadCustomSticker { filename, data_url } => {
                        match save_custom_sticker_data_url(&assets_dir, &filename, &data_url) {
                            Ok(saved) => {
                                runtime_caches.catalog = None;
                                asset_cache.invalidate_sticker();
                                cfg.appearance.sticker = format!("custom:{saved}");
                                cfg.sanitize();
                                let _ = save_config(&config_path, &cfg);
                                push_appearance_and_effect_cached(
                                    &webview,
                                    &assets_dir,
                                    &cfg,
                                    &mut asset_cache,
                                );
                                let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                                    "Sticker salvo: {saved}"
                                )));
                            }
                            Err(err) => {
                                let _ = webview.evaluate_script(&build_toast_push_js(&err));
                            }
                        }
                    }
                    IpcCommand::SetPluginEnabled { id, enabled } => {
                        match set_plugin_enabled(&plugins_dir, &id, enabled) {
                            Ok(name) => {
                                runtime_caches.plugins = None;
                                let active =
                                    load_active_plugin_payloads(&plugins_dir, cfg.engine.safe_mode);
                                let _ = webview.evaluate_script(&build_plugins_push_js(&active));
                                let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                                    "Plugin {name}: {}",
                                    if enabled { "ON" } else { "OFF" }
                                )));
                            }
                            Err(e) => {
                                let _ = webview.evaluate_script(&build_toast_push_js(&e));
                            }
                        }
                    }
                    IpcCommand::SavePluginStorage { id, storage } => {
                        should_push_state = false;
                        runtime_caches.plugins = None;
                        let _ = save_plugin_storage(&plugins_dir, &id, &storage);
                    }
                    IpcCommand::InstallPluginZip { zip_path } => {
                        let cleaned = zip_path.trim().trim_matches('"');
                        match install_plugin_zip(&plugins_dir, Path::new(cleaned)) {
                            Ok(info) => {
                                runtime_caches.plugins = None;
                                let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                                    "Plugin '{}' instalado (OFF p/ revisao de permissoes)",
                                    info.name
                                )));
                            }
                            Err(e) => {
                                let _ = webview.evaluate_script(&build_toast_push_js(&e));
                            }
                        }
                    }
                    IpcCommand::OpenPluginsFolder => {
                        should_push_state = false;
                        let _ = Command::new("explorer.exe").arg(&plugins_dir).spawn();
                    }
                    IpcCommand::SetWindowOptions {
                        always_on_top,
                        frameless,
                        backdrop_material,
                        opacity,
                        minimize_to_tray_on_close,
                        enable_global_hotkeys,
                        enable_smtc,
                    } => {
                        let frameless_changed = cfg.window.frameless != frameless;
                        cfg.window.always_on_top = always_on_top;
                        cfg.window.frameless = frameless;
                        cfg.window.backdrop_material = backdrop_material;
                        cfg.window.opacity = opacity;
                        cfg.windows_native.minimize_to_tray_on_close = minimize_to_tray_on_close;
                        cfg.windows_native.enable_global_hotkeys = enable_global_hotkeys;
                        cfg.windows_native.enable_smtc = enable_smtc;
                        cfg.sanitize();

                        window.set_always_on_top(cfg.window.always_on_top);
                        window.set_decorations(!cfg.window.frameless);
                        apply_backdrop_material(window.hwnd(), &cfg.window.backdrop_material);
                        apply_window_opacity(window.hwnd(), cfg.window.opacity);
                        if let Some(ghk) = global_hotkeys.as_mut() {
                            ghk.set_enabled(cfg.windows_native.enable_global_hotkeys);
                        }
                        if cfg.windows_native.enable_smtc {
                            if let Some(s) = smtc.as_ref() {
                                s.set_enabled(true);
                            } else {
                                let sp = proxy.clone();
                                smtc = SmtcController::attach(window.hwnd(), move |act| {
                                    let _ = sp.send_event(UserEvent::Smtc(act));
                                });
                            }
                        } else if let Some(s) = smtc.as_ref() {
                            s.set_enabled(false);
                        }
                        if frameless_changed {
                            sync_webview_layout(
                                &window,
                                &webview,
                                split_webview.as_ref(),
                                cfg.window.split_view_enabled && !mini_player,
                                cfg.window.split_view_ratio,
                            );
                        }
                        let _ = save_config(&config_path, &cfg);
                        let _ = webview.evaluate_script(&build_toast_push_js(
                            "Opcoes de janela Win32 aplicadas",
                        ));
                    }
                    IpcCommand::SetSplitView {
                        enabled,
                        url,
                        ratio,
                    } => {
                        let target_url = parse_deep_link_url(&url)
                            .unwrap_or_else(|| "https://www.tiktok.com/explore".to_string());
                        let prev_url = cfg.window.split_view_url.clone();
                        cfg.window.split_view_enabled = enabled;
                        cfg.window.split_view_url = target_url.clone();
                        cfg.window.split_view_ratio = ratio.clamp(0.35, 0.80);
                        let _ = save_config(&config_path, &cfg);

                        if enabled {
                            if split_webview.is_none() {
                                split_webview = create_split_webview(
                                    &window,
                                    &mut web_context,
                                    &target_url,
                                    &chromium_args,
                                );
                            } else if target_url != prev_url
                                && let Some(sv) = split_webview.as_ref()
                            {
                                let _ = sv.load_url(&target_url);
                            }
                        } else {
                            // Drop secondary WebView2 immediately to release 50-150 MB RAM
                            split_webview = None;
                        }
                        sync_webview_layout(
                            &window,
                            &webview,
                            split_webview.as_ref(),
                            cfg.window.split_view_enabled && !mini_player,
                            cfg.window.split_view_ratio,
                        );
                        let _ = webview.evaluate_script(&build_toast_push_js(if enabled {
                            "Split View ativado (mesma sessao)"
                        } else {
                            "Split View encerrado (RAM liberada)"
                        }));
                    }
                    IpcCommand::ApplyMonitorPreset {
                        monitor_index,
                        preset,
                    } => {
                        runtime_caches.monitors = None;
                        let mons = runtime_caches.monitors(&window);
                        if let Some(m) = mons.get(monitor_index).or_else(|| mons.first()) {
                            let (x, y, w, h) =
                                compute_monitor_preset_rect(m.x, m.y, m.width, m.height, &preset);
                            mini_player = false;
                            window.set_outer_position(PhysicalPosition::new(x, y));
                            window.set_inner_size(PhysicalSize::new(w, h));
                            sync_webview_layout(
                                &window,
                                &webview,
                                split_webview.as_ref(),
                                cfg.window.split_view_enabled && !mini_player,
                                cfg.window.split_view_ratio,
                            );
                            let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                                "Preset '{}' aplicado em {}",
                                preset, m.name
                            )));
                        }
                    }
                    IpcCommand::ToggleMiniPlayer => {
                        mini_player = !mini_player;
                        if mini_player {
                            let scale = window.scale_factor();
                            let phys = window.inner_size();
                            prev_normal_size = phys.to_logical::<u32>(scale);
                            prev_always_on_top = cfg.window.always_on_top;
                            window.set_inner_size(LogicalSize::new(
                                cfg.window.mini_width,
                                cfg.window.mini_height,
                            ));
                            window.set_always_on_top(true);
                            cfg.window.always_on_top = true;
                            let _ = webview
                                .evaluate_script(&build_toast_push_js("Mini-Player PiP ativado"));
                        } else {
                            window.set_inner_size(prev_normal_size);
                            window.set_always_on_top(prev_always_on_top);
                            cfg.window.always_on_top = prev_always_on_top;
                            let _ = webview
                                .evaluate_script(&build_toast_push_js("Janela normal restaurada"));
                        }
                        sync_webview_layout(
                            &window,
                            &webview,
                            split_webview.as_ref(),
                            cfg.window.split_view_enabled && !mini_player,
                            cfg.window.split_view_ratio,
                        );
                    }
                    IpcCommand::WindowDrag => {
                        should_push_state = false;
                        let _ = window.drag_window();
                    }
                    IpcCommand::WindowMinimize => {
                        should_push_state = false;
                        window.set_minimized(true);
                    }
                    IpcCommand::WindowClose => {
                        should_push_state = false;
                        if !mini_player {
                            persist_window_geometry(&window, &mut cfg, &config_path);
                        }
                        if cfg.windows_native.minimize_to_tray_on_close && cfg.windows_native.enable_tray
                        {
                            window.set_visible(false);
                            window_hidden = true;
                        } else {
                            if cfg.profile.purge_cache_on_exit {
                                let _ = purge_disposable_cache(&profile_dir);
                            }
                            *control_flow = ControlFlow::Exit;
                        }
                    }
                    IpcCommand::RegisterProtocol { enable } => {
                        should_push_state = false;
                        let msg = if enable {
                            let exe = std::env::current_exe()
                                .unwrap_or_else(|_| PathBuf::from("tiktok-rust-launcher.exe"));
                            match register_protocol_handler(&exe) {
                                Ok(()) => "Protocolo tiktok-rust:// registrado no Windows".into(),
                                Err(e) => e,
                            }
                        } else {
                            let _ = unregister_protocol_handler();
                            "Protocolo tiktok-rust:// removido".into()
                        };
                        let _ = webview.evaluate_script(&build_toast_push_js(&msg));
                    }
                    IpcCommand::SetPlayerPrefs {
                        enable_player_hud,
                        default_playback_rate,
                        default_loop,
                        auto_advance,
                        preserves_pitch,
                    } => {
                        cfg.engine.enable_player_hud = enable_player_hud;
                        cfg.engine.default_playback_rate = default_playback_rate.clamp(0.25, 4.0);
                        cfg.engine.default_loop = default_loop;
                        cfg.engine.auto_advance = auto_advance;
                        cfg.engine.preserves_pitch = preserves_pitch;
                        let _ = save_config(&config_path, &cfg);
                    }
                    IpcCommand::UpdateNowPlaying {
                        title,
                        author,
                        playing,
                    } => {
                        should_push_state = false;
                        if cfg.windows_native.enable_smtc
                            && let Some(s) = smtc.as_ref()
                        {
                            s.update_now_playing(&title, &author, playing);
                        }
                    }
                    IpcCommand::UpdateAudio { audio } => {
                        cfg.audio = audio;
                        cfg.sanitize();
                        let _ = save_config(&config_path, &cfg);
                    }
                    IpcCommand::UpdateVideoFilters { filters } => {
                        cfg.video_filters = filters;
                        cfg.sanitize();
                        let _ = save_config(&config_path, &cfg);
                    }
                    IpcCommand::OpenInMpv { url } => {
                        should_push_state = false;
                        let msg = match media_tools::open_in_mpv(&url) {
                            Ok(()) => "Abrindo video no MPV (NVDEC)".into(),
                            Err(e) => e,
                        };
                        let _ = webview.evaluate_script(&build_toast_push_js(&msg));
                    }
                    IpcCommand::SaveSnapshot { video_id, data_url } => {
                        should_push_state = false;
                        let cap_dir = resolve_rel_path(&base_dir, &cfg.creator.captures_dir);
                        let msg = match media_tools::save_snapshot_png(&cap_dir, &video_id, &data_url) {
                            Ok(p) => format!("Snapshot 1:1 salvo: {}", p.file_name().unwrap_or_default().to_string_lossy()),
                            Err(e) => e,
                        };
                        let _ = webview.evaluate_script(&build_toast_push_js(&msg));
                    }
                    IpcCommand::RecordWatchedVideo {
                        video_id,
                        url,
                        author,
                        description,
                        kind,
                    } => {
                        should_push_state = false;
                        if let Ok(mut m) = last_watched_meta.lock() {
                            *m = (video_id.clone(), url.clone(), author.clone());
                        }
                        if let Some(db) = library_db.as_ref() {
                            let _ = db.upsert_watched(&video_id, &url, &author, &description, &kind);
                        }
                    }
                    IpcCommand::ToggleLocalFavorite {
                        video_id,
                        url,
                        author,
                        description,
                    } => {
                        if let Some(db) = library_db.as_ref() {
                            match db.toggle_local_favorite(&video_id, &url, &author, &description) {
                                Ok(is_fav) => {
                                    let _ = webview.evaluate_script(&build_toast_push_js(
                                        if is_fav {
                                            "Salvo nos Favoritos Locais (SQLite offline)"
                                        } else {
                                            "Removido dos Favoritos Locais"
                                        },
                                    ));
                                    let recent = db.search("", false, 40);
                                    let _ = webview.evaluate_script(&build_library_results_js(&recent));
                                }
                                Err(e) => {
                                    let _ = webview.evaluate_script(&build_toast_push_js(&e));
                                }
                            }
                        }
                    }
                    IpcCommand::SetVideoTags { video_id, tags } => {
                        should_push_state = false;
                        if let Some(db) = library_db.as_ref() {
                            let _ = db.set_tags(&video_id, &tags);
                            let _ = webview.evaluate_script(&build_toast_push_js("Tags salvas"));
                        }
                    }
                    IpcCommand::SetVideoNotes { video_id, notes } => {
                        should_push_state = false;
                        if let Some(db) = library_db.as_ref() {
                            let _ = db.set_notes(&video_id, &notes);
                            let _ = webview.evaluate_script(&build_toast_push_js("Nota salva no cofre"));
                        }
                    }
                    IpcCommand::SearchLibrary {
                        query,
                        only_favorites,
                        collection_id,
                    } => {
                        should_push_state = false;
                        if let Some(db) = library_db.as_ref() {
                            let rows = db.search_with_collection(&query, only_favorites, collection_id, 80);
                            let _ = webview.evaluate_script(&build_library_results_js(&rows));
                        }
                    }
                    IpcCommand::CreateCollection { name } => {
                        if let Some(db) = library_db.as_ref() {
                            match db.create_collection(&name) {
                                Ok(_) => {
                                    let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                                        "Colecao criada: {}",
                                        name.trim()
                                    )));
                                }
                                Err(e) => {
                                    let _ = webview.evaluate_script(&build_toast_push_js(&e));
                                }
                            }
                        }
                    }
                    IpcCommand::DeleteCollection { id } => {
                        if let Some(db) = library_db.as_ref() {
                            let _ = db.delete_collection(id);
                            let _ = webview.evaluate_script(&build_toast_push_js("Colecao removida"));
                        }
                    }
                    IpcCommand::AddToCollection {
                        collection_id,
                        video_id,
                    } => {
                        if let Some(db) = library_db.as_ref() {
                            match db.add_to_collection(collection_id, &video_id) {
                                Ok(()) => {
                                    let _ = webview.evaluate_script(&build_toast_push_js(
                                        "Video adicionado a colecao",
                                    ));
                                }
                                Err(e) => {
                                    let _ = webview.evaluate_script(&build_toast_push_js(&e));
                                }
                            }
                        }
                    }
                    IpcCommand::ExportLibrary { format } => {
                        should_push_state = false;
                        if let Some(db) = library_db.as_ref() {
                            let out_dir = base_dir.join("data").join("exports");
                            let msg = match db.export_library(&out_dir, &format) {
                                Ok(p) => format!("Exportado: {}", p.display()),
                                Err(e) => e,
                            };
                            let _ = webview.evaluate_script(&build_toast_push_js(&msg));
                        }
                    }
                    IpcCommand::ImportOfficialJson { path } => {
                        if let Some(db) = library_db.as_ref() {
                            let clean = path.trim().trim_matches('"');
                            let msg = match db.import_tiktok_official_json(Path::new(clean)) {
                                Ok(n) => {
                                    let recent = db.search("", true, 60);
                                    let _ = webview.evaluate_script(&build_library_results_js(&recent));
                                    format!("{n} favoritos importados de user_data_tiktok.json")
                                }
                                Err(e) => e,
                            };
                            let _ = webview.evaluate_script(&build_toast_push_js(&msg));
                        }
                    }
                    IpcCommand::BackupLibraryZstd => {
                        should_push_state = false;
                        if let Some(db) = library_db.as_ref() {
                            let bdir = base_dir.join("data").join("backups");
                            let msg = match db.backup_zstd(&bdir) {
                                Ok(p) => format!("Backup zstd salvo: {}", p.file_name().unwrap_or_default().to_string_lossy()),
                                Err(e) => e,
                            };
                            let _ = webview.evaluate_script(&build_toast_push_js(&msg));
                        }
                    }
                    IpcCommand::EnqueueWatch {
                        video_id,
                        url,
                        author,
                        description,
                    } => {
                        if let Some(db) = library_db.as_ref() {
                            match db.enqueue_watch(&video_id, &url, &author, &description) {
                                Ok(()) => {
                                    let _ = webview.evaluate_script(&build_toast_push_js(
                                        "Adicionado a fila Assistir Depois (Shift+Q)",
                                    ));
                                }
                                Err(e) => {
                                    let _ = webview.evaluate_script(&build_toast_push_js(&e));
                                }
                            }
                        }
                    }
                    IpcCommand::PlayNextWatchQueue => {
                        if let Some(db) = library_db.as_ref() {
                            if let Some(next) = db.pop_watch_queue() {
                                if let Some(safe) = parse_deep_link_url(&next.url) {
                                    let _ = webview.load_url(&safe);
                                    let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                                        "Fila Assistir Depois: {}",
                                        next.author
                                    )));
                                }
                            } else {
                                let _ = webview.evaluate_script(&build_toast_push_js(
                                    "Fila Assistir Depois vazia",
                                ));
                            }
                        }
                    }
                    IpcCommand::RemoveWatchQueue { id } => {
                        if let Some(db) = library_db.as_ref() {
                            let _ = db.remove_watch_queue(id);
                        }
                    }
                    IpcCommand::UpsertWatchlist { author, notes } => {
                        if let Some(db) = library_db.as_ref() {
                            match db.upsert_watchlist(&author, &notes) {
                                Ok(()) => {
                                    let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                                        "Criador salvo na Watchlist: {author}"
                                    )));
                                }
                                Err(e) => {
                                    let _ = webview.evaluate_script(&build_toast_push_js(&e));
                                }
                            }
                        }
                    }
                    IpcCommand::MarkWatchlistSeen { author, video_id } => {
                        if let Some(db) = library_db.as_ref() {
                            let _ = db.mark_watchlist_seen(&author, &video_id);
                            let _ = webview.evaluate_script(&build_toast_push_js(
                                "Marcador 'visto ate' atualizado",
                            ));
                        }
                    }
                    IpcCommand::RemoveWatchlist { author } => {
                        if let Some(db) = library_db.as_ref() {
                            let _ = db.remove_watchlist(&author);
                        }
                    }
                    IpcCommand::EnqueueBatchDownload {
                        source,
                        mode,
                        collection_id,
                    } => {
                        if let Some(db) = library_db.as_ref() {
                            let entries: Vec<(String, String)> = match source.as_str() {
                                "pending" => db
                                    .list_pending_favorites(100)
                                    .into_iter()
                                    .map(|p| (p.url, p.author))
                                    .collect(),
                                "watch_queue" => db
                                    .list_watch_queue(100)
                                    .into_iter()
                                    .map(|q| (q.url, q.author))
                                    .collect(),
                                "collection" => db
                                    .search_with_collection("", false, collection_id, 200)
                                    .into_iter()
                                    .map(|v| (v.url, v.author))
                                    .collect(),
                                _ => db
                                    .search("", true, 200)
                                    .into_iter()
                                    .map(|v| (v.url, v.author))
                                    .collect(),
                            };
                            let dl_dir = resolve_rel_path(&base_dir, &cfg.creator.downloads_dir);
                            let added = batch_mgr.enqueue_many(&entries, &mode, dl_dir);
                            let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                                "Batch Queue: {added} videos enfileirados ({mode})"
                            )));
                        }
                    }
                    IpcCommand::ClearBatchFinished => {
                        batch_mgr.clear_finished();
                    }
                    IpcCommand::ResolvePendingFavorite { id } => {
                        if let Some(db) = library_db.as_ref() {
                            let _ = db.resolve_pending_favorite(id);
                            let _ = webview.evaluate_script(&build_toast_push_js(
                                "Favorito pendente marcado como resolvido",
                            ));
                        }
                    }
                    IpcCommand::NavigateUrl { url } => {
                        should_push_state = false;
                        if let Some(safe) = parse_deep_link_url(&url) {
                            let _ = webview.load_url(&safe);
                        }
                    }
                    IpcCommand::DownloadMedia {
                        url,
                        mode,
                        a_sec,
                        b_sec,
                        copy_to_clipboard,
                    } => {
                        should_push_state = false;
                        let dl_dir = resolve_rel_path(&base_dir, &cfg.creator.downloads_dir);
                        let pxy = proxy.clone();
                        let _ = webview.evaluate_script(&build_toast_push_js(
                            "Iniciando download/recorte em segundo plano...",
                        ));
                        std::thread::spawn(move || {
                            let msg = match media_tools::download_media_sync(
                                &url, &mode, a_sec, b_sec, &dl_dir,
                            ) {
                                Ok(p) => {
                                    if copy_to_clipboard && p.is_file() {
                                        match copy_file_to_clipboard_cf_hdrop(&p) {
                                            Ok(()) => format!(
                                                "Pronto e copiado p/ Ctrl+V (Discord/WhatsApp): {}",
                                                p.file_name().unwrap_or_default().to_string_lossy()
                                            ),
                                            Err(ce) => format!(
                                                "Salvo em {} (clipboard: {ce})",
                                                p.display()
                                            ),
                                        }
                                    } else {
                                        format!("Download concluido em {}", p.display())
                                    }
                                }
                                Err(e) => e,
                            };
                            let _ = pxy.send_event(UserEvent::BackgroundToast(msg));
                        });
                    }
                    IpcCommand::ClipToObsidian {
                        author,
                        video_id,
                        url,
                        description,
                        mut note,
                        mut tags,
                    } => {
                        should_push_state = false;
                        if (note.trim().is_empty() || tags.trim().is_empty())
                            && !video_id.trim().is_empty()
                            && let Some(db) = library_db.as_ref()
                            && let Some(rec) = db
                                .search(&video_id, false, 8)
                                .into_iter()
                                .find(|r| r.video_id == video_id)
                        {
                            if note.trim().is_empty() {
                                note = rec.notes;
                            }
                            if tags.trim().is_empty() {
                                tags = rec.tags;
                            }
                        }
                        let inbox_raw = cfg.creator.obsidian_inbox_dir.trim();
                        let inbox = resolve_rel_path(
                            &base_dir,
                            if inbox_raw.is_empty() {
                                "data/notes"
                            } else {
                                inbox_raw
                            },
                        );
                        let msg = match media_tools::clip_to_obsidian(
                            &inbox,
                            &author,
                            &video_id,
                            &url,
                            &description,
                            &note,
                            &tags,
                        ) {
                            Ok(p) => format!(
                                "Nota salva: {}",
                                p.file_name().unwrap_or_default().to_string_lossy()
                            ),
                            Err(e) => e,
                        };
                        let _ = webview.evaluate_script(&build_toast_push_js(&msg));
                    }
                    IpcCommand::OpenDownloadsFolder => {
                        should_push_state = false;
                        let dl_dir = resolve_rel_path(&base_dir, &cfg.creator.downloads_dir);
                        let _ = fs::create_dir_all(&dl_dir);
                        let _ = Command::new("explorer.exe").arg(&dl_dir).spawn();
                    }
                    IpcCommand::UpdateFeedRules { rules } => {
                        match save_feed_rules(&base_dir, &rules) {
                            Ok(()) => {
                                runtime_caches.feed_rules = Some(rules.clone());
                                let _ = webview.evaluate_script(&build_toast_push_js(
                                    if rules.enabled {
                                        "Filtros de Feed ativos (100% DOM)"
                                    } else {
                                        "Filtros de Feed desligados"
                                    },
                                ));
                            }
                            Err(e) => {
                                let _ = webview.evaluate_script(&build_toast_push_js(&e));
                            }
                        }
                    }
                    IpcCommand::OpenFeedRulesFile => {
                        should_push_state = false;
                        let p = ensure_default_feed_rules(&base_dir);
                        let _ = Command::new("notepad.exe").arg(p).spawn();
                    }
                    IpcCommand::OpenSelectorsOverrideFile => {
                        should_push_state = false;
                        let p = ensure_default_selectors_override(&base_dir);
                        let _ = Command::new("notepad.exe").arg(p).spawn();
                    }
                    IpcCommand::ReloadSelectorsOverride => {
                        should_push_state = false;
                        let _ = selectors_override_path(&base_dir);
                        let sel = load_selectors_override(&base_dir);
                        let css = build_override_css(&sel, cfg.appearance.remove_video_pillarbox);
                        let _ = webview.evaluate_script(&build_selectors_override_js(&css));
                        let _ = webview.evaluate_script(&build_toast_push_js(
                            "selectors_override.toml recarregado ao vivo",
                        ));
                    }
                    IpcCommand::SetFilterMode { mode } => {
                        cfg.network.filter_mode = mode;
                        let refreshed = load_or_create_net_rules(&base_dir);
                        filter_state.set_custom_hosts(refreshed);
                        filter_state.set_mode(mode);
                        if let Some(ctrl) = filter_controller.as_mut() {
                            ctrl.sync_patterns(filter_state.active_webview_patterns());
                        }
                        apply_native_profile_privacy(&webview, mode, filter_state.is_bypass());
                        let _ = save_config(&config_path, &cfg);
                        let msg = match mode {
                            FilterMode::Off => "Filtro OFF (0 IPC overhead)",
                            FilterMode::Safe => "Filtro SAFE ativo (3rd-party/ads + net_rules.toml)",
                            FilterMode::Strict => "Filtro STRICT ativo (experimental — monitore favoritos)",
                        };
                        let _ = webview.evaluate_script(&build_toast_push_js(msg));
                    }
                    IpcCommand::ToggleDiagnosticBypass => {
                        let bypass_now = filter_state.toggle_bypass();
                        if let Some(ctrl) = filter_controller.as_mut() {
                            ctrl.sync_patterns(filter_state.active_webview_patterns());
                        }
                        apply_native_profile_privacy(&webview, filter_state.mode(), bypass_now);
                        let msg = if bypass_now {
                            "Bypass diagnostico ATIVO (100% rede liberada)"
                        } else {
                            "Bypass diagnostico encerrado"
                        };
                        let _ = webview.evaluate_script(&build_toast_push_js(msg));
                    }
                    IpcCommand::ClearEngagementLog => {
                        filter_state.clear_engagement_log();
                    }
                    IpcCommand::OpenNetRulesFile => {
                        should_push_state = false;
                        let _ = load_or_create_net_rules(&base_dir);
                        let _ = Command::new("notepad.exe")
                            .arg(base_dir.join("net_rules.toml"))
                            .spawn();
                    }
                    IpcCommand::UpdateHardwareGuard {
                        disk_cache_mb,
                        game_mode_auto,
                        perf_hud,
                        purge_cache_on_exit,
                        low_memory_when_minimized,
                    } => {
                        let cache_changed = cfg.profile.disk_cache_mb != disk_cache_mb;
                        cfg.profile.disk_cache_mb = disk_cache_mb;
                        cfg.performance.game_mode_auto = game_mode_auto;
                        cfg.performance.perf_hud = perf_hud;
                        cfg.profile.purge_cache_on_exit = purge_cache_on_exit;
                        cfg.performance.low_memory_when_minimized = low_memory_when_minimized;
                        cfg.sanitize();
                        {
                            let (lock, cvar) = &*gm_signal;
                            if let Ok(mut guard) = lock.lock() {
                                *guard = cfg.performance.game_mode_auto;
                                cvar.notify_one();
                            }
                        }
                        let _ = save_config(&config_path, &cfg);
                        let msg = if cache_changed {
                            "Cota de cache NVMe salva (vale ao reabrir o launcher)"
                        } else {
                            "Hardware Guard atualizado"
                        };
                        let _ = webview.evaluate_script(&build_toast_push_js(msg));
                    }
                    IpcCommand::CreateProfile { name } => match create_profile(&base_dir, &name) {
                        Ok(clean) => {
                            runtime_caches.profiles = None;
                            let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                                "Perfil criado: {clean}"
                            )));
                        }
                        Err(e) => {
                            let _ = webview.evaluate_script(&build_toast_push_js(&e));
                        }
                    },
                    IpcCommand::SwitchProfile { name } => {
                        let clean = sanitize_profile_name(&name);
                        let _ = create_profile(&base_dir, &clean);
                        runtime_caches.profiles = None;
                        cfg.profile.active_profile = clean.clone();
                        let _ = save_config(&config_path, &cfg);
                        let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                            "Perfil '{clean}' salvo — feche e reabra para trocar a sessao WebView2"
                        )));
                    }
                    IpcCommand::CopyClipboard { text } => {
                        should_push_state = false;
                        if let Ok(mut cb) = arboard::Clipboard::new() {
                            let _ = cb.set_text(text);
                        }
                    }
                    IpcCommand::PurgeCache => {
                        let report = purge_disposable_cache(&profile_dir);
                        let mb = (report.removed_bytes as f64) / (1024.0 * 1024.0);
                        runtime_caches.set_cache_report(report);
                        let _ = webview.evaluate_script(&build_toast_push_js(&format!(
                            "Cache limpo: {mb:.1} MB liberados (login preservado)"
                        )));
                    }
                    IpcCommand::OpenDevTools => {
                        should_push_state = false;
                        if cfg.performance.enable_devtools {
                            webview.open_devtools();
                        }
                    }
                    IpcCommand::OpenThemesFolder => {
                        should_push_state = false;
                        let _ = Command::new("explorer.exe").arg(&themes_dir).spawn();
                    }
                    IpcCommand::ReloadPage => {
                        should_push_state = false;
                        let _ = webview.reload();
                    }
                }

                if should_push_state {
                    push_full_state(
                        &window,
                        &webview,
                        &cfg,
                        mini_player,
                        game_mode_active.clone(),
                        &filter_state,
                        library_db.as_ref(),
                        &mut runtime_caches,
                        cache_ttl_secs,
                    );
                }
            }
            _ => {}
        }
    });
}
