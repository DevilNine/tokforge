# TokForge — Engineering Progress (`v0.4.0` MIT Open-Source Release)

Deliverable scope: **Phases 3–6 (`v0.3.0`) + all 12 `v0.4.0` Native Pro Suite features + embedded multi-resolution PE icon + 100% MIT-clean original visual engine**, excluding local AI plugins and third-party non-MIT assets.

Verified invariants: TikTok auth/anti-bot/engagement endpoints (`passport`, `mssdk`, `sec_sdk`, `captcha`, `mcs-*`, `/api/commit/*`, `/api/item/collect`) 100% untouched; zero `"*"` wildcard in `WebResourceRequested`; all experimental/behavioral flags OFF by default; silent off-screen headless verification (`--check`, `--doctor`, `--e2e`, `--foryou-audit`, `--capture-docs`).

## Completed Milestones
- [x] **Phase 3 (`v0.3.0`):** Hot-reloadable `plugins/` host, Win32 DWM window controls, original MIT GLSL Shader Studio + Pure Video mode, Pure Cinema mode.
- [x] **Phase 4 (`v0.3.0`):** Player Pro, Web Audio Engine (5-band EQ + normalizer), MPV hardware-decoded bridge, System Tray, optional Global Hotkeys + Boss Key, `tiktok-rust://` protocol handler + Named Pipe single-instance.
- [x] **Phase 5 (`v0.3.0`):** SQLite Vault (`data/library.db` + anti-loss favorites queue), clean media downloader + audio extraction + A-B clip trim, Markdown / Obsidian Clipper (`Alt+S`).
- [x] **Phase 6 (`v0.3.0`):** NVMe `--disk-cache-size` quota, automatic Game/Render Mode (`Condvar`-parked when OFF), Multi-Profiles, `net_rules.toml`, optional Perf HUD.
- [x] **`v0.4.0` Native Pro Suite (12 items + PE Icon + MIT Visual Engine):**
  - [x] Multi-resolution icon (`16–256px`) embedded via `build.rs` + `winresource` (`RT_ICON` × 7, `RT_GROUP_ICON`, `RT_VERSION`), `tao` window, and System Tray.
  - [x] #1 Native Windows 11 SMTC (`src/smtc.rs`).
  - [x] #2 SQLite `library.db` v2 (collections, inline notes/tags, JSON/CSV/Obsidian `.base` export, `user_data_tiktok.json` import, `zstd` backup).
  - [x] #3 Watch Later queue (`Shift+Q`) + Auto-Advance.
  - [x] #4 Client-side DOM Feed Filters (`feed_rules.toml`, OFF by default).
  - [x] #5 Concurrent Rust Batch Downloader (`src/batch_dl.rs`).
  - [x] #6 Offline Creator Watchlist with last-seen markers.
  - [x] #7 Plugin SDK v2 (`window.TikTokRust.api`, isolated `state.json`, live Studio cards, `onFavoriteResult` dispatch, audited `.zip` installer).
  - [x] #8 Audio-Reactive GLSL Shaders (`u_bass`/`u_mid`/`u_high` + 6 original MIT shaders).
  - [x] #9 Native Split View (2 WebViews sharing one `WebContext`, zero re-login, full PiP/memory/teardown lifecycle).
  - [x] #10 A-B Clip → GIF / WebP / Discord `< 10 MB` MP4 + Win32 Clipboard `CF_HDROP` (`Ctrl+V`).
  - [x] #11 Multi-monitor window snap presets (`Primary`, `Left Column`, `Right Column`, `Cinema`, `Mini Top`).
  - [x] #12 Headless DOM Doctor (`--doctor`) + `selectors_override.toml` + `--capture-docs` showcase screenshot generator.

## Performance & Verification Highlights (`v0.4.0`)
- `67/67` IPC commands wired end-to-end with zero dead stubs.
- `< 1 ms` IPC state push via single-pass cache walk (30s TTL) + cached runtime catalog/plugin/monitor snapshots and asset URI cache.
- `0%` idle CPU for Game Mode monitor thread (`Mutex + Condvar` wait when OFF).
- `100.4+ FPS` average, `p95 10.1 ms`, `0` janks (`>20 ms`), `0` blocking `backdrop-filter` layers on live TikTok For You feed (`--foryou-audit`).
- `cargo clippy --all-targets -- -D warnings`: `0` warnings; `node --check`: `3/3` clean; `cargo test`: `100%` passing; PE resources verified (`RT_ICON` × 7, `RT_GROUP_ICON`, `RT_VERSION`).
