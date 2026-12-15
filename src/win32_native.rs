use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GENERIC_WRITE, GetLastError, HANDLE, HWND,
};
use windows::Win32::Graphics::Dwm::{
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_NONE, OPEN_EXISTING, PIPE_ACCESS_INBOUND,
    ReadFile, WriteFile,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_HDROP;
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_WAIT,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey, RegCreateKeyExW,
    RegDeleteTreeW, RegSetValueExW,
};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GWL_EXSTYLE, GetWindowLongW, LWA_ALPHA, SW_RESTORE, SetForegroundWindow,
    SetLayeredWindowAttributes, SetWindowLongW, ShowWindow, WS_EX_LAYERED,
};
use windows_core::PCWSTR;

const PIPE_NAME: &str = r"\\.\pipe\TikTokRustLauncher_IPC_v1";

pub struct SingleInstanceGuard {
    handle: HANDLE,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

pub fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn is_valid_dns_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= 63
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn is_valid_hostname(host: &str) -> bool {
    if host.is_empty() || host.len() > 253 || host.starts_with('.') || host.ends_with('.') {
        return false;
    }
    host.split('.').all(is_valid_dns_label)
}

fn extract_https_host(url: &str) -> Option<String> {
    if url
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '\\'))
    {
        return None;
    }
    let rest = url.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let mut parts = authority.split(':');
    let host = parts.next()?;
    if let Some(port_str) = parts.next() {
        if parts.next().is_some() {
            return None;
        }
        let port: u16 = port_str.parse().ok()?;
        if port == 0 {
            return None;
        }
    }
    let lower = host.to_ascii_lowercase();
    if is_valid_hostname(&lower) {
        Some(lower)
    } else {
        None
    }
}

fn is_allowed_tiktok_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    is_valid_hostname(&h) && (h == "tiktok.com" || h.ends_with(".tiktok.com"))
}

fn is_allowed_tiktok_or_cdn_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    if !is_valid_hostname(&h) {
        return false;
    }
    const ALLOWED_ROOTS: &[&str] = &[
        "tiktok.com",
        "tiktokcdn.com",
        "tiktokcdn-us.com",
        "tiktokcdn-eu.com",
        "tiktokv.com",
    ];
    ALLOWED_ROOTS
        .iter()
        .any(|root| h == *root || h.ends_with(&format!(".{root}")))
}

/// Strictly validates an `https://` TikTok host URL (`tiktok.com` or `*.tiktok.com`),
/// rejecting userinfo (`@`), backslashes, whitespace/control chars, and lookalike/path-spoofed hosts.
pub fn is_valid_https_tiktok_url(url: &str) -> bool {
    extract_https_host(url).is_some_and(|h| is_allowed_tiktok_host(&h))
}

/// Strictly validates an `https://` TikTok or official TikTok CDN URL for media tooling (`yt-dlp`/`mpv`).
pub fn is_valid_https_tiktok_or_cdn_url(url: &str) -> bool {
    extract_https_host(url).is_some_and(|h| is_allowed_tiktok_or_cdn_host(&h))
}

fn validate_https_tiktok_url(url: &str) -> Option<String> {
    if is_valid_https_tiktok_url(url) {
        Some(url.to_string())
    } else {
        None
    }
}

/// Normalizes a `tiktok-rust://...` or `https://...tiktok.com/...` deep link into a safe HTTPS URL.
pub fn parse_deep_link_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '\\'))
    {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix("tiktok-rust://") {
        let rest = rest.trim_start_matches('/');
        if rest.is_empty() {
            return Some("https://www.tiktok.com/".to_string());
        }
        if rest.starts_with("https://") {
            return validate_https_tiktok_url(rest);
        }
        if rest.starts_with("http://") {
            let upgraded = rest.replacen("http://", "https://", 1);
            return validate_https_tiktok_url(&upgraded);
        }
        let first_seg = rest.split(['/', '?', '#']).next().unwrap_or("");
        if is_allowed_tiktok_host(first_seg) {
            return validate_https_tiktok_url(&format!("https://{rest}"));
        }
        let allowed_path = first_seg.starts_with('@')
            || matches!(
                first_seg,
                "foryou"
                    | "following"
                    | "explore"
                    | "search"
                    | "video"
                    | "tag"
                    | "music"
                    | "t"
                    | "live"
                    | "friends"
            );
        if allowed_path {
            return validate_https_tiktok_url(&format!("https://www.tiktok.com/{rest}"));
        }
        return None;
    }
    if trimmed.starts_with("https://") {
        return validate_https_tiktok_url(trimmed);
    }
    None
}

