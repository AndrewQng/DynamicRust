# Privacy Policy: Rustamic (Dynamic Rust)

_Last updated: December 6, 2026_

Rustamic ("the app") is a Windows desktop utility that shows a Dynamic Island–style overlay with media playback, volume, clock and system information.

## Data collection
**The app does not collect, store, transmit, sell or share any personal data.**

- No account, sign-in or registration.
- No analytics, telemetry, advertising or crash-reporting SDKs.
- No network connections. The app runs entirely offline on your device.

## Information processed locally
To provide its features, the app reads the following on your device only. None of it ever leaves your computer:

| Information | Purpose |
|---|---|
| Currently playing media (title, artist, album art, playback position) via Windows Media Session (SMTC) | Show the "Now Playing" view and control playback |
| System volume level, mute state, and active audio output device names (CoreAudio) | Volume HUD, volume slider, and 1-click speaker/headphone output switching |
| Windows Toast notifications & unread social browser tab titles (Instagram, Facebook, Threads, Messenger, Zalo) | Show temporary Dynamic Island notification banners (kept in memory only while displayed, never saved or logged) |
| Camera & Microphone active status flags (`CapabilityAccessManager` / WASAPI capture session state) | Show optional green/orange privacy dots (the app **never** accesses camera video or microphone audio) |
| Foreground window bounds (same monitor) | Optional Fullscreen Auto-Hide during fullscreen games & videos |
| CPU / RAM usage, battery status, display refresh rate | Optional telemetry shown inside the Island |
| Visible browser window titles (only when no media session exists) | Fall back to detecting a playing YouTube tab |

This information is held in memory only while the app runs and is discarded when it closes.

## Local settings
Your preferences (theme, size, font, etc.) are saved in a local `config.json` file inside the app's own data folder. You can delete it at any time by uninstalling the app or using **Reset All Settings**.

## Children
The app does not knowingly collect any information from anyone, including children under 13.

## Changes
If this policy changes, the updated version will be published at this same address.

## Contact
Questions: open an issue at https://github.com/AndrewQng/DynamicRust/issues
