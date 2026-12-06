<div align="center">

<img src="src-tauri/icons/icon.png" alt="Dynamic Rust Logo" width="88" height="88" />

# Rustamic (Dynamic Rust)

**A <1 MB, 100% Pure Native Rust Liquid Glass Dynamic Island for Windows 10 & 11**  
*Real-time GPU Gaussian Blur · Direct2D · DirectWrite · Windows.UI.Composition · Adaptive 60Hz–360Hz+ · EN / VI / 中文*

<p>
  <a href="https://github.com/AndrewQng/DynamicRust/releases/latest">
    <img src="https://img.shields.io/badge/Release-v1.0.6-38bdf8?style=for-the-badge&logo=github&logoColor=white" alt="Release v1.0.6" />
  </a>
  <img src="https://img.shields.io/badge/Pure%20Rust-Win32%20%2F%20Direct2D-f97316?style=for-the-badge&logo=rust&logoColor=white" alt="Pure Rust" />
  <img src="https://img.shields.io/badge/Binary-~915%20KB-34d399?style=for-the-badge" alt="915 KB Binary" />
  <img src="https://img.shields.io/badge/RAM-~11%20MB-a78bfa?style=for-the-badge" alt="11 MB RAM" />
  <img src="https://img.shields.io/badge/Idle%20CPU-0.0%25-22c55e?style=for-the-badge" alt="0% Idle CPU" />
  <img src="https://img.shields.io/badge/Refresh-60Hz--360Hz%2B-60a5fa?style=for-the-badge" alt="60Hz-360Hz+" />
</p>

<p>
  <a href="#-download">Download</a> ·
  <a href="#-benchmarks">Benchmarks</a> ·
  <a href="#-features">Features</a> ·
  <a href="#-architecture">Architecture</a> ·
  <a href="#-build-from-source">Build From Source</a>
</p>

</div>

---

## Why Dynamic Rust?

Most desktop overlays embed **Electron** or **WebView2 (Chromium)**, quietly burning **60–250 MB of RAM** and **10–25% CPU** in the background while stuttering on high-refresh-rate monitors.

**Rustamic (Dynamic Rust) v1.0.6** is engineered in **100% native Rust** directly on top of **Direct3D 11, Direct2D 1, DirectWrite, Windows.UI.Composition (GPU HostBackdrop Gaussian Blur), WIC, and Win32/WinRT** — shipping as a single **~915 KB portable `.exe`** (with subsetted embedded Inter & Plus Jakarta Sans fonts and EN / VI / 中文 UI), **zero browser runtime**, and silky **240Hz / 360Hz+** damped spring physics.

---

## 📊 Benchmarks

Measured live on Windows 11 (x64, 240Hz display):

| Metric | Legacy WebView2 / Chromium | **Dynamic Rust `v1.0.0` (Native GPU)** | Improvement |
| :--- | :---: | :---: | :---: |
| **Standalone `.exe` Size** | `3.64 MB` *(+ Edge WebView2)* | **`430 KB` (`0.42 MB`)** | **8.5× smaller** |
| **Total Real RAM (Working Set)** | `~58.3 MB` *(Host + WebView2)* | **`12 – 14 MB`** *(1 process)* | **~76% less RAM** |
| **Active 240Hz CPU Usage** | `24.9%` | **`~0.56%`** | **~44× lower CPU** |
| **Idle CPU Usage** | `1–4%` | **`0.00%`** *(kernel sleep)* | **Zero idle drain** |
| **WebView2 / Browser Processes** | `5–7 processes` | **`0`** | **100% Native** |
| **Cold Startup Time** | `~600 ms` | **`< 20 ms`** | **Instant launch** |

---

## ✨ Features

### ⚡ Adaptive High-Refresh-Rate Engine (`60Hz – 360Hz+`)
- **Auto Hardware Detection**: Reads your monitor's true refresh rate via `DwmGetCompositionTimingInfo` & `EnumDisplaySettingsW`, CPU cores, and system memory at startup.
- **Frame-Rate-Independent Spring Physics**: Critically-damped exponential transitions (`1 - e^(-k·dt)`) scale seamlessly across 60Hz, 120Hz, 144Hz, 165Hz, 240Hz, and 360Hz displays.
- **Demand-Driven Event Loop**: Renders at full monitor Hz during animations, drops to 30Hz/60Hz for the compact media visualizer, and sleeps inside `MsgWaitForMultipleObjectsEx` (**0.0% CPU**) when static.
- **Sub-Millisecond Adaptive Hit-Testing**: Powered by Win32 `CreateWaitableTimerExW(HIGH_RESOLUTION)` — tracks at up to **240Hz–360Hz** near the Island while stepping down to ~18Hz when your cursor is mid-screen (gaming-friendly).

### 🔤 Razor-Sharp DirectWrite Typography
- **Zero Pixelation**: Rendered natively by Windows **DirectWrite** with Per-Monitor DPI Awareness V2 (`DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2`) — no blurry CSS bitmap scaling or subpixel mush.
- **Full Font Customization**: Pick presets (`Segoe UI Variable Text`, `Inter`, `SF Pro Display`, `Consolas`) or type **any installed Windows font**, plus adjustable **Font Scale (`85%–135%`)**, **Font Weight (`400–700`)**, and **Rendering Mode (`Crisp` / `Smooth` / `Native`)**.

