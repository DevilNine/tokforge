<p align="center">
  <img src="assets/logo.svg" alt="TokForge Emblem" width="136" height="136" />
</p>

<h1 align="center">TokForge</h1>

<p align="center">
  <strong>A blazing-fast 5 MB native Rust + Edge WebView2 desktop client for TikTok Web on Windows.</strong><br/>
  Pure Video mode · 100 FPS · Original MIT GLSL Shaders · Plugin SDK v2 · Win11 SMTC · Native Split View · Offline SQLite Vault.
</p>

<p align="center">
  <strong>🇺🇸 English</strong> &nbsp;|&nbsp; <a href="README.pt-BR.md">🇧🇷 Português (BR)</a>
</p>

<p align="center">
  <a href="https://github.com/DevilNine/tokforge/releases/latest"><img src="https://img.shields.io/github/v/release/DevilNine/tokforge?style=flat-square&color=22D3EE&labelColor=111827" alt="GitHub Release" /></a>
  <a href="https://github.com/DevilNine/tokforge/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/DevilNine/tokforge/ci.yml?branch=main&style=flat-square&label=CI&labelColor=111827" alt="CI Status" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-F91880?style=flat-square&labelColor=111827" alt="MIT License" /></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-1.85%2B%20(2024)-DEA584?style=flat-square&logo=rust&logoColor=white&labelColor=111827" alt="Rust 1.85+" /></a>
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-6366F1?style=flat-square&logo=windows&logoColor=white&labelColor=111827" alt="Windows 10/11 x64" />
  <img src="https://img.shields.io/badge/Binary-~5.3%20MB-10B981?style=flat-square&labelColor=111827" alt="Binary Size ~5.3 MB" />
  <a href="https://github.com/DevilNine/tokforge/stargazers"><img src="https://img.shields.io/github/stars/DevilNine/tokforge?style=flat-square&color=F59E0B&labelColor=111827" alt="GitHub Stars" /></a>
</p>

<p align="center">
  <a href="#showcase">Showcase</a> ·
  <a href="#why-tokforge">Why TokForge</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#features">Features</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#keyboard-shortcuts">Shortcuts</a> ·
  <a href="#cli-reference">CLI</a> ·
  <a href="#plugin-sdk-v2">Plugin SDK v2</a> ·
  <a href="#privacy--anti-ban-philosophy">Privacy</a>
</p>

---

## Showcase

Real headless captures rendered live against `tiktok.com` using `tokforge.exe --capture-docs docs/screenshots`:

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/01-pure-video-aurora.png" alt="Pure Video Mode with Aurora Cyber Shader" width="100%" /><br/>
      <sub><strong>Pure Video + Aurora Cyber</strong> — Ambient pillarbox stripped, original MIT GLSL aurora mesh</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/02-studio-presets.png" alt="TokForge Studio Presets and Style Tab" width="100%" /><br/>
      <sub><strong>TokForge Studio v0.4 (<code>Alt + L</code>)</strong> — 8 original MIT presets, typography &amp; live appearance controls</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/03-studio-player-audio.png" alt="TokForge Studio Player Pro and WebAudio EQ Tab" width="100%" /><br/>
      <sub><strong>Player Pro &amp; Audio Suite</strong> — Frame-step, A-B loop, 5-band EQ, Audio-Reactive, MPV &amp; Discord clips</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/04-theme-terminal-crt.png" alt="Phosphor Terminal Theme with CRT Subtle GLSL Shader" width="100%" /><br/>
      <sub><strong>Phosphor Terminal + CRT Shader</strong> — High-contrast monochrome accent + lightweight GLSL scanlines</sub>
    </td>
  </tr>
</table>

---

## Why TokForge?

Running TikTok in a regular browser tab mixes sessions, lacks precision playback/creator tools, and has no offline searchable library. Wrapping it in Electron ships a redundant ~250 MB Chromium binary. **TokForge** pairs a `5.26 MiB` native Rust executable (`tao` + `wry` + `webview2-com` + Win32/WinRT + bundled `rusqlite`) with the **Microsoft Edge WebView2** runtime already present on Windows.

