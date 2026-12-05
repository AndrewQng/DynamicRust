mod audio;
mod backdrop;
mod config;
mod dock;
mod hit_test;
mod launcher;
mod media;
mod system;

use audio::VolumeState;
use config::{AppConfig, ConfigState};
use dock::{DockState, DockWindowItem};
use hit_test::{HitRect, HitTestState};
use launcher::InstalledApp;
use media::{MediaCommand, MediaController, MediaInfo};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use sysinfo::System;
use system::{SystemController, SystemStats};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};

struct InstalledAppsCache(Arc<Mutex<Vec<InstalledApp>>>);

fn apply_config_to_windows(app: &AppHandle, cfg: &AppConfig) {
    if let Some(island) = app.get_webview_window("island") {
        backdrop::position_island_window(&island, cfg);
        if cfg.enable_island {
            backdrop::show_overlay_window(&island);
        } else {
            let _ = island.hide();
        }
    }
    if let Some(dock_win) = app.get_webview_window("dock") {
        backdrop::position_dock_window(&dock_win, cfg);
        if cfg.enable_dock {
            backdrop::show_overlay_window(&dock_win);
        } else {
            let _ = dock_win.hide();
        }
    }
    let _ = dock::set_taskbar_autohide(cfg.enable_dock && cfg.auto_hide_win_taskbar);
}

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
    apply_config_to_windows(&app, &new_config);
    let _ = app.emit("config-synced", new_config.clone());
    Ok(new_config)
}

#[tauri::command]
fn reset_config(app: AppHandle, state: State<ConfigState>) -> Result<AppConfig, String> {
    let default_cfg = AppConfig::default();
    config::save_config(&default_cfg)?;
    if let Ok(mut guard) = state.0.lock() {
        *guard = default_cfg.clone();
    }
    apply_config_to_windows(&app, &default_cfg);
    let _ = app.emit("config-synced", default_cfg.clone());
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
fn get_brightness() -> Option<u32> {
    launcher::get_brightness()
}

#[tauri::command]
fn set_brightness(level: u32) -> Result<(), String> {
    launcher::set_brightness(level)
}

#[tauri::command]
fn get_installed_apps(cache: State<InstalledAppsCache>) -> Vec<InstalledApp> {
    if let Ok(mut guard) = cache.0.lock() {
        if guard.is_empty() {
            *guard = launcher::scan_installed_apps();
        }
        return guard.clone();
    }
    launcher::scan_installed_apps()
}

#[tauri::command]
fn power_action(action: String) -> Result<(), String> {
    launcher::run_power_action(&action)
}

#[tauri::command]
fn launch_app(target: String) -> Result<(), String> {
    launcher::launch_target(&target)
}

#[tauri::command]
fn get_dock_windows(state: State<DockState>) -> Vec<DockWindowItem> {
    state.windows.lock().map(|g| g.clone()).unwrap_or_default()
}

#[tauri::command]
fn focus_dock_window(state: State<DockState>, hwnd: isize) -> Result<(), String> {
    let res = dock::focus_window(hwnd);
    let tx = state.refresh_tx.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(55));
        let _ = tx.send(());
    });
    res
}

#[tauri::command]
fn close_dock_window(state: State<DockState>, hwnd: isize) -> Result<(), String> {
    let res = dock::close_window(hwnd);
    let tx = state.refresh_tx.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(120));
        let _ = tx.send(());
    });
    res
}

#[tauri::command]
fn toggle_show_desktop(state: State<DockState>) -> Result<(), String> {
    let res = dock::toggle_show_desktop();
    let tx = state.refresh_tx.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(120));
        let _ = tx.send(());
    });
    res
}

#[tauri::command]
fn shell_action(sys_ctrl: State<SystemController>, action: String) -> Result<(), String> {
    let res = dock::trigger_shell_action(&action);
    if action == "switch_lang" {
        let tx = sys_ctrl.refresh_tx.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(160));
            let _ = tx.send(());
        });
    }
    res
}

#[tauri::command]
fn open_studio(app: AppHandle) {
    if let Some(win) = app.get_webview_window("island") {
        backdrop::show_overlay_window(&win);
    }
    let _ = app.emit("open-settings", ());
}

#[tauri::command]
fn update_hit_rects(state: State<HitTestState>, label: String, rects: Vec<HitRect>) {
    if let Ok(mut guard) = state.windows.lock() {
        guard.insert(label, rects);
    }
    state.dirty.store(true, Ordering::Relaxed);
}

