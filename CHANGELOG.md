# Changelog

All notable changes to **TokForge** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.2] - 2026-12-23

### Fixed
- JSON and CSV library exports no longer stop at 250 videos. JSON also includes the full Watch Later queue, creator watchlist and collection memberships. Starting two exports in the same second no longer overwrites the first one.
- Importing TikTok's official JSON now commits all changes together. Reimporting the same favorites no longer inflates the count, and existing notes are kept.
- A malformed local configuration is no longer overwritten with defaults. Saving unchanged settings leaves the file alone, and unrelated keys from other versions are retained when editing supported settings. Creating or deleting a preset now warns if the change could not be saved to disk.
- Local themes reload after the final save in an editor's write burst, including a file replacement. Missing built-in theme files fall back to the matching embedded style.
- Cache measurement and cleanup handle non-ASCII paths without panicking and skip directory links and Windows reparse points instead of following them.

## [0.4.1] — 2026-12-15

Maximum safe telemetry hardening release — strips every safe browser/Edge/ad/tracker telemetry vector at the C++ engine layer with **zero JS hooks, zero fingerprint spoofing, and zero risk to authentication, anti-bot, likes, or favorites**.

### Added
- **Passive Network Telemetry Auditor (`--net-audit`):** Headless read-only `ICoreWebView2_2::WebResourceResponseReceived` profiler that audits live hosts and classifies each request against the Sovereign Allowlist, `SAFE`, and `STRICT` tiers without blocking anything.
- **Native Edge WebView2 Profile Privacy (`src/webview_hook.rs`):**
  - Disables Edge general form autofill scraping (`ICoreWebView2Profile6::SetIsGeneralAutofillEnabled(false)`).
  - Dynamically binds Microsoft Edge's native built-in `COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED` when the filter is in `safe` or `strict` mode (and `NONE` when `off` or bypassed) — zero JS hooks, zero bot-detection footprint.
- **Expanded Chromium/Edge Telemetry Kill Flags (`src/config.rs`):** Adds `--disable-crash-reporter`, `--disable-background-networking`, `--disable-domain-reliability`, `--disable-client-side-phishing-detection`, `--no-pings`, and `--disable-features=msEdgeTelemetry,OptimizationHints,MediaRouter,InterestFeedContentSuggestions,PrivacySandboxAdsAPIsOverride,Topics,Fledge,BrowsingTopics,AdInterestGroupAPI` while leaving browser fingerprints and WebRTC completely genuine.
- **Expanded Zero-Risk `SAFE` & `STRICT` Host Filters (`src/net_filter.rs`):**
  - `SAFE` expanded from `9` → **`25` narrow host patterns** covering regional TikTok ad/marketing pixels (`ads-*.tiktok.com`, `analytics-*.tiktok.com`) and third-party ad/attribution trackers (`googletagmanager`, `googleadservices`, `sc-static`, `tr.snapchat.com`, `snap.licdn.com`, `ingest.sentry.io`, `branch.io`, `appsflyer.com`, `adjust.com`), with zero coupling to login or favorites.
  - `STRICT` expanded from `16` → **`35` narrow host patterns**, now also catching live-observed `mon*.tiktokv/byteoversea/tiktok.com/monitor_web/*` endpoints while keeping `mssdk`, `mcs-*`, `passport`, `verify`, `captcha`, and `/api/commit/*` strictly protected by the Sovereign Allowlist.

### Fixed
- Removed redundant `package.homepage` key in `Cargo.toml` for zero Cargo manifest warnings (`cargo clippy --all-targets -- -D warnings` is 100% clean).

## [0.4.0] — 2026-12-15

Initial public open-source release of **TokForge** — a native Rust + Edge WebView2 desktop client for TikTok Web on Windows 10/11 (`tokforge.exe`, 100% MIT-licensed).

