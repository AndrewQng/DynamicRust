# Rustamic (DynamicRust) — Business Logic & Domain Specification

This document defines the functional rules, state transitions, and invariants of Rustamic across Windows, Linux, and macOS. For canonical domain terminology, see [CONTEXT.md](../CONTEXT.md).

---

## 1. Core Invariants

1. **0%-CPU Idle Discipline**: When the Island is not animating (springs settled, no active EQ bars, no karaoke sweep, no marquee scroll, no blinking text caret), the render loop MUST sleep indefinitely on OS events + the nearest deadline timer (`next_deadline_us`). Static countdowns (HUD dismissal, hover delay, auto-collapse) never spin the GPU.
2. **Zero-Bloat Native Stack**: Pure Rust + native OS APIs (`Direct2D`/`DirectComposition`/`DirectWrite`/`WinRT SMTC` on Windows; `GTK4`/`Wayland`/`MPRIS` on Linux; `AppKit`/`CoreAnimation` on macOS). No heavy runtime frameworks or blocking cross-process calls without bounded timeouts.
3. **Click-Through Safety**: Outside the interactive hit-box (`hover_hit_rect`), the overlay window MUST remain click-through (`WS_EX_TRANSPARENT`) so underlying apps are never obstructed.

---

## 2. Island Visibility & Morphing Precedence

At any instant, the Island's target geometry (`target_size`) is determined strictly by the following priority order (highest first):

1. **Fullscreen Auto-Hide**: If `fullscreen_auto_hide` is enabled and a fullscreen game/video owns the active monitor, the Island hides completely until fullscreen exits.
2. **Settings Studio** (`settings_open && expanded`): Fixed-width configuration panel (`470 x 484` scaled) with 3 tabs (`Engine`, `Glass`, `Island`) and a persistent cross-tab search bar.
3. **Expanded Panel** (`expanded`): Displays the active panel (`Media`, `Shelf`, `Focus`, `Widgets`, `Perf`, or `ControlCenter`), or an overlay sub-view (`Audio Picker`, `Notification Center`, `Music Search`).
4. **Volume HUD**: Brief capsule showing current volume % and mute state when system volume changes while collapsed.
5. **System HUD**: Brief capsule showing CapsLock/NumLock, brightness %, or Bluetooth/USB device connect/disconnect alerts.
6. **Notification Banner**: Brief capsule showing an incoming message with quick-jump to the source app and dismiss button. Hovering holds the banner open for reading.
7. **Edge-Tuck / Tab-Strip Dodge** (`is_edge_tucked`): Slim translucent lip (`68 x 4.5` scaled) docked at the top screen edge (`y = 2.0`).
8. **Lyric Pill**: Compact 1–3 line synced lyric display when a real synced lyric track is playing and `show_lyrics` is enabled.
9. **Compact Idle Pill / Brand Circle**: Shows active media mini-player and/or enabled compact widgets (Clock, Telemetry Strip, Battery, Privacy Dots). If all idle widgets are off and no media is shown, collapses to a minimal circular brand pill.

---

## 3. Island Geometry: Floating Pill vs. Notch & Edge-Tuck

### 3.1 Floating Pill vs. Notch
- **Floating Pill** (`island_shape = "pill"`): Positioned with a top margin below the screen bezel (`y = 12.0` DIP), all four corners rounded.
- **Notch** (`island_shape = "notch"`): Mounted flush against `mon.top` (`y = 0.0`), flat top edge seamlessly meeting the screen bezel, rounded bottom corners.
  - **Auto-Anchor Rule**: Switching `island_shape` to `"notch"` while `dock_position` is `"custom"` or `"taskbar-left"` automatically snaps `dock_position` to `"top-center"` and disables `expand_up` so the Notch is guaranteed flush at the top edge.
  - **Discovery**: Placed at the top of the **Glass** tab and searchable under `"notch"`, `"tai tho"`, `"pill"`, `"shape"`.

### 3.2 Edge-Tuck vs. Tab-Strip Dodge
Controlled by `auto_hide_edge` (bool) and `auto_hide_edge_mode`:
- **Edge-Tuck (`"always"`, default)**:
  - Idle Island tucks immediately into a slim `4.5px` translucent lip at `y = 2.0`.
  - `hover_hit_rect()` widens along `y = 0..16` (min width `160px` scaled) so bumping the top monitor edge reliably triggers `on_hover_enter()`.
  - Once revealed, `hover_hit_rect()` bridges `y = 0..cap.y + cap.h` so holding the cursor at the top bezel never oscillates open/closed.
  - If `hover_to_open` is enabled, hovering the lip expands directly after `hover_open_delay_ms`; if `hover_to_open` is disabled, hovering the lip reveals the Compact Pill so the user can click it.
- **Tab-Strip Dodge (`"tab-strip"`)**:
  - Idle Island stays visible normally (keeping lyrics/widgets visible).
  - When cursor enters the top `48px` band (`ENTER_DIP = 48.0`, exit hysteresis `EXIT_DIP = 58.0`) outside the capsule, the Island tucks into the slim lip and sets `hover_hit_rect = 0` (full click-through) so browser tabs are unobstructed.