/// Sends a message (typically a deep-link URL or `"FOCUS"`) to the running instance via Named Pipe.
pub fn send_to_running_instance(payload: &str) -> bool {
    let pipe_w = to_wide_null(PIPE_NAME);
    unsafe {
        let Ok(handle) = CreateFileW(
            PCWSTR(pipe_w.as_ptr()),
            GENERIC_WRITE.0,
            FILE_SHARE_NONE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        ) else {
            return false;
        };
        let mut written = 0u32;
        let ok = WriteFile(handle, Some(payload.as_bytes()), Some(&mut written), None).is_ok();
        let _ = CloseHandle(handle);
        ok
    }
}

/// Spawns a background Win32 Named Pipe listener to receive deep links (`tiktok-rust://`) from secondary launches.
pub fn spawn_deep_link_pipe_server<F>(on_message: F)
where
    F: Fn(String) + Send + 'static,
{
    std::thread::spawn(move || {
        let pipe_w = to_wide_null(PIPE_NAME);
        loop {
            unsafe {
                let pipe = CreateNamedPipeW(
                    PCWSTR(pipe_w.as_ptr()),
                    PIPE_ACCESS_INBOUND,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    4,
                    4096,
                    4096,
                    0,
                    None,
                );
                if pipe.is_invalid() {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    continue;
                }
                if ConnectNamedPipe(pipe, None).is_ok() {
                    let mut buf = [0u8; 4096];
                    let mut read = 0u32;
                    if ReadFile(pipe, Some(&mut buf), Some(&mut read), None).is_ok() && read > 0 {
                        let msg = String::from_utf8_lossy(&buf[..read as usize])
                            .trim()
                            .to_string();
                        if !msg.is_empty() {
                            on_message(msg);
                        }
                    }
                    let _ = DisconnectNamedPipe(pipe);
                }
                let _ = CloseHandle(pipe);
            }
        }
    });
}

/// Acquires a per-session Win32 Named Mutex (zero TCP ports used).
/// If an instance is already running, forwards `deep_link` (if any) via Named Pipe and focuses the window.
pub fn acquire_single_instance(
    window_title: &str,
    deep_link: Option<&str>,
) -> Option<SingleInstanceGuard> {
    let mutex_name = to_wide_null("Local\\TikTokRustLauncher_SingleInstance_v1");
    unsafe {
        let handle = CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr())).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            let msg = deep_link.unwrap_or("FOCUS");
            let _ = send_to_running_instance(msg);
            let title_w = to_wide_null(window_title);
            if let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(title_w.as_ptr()))
                && !hwnd.0.is_null()
            {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
            return None;
        }
        Some(SingleInstanceGuard { handle })
    }
}

pub fn apply_dark_titlebar(hwnd_raw: isize, enabled: bool) {
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    let value: i32 = if enabled { 1 } else { 0 };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &value as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// Applies Windows 11 DWM System Backdrop (`none` | `mica` | `acrylic` | `tabbed`).
/// Safe no-op on older Windows builds.
pub fn apply_backdrop_material(hwnd_raw: isize, material: &str) {
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    // DWMSBT_DISABLE = 1, DWMSBT_MAINWINDOW (Mica) = 2, DWMSBT_TRANSIENTWINDOW (Acrylic) = 3, DWMSBT_TABBEDWINDOW = 4
    let value: i32 = match material {
        "mica" => 2,
        "acrylic" => 3,
        "tabbed" => 4,
        _ => 1,
    };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &value as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// Applies native Win32 layered window alpha (`0.35..=1.0`).
pub fn apply_window_opacity(hwnd_raw: isize, opacity: f32) {
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    let clamped = opacity.clamp(0.35, 1.0);
    let alpha = (clamped * 255.0).round() as u8;
    unsafe {
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        if clamped < 0.995 {
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, ex_style | (WS_EX_LAYERED.0 as i32));
            let _ = SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), alpha, LWA_ALPHA);
        } else if (ex_style & (WS_EX_LAYERED.0 as i32)) != 0 {
            let _ = SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), 255, LWA_ALPHA);
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, ex_style & !(WS_EX_LAYERED.0 as i32));
        }
    }
}

