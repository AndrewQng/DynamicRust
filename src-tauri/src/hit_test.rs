use crate::perf::HighResTimer;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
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
                x: 180.0,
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

#[derive(Clone, Copy)]
struct CachedWinGeom {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    scale: f64,
    visible: bool,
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

/// Adaptive High-Hz Hit-Test Loop (60Hz -> 144Hz / 240Hz / 360Hz+):
/// - Uses Win32 `CreateWaitableTimerExW(HIGH_RESOLUTION)` for sub-ms precision without global timer drain.
/// - Runs at full target Hz (e.g. 240Hz = 4.16ms) when cursor is hovering or within 160px of Island/Dock.
/// - Steps down to 45Hz when cursor is far away (e.g. mid-screen gaming) and 16Hz when stationary -> ~0% CPU!
/// - Caches window geometry & hit-rects locally to avoid per-tick lock/Win32 churn.
pub fn start_hit_test_loop(
    app: AppHandle,
    windows_map: Arc<Mutex<HashMap<String, Vec<HitRect>>>>,
    dirty: Arc<AtomicBool>,
    target_hz: Arc<AtomicU32>,
) {
    std::thread::spawn(move || {
        let timer = HighResTimer::new();
        let labels = ["island", "dock"];
        let mut ignore_state: [Option<bool>; 2] = [None, None];
        let mut geom_cache: [Option<CachedWinGeom>; 2] = [None, None];
        let mut rect_cache: [Vec<HitRect>; 2] = [Vec::new(), Vec::new()];

        let mut last_cursor: Option<(i32, i32)> = None;
        let mut last_move_at = Instant::now();
        let mut last_geom_refresh = Instant::now() - std::time::Duration::from_secs(2);

        loop {
            let hz = target_hz.load(Ordering::Relaxed).clamp(30, 500) as u64;
            let active_sleep_us = (1_000_000 / hz).max(1800);

            let Some((cx, cy)) = cursor_pos() else {
                timer.sleep_us(20_000);
                continue;
            };

            let was_dirty = dirty.swap(false, Ordering::Relaxed);
            let moved = last_cursor != Some((cx, cy));
            if moved {
                last_cursor = Some((cx, cy));
                last_move_at = Instant::now();
            }

            let now = Instant::now();
            let need_geom_refresh =
                was_dirty || now.duration_since(last_geom_refresh).as_millis() >= 400;

            if was_dirty {
                if let Ok(guard) = windows_map.lock() {
                    for (i, label) in labels.iter().enumerate() {
                        rect_cache[i] = guard.get(*label).cloned().unwrap_or_default();
                    }
                }
            }

            if need_geom_refresh {
                last_geom_refresh = now;
                for (i, label) in labels.iter().enumerate() {
                    if let Some(window) = app.get_webview_window(label) {
                        let visible = window.is_visible().unwrap_or(false);
                        if visible {
                            if let (Ok(pos), Ok(size)) =
                                (window.outer_position(), window.outer_size())
                            {
                                let scale = window.scale_factor().unwrap_or(1.0);
                                geom_cache[i] = Some(CachedWinGeom {
                                    x: pos.x,
                                    y: pos.y,
                                    w: size.width as i32,
                                    h: size.height as i32,
                                    scale,
                                    visible: true,
                                });
                            }
                        } else {
                            geom_cache[i] = None;
                            ignore_state[i] = None;
                        }
                    } else {
                        geom_cache[i] = None;
                        ignore_state[i] = None;
                    }
                }
            }

            let mut near_any_overlay = false;
            let mut inside_any_overlay = false;

            if moved || was_dirty {
                for (i, label) in labels.iter().enumerate() {
                    let Some(geom) = geom_cache[i] else {
                        continue;
                    };
                    if !geom.visible {
                        continue;
                    }

                    // Fast proximity halo test (160 physical px around window bounds)
                    let halo = (160.0 * geom.scale) as i32;
                    let in_halo = cx >= (geom.x - halo)
                        && cx <= (geom.x + geom.w + halo)
                        && cy >= (geom.y - halo)
                        && cy <= (geom.y + geom.h + halo);
                    if in_halo {
                        near_any_overlay = true;
                    }

                    let local_x = (cx - geom.x) as f64 / geom.scale;
                    let local_y = (cy - geom.y) as f64 / geom.scale;

                    let hit = rect_cache[i].iter().any(|r| {
                        let pad = if *label == "island" { 2.0 } else { 6.0 };
                        local_x >= (r.x - pad)
                            && local_x <= (r.x + r.width + pad)
                            && local_y >= (r.y - pad)
                            && local_y <= (r.y + r.height + pad)
                    });

                    if hit {
                        inside_any_overlay = true;
                    }

                    let should_ignore = !hit;
                    if ignore_state[i] != Some(should_ignore) {
                        if let Some(window) = app.get_webview_window(label) {
                            if crate::backdrop::set_click_through(&window, should_ignore) {
                                ignore_state[i] = Some(should_ignore);
                                if *label == "island" && should_ignore {
                                    let _ = app.emit("island-mouse-left", ());
                                }
                            }
                        }
                    }
                }
            } else {
                // Still check proximity so stationary cursor over/near overlay wakes fast on micro-moves
                for geom in geom_cache.iter().flatten() {
                    let halo = (160.0 * geom.scale) as i32;
                    if cx >= (geom.x - halo)
                        && cx <= (geom.x + geom.w + halo)
                        && cy >= (geom.y - halo)
                        && cy <= (geom.y + geom.h + halo)
                    {
                        near_any_overlay = true;
                        break;
                    }
                }
            }

            let idle_ms = now.duration_since(last_move_at).as_millis();
            let sleep_us = if inside_any_overlay || (near_any_overlay && idle_ms < 250) {
                active_sleep_us
            } else if near_any_overlay {
                // Resting near edge: stay snappy (~90Hz)
                active_sleep_us.max(11_000)
            } else if idle_ms < 220 {
                // Moving far away (e.g. gaming center screen): ~50Hz
                20_000
            } else {
                // Cursor completely idle away from overlay: ~18Hz (~0% CPU)
                55_000
            };

            timer.sleep_us(sleep_us);
        }
    });
}