### 🎵 Liquid Glass Dynamic Island & Media Controls
- **Instant `0ms` Border-Leave Collapse**: Hover to liquid-morph open; move your cursor outside the Island border and it collapses immediately (while **Settings Studio** stays open until you finish configuring).
- **Universal Media Integration (WinRT SMTC)**: Automatically connects to **Spotify**, **YouTube / YouTube Music** (Chrome, Edge, Cốc Cốc, Brave, Firefox, Opera, Zen), **Apple Music**, and **VLC** — with GPU-decoded album art (`WIC → ID2D1Bitmap`, zero base64 overhead), ambient artwork tint, interactive drag-to-seek timeline, multi-session switcher, middle-click Play/Pause, and hardware media-key fallback.
- **Audio Output Device Switcher (CoreAudio)**: Switch between **Speakers**, **Headphones**, **Monitors**, and **Bluetooth** headsets in 1 click directly inside the expanded Liquid Glass Island.
- **Dynamic Island Notifications**: iPhone-style popups for **Facebook**, **Instagram**, **Threads**, **Messenger**, **Zalo**, **Discord**, and all Windows Toast notifications — click to jump straight to the app or browser tab, with customizable auto-dismiss delay (`2s–15s`).
- **Camera & Mic Privacy Dots + Laptop Battery**: Authentic iOS-style green (Camera) and orange (Mic) indicators powered by ConsentStore + live WASAPI capture session detection, plus crisp pixel-snapped battery level & charging indicator.
- **Fullscreen Auto-Hide & Ghost Mode**: Automatically hides during fullscreen games or videos, and optional Ghost Mode (`WDA_EXCLUDEFROMCAPTURE`) hides the Island from OBS, Discord screen share, and screenshots.
- **Master Volume Flyout (WASAPI)**: Scroll your mouse wheel over the Island or press keyboard volume keys for an instant floating volume bar.

### 🎛️ Built-In Dynamic Rust Studio
Click the **⚙** icon inside the expanded Island (or right-click the System Tray icon) to customize everything live — **every numeric setting supports both dragging the slider and typing exact values directly**:

| Tab | Controls |
| :--- | :--- |
| **Engine & Font** | Live Hz / FPS / Real RAM telemetry · **Trim RAM** button · Target Refresh Rate (`Auto` or `30–500Hz`) · Hit-Test Rate (`Auto` or `30–500Hz`) · RAM Mode (`Ultra-Low` / `Balanced` / `Perf`) · Animation Speed · VSync / Reduce Motion / Live FPS Badge · Font Rendering, Family, Scale & Weight |
| **Liquid Glass** | 4 GPU Glass Presets (`Liquid iOS`, `Crystal`, `Frosted`, `Smoked`) · Glass Opacity · Specular Rim & Sheen · Ambient Album Glow · 8 Accent Colors |
| **Island Behavior** | Top Alignment (`Left` / `Center` / `Right`) · Hover Auto-Open & Delay · Instant `0ms` Collapse Toggle · Pixel-Exact `X / Y` Offsets · Vector Scale (`85%–125%`) · 24h/12h Clock · Zero-Alloc CPU & RAM Pill Telemetry · One-Click Reset |

---

## 🏗️ Architecture

```mermaid
flowchart LR
    subgraph OS["Windows 10 / 11 Kernel & APIs"]
        SMTC["WinRT SMTC<br/>Media & Artwork"]
        WASAPI["COM WASAPI<br/>Master Audio"]
        SYS["Win32 Syscalls<br/>GetSystemTimes / Memory"]
        DWM["DWM / GDI<br/>Monitor Hz & HighResTimer"]
    end

    subgraph CORE["Dynamic Rust (Single 430 KB Native Process)"]
        BG["Zero-Alloc Background Workers<br/>(PostMessageW on delta only)"]
        HIT["Adaptive 240Hz+ Hit-Tester<br/>(WS_EX_TRANSPARENT toggle)"]
        LOOP["Demand-Driven Win32 Loop<br/>(0% Idle CPU · MsgWaitForMultipleObjectsEx)"]
        UI["Spring Physics & Studio UI<br/>(ui.rs)"]
        GPU["Direct3D 11 · Direct2D 1 · DirectWrite · WIC<br/>DirectComposition SwapChain"]
    end

    SMTC --> BG
    WASAPI --> BG
    SYS --> BG
    DWM --> HIT
    DWM --> LOOP
    BG --> LOOP
    HIT --> LOOP
    LOOP --> UI
    UI --> GPU
```

---

## 📥 Download

No installation, no Node.js, and no WebView2 runtime required:

1. Download **`DynamicRust-v1.0.6-windows-x64.exe`** (or **`Rustamic-1.0.6.0-x64.msix`**) from **[GitHub Releases](https://github.com/AndrewQng/DynamicRust/releases/latest)**.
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
src-tauri/target/release/dynamic-rust.exe  (~1.6 MB, includes embedded Inter & Plus Jakarta Sans fonts)
```

---

<div align="center">

Made with **Rust** & native **Win32 / Direct2D** — built for 240Hz+ speed and minimal RAM.

</div>