/// Registers `tiktok-rust://` protocol handler under `HKCU\Software\Classes\tiktok-rust` (no admin required).
pub fn register_protocol_handler(exe_path: &Path) -> Result<(), String> {
    let exe_str = exe_path.display().to_string();
    let set_reg_sz = |subkey: &str, name: Option<&str>, value: &str| -> Result<(), String> {
        let sub_w = to_wide_null(subkey);
        let val_w = to_wide_null(value);
        let val_bytes = unsafe {
            std::slice::from_raw_parts(val_w.as_ptr() as *const u8, val_w.len() * 2)
        };
        unsafe {
            let mut hkey = windows::Win32::System::Registry::HKEY::default();
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(sub_w.as_ptr()),
                None,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut hkey,
                None,
            )
            .ok()
            .map_err(|e| format!("RegCreateKeyExW {subkey}: {e}"))?;

            let name_w = name.map(to_wide_null);
            let name_ptr = match &name_w {
                Some(w) => PCWSTR(w.as_ptr()),
                None => PCWSTR::null(),
            };
            let res = RegSetValueExW(hkey, name_ptr, None, REG_SZ, Some(val_bytes));
            let _ = RegCloseKey(hkey);
            res.ok().map_err(|e| format!("RegSetValueExW {subkey}: {e}"))
        }
    };

    set_reg_sz(
        r"Software\Classes\tiktok-rust",
        None,
        "URL:TikTok Rust Launcher Protocol",
    )?;
    set_reg_sz(r"Software\Classes\tiktok-rust", Some("URL Protocol"), "")?;
    set_reg_sz(
        r"Software\Classes\tiktok-rust\shell\open\command",
        None,
        &format!("\"{exe_str}\" \"%1\""),
    )?;
    Ok(())
}

pub fn unregister_protocol_handler() -> Result<(), String> {
    let sub_w = to_wide_null(r"Software\Classes\tiktok-rust");
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(sub_w.as_ptr()));
    }
    Ok(())
}

/// Checks if any target game/editor process (e.g. `obs64.exe`, `GTA5.exe`) is currently running.
pub fn detect_heavy_process_running(targets: &[String]) -> Option<String> {
    if targets.is_empty() {
        return None;
    }
    let lowered: Vec<String> = targets.iter().map(|s| s.to_ascii_lowercase()).collect();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return None;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = None;
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                let name_lower = name.to_ascii_lowercase();
                if lowered.iter().any(|t| t == &name_lower) {
                    found = Some(name);
                    break;
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}

/// Returns current Rust host process working set RAM in MB.
pub fn current_process_ram_mb() -> f64 {
    unsafe {
        let mut counters = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        if GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut counters,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
        .is_ok()
        {
            (counters.WorkingSetSize as f64) / (1024.0 * 1024.0)
        } else {
            0.0
        }
    }
}

// ---------------------------------------------------------------------------
// System Tray Controller (tray-icon 0.28.0)
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleShow,
    ToggleMiniPlayer,
    ToggleBypass,
    PurgeCache,
    Quit,
}

pub struct TrayController {
    _tray: TrayIcon,
}

const EMBEDDED_ICON_32_RGBA: &[u8] = include_bytes!("../assets/icon-32.rgba");

pub fn load_window_icon() -> Option<tao::window::Icon> {
    tao::window::Icon::from_rgba(EMBEDDED_ICON_32_RGBA.to_vec(), 32, 32).ok()
}

fn generate_neon_icon() -> Option<Icon> {
    Icon::from_rgba(EMBEDDED_ICON_32_RGBA.to_vec(), 32, 32).ok()
}

