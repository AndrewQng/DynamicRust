#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod backdrop;
mod config;
mod i18n;
mod media;
mod perf;
mod renderer;
mod system;
mod tray;
mod ui;

use audio::VolumeState;
use config::AppConfig;
use media::MediaController;
use perf::{HighResTimer, PerfState};
use renderer::NativeRenderer;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use system::SystemController;
use tray::{TrayIcon, CMD_OPEN_STUDIO, CMD_QUIT, CMD_TOGGLE_VISIBLE, CMD_TRIM_RAM};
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
    PM_REMOVE, QS_ALLINPUT, SM_CXSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SW_HIDE, SW_SHOWNOACTIVATE, WDA_NONE, WM_APP, WM_CHAR, WM_COMMAND, WM_DESTROY, WM_DPICHANGED,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEWHEEL, WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMER,
    WNDCLASSEXW, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const WM_APP_MEDIA: u32 = WM_APP + 1;
const WM_APP_VOLUME: u32 = WM_APP + 2;
const WM_APP_STATS: u32 = WM_APP + 3;
const WM_APP_HOVER: u32 = WM_APP + 4;
const WM_APP_TRAY: u32 = WM_APP + 5;

const TIMER_CLOCK_ID: usize = 1;
const TIMER_STUDIO_HW_ID: usize = 2;

struct AppContext {
    hwnd: HWND,
    dpi: f32,
    ui: UiState,
    perf: PerfState,
    media_ctrl: MediaController,
    sys_ctrl: SystemController,
    volume_latest: Arc<Mutex<VolumeState>>,
    hit_capsule: Arc<Mutex<RectF>>,
    tray: TrayIcon,
    visible: bool,
}

thread_local! {
    static APP_CTX: RefCell<Option<AppContext>> = const { RefCell::new(None) };
}

fn get_primary_monitor_size() -> (i32, i32) {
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
                return (w, h);
            }
        }
        (GetSystemMetrics(SM_CXSCREEN).max(1280), 1080)
    }
}

fn position_window(hwnd: HWND, cfg: &AppConfig, dpi: f32) -> (u32, u32) {
    let scale = (dpi / 96.0).max(1.0);
    let phys_w = (CANVAS_W * scale).round() as i32;
    let phys_h = (CANVAS_H * scale).round() as i32;
    let (screen_w, _) = get_primary_monitor_size();

    let top_px = (cfg.top_offset as f32 * scale).round() as i32;
    let horiz_px = (cfg.horizontal_offset as f32 * scale).round() as i32;
    let margin_px = (12.0 * scale).round() as i32;

    let base_x = match cfg.dock_position.as_str() {
        "top-left" => margin_px,
        "top-right" => screen_w - phys_w - margin_px,
        _ => (screen_w - phys_w) / 2,
    };
    let final_x = (base_x + horiz_px).clamp(-phys_w / 2, screen_w - 80);
    let final_y = top_px.max(0);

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
    (phys_w as u32, phys_h as u32)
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
                if ctx.ui.config.show_sys_stats && !prev_sys {
                    let _ = ctx.sys_ctrl.refresh_tx.send(());
                }
            }
            UiEffect::RepositionWindow => {
                position_window(ctx.hwnd, &ctx.ui.config, ctx.dpi);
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
            UiEffect::TrimRam => {
                perf::trim_process_working_set();
                ctx.ui.hardware.app_ram_mb = perf::read_app_ram_mb();
            }
            UiEffect::ResetConfig => {
                let def = AppConfig::default();
                let _ = config::save_config(&def);
                ctx.ui.config = def;
                ctx.perf.update_from_config(&ctx.ui.config);
                ctx.ui.hardware = ctx.perf.profile(&ctx.ui.config);
                position_window(ctx.hwnd, &ctx.ui.config, ctx.dpi);
            }
        }
    }
}

