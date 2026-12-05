use crate::config::AppConfig;
use tauri::{PhysicalPosition, WebviewWindow};

#[cfg(windows)]
pub fn configure_overlay_window(window: &WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowDisplayAffinity, SetWindowLongW, GWL_EXSTYLE,
        WDA_EXCLUDEFROMCAPTURE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    };

    if let Ok(raw_hwnd) = window.hwnd() {
        let hwnd = HWND(raw_hwnd.0);
        unsafe {
            // Exclude our own overlay from screen capture so live backdrop refraction
            // sees right through the glass pill with zero feedback loop!
            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);

            // Hide from Alt+Tab / Taskbar and prevent stealing focus on hover/popup
            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let next_style =
                ex_style | (WS_EX_TOOLWINDOW.0 as i32) | (WS_EX_TOPMOST.0 as i32) | (WS_EX_NOACTIVATE.0 as i32);
            SetWindowLongW(hwnd, GWL_EXSTYLE, next_style);
        }
    }
}

#[cfg(not(windows))]
pub fn configure_overlay_window(_window: &WebviewWindow) {}

#[cfg(windows)]
pub fn set_window_focusable(window: &WebviewWindow, focusable: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, GWL_EXSTYLE, WS_EX_NOACTIVATE,
    };

    if let Ok(raw_hwnd) = window.hwnd() {
        let hwnd = HWND(raw_hwnd.0);
        unsafe {
            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let next_style = if focusable {
                ex_style & !(WS_EX_NOACTIVATE.0 as i32)
            } else {
                ex_style | (WS_EX_NOACTIVATE.0 as i32)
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
    let win_size = window.outer_size().unwrap_or(tauri::PhysicalSize {
        width: (560.0 * scale) as u32,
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

    let final_x = (base_x + horiz_px).clamp(-((win_size.width as i32) / 2), screen.width as i32 - 80);
    let final_y = top_px.max(0);

    let _ = window.set_position(PhysicalPosition::new(final_x, final_y));
}

/// Captures the exact physical desktop region behind our overlay window,
/// downscaled to (target_w x target_h) RGBA bytes for ultra-fast GPU Liquid Glass refraction & blur.
#[cfg(windows)]
pub fn capture_window_backdrop(
    window: &WebviewWindow,
    target_w: u32,
    target_h: u32,
) -> Result<Vec<u8>, String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
        ReleaseDC, SelectObject, SetStretchBltMode, StretchBlt, BITMAPINFO, BITMAPINFOHEADER,
        BI_RGB, DIB_RGB_COLORS, HALFTONE, SRCCOPY,
    };

    let pos = window.outer_position().map_err(|e| e.to_string())?;
    let size = window.outer_size().map_err(|e| e.to_string())?;

    let tw = target_w.clamp(32, 360) as i32;
    let th = target_h.clamp(32, 360) as i32;
    let sw = (size.width as i32).max(1);
    let sh = (size.height as i32).max(1);

    unsafe {
        let screen_dc = GetDC(HWND::default());
        if screen_dc.is_invalid() {
            return Err("GetDC failed".to_string());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_invalid() {
            ReleaseDC(HWND::default(), screen_dc);
            return Err("CreateCompatibleDC failed".to_string());
        }
        let bmp = CreateCompatibleBitmap(screen_dc, tw, th);
        if bmp.is_invalid() {
            let _ = DeleteDC(mem_dc);
            ReleaseDC(HWND::default(), screen_dc);
            return Err("CreateCompatibleBitmap failed".to_string());
        }

        let old = SelectObject(mem_dc, bmp);
        let _ = SetStretchBltMode(mem_dc, HALFTONE);
        let ok = StretchBlt(
            mem_dc,
            0,
            0,
            tw,
            th,
            screen_dc,
            pos.x,
            pos.y,
            sw,
            sh,
            SRCCOPY,
        );

        let mut buf = vec![0u8; (tw * th * 4) as usize];
        if ok.as_bool() {
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: tw,
                    biHeight: -th, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            GetDIBits(
                mem_dc,
                bmp,
                0,
                th as u32,
                Some(buf.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );

            // Convert BGRA -> RGBA (and force alpha = 255)
            for px in buf.chunks_exact_mut(4) {
                px.swap(0, 2);
                px[3] = 255;
            }
        }

        SelectObject(mem_dc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem_dc);
        ReleaseDC(HWND::default(), screen_dc);

        Ok(buf)
    }
}

#[cfg(not(windows))]
pub fn capture_window_backdrop(
    _window: &WebviewWindow,
    target_w: u32,
    target_h: u32,
) -> Result<Vec<u8>, String> {
    Ok(vec![30u8; (target_w * target_h * 4) as usize])
}
