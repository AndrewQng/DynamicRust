<div align="center">

<img src="icons/icon.png" alt="Dynamic Rust Logo" width="88" height="88" />

# Rustamic (Dynamic Rust)

**A ~1.2 MB, 100% Pure Native Rust Liquid Glass Dynamic Island for Windows 10/11, macOS & Linux**  
*Live Synced Lyrics · Real-time GPU Gaussian Blur · Direct2D · DirectWrite · AppKit/CoreAudio · Wayland/X11 · Adaptive 60Hz–360Hz+ · EN / VI / 中文*

<p>
  <a href="https://github.com/AndrewQng/DynamicRust/releases/latest">
    <img src="https://img.shields.io/badge/Release-v1.8.2-38bdf8?style=for-the-badge&logo=github&logoColor=white" alt="Release v1.8.2" />
  </a>
  <a href="https://github.com/AndrewQng/DynamicRust/actions/workflows/ci.yml">
    <img src="https://github.com/AndrewQng/DynamicRust/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI Status" height="28" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-GPL--3.0-ef4444?style=for-the-badge&logo=gnu&logoColor=white" alt="License GPL-3.0" />
  </a>
  <img src="https://img.shields.io/badge/Pure%20Rust-Win%20%7C%20macOS%20%7C%20Linux-f97316?style=for-the-badge&logo=rust&logoColor=white" alt="Pure Rust Cross-Platform" />
  <img src="https://img.shields.io/badge/Binary-~1.2%20MB-34d399?style=for-the-badge" alt="1.2 MB Binary" />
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
  <a href="#-build-from-source">Build From Source</a> ·
  <a href="#-community-credits">Credits</a> ·
  <a href="#-support--donate">Donate</a>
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

**Rustamic (Dynamic Rust) v1.8.2** is engineered in **100% native Rust** across all three desktop operating systems — **Direct3D 11, Direct2D 1, DirectWrite, Windows.UI.Composition (GPU HostBackdrop Gaussian Blur), WIC, WinHTTP, and Win32/WinRT** on **Windows**, a **100% Pure Rust `objc2` AppKit + CoreAudio + Apple Events backend** on **macOS (Universal Apple Silicon & Intel)**, and a **100% Pure Rust Wayland/X11 + direct `swash` + MPRIS2 + PipeWire/PulseAudio backend** (~10 MB idle RAM) on **Linux** — shipping on Windows as a single **~1.3 MB portable `.exe`** (with native Live Synced Lyrics, WASAPI FFT spectrum, Focus Timer, File Drop Shelf, System Monitor, Auto-Hide Top Edge, Magnetic Auto-Snap, subsetted embedded Inter & Plus Jakarta Sans fonts, and EN / VI / 中文 UI), **zero browser runtime**, and silky **240Hz / 360Hz+** damped spring physics.

---

## 📊 Benchmarks

Measured live on Windows 11 (x64, 240Hz display):

| Metric | Legacy WebView2 / Chromium | **Rustamic `v1.8.2` (Native GPU)** | Improvement |
| :--- | :---: | :---: | :---: |
| **Standalone `.exe` Size** | `3.64 MB` *(+ Edge WebView2)* | **`~1.2 MB`** *(incl. 2 fonts + lyrics engine)* | **~3× smaller** |
| **Total Real RAM (Working Set)** | `~58.3 MB` *(Host + WebView2)* | **`~11 – 14 MB`** *(1 process)* | **~76% less RAM** |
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