fn start_adaptive_hit_test(
    hwnd_raw: isize,
    hit_capsule: Arc<Mutex<RectF>>,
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
                active_us.max(12_000)
            } else if idle_ms < 220 {
                22_000
            } else {
                65_000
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
                    let eff = ctx.ui.on_mouse_down(x, y);
                    apply_effects(ctx, eff);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            APP_CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    let (x, _) = mouse_xy(lparam, ctx.dpi);
                    let eff = ctx.ui.on_mouse_up(x);
                    apply_effects(ctx, eff);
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
                        if !ctx.visible {
                            let _ = ShowWindow(ctx.hwnd, SW_SHOWNOACTIVATE);
                            ctx.visible = true;
                        }
                        ctx.ui.expanded = !ctx.ui.expanded;
                        if !ctx.ui.expanded {
                            ctx.ui.settings_open = false;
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
                            if !ctx.visible {
                                let _ = ShowWindow(ctx.hwnd, SW_SHOWNOACTIVATE);
                                ctx.visible = true;
                            }
                            ctx.ui.expanded = true;
                            ctx.ui.settings_open = true;
                            ctx.ui.hardware = ctx.perf.profile(&ctx.ui.config);
                            ctx.ui.dirty = true;
                        }
                    });
                }
                CMD_TRIM_RAM => {
                    APP_CTX.with(|cell| {
                        if let Some(ctx) = cell.borrow_mut().as_mut() {
                            perf::trim_process_working_set();
                            ctx.ui.hardware.app_ram_mb = perf::read_app_ram_mb();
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
                        position_window(ctx.hwnd, &ctx.ui.config, ctx.dpi);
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

    let initial_cfg = config::load_config();
    let perf_state = PerfState::new(&initial_cfg);
    let hw_profile = perf_state.profile(&initial_cfg);
    let hit_hz_ref = perf_state.hit_test_hz.clone();

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let class_name = w!("DynamicRustNativeIsland");

    unsafe {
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
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd, WDA_NONE);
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

    let (phys_w, phys_h) = position_window(hwnd, &initial_cfg, dpi);
    let mut renderer = NativeRenderer::new(hwnd, phys_w, phys_h, dpi)
        .expect("Failed to initialize Direct2D/DirectComposition GPU renderer");

    // Start background native services
    let hwnd_raw = hwnd.0 as isize;
    let media_ctrl = media::start_media_service(hwnd_raw, WM_APP_MEDIA);
    let sys_ctrl = system::start_system_monitor(hwnd_raw, WM_APP_STATS, initial_cfg.show_sys_stats);
    let volume_latest = Arc::new(Mutex::new(audio::get_volume().unwrap_or_default()));
    audio::start_volume_monitor(hwnd_raw, WM_APP_VOLUME, volume_latest.clone());

    let ui_state = UiState::new(initial_cfg.clone(), hw_profile);
    let hit_capsule = Arc::new(Mutex::new(ui_state.capsule_rect));
    let running = Arc::new(AtomicBool::new(true));

    start_adaptive_hit_test(hwnd_raw, hit_capsule.clone(), hit_hz_ref, running.clone());
    let tray_icon = TrayIcon::new(hwnd, WM_APP_TRAY);

    unsafe {
        let _ = SetTimer(hwnd, TIMER_CLOCK_ID, 15_000, None);
        let _ = SetTimer(hwnd, TIMER_STUDIO_HW_ID, 2_000, None);
    }

    APP_CTX.with(|cell| {
        *cell.borrow_mut() = Some(AppContext {
            hwnd,
            dpi,
            ui: ui_state,
            perf: perf_state,
            media_ctrl,
            sys_ctrl,
            volume_latest,
            hit_capsule: hit_capsule.clone(),
            tray: tray_icon,
            visible: true,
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

    // Reclaim startup working set after 3.5 seconds so RAM sits at minimal footprint
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(3500));
        perf::trim_process_working_set();
    });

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
