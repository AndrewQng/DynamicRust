mod audio;
mod backdrop;
mod clipboard;
mod config;
mod hit_test;
mod launcher;
mod media;
mod system;

use audio::VolumeState;
use clipboard::{ClipboardItem, ClipboardState};
use config::{AppConfig, ConfigState};
use hit_test::{HitRect, HitTestState};
use media::{MediaCommand, MediaController, MediaInfo};
use std::sync::Mutex;
use sysinfo::System;
use system::SystemStats;
use tauri::ipc::Response;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State};

#[tauri::command]
fn get_config(state: State<ConfigState>) -> AppConfig {
    state.0.lock().map(|g| g.clone()).unwrap_or_default()
}

#[tauri::command]
fn save_config(
    app: AppHandle,
    state: State<ConfigState>,
    new_config: AppConfig,
) -> Result<AppConfig, String> {
    config::save_config(&new_config)?;
    if let Ok(mut guard) = state.0.lock() {
        *guard = new_config.clone();
    }
    if let Some(window) = app.get_webview_window("island") {
        backdrop::position_island_window(&window, &new_config);
    }
    Ok(new_config)
}

#[tauri::command]
fn reset_config(app: AppHandle, state: State<ConfigState>) -> Result<AppConfig, String> {
    let default_cfg = AppConfig::default();
    config::save_config(&default_cfg)?;
    if let Ok(mut guard) = state.0.lock() {
        *guard = default_cfg.clone();
    }
    if let Some(window) = app.get_webview_window("island") {
        backdrop::position_island_window(&window, &default_cfg);
    }
    Ok(default_cfg)
}

#[tauri::command]
fn get_media(state: State<MediaController>) -> MediaInfo {
    state.latest.lock().map(|g| g.clone()).unwrap_or_default()
}

#[tauri::command]
fn media_action(state: State<MediaController>, action: String, value: Option<f64>) {
    let cmd = match action.as_str() {
        "toggle" => Some(MediaCommand::TogglePlay),
        "next" => Some(MediaCommand::Next),
        "prev" => Some(MediaCommand::Previous),
        "seek" => value.map(MediaCommand::Seek),
        "switch" => Some(MediaCommand::SwitchSession(value.unwrap_or(1.0) as i32)),
        _ => None,
    };
    if let Some(c) = cmd {
        let _ = state.tx.send(c);
    }
}

#[tauri::command]
fn get_volume() -> Result<VolumeState, String> {
    audio::get_volume()
}

#[tauri::command]
fn set_volume(level: u32) -> Result<VolumeState, String> {
    audio::set_volume(level)
}

#[tauri::command]
fn adjust_volume(delta: i32) -> Result<VolumeState, String> {
    audio::adjust_volume(delta)
}

#[tauri::command]
fn toggle_mute() -> Result<VolumeState, String> {
    audio::toggle_mute()
}

#[tauri::command]
fn get_system_stats() -> SystemStats {
    let mut sys = System::new();
    system::snapshot_stats(&mut sys)
}

#[tauri::command]
fn get_clipboard_history(state: State<ClipboardState>) -> Vec<ClipboardItem> {
    state.items.lock().map(|g| g.clone()).unwrap_or_default()
}

#[tauri::command]
fn copy_clipboard_item(text: String) -> Result<(), String> {
    clipboard::copy_text_to_clipboard(&text)
}

#[tauri::command]
fn clear_clipboard_history(app: AppHandle, state: State<ClipboardState>) {
    if let Ok(mut guard) = state.items.lock() {
        guard.clear();
        let _ = app.emit("clipboard-updated", guard.clone());
    }
}

#[tauri::command]
fn remove_clipboard_item(app: AppHandle, state: State<ClipboardState>, id: String) {
    if let Ok(mut guard) = state.items.lock() {
        guard.retain(|item| item.id != id);
        let _ = app.emit("clipboard-updated", guard.clone());
    }
}

#[tauri::command]
fn launch_app(target: String) -> Result<(), String> {
    launcher::launch_target(&target)
}

#[tauri::command]
fn update_hit_rects(state: State<HitTestState>, rects: Vec<HitRect>) {
    if let Ok(mut guard) = state.rects.lock() {
        *guard = rects;
    }
}

#[tauri::command]
fn set_focusable(app: AppHandle, focusable: bool) {
    if let Some(window) = app.get_webview_window("island") {
        backdrop::set_window_focusable(&window, focusable);
    }
}

#[tauri::command]
fn capture_backdrop(app: AppHandle, width: u32, height: u32) -> Result<Response, String> {
    let window = app
        .get_webview_window("island")
        .ok_or_else(|| "Island window not found".to_string())?;
    let bytes = backdrop::capture_window_backdrop(&window, width, height)?;
    Ok(Response::new(bytes))
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_config = config::load_config();
    let hit_state = HitTestState::new();
    let hit_rects_ref = hit_state.rects.clone();

    tauri::Builder::default()
        .manage(ConfigState(Mutex::new(initial_config.clone())))
        .manage(hit_state)
        .setup(move |app| {
            let handle = app.handle().clone();

            let media_ctrl = media::start_media_service(handle.clone());
            app.manage(media_ctrl);

            let clip_state = clipboard::start_clipboard_monitor(handle.clone());
            app.manage(clip_state);

            audio::start_volume_monitor(handle.clone());
            system::start_system_monitor(handle.clone());
            hit_test::start_hit_test_loop(handle.clone(), hit_rects_ref);

            if let Some(window) = app.get_webview_window("island") {
                backdrop::configure_overlay_window(&window);
                backdrop::position_island_window(&window, &initial_config);
            }

            // Build native System Tray
            let toggle_item =
                MenuItem::with_id(app, "toggle", "Show / Hide Island", true, None::<&str>)?;
            let settings_item =
                MenuItem::with_id(app, "settings", "Customize Dynamic Rust", true, None::<&str>)?;
            let recenter_item =
                MenuItem::with_id(app, "recenter", "Reset Position", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Dynamic Rust", true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[&toggle_item, &settings_item, &recenter_item, &quit_item],
            )?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Dynamic Rust — Liquid Glass Island")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle" => {
                        if let Some(win) = app.get_webview_window("island") {
                            if win.is_visible().unwrap_or(true) {
                                let _ = win.hide();
                            } else {
                                let _ = win.show();
                            }
                        }
                    }
                    "settings" => {
                        if let Some(win) = app.get_webview_window("island") {
                            let _ = win.show();
                            let _ = app.emit("open-settings", ());
                        }
                    }
                    "recenter" => {
                        if let Some(win) = app.get_webview_window("island") {
                            if let Some(cfg_state) = app.try_state::<ConfigState>() {
                                if let Ok(mut cfg) = cfg_state.0.lock() {
                                    cfg.dock_position = "top-center".to_string();
                                    cfg.horizontal_offset = 0;
                                    cfg.top_offset = 10;
                                    let _ = config::save_config(&cfg);
                                    backdrop::position_island_window(&win, &cfg);
                                    let _ = app.emit("config-synced", cfg.clone());
                                }
                            }
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(win) = app.get_webview_window("island") {
                            let _ = win.show();
                            let _ = app.emit("toggle-expand", ());
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let _ = tray_builder.build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            reset_config,
            get_media,
            media_action,
            get_volume,
            set_volume,
            adjust_volume,
            toggle_mute,
            get_system_stats,
            get_clipboard_history,
            copy_clipboard_item,
            clear_clipboard_history,
            remove_clipboard_item,
            launch_app,
            update_hit_rects,
            set_focusable,
            capture_backdrop,
            quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Dynamic Rust");
}
