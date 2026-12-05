# Dynamic Rust

A lightweight (~3.6 MB), 60fps **iPhone Liquid Glass Dynamic Island** + **macOS Floating Glass Taskbar** for Windows 10 & Windows 11 — powered by **Rust**, **Tauri v2**, and native **Win32 / WinRT** APIs.

## Download (Ready-to-Run `.exe`)

No Rust or Node.js required — download the standalone portable executable from **[GitHub Releases](https://github.com/AndrewQng/DynamicRust/releases/latest)**:

1. Download **`DynamicRust-v0.7.0-windows-x64.exe`** from the latest release.
2. Double-click to run immediately (Windows 10 / 11 x64).
3. Hover the top pill to expand the Dynamic Island; use the bottom macOS Liquid Glass Taskbar for Start/Spotlight, running apps, Control Center, and Calendar.

> **Note:** When running, Dynamic Rust hides the native Windows Taskbar (`SW_HIDE`) for a clean macOS look and **automatically restores it** when you quit the app (or toggle *Win Taskbar* anytime inside Control Center / System Tray).

---

## Features

### Top Liquid Glass Dynamic Island
- **Smooth Water-Droplet Animation**: Hover to auto-expand with liquid spring physics, move cursor away to auto-collapse cleanly.
- **Universal Media Controls (SMTC)**: Works with **YouTube** (Chrome, Edge, Cốc Cốc, Brave, Firefox, Opera, Zen), **Spotify**, **Apple Music**, and **VLC** — with album artwork, live pointer-scrubbing seekbar, animated visualizer, multi-session switcher, and hardware media key fallback.
- **Master Volume Flyout (WASAPI)**: Scroll anywhere over the Island or press hardware volume keys for an instant glass volume bar.
- **100% Capture-Visible**: Displays cleanly in Discord screen share, OBS, and screenshots (`Win+Shift+S`).

### Bottom macOS Liquid Glass Taskbar & Unified Popovers
- **Complete Windows Taskbar Replacement**: Native `SW_HIDE` hiding of the Windows Taskbar with automatic failsafe restore on exit.
- **Crisp 128×128 HD App Icons**: Extracted via Windows `IShellItemImageFactory` with stable fixed icon ordering (icons never shuffle on click) and smooth non-overlapping macOS wave magnification.
- **Unified Liquid Glass Popovers**:
  - **Start & Spotlight Search**: Pre-indexed installed Windows apps with 64×64 HD icons, instant search, and power controls (`Lock`, `Sleep`, `Restart`, `Shut Down`).
  - **Control Center**: Network, Bluetooth, Display, Win Taskbar toggle, Master Volume, Laptop Screen Brightness (WMI), and live Battery / CPU / RAM telemetry.
  - **Calendar & Clock**: Live digital clock with seconds and interactive month calendar.
  - **Glass Context Menu**: Right-click any Dock icon to Focus/Minimize, Pin/Unpin, or Close.
- **Dynamic Rust Studio**: Customize glass presets (`Liquid iOS`, `Crystal`, `Frosted`, `Smoked`), opacity, specular shine, accent color, dock sizing, magnification, and pinned shortcuts (`%APPDATA%\DynamicRust\config.json`).

---

## Build From Source

### Prerequisites
- Windows 10 / 11 (x64)
- [Node.js](https://nodejs.org/) (v18+)
- [Rust toolchain](https://rustup.rs/) + Visual Studio MSVC C++ Build Tools

### Development
```bash
npm install
npm run tauri dev
```

### Build Portable Standalone `.exe`
```bash
npm install
npm run tauri build -- --no-bundle
```
Output: `src-tauri/target/release/dynamic-rust.exe` (~3.6 MB).
