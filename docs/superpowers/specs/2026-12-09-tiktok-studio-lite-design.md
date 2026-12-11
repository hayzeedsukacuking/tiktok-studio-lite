# Architecture Specification: TikTok Studio Lite (Option A - Rust Streaming Core + Headless Official Transport)

## 1. Purpose and Background
TikTok LIVE Studio `1.41.2` occupies roughly `1.69 GB` of disk space and heavy RAM/CPU footprint because it spawns 44 Chromium/React renderer entrypoints (`main.dll` `217.56 MB` + `static/` `267.71 MB`), a second UI engine (`lynx.dll` `40.02 MB`), an AR face-filter engine (`effect.dll` `127.13 MB`), local AI inference engines (`ggml-vulkan.dll` and `onnxruntime.dll` `~100.77 MB`), and 13 mini-app plugins.

**TikTok Studio Lite** rebuilds the desktop workflow into a single-window native **Rust** application with an **OBS Studio-style layout**. It strips the Chromium UI, Lynx, AR beauty effects, and local AI runtime while preserving **100% of the official streaming algorithm** (`rtmpq` QUIC transport, `sdk_params`, `ls_rtmp.ABRConfig`, HTTPDNS edge node selection, SpeedTest tiering, `aid: 8311` SEI metadata, and Starship performance/network auto-adaptation) and **direct TikTok account sign-in without a Stream Key**.

> [!IMPORTANT]
> The official installation directory at `C:\Program Files\TikTok LIVE Studio\1.41.2` is treated strictly as **read-only** (`0` bytes written or modified). TikTok Studio Lite stages an isolated `.runtime\` directory and stores session data inside `.userdata\` so the original TikTok LIVE Studio installation stays untouched.

---

## 2. Goals, Non-Goals, and Hard Boundaries

### Goals
- **Sign-In Without a Stream Key**: Authenticate directly with a TikTok account via **Multi-Region QR Code** (`/passport/web/get_qrcode/` + concurrent regional Passport polling across `api16-normal-c-alisg.tiktokv.com`, `api16-normal-useast5.tiktokv.us`, `api16-normal-no1a.tiktokv.eu`, `api.tiktokv.com`, and `www.tiktok.com`), Official Browser Login, or 1-Click Local Session Import, then call `/webcast/room/create/` and `/webcast/room/ping/anchor/` over the official `TTNet` + `MetaSecOV` stack (`ttnetWithMetaSec: true`, `aid: 8311`).
- **100% Official Streaming Algorithm Verified via `rust-anything`**:
  1. Lowest-latency CDN edge selection via HTTPDNS (`SelectNodeRequest`, `ProjectKeys: ["mediasdk"]`).
  2. Primary `rtmpq` (RTMP-over-QUIC / VPaaS `sdk_params` + BBR) push configuration with automatic `rtmp` TCP fallback (`?pri=<timestamp>`) and keyframe SEI injection `{ uid, roomId, aid: 8311, timestamp }`.
  3. Official 3-level SpeedTest bandwidth tiering and dual-stream reservation formulas (`0%`, `5%`, `15%`, `25%`).
  4. `LivePerfAndNetAutoAdaptService` ("Starship") state machine monitoring CPU, 3D GPU, RAM, and render/encode/push stutter-free ratios to adjust `ls_rtmp.ABRConfig` and `ls_videoqualitymanager.ReconfigVideoOutput` live without dropping the broadcast.
- **OBS Studio-Style Desktop Interface (`eframe` / `egui`)**:
  - Interactive live video preview stage with mouse drag, 8 resize handles, magnetic edge/center snapping, rule-of-thirds guides, and source cropping (`ls_base.Transform`).
  - Multi-scene dock (`Scenes`), Z-ordered multi-layer sources dock (`Sources`: Display, Game, Window, Camera, Image), real-time stereo VU Peak Meter `Audio Mixer` (`-60 dBFS .. 0 dBFS`, `0% .. 200%` faders, Lyrax AI Noise Suppression, AGC, Sync Offset, Mono downmix), and `Controls` dock.

### Non-Goals (Intentionally Removed to Eliminate Bloat)
- AR face and beauty effects (`effect.dll` is excluded from staging; `InitEffectPlatform` and `LoadEffectModels` are never called).
- Local AI inference (`AISDK_Client.node`, `ggml-vulkan.dll`, `onnxruntime.dll`, AI highlights, voice bleep, LLM title generator).
- Multi-guest, Co-Host, and PK Battle modules (`live_interaction_sdk_rs_nodejs`, `VolcEngineRTC`).
- Floating Chromium widgets (chat overlay, live goals, polls, gift gallery, Lottie animations, soundboard).

### Hard Boundaries
- Never bypass anti-bot challenges, CAPTCHAs, or server-side live permission checks (`/webcast/room/live_permission/`).
- Never modify any file in `C:\Program Files\TikTok LIVE Studio\1.41.2`.
- Never redistribute proprietary TikTok or ByteDance binaries in the Git repository.
- Every ported streaming algorithm crate must pass `rust-anything diff` and `rust-anything gate`.

---

## 3. Architecture Decision Matrix

| Option | Summary | Trade-off | Decision |
|---|---|---|---|
| **Option A (Selected)** | Native Rust OBS GUI + `rust-anything` verified algorithm crates + Headless Official Bridge (`ttnet` + `MediaSDK_Server.exe`) | Cuts ~80-85% of UI/AI/AR overhead while preserving **100% Stream-Key-free login** (`ttnetWithMetaSec`) and **100% `rtmpq` QUIC + `ABRConfig` transport**. | **Selected** |
| **Option B** | 100% standalone Rust + external `ffmpeg` without local TikTok runtime | Smallest disk footprint, but loses `ttnetWithMetaSec` (cannot create official rooms without a Stream Key) and loses `rtmpq` QUIC push. | Rejected |
| **Option C** | Hybrid Option A + secondary `ffmpeg` encoder backend | Duplicates media pipelines even though Stream-Key-free room creation still requires the local `ttnet` runtime in Option A. | Rejected |

---

## 4. System Architecture (Verified Against Build `1.41.2`)

```mermaid
flowchart LR
    UI["Rust Native OBS Studio GUI (eframe/egui)"] --> Core["Rust Streaming Brain (Verified via rust-anything)"]
    Core -->|"Crate 1: Ingest & SEI"| U1["ingest-selector-rs"]
    Core -->|"Crate 2: SpeedTest Tier"| U2["bandwidth-probe-rs"]
    Core -->|"Crate 3: Starship ABR"| U3["auto-adapt-rs"]
    Core <-->|"Windows Named Pipe JSON-RPC"| Bridge["Headless Official Bridge (bridge.js, 0 BrowserWindows)"]
    Bridge -->|"electron.ttnet + metasecml.dll"| TT["TikTok Webcast & Regional Passport APIs"]
    Bridge -->|"MediaSDK_Client.node (pbCall)"| MSDK["MediaSDK_Server.exe (Scene Graph + GPU Encode + rtmpq QUIC)"]
