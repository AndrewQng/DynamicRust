mod audio;
mod backdrop;
mod config;
mod dock;
mod hit_test;
mod launcher;
mod media;
mod perf;
mod system;

use audio::VolumeState;
use config::{AppConfig, ConfigState};
use dock::{DockState, DockWindowItem};
use hit_test::{HitRect, HitTestState};
use launcher::InstalledApp;
use media::{MediaCommand, MediaController, MediaInfo};
use perf::{HardwareProfile, PerfState};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use system::{SystemController, SystemStats};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

struct InstalledAppsCache(Arc<Mutex<Vec<InstalledApp>>>);

fn build_overlay_window(
    app: &AppHandle,
    label: &str,
    cfg: &AppConfig,
    browser_args: &str,
) -> Option<WebviewWindow> {
    if let Some(existing) = app.get_webview_window(label) {
        return Some(existing);
    }

    let (title, url, w, h) = if label == "dock" {
        ("Dynamic Rust Dock", "index.html?view=dock", 1180.0, 640.0)
    } else {
        ("Dynamic Rust Island", "index.html", 640.0, 520.0)
    };

    let mut builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into()))
        .title(title)
        .inner_size(w, h)
        .resizable(false)
        .fullscreen(false)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .focused(false)
        .visible(false);

    #[cfg(windows)]
    {
        builder = builder.additional_browser_args(browser_args);
    }

    match builder.build() {
        Ok(win) => {
            if label == "dock" {
                backdrop::position_dock_window(&win, cfg);
            } else {
                backdrop::position_island_window(&win, cfg);
            }
            perf::apply_webview_memory_level(&win, cfg.memory_mode == "ultra-low");
            Some(win)
        }
        Err(e) => {
            eprintln!("Failed to build overlay window '{label}': {e}");
            None
        }
    }
}

fn sync_background_monitors(app: &AppHandle, cfg: &AppConfig) {
    if let Some(perf_state) = app.try_state::<PerfState>() {
        perf_state.update_from_config(cfg);
    }
    if let Some(sys_ctrl) = app.try_state::<SystemController>() {
        let need_sys = cfg.show_sys_stats || cfg.enable_dock;
        let prev = sys_ctrl.active_flag.swap(need_sys, Ordering::Relaxed);
        if need_sys && !prev {
            let _ = sys_ctrl.refresh_tx.send(());
        }
    }
    if let Some(dock_state) = app.try_state::<DockState>() {
        let prev = dock_state.active_flag.swap(cfg.enable_dock, Ordering::Relaxed);
        if cfg.enable_dock && !prev {
            dock_state.reset_sent_icons.store(true, Ordering::Relaxed);
            let _ = dock_state.refresh_tx.send(());
        } else if !cfg.enable_dock && prev {
            let _ = dock_state.refresh_tx.send(());
        }
    }
}

fn apply_config_to_windows(app: &AppHandle, cfg: &AppConfig) {
    sync_background_monitors(app, cfg);

    let browser_args = app
        .try_state::<PerfState>()
        .map(|p| p.shared_browser_args.clone())
        .unwrap_or_default();

    let low_mem = cfg.memory_mode == "ultra-low";

    // Island lifecycle
    if cfg.enable_island {
        if let Some(island) = app.get_webview_window("island") {
            backdrop::position_island_window(&island, cfg);
            perf::apply_webview_memory_level(&island, low_mem);
            backdrop::show_overlay_window(&island);
        } else {
            let app_clone = app.clone();
            let cfg_clone = cfg.clone();
            let args_clone = browser_args.clone();
            std::thread::spawn(move || {
                if let Some(island) = build_overlay_window(&app_clone, "island", &cfg_clone, &args_clone) {
                    backdrop::show_overlay_window(&island);
                }
            });
        }
    } else if let Some(island) = app.get_webview_window("island") {
        let _ = island.close();
        perf::trim_process_working_set();
    }

    // Dock lazy lifecycle: ONLY spawn the heavy second WebView2 renderer when Dock is enabled!
    if cfg.enable_dock {
        if let Some(dock_win) = app.get_webview_window("dock") {
            backdrop::position_dock_window(&dock_win, cfg);
            perf::apply_webview_memory_level(&dock_win, low_mem);
            backdrop::show_overlay_window(&dock_win);
        } else {
            let app_clone = app.clone();
            let cfg_clone = cfg.clone();
            let args_clone = browser_args.clone();
            std::thread::spawn(move || {
                if let Some(dock_win) = build_overlay_window(&app_clone, "dock", &cfg_clone, &args_clone) {
                    backdrop::show_overlay_window(&dock_win);
                }
            });
        }
    } else if let Some(dock_win) = app.get_webview_window("dock") {
        // Destroy the Dock WebView2 completely to reclaim 60-150 MB of RAM immediately
        let _ = dock_win.close();
        if let Some(apps_cache) = app.try_state::<InstalledAppsCache>() {
            if let Ok(mut guard) = apps_cache.0.lock() {
                guard.clear();
                guard.shrink_to_fit();
            }
        }
        perf::trim_process_working_set();
    }

    let _ = dock::set_taskbar_autohide(cfg.enable_dock && cfg.auto_hide_win_taskbar);
}

