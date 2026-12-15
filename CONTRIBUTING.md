# Contributing to TokForge

Thank you for helping improve **TokForge** (`DevilNine/tokforge`). This guide covers the local toolchain, non-negotiable architectural invariants, verification gates, and Plugin SDK v2 authoring rules.

Please review our [Code of Conduct](CODE_OF_CONDUCT.md) before participating.

---

## Prerequisites

- **OS:** Windows 10 or Windows 11 (x64)
- **Rust:** `1.85+` (`edition = "2024"` in `Cargo.toml`)
- **Edge WebView2 Runtime:** pre-installed on Windows 11; install the [Evergreen Standalone Installer](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) on Windows 10 if missing
- **Node.js:** `18+` (used strictly for syntax verification via `node --check` on `engine/*.js`; no npm build step is required)
- **Optional CLI tools on `PATH`** (for creator/media features): `yt-dlp.exe`, `ffmpeg.exe`, `mpv.exe`, `NanaZipC.exe`

---

## Repository Layout

```text
tokforge/
├── src/                  # Native Rust backend (tao, wry, WebView2 COM, Win32, SQLite, SMTC)
│   ├── main.rs           # Event loop, CLI commands, IPC dispatcher, Split View layout
│   ├── config.rs         # TOML schema, clamping/sanitization, Chromium launch args
│   ├── net_filter.rs     # Sovereign Allowlist + Safe/Strict network filter tiers
│   ├── webview_hook.rs   # Targeted WebView2 WebResourceRequested + passive response monitor
│   ├── library.rs        # SQLite v2 vault (videos, collections, queue, watchlist, exports)
│   ├── plugins.rs        # Plugin SDK v2 loader, isolated storage, audited .zip installer
│   ├── win32_native.rs   # DWM backdrop/titlebar, Tray, Global Hotkeys, Deep Links, CF_HDROP
│   ├── smtc.rs           # Windows 11 SystemMediaTransportControls integration
│   ├── media_tools.rs    # yt-dlp / ffmpeg / mpv wrappers, snapshots, Markdown clipper
│   ├── batch_dl.rs       # Concurrent Rust download worker pool
│   ├── feed_rules.rs     # Client-side feed filter config (feed_rules.toml)
│   ├── selectors.rs      # DOM selector hotfix engine (selectors_override.toml)
│   ├── catalog.rs        # Original MIT presets, GLSL shaders & dynamic user asset discovery
│   ├── cache.rs          # Single-pass profile cache measurement & disposable cache purge
│   ├── profiles.rs       # Multi-profile isolation manager
│   ├── themes.rs         # CSS theme hot-reload watcher
│   ├── ipc.rs            # Typed JS <-> Rust IPC command & state payloads
│   └── e2e.rs            # Silent headless E2E, DOM Doctor, For You FPS audit & doc screenshots
├── engine/               # Injected WebView2 frontend scripts (vanilla ES, zero bundler)
│   ├── pro-modules.js    # Player Pro, Web Audio/EQ, GLSL Shaders, Plugin SDK v2 runtime
│   ├── launcher-bridge.js# 6-tab TokForge Studio UI & Rust IPC bridge
│   └── tiktok-clean-engine.user.js # Feed UX enhancements & canonical clean link resolver
├── assets/               # App icon (icon.ico), SVG emblem (logo.svg), original MIT GLSL shaders
├── docs/screenshots/     # Real headless-captured showcase screenshots
├── plugins/              # Starter CSS plugins (disabled by default)
└── themes/               # Hot-reloadable CSS themes
```

---

## Non-Negotiable Invariants

Pull requests that violate any of the following rules will not be merged:

