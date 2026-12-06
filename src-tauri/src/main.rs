#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod backdrop;
mod config;
mod i18n;
mod media;
mod notifications;
mod perf;
mod renderer;
mod system;
mod tray;
mod ui;

use audio::{AudioDevice, VolumeState};
use config::AppConfig;
use media::{MediaCommand, MediaController};
use notifications::NotificationController;
use perf::{HighResTimer, PerfState};
use renderer::NativeRenderer;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use system::SystemController;
use tray::{TrayIcon, CMD_OPEN_STUDIO, CMD_QUIT, CMD_TOGGLE_VISIBLE};
use ui::{RectF, UiEffect, UiState, CANVAS_H, CANVAS_W};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetSystemMetrics,
    GetWindowLongW, GetWindowRect, IsWindowVisible, LoadCursorW, LoadIconW,
    MsgWaitForMultipleObjectsEx, PeekMessageW, PostMessageW, PostQuitMessage, RegisterClassExW, SetForegroundWindow, SetTimer,
    SetWindowDisplayAffinity, SetWindowLongW, SetWindowPos, ShowWindow, TranslateMessage,
    CS_HREDRAW, CS_VREDRAW, GWL_EXSTYLE, HWND_TOPMOST, IDC_ARROW, MSG, MWMO_INPUTAVAILABLE,
    PM_REMOVE, QS_ALLINPUT, SM_CXSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SW_HIDE, SW_SHOWNOACTIVATE, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WM_APP, WM_CHAR, WM_COMMAND,
    WM_DESTROY, WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_RBUTTONUP, WM_TIMER,
    WNDCLASSEXW, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const WM_APP_MEDIA: u32 = WM_APP + 1;
const WM_APP_VOLUME: u32 = WM_APP + 2;
const WM_APP_STATS: u32 = WM_APP + 3;
const WM_APP_HOVER: u32 = WM_APP + 4;
const WM_APP_TRAY: u32 = WM_APP + 5;
const WM_APP_AUDIO_DEVICES: u32 = WM_APP + 6;
const WM_APP_NOTIFICATION: u32 = WM_APP + 7;

const TIMER_CLOCK_ID: usize = 1;
const TIMER_STUDIO_HW_ID: usize = 2;
const TIMER_TOPMOST_ID: usize = 3;
const TIMER_STARTUP_TRIM_ID: usize = 4;
const TIMER_FULLSCREEN_ID: usize = 5;

#[derive(Default)]
struct DragState {
    armed: bool,
    active: bool,
    start_cursor: POINT,
    start_win_x: i32,
    start_win_y: i32,
}

struct AppContext {
    hwnd: HWND,
    dpi: f32,
    ui: UiState,
    perf: PerfState,
    media_ctrl: MediaController,
    notif_ctrl: NotificationController,
    sys_ctrl: SystemController,
    volume_latest: Arc<Mutex<VolumeState>>,
    audio_devices_latest: Arc<Mutex<Vec<AudioDevice>>>,
    hit_capsule: Arc<Mutex<RectF>>,
    dragging_flag: Arc<AtomicBool>,
    drag: DragState,
    pending_gpu_trim: bool,
    tray: TrayIcon,
    visible: bool,
    hidden_by_fullscreen: bool,
}

thread_local! {
    static APP_CTX: RefCell<Option<AppContext>> = const { RefCell::new(None) };
}

fn get_primary_monitor_rects() -> (RECT, RECT) {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut info).as_bool() {
            let w = info.rcMonitor.right - info.rcMonitor.left;
            let h = info.rcMonitor.bottom - info.rcMonitor.top;
            if w > 0 && h > 0 {
                return (info.rcMonitor, info.rcWork);
            }
        }
        let w = GetSystemMetrics(SM_CXSCREEN).max(1280);
        let mon = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: 1080,
        };
        let work = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: 1032,
        };
        (mon, work)
    }
}

