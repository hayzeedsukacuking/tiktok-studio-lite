# TikTok LIVE Studio Lite

![TikTok LIVE Studio Lite](./assets/banner.jpg)

> [!CAUTION]
> Unofficial project provided "as is". Use entirely at your own risk; `hayzeedsukacuking` and contributors are not liable for account restrictions, stream issues, or data loss.

Lightweight Rust desktop client with an OBS layout powered by TikTok's official streaming engine.

## Features

- **One-Click Installer & Updates**: Single `.exe` setup with Start Menu, Desktop shortcut, and in-app engine updates.
- **Direct TikTok Login**: Sign in via QR Code, Official Browser, or Session Import (no Stream Key).
- **OBS Workspace & HD Icons**: Multi-layer canvas, 5-dock layout, Studio Mode, filters, custom hotkeys, and 4x4 SSAA HD icons.
- **Scene Transitions**: 60 FPS preview and native MediaSDK GPU transitions (`Cut`, `Fade`, `Slide`, `Swipe`, `Fade to Color`).
- **Live Feed**: Real-time chat, gifts, follows, likes, joins, host replies, and profile avatars.
- **Auto-Sync & Dynamic Resize**: Low-latency ABR, automatic delay resync, and live game resize sync.
- **Smooth Preview & Gaming**: 30-60 FPS preview, low-latency NVENC, EcoQoS bypass, auto-default Windows audio, local recording, Game tags, and Boost Cards.

## OG vs Lite

| Metric | OG `1.41.2` | Lite `v1.0.0` | Saved |
| --- | ---: | ---: | ---: |
| **RAM** | `1,052.1 MB` | `236.1 MB` | **`-77.6%`** (`4.5x` lighter) |
| **Processes** | `13` (`8` Chromium + `1` GPU) | `6` (`0` Chromium UI/GPU) | **`-53.8%`** |
| **Runtime Size** | `1,732 MB` (`5,557` files) | `591 MB` (`414` files; `6.6 MB` app) | **`-65.9%`** |

![OG vs Lite Benchmark](./assets/benchmark-comparison.png)

*Measured on Windows 11 (i5-13500HX, 16 GB RAM, RTX 4050), 6-sample Private Working Set average.*

## Installation

1. Download **`TikTok-LIVE-Studio-Lite-Setup.exe`** from **Releases**.
2. Run the installer, choose the install folder and shortcuts, and click **Install Now**.
3. Open **TikTok LIVE Studio Lite** from Start Menu or Desktop, sign in, and go LIVE.

*(Requirements: Windows 10/11 64-bit.)*

## Build from Source

Requires Rust (`cargo`) and Node.js 20+:

```powershell
Set-Location tiktok-studio-lite
Push-Location bridge\app; npm ci; Pop-Location
.\scripts\build_setup.ps1
```

## License

**[GPL-3.0-only](./LICENSE)** with preservation of legal notices and author attribution under GPL-3.0 Section 7(b) in **[NOTICE](./NOTICE)**. Copies and derivative works must keep `LICENSE` and `NOTICE` intact (and preserve the credit to `hayzeedsukacuking` and repository URL in any About/Legal screen they display), and comply with GPL-3.0 Sections 4–6. *(A link back to this repository in your project's README is appreciated as a courtesy, though not a license condition.)*

For an inventory of modules that reimplement TikTok LIVE Studio 1.41.2 protocols and behaviors for local interoperability, see **[docs/PROVENANCE.md](./docs/PROVENANCE.md)**.
