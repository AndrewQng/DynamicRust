<div align="center">

<img src="src-tauri/icons/icon.png" alt="Dynamic Rust Logo" width="88" height="88" />

# Rustamic (Dynamic Rust)

**A <1 MB, 100% Pure Native Rust Liquid Glass Dynamic Island for Windows 10 & 11**  
*Real-time GPU Gaussian Blur · Direct2D · DirectWrite · Windows.UI.Composition · Adaptive 60Hz–360Hz+ · EN / VI / 中文*

<p>
  <a href="https://github.com/AndrewQng/DynamicRust/releases/latest">
    <img src="https://img.shields.io/badge/Release-v1.1.0-38bdf8?style=for-the-badge&logo=github&logoColor=white" alt="Release v1.1.0" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-GPL--3.0-ef4444?style=for-the-badge&logo=gnu&logoColor=white" alt="License GPL-3.0" />
  </a>
  <img src="https://img.shields.io/badge/Pure%20Rust-Win32%20%2F%20Direct2D-f97316?style=for-the-badge&logo=rust&logoColor=white" alt="Pure Rust" />
  <img src="https://img.shields.io/badge/Binary-~915%20KB-34d399?style=for-the-badge" alt="915 KB Binary" />
  <img src="https://img.shields.io/badge/RAM-~11%20MB-a78bfa?style=for-the-badge" alt="11 MB RAM" />
  <img src="https://img.shields.io/badge/Idle%20CPU-0.0%25-22c55e?style=for-the-badge" alt="0% Idle CPU" />
  <img src="https://img.shields.io/badge/Refresh-60Hz--360Hz%2B-60a5fa?style=for-the-badge" alt="60Hz-360Hz+" />
</p>

<p>
  <a href="#-preview">Preview</a> ·
  <a href="#-download">Download</a> ·
  <a href="#-benchmarks">Benchmarks</a> ·
  <a href="#-features">Features</a> ·
  <a href="#-architecture">Architecture</a> ·
  <a href="#-build-from-source">Build From Source</a>
</p>

</div>

---

## 🖼️ Preview

<div align="center">

| **Expanded Liquid Glass Now Playing** | **Compact Idle Pill (Album Art · EQ · Clock)** |
| :---: | :---: |
| <img src="docs/screenshots/island-expanded.jpg" alt="Rustamic Expanded Liquid Glass Dynamic Island" width="100%" /> | <img src="docs/screenshots/island-collapsed.jpg" alt="Rustamic Compact Idle Pill" width="100%" /> |

</div>

---

## Why Dynamic Rust?

Most desktop overlays embed **Electron** or **WebView2 (Chromium)**, quietly burning **60–250 MB of RAM** and **10–25% CPU** in the background while stuttering on high-refresh-rate monitors.

**Rustamic (Dynamic Rust) v1.1.0** is engineered in **100% native Rust** directly on top of **Direct3D 11, Direct2D 1, DirectWrite, Windows.UI.Composition (GPU HostBackdrop Gaussian Blur), WIC, and Win32/WinRT** — shipping as a single **~1 MB portable `.exe`** (with subsetted embedded Inter & Plus Jakarta Sans fonts and EN / VI / 中文 UI), **zero browser runtime**, and silky **240Hz / 360Hz+** damped spring physics.

---

## 📊 Benchmarks

Measured live on Windows 11 (x64, 240Hz display):

| Metric | Legacy WebView2 / Chromium | **Rustamic `v1.1.0` (Native GPU)** | Improvement |
| :--- | :---: | :---: | :---: |
| **Standalone `.exe` Size** | `3.64 MB` *(+ Edge WebView2)* | **`~915 KB` (`0.89 MB`)** *(incl. 2 fonts)* | **~4× smaller** |
| **Total Real RAM (Working Set)** | `~58.3 MB` *(Host + WebView2)* | **`~11 – 13 MB`** *(1 process)* | **~78% less RAM** |
| **Active Music / 240Hz CPU** | `24.9%` | **`~0.22% – 0.56%`** | **~44–100× lower CPU** |
| **Idle CPU Usage** | `1–4%` | **`0.00%`** *(0-polling kernel sleep)* | **Zero idle drain** |
| **WebView2 / Browser Processes** | `5–7 processes` | **`0`** | **100% Native** |
| **Cold Startup Time** | `~600 ms` | **`< 20 ms`** | **Instant launch** |

---

## ✨ Features

