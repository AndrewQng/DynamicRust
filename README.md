# Dynamic Rust

A lightweight, customizable **iPhone Liquid Glass Dynamic Island** for Windows 10 & Windows 11 — powered by **Rust**, **Tauri v2**, and native **Win32 / WinRT** APIs.

## Features

- **Real-Time Liquid Glass Engine**: Uses Win32 `WDA_EXCLUDEFROMCAPTURE` + downscaled desktop backdrop capture (`StretchBlt`) paired with optical edge refraction, specular rim highlights, cursor-tracking light glint, and ambient album-art glow.
- **Zero-Block Click-Through**: Smart cursor hit-testing (`GetCursorPos` + `set_ignore_cursor_events`) keeps transparent space around the capsule 100% click-through.
- **Universal Media Controls (SMTC)**: Native Windows `GlobalSystemMediaTransportControls` integration for Spotify, Chrome, Edge, YouTube, VLC, and more — with album artwork, interactive seekbar scrubbing, equalizer visualizer, and multi-session switching.
- **Master Volume Flyout (WASAPI)**: Scroll anywhere over the capsule or press hardware volume keys to control system volume & mute via Core Audio `IAudioEndpointVolume`.
- **Modular Idle Pill**: Live clock (12h/24h), battery & charging notifications, CPU/RAM telemetry, mini now-playing bar, and live timer countdown badge.
- **Expandable Utility Tabs**:
  - **Media** — Playback controls, seekbar, inline volume
  - **Timer & Stopwatch** — Quick presets (`1m`, `5m`, `15m`, `25m`)
  - **Quick Apps** — 1-click launcher for custom apps, folders, and URLs
  - **Clipboard History** — Auto-tracks copied text & links with instant search & 1-click re-copy
- **Dynamic Rust Studio**: Customize glass presets (`Liquid iOS`, `Crystal`, `Frosted`, `Smoked`), blur, opacity, specular intensity, optical refraction, dock alignment, offsets, scale, enabled modules, and custom quick apps — persisted to `%APPDATA%\DynamicRust\config.json`.

## Tech Stack

- **Backend**: Rust, Tauri v2, `windows` (`windows-rs`), `sysinfo`, `serde`
- **Frontend**: React 18, TypeScript, Vite, Lucide Icons, Custom Liquid Glass CSS/SVG

## Getting Started

### Prerequisites
- Windows 10 / 11
- [Node.js](https://nodejs.org/) (v18+)
- [Rust toolchain](https://rustup.rs/) + MSVC C++ Build Tools

### Development
```bash
npm install
npm run tauri dev
```

### Build Release
```bash
npm run tauri build -- --no-bundle
```
The standalone executable will be generated at `src-tauri/target/release/dynamic-rust.exe` (~3.5 MB).