| Capability | Browser Tab | Electron Wrapper | **TokForge (v0.4.1)** |
| :--- | :---: | :---: | :---: |
| Executable Footprint | Full browser | ~180–280 MB | **`5.26 MiB` single `.exe`** |
| Feed Smoothness (`--foryou-audit`) | Varies | Heavy IPC overhead | **100+ FPS · p95 `10.1 ms` · `0` janks** |
| IPC State Push Latency | N/A | Multi-process JSON | **`< 1 ms`** (cached runtime snapshots) |
| Idle Background CPU | Tab timers | Renderer + Node | **`0%`** (`Condvar`-parked Game Mode) |
| Win11 SMTC & Media Keys | Partial | Plugin-dependent | **Native WinRT SMTC (`src/smtc.rs`)** |
| Native Split View (Zero Re-Login) | Separate tabs | Rare | **2 WebViews on 1 `WebContext`** |
| Offline SQLite Vault & Anti-Loss Favs | None | None | **SQLite v2 + JSON/CSV/Obsidian `.base`** |
| Auth & Anti-Bot Safety | Native | Often patched | **100% Untouched (Sovereign Allowlist)** |

---

## Architecture

```mermaid
flowchart LR
    subgraph RUST["Native Rust Host (src/)"]
        WIN["tao + Win32 / DWM\nTray · Global Hotkeys · Presets · CF_HDROP"]
        SMTC["Win11 SMTC\n(src/smtc.rs)"]
        NET["Sovereign Allowlist\n& Selective Shield (src/net_filter.rs)"]
        DB["SQLite v2 Vault\n(data/library.db)"]
        MEDIA["Batch Pool & Media Tools\nyt-dlp · ffmpeg · mpv · NanaZipC"]
        PLUG["Plugin Loader & Hot-Reload\n(plugins/ + themes/)"]
    end

    subgraph WV["Edge WebView2 (Shared WebContext / Session)"]
        MAIN["Primary WebView\ntiktok.com"]
        SPLIT["Optional Split View\n(35%–80%, zero re-login)"]
        ENG["Injected Engine (engine/)\npro-modules.js · launcher-bridge.js\ntiktok-clean-engine.user.js"]
    end

    WIN <--> MAIN
    WIN <--> SPLIT
    SMTC <--> MAIN
    NET -. "Targeted filters only\n(zero wildcard *)" .-> MAIN
    ENG <--> |"Typed JSON IPC (<1ms)"| RUST
    PLUG -. "Hot-reload CSS/JS\n+ state.json" .-> ENG
    DB <--> |"Vault / Queue / Watchlist"| RUST
    MEDIA <--> |"CREATE_NO_WINDOW"| RUST
```

---

## Features

Press **`Alt + L`** anywhere inside TokForge to open the 6-tab **TokForge Studio**:

### 1. Pure Video & Original MIT GLSL Shader Studio
- **8 original MIT presets:** `OLED Obsidian`, `Aurora Cyber`, `Starfield Deep`, `Midnight Cyan`, `Crimson Studio`, `Phosphor Terminal`, `CRT Retro`, and `TikTok Native` — plus custom user presets saved to `config.toml`.
- **6 original MIT GLSL shaders:** `aurora-mesh.frag`, `starfield-oled.frag`, `audio-neon-pulse.frag`, `crt-subtle.frag`, `dither-matrix.frag`, and `film-grain.frag` (capped at `1280×720` internal buffer, paused on `document.hidden` and `prefers-reduced-motion`).
- **Pure Video Mode:** strips distracting ambient pillarbox bars around vertical videos cleanly.
- **Hot-reloadable CSS themes & custom assets:** 6 built-in Windows system fonts (`Segoe UI Variable`, `Cascadia Code`, `Consolas`, `Bahnschrift`, `Trebuchet MS`, `Georgia`), live-reloading `themes/*.css`, and automatic discovery for your own wallpapers (`assets/custom-bg/`), stickers (`assets/custom-stickers/`), or local fonts (`assets/fonts/files/`).