/// Copies a local file path to the Windows Clipboard as `CF_HDROP` so the user can paste
/// (`Ctrl+V`) the file directly into Discord, WhatsApp, Telegram, or Explorer.
pub fn copy_file_to_clipboard_cf_hdrop(path: &Path) -> Result<(), String> {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    // Strip extended-length prefix \\?\ because some apps (Discord/Electron) reject it in CF_HDROP
    let raw_str = abs.to_string_lossy();
    let clean_str = raw_str.strip_prefix(r"\\?\").unwrap_or(&raw_str);
    let mut wide: Vec<u16> = OsStr::new(clean_str).encode_wide().collect();
    wide.push(0); // null terminator for file path
    wide.push(0); // double-null terminator for DROPFILES list

    // DROPFILES header is 20 bytes: u32 pFiles, i32 pt.x, i32 pt.y, i32 fNC, i32 fWide
    let header_bytes = 20usize;
    let total_bytes = header_bytes + wide.len() * 2;

    unsafe {
        if OpenClipboard(None).is_err() {
            return Err("OpenClipboard falhou".into());
        }
        let _ = EmptyClipboard();
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, total_bytes) else {
            let _ = CloseClipboard();
            return Err("GlobalAlloc falhou".into());
        };
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
            let _ = CloseClipboard();
            return Err("GlobalLock falhou".into());
        }
        // pFiles = 20, pt = (0,0), fNC = 0, fWide = 1
        let header: [u32; 5] = [header_bytes as u32, 0, 0, 0, 1];
        core::ptr::copy_nonoverlapping(header.as_ptr() as *const u8, ptr, header_bytes);
        core::ptr::copy_nonoverlapping(
            wide.as_ptr() as *const u8,
            ptr.add(header_bytes),
            wide.len() * 2,
        );
        let _ = GlobalUnlock(hmem);

        let res = SetClipboardData(CF_HDROP.0 as u32, Some(HANDLE(hmem.0)));
        let _ = CloseClipboard();
        res.map(|_| ()).map_err(|e| format!("SetClipboardData(CF_HDROP): {e}"))
    }
}

/// Computes target `(x, y, width, height)` in physical pixels for monitor snap presets (#11).
pub fn compute_monitor_preset_rect(
    mon_x: i32,
    mon_y: i32,
    mon_w: u32,
    mon_h: u32,
    preset: &str,
) -> (i32, i32, u32, u32) {
    let mw = mon_w.max(640);
    let mh = mon_h.max(480);
    match preset {
        "coluna_esquerda" => (mon_x, mon_y, 410.min(mw), mh.saturating_sub(48).max(520)),
        "coluna_direita" => {
            let w = 410.min(mw);
            (
                mon_x + (mw - w) as i32,
                mon_y,
                w,
                mh.saturating_sub(48).max(520),
            )
        }
        "cinema" => (mon_x, mon_y, mw, mh),
        "mini_topo_dir" => {
            let w = 420.min(mw);
            let h = 760.min(mh.saturating_sub(64).max(500));
            (mon_x + (mw - w) as i32 - 16, mon_y + 16, w, h)
        }
        _ => {
            // "principal": centered 82% x 88%
            let w = ((mw as f64) * 0.82).clamp(960.0, mw as f64) as u32;
            let h = ((mh as f64) * 0.88).clamp(640.0, mh.saturating_sub(48) as f64) as u32;
            (
                mon_x + ((mw - w) / 2) as i32,
                mon_y + ((mh.saturating_sub(48).saturating_sub(h)) / 2) as i32,
                w,
                h,
            )
        }
    }
}

impl TrayController {
    pub fn create<F>(on_action: F) -> Option<Self>
    where
        F: Fn(TrayAction) + Send + 'static,
    {
        let menu = Menu::new();
        let item_show = MenuItem::new("Mostrar / Ocultar Janela", true, None);
        let item_mini = MenuItem::new("Alternar Mini-Player (Alt+P)", true, None);
        let item_bypass = MenuItem::new("Bypass Rede 1-Clique (Alt+Shift+B)", true, None);
        let item_cache = MenuItem::new("Limpar Cache NVMe (preserva login)", true, None);
        let item_quit = MenuItem::new("Sair do TikTok Launcher", true, None);

        let _ = menu.append(&item_show);
        let _ = menu.append(&item_mini);
        let _ = menu.append(&item_bypass);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_cache);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_quit);

        let mut id_map = HashMap::new();
        id_map.insert(item_show.id().0.clone(), TrayAction::ToggleShow);
        id_map.insert(item_mini.id().0.clone(), TrayAction::ToggleMiniPlayer);
        id_map.insert(item_bypass.id().0.clone(), TrayAction::ToggleBypass);
        id_map.insert(item_cache.id().0.clone(), TrayAction::PurgeCache);
        id_map.insert(item_quit.id().0.clone(), TrayAction::Quit);

        let icon = generate_neon_icon()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("TikTok Rust Launcher")
            .with_icon(icon)
            .build()
            .ok()?;

        std::thread::spawn(move || {
            let rx = MenuEvent::receiver();
            while let Ok(evt) = rx.recv() {
                if let Some(&action) = id_map.get(&evt.id.0) {
                    on_action(action);
                }
            }
        });

        Some(Self { _tray: tray })
    }
}