#[tauri::command]
fn set_focusable(app: AppHandle, label: Option<String>, focusable: bool) {
    let win_label = label.unwrap_or_else(|| "island".to_string());
    if let Some(window) = app.get_webview_window(&win_label) {
        backdrop::set_window_focusable(&window, focusable);
    }
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    let _ = dock::set_taskbar_autohide(false);
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Failsafe: if the app ever panics unexpectedly, ALWAYS restore the Windows Taskbar!
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = dock::set_taskbar_autohide(false);
        prev_hook(info);
    }));

    let initial_config = config::load_config();
    let hit_state = HitTestState::new();
    let hit_map_ref = hit_state.windows.clone();
    let hit_dirty_ref = hit_state.dirty.clone();
    let apps_cache_arc = Arc::new(Mutex::new(Vec::<InstalledApp>::new()));
    let apps_cache_warmup = apps_cache_arc.clone();

    let app = tauri::Builder::default()
        .manage(ConfigState(Mutex::new(initial_config.clone())))
        .manage(InstalledAppsCache(apps_cache_arc))
        .manage(hit_state)
        .setup(move |app| {
            let handle = app.handle().clone();

            // Pre-scan installed Start Menu apps + 64px HD icons asynchronously at startup
            let warmup_handle = handle.clone();
            std::thread::spawn(move || {
                let apps = launcher::scan_installed_apps();
                if let Ok(mut guard) = apps_cache_warmup.lock() {
                    *guard = apps.clone();
                }
                let _ = warmup_handle.emit("installed-apps-ready", apps);
            });

            let media_ctrl = media::start_media_service(handle.clone());
            app.manage(media_ctrl);

            let dock_state = dock::start_dock_monitor(handle.clone());
            app.manage(dock_state);

            let sys_ctrl = system::start_system_monitor(handle.clone());
            app.manage(sys_ctrl);

            audio::start_volume_monitor(handle.clone());
            hit_test::start_hit_test_loop(handle.clone(), hit_map_ref, hit_dirty_ref);

            if let Some(island) = app.get_webview_window("island") {
                backdrop::position_island_window(&island, &initial_config);
                if initial_config.enable_island {
                    backdrop::show_overlay_window(&island);
                }
            }

            if let Some(dock_win) = app.get_webview_window("dock") {
                backdrop::position_dock_window(&dock_win, &initial_config);
                if initial_config.enable_dock {
                    backdrop::show_overlay_window(&dock_win);
                }
            }

            if initial_config.enable_dock && initial_config.auto_hide_win_taskbar {
                let _ = dock::set_taskbar_autohide(true);
            }

            let toggle_island_item =
                MenuItem::with_id(app, "toggle_island", "Show / Hide Top Island", true, None::<&str>)?;
            let toggle_dock_item =
                MenuItem::with_id(app, "toggle_dock", "Show / Hide macOS Dock", true, None::<&str>)?;
            let restore_tb_item =
                MenuItem::with_id(app, "restore_taskbar", "Restore Windows Taskbar", true, None::<&str>)?;
            let settings_item =
                MenuItem::with_id(app, "settings", "Customize Dynamic Rust", true, None::<&str>)?;
            let quit_item =
                MenuItem::with_id(app, "quit", "Quit Dynamic Rust", true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[
                    &toggle_island_item,
                    &toggle_dock_item,
                    &restore_tb_item,
                    &settings_item,
                    &quit_item,
                ],
            )?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Dynamic Rust — Island & macOS Glass Dock")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle_island" => {
                        if let Some(win) = app.get_webview_window("island") {
                            if win.is_visible().unwrap_or(true) {
                                let _ = win.hide();
                            } else {
                                backdrop::show_overlay_window(&win);
                            }
                        }
                    }
                    "toggle_dock" => {
                        if let Some(win) = app.get_webview_window("dock") {
                            if win.is_visible().unwrap_or(true) {
                                let _ = win.hide();
                            } else {
                                backdrop::show_overlay_window(&win);
                            }
                        }
                    }
                    "restore_taskbar" => {
                        let _ = dock::set_taskbar_autohide(false);
                        if let Some(cfg_state) = app.try_state::<ConfigState>() {
                            if let Ok(mut cfg) = cfg_state.0.lock() {
                                cfg.auto_hide_win_taskbar = false;
                                let _ = config::save_config(&cfg);
                                let _ = app.emit("config-synced", cfg.clone());
                            }
                        }
                    }
                    "settings" => {
                        if let Some(win) = app.get_webview_window("island") {
                            backdrop::show_overlay_window(&win);
                            let _ = app.emit("open-settings", ());
                        }
                    }
                    "quit" => {
                        let _ = dock::set_taskbar_autohide(false);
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
                            backdrop::show_overlay_window(&win);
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
            get_brightness,
            set_brightness,
            get_installed_apps,
            power_action,
            launch_app,
            get_dock_windows,
            focus_dock_window,
            close_dock_window,
            toggle_show_desktop,
            shell_action,
            open_studio,
            update_hit_rects,
            set_focusable,
            quit_app,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Dynamic Rust");

    app.run(|_app_handle, event| {
        if matches!(event, RunEvent::Exit | RunEvent::ExitRequested { .. }) {
            let _ = dock::set_taskbar_autohide(false);
        }
    });
}