### 🎶 Native Live Synced Lyrics (Zero Extra Crates)
- **Exact `0ms` Beat-Accurate Sync**: Smoothed monotonic lyric playback clock (`playback_rate`-aware with pause-safe SMTC/MPRIS/macOS anchoring and zero artificial base lag) plus kernel deadline scheduling wake right on each lyric line — eliminating lag and post-pause drift while keeping 0% CPU between lines.
- **Automatic YouTube MV Intro & Skit Alignment**: Uses a zero-dependency pure-Rust SHA-256 `4`-hex k-anonymity SponsorBlock (`music_offtopic`) lookup paired with `<1ms` active browser video-ID extraction (and cross-platform YouTube Music search fallback for background tabs, Linux, and macOS) to automatically shift studio LRC timestamps past non-music Official MV intros and mid-song skits — with double-shift guards and isolated MV vs. Studio cache keys.
- **High-Precision Matching & Multi-Source Fallback**: Powered by a pooled native HTTP client (Win32 **WinHTTP keep-alive** on Windows, system `curl` on macOS/Linux, with `429 Retry-After` & `502..=504` retries) querying **LRCLIB** + **NetEase Cloud Music** fallback (including bilingual CJK & YRC word-level timestamps):
  - Smart YouTube MV & pipe-segment parsing (e.g. `Artist | Title | Official Performance`, leading `Artist - `, remaster/radio-edit cleanup) with strict title-only word overlap (`>= 60%`) and duration checks (`<= 25s`) plus instrumental filtering so unavailable tracks cleanly revert to the compact pill instead of showing wrong lyrics.
  - Automatic speed-edit consensus retiming for `Slowed`, `Slowed + Reverb`, `Sped Up`, `Nightcore`, and `Daycore` tracks, inline missing-newline LRC splitting, enhanced LRC tag cleanup, and `> 5s` instrumental break clearing.
  - Persistent atomic disk cache (`%APPDATA%\DynamicRust\lyrics_cache\` on Windows, `~/.config/DynamicRust/lyrics_cache/` on Linux, `~/Library/Application Support/DynamicRust/lyrics_cache/` on macOS — 14-day found / 3-day negative TTL, 5 MB LRU cap, stale-while-outage fallback) for instant repeat-play lyrics.
- **Flexible Lyric Pill & Expanded Stage**: Collapsed Lyric Pill supports **1 / 2 / 3 visible lines**, **Auto-Fit / Fixed** width, **Left / Center / Right** alignment, optional album-art **Icon**, **Fade / Slide / Wipe / Instant** transitions, **Transition Speed (`0.30x–2.50x`)**, and **Sync Offset (`-5.0s..+5.0s` slider, `-60.0s..+60.0s` direct input)**, plus an expanded **3-line Liquid Glass Live Lyrics stage** inside Now Playing with DP balanced line wrapping and smooth ping-pong marquee.

### 🎵 Liquid Glass Dynamic Island & Media Controls
- **Album-Art Adaptive Liquid Glass & Race-Free Artwork Sync**: Extracts the vibrant dominant color tone from each track's artwork (12-hue saturation-weighted analysis) to dynamically tint the entire Liquid Glass capsule. A dedicated `ThumbnailTracker` eliminates Chromium's two-stage stale cover flashes and supports full-resolution `1280×720` YouTube PNG covers up to `8 MB`.
- **Zodiac Glass (12 Signs & Constellations)**: Optional sign-tinted glass layer across all 4 materials (`Liquid`, `Crystal`, `Frosted`, `Smoked`) with pure-vector zodiac glyphs, Hipparcos/SIMBAD star-chart constellations, matching auto-restoring accent colors, and a 4×3 Liquid Glass picker in Studio.
- **Custom Focus Timer with Auto-Pause & Chime**: Set any focus duration from `1–180 min` via `-5`/`-1`/`+1`/`+5` stepper pills or the scroll wheel; when time is up, playing music is paused automatically and a soft 4.6-second native bell chime plays.
- **Soft 2nd-Order Spring Hover Animation**: Capsule expand/collapse uses a damped harmonic spring with subtle hover anticipation, so hovering into the Island feels soft and organic instead of abrupt.
- **Web Browsing Mode (On by Default)**: Toggle in **Rustamic Studio** (enabled out of the box) that automatically filters out noisy short social/web feed clips (Threads, TikTok, Facebook, Instagram, X/Twitter, Reddit, YouTube Shorts, `< 60s` clips, and unattributed HTML5 web videos) while keeping actively playing browser music, artwork, and synced lyrics uninterrupted.
- **Double-Click to Jump to Playing App / Tab**: Double-click the Island (or click the album art / source badge) to immediately restore and focus the active music app or switch straight to the exact playing browser tab — supporting Chrome, Edge, Cốc Cốc, Brave, Firefox, Opera, Vivaldi, Zen, Arc, Vertical Tabs, and paused Spotify Web tabs.
- **Auto-Hide at Top Edge & Magnetic Auto-Snap**: Optional top-edge tuck mode folds the idle pill into an unobtrusive translucent edge lip (`0.00%` CPU) that reveals instantly on edge hover, HUDs, or notifications; dragging magnetically snaps cleanly to Top-Center, corners, Taskbar-Left, and screen edges (hold `Shift` to bypass).
- **Single-Instance & True Multi-Monitor Support**: Process-wide Windows Named Mutex enforces strictly one Island instance across multi-monitor setups (auto-revealing the running Island on relaunch), with free drag-anywhere across negative virtual coordinates, mixed-DPI persistence, and strict single-monitor bezel clamping.
- **Universal Media Integration (WinRT SMTC)**: Automatically connects to **Spotify**, **YouTube / YouTube Music**, **Apple Music**, and **VLC** — with bounded WinRT async timeouts, GPU-decoded album art (`WIC → ID2D1BitmapBrush`, zero retained raw bytes), interactive drag-to-seek timeline, real OS multi-session switcher (`1/2`), middle-click Play/Pause, and hardware media-key fallback.
- **Instant `0ms` Border-Leave Collapse**: Hover to liquid-morph open; move your cursor outside the Island border and it collapses immediately (while **Settings Studio** stays open until you finish configuring).
- **Audio Output Device Switcher (CoreAudio)**: Switch between **Speakers**, **Headphones**, **Monitors**, and **Bluetooth** headsets in 1 click directly inside the expanded Liquid Glass Island.
- **Dynamic Island Notifications**: iPhone-style popups for **Facebook**, **Instagram**, **Threads**, **Messenger**, **Zalo**, **Discord**, and all Windows Toast notifications — includes cached TabStrip UIA background browser tab detection (zero web DOM traversal, skips Electron apps) and 1-click jump straight to the matching app or tab.
- **Camera & Mic Privacy Dots + Laptop Battery**: Authentic iOS-style green (Camera) and orange (Mic) indicators powered by kernel `RegNotifyChangeKeyValue` + WASAPI capture detection, plus crisp pixel-snapped battery level & charging indicator.
- **Fullscreen Auto-Hide & Ghost Mode**: Automatically hides in `<1ms` during fullscreen games or videos, and optional Ghost Mode (`WDA_EXCLUDEFROMCAPTURE`) hides the Island from OBS, Discord screen share, and screenshots.
- **Control Center & Modular System Telemetry**: Built-in **Control Center** tab with native WinRT Wi-Fi & Bluetooth toggles, Power Saver, Lock Screen, and a smooth 4-tier display brightness slider (`\\.\LCD` → WMI → DDC/CI → reversible GDI gamma fallback), plus optional CPU/RAM/GPU usage & temperature telemetry and per-button top-right toolbar toggles.
- **Calendar / Lunar & Weather Widgets + Music Search & Up Next Queue**: Built-in **Widgets** tab with Calendar/Lunar date and auto-located Weather, plus in-Island Music Search, Playlist, and live YouTube / YouTube Music **Up Next** queue switching.
- **Master Volume Flyout (WASAPI)**: Scroll your mouse wheel over the Island or press keyboard volume keys for an instant floating volume bar with live `%` readout.

### 🎛️ Built-In Rustamic Studio
Click the **⚙** icon inside the expanded Island (or right-click the System Tray icon) to customize everything live — **every numeric setting supports both dragging the slider and typing exact values directly**:

| Tab | Controls |
| :--- | :--- |
| **Engine & Font** | Live Hz / FPS / Real RAM telemetry · **Trim RAM** button · Target Refresh Rate (`Auto` or `30–500Hz`) · Hit-Test Rate (`Auto` or `30–500Hz`) · RAM Mode (`Ultra-Low` / `Balanced` / `Perf`) · Animation Speed · VSync / Reduce Motion / Live FPS Badge · Font Rendering, Family, Scale & Weight |
| **Liquid Glass** | Island Shape (`Pill` / `Notch`) · 4 GPU Glass Materials (`Liquid`, `Crystal`, `Frosted`, `Smoked`) · **Zodiac Glass** (12 Signs & Constellations) · Glass Opacity · Specular Rim & Sheen · Soft Drop Shadow · Ambient Album-Art Glass Glow · 8 Accent Colors |
| **Island Behavior** | Language (`EN` / `VI` / `中文`) · Free Drag-Anywhere, **Magnetic Auto-Snap** & Multi-Monitor Presets (`Taskbar Left` / `Left` / `Top` / `Right`) · **Auto-Hide at Top Edge** · Hover Auto-Open & Delay · Instant `0ms` Collapse · Vector Scale (`85%–125%`) · **Live Synced Lyrics** (Toggle, Lines, Width, Align, Icon, Transition, Speed, Wired/Bluetooth & Per-Song Offset) · **Web Browsing Mode** · Clock · Battery · CPU & RAM Telemetry · Camera/Mic Privacy Dots · Notifications & Duration · Fullscreen Auto-Hide · Ctrl+Hover Click-Through · Ghost Mode · Start with Windows · One-Click Reset |

---

## 🏗️ Architecture

```mermaid
flowchart LR
    subgraph OS["Windows 10 / 11 Kernel & APIs"]
        SMTC["WinRT SMTC & Toasts<br/>Event Callbacks + TabStrip UIA"]
        LYR["Win32 WinHTTP Lyrics<br/>LRCLIB + NetEase + Disk Cache"]
        WASAPI["COM Core Audio<br/>Event-Driven Volume & Devices"]
        SYS["Kernel Events<br/>RegNotify · WinEventHook · Power"]
        RAW["Win32 Raw Input<br/>WM_INPUT (0 Idle Wakeups)"]
    end

    subgraph CORE["Rustamic (Single ~1.2 MB Native Process)"]
        BG["Event-Driven Workers<br/>(0.00ms Idle CPU · 256 KB Stacks)"]
        LOOP["Demand-Driven Win32 Loop<br/>(MsgWaitForMultipleObjectsEx + Raw Input)"]
        UI["Spring Physics, Lyrics & Studio UI<br/>(ui.rs · Cached Text Metrics)"]
        GPU["D3D11 · D2D1 · DirectWrite · WIC<br/>Cached Brushes · BitmapBrush · Present1 DirtyRects"]
    end

    SMTC --> BG
    LYR --> BG
    WASAPI --> BG
    SYS --> BG
    RAW --> LOOP
    BG --> LOOP
    LOOP --> UI
    UI --> GPU
```

---

## 📥 Download

No Node.js, Electron, or WebView2 runtime required — grab the native build for your OS from **[GitHub Releases](https://github.com/AndrewQng/DynamicRust/releases/latest)**:

1. **Windows 10 / 11 (x64)**: Download **`DynamicRust-v1.8.2-windows-x64.exe`** (portable) or **`Rustamic-1.8.2.0-x64.msix`** (MSIX / Microsoft Store package).
2. **macOS 13+ (Universal — Apple Silicon & Intel)**: Download **`Rustamic-v1.8.2-macos-universal.dmg`**, open it, and drag **Rustamic.app** into **Applications**.
   - *Free ad-hoc signed build note*: On first launch, if macOS Gatekeeper warns about an unidentified developer, **Right-click → Open** (or run `xattr -dr com.apple.quarantine /Applications/Rustamic.app`).
3. **Linux (x86_64 — Wayland & X11)**: Download **`Rustamic-v1.8.2-linux-x86_64.tar.gz`**, extract, and run `./rustamic`.
4. Hover the pill to expand Media Controls, double-click to jump straight to the playing app/tab, scroll over the pill to adjust volume, or click **⚙** to open **Rustamic Studio**.

> **Tip:** Click/right-click the **Rustamic** tray / menu bar icon to quickly **Show/Hide Island**, open **Rustamic Studio**, or **Quit**.  
> Settings & cached lyrics are stored locally in `%APPDATA%\DynamicRust\` (Windows), `~/Library/Application Support/DynamicRust/` (macOS), or `~/.config/DynamicRust/` (Linux).

---

## 🛠️ Build From Source

### Prerequisites
- **Windows 10 / 11 (x64)**, **macOS 13+ (Apple Silicon / Intel)**, or **Linux (x86_64 — Wayland / X11)**
- [Rust toolchain](https://rustup.rs/) (stable)

### Test, Lint & Compile Release Binary
```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Output binaries:
```text
Windows: target/release/dynamic-rust.exe  (~1.2 MB portable executable)
macOS:   ./packaging/build-macos-dmg.sh v1.8.2  (Universal arm64 + x86_64 .dmg)
Linux:   target/release/dynamic-rust      (Native Wayland & X11 binary)
```

---

## 🙏 Community Credits

Huge thanks to everyone who reported bugs and suggested features (see full details & screenshots in [CHANGELOG.md](CHANGELOG.md)):

- **@vietthai104** — 12 Zodiac Glass themes, pure-vector glyphs & astronomical constellations (`v1.8.2`, PR #61)
- **@CheemsGalaxy** — modular CPU/RAM/GPU telemetry, Control Center, 4-tier brightness slider & toolbar toggles (`v1.8.0`, PR #59)
- **@thomascng07**, **@tranzduynghia**, **0rion24kk**, **@tungnq2005**, **@ltmnht**, **imzagon** — notification backlog & app focus switching (#46), expanded lyrics font scale & player polish (#36, #45), Calendar/Lunar & Weather widgets (#44), YouTube Up Next queue (#39), File Shelf drag-in/out (#38), and lyrics sync / auto-hide / Settings auto-collapse reports (#40, #42, #43) (`v1.8.0`)
- **@thanhlong2505** — custom Focus Timer duration, auto-pause on completion & completion chime (`v1.7.3`, #31)
- **quangkhaiho** — softer, smoother hover-in spring animation (`v1.7.3`, #32)
- **sicula.mint3**, **nld_1.12** — Spotify Like button suggestion, Apple Music lyric stutter report & Keep Expanded mode (`v1.7.0`, #25, #26)
- **@Imaginalities** — cross-platform `swash` font pipeline, 10 MB Linux RSS & rendering/audio/lyrics optimization overhaul (`v1.6.0`, PR #14)
- **hoangf._.cun**, **adsk043**, **alt.dxdiag**, **odd.ynd** — compact number jitter, Chrome `Alt+Tab` lag, file-drop Shelf bug reports & top-edge auto-hide / magnetic auto-snap suggestions (`v1.6.0`)
- **buh_buh.dark** — Windows 11 Taskbar Z-order occlusion report (`v1.3.0`)
- **inshostline** — 3-monitor duplicate Island report (`v1.2.1`)
- **dinbatrenxega**, **_baothanhbin_**, **norsche.33** — lyrics matching & ~1s sync delay reports (`v1.2.0`)
- **t_hoang487** — double-click to jump straight to the playing tab/app suggestion (`v1.1.0`)
- **quativated** — multi-monitor drag & persistence report (`v1.0.9`)
- **mduc_28** — system tray menu crash report (`v1.0.8`)

---

## 💖 Support & Donate

**Rustamic** is 100% free and open-source. If it makes your desktop feel smoother and you'd like to buy me a coffee to support ongoing development, any contribution is deeply appreciated!

<div align="center">

<img src="docs/donate-vietqr.jpg" alt="Donate via VietQR - MB Bank" width="240" />

**MB Bank** · `0702043724` · **NGUYEN MANH QUYEN**

</div>

### 🙌 Thank You to Our Donors
Huge thanks to everyone who has supported **Rustamic** with a donation — your support keeps this project going! ❤️

- **NGUYEN DUC TRONG**
- **NGUYEN DAC TOAN THANG**
- **NGUYEN NAM KHANH**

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

Made with **Pure Rust** for **Windows**, **macOS**, and **Linux** by **AndrewNg (AndrewQng)** — built for 240Hz+ speed and minimal RAM.

</div>