### Added
- **Native Rust + Edge WebView2 Core:** Single `5.26 MiB` Windows executable (`opt-level = "s"`, `lto = "thin"`) with embedded 7-size PE icon (`16–256px` `RT_ICON` × 7, `RT_GROUP_ICON`, `RT_VERSION`), taskbar icon, and System Tray.
- **100% Original MIT Visual Engine & GLSL Shader Studio:** 8 original presets (`OLED Obsidian`, `Aurora Cyber`, `Starfield Deep`, `Midnight Cyan`, `Crimson Studio`, `Phosphor Terminal`, `CRT Retro`, `TikTok Native`), 6 original GLSL shaders (`aurora-mesh`, `starfield-oled`, `audio-neon-pulse`, `crt-subtle`, `dither-matrix`, `film-grain`), Pure Video mode (removes ambient pillarbox bars), hot-reloadable CSS themes (`themes/`), and dynamic discovery of user-supplied wallpapers, stickers, and fonts.
- **Windows 11 SMTC Integration (`src/smtc.rs`):** Native `SystemMediaTransportControls` exposing real-time title, author, and playback state to hardware/Bluetooth media keys and the Windows OSD.
- **Native Split View:** Two side-by-side WebView2 panes sharing a single `WebContext` (shared session, zero re-login) with adjustable split ratio (`35%–80%`), automatic PiP suspend/restore, and zero-RAM cleanup when disabled.
- **Player Pro & Web Audio Engine:** Frame-step (`,` / `.`), A-B loop (`[` / `]` / `\`), `0.25x–4.0x` playback speed with pitch preservation, smooth zoom & drag-to-pan (`Ctrl + Scroll` / `0`), real-time video filters (brightness/contrast/saturation), Auto-Advance (OFF by default), 5-band Web Audio EQ + loudness normalizer (OFF by default), audio-reactive shader uniforms (`u_bass`, `u_mid`, `u_high`), and 1-click **MPV** hardware-decoded playback.
- **Offline SQLite Vault v2 (`data/library.db`):** Searchable local history, favorites, collections/folders, per-video notes & tags, anti-loss favorites retry queue, **Watch Later** queue (`Shift + Q`), offline **Creator Watchlist** with last-seen markers, exports (`JSON`, `CSV`, Obsidian `.base`), official `user_data_tiktok.json` import, and `zstd` compressed backups (`NanaZipC`).
- **Creator & Media Suite:** Concurrent Rust batch download worker pool (`yt-dlp`), clean audio extraction (`WAV`/`MP3`), A-B trim to **MP4 / GIF / Animated WebP / Discord `< 10 MB` MP4** (`ffmpeg`) automatically copied to the Windows Clipboard (`CF_HDROP`) for instant `Ctrl+V` pasting, 1:1 PNG frame snapshots (`Alt + Shift + S`), and Markdown note clipping (`Alt + S`).
- **Selective 3-Tier Network Shield (`src/net_filter.rs`):** `off` / `safe` / `strict` modes plus `net_rules.toml`, always subordinate to the non-negotiable **Sovereign Allowlist** (auth, anti-bot, CAPTCHA, and engagement endpoints are never blocked or modified), with zero `"*"` wildcard filters, passive engagement monitoring, and 1-click Diagnostic Bypass (`Alt + Shift + B`).
- **Plugin SDK v2 (`window.TokForge.api` / `window.TikTokRust.api`):** Hot-reloadable CSS/JS plugins with isolated per-plugin JSON storage (`plugins/<id>/state.json`, 256 KB cap), lifecycle events (`onVideoChange`, `onFavoriteResult`), custom shortcuts, Studio cards, and an audited `.zip` installer that blocks OS executables/scripts and path traversal.
- **Window & Hardware Guard:** Multi-monitor snap presets (`Primary`, `Left Column`, `Right Column`, `Cinema`, `Mini Top`), Mini-Player PiP (`Alt + P`), DWM Dark Titlebar/Mica/Acrylic/Frameless modes, optional Global Hotkeys + Boss Key (`Ctrl + Alt + H`), multi-profile isolation (`--profile`), NVMe disk cache quota (`disk_cache_mb`), automatic Game/Render Mode, and optional Perf HUD.
- **Headless CLI Diagnostics & Automation:** `--check`, `--doctor` (DOM selector health + `selectors_override.toml` hotfixes), `--e2e`, `--foryou-audit`, `--capture-docs`, `--test-filter`, `--purge-cache`, `--register-protocol` (`tiktok-rust://`), and `--safe-mode`.

### Performance
- Single-pass profile cache walk with 30-second TTL caching and cached catalog/plugin/monitor snapshots (`< 1 ms` per IPC state push).
- Asset URI caching + mounted shader tracking eliminates disk reads and base64 churn during Studio slider adjustments.
- Zero-idle background architecture: `Condvar`-parked Game Mode thread (`0%` idle CPU), reduced-motion and `document.hidden` throttling, and `100+ FPS` / `0 janks` verified on the For You feed.

### Security & Privacy
- Strict DNS/hostname validation for TikTok URLs, Split View URLs, and deep links (blocks `@` userinfo bypasses and path-spoofed hosts).
- Argument separator (`--`) and canonicalized paths on external `yt-dlp`, `ffmpeg`, `mpv`, and `NanaZipC` invocations (`CREATE_NO_WINDOW`).
- Pre-extraction and post-extraction zip-slip/zip-bomb containment for `.zip` plugin packages, OWASP CSV formula-injection escaping, parameterized SQLite queries, and CSS injection guards in `selectors_override.toml`.
- Zero telemetry, zero outbound crash/update pings, and all experimental/behavioral flags OFF by default.
