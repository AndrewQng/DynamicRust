use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub struct HitTestState {
    pub windows: Arc<Mutex<HashMap<String, Vec<HitRect>>>>,
    pub dirty: Arc<AtomicBool>,
}

impl HitTestState {
    pub fn new() -> Self {
        let mut map = HashMap::new();
        map.insert(
            "island".to_string(),
            vec![HitRect {
                x: 130.0,
                y: 4.0,
                width: 280.0,
                height: 48.0,
            }],
        );
        map.insert(
            "dock".to_string(),
            vec![HitRect {
                x: 240.0,
                y: 48.0,
                width: 700.0,
                height: 80.0,
            }],
        );
        Self {
            windows: Arc::new(Mutex::new(map)),
            dirty: Arc::new(AtomicBool::new(true)),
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

/// Delta-triggered 60Hz hit-test loop: skips all work when cursor hasn't moved (0% idle CPU),
/// and unlocks mouse clicks within <=16ms the instant the cursor touches the Island or Taskbar!
pub fn start_hit_test_loop(
    app: AppHandle,
    windows_map: Arc<Mutex<HashMap<String, Vec<HitRect>>>>,
    dirty: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let mut ignore_state: HashMap<String, bool> = HashMap::new();
        let mut last_cursor: Option<(i32, i32)> = None;
        let labels = ["island", "dock"];

        loop {
            std::thread::sleep(Duration::from_millis(16));

            let Some((cx, cy)) = cursor_pos() else {
                continue;
            };
            let was_dirty = dirty.swap(false, Ordering::Relaxed);
            if !was_dirty && last_cursor == Some((cx, cy)) {
                continue;
            }
            last_cursor = Some((cx, cy));

            let snapshot = match windows_map.lock() {
                Ok(g) => g.clone(),
                Err(_) => continue,
            };

            for label in labels {
                let Some(window) = app.get_webview_window(label) else {
                    continue;
                };
                if !window.is_visible().unwrap_or(false) {
                    continue;
                }
                let Ok(win_pos) = window.outer_position() else {
                    continue;
                };
                let scale = window.scale_factor().unwrap_or(1.0);
                let local_x = (cx - win_pos.x) as f64 / scale;
                let local_y = (cy - win_pos.y) as f64 / scale;

                let hit = snapshot
                    .get(label)
                    .map(|rects| {
                        rects.iter().any(|r| {
                            let pad = 8.0;
                            local_x >= (r.x - pad)
                                && local_x <= (r.x + r.width + pad)
                                && local_y >= (r.y - pad)
                                && local_y <= (r.y + r.height + pad)
                        })
                    })
                    .unwrap_or(false);

                let should_ignore = !hit;
                let prev = ignore_state.get(label).copied().unwrap_or(false);
                if should_ignore != prev {
                    if crate::backdrop::set_click_through(&window, should_ignore) {
                        ignore_state.insert(label.to_string(), should_ignore);
                        // Guarantee reliable auto-collapse even on fast mouse flicks
                        if label == "island" && should_ignore {
                            let _ = app.emit("island-mouse-left", ());
                        }
                    }
                }
            }
        }
    });
}
