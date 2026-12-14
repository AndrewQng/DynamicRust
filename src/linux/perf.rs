use crate::config::AppConfig;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct HardwareProfile {
    pub detected_refresh_hz: u32,
    #[allow(dead_code)]
    pub effective_fps_target: u32,
    #[allow(dead_code)]
    pub effective_hit_test_hz: u32,
    #[allow(dead_code)]
    pub cpu_cores: u32,
    #[allow(dead_code)]
    pub total_ram_gb: f32,
    pub app_ram_mb: f32,
}

pub struct PerfState {
    pub detected_refresh_hz: u32,
    pub hit_test_hz: Arc<AtomicU32>,
}

impl PerfState {
    pub fn new(cfg: &AppConfig) -> Self {
        let detected = detect_monitor_refresh_hz();
        let initial_hit_hz = resolve_hit_test_hz(detected, cfg.hit_test_hz, cfg.target_fps);
        Self {
            detected_refresh_hz: detected,
            hit_test_hz: Arc::new(AtomicU32::new(initial_hit_hz)),
        }
    }

    pub fn update_from_config(&self, cfg: &AppConfig) {
        let next_hz = resolve_hit_test_hz(self.detected_refresh_hz, cfg.hit_test_hz, cfg.target_fps);
        self.hit_test_hz.store(next_hz, Ordering::Relaxed);
    }

    pub fn profile(&self, cfg: &AppConfig) -> HardwareProfile {
        let (total_ram_gb, _) = read_system_memory_gb();
        let cpu_cores = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(4);

        HardwareProfile {
            detected_refresh_hz: self.detected_refresh_hz,
            effective_fps_target: resolve_fps_target(self.detected_refresh_hz, cfg.target_fps),
            effective_hit_test_hz: self.hit_test_hz.load(Ordering::Relaxed),
            cpu_cores,
            total_ram_gb,
            app_ram_mb: read_app_ram_mb(),
        }
    }
}

pub fn resolve_fps_target(detected_hz: u32, configured_target: u32) -> u32 {
    if configured_target == 0 {
        detected_hz.clamp(60, 500)
    } else {
        configured_target.clamp(30, 500)
    }
}

pub fn resolve_hit_test_hz(detected_hz: u32, configured_hit_hz: u32, configured_fps: u32) -> u32 {
    if configured_hit_hz > 0 {
        return configured_hit_hz.clamp(30, 500);
    }
    resolve_fps_target(detected_hz, configured_fps).clamp(60, 360)
}

/// Best-effort monitor refresh rate detection on Linux (updated dynamically by Wayland `wl_output`
/// or X11 RandR once the display backend connects).
pub fn detect_monitor_refresh_hz() -> u32 {
    if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
        let mut best = 0u32;
        for entry in entries.flatten() {
            let modes = entry.path().join("modes");
            if let Ok(content) = std::fs::read_to_string(modes) {
                if let Some(first) = content.lines().next() {
                    if let Some((_, hz_str)) = first.split_once('@') {
                        if let Ok(hz) = hz_str.trim().parse::<u32>() {
                            best = best.max(hz);
                        }
                    }
                }
            }
        }
        if (30..=500).contains(&best) {
            return best;
        }
    }
    60
}

fn read_proc_stack<const N: usize>(path: &str, buf: &mut [u8; N]) -> Option<usize> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let n = f.read(buf).ok()?;
    Some(n)
}

pub fn read_system_memory_gb() -> (f32, f32) {
    let mut buf = [0u8; 512];
    let Some(n) = read_proc_stack("/proc/meminfo", &mut buf) else {
        return (16.0, 0.0);
    };
    let Ok(content) = std::str::from_utf8(&buf[..n]) else {
        return (16.0, 0.0);
    };
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            if total_kb > 0 {
                break;
            }
        }
    }
    if total_kb == 0 {
        return (16.0, 0.0);
    }
    let used_kb = total_kb.saturating_sub(avail_kb);
    let total_gb = total_kb as f32 / (1024.0 * 1024.0);
    let used_gb = used_kb as f32 / (1024.0 * 1024.0);
    (
        (total_gb * 10.0).round() / 10.0,
        (used_gb * 10.0).round() / 10.0,
    )
}

pub fn read_app_ram_mb() -> f32 {
    let mut buf = [0u8; 128];
    let Some(n) = read_proc_stack("/proc/self/statm", &mut buf) else {
        return 0.0;
    };
    let Ok(statm) = std::str::from_utf8(&buf[..n]) else {
        return 0.0;
    };
    let rss_pages: u64 = statm
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(4096) as u64;
    let mb = (rss_pages * page_size) as f32 / (1024.0 * 1024.0);
    (mb * 10.0).round() / 10.0
}

pub fn trim_process_working_set() {
    #[cfg(target_env = "gnu")]
    unsafe {
        extern "C" {
            fn malloc_trim(pad: usize) -> libc::c_int;
        }
        let _ = malloc_trim(0);
    }
}