### ⚡ Event-Driven High-Refresh-Rate Engine (`60Hz – 360Hz+`)
- **Auto Hardware Detection**: Reads your monitor's true refresh rate via `DwmGetCompositionTimingInfo` & `EnumDisplaySettingsW`, CPU cores, and system memory at startup.
- **Frame-Rate-Independent Spring Physics**: Critically-damped exponential transitions (`1 - e^(-k·dt)`) scale seamlessly across 60Hz, 120Hz, 144Hz, 165Hz, 240Hz, and 360Hz displays.
- **Zero-Polling Kernel Architecture**:
  - **Hybrid Raw Input (`WM_INPUT` + `RIDEV_INPUTSINK`) + In-Game Watchdog** hit-testing — **0 idle wakeups** on desktop, instant up to 360Hz tracking near the Island (with automatic rate-limiting for 4000Hz–8000Hz gaming mice), and seamless 60Hz `GetCursorPos` fallback inside games & elevated Admin windows that block `WM_INPUT` via UIPI/exclusive Raw Input.
  - **100% Event-Driven Background Services**: WinRT SMTC callbacks, WinRT `NotificationChanged`, Core Audio `IAudioEndpointVolumeCallback`, kernel `RegNotifyChangeKeyValue` for Camera/Mic privacy dots, `SetWinEventHook` for `<1ms` Fullscreen Auto-Hide, and `WM_POWERBROADCAST` for instant battery/charging updates.
  - **Demand-Driven GPU Loop**: Renders at full monitor Hz during spring morphs, drops to 24Hz/45Hz for the equalizer, skips static deadline frames completely, and blocks in `MsgWaitForMultipleObjectsEx` (**0.00% CPU**) when idle.
- **Zero-Alloc Direct2D / DXGI Pipeline**: Cached `ID2D1LinearGradientBrush` / `ID2D1RadialGradientBrush` (0 COM allocations per frame), single-pass `ID2D1BitmapBrush` rounded artwork (no `PushLayer` offscreen targets), WIC `<=160px` album art downscaling, `IDXGIDevice3::Trim()`, and DXGI `Present1` dirty-rect composition.

### 🔤 Razor-Sharp DirectWrite Typography
- **Zero Pixelation**: Rendered natively by Windows **DirectWrite** with Per-Monitor DPI Awareness V2 (`DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2`) — no blurry CSS bitmap scaling or subpixel mush.
- **Full Font Customization**: Pick built-in subsetted variable fonts (`Inter`, `Plus Jakarta Sans`), `Segoe UI Variable Text`, or type **any installed Windows font**, plus adjustable **Font Scale (`85%–135%`)**, **Font Weight (`400–700`)**, and **Rendering Mode (`Crisp` / `Smooth` / `Native`)**.

### 🎵 Liquid Glass Dynamic Island & Media Controls
- **Album-Art Adaptive Liquid Glass**: Extracts the vibrant dominant color tone from the active track's artwork (12-hue saturation-weighted analysis) and dynamically shifts the entire Liquid Glass capsule — body, top sheen, bottom caustic, fresnel caps, and prismatic specular rim — to match every song.
- **Gapless Track Transitions**: Built-in 2.2s session grace period + automatic transparent-corner browser placeholder icon filtering eliminates Chrome logo flashes and "Ready for Music" flickers when skipping tracks on YouTube.
- **Instant `0ms` Border-Leave Collapse**: Hover to liquid-morph open; move your cursor outside the Island border and it collapses immediately (while **Settings Studio** stays open until you finish configuring).
- **Universal Media Integration (WinRT SMTC)**: Automatically connects to **Spotify**, **YouTube / YouTube Music** (Chrome, Edge, Cốc Cốc, Brave, Firefox, Opera, Zen), **Apple Music**, and **VLC** — with GPU-decoded album art (`WIC → ID2D1BitmapBrush`, zero retained raw bytes), interactive drag-to-seek timeline, multi-session switcher, middle-click Play/Pause, and hardware media-key fallback.
- **Audio Output Device Switcher (CoreAudio)**: Switch between **Speakers**, **Headphones**, **Monitors**, and **Bluetooth** headsets in 1 click directly inside the expanded Liquid Glass Island.
- **Dynamic Island Notifications**: iPhone-style popups for **Facebook**, **Instagram**, **Threads**, **Messenger**, **Zalo**, **Discord**, and all Windows Toast notifications — includes cached TabStrip UIA background browser tab detection (zero web DOM traversal, skips Electron apps) and 1-click jump straight to the matching app or tab.
- **Camera & Mic Privacy Dots + Laptop Battery**: Authentic iOS-style green (Camera) and orange (Mic) indicators powered by kernel `RegNotifyChangeKeyValue` + WASAPI capture detection, plus crisp pixel-snapped battery level & charging indicator.
- **Fullscreen Auto-Hide & Ghost Mode**: Automatically hides in `<1ms` during fullscreen games or videos, and optional Ghost Mode (`WDA_EXCLUDEFROMCAPTURE`) hides the Island from OBS, Discord screen share, and screenshots.
- **Master Volume Flyout (WASAPI)**: Scroll your mouse wheel over the Island or press keyboard volume keys for an instant floating volume bar.

### 🎛️ Built-In Rustamic Studio
Click the **⚙** icon inside the expanded Island (or right-click the System Tray icon) to customize everything live — **every numeric setting supports both dragging the slider and typing exact values directly**:

