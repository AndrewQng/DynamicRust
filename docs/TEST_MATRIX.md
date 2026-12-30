# Rustamic — Comprehensive Feature Test Matrix

All automated tests run via `cargo test` (pure Rust, fast, deterministic, zero network/OS side effects). OS/GPU visual verification items are marked **Manual QA**.

| ID | Feature Area | Scenario / Test Case | Type | Automated Test / Location |
| :--- | :--- | :--- | :--- | :--- |
| **G-01** | **Island Shape (Notch)** | Switching to `notch` sets `is_notch_mode() == true` and `capsule_y() == 0.0` | Auto | `ui::tests::notch_mode_auto_anchors_and_mounts_flush_to_top` |
| **G-02** | **Island Shape (Notch)** | Switching to `notch` from `custom` or `taskbar-left` auto-snaps to `top-center` & clears `expand_up` | Auto | `ui::tests::notch_mode_auto_anchors_and_mounts_flush_to_top` |
| **G-03** | **Island Shape (Pill)** | Switching back to `pill` restores floating `capsule_y() == 12.0` | Auto | `ui::tests::notch_mode_auto_anchors_and_mounts_flush_to_top` |
| **G-04** | **Magnetic Snap** | Drag release snaps to `top-center`, `top-left`, `top-right`, `taskbar-left` | Auto | `ui::tests::magnetic_snap_clicks_to_canonical_anchors_and_edges` |
| **G-05** | **Idle Brand Pill** | With all compact widgets off and no media, pill collapses to clean circle | Auto | `ui::tests::auto_hide_edge_skips_idle_rustamic_pill` |
| **E-01** | **Edge-Tuck (Default)** | `AppConfig::default().auto_hide_edge_mode` is `"always"` (Edge-Tuck) | Auto | `ui::tests::edge_tuck_is_default_mode_and_handles_hover_off` |
| **E-02** | **Edge-Tuck** | Idle pill tucks to `4.5px` lip at `y <= 2.5`; top-edge hit-box spans `y = 0..16`, `w >= 140` | Auto | `ui::tests::auto_hide_edge_tucks_and_reveals_on_top_edge_hover` |
| **E-03** | **Edge-Tuck** | Hovering top bezel after reveal stays inside `hover_hit_rect` (no open/close flicker) | Auto | `ui::tests::auto_hide_edge_tucks_and_reveals_on_top_edge_hover` |
| **E-04** | **Edge-Tuck** | When `hover_to_open == false`, hovering top lip reveals Compact Pill so user can click | Auto | `ui::tests::edge_tuck_is_default_mode_and_handles_hover_off` |
| **E-05** | **Edge-Tuck** | Enabling `auto_hide_edge` while bottom-docked auto-snaps to `top-center` | Auto | `ui::tests::edge_tuck_is_default_mode_and_handles_hover_off` |
| **E-06** | **Tab-Strip Dodge** | Visible when cursor away (`y > 58`); tucks + click-through (`w == 0`) when cursor in `y <= 48` | Auto | `ui::tests::tab_strip_auto_hide_keeps_lyrics_visible_and_hides_on_top_strip` |
| **E-07** | **HUD Override** | Volume HUD, System HUD, and Notification Banner override Edge-Tuck temporarily | Auto | `ui::tests::hud_and_notification_override_edge_tuck` |
| **S-01** | **Settings Search** | Vietnamese diacritic-insensitive query `"tai tho"` matches **Island Shape (Notch)** in `StudioTab::Glass` | Auto | `ui::tests::settings_search_matches_multilingual_and_diacritics` |
| **S-02** | **Settings Search** | English query `"notch"` and `"auto-hide"` match respective settings across tabs | Auto | `ui::tests::settings_search_matches_multilingual_and_diacritics` |
| **S-03** | **Settings Search** | Multi-token query `"an mep"` / `"do sang"` matches `auto_hide_edge` / `control_center` | Auto | `ui::tests::settings_search_matches_multilingual_and_diacritics` |
| **S-04** | **Settings Search** | `Ctrl+F` focuses search; typing filters; `Enter` jumps to tab & clears query; `Esc` clears | Auto | `ui::tests::settings_search_keyboard_flow_ctrl_f_enter_esc` |
| **L-01** | **Multilingual (i18n)** | `Lang::from_code` maps `vi`/`vi-VN` to `Vi`, `tr`/`tr-TR` to `Tr`, `en` and legacy `zh`/`zh-CN` to `En` | Auto | `ui::tests::i18n_supports_en_vi_tr_and_drops_chinese` |
| **L-02** | **Config** | `AppConfig` serde round-trip preserves all fields & defaults | Auto | `ui::tests::config_roundtrip_and_defaults` |
| **P-01** | **Expanded Panels** | Switching across `Media`, `Shelf`, `Focus`, `Widgets`, `Perf`, `ControlCenter` updates state cleanly | Auto | `ui::tests::expanded_panels_and_toolbar_toggles_work` |
| **P-02** | **Keep Expanded** | `keep_expanded = true` prevents auto-collapse on mouse leave | Auto | `ui::tests::keep_expanded_and_settings_collapse_behavior` |
| **P-03** | **Ctrl Click-Through** | Toggling `ctrl_click_through` off clears active `ctrl_passthrough` | Auto | `ui::tests::expanded_panels_and_toolbar_toggles_work` |
| **P-04** | **Fullscreen / Ghost / Lock** | Toggles mutate config and emit `SaveConfig` / `SetGhostMode` | Auto | `ui::tests::expanded_panels_and_toolbar_toggles_work` |
| **M-01** | **Media & Queue** | Browser Bridge Up Next queue updates and emits play effect | Auto | `ui::tests::bridge_up_next_queue_displays_and_emits_play_effect` |
| **M-02** | **Lyrics Engine** | LRC parsing, word-level karaoke, candidate scoring, MV shift guards, offset nudge | Auto | `lyrics::tests::*` + `ui::tests::*` |
| **M-03** | **Web Browsing Filter** | Short-form social video filter ignores TikTok/Reels/Shorts | Auto | `media::tests::*` |
| **W-01** | **Calendar & Lunar** | Solar-to-lunar conversion, leap months, Can Chi year, month rollover | Auto | `widgets::tests::*` |
| **W-02** | **Weather** | WMO icon/label mapping (EN & VI), auto-city detection | Auto | `widgets::tests::*` |
| **C-01** | **Control Center** | Brightness slider drag throttle & post-drag hold prevents echo jitter | Auto | `ui::tests::control_center_brightness_hold_suppresses_echo` |
| **T-01** | **Telemetry** | Per-metric toggle filtering (`CPU/RAM/GPU`, `%`/`°C`, prefix, hot-only `>70°C`) | Auto | `telemetry::tests::*` + `ui::tests::telemetry_toggles_and_visibility` |
| **F-01** | **Focus Timer** | Start, pause, reset, minute presets, and countdown completion | Auto | `ui::tests::focus_timer_lifecycle` |
| **F-02** | **File Shelf** | External drag-hover opens Shelf; pin/remove/clear files | Auto | `ui::tests::file_shelf_pin_remove_clear` |
| **N-01** | **Notifications** | Banner display, hover hold, backlog history, dismiss & clear | Auto | `ui::tests::notification_banner_and_history_lifecycle` |
| **I-01** | **0%-CPU Idle** | FPS overlay & static timers do not force continuous GPU animation | Auto | `ui::tests::show_fps_overlay_does_not_force_continuous_idle_animation` |
| **Q-01** | **Visual / GPU** | Notch renders flush with no top gap at 100%/125%/150% DPI | Manual QA | Verify on Windows/Linux/macOS desktop |
| **Q-02** | **Visual / GPU** | Brightness slider drags smoothly on real laptop/DDC monitor | Manual QA | Verify in Control Center panel |
| **Q-03** | **Visual / GPU** | Ghost Mode hides Island in OBS / Discord screen share | Manual QA | Verify with OBS Window/Display Capture |