// ---------------------------------------------------------------------------
// Global Hotkeys Controller (global-hotkey 0.11.0)
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalHotkeyAction {
    BossKey,
    PlayPause,
    NextVideo,
    PrevVideo,
    ToggleMute,
}

pub struct GlobalHotkeyController {
    manager: GlobalHotKeyManager,
    registered: Vec<HotKey>,
}

impl GlobalHotkeyController {
    pub fn new<F>(on_action: F) -> Option<Self>
    where
        F: Fn(GlobalHotkeyAction) + Send + 'static,
    {
        let manager = GlobalHotKeyManager::new().ok()?;
        let bindings = [
            (
                HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyH),
                GlobalHotkeyAction::BossKey,
            ),
            (
                HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space),
                GlobalHotkeyAction::PlayPause,
            ),
            (
                HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowDown),
                GlobalHotkeyAction::NextVideo,
            ),
            (
                HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowUp),
                GlobalHotkeyAction::PrevVideo,
            ),
            (
                HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyM),
                GlobalHotkeyAction::ToggleMute,
            ),
        ];

        let mut id_map = HashMap::new();
        for (hk, act) in &bindings {
            id_map.insert(hk.id(), *act);
        }

        std::thread::spawn(move || {
            let rx = GlobalHotKeyEvent::receiver();
            while let Ok(evt) = rx.recv() {
                if evt.state == HotKeyState::Pressed
                    && let Some(&action) = id_map.get(&evt.id)
                {
                    on_action(action);
                }
            }
        });

        Some(Self {
            manager,
            registered: Vec::new(),
        })
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        for hk in self.registered.drain(..) {
            let _ = self.manager.unregister(hk);
        }
        if !enabled {
            return;
        }
        let specs = [
            HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyH),
            HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space),
            HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowDown),
            HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowUp),
            HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyM),
        ];
        for hk in specs {
            if self.manager.register(hk).is_ok() {
                self.registered.push(hk);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_link_parser_accepts_only_tiktok_urls() {
        assert_eq!(
            parse_deep_link_url("tiktok-rust://@user/video/7400000000"),
            Some("https://www.tiktok.com/@user/video/7400000000".to_string())
        );
        assert_eq!(
            parse_deep_link_url("https://www.tiktok.com/@user/video/123"),
            Some("https://www.tiktok.com/@user/video/123".to_string())
        );
        assert_eq!(parse_deep_link_url("tiktok-rust://evil.com/phish"), None);
        assert_eq!(parse_deep_link_url("javascript:alert(1)"), None);
        // Host-spoofing & userinfo bypass defenses
        assert_eq!(
            parse_deep_link_url("https://www.tiktok.com:443@evil.com/phish"),
            None
        );
        assert_eq!(
            parse_deep_link_url("https://evil.com/tiktok.com/video/123"),
            None
        );
        assert_eq!(parse_deep_link_url("https://evil-tiktok.com/"), None);
        assert_eq!(parse_deep_link_url("https://.tiktok.com/"), None);
        assert_eq!(
            parse_deep_link_url(r"https://www.tiktok.com\@evil.com/"),
            None
        );
        assert_eq!(
            parse_deep_link_url("tiktok-rust://www.tiktok.com:443@evil.com/"),
            None
        );
        assert!(is_valid_https_tiktok_or_cdn_url(
            "https://v16-webapp.tiktokcdn-us.com/video/tos/test.mp4"
        ));
        assert!(!is_valid_https_tiktok_or_cdn_url(
            "https://evil.com/tiktokcdn.com/video.mp4"
        ));
    }

    #[test]
    fn process_ram_and_detector_run_cleanly() {
        assert!(current_process_ram_mb() > 0.0);
        assert!(detect_heavy_process_running(&["nonexistent_game_99999.exe".into()]).is_none());
    }

    #[test]
    fn embedded_icon_and_monitor_presets_work() {
        assert_eq!(EMBEDDED_ICON_32_RGBA.len(), 32 * 32 * 4);
        assert!(load_window_icon().is_some());
        let (x, y, w, h) = compute_monitor_preset_rect(1920, 0, 1920, 1080, "coluna_direita");
        assert_eq!(x, 1920 + (1920 - 410));
        assert_eq!(y, 0);
        assert_eq!(w, 410);
        assert_eq!(h, 1032);
    }
}
