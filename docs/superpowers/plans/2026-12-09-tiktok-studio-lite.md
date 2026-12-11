# TikTok Studio Lite Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a single-window native Rust streaming studio (`tiktok-studio-lite`) that removes ~80–85% of TikTok LIVE Studio `1.41.2` UI/AI/AR bloat while preserving 100% of its streaming algorithm (ported and proven with `rust-anything`) and login-without-Stream-Key workflow.

**Architecture:** Three focused subsystems: (1) `reference-js/` reference streaming algorithm units extracted from TikTok LIVE Studio `1.41.2` (`8504.a255e9e0.js` & `56763.fae80c2c.js`) ported to Rust crates in `rust/` and verified with `rust-anything` (`record` -> `diff` -> `gate`); (2) `bridge/` non-destructive staged runtime + `bridge.js` headless stdio JSON-RPC worker driving official `electron.ttnet` (`ttnetWithMetaSec: true`, `aid: 8311`) and `MediaSDK_Client.node` (`MS_API_Initialize`, `pbCall`) with zero persistent `BrowserWindow`s and zero AI/AR/Lynx modules; (3) `crates/studio-app/` native Rust desktop app (`eframe`/`egui`) supervising the bridge and running the verified Rust streaming brain.

**Tech Stack:** Rust 2021 (`stable-x86_64-pc-windows-gnu` + MinGW-W64 `gcc` 16.2.0), `rust-anything` `5.2.0`, `eframe`/`egui` `0.31`, `serde`/`serde_json`, `qrcode`, Node.js `v24`, installed read-only TikTok LIVE Studio `1.41.2` binaries.

**Spec:** `docs/superpowers/specs/2026-12-09-tiktok-studio-lite-design.md`

## Global Constraints

- `C:\Program Files\TikTok LIVE Studio\1.41.2` is strictly read-only; zero files inside it may be modified, overwritten, or deleted.
- Session state uses `<project>\.userdata` isolated from `%APPDATA%\TikTok LIVE Studio`, with read-only cookie import only when the original app is not running.
- Every ported streaming algorithm unit (`ingest_selector`, `bandwidth_probe`, `auto_adapt`) must pass `rust-anything diff` (`N/N`) and `rust-anything gate`.
- Never load or initialize `lynx.dll`, `AISDK_Client.node` (`ggml-vulkan.dll`, `onnxruntime.dll`), `live_interaction_sdk_rs_nodejs`, or `effect.dll` (`InitEffectPlatform` / `LoadEffectModels`).
- Default to Single-Canvas (`16:9` or `9:16`) and `ls_config.EnablePreview(false)` during live broadcast.

## Review Focus

1. `rtmp_push_url` already containing `?pri=<old>` alongside other query params (`rtmp://push.tiktokv.com/live/stream1?token=abc&pri=100`) -> `ingest_selector` replaces `pri` in-place while preserving `token=abc` and splitting `url` vs `key` cleanly (Task 1).
2. Malformed or empty `rtmp_push_url_params` (`""`, `"{bad"`, or missing `quic`/`PushBase`) -> `ingest_selector` safely falls back to `vpaasConfig: "{}"` and omits `rtpTokenMap` without throwing unless original throws, matching recorded JS behavior (Task 1).
3. Extreme upload probe bandwidths (`0`, `-100`, exact tier boundary `2977955.84`, or `25000000` bps) -> `bandwidth_probe` selects exact tier `1`/`2`/`3` and reservation factor `0`..`0.25` without panic or NaN (Task 2).
4. Original `TikTok LIVE Studio.exe` or `MediaSDK_Server.exe` running concurrently -> `runtime_guard` detects active process by executable name and refuses launch/cookie-import with an actionable Indonesian message before touching GPU hooks or SQLite cookie files (Task 4).
5. Bridge process crash or EOF on `stdout` mid-call -> `BridgeClient` fails in-flight requests cleanly within timeout and updates status to disconnected without blocking the `egui` UI thread (Task 4).

---

### Task 1: Port & Gate Unit 1 (`ingest_selector`) with `rust-anything`

**Files:**
- Create: `reference-js/package.json`
- Create: `reference-js/src/ingest_selector.js`
- Create: `reference-js/test/ingest_selector.test.js`
- Create (via `rust-anything bridge`): `rust/ingest-selector-rs/src/port.rs`

**Interfaces:**
- Consumes: Raw room stream fields from TikTok `/webcast/room/create/` (`push_urls`, `rtmp_push_url`, `rtmp_push_url_params`, `sdk_params`, `roomId`, `streamId`, `uid`, `timestampSec`, `bitrateKbps`, `audioBitrateKbps`, `width`, `height`, `netMode`, `cdnIps`).
- Produces (verified in `rust/ingest-selector-rs/src/port.rs` and re-exported for `studio-app`):
  - `buildHttpDnsPayload(hostname: string, localIps: string[]) -> object`
  - `classifyPushEndpoint(rawUrl: string, netMode: number, nowMs: number, cdnIps: string[]) -> PushEndpoint | null`
  - `buildStartStreamConfig(paramsJson: string) -> string` (serialized `StartStream` config with `streamInfo`, `fallbackStreamInfo`, `plainText` SEI `{uid,roomId,aid:8311,timestamp}`, `vpaasConfig`, `strategy: {strategy: 0, minBitrate}`, `flvMetadataOrientation`).