- **Bottom-Dock Guard**: Enabling `auto_hide_edge` while bottom-docked (`expand_up = true`) automatically re-anchors to `"top-center"`.

### 3.3 Dragging & Magnetic Snap
- Dragging any non-control surface moves the Island freely across multi-monitor, mixed-DPI setups (unless `lock_position` is enabled).
- Releasing near canonical zones (top-center, top-left, top-right, taskbar-left) snaps cleanly when `magnetic_snap` is enabled (hold `Shift` to bypass).

---

## 4. Media, Synced Lyrics & Browser Bridge

1. **Media Sources**: Native OS sessions (WinRT SMTC, MPRIS, macOS NowPlaying) augmented by the local **Browser Bridge** extension for YouTube / YouTube Music / Spotify Web.
2. **Web Browsing Filter**: When enabled, short-form social feeds (TikTok, Facebook Reels, Threads, YouTube Shorts) are ignored so background music or idle state isn't hijacked.
3. **Synced Lyrics**:
   - Supports LRC timestamps and word-level karaoke sweeps.
   - Candidate scoring guards against wrong songs, MVs, and instrumental mismatches.
   - Supports global lyric offset, automatic Bluetooth audio latency offset (`auto_bt_lyrics_offset`), and per-song saved offsets (`song_lyrics_offsets`).
4. **Music Search & Queue**: Built-in search panel with Recent, Playlist (shuffle/loop/reorder), and live Browser Bridge Up Next queue.

---

## 5. Expanded Panels & Hardware Controls

| Panel | Business Rules |
| :--- | :--- |
| **Media** | Album art, track title/artist (with optional marquee & app badge), play/pause/prev/next, seek bar (wavy/slim), volume slider, optional live WASAPI 5-band visualizer, and optional Telemetry Strip. |
| **File Shelf** | External file drag-hover auto-opens Shelf; dropping pins file paths; dragging out initiates native OS file drop; click opens file; clear-all empties shelf. |
| **Focus Timer** | Pomodoro countdown with configurable duration, start/pause/reset, and completion alert. |
| **Widgets** | Monthly calendar with Vietnamese Lunar calendar + Can Chi year, plus live weather (auto IP geolocation when city is empty, °C/°F toggle). |
| **Perf** | Live CPU %, RAM usage, GPU %, and temperature sensors. |
| **Control Center** | Brightness slider (cached backend, 35ms drag throttle, 600ms post-drag hold to prevent echo stutter), Wi-Fi toggle, Bluetooth toggle, Power Saver toggle, and Lock Screen trigger. |

---

## 6. Notifications, Telemetry & Privacy

- **Notification Center**: Stores recent notifications with relative timestamps, app badges, click-to-focus source window, per-item dismiss, and Clear All.
- **Telemetry**: Independent toggles for CPU %, CPU °C, RAM %, GPU %, GPU °C, prefix labels (`C/R/G`), and hot-only temperature filter (`> 70°C`).
- **Privacy Dots**: Green dot when Camera is active; Orange dot when Microphone is active. Toggleable in Settings.
- **Ctrl + Hover Click-Through**: Holding `Ctrl` while hovering dims the Island (`0.42` opacity) and makes it click-through.
- **Ghost Mode**: Sets display affinity (`WDA_EXCLUDEFROMCAPTURE`) so OBS/Discord/screenshots do not capture the Island.

---

## 7. Settings Studio & Multilingual Rules

- **Supported Languages**: English (`en`), Vietnamese (`vi`) and Turkish (`tr`). Legacy `"zh"` configs automatically normalize to `"en"` on load.
- **Tabs**: `Engine` (FPS, RAM mode, animation, VSync, fonts), `Glass` (Island Shape Pill/Notch, glass presets, opacity, specular, shadow, ambient glow, marquee, app badge, accent, visualizer, progress style), and `Island` (position, hover/collapse, scale, lyrics, Spotify auth, web filter, clock, telemetry, Control Center, toolbar buttons, battery, privacy dots, notifications, fullscreen hide, Ctrl pass-through, Edge-Tuck/Tab-Dodge, keep expanded, magnetic snap, system HUDs, weather, ghost mode, startup, reset).
- **Multilingual Settings Search**:
  - Fixed search bar at top of Settings Studio (click or `Ctrl+F` to focus, `Esc` to clear).
  - Full Vietnamese and Turkish diacritic folding (`đ -> d`, `ı/İ -> i`, `ş -> s`, all toned vowels -> ASCII) + case-insensitive multi-token matching across English, Vietnamese and Turkish titles, subtitles, and aliases (e.g. `"centik"` or `"tai tho"` finds **Notch**, `"an mep"` finds **Auto-Hide at Top Edge**).
  - Clicking a result (or pressing `Enter`) switches to the owning tab, scrolls directly to the setting, and clears search.