| Tab | Controls |
| :--- | :--- |
| **Engine & Font** | Live Hz / FPS / Real RAM telemetry · **Trim RAM** button · Target Refresh Rate (`Auto` or `30–500Hz`) · Hit-Test Rate (`Auto` or `30–500Hz`) · RAM Mode (`Ultra-Low` / `Balanced` / `Perf`) · Animation Speed · VSync / Reduce Motion / Live FPS Badge · Font Rendering, Family, Scale & Weight |
| **Liquid Glass** | 4 GPU Glass Presets (`Liquid`, `Crystal`, `Frosted`, `Smoked`) · Glass Opacity · Specular Rim & Sheen · Soft Drop Shadow · Ambient Album-Art Glass Glow · 8 Accent Colors |
| **Island Behavior** | Language (`EN` / `VI` / `中文`) · Free Drag-Anywhere & Presets (`Taskbar Left` / `Left` / `Top` / `Right`) · Hover Auto-Open & Delay · Instant `0ms` Collapse · Vector Scale (`85%–125%`) · Clock · Battery · CPU & RAM Telemetry · Camera/Mic Privacy Dots · Notifications & Duration · Fullscreen Auto-Hide · Ghost Mode · Start with Windows · One-Click Reset |

---

## 🏗️ Architecture

```mermaid
flowchart LR
    subgraph OS["Windows 10 / 11 Kernel & APIs"]
        SMTC["WinRT SMTC & Toasts<br/>Event Callbacks + TabStrip UIA"]
        WASAPI["COM Core Audio<br/>Event-Driven Volume & Devices"]
        SYS["Kernel Events<br/>RegNotify · WinEventHook · Power"]
        RAW["Win32 Raw Input<br/>WM_INPUT (0 Idle Wakeups)"]
    end

    subgraph CORE["Rustamic (Single ~915 KB Native Process)"]
        BG["Event-Driven Workers<br/>(0.00ms Idle CPU · 256 KB Stacks)"]
        LOOP["Demand-Driven Win32 Loop<br/>(MsgWaitForMultipleObjectsEx + Raw Input)"]
        UI["Spring Physics & Studio UI<br/>(ui.rs · Cached Text Metrics)"]
        GPU["D3D11 · D2D1 · DirectWrite · WIC<br/>Cached Brushes · BitmapBrush · Present1 DirtyRects"]
    end

    SMTC --> BG
    WASAPI --> BG
    SYS --> BG
    RAW --> LOOP
    BG --> LOOP
    LOOP --> UI
    UI --> GPU
```

---

## 📥 Download

No installation, no Node.js, and no WebView2 runtime required:

1. Download **`DynamicRust-v1.1.0-windows-x64.exe`** (or **`Rustamic-1.1.0.0-x64.msix`**) from **[GitHub Releases](https://github.com/AndrewQng/DynamicRust/releases/latest)**.
2. Double-click to run immediately on **Windows 10 / 11 (x64)**.
3. Hover the top pill to expand Media Controls, scroll over the pill to adjust volume, or click **⚙** to open **Rustamic Studio**.

> **Tip:** Right-click the **Rustamic** icon in your Windows System Tray to quickly **Show/Hide Island**, open **Rustamic Studio**, **Trim RAM Now**, or **Quit**.  
> Settings are saved automatically at `%APPDATA%\DynamicRust\config.json`.

---

## 🛠️ Build From Source

### Prerequisites
- Windows 10 / 11 (x64)
- [Rust toolchain](https://rustup.rs/) (stable MSVC)

### Compile Standalone Release `.exe`
```powershell
cargo build --release --manifest-path src-tauri/Cargo.toml
```

Output binary:
```text
src-tauri/target/release/dynamic-rust.exe  (~1 MB, includes subsetted embedded Inter & Plus Jakarta Sans fonts)
```

---

## 📜 License & Attribution

Copyright © 2026 **AndrewNg (AndrewQng)**.

**Rustamic (Dynamic Rust)** is licensed under the **[GNU General Public License v3.0 (GPL-3.0-only)](LICENSE)**.

If you fork, clone, modify, extend, or redistribute this project (in source or binary form), you **must**:
1. **Credit the original author**: Preserve the [LICENSE](LICENSE) and [NOTICE](NOTICE) files and visibly attribute **AndrewNg (AndrewQng)** with a link to [github.com/AndrewQng/DynamicRust](https://github.com/AndrewQng/DynamicRust).
2. **State your changes**: Clearly document modifications made to the original source code.
3. **Keep it open under GPLv3**: Release any derivative work under the same **GNU GPL v3.0** license with full corresponding source code publicly available (closed-source re-packaging or re-uploading as a proprietary app is prohibited).
4. **Respect branding**: Do not use the **Rustamic** name or official logos to impersonate the official release on the Microsoft Store or other platforms.

---

<div align="center">

Made with **Rust** & native **Win32 / Direct2D** by **AndrewNg (AndrewQng)** — built for 240Hz+ speed and minimal RAM.

</div>
