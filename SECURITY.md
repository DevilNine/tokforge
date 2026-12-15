# Security Policy

## Supported Versions

| Version | Supported |
| --- | --- |
| `0.4.x` | Yes |
| `< 0.4.0` | No |

## Reporting a Vulnerability

If you discover a security vulnerability in **TokForge** (such as command/argument injection, URL validation bypass, plugin zip-slip, CSS/XSS breakout, or unintended data leakage):

1. **Do not open a public GitHub issue** containing exploit details or proof-of-concept payloads.
2. Report it privately using **GitHub Security Advisories** ("Report a vulnerability" in the repository's **Security** tab at `https://github.com/DevilNine/tokforge/security/advisories/new`).
3. Include:
   - Affected component/file and version
   - Steps to reproduce or minimal proof-of-concept
   - Assessed impact and any suggested remediation

You can expect an initial acknowledgment within 72 hours and a coordinated fix before public disclosure.

## Security Architecture & Invariants

TokForge runs a native Windows host (Rust + Edge WebView2) and enforces defense-in-depth boundaries across every IPC and OS interface:

- **Zero Telemetry & Local-First Privacy:** No crash reporters, analytics, or external update beacons. All profiles, cookies, SQLite vault records (`data/library.db`), and personal settings (`config.toml`) stay strictly local and are excluded by `.gitignore`.
- **Untouched Authentication & Anti-Bot Integrity:** The optional network filter (`src/net_filter.rs`) enforces a **Sovereign Allowlist** protecting TikTok authentication, `passport`, `mssdk`, `sec_sdk`, `captcha`, `verify`, `oauth`, `tiktokcdn`, and `/api/commit/*` endpoints. Custom rules in `net_rules.toml` can never override the Sovereign Allowlist or register global/broad wildcards (`*`, `*.*`, `*.com`).
- **Strict Hostname Validation:** Deep links (`tiktok-rust://`), Split View URLs, media downloads, and JSON imports validate strict `https://` TikTok hostnames (`tiktok.com` / `*.tiktok.com`, plus official TikTok CDNs for media tooling), rejecting userinfo (`@`), backslashes (`\`), control characters, lookalike domains, and path-spoofed URLs (`https://evil.com/tiktok.com/...`).
- **Subprocess Argument Isolation:** External invocations (`yt-dlp.exe`, `mpv.exe`, `ffmpeg.exe`, `NanaZipC.exe`) use explicit `--` option terminators and canonicalized local paths so crafted URLs or filenames starting with `-` or `@` cannot inject CLI flags.
- **Plugin Package Auditing (`src/plugins.rs`):** `.zip` plugin imports are inspected prior to extraction to reject path traversal (`..`), absolute paths, symlinks/reparse points, zip bombs (> 20 MB compressed / > 50 MB uncompressed / > 200 files), and executable/script extensions (`.exe`, `.dll`, `.bat`, `.cmd`, `.ps1`, `.vbs`, `.lnk`, `.hta`, etc.). Installed plugins start **disabled (`enabled = false`)** until explicitly reviewed and enabled by the user, with permissions restricted to `["css", "js", "storage"]`.
- **SQLite Vault, CSV & CSS Safety:**
  - All SQLite queries use parameterized bindings (`rusqlite::params!`).
  - CSV exports neutralize spreadsheet formula injection triggers (`=`, `+`, `-`, `@`, `\t`).
  - Official TikTok JSON imports enforce regular `.json` file checks, size/depth limits, and strict TikTok hostname validation.
  - Custom CSS selector overrides (`selectors_override.toml`) reject case-insensitive `</style>` breakouts, `<script>`, `@import`, `javascript:`, `expression()`, and external `url(http...)` beacons.

## Clean Release Builds (Path Hygiene)

`Cargo.toml` enables `strip = true` in `[profile.release]`. When building public release binaries on Windows, also pass `--remap-path-prefix` so local filesystem paths are not embedded in binary metadata:

```powershell
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=/src --remap-path-prefix=$PWD=/workspace"
cargo build --release
```