- [ ] **Step 1: Write `reference-js/test/ingest_selector.test.js` covering `rtmpq`, `rtmp` `?pri=` replacement, malformed `rtmp_push_url_params`, SEI `aid: 8311`, and HTTPDNS payload**
- [ ] **Step 2: Run `node --test reference-js/test/ingest_selector.test.js` and verify RED (module missing)**
- [ ] **Step 3: Implement `reference-js/src/ingest_selector.js` faithfully matching TikTok LIVE Studio `1.41.2` (`8504.a255e9e0.js` `oe`, `oi`, `s_`) and verify `node --test` GREEN**
- [ ] **Step 4: Bridge & record with `rust-anything`: `rust-anything bridge reference-js src/ingest_selector.js --end-state scaffold`, `rust-anything record rust/ingest-selector-rs --from-tests -- node --test test/ingest_selector.test.js` + edge-case `--inputs`**
- [ ] **Step 5: Implement pure Rust port in `rust/ingest-selector-rs/src/port.rs` and run `rust-anything build`, `rust-anything diff`, and `rust-anything gate rust/ingest-selector-rs` until 100% PASS**
- [ ] **Step 6: Commit Task 1**

---

### Task 2: Port & Gate Units 2 & 3 (`bandwidth_probe` and `auto_adapt`) with `rust-anything`

**Files:**
- Create: `reference-js/src/bandwidth_probe.js`
- Create: `reference-js/src/auto_adapt.js`
- Create: `reference-js/test/bandwidth_and_adapt.test.js`
- Create (via `rust-anything bridge`): `rust/bandwidth-probe-rs/src/port.rs`
- Create (via `rust-anything bridge`): `rust/auto-adapt-rs/src/port.rs`

**Interfaces:**
- Produces:
  - `bandwidth_probe`:
    - `classifyBandwidthTier(uploadBps: number) -> number` (`1`, `2`, or `3` using `1.41.2` exact thresholds `2977955.84` and `5599395.84` / `0xb00000`)
    - `computeEffectiveBitrateKbps(uploadBps: number, isDual: boolean) -> { level: number, reservationFactor: number, recommendedBitrateKbps: number, minBitrateKbps: number, recommendedHeight: number, recommendedFps: number }`
  - `auto_adapt`:
    - `computeServerTimeDiffMs(reqStartMs: number, respEndMs: number, serverNowMs: number) -> number`
    - `evaluatePerfAndNetHealth(metricsJson: string) -> string` (evaluates `diagnosis_config_v2` limits: CPU `0.90`, RAM `0.85`, GPU 3D `0.85`, render/encode/push non-stutter `0.90`, emitting `"hold"`, `"downgrade"`, or `"upgrade"` with `{ width, height, fps, bitrate, minBitrate, abrStrategy }`).

- [ ] **Step 1: Write `reference-js/test/bandwidth_and_adapt.test.js` covering exact `1.41.2` thresholds, `0`/negative/`>20Mbps` clamp, portrait vs landscape orientation swap, and CPU/GPU/network downgrade & recovery**
- [ ] **Step 2: Run `node --test reference-js/test/bandwidth_and_adapt.test.js` and verify RED**
- [ ] **Step 3: Implement `bandwidth_probe.js` and `auto_adapt.js` matching `8504.a255e9e0.js` and verify `node --test` GREEN**
- [ ] **Step 4: Bridge & record both units with `rust-anything` (`bridge`, `record --from-tests` + `--inputs`)**
- [ ] **Step 5: Implement `rust/bandwidth-probe-rs/src/port.rs` and `rust/auto-adapt-rs/src/port.rs` with unit tests, and run `rust-anything diff` + `rust-anything gate` on both until 100% PASS**
- [ ] **Step 6: Commit Task 2**

---

### Task 3: Extract `MediaSDK` Protobuf Schema & Build Non-Destructive Headless Official Bridge (`bridge/`)

**Files:**
- Create: `scripts/extract_mediasdk_proto.py`
- Create: `bridge/proto/mediasdk_proto.json`
- Create: `bridge/stage_runtime.ps1`
- Create: `bridge/app/package.json`
- Create: `bridge/app/bridge.js`
- Create: `bridge/test/bridge_protocol.test.js`

