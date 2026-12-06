# Changelog

All notable changes to **Rustamic (Dynamic Rust)** are documented in this file.

## [v1.0.9] - 2026-12-06

### Fixed
- **Multi-Monitor Drag & Persistence**: Fixed an issue where dragging the Dynamic Island onto a secondary monitor (left/right/top/bottom, portrait/vertical displays, or mixed-DPI setups) snapped it back to the primary monitor upon release.
  - Replaced primary-only clamping in `finalize_drag_drop` and `position_window` with full virtual-screen multi-monitor resolution (`MonitorFromPoint(..., MONITOR_DEFAULTTONEAREST)` + `GetDpiForMonitor`).
  - Added backwards-compatible virtual physical coordinates (`customScreenX`/`customScreenY` and `monitorAnchorX`/`monitorAnchorY` in `config.json`) supporting negative coordinates for monitors positioned to the left or above the primary display, while safely falling back to a connected monitor if a display is unplugged (`WM_DISPLAYCHANGE`).
  - Prevented mid-drag `WM_DPICHANGED` snap-backs/ping-ponging across mixed-DPI monitor bezels, guarded hover hit-testing while drag is armed, and handled `WM_CAPTURECHANGED` so drag state never sticks.
  - Kept preset dock positions (`Top Center`, `Top Left`, `Top Right`, `Taskbar Left`) on the monitor where the Island currently lives and automatically adapted refresh rate detection (`detect_monitor_refresh_hz_for_window`) when moving between monitors with different Hz.

### Credits
- Huge thanks to **quativated** for discovering and reporting the multi-monitor drag issue! 🙏

<p>
  <img src="docs/credits/quativated-multimonitor.jpg" alt="Credit to quativated for reporting multi-monitor drag issue" width="420" />
</p>

---

## [v1.0.8] - 2026-12-06

### Fixed
- **System Tray Menu Crash (`RefCell` Re-entrancy)**: Fixed an immediate crash/exit that occurred when right-clicking the Rustamic tray icon and then clicking or right-clicking outside the popup menu.
  - Dropped the `APP_CTX` `RefCell` borrow before invoking Win32's blocking `TrackPopupMenu` modal loop (`tray::show_context_menu`).
  - Added `PostMessageW(hwnd, WM_NULL, ...)` per Microsoft KB135788 for clean menu dismissal and an atomic guard preventing nested tray menus.
  - Hardened all `wnd_proc` and `win_event_proc` callbacks with re-entrancy-safe `try_borrow_mut()` (`with_ctx`).

### Docs
- Added Expanded Liquid Glass Now Playing & Compact Idle Pill preview screenshots to `README.md`.

### Credits
- Huge thanks to **mduc_28** for discovering and reporting the system tray context menu crash! 🙏

---

## [v1.0.7] - 2026-12-06

### Fixed
- **In-Game & Elevated Admin Window Hover**: Added a hybrid `GetCursorPos` watchdog (`TIMER_FALLBACK_HIT_ID`) that automatically boosts from 120ms to 16ms (60Hz) whenever `WM_INPUT` is blocked by games (exclusive Raw Input / anti-cheat) or elevated Admin windows (UIPI), plus `HWND_TOPMOST` reinforcement on hover enter.

---

## [v1.0.6] - 2026-12-06

### Added & Improved
- **Album-Art Adaptive Liquid Glass**: 12-hue saturation-weighted dominant color extraction from active song artwork dynamically tints the entire Liquid Glass capsule.
- **Gapless Track Transitions**: Added 2.2s session/empty-title grace period and transparent-corner browser placeholder icon filtering to prevent Chrome icon flashes or "Ready for Music" flickers when switching tracks.
- **Major Performance, RAM & Binary Overhaul**:
  - Event-driven Raw Input, WinRT SMTC/Notification callbacks, Core Audio callbacks, kernel `RegNotifyChangeKeyValue`, `SetWinEventHook`, and `WM_POWERBROADCAST` (**0.00% idle CPU**, **~11–13 MB RAM**).
  - Cached TabStrip UIA (skips web DOM & Electron apps).
  - Zero-alloc GPU brushes, single-pass `ID2D1BitmapBrush`, WIC `<=160px` album art downscaling, and DXGI `Present1` dirty-rect composition.
  - Subsetted embedded `Inter` & `Plus Jakarta Sans` fonts (**~915 KB** standalone `.exe`).