/// Positions the native canvas window for preset or custom free-drag coordinates.
/// Returns `(phys_w, phys_h, expand_up, anchor_align)`.
fn position_window(hwnd: HWND, cfg: &AppConfig, dpi: f32) -> (u32, u32, bool, u8) {
    let scale = (dpi / 96.0).max(1.0);
    let phys_w = (CANVAS_W * scale).round() as i32;
    let phys_h = (CANVAS_H * scale).round() as i32;
    let (mon, work) = get_primary_monitor_rects();
    let mon_w = mon.right - mon.left;
    let mon_h = mon.bottom - mon.top;
    let mon_w_dip = mon_w as f32 / scale;
    let mon_h_dip = mon_h as f32 / scale;

    let taskbar_h = (mon.bottom - work.bottom).max((48.0 * scale).round() as i32);
    let pill_h_px = (38.0 * cfg.scale.clamp(0.85, 1.25) * scale).round() as i32;
    let pad_top_px = (12.0 * scale).round() as i32;
    let bottom_anchor_px = ((CANVAS_H - 14.0) * scale).round() as i32;

    let (final_x, final_y, expand_up, anchor_align) = match cfg.dock_position.as_str() {
        "taskbar-left" => {
            // Sit neatly inside the empty left slot of the Windows 11 Taskbar!
            let taskbar_top = mon.bottom - taskbar_h;
            let pill_bottom = taskbar_top + (taskbar_h + pill_h_px) / 2;
            (mon.left, pill_bottom - bottom_anchor_px, true, 0u8)
        }
        "top-left" => (mon.left, mon.top + (10.0 * scale).round() as i32 - pad_top_px, false, 0u8),
        "top-right" => (
            mon.right - phys_w,
            mon.top + (10.0 * scale).round() as i32 - pad_top_px,
            false,
            2u8,
        ),
        "custom" if cfg.custom_x >= 0 && cfg.custom_y >= 0 => {
            let cx_dip = cfg.custom_x as f32;
            let cy_dip = cfg.custom_y as f32;
            let expand_up = cy_dip > (mon_h_dip * 0.5);
            let align = if cx_dip < mon_w_dip * 0.34 {
                0u8
            } else if cx_dip > mon_w_dip * 0.66 {
                2u8
            } else {
                1u8
            };
            let wx = match align {
                0 => mon.left + ((cx_dip - 12.0) * scale).round() as i32,
                2 => mon.left + ((cx_dip - (CANVAS_W - 12.0)) * scale).round() as i32,
                _ => mon.left + ((cx_dip - CANVAS_W * 0.5) * scale).round() as i32,
            };
            let wy = if expand_up {
                mon.top + ((cy_dip - (CANVAS_H - 14.0)) * scale).round() as i32
            } else {
                mon.top + ((cy_dip - 12.0) * scale).round() as i32
            };
            (wx, wy, expand_up, align)
        }
        _ => (
            mon.left + (mon_w - phys_w) / 2,
            mon.top + (10.0 * scale).round() as i32 - pad_top_px,
            false,
            1u8,
        ),
    };

    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            final_x,
            final_y,
            phys_w,
            phys_h,
            SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
    (phys_w as u32, phys_h as u32, expand_up, anchor_align)
}