#[tauri::command]
fn get_config(state: State<ConfigState>) -> AppConfig {
    state.0.lock().map(|g| g.clone()).unwrap_or_default()
}

#[tauri::command]
fn get_hardware_profile(
    perf_state: State<PerfState>,
    cfg_state: State<ConfigState>,
) -> HardwareProfile {
    let cfg = cfg_state.0.lock().map(|g| g.clone()).unwrap_or_default();
    perf_state.profile(&cfg)
}

#[tauri::command]
fn trim_memory(app: AppHandle) -> f32 {
    for label in ["island", "dock"] {
        if let Some(win) = app.get_webview_window(label) {
            perf::apply_webview_memory_level(&win, true);
        }
    }
    if let Some(apps_cache) = app.try_state::<InstalledAppsCache>() {
        if let Ok(mut guard) = apps_cache.0.lock() {
            guard.clear();
            guard.shrink_to_fit();
        }
    }
    perf::trim_process_working_set();
    perf::read_app_ram_mb()
}

#[tauri::command]
fn set_idle_memory_hint(
    app: AppHandle,
    cfg_state: State<ConfigState>,
    label: Option<String>,
    idle: bool,
) {
    let mode = cfg_state
        .0
        .lock()
        .map(|g| g.memory_mode.clone())
        .unwrap_or_else(|_| "ultra-low".to_string());

    if mode == "performance" {
        return;
    }

    // ALWAYS use NORMAL memory target while actively hovering/animating so 240Hz never stutters
    // from V8 GC or Skia tile cache eviction; drop to LOW + trim working set once collapsed/idle!
    let target_low = idle;
    let win_label = label.unwrap_or_else(|| "island".to_string());
    if let Some(win) = app.get_webview_window(&win_label) {
        perf::apply_webview_memory_level(&win, target_low);
    }
    if idle && mode == "ultra-low" {
        perf::trim_process_working_set();
    }
}

