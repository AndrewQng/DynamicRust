use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Default for HitRect {
    fn default() -> Self {
        Self {
            x: 140.0,
            y: 4.0,
            width: 280.0,
            height: 48.0,
        }
    }
}

pub struct HitTestState {
    pub rects: Arc<Mutex<Vec<HitRect>>>,
}

impl HitTestState {
    pub fn new() -> Self {
        Self {
            rects: Arc::new(Mutex::new(vec![HitRect::default()])),
        }
    }
}

#[cfg(windows)]
fn cursor_pos() -> Option<(i32, i32)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_ok() {
            return Some((pt.x, pt.y));
        }
    }
    None
}

#[cfg(not(windows))]
fn cursor_pos() -> Option<(i32, i32)> {
    None
}

/// Polls cursor position at ~40Hz and toggles `set_ignore_cursor_events`
/// so transparent areas around the Liquid Glass pill are 100% click-through!
pub fn start_hit_test_loop(app: AppHandle, rects: Arc<Mutex<Vec<HitRect>>>) {
    std::thread::spawn(move || {
        let mut currently_ignoring = false;
        loop {
            std::thread::sleep(Duration::from_millis(24));

            let Some(window) = app.get_webview_window("island") else {
                continue;
            };
            let Some((cx, cy)) = cursor_pos() else {
                continue;
            };
            let Ok(win_pos) = window.outer_position() else {
                continue;
            };
            let scale = window.scale_factor().unwrap_or(1.0);
            let local_x = (cx - win_pos.x) as f64 / scale;
            let local_y = (cy - win_pos.y) as f64 / scale;

            let hit = if let Ok(guard) = rects.lock() {
                guard.iter().any(|r| {
                    let pad = 6.0;
                    local_x >= (r.x - pad)
                        && local_x <= (r.x + r.width + pad)
                        && local_y >= (r.y - pad)
                        && local_y <= (r.y + r.height + pad)
                })
            } else {
                false
            };

            let should_ignore = !hit;
            if should_ignore != currently_ignoring {
                if window.set_ignore_cursor_events(should_ignore).is_ok() {
                    currently_ignoring = should_ignore;
                }
            }
        }
    });
}
