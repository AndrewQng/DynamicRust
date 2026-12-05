use crate::config::AppConfig;
use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow};

/// Forces Win32 overlay styles (`WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE`)
/// and explicitly strips `WS_EX_APPWINDOW` + calls `DeleteTab` via `set_skip_taskbar(true)`.
#[cfg(windows)]
pub fn configure_overlay_window(window: &WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowDisplayAffinity, SetWindowLongW, SetWindowPos, GWL_EXSTYLE,
        HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WDA_NONE,
        WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    };

    if let Ok(raw_hwnd) = window.hwnd() {
        let hwnd = HWND(raw_hwnd.0);
        unsafe {
            // Allow Discord livestream, OBS & screenshots
            let _ = SetWindowDisplayAffinity(hwnd, WDA_NONE);

            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let next_style = (ex_style & !(WS_EX_APPWINDOW.0 as i32))
                | (WS_EX_TOOLWINDOW.0 as i32)
                | (WS_EX_TOPMOST.0 as i32)
                | (WS_EX_NOACTIVATE.0 as i32);
            SetWindowLongW(hwnd, GWL_EXSTYLE, next_style);

            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    let _ = window.set_skip_taskbar(true);
}

#[cfg(not(windows))]
pub fn configure_overlay_window(_window: &WebviewWindow) {}

/// Shows an overlay window and immediately re-applies `WS_EX_TOOLWINDOW` + `DeleteTab`
/// because `tao`'s `show()` rebuilds `GWL_EXSTYLE` with `WS_EX_APPWINDOW`.
pub fn show_overlay_window(window: &WebviewWindow) {
    let _ = window.show();
    configure_overlay_window(window);

    let win_clone = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(120));
        configure_overlay_window(&win_clone);
    });
}

/// Directly toggles Win32 click-through (`WS_EX_TRANSPARENT | WS_EX_LAYERED`) WITHOUT
/// calling `tao::Window::set_ignore_cursor_events`, which overwrites `GWL_EXSTYLE` and
/// re-adds `WS_EX_APPWINDOW` (causing the ghost Windows Taskbar icon!).
#[cfg(windows)]
pub fn set_click_through(window: &WebviewWindow, ignore: bool) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, GWL_EXSTYLE, WS_EX_APPWINDOW, WS_EX_LAYERED,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    if let Ok(raw_hwnd) = window.hwnd() {
        let hwnd = HWND(raw_hwnd.0);
        unsafe {
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let base = (ex & !(WS_EX_APPWINDOW.0 as i32))
                | (WS_EX_TOOLWINDOW.0 as i32)
                | (WS_EX_TOPMOST.0 as i32);
            let next = if ignore {
                base | (WS_EX_TRANSPARENT.0 as i32) | (WS_EX_LAYERED.0 as i32)
            } else {
                base & !((WS_EX_TRANSPARENT.0 as i32) | (WS_EX_LAYERED.0 as i32))
            };
            SetWindowLongW(hwnd, GWL_EXSTYLE, next);
            return true;
        }
    }
    false
}

#[cfg(not(windows))]
pub fn set_click_through(window: &WebviewWindow, ignore: bool) -> bool {
    window.set_ignore_cursor_events(ignore).is_ok()
}

#[cfg(windows)]
pub fn set_window_focusable(window: &WebviewWindow, focusable: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, GWL_EXSTYLE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW,
    };

    if let Ok(raw_hwnd) = window.hwnd() {
        let hwnd = HWND(raw_hwnd.0);
        unsafe {
            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let cleaned = (ex_style & !(WS_EX_APPWINDOW.0 as i32)) | (WS_EX_TOOLWINDOW.0 as i32);
            let next_style = if focusable {
                cleaned & !(WS_EX_NOACTIVATE.0 as i32)
            } else {
                cleaned | (WS_EX_NOACTIVATE.0 as i32)
            };
            SetWindowLongW(hwnd, GWL_EXSTYLE, next_style);
        }
        if focusable {
            let _ = window.set_focus();
        }
    }
}

#[cfg(not(windows))]
pub fn set_window_focusable(_window: &WebviewWindow, _focusable: bool) {}

pub fn position_island_window(window: &WebviewWindow, cfg: &AppConfig) {
    let Ok(Some(monitor)) = window.primary_monitor() else {
        return;
    };
    let screen = monitor.size();
    let scale = monitor.scale_factor();
    let win_size = window.outer_size().unwrap_or(PhysicalSize {
        width: (540.0 * scale) as u32,
        height: (540.0 * scale) as u32,
    });

    let top_px = (cfg.top_offset as f64 * scale).round() as i32;
    let horiz_px = (cfg.horizontal_offset as f64 * scale).round() as i32;
    let margin_px = (18.0 * scale).round() as i32;

    let base_x = match cfg.dock_position.as_str() {
        "top-left" => margin_px,
        "top-right" => (screen.width as i32) - (win_size.width as i32) - margin_px,
        _ => ((screen.width as i32) - (win_size.width as i32)) / 2,
    };

    let final_x =
        (base_x + horiz_px).clamp(-((win_size.width as i32) / 2), screen.width as i32 - 80);
    let final_y = top_px.max(0);

    let _ = window.set_position(PhysicalPosition::new(final_x, final_y));
}

pub fn position_dock_window(window: &WebviewWindow, cfg: &AppConfig) {
    let Ok(Some(monitor)) = window.primary_monitor() else {
        return;
    };
    let screen = monitor.size();
    let scale = monitor.scale_factor();

    let desired_w = screen.width.saturating_sub((16.0 * scale).round() as u32).max(600);
    let max_h = screen.height.saturating_sub((88.0 * scale).round() as u32).max(400);
    let desired_h = ((640.0 * scale).round() as u32).min(max_h);
    let _ = window.set_size(PhysicalSize::new(desired_w, desired_h));

    let bottom_px = (cfg.dock_bottom_offset as f64 * scale).round() as i32;
    let x = ((screen.width as i32) - (desired_w as i32)) / 2;
    let y = ((screen.height as i32) - (desired_h as i32) - bottom_px).max(0);

    let _ = window.set_position(PhysicalPosition::new(x, y));
}