/// Finalizes a free-drag drop: saves exact screen anchor to config.json and smoothly updates
/// expand direction (up/down/left/right) without jumping a single pixel!
fn finalize_drag_drop(ctx: &mut AppContext) {
    let scale = (ctx.dpi / 96.0).max(1.0);
    let mut rc = RECT::default();
    unsafe {
        if GetWindowRect(ctx.hwnd, &mut rc).is_err() {
            return;
        }
    }
    let (mon, _) = get_primary_monitor_rects();
    let mon_w_dip = ((mon.right - mon.left) as f32 / scale).max(640.0);
    let mon_h_dip = ((mon.bottom - mon.top) as f32 / scale).max(480.0);

    let cap = ctx.ui.capsule_rect;
    let cap_left = (rc.left - mon.left) as f32 / scale + cap.x;
    let cap_top = (rc.top - mon.top) as f32 / scale + cap.y;
    let cap_right = cap_left + cap.w;
    let cap_bottom = cap_top + cap.h;
    let cap_cx = (cap_left + cap_right) * 0.5;
    let cap_cy = (cap_top + cap_bottom) * 0.5;

    // Clamp cleanly on-screen so user can never lose the Island off-edge
    let clamped_left = cap_left.clamp(4.0, (mon_w_dip - cap.w - 4.0).max(4.0));
    let clamped_top = cap_top.clamp(4.0, (mon_h_dip - cap.h - 4.0).max(4.0));
    let dx = clamped_left - cap_left;
    let dy = clamped_top - cap_top;
    let c_left = cap_left + dx;
    let c_top = cap_top + dy;
    let c_right = c_left + cap.w;
    let c_bottom = c_top + cap.h;
    let c_cx = cap_cx + dx;
    let c_cy = cap_cy + dy;

    let expand_up = c_cy > mon_h_dip * 0.5;
    let align = if c_cx < mon_w_dip * 0.34 {
        0u8
    } else if c_cx > mon_w_dip * 0.66 {
        2u8
    } else {
        1u8
    };

    ctx.ui.config.dock_position = "custom".to_string();
    ctx.ui.config.custom_x = match align {
        0 => c_left.round() as i32,
        2 => c_right.round() as i32,
        _ => c_cx.round() as i32,
    };
    ctx.ui.config.custom_y = if expand_up {
        c_bottom.round() as i32
    } else {
        c_top.round() as i32
    };
    let _ = config::save_config(&ctx.ui.config);

    // Re-anchor canvas around current capsule with ZERO visual jump!
    ctx.ui.set_anchor(expand_up, align);
    let new_cap = ctx.ui.capsule_rect;
    let new_win_x = mon.left + ((c_left - new_cap.x) * scale).round() as i32;
    let new_win_y = mon.top + ((c_top - new_cap.y) * scale).round() as i32;
    unsafe {
        let _ = SetWindowPos(
            ctx.hwnd,
            HWND_TOPMOST,
            new_win_x,
            new_win_y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
    if let Ok(mut g) = ctx.hit_capsule.lock() {
        *g = ctx.ui.capsule_rect;
    }
}

fn set_click_through(hwnd: HWND, ignore: bool) {
    unsafe {
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let base = (ex & !(WS_EX_APPWINDOW.0 as i32))
            | (WS_EX_TOOLWINDOW.0 as i32)
            | (WS_EX_TOPMOST.0 as i32)
            | (WS_EX_NOREDIRECTIONBITMAP.0 as i32);
        let next = if ignore {
            base | (WS_EX_TRANSPARENT.0 as i32) | (WS_EX_LAYERED.0 as i32)
        } else {
            base & !((WS_EX_TRANSPARENT.0 as i32) | (WS_EX_LAYERED.0 as i32))
        };
        if next != ex {
            SetWindowLongW(hwnd, GWL_EXSTYLE, next);
        }
    }
}

fn set_window_focusable(hwnd: HWND, focusable: bool) {
    unsafe {
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let cleaned = (ex & !(WS_EX_APPWINDOW.0 as i32))
            | (WS_EX_TOOLWINDOW.0 as i32)
            | (WS_EX_NOREDIRECTIONBITMAP.0 as i32);
        let next = if focusable {
            cleaned & !(WS_EX_NOACTIVATE.0 as i32)
        } else {
            cleaned | (WS_EX_NOACTIVATE.0 as i32)
        };
        SetWindowLongW(hwnd, GWL_EXSTYLE, next);
        if focusable {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

fn apply_ghost_mode(hwnd: HWND, ghost: bool) {
    unsafe {
        let affinity = if ghost {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        };
        let _ = SetWindowDisplayAffinity(hwnd, affinity);
    }
}

fn apply_effects(ctx: &mut AppContext, effects: Vec<UiEffect>) {
    for eff in effects {
        match eff {
            UiEffect::SaveConfig => {
                let _ = config::save_config(&ctx.ui.config);
                ctx.perf.update_from_config(&ctx.ui.config);
                ctx.ui.hardware = ctx.perf.profile(&ctx.ui.config);
                let prev_sys = ctx
                    .sys_ctrl
                    .active_flag
                    .swap(ctx.ui.config.show_sys_stats, Ordering::Relaxed);
                let prev_bat = ctx
                    .sys_ctrl
                    .battery_flag
                    .swap(ctx.ui.config.show_battery, Ordering::Relaxed);
                let prev_priv = ctx
                    .sys_ctrl
                    .privacy_flag
                    .swap(ctx.ui.config.show_privacy_dots, Ordering::Relaxed);
                ctx.notif_ctrl
                    .enabled_flag
                    .store(ctx.ui.config.show_notifications, Ordering::Relaxed);
                if (ctx.ui.config.show_sys_stats && !prev_sys)
                    || (ctx.ui.config.show_battery && !prev_bat)
                    || (ctx.ui.config.show_privacy_dots && !prev_priv)
                {
                    let _ = ctx.sys_ctrl.refresh_tx.send(());
                }
                if !ctx.ui.config.fullscreen_auto_hide && ctx.hidden_by_fullscreen && ctx.visible {
                    ctx.hidden_by_fullscreen = false;
                    unsafe {
                        let _ = ShowWindow(ctx.hwnd, SW_SHOWNOACTIVATE);
                    }
                }
            }
            UiEffect::RepositionWindow => {
                let (_, _, expand_up, align) = position_window(ctx.hwnd, &ctx.ui.config, ctx.dpi);
                ctx.ui.set_anchor(expand_up, align);
                if let Ok(mut g) = ctx.hit_capsule.lock() {
                    *g = ctx.ui.capsule_rect;
                }
            }
            UiEffect::SetFocusable(f) => {
                set_window_focusable(ctx.hwnd, f);
            }
            UiEffect::MediaCmd(cmd) => {
                let _ = ctx.media_ctrl.tx.send(cmd);
            }
            UiEffect::SetVolume(lvl) => {
                if let Ok(next) = audio::set_volume(lvl) {
                    ctx.ui.volume = next;
                }
            }
            UiEffect::AdjustVolume(delta) => {
                if let Ok(next) = audio::adjust_volume(delta) {
                    ctx.ui.on_volume_external(next);
                }
            }
            UiEffect::ToggleMute => {
                if let Ok(next) = audio::toggle_mute() {
                    ctx.ui.volume = next;
                }
            }
            UiEffect::RefreshAudioDevices => {
                let devs = audio::list_output_devices();
                if let Ok(mut g) = ctx.audio_devices_latest.lock() {
                    *g = devs.clone();
                }
                ctx.ui.audio_devices = devs;
            }
            UiEffect::SetAudioOutputDevice(id) => {
                let hwnd_raw = ctx.hwnd.0 as isize;
                let devs_ref = ctx.audio_devices_latest.clone();
                let vol_ref = ctx.volume_latest.clone();
                std::thread::spawn(move || {
                    let _ = audio::set_default_output_device(&id);
                    let devs = audio::list_output_devices();
                    if let Ok(mut g) = devs_ref.lock() {
                        *g = devs;
                    }
                    if let Ok(v) = audio::get_volume() {
                        if let Ok(mut g) = vol_ref.lock() {
                            *g = v;
                        }
                    }
                    unsafe {
                        let _ = PostMessageW(
                            HWND(hwnd_raw as *mut _),
                            WM_APP_AUDIO_DEVICES,
                            WPARAM(0),
                            LPARAM(0),
                        );
                        let _ = PostMessageW(
                            HWND(hwnd_raw as *mut _),
                            WM_APP_VOLUME,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                });
            }
            UiEffect::ApplyGhostMode(on) => {
                apply_ghost_mode(ctx.hwnd, on);
            }
            UiEffect::ApplyStartWithWindows(on) => {
                let _ = system::set_start_with_windows(on);
                ctx.ui.config.start_with_windows = system::is_start_with_windows();
            }
            UiEffect::ActivateNotification {
                target_hwnd,
                app_match_hint,
            } => {
                notifications::activate_notification_target(target_hwnd, &app_match_hint);
            }
            UiEffect::TrimRam => {
                ctx.pending_gpu_trim = true;
                perf::trim_process_working_set();
                ctx.ui.hardware.app_ram_mb = perf::read_app_ram_mb();
            }
            UiEffect::ResetConfig => {
                let mut def = AppConfig::default();
                let _ = system::set_start_with_windows(false);
                def.start_with_windows = false;
                let _ = config::save_config(&def);
                ctx.ui.config = def;
                apply_ghost_mode(ctx.hwnd, false);
                ctx.sys_ctrl
                    .active_flag
                    .store(ctx.ui.config.show_sys_stats, Ordering::Relaxed);
                ctx.sys_ctrl
                    .battery_flag
                    .store(ctx.ui.config.show_battery, Ordering::Relaxed);
                ctx.sys_ctrl
                    .privacy_flag
                    .store(ctx.ui.config.show_privacy_dots, Ordering::Relaxed);
                ctx.notif_ctrl
                    .enabled_flag
                    .store(ctx.ui.config.show_notifications, Ordering::Relaxed);
                let _ = ctx.sys_ctrl.refresh_tx.send(());
                ctx.perf.update_from_config(&ctx.ui.config);
                ctx.ui.hardware = ctx.perf.profile(&ctx.ui.config);
                let (_, _, expand_up, align) = position_window(ctx.hwnd, &ctx.ui.config, ctx.dpi);
                ctx.ui.set_anchor(expand_up, align);
                if let Ok(mut g) = ctx.hit_capsule.lock() {
                    *g = ctx.ui.capsule_rect;
                }
            }
        }
    }
}

fn start_adaptive_hit_test(
    hwnd_raw: isize,
    hit_capsule: Arc<Mutex<RectF>>,
    dragging_flag: Arc<AtomicBool>,
    target_hz: Arc<AtomicU32>,
    running: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let timer = HighResTimer::new();
        let hwnd = HWND(hwnd_raw as *mut _);
        let mut ignoring: Option<bool> = None;
        let mut last_cursor: Option<(i32, i32)> = None;
        let mut last_move_at = Instant::now();
        let mut last_geom = Instant::now() - std::time::Duration::from_secs(2);
        let mut win_rect = RECT::default();
        let mut scale = 1.0f64;

        while running.load(Ordering::Relaxed) {
            if dragging_flag.load(Ordering::Relaxed) {
                if ignoring != Some(false) {
                    set_click_through(hwnd, false);
                    ignoring = Some(false);
                }
                timer.sleep_us(12_000);
                continue;
            }
            unsafe {
                if !IsWindowVisible(hwnd).as_bool() {
                    timer.sleep_us(120_000);
                    continue;
                }
            }

            let mut pt = POINT::default();
            let got = unsafe { GetCursorPos(&mut pt).is_ok() };
            if !got {
                timer.sleep_us(20_000);
                continue;
            }

            let now = Instant::now();
            let moved = last_cursor != Some((pt.x, pt.y));
            if moved {
                last_cursor = Some((pt.x, pt.y));
                last_move_at = now;
            }

            if now.duration_since(last_geom).as_millis() >= 250 {
                last_geom = now;
                unsafe {
                    let _ = GetWindowRect(hwnd, &mut win_rect);
                    let dpi = GetDpiForWindow(hwnd);
                    scale = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };
                }
            }

            let halo = (140.0 * scale) as i32;
            let in_halo = pt.x >= (win_rect.left - halo)
                && pt.x <= (win_rect.right + halo)
                && pt.y >= (win_rect.top - halo)
                && pt.y <= (win_rect.bottom + halo);

            let mut inside = false;
            if in_halo {
                let cap = hit_capsule
                    .lock()
                    .map(|g| *g)
                    .unwrap_or(RectF {
                        x: 220.0,
                        y: 6.0,
                        w: 180.0,
                        h: 38.0,
                    });
                let lx = (pt.x - win_rect.left) as f64 / scale;
                let ly = (pt.y - win_rect.top) as f64 / scale;
                let pad = 2.0;
                inside = lx >= (cap.x as f64 - pad)
                    && lx <= ((cap.x + cap.w) as f64 + pad)
                    && ly >= (cap.y as f64 - pad)
                    && ly <= ((cap.y + cap.h) as f64 + pad);

                let should_ignore = !inside;
                if ignoring != Some(should_ignore) {
                    set_click_through(hwnd, should_ignore);
                    ignoring = Some(should_ignore);
                    unsafe {
                        let _ = PostMessageW(
                            hwnd,
                            WM_APP_HOVER,
                            WPARAM(if inside { 1 } else { 0 }),
                            LPARAM(0),
                        );
                    }
                }
            } else if ignoring != Some(true) {
                set_click_through(hwnd, true);
                ignoring = Some(true);
                unsafe {
                    let _ = PostMessageW(hwnd, WM_APP_HOVER, WPARAM(0), LPARAM(0));
                }
            }

            let hz = target_hz.load(Ordering::Relaxed).clamp(30, 500) as u64;
            let active_us = (1_000_000 / hz).max(1800);
            let idle_ms = now.duration_since(last_move_at).as_millis();

            let sleep_us = if inside || (in_halo && idle_ms < 220) {
                active_us
            } else if in_halo {
                active_us.max(16_000)
            } else if idle_ms < 220 {
                28_000
            } else if idle_ms < 2_500 {
                75_000
            } else if idle_ms < 10_000 {
                140_000
            } else {
                220_000 // Deep idle: ~4.5 wakes/sec -> 0.00% CPU
            };
            timer.sleep_us(sleep_us);
        }
    });
}

fn mouse_xy(lparam: LPARAM, dpi: f32) -> (f32, f32) {
    let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
    let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let scale = (dpi / 96.0).max(1.0);
    (x_px / scale, y_px / scale)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            APP_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    if ctx.drag.armed {
                        let mut pt = POINT::default();
                        if GetCursorPos(&mut pt).is_ok() {
                            let dx = pt.x - ctx.drag.start_cursor.x;
                            let dy = pt.y - ctx.drag.start_cursor.y;
                            if !ctx.drag.active && (dx.abs() + dy.abs() > 5) {
                                ctx.drag.active = true;
                                ctx.dragging_flag.store(true, Ordering::Relaxed);
                                ctx.ui.hover_open_at = None;
                            }
                            if ctx.drag.active {
                                let _ = SetWindowPos(
                                    ctx.hwnd,
                                    HWND_TOPMOST,
                                    ctx.drag.start_win_x + dx,
                                    ctx.drag.start_win_y + dy,
                                    0,
                                    0,
                                    SWP_NOSIZE | SWP_NOACTIVATE,
                                );
                                return;
                            }
                        }
                    }
                    let (x, y) = mouse_xy(lparam, ctx.dpi);
                    let eff = ctx.ui.on_mouse_move(x, y);
                    apply_effects(ctx, eff);
                    if ctx.ui.expanded {
                        ctx.ui.dirty = true;
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let _ = SetCapture(hwnd);
            APP_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    let (x, y) = mouse_xy(lparam, ctx.dpi);
                    let (eff, can_drag) = ctx.ui.on_mouse_down(x, y);
                    apply_effects(ctx, eff);
                    if can_drag {
                        let mut pt = POINT::default();
                        let mut rc = RECT::default();
                        if GetCursorPos(&mut pt).is_ok() && GetWindowRect(ctx.hwnd, &mut rc).is_ok()
                        {
                            ctx.drag = DragState {
                                armed: true,
                                active: false,
                                start_cursor: pt,
                                start_win_x: rc.left,
                                start_win_y: rc.top,
                            };
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            APP_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    if ctx.drag.armed {
                        let was_dragging = ctx.drag.active;
                        ctx.drag = DragState::default();
                        ctx.dragging_flag.store(false, Ordering::Relaxed);
                        if was_dragging {
                            finalize_drag_drop(ctx);
                        } else {
                            ctx.ui.on_pill_click();
                        }
                        return;
                    }
                    let (x, _) = mouse_xy(lparam, ctx.dpi);
                    let eff = ctx.ui.on_mouse_up(x);
                    apply_effects(ctx, eff);
                }
            });
            LRESULT(0)
        }
        WM_MBUTTONDOWN => {
            // Quick gesture (inspired by V-Notch): middle-click anywhere on Island to Play / Pause!
            APP_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    let _ = ctx.media_ctrl.tx.send(MediaCommand::TogglePlay);
                }
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;
            APP_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    let eff = ctx.ui.on_wheel(delta);
                    apply_effects(ctx, eff);
                }
            });
            LRESULT(0)
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                APP_CTX.with(|cell| {
                    if let Some(ctx) = cell.borrow_mut().as_mut() {
                        let eff = ctx.ui.on_char(ch);
                        apply_effects(ctx, eff);
                    }
                });
            }
            LRESULT(0)
        }
        WM_APP_HOVER => {
            let inside = wparam.0 != 0;
            APP_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    if inside {
                        ctx.ui.on_hover_enter();
                    } else {
                        ctx.ui.on_hover_leave();
                    }
                }
            });
            LRESULT(0)
        }
        WM_APP_MEDIA => {
            APP_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    if let Ok(m) = ctx.media_ctrl.latest.lock() {
                        let info = m.clone();
                        drop(m);
                        ctx.ui.on_media_update(info);
                    }
                }
            });
            LRESULT(0)
        }
        WM_APP_VOLUME => {
            APP_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    if let Ok(v) = ctx.volume_latest.lock() {
                        let vol = *v;
                        drop(v);
                        ctx.ui.on_volume_external(vol);
                    }
                }
            });
            LRESULT(0)
        }
        WM_APP_AUDIO_DEVICES => {
            APP_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    if let Ok(devs) = ctx.audio_devices_latest.lock() {
                        ctx.ui.audio_devices = devs.clone();
                        ctx.ui.dirty = true;
                    }
                }
            });
            LRESULT(0)
        }
        WM_APP_NOTIFICATION => {
            APP_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    let banner = ctx
                        .notif_ctrl
                        .latest
                        .lock()
                        .ok()
                        .and_then(|mut g| g.take());
                    if let Some(b) = banner {
                        ctx.ui.on_notification(b);
                    }
                }
            });
            LRESULT(0)
        }
        WM_APP_STATS => {
            APP_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    if let Ok(s) = ctx.sys_ctrl.latest.lock() {
                        ctx.ui.stats = s.clone();
                        ctx.ui.dirty = true;
                    }
                }
            });
            LRESULT(0)
        }
        WM_TIMER => {
            APP_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    if wparam.0 == TIMER_CLOCK_ID {
                        ctx.ui.dirty = true;
                    } else if wparam.0 == TIMER_STUDIO_HW_ID && ctx.ui.show_studio() {
                        ctx.ui.hardware = ctx.perf.profile(&ctx.ui.config);
                        ctx.ui.dirty = true;
                    } else if wparam.0 == TIMER_STARTUP_TRIM_ID {
                        let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(
                            ctx.hwnd,
                            TIMER_STARTUP_TRIM_ID,
                        );
                        ctx.pending_gpu_trim = true;
                        perf::trim_process_working_set();
                        ctx.ui.hardware.app_ram_mb = perf::read_app_ram_mb();
                    } else if wparam.0 == TIMER_TOPMOST_ID
                        && ctx.visible
                        && !ctx.hidden_by_fullscreen
                        && ctx.ui.expand_up
                        && !ctx.drag.active
                    {
                        // Keep Rustamic crisply above the Windows 11 Taskbar after Start/Taskbar clicks
                        let _ = SetWindowPos(
                            ctx.hwnd,
                            HWND_TOPMOST,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                        );
                    } else if wparam.0 == TIMER_FULLSCREEN_ID
                        && ctx.visible
                        && !ctx.ui.settings_open
                        && !ctx.drag.active
                    {
                        let should_hide = ctx.ui.config.fullscreen_auto_hide
                            && system::is_fullscreen_app_active(ctx.hwnd);
                        if should_hide && !ctx.hidden_by_fullscreen {
                            ctx.hidden_by_fullscreen = true;
                            ctx.ui.expanded = false;
                            ctx.ui.audio_picker_open = false;
                            let _ = ShowWindow(ctx.hwnd, SW_HIDE);
                        } else if !should_hide && ctx.hidden_by_fullscreen {
                            ctx.hidden_by_fullscreen = false;
                            let _ = ShowWindow(ctx.hwnd, SW_SHOWNOACTIVATE);
                            ctx.ui.dirty = true;
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_APP_TRAY => {
            let event = (lparam.0 & 0xFFFF) as u32;
            if event == WM_RBUTTONUP {
                APP_CTX.with(|cell| {
                    if let Some(ctx) = cell.borrow().as_ref() {
                        let lang = i18n::Lang::from_code(&ctx.ui.config.language);
                        ctx.tray.show_menu(lang);
                    }
                });
            } else if event == WM_LBUTTONUP {
                APP_CTX.with(|cell| {
                    if let Some(ctx) = cell.borrow_mut().as_mut() {
                        if !ctx.visible || ctx.hidden_by_fullscreen {
                            let _ = ShowWindow(ctx.hwnd, SW_SHOWNOACTIVATE);
                            ctx.visible = true;
                            ctx.hidden_by_fullscreen = false;
                        }
                        ctx.ui.expanded = !ctx.ui.expanded;
                        if !ctx.ui.expanded {
                            ctx.ui.settings_open = false;
                            ctx.ui.audio_picker_open = false;
                        }
                        ctx.ui.dirty = true;
                    }
                });
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = (wparam.0 & 0xFFFF) as u32;
            match cmd {
                CMD_TOGGLE_VISIBLE => {
                    APP_CTX.with(|cell| {
                        if let Some(ctx) = cell.borrow_mut().as_mut() {
                            ctx.visible = !ctx.visible;
                            ctx.hidden_by_fullscreen = false;
                            let _ = ShowWindow(
                                ctx.hwnd,
                                if ctx.visible {
                                    SW_SHOWNOACTIVATE
                                } else {
                                    SW_HIDE
                                },
                            );
                            ctx.ui.dirty = true;
                        }
                    });
                }
                CMD_OPEN_STUDIO => {
                    APP_CTX.with(|cell| {
                        if let Some(ctx) = cell.borrow_mut().as_mut() {
                            if !ctx.visible || ctx.hidden_by_fullscreen {
                                let _ = ShowWindow(ctx.hwnd, SW_SHOWNOACTIVATE);
                                ctx.visible = true;
                                ctx.hidden_by_fullscreen = false;
                            }
                            ctx.ui.expanded = true;
                            ctx.ui.settings_open = true;
                            ctx.ui.audio_picker_open = false;
                            ctx.ui.hardware = ctx.perf.profile(&ctx.ui.config);
                            ctx.ui.dirty = true;
                        }
                    });
                }
                CMD_QUIT => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as f32;
            if new_dpi >= 72.0 {
                APP_CTX.with(|cell| {
                    if let Some(ctx) = cell.borrow_mut().as_mut() {
                        ctx.dpi = new_dpi;
                        let (_, _, expand_up, align) =
                            position_window(ctx.hwnd, &ctx.ui.config, ctx.dpi);
                        ctx.ui.set_anchor(expand_up, align);
                        ctx.ui.dirty = true;
                    }
                });
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let mut initial_cfg = config::load_config();
    initial_cfg.start_with_windows = system::is_start_with_windows();
    let perf_state = PerfState::new(&initial_cfg);
    let hw_profile = perf_state.profile(&initial_cfg);
    let hit_hz_ref = perf_state.hit_test_hz.clone();

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let class_name = w!("DynamicRustNativeIsland");

    unsafe {
        // MAKEINTRESOURCEW(1) intentionally passes integer resource ID 1 as a PCWSTR pointer
        #[allow(clippy::manual_dangling_ptr)]
        let app_icon = LoadIconW(hinstance, PCWSTR(1usize as *const u16)).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            hIcon: app_icon,
            hIconSm: app_icon,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassExW(&wc);
    }

    // WS_EX_NOREDIRECTIONBITMAP is REQUIRED on Windows 10/11 so Windows.UI.Composition
    // HostBackdropBrush samples the real desktop wallpaper & windows underneath instead of black!
    let ex_style =
        WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            class_name,
            PCWSTR(w!("Rustamic").as_ptr()),
            WS_POPUP,
            0,
            0,
            CANVAS_W as i32,
            CANVAS_H as i32,
            None,
            None,
            hinstance,
            None,
        )
        .expect("Failed to create Dynamic Rust native window")
    };

    let dpi = unsafe {
        let d = GetDpiForWindow(hwnd);
        if d > 0 { d as f32 } else { 96.0 }
    };

    // Enable native Windows 10/11 HostBackdropBrush sampling & glass frame composition!
    apply_ghost_mode(hwnd, initial_cfg.ghost_mode);
    unsafe {
        let use_host_backdrop = BOOL(1);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_HOSTBACKDROPBRUSH,
            &use_host_backdrop as *const _ as *const _,
            std::mem::size_of::<BOOL>() as u32,
        );
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }

    let (phys_w, phys_h, init_expand_up, init_align) = position_window(hwnd, &initial_cfg, dpi);
    let mut renderer = NativeRenderer::new(hwnd, phys_w, phys_h, dpi)
        .expect("Failed to initialize Direct2D/DirectComposition GPU renderer");

    // Start background native services
    let hwnd_raw = hwnd.0 as isize;
    let media_ctrl = media::start_media_service(hwnd_raw, WM_APP_MEDIA);
    let notif_ctrl = notifications::start_notification_service(
        hwnd_raw,
        WM_APP_NOTIFICATION,
        initial_cfg.show_notifications,
    );
    let sys_ctrl = system::start_system_monitor(
        hwnd_raw,
        WM_APP_STATS,
        initial_cfg.show_sys_stats,
        initial_cfg.show_battery,
        initial_cfg.show_privacy_dots,
    );
    let volume_latest = Arc::new(Mutex::new(audio::get_volume().unwrap_or_default()));
    let initial_devices = audio::list_output_devices();
    let audio_devices_latest = Arc::new(Mutex::new(initial_devices.clone()));
    audio::start_volume_monitor(
        hwnd_raw,
        WM_APP_VOLUME,
        WM_APP_AUDIO_DEVICES,
        volume_latest.clone(),
        audio_devices_latest.clone(),
    );

    let mut ui_state = UiState::new(initial_cfg.clone(), hw_profile);
    ui_state.audio_devices = initial_devices;
    ui_state.set_anchor(init_expand_up, init_align);
    let hit_capsule = Arc::new(Mutex::new(ui_state.capsule_rect));
    let dragging_flag = Arc::new(AtomicBool::new(false));
    let running = Arc::new(AtomicBool::new(true));

    start_adaptive_hit_test(
        hwnd_raw,
        hit_capsule.clone(),
        dragging_flag.clone(),
        hit_hz_ref,
        running.clone(),
    );
    let tray_icon = TrayIcon::new(hwnd, WM_APP_TRAY);

    unsafe {
        let _ = SetTimer(hwnd, TIMER_CLOCK_ID, 15_000, None);
        let _ = SetTimer(hwnd, TIMER_STUDIO_HW_ID, 2_000, None);
        let _ = SetTimer(hwnd, TIMER_TOPMOST_ID, 1_500, None);
        let _ = SetTimer(hwnd, TIMER_STARTUP_TRIM_ID, 3_000, None);
        let _ = SetTimer(hwnd, TIMER_FULLSCREEN_ID, 600, None);
    }

    APP_CTX.with(|cell| {
        *cell.borrow_mut() = Some(AppContext {
            hwnd,
            dpi,
            ui: ui_state,
            perf: perf_state,
            media_ctrl,
            notif_ctrl,
            sys_ctrl,
            volume_latest,
            audio_devices_latest,
            hit_capsule: hit_capsule.clone(),
            dragging_flag,
            drag: DragState::default(),
            pending_gpu_trim: false,
            tray: tray_icon,
            visible: true,
            hidden_by_fullscreen: false,
        });
    });

    // Initial render before showing so there is ZERO white flash!
    APP_CTX.with(|cell| {
        if let Some(ctx) = cell.borrow_mut().as_mut() {
            ctx.ui.render(&mut renderer);
        }
    });
    set_click_through(hwnd, true);
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }

    // Demand-driven 0%-idle-CPU / 240Hz-native GPU event loop!
    let frame_timer = HighResTimer::new();
    let mut last_frame = Instant::now();
    let mut msg = MSG::default();

    'main_loop: loop {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                    break 'main_loop;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        let mut should_sleep_idle = true;
        let mut sleep_us: u64 = 0;

        APP_CTX.with(|cell| {
            if let Some(ctx) = cell.borrow_mut().as_mut() {
                if ctx.pending_gpu_trim {
                    ctx.pending_gpu_trim = false;
                    renderer.trim_gpu_memory();
                    perf::trim_process_working_set();
                    ctx.ui.hardware.app_ram_mb = perf::read_app_ram_mb();
                }

                let scale = (ctx.dpi / 96.0).max(1.0);
                let target_pw = (CANVAS_W * scale).round() as u32;
                let target_ph = (CANVAS_H * scale).round() as u32;
                renderer.resize(target_pw, target_ph, ctx.dpi);

                let animating = ctx.ui.is_animating();
                if animating || ctx.ui.dirty {
                    let now = Instant::now();
                    let dt = now.duration_since(last_frame).as_secs_f32().clamp(0.001, 0.05);
                    last_frame = now;

                    let effects = ctx.ui.tick(dt);
                    apply_effects(ctx, effects);

                    if let Ok(mut g) = ctx.hit_capsule.lock() {
                        *g = ctx.ui.capsule_rect;
                    }

                    ctx.ui.render(&mut renderer);

                    // After rendering, re-check if we still need continuous frames
                    if ctx.ui.is_animating() {
                        should_sleep_idle = false;
                        let target_hz = perf::resolve_fps_target(
                            ctx.perf.detected_refresh_hz,
                            ctx.ui.config.target_fps,
                        );
                        // ALWAYS pace DirectComposition frames with HighResTimer because
                        // CreateSwapChainForComposition::Present(1, 0) returns asynchronously!
                        let frame_budget_us = ctx.ui.desired_frame_us(target_hz);
                        let spent_us = now.elapsed().as_micros() as u64;
                        sleep_us = frame_budget_us.saturating_sub(spent_us).max(1000);
                    }
                }
            }
        });

        unsafe {
            if should_sleep_idle {
                // ZERO CPU USAGE: block completely in kernel until a Win32 message arrives!
                let _ = MsgWaitForMultipleObjectsEx(
                    Some(&[]),
                    windows::Win32::System::Threading::INFINITE,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                );
                last_frame = Instant::now();
            } else if sleep_us >= 500 {
                if let Some(h) = frame_timer.raw_handle() {
                    if frame_timer.arm_us(sleep_us) {
                        let handles: [HANDLE; 1] = [h];
                        let _ = MsgWaitForMultipleObjectsEx(
                            Some(&handles),
                            50,
                            QS_ALLINPUT,
                            MWMO_INPUTAVAILABLE,
                        );
                    }
                }
            }
        }
    }

    running.store(false, Ordering::Relaxed);
    APP_CTX.with(|cell| {
        *cell.borrow_mut() = None;
    });
}