**Interfaces:**
- Consumes: Read-only installation at `C:\Program Files\TikTok LIVE Studio\1.41.2` (`TikTok LIVE Studio.exe`, `main.dll`, `sscronet.dll`, `metasecml.dll`, `ttnet.json`, `electron/sdk/lib/MediaSDK_Client.node`, `MediaSDK_Server.exe`).
- Produces: Line-delimited JSON-RPC over `stdin`/`stdout`:
  - Request: `{"id": u64, "method": string, "params": object}`
  - Response: `{"id": u64, "ok": bool, "result": any, "error": string | null}`
  - Event: `{"event": string, "data": any}`
  - Methods: `bridge.ping`, `auth.getStatus`, `auth.getQrCode`, `auth.checkQrConnect`, `auth.openBrowserLogin`, `webcast.httpDnsSelect`, `webcast.getLiveInfo`, `webcast.createRoom`, `webcast.pingAnchor`, `webcast.finishRoom`, `mediasdk.init`, `mediasdk.listSources`, `mediasdk.configureScene`, `mediasdk.startBwProbe`, `mediasdk.stopBwProbe`, `mediasdk.startStream`, `mediasdk.stopStream`, `mediasdk.setAbrConfig`, `mediasdk.reconfigVideo`, `mediasdk.getStats`, `bridge.shutdown`.

- [ ] **Step 1: Write `bridge/test/bridge_protocol.test.js` testing JSON-RPC dispatcher, Protobuf schema encoding of `ls_base.Request`, `ls_config.Initialize`, `ls_rtmp.StartStream`, `ls_rtmp.ABRConfig`, and `ls_videoqualitymanager.ReconfigVideoOutput`, plus verification that `effect.dll`/`AISDK`/`lynx` are excluded from staging**
- [ ] **Step 2: Run `node --test bridge/test/bridge_protocol.test.js` and verify RED**
- [ ] **Step 3: Write `scripts/extract_mediasdk_proto.py` and generate `bridge/proto/mediasdk_proto.json` directly from `1.41.2\resources\app\electron\main-bundle.js`**
- [ ] **Step 4: Implement `bridge/stage_runtime.ps1` (hardlinks/junctions only required core runtime files into `<project>\.runtime`, leaving `C:\Program Files\TikTok LIVE Studio\1.41.2` untouched and excluding `aisdk`, `libeffect`, `static`, `locales`, `plugins`, `lynx.dll`) and `bridge/app/bridge.js`**
- [ ] **Step 5: Run `node --test bridge/test/bridge_protocol.test.js` (GREEN) and run a live headless smoke test of staged `TikTok LIVE Studio.exe` responding to `{"id":1,"method":"bridge.ping","params":{}}` over stdio with 0 UI windows**
- [ ] **Step 6: Commit Task 3**

---

### Task 4: Build Native Rust Studio Core & Single-Window GUI (`crates/studio-app`)

**Files:**
- Create: `Cargo.toml` (workspace integrating `crates/studio-core`, `crates/studio-app`, and the gated algorithm logic)
- Create: `crates/studio-core/Cargo.toml`
- Create: `crates/studio-core/src/lib.rs`
- Create: `crates/studio-core/src/runtime_guard.rs`
- Create: `crates/studio-core/src/bridge_client.rs`
- Create: `crates/studio-core/src/session_import.rs`
- Create: `crates/studio-core/src/orchestrator.rs`
- Create: `crates/studio-app/Cargo.toml`
- Create: `crates/studio-app/src/main.rs`

**Interfaces:**
- Consumes: Ported Rust algorithm modules from Tasks 1–2 (`ingest_selector`, `bandwidth_probe`, `auto_adapt`) and `bridge/app/bridge.js` stdio JSON-RPC from Task 3.
- Produces: Native Windows x64 executable `target/release/tiktok-studio-lite.exe` (plus `--self-check` CLI flag for automated headless verification of bridge handshake + MediaSDK enum + algorithm pipeline).

- [ ] **Step 1: Write failing unit & integration tests in `crates/studio-core` covering `runtime_guard` conflict detection, `bridge_client` crash/EOF handling (mock stdio child), `session_import` read-only copy into `.userdata`, and `orchestrator` Go-Live + Auto-Adapt pipeline calling the gated algorithm functions**
- [ ] **Step 2: Run `cargo test -p studio-core` and verify RED**
- [ ] **Step 3: Implement `crates/studio-core` modules and verify `cargo test -p studio-core` GREEN**
- [ ] **Step 4: Implement single-window `eframe`/`egui` native UI in `crates/studio-app/src/main.rs` (Account QR/Import/Browser Login panel, Title & Game/Category & Single-Canvas `16:9`/`9:16` source/audio/encoder selector, SpeedTest button, Go Live/Stop Live controls, and real-time FPS/Bitrate/ABR Gear/CPU/GPU HUD, plus `--self-check` diagnostic mode)**
- [ ] **Step 5: Build release binary (`cargo build --release`), run `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, and execute `target/release/tiktok-studio-lite.exe --self-check` against the staged headless official runtime**
- [ ] **Step 6: Commit Task 4 and verify `C:\Program Files\TikTok LIVE Studio\1.41.2` integrity is untouched**