1. **Auth, Anti-Bot & Engagement Integrity:** Never intercept, spoof, delay, or block TikTok authentication, anti-bot, CAPTCHA, or engagement endpoints (`passport`, `mssdk`, `sec_sdk`, `captcha`, `mcs-*`, `/api/commit/*`, `/api/item/collect`, `oauth`, `tiktokcdn`). The **Sovereign Allowlist** in `src/net_filter.rs` always takes precedence over `Strict` mode and `net_rules.toml`.
2. **No Global Wildcard `"*"` Filter:** Never register `"*"` in WebView2 `AddWebResourceRequestedFilter`. Only register explicit narrow domain/path patterns so Chromium networking stays native and fast.
3. **Zero Telemetry & Zero Bloat:** No outbound analytics, crash reporters, update pings, or bundled local AI plugins.
4. **Safe-by-Default Feature Flags:** All experimental, behavioral, visual-FX, and global-hotkey flags **must default to `false` / `"off"` / `"none"`** until backed by measured benchmarks.
5. **100% MIT-Clean Assets:** Do not commit third-party copyrighted art, fonts, or shaders without a compatible permissive license. Dynamic user asset folders remain gitignored.
6. **Command & Path Hardening:** Every external subprocess call (`yt-dlp`, `ffmpeg`, `mpv`, `NanaZipC`) must run silently (`CREATE_NO_WINDOW`), validate URLs strictly by host, and pass `--` before untrusted URLs/paths where supported.
7. **Zero Personal Data or Secrets:** Never commit `config.toml`, `data/`, `*.db`, personal home-directory paths, tokens, or private vault references.
8. **Encoding Discipline:** Save all Rust, JS, CSS, TOML, SVG, and Markdown files as **UTF-8 without BOM**. Save `.bat`/`.cmd` launchers as **pure ASCII with CRLF (`\r\n`)** line endings.

---

## Code Style & Mandatory Verification Gate

Before opening a pull request, run every check below and confirm zero warnings and zero failures:

```powershell
# 1. JavaScript syntax verification (all 3 engine scripts)
node --check engine/pro-modules.js
node --check engine/launcher-bridge.js
node --check engine/tiktok-clean-engine.user.js

# 2. Rust lint & unit tests (warnings are fatal)
cargo clippy --all-targets -- -D warnings
cargo test

# 3. Release build
cargo build --release

# 4. Silent headless runtime verification (run sequentially to avoid profile lock contention)
.\target\release\tokforge.exe --check
.\target\release\tokforge.exe --doctor
.\target\release\tokforge.exe --e2e
.\target\release\tokforge.exe --foryou-audit
```

Expected baselines:
- `cargo clippy --all-targets -- -D warnings`: `0` warnings, `0` errors
- `cargo test`: `100%` passing
- `--check`: `"status": "OK"`, `"icon_embedded": true`, `"wildcard_star_used": false`
- `--doctor`: `"status": "HEALTHY"`, `"warnings": []`
- `--e2e`: `"status": "PASS"`, `"failures": []`

---

## Authoring Plugins (Plugin SDK v2)

Plugins live in `plugins/<plugin-id>/` with a `plugin.toml` manifest:

```toml
id = "my-plugin"
name = "My Custom Plugin"
version = "1.0.0"
description = "Adds a custom Studio card and reacts to video switches."
enabled = false
permissions = ["css", "js", "storage"]
entry_css = "style.css"
entry_js = "main.js"
```

### Community Plugin Rules
- **Allowed permissions:** `"css"`, `"js"`, `"storage"` (isolated per-plugin `plugins/<id>/state.json`, capped at 256 KB).
- **Audited `.zip` installs:** Packages containing executables or OS scripts, symlinks, zip bombs, or path traversal entries (`..`) are automatically rejected. Newly installed plugins always start with `enabled = false`.
- **Clean lifecycle:** Return a disposer function from `entry_js` to clean up DOM nodes, observers, or listeners on hot-reload or disable.
- **Safe Mode:** `--safe-mode` disables all plugins and `tiktok-clean-engine.user.js` immediately for troubleshooting.

---

## Reporting Security Issues

Do not open public issues for security vulnerabilities. Follow the private reporting process in [SECURITY.md](SECURITY.md).
