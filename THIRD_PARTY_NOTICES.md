# Third-Party Notices

**TokForge** is 100% original open-source software licensed under the **MIT License** (see [`LICENSE`](LICENSE)). All source files (Rust host, JavaScript engine/bridge, CSS themes, original GLSL shaders, starter plugins, and vector/icon brand assets) in this repository are MIT-licensed with zero third-party asset pack dependencies.

This document lists the open-source Rust crate dependencies compiled into TokForge and optional external runtime tools invoked on the user's system.

---

## 1. Rust Crate Dependencies (`Cargo.toml`)

All direct and transitive Rust dependencies were audited via `cargo metadata`. **Zero GPL, LGPL, or AGPL dependencies are included.**

### Direct Dependencies

| Crate | Version | License (SPDX) | Upstream |
| --- | --- | --- | --- |
| `arboard` | `3.7.0` | `MIT OR Apache-2.0` | https://github.com/1Password/arboard |
| `base64` | `0.22.1` | `MIT OR Apache-2.0` | https://github.com/marshallpierce/rust-base64 |
| `global-hotkey` | `0.11.0` | `Apache-2.0 OR MIT` | https://github.com/tauri-apps/global-hotkey |
| `notify` | `9.0.0` | `CC0-1.0` | https://github.com/notify-rs/notify |
| `regex` | `1.13.2` | `MIT OR Apache-2.0` | https://github.com/rust-lang/regex |
| `rusqlite` (+ `libsqlite3-sys` / bundled SQLite) | `0.44.0` | `MIT` (SQLite: Public Domain) | https://github.com/rusqlite/rusqlite |
| `serde` | `1.0.230` | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_json` | `1.0.157` | `MIT OR Apache-2.0` | https://github.com/serde-rs/json |
| `tao` | `0.38.0` | `Apache-2.0` | https://github.com/tauri-apps/tao |
| `toml` | `1.2.3+spec-1.1.0` | `MIT OR Apache-2.0` | https://github.com/toml-rs/toml |
| `tray-icon` | `0.28.0` | `MIT OR Apache-2.0` | https://github.com/tauri-apps/tray-icon |
| `webview2-com` | `0.39.1` | `MIT` | https://github.com/wravery/webview2-rs |
| `windows` | `0.62.2` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-core` | `0.62.2` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `winresource` (build) | `0.1.34` | `MIT` | https://github.com/BenjaminRi/winresource |
| `wry` | `0.58.2` | `Apache-2.0 OR MIT` | https://github.com/tauri-apps/wry |

### Embedded Database Engine

- **SQLite** (compiled via `rusqlite` `bundled` feature) — **Public Domain** (https://www.sqlite.org/copyright.html)

### Notable Transitive Crate Licenses

In addition to `MIT`, `Apache-2.0`, `Zlib`, `ISC`, `BSD-3-Clause`, `Unicode-3.0`, `CC0-1.0`, and `Unlicense` transitive crates, the dependency tree includes:

- **`MPL-2.0` (file-level weak copyleft, unmodified upstream library crates):** `cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext`, `selectors`
- **`BSL-1.0` (Boost Software License 1.0):** `clipboard-win`, `error-code`, `xxhash-rust`

---

## 2. Optional External Runtime Tools (Not Bundled)

TokForge optionally integrates with the following user-installed tools when available on Windows `PATH`. None of these binaries are bundled or redistributed in this repository:

- **Microsoft Edge WebView2 Runtime** — Microsoft Software License Terms (pre-installed on Windows 11; freely redistributable on Windows 10)
- **yt-dlp** — The Unlicense (https://github.com/yt-dlp/yt-dlp)
- **FFmpeg** — LGPL-2.1+ / GPL depending on user-installed build (https://ffmpeg.org/)
- **mpv** — GPL-2.0+ / LGPL-2.1+ (https://mpv.io/)
- **NanaZip (`NanaZipC.exe`)** — MIT License (https://github.com/M2Team/NanaZip)
