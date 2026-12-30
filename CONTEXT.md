# Rustamic (DynamicRust)

Rustamic is a native desktop Dynamic Island overlay that surfaces live media, synced lyrics, system HUDs, notifications, quick widgets, and a Control Center at the screen edge while staying unobtrusive during idle work.

## Language

### Island Geometry & Visibility

**Island**:
The single always-on-top morphing overlay capsule rendered on the active monitor.
_Avoid_: Window, bar, dock, widget (for the whole overlay)

**Floating Pill**:
An **Island** shape that hovers slightly below the top screen edge with all four corners rounded.
_Avoid_: Default mode, normal island

**Notch**:
An **Island** shape mounted flush against the top screen bezel with a flat top edge and rounded lower corners.
_Avoid_: Tai thỏ (informal Vietnamese alias — use **Notch** in specs and "Tai thỏ" in Vietnamese UI)

**Compact Pill**:
The resting, unexpanded visual state of the **Island** displaying idle widgets, active media, or live lyrics.
_Avoid_: Mini mode, collapsed bar

**Edge-Tuck**:
A visibility behavior where the idle **Island** collapses into a slim translucent lip at the top screen edge and reveals when hovered.
_Avoid_: Auto-hide (ambiguous when conflated with **Tab-Strip Dodge**)

**Tab-Strip Dodge**:
A visibility behavior where the idle **Island** stays visible normally, but temporarily shrinks and becomes click-through whenever the cursor enters the top browser tab-strip band so it never blocks tab clicks.
_Avoid_: Auto-hide at top edge (causes confusion with **Edge-Tuck**)

**Magnetic Snap**:
The free-drag alignment rule that pulls a dragged **Island** cleanly onto canonical screen anchors (top-center, corners, edges, or taskbar-left) unless overridden by holding Shift.
_Avoid_: Auto-dock

**Ghost Mode**:
A privacy visibility flag that excludes the **Island** from screen recording, screen sharing, and screenshots while keeping it visible on the local monitor.
_Avoid_: Stealth mode, invisible mode

### Media & Lyrics

**Media Session**:
The currently active system or browser playback source supplying track metadata, playback status, timeline position, and artwork.
_Avoid_: Player, audio stream

**Browser Bridge**:
The local companion link from browser media tabs that supplies accurate playback position, live Up Next queues, and direct track control.
_Avoid_: Extension API, web socket

**Lyric Pill**:
A **Compact Pill** mode that displays 1 to 3 live-synced lyric lines (with optional karaoke sweep) while a **Media Session** is playing.
_Avoid_: Subtitle bar, floating lyrics

**Web Browsing Filter**:
A noise-suppression rule that ignores transient short-form video feeds (e.g., TikTok, Reels, Shorts) so they do not hijack the **Media Session**.
_Avoid_: Mute filter, ad blocker

### Expanded Panels & Overlays

**Expanded Panel**:
One of the interactive full-size views inside an opened **Island**: Media, File Shelf, Focus Timer, Calendar & Weather Widgets, Performance, or Control Center.
_Avoid_: Page, tab (reserve tab for **Settings Studio**)

**File Shelf**:
An **Expanded Panel** that temporarily pins dragged local files so the user can drag them back out into any other application.
_Avoid_: Clipboard, dropbox

**Control Center**:
An **Expanded Panel** providing direct hardware controls for screen brightness, Wi-Fi, Bluetooth, Power Saver, and Screen Lock.
_Avoid_: Quick settings, system tray

**System HUD**:
A brief, auto-dismissing capsule alert triggered by hardware or OS state changes (volume, brightness, Caps/NumLock, Bluetooth, or USB devices).
_Avoid_: Toast, popup

**Notification Banner**:
A brief, auto-dismissing capsule alert showing an incoming desktop or social message, archived into the Notification Center backlog.
_Avoid_: Alert, toast

**Privacy Dot**:
A compact colored indicator inside the **Compact Pill** signaling active Camera (green) or Microphone (orange) hardware usage.
_Avoid_: Status LED, recording light

**Telemetry Strip**:
The optional hardware utilization and temperature readout (CPU, RAM, GPU) shown in the **Compact Pill** or Media panel.
_Avoid_: Task manager, stats bar

### Settings & Localization

**Settings Studio**:
The in-capsule configuration view organized into tabs (**Engine**, **Glass**, **Island**) with cross-tab multilingual search.
_Avoid_: Preferences window, config modal

## Relationships

- An **Island** has exactly one shape: either **Floating Pill** or **Notch**
- **Edge-Tuck** and **Tab-Strip Dodge** are mutually exclusive top-edge visibility behaviors of an **Island**
- Switching to **Notch** anchors the **Island** to the top screen edge
- An opened **Island** displays either one **Expanded Panel** or **Settings Studio**
- A **Media Session** feeds zero or one **Lyric Pill** and may be enriched by a **Browser Bridge**
- **System HUD** and **Notification Banner** temporarily override **Edge-Tuck** and **Compact Pill** without forcing an **Expanded Panel** open

## Example dialogue

> **Dev:** "User bật 'Tự ẩn sát mép trên' mà sao đảo vẫn hiện, rê chuột lên mép mới ẩn?"
> **Domain expert:** "Vì mặc định cũ là **Tab-Strip Dodge** (né thanh tab trình duyệt) chứ không phải **Edge-Tuck** (ẩn sẵn ở mép, rê chuột vào mới hiện). Mặc định phải là **Edge-Tuck** và ghi rõ tên hai chế độ."

> **Dev:** "Khi đang ở **Edge-Tuck** mà có tin nhắn Messenger tới thì có hiện không?"
> **Domain expert:** "Có — **Notification Banner** và **System HUD** luôn ưu tiên cao hơn **Edge-Tuck**, tự bung ra hiển thị rồi hết thời gian lại thu về mép."

## Flagged ambiguities

- **"Auto-Hide at Top Edge" (`auto_hide_edge`)** previously conflated **Edge-Tuck** and **Tab-Strip Dodge** under one toggle defaulting to **Tab-Strip Dodge** — **resolved**: default mode is **Edge-Tuck** (`always`), with **Tab-Strip Dodge** (`tab-strip`) explicitly labeled as an alternate sub-mode.
- **"Notch" vs "Tai thỏ"** — **resolved**: canonical English/domain term is **Notch**; Vietnamese UI surfaces **"Tai thỏ"** and Settings Search indexes both `"notch"` and `"tai tho"`.
- **Supported Languages** — **resolved**: Rustamic supports **English (`en`)**, **Vietnamese (`vi`)** and **Turkish (`tr`)**; Chinese (`zh`) is removed and legacy `"zh"` configs fall back cleanly to `"en"`.
