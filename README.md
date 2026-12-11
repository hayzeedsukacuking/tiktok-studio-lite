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
- **Live Feed & Alert Box**: Real-time chat, gifts, follows, shares, likes, joins, host replies, profile avatars, pop-out window, on-screen Alert Box source, and OG/custom alert sounds.
- **Browser Source**: Offscreen transparent web overlay source for SociaBuzz, Saweria, StreamElements, and custom URLs.
- **Auto-Sync & Dynamic Resize**: Low-latency ABR, automatic delay resync, and live game resize sync.
- **Smooth Preview & Gaming**: 30-60 FPS preview, low-latency NVENC, EcoQoS bypass, auto-default Windows audio, local recording, Game tags, and Boost Cards.

## OG vs Lite

![TikTok LIVE Studio vs Studio Lite Benchmark](./assets/benchmark-comparison.png)

*Measured: official TikTok LIVE Studio 1.41.2 vs Studio Lite 1.0.0 (see image footnote for hardware)*

## Mobile Casting (Optional)

iOS and Android screen casting (wireless AirPlay/Android Wireless and wired USB) is an optional add-on in **Settings → Stream**. Enabling it downloads an additional ~6.5 MB pack from TikTok's official CDN (MD5-verified). For wired USB casting, the **Install USB Driver (1x)** button verifies the bundled driver installer's MD5 and Authenticode signature before installing the USB driver once with Windows administrator permission (UAC), so subsequent launches do not prompt for admin.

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
