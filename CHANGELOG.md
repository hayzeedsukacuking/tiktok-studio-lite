# Changelog

All notable changes to **TikTok LIVE Studio Lite** are documented in this file.

## [1.5.1] - 2026-12-12

### Fixed
- Fixed a critical `v1.5.0` regression in `bridge/app/runtime/browser_source.js` where `shuttingDown` was referenced without being injected via `ctx` from `bridge/app/bridge.js`, causing an uncaught `ReferenceError` on Browser Source `did-finish-load` / `paint`. Hoisted `shuttingDown` and injected `isShuttingDown: () => shuttingDown`.
- Fixed missing `net` module injection in `createLiveImRuntime` (`bridge/app/runtime/live_im.js`) for non-TLS `ws://` WebSocket fallback.
- Increased Chromium Browser Source `--disk-cache-size` (32 MB) and `--media-cache-size` (16 MB) so overlay CDN scripts, fonts, and alert GIFs stay cached across cold starts.

### Tests
- Added an isolated Browser Source runtime lifecycle test covering `dom-ready`, `did-frame-finish-load`, `did-finish-load`, initial white-flash skipping, `paint`, URL redaction, and `shuttingDown` gating without real Electron.
- Added a static wiring test verifying `bridge.js` supplies every `ctx` key required by `runtime/*.js` and `rpc/*.js` with no undeclared bridge-scoped references.

## [1.5.0] - 2026-12-12

### Security
- Hardened Browser Source windows with `sandbox: true`, deny-all `setPermissionRequestHandler` / `setPermissionCheckHandler` on `persist:browser-sources`, and `will-navigate` / `will-redirect` `http`/`https`-only navigation guards.
- Added `redactUrl()` and `redactInlineUrls()` to strip query strings, fragments, and credentials from all Browser Source debug logs (`browser_*_debug.log`), with 1024-char line caps on `console-message` entries and size truncation.
- Enforced fail-closed Windows Authenticode verification (`WinVerifyTrust` embedded + Windows Catalog + publisher allowlist) on **all** staged `.exe`/`.dll` binaries in both core engine updates and Mobile Casting before execution or commit, in addition to in-archive MD5 verification.
- Unified `.userdata` resolution via `studio_core::session_import::resolve_userdata_dir()`, strengthened `auth.logout` to stop `liveIm` and wipe `defaultSession` storage/caches without touching `persist:browser-sources`, and documented the `%LOCALAPPDATA%` migration design in `docs/USERDATA_MIGRATION_PROPOSAL.md`.
- Enabled `clippy::undocumented_unsafe_blocks`, extracted shared Win32 RAII helpers (`win32_util.rs` and GDI guards), and documented invariants on every `unsafe` block across the workspace.
- Closed an authority `?`/`#` parsing edge case in `is_allowed_tiktok_release_url`.

### Reliability & Testing
- Classified every empty `catch {}` / `.catch(() => {})` in `bridge/app/bridge.js` into documented best-effort cleanups or redacted debug logging (`TTL_BRIDGE_DEBUG=1`).
- Removed unused `#[allow(unused_imports)]` attributes in `app/mod.rs` and unused `LiveFeedCardPalette::ornament` dead code in `app/docks`.
- Added Rust unit tests for pure logic in `settings`, `state`, `studio_mode`, `login`, and failure-path tests in `engine_updater`.
- Split `bridge/test/bridge_protocol.test.js` into domain suites: `auth`, `stream`, `scene`, `feed`, `boost`, and `browser`.

### Architecture & Tooling
- Refactored large Rust and JS files into cohesive domain submodules (`app/settings/*`, `app/docks/*`, `app/state/*`, `win_preview/*`, `engine_updater/*`, `bridge/app/protocol/*`, `bridge/app/runtime/*`) while keeping public APIs, staging scripts, and provenance comments intact.
- Unified workspace and bridge versions to `1.5.0` via `[workspace.package]` with `rust-version = "1.88"`, added `rust-toolchain.toml`, `.editorconfig`, `dependabot.yml`, `SECURITY.md`, `CONTRIBUTING.md`, `deny.toml`, parallel CI jobs (including `reference-js/rust/*` fmt/clippy/test, security audits, and `--self-check` smoke test), and automated `.github/workflows/release.yml`.
- Updated `scripts/build_setup.ps1` to run `npm ci --omit=dev` and pack only runtime-required files; removed the unused `scripts/extract_mediasdk_proto.py` script.

## [1.4.0] - 2026-12-11

### Added
- Browser Source offscreen overlay rendering (SociaBuzz, Saweria, custom URLs) with visibility override, Mediashare OOPIF support, monotonic auto-fit borders, and white-flash suppression.
- On-screen Alert Box source (Follow/Gift/Share) with OG and custom alert sounds, custom background images, and Live Feed transparent pop-out window.
- Optional Mobile Casting add-on with atomic staging commit, offline MD5 + Authenticode USB driver verification, and single-run UAC setup.
- Named pipe IPC CSPRNG authentication, runtime version guard (`1.41.2`), and `docs/PROVENANCE.md` license/notice accuracy updates.

## [1.3.0] - 2026-12-11

### Added
- Single-file Windows installer (`TikTok-LIVE-Studio-Lite-Setup.exe`) with Start Menu/Desktop shortcuts, standalone core engine CDN bootstrap, and uninstall option.