```

### Component Breakdown

1. **`rust-anything` Verified Streaming Algorithm Crates (`reference-js/rust/`)**
   - **`ingest-selector-rs`**: Builds HTTPDNS `SelectNodeRequest` payloads, selects primary `rtmpq` (`StreamType = 7` + `vpaasConfig` BBR) and fallback `rtmp` (`StreamType = 1` with `?pri=<timestamp>`) URLs, and formats keyframe SEI `{ uid, roomId, aid: 8311, timestamp }`. Passed `rust-anything gate` (`1142/1142` cases, `99%` coverage).
   - **`bandwidth-probe-rs`**: Evaluates 3-tier upload thresholds (`Level 1`, `Level 2`, `Level 3`) and dual-stream bandwidth reservation factors to recommend initial resolution, FPS, and target/floor bitrates. Passed `rust-anything gate` (`144/144` cases, `100%` coverage).
   - **`auto-adapt-rs`**: Implements `LivePerfAndNetAutoAdaptService` thresholds (CPU `0.90`, RAM `0.85`, 3D GPU `0.85`, stutter-free ratio `0.90`) and anchor server clock offset math (`clientTimeDiff`). Passed `rust-anything gate` (`659/659` cases, `100%` coverage).

2. **Headless Official Runtime Bridge (`bridge/stage_runtime.ps1` + `bridge/app/bridge.js`)**
   - Stages minimal core binaries from `C:\Program Files\TikTok LIVE Studio\1.41.2` into `.runtime\` (excluding `static/`, `lynx.dll`, `aisdk/`, `plugins/`, and `libeffect/effect.dll`) and extracts `bridge/proto/mediasdk_proto.json` locally on demand.
   - Communicates with the Rust host over a private Windows Named Pipe (`\\.\pipe\tiktok-studio-lite-<pid>-<seq>`) with zero open TCP/UDP ports and an automatic parent-PID watchdog for zero orphan processes.

3. **Native Rust OBS Studio Host (`crates/studio-app` + `crates/studio-core`)**
   - Renders the live Win32 GDI / PrintWindow / MediaSDK preview canvas, interactive layer bounding boxes, stereo VU meters, multi-region QR login modal, and broadcast telemetry status bar in a single ~15 MB native executable.