#[tauri::command]
fn release_installed_apps_cache(
    cfg_state: State<ConfigState>,
    cache: State<InstalledAppsCache>,
) {
    let ultra = cfg_state
        .0
        .lock()
        .map(|g| g.memory_mode == "ultra-low")
        .unwrap_or(true);
    if ultra {
        if let Ok(mut guard) = cache.0.lock() {
            guard.clear();
            guard.shrink_to_fit();
        }
        perf::trim_process_working_set();
    }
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
    system::snapshot_stats_oneshot()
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
    state.reset_sent_icons.store(true, Ordering::Relaxed);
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
        let _ = app.emit("open-settings", ());
    } else {
        let app_clone = app.clone();
        let cfg = app
            .try_state::<ConfigState>()
            .and_then(|s| s.0.lock().ok().map(|g| g.clone()))
            .unwrap_or_default();
        let args = app
            .try_state::<PerfState>()
            .map(|p| p.shared_browser_args.clone())
            .unwrap_or_default();
        std::thread::spawn(move || {
            if let Some(win) = build_overlay_window(&app_clone, "island", &cfg, &args) {
                backdrop::show_overlay_window(&win);
                std::thread::sleep(std::time::Duration::from_millis(260));
                let _ = app_clone.emit("open-settings", ());
            }
        });
    }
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
    let perf_state = PerfState::new(&initial_config);
    let hit_hz_ref = perf_state.hit_test_hz.clone();
    let startup_browser_args = perf_state.shared_browser_args.clone();

    let hit_state = HitTestState::new();
    let hit_map_ref = hit_state.windows.clone();
    let hit_dirty_ref = hit_state.dirty.clone();
    let apps_cache_arc = Arc::new(Mutex::new(Vec::<InstalledApp>::new()));

    let app = tauri::Builder::default()
        .manage(ConfigState(Mutex::new(initial_config.clone())))
        .manage(perf_state)
        .manage(InstalledAppsCache(apps_cache_arc))
        .manage(hit_state)
        .setup(move |app| {
            let handle = app.handle().clone();

            let media_ctrl = media::start_media_service(handle.clone());
            app.manage(media_ctrl);

            let dock_state = dock::start_dock_monitor(handle.clone(), initial_config.enable_dock);
            app.manage(dock_state);

            let sys_ctrl = system::start_system_monitor(
                handle.clone(),
                initial_config.show_sys_stats || initial_config.enable_dock,
            );
            app.manage(sys_ctrl);

            audio::start_volume_monitor(handle.clone());
            hit_test::start_hit_test_loop(handle.clone(), hit_map_ref, hit_dirty_ref, hit_hz_ref);

            // Lazily create ONLY enabled overlay windows (saves 60-150 MB RAM when Dock is disabled!)
            if initial_config.enable_island {
                if let Some(island) =
                    build_overlay_window(&handle, "island", &initial_config, &startup_browser_args)
                {
                    backdrop::show_overlay_window(&island);
                }
            }

            if initial_config.enable_dock {
                if let Some(dock_win) =
                    build_overlay_window(&handle, "dock", &initial_config, &startup_browser_args)
                {
                    backdrop::show_overlay_window(&dock_win);
                }
            }

            if initial_config.enable_dock && initial_config.auto_hide_win_taskbar {
                let _ = dock::set_taskbar_autohide(true);
            }

            // Reclaim initial startup working set once UI finishes settling
            let trim_handle = handle.clone();
            let ultra_startup = initial_config.memory_mode == "ultra-low";
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(5));
                if ultra_startup {
                    for label in ["island", "dock"] {
                        if let Some(win) = trim_handle.get_webview_window(label) {
                            perf::apply_webview_memory_level(&win, true);
                        }
                    }
                }
                perf::trim_process_working_set();
            });

            let toggle_island_item = MenuItem::with_id(
                app,
                "toggle_island",
                "Show / Hide Top Island",
                true,
                None::<&str>,
            )?;
            let toggle_dock_item = MenuItem::with_id(
                app,
                "toggle_dock",
                "Show / Hide macOS Dock",
                true,
                None::<&str>,
            )?;
            let restore_tb_item = MenuItem::with_id(
                app,
                "restore_taskbar",
                "Restore Windows Taskbar",
                true,
                None::<&str>,
            )?;
            let trim_ram_item =
                MenuItem::with_id(app, "trim_ram", "Trim RAM Now", true, None::<&str>)?;
            let settings_item = MenuItem::with_id(
                app,
                "settings",
                "Customize Dynamic Rust",
                true,
                None::<&str>,
            )?;
            let quit_item =
                MenuItem::with_id(app, "quit", "Quit Dynamic Rust", true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[
                    &toggle_island_item,
                    &toggle_dock_item,
                    &restore_tb_item,
                    &trim_ram_item,
                    &settings_item,
                    &quit_item,
                ],
            )?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Dynamic Rust — Adaptive High-Hz Island & Glass Dock")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle_island" => {
                        if let Some(cfg_state) = app.try_state::<ConfigState>() {
                            if let Ok(mut cfg) = cfg_state.0.lock() {
                                cfg.enable_island = !cfg.enable_island;
                                let next = cfg.clone();
                                drop(cfg);
                                let _ = config::save_config(&next);
                                apply_config_to_windows(app, &next);
                                let _ = app.emit("config-synced", next);
                            }
                        }
                    }
                    "toggle_dock" => {
                        if let Some(cfg_state) = app.try_state::<ConfigState>() {
                            if let Ok(mut cfg) = cfg_state.0.lock() {
                                cfg.enable_dock = !cfg.enable_dock;
                                let next = cfg.clone();
                                drop(cfg);
                                let _ = config::save_config(&next);
                                apply_config_to_windows(app, &next);
                                let _ = app.emit("config-synced", next);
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
                    "trim_ram" => {
                        for label in ["island", "dock"] {
                            if let Some(win) = app.get_webview_window(label) {
                                perf::apply_webview_memory_level(&win, true);
                            }
                        }
                        perf::trim_process_working_set();
                    }
                    "settings" => {
                        open_studio(app.clone());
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
                        } else {
                            open_studio(app.clone());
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
            get_hardware_profile,
            trim_memory,
            set_idle_memory_hint,
            release_installed_apps_cache,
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