### 2. Player Pro & Web Audio Engine
- **Precision playback:** frame-step backward/forward (`,` / `.`), **A-B Loop** (`[` / `]` / `\`), `0.25x–4.0x` playback rate with `preservesPitch`, smooth zoom & drag-to-pan (`Ctrl + Scroll` / `0`), real-time brightness/contrast/saturation filters, and optional **Auto-Advance** (OFF by default).
- **Web Audio Suite (OFF by default):** loudness normalizer, **5-band parametric EQ** (`60Hz`, `230Hz`, `910Hz`, `3.6kHz`, `14kHz`, `-12` to `+12 dB`), audio output device picker, and optional `AnalyserNode` uniforms (`u_bass`, `u_mid`, `u_high`) for audio-reactive shaders.
- **1-Click MPV Bridge:** launches the active video in `mpv.exe` with hardware decoding (`--hwdec=nvdec`).

### 3. Creator Suite & Discord Clip Workflow
- **Concurrent Batch Downloader (`src/batch_dl.rs`):** 2-worker Rust pool wrapping `yt-dlp` with deduplication, `--embed-metadata --embed-thumbnail`, and clean `WAV`/`MP3` audio extraction.
- **A-B Clip → Discord `< 10 MB` on `Ctrl+V`:** trims your A-B selection via `ffmpeg` into **MP4**, **GIF**, **Animated WebP**, or a bitrate-targeted **Discord `< 10 MB` MP4**, then copies the file to the Windows Clipboard via **`CF_HDROP`** so you can paste it directly into Discord or WhatsApp.
- **Frame Snapshots & Markdown Clipper:** capture 1:1 PNG frames (`Alt + Shift + S` → `captures/`) or save clean YAML-frontmatter Markdown notes (`Alt + S` → `creator.obsidian_inbox_dir`, default `data/notes`).

### 4. Offline SQLite Vault v2 & Anti-Loss Favorites
- **Local library (`data/library.db`):** instant search across watched history and local favorites, collections/folders, inline per-video notes & tags, **Watch Later** queue (`Shift + Q`), and an offline **Creator Watchlist** with last-seen video markers.
- **Anti-loss favorites queue:** passively detects non-2xx engagement responses and queues failed favorites locally so nothing gets lost.
- **Open portability:** export to **JSON**, **CSV** (OWASP formula-injection safe), or **Obsidian `.base`**, import TikTok's official `user_data_tiktok.json`, and create `zstd` compressed backups via `NanaZipC`.

### 5. Selective 3-Tier Network Shield & DOM Doctor
- **3 modes (`off` / `safe` / `strict`):** starts `off` by default; supports optional custom rules in `net_rules.toml` that are always subordinate to the **Sovereign Allowlist**.
- **Passive engagement monitor & 1-click Bypass (`Alt + Shift + B`):** observes `FAVORITE`, `LIKE`, `FOLLOW`, and `COMMENT` HTTP status codes without touching requests, with instant diagnostic bypass.
- **Client-side Feed Filters (`feed_rules.toml`, OFF by default):** skip videos by keywords, `#hashtags`, `@authors`, sponsored tags, LIVE streams, or duration range (100% DOM).
- **DOM Doctor (`--doctor`) + Network Telemetry Auditor (`--net-audit`) + `selectors_override.toml`:** verifies critical TikTok DOM selectors headlessly, passively audits live network hosts against the Sovereign Allowlist, and applies CSS/DOM hotfixes without recompiling Rust.

### 6. Native Windows 11 Integration & Hardware Guard
- **SMTC (`src/smtc.rs`):** integrates title, author, and playback state with physical/Bluetooth media keys and the Windows 11 media overlay.
- **Native Split View:** opens a second side-by-side WebView2 (`35%–80%`) inside the same `WebContext` (shared login, zero re-login; frees RAM completely when toggled OFF).
- **Window Polish & Multi-Monitor Presets:** `Primary`, `Left Column`, `Right Column`, `Cinema`, and `Mini Top` snap presets, Mini-Player PiP (`Alt + P`), DWM Dark Titlebar / Mica / Acrylic / Frameless, System Tray, optional Global Hotkeys + **Boss Key** (`Ctrl + Alt + H`), and `tiktok-rust://` deep links.
- **Hardware Guard:** multi-profile isolation (`--profile <name>`), configurable `--disk-cache-size` (`disk_cache_mb`) to protect DRAM-less NVMe SSDs, automatic **Game/Render Mode** (pauses heavy FX + trims memory while games/OBS/DaVinci run), and optional **Perf HUD**.

---

## Installation

### Prerequisites
- **Windows 10 or Windows 11 (x64)**
- **Microsoft Edge WebView2 Runtime** (pre-installed on Windows 11; [Evergreen Standalone Installer](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) for Windows 10)
- **Optional CLI tools on `PATH`** (for downloads, A-B clips, MPV, and `zstd` backups):
  ```powershell
  winget install yt-dlp.yt-dlp Gyan.FFmpeg M2Team.NanaZip
  ```

### Option A — Download Prebuilt Release (Fastest)
1. Download `tokforge-v0.4.1-windows-x64.zip` from [**GitHub Releases**](https://github.com/DevilNine/tokforge/releases/latest).
2. Verify the checksum against `SHA256SUMS.txt` and extract to any folder.
3. Run `tokforge.exe` (or `Abrir-TikTok-Launcher.bat`). `config.toml` is generated automatically on first launch.

### Option B — Build from Source (Rust 1.85+)
```powershell
# 1. Clone the repository
git clone https://github.com/DevilNine/tokforge.git
cd tokforge

# 2. (Optional) Start from the documented example config
Copy-Item config.example.toml config.toml

# 3. Compile release binary (~5.3 MB)
cargo build --release

# 4. Run silent environment self-check
.\target\release\tokforge.exe --check

# 5. Launch TokForge
.\Abrir-TikTok-Launcher.bat
```

---

## Keyboard Shortcuts

### In-App Shortcuts
| Shortcut | Action |
| :--- | :--- |
| `Alt + L` | Toggle **TokForge Studio** (6 tabs) |
| `Alt + T` | Toggle **TikTok Clean Engine** settings |
| `Alt + P` | Toggle **Mini-Player PiP** (`430×780` + Always-on-Top) |
| `Alt + Shift + B` | Toggle **1-Click Network Diagnostic Bypass** |
| `Shift + Q` | Add active video to **Watch Later** queue |
| `Alt + S` | Clip active video to Markdown note (`creator.obsidian_inbox_dir`) |
| `Alt + Shift + S` | Save 1:1 PNG frame snapshot (`captures/`) |
| `,` / `.` | Step backward / forward 1 frame (**Player Pro**) |
| `[` / `]` / `\` | Set loop point A / point B / clear **A-B Loop** |
| `Ctrl + Scroll` / `0` | Smooth video zoom (+ drag to pan) / reset zoom to `100%` |
| `←` / `→` | Seek `-5s` / `+5s` |
| `Space` | Play / Pause without scrolling the feed |
| `H` | Toggle **Clean Mode** (hide feed overlays) |
| `Shift + C` | Copy canonical clean URL of active video |

### Windows Global Hotkeys *(OFF by default — enable `windows_native.enable_global_hotkeys = true`)*
| Global Hotkey | Action |
| :--- | :--- |
| `Ctrl + Alt + H` | **Boss Key** (pause, mute, and hide window immediately) |
| `Ctrl + Alt + Space` | Global Play / Pause |
| `Ctrl + Alt + ↓` / `↑` | Next / Previous video |
| `Ctrl + Alt + M` | Mute / Unmute |

---

## CLI Reference

All 15 CLI flags and launch modifiers supported by `tokforge.exe`:

```powershell
# GUI launch & modifiers
.\target\release\tokforge.exe                         # Launch desktop GUI
.\target\release\tokforge.exe --safe-mode             # Launch without plugins & Clean Engine
.\target\release\tokforge.exe --profile work          # Launch isolated profile (data/profiles/work)
.\target\release\tokforge.exe "tiktok-rust://..."     # Open validated deep link in running instance

# Diagnostics, configuration & maintenance (headless)
.\target\release\tokforge.exe --help                  # Show CLI usage
.\target\release\tokforge.exe --check                 # JSON self-check (WebView2, icon, flags, SQLite)
.\target\release\tokforge.exe --doctor                # Headless DOM selector health diagnostics
.\target\release\tokforge.exe --net-audit             # Passive read-only live network host telemetry audit
.\target\release\tokforge.exe --print-config          # Print effective sanitized config.toml
.\target\release\tokforge.exe --list-themes           # List presets, plugins, and profiles
.\target\release\tokforge.exe --test-filter "https://analytics.tiktok.com/api/v2/pixel"
.\target\release\tokforge.exe --purge-cache           # Purge disposable cache (preserves login/cookies)
.\target\release\tokforge.exe --register-protocol     # Register tiktok-rust:// in HKCU
.\target\release\tokforge.exe --unregister-protocol   # Remove tiktok-rust:// from HKCU

# Silent off-screen automation & audit suites
.\target\release\tokforge.exe --e2e [dir]             # Full headless E2E suite against tiktok.com
.\target\release\tokforge.exe --foryou-audit [dir]    # Live For You FPS, p95, jank & DOM audit
.\target\release\tokforge.exe --capture-docs [dir]    # Capture 4 showcase screenshots off-screen
```

---

## Plugin SDK v2

Create `plugins/my-plugin/plugin.toml` + `main.js` (hot-reloaded on save, or install audited `.zip` packages from Tab 5; exposes `window.TokForge.api`, aliased as `window.TikTokRust.api`):

**`plugins/my-plugin/plugin.toml`**
```toml
id = "my-plugin"
name = "Session Counter"
version = "1.0.0"
description = "Counts watched videos using isolated per-plugin storage."
enabled = false
permissions = ["js", "storage"]
entry_js = "main.js"
```

**`plugins/my-plugin/main.js`**
```js
// `ttrl` provides: toast, getActiveVideo, getActiveMeta, onVideoChange,
// onFavoriteResult, registerShortcut, registerStudioCard, pluginId, storage
const offVideo = ttrl.onVideoChange((meta) => {
  const count = (ttrl.storage.get('seen', 0) || 0) + 1;
  ttrl.storage.set('seen', count);
  ttrl.registerStudioCard(
    'session-counter',
    `<strong>Watched this session:</strong> ${count} (${meta.author || '@'})`
  );
});

ttrl.registerShortcut('alt+shift+k', () => {
  ttrl.toast(`Videos watched: ${ttrl.storage.get('seen', 0)}`);
});

// Return a cleanup disposer invoked on hot-reload or plugin disable
return () => offVideo();
```

> **Static Zip Audit:** `.zip` plugin uploads are scanned before and after extraction. OS executables/scripts, symlinks, zip bombs, and path traversal entries (`..`) are rejected automatically. Installed plugins always start `enabled = false`.

---

## Privacy & Anti-Ban Philosophy

1. **Non-Negotiable Sovereign Allowlist (`src/net_filter.rs`):** Authentication, anti-bot, CAPTCHA, and engagement endpoints (`passport`, `mssdk`, `sec_sdk`, `verify`, `captcha`, `mcs-*.tiktokv.com`, `/login`, `oauth`, `tiktok.com/api/`, `/api/commit/`, `/api/item/collect`, `webcast`, `tiktokcdn`, `/video/tos/`) are **never blocked or modified**, even in `strict` mode or with custom `net_rules.toml`.
2. **Zero `"*"` Wildcard Filters:** `WebResourceRequested` never registers a global wildcard; Chromium handles normal traffic natively with zero interception overhead.
3. **Zero Telemetry:** TokForge makes zero outbound analytics, crash-reporting, or update calls, and passes Chromium anti-telemetry flags (`--disable-metrics`, `--disable-breakpad`, `--disable-sync`) by default.
4. **Safe-by-Default Flags:** Every experimental, visual-FX, network-filtering, and global-hotkey feature starts **OFF** until explicitly enabled.

See [SECURITY.md](SECURITY.md) for our threat model, hardening details, and responsible vulnerability disclosure policy.

---

## Troubleshooting

| Symptom | Cause | Fix |
| :--- | :--- | :--- |
| `--check` reports `MISSING_WEBVIEW2` | Edge WebView2 Runtime missing on Windows 10 | Install the [Evergreen Standalone Installer](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) and re-run `--check`. |
| `cargo build` fails on `edition 2024` | Rust toolchain older than `1.85` | Run `rustup update stable` and confirm `rustc --version`. |
| Downloads, A-B clips, or MPV fail | External CLI tool not on `PATH` | Install `yt-dlp`, `ffmpeg`, `mpv`, or `NanaZipC` and restart TokForge. |
| Layout shifts after a TikTok web update | Upstream DOM selector changed | Run `tokforge.exe --doctor`, use `--safe-mode`, or add a CSS hotfix in `selectors_override.toml`. |
| Suspected interference with likes/favorites | `strict` mode or custom `net_rules.toml` | Press `Alt + Shift + B` for instant **Diagnostic Bypass** and check the engagement log in Tab 5. |

---

## Roadmap & Contributing

- **Planned:** Signed MSIX / Winget manifest, optional WebGPU shader backend, richer Plugin SDK v2 UI widgets, and automated selector telemetry-free diff helper.
- Contributions are welcome! Read [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), [CHANGELOG.md](CHANGELOG.md), and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

---

## Star History

<p align="center">
  <a href="https://star-history.com/#DevilNine/tokforge&Date">
    <img src="https://api.star-history.com/svg?repos=DevilNine/tokforge&type=Date" alt="TokForge Star History" width="680" />
  </a>
</p>

---

<p align="center">
  Released under the <a href="LICENSE"><strong>MIT License</strong></a> · Built with Rust + Edge WebView2 for Windows.
</p>
