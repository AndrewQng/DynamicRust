use crate::config::AppConfig;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use tauri::WebviewWindow;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareProfile {
    pub detected_refresh_hz: u32,
    pub effective_fps_target: u32,
    pub effective_hit_test_hz: u32,
    pub cpu_cores: u32,
    pub total_ram_gb: f32,
    pub app_ram_mb: f32,
    pub recommended_memory_mode: String,
    pub webview_args_active: String,
}

pub struct PerfState {
    pub detected_refresh_hz: u32,
    pub hit_test_hz: Arc<AtomicU32>,
    pub shared_browser_args: String,
}

impl PerfState {
    pub fn new(cfg: &AppConfig) -> Self {
        let detected = detect_monitor_refresh_hz();
        let initial_hit_hz = resolve_hit_test_hz(detected, cfg.hit_test_hz, cfg.target_fps);
        let shared_browser_args = build_webview2_args(cfg, detected);
        Self {
            detected_refresh_hz: detected,
            hit_test_hz: Arc::new(AtomicU32::new(initial_hit_hz)),
            shared_browser_args,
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
        let recommended_memory_mode = if total_ram_gb <= 8.5 {
            "ultra-low".to_string()
        } else if total_ram_gb <= 16.5 {
            "ultra-low".to_string()
        } else {
            "balanced".to_string()
        };

        HardwareProfile {
            detected_refresh_hz: self.detected_refresh_hz,
            effective_fps_target: resolve_fps_target(self.detected_refresh_hz, cfg.target_fps),
            effective_hit_test_hz: self.hit_test_hz.load(Ordering::Relaxed),
            cpu_cores,
            total_ram_gb,
            app_ram_mb: read_app_ram_mb(),
            recommended_memory_mode,
            webview_args_active: self.shared_browser_args.clone(),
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
    let base = resolve_fps_target(detected_hz, configured_fps);
    // Match native monitor refresh rate up to 360Hz for buttery zero-lag hover/click-through
    base.clamp(60, 360)
}

/// Builds a single deterministic set of WebView2 Chromium flags shared across ALL windows
/// (prevents WebView2 multi-window deadlock on shared UserDataFolder).
pub fn build_webview2_args(cfg: &AppConfig, detected_hz: u32) -> String {
    let heap_mb: u32 = match cfg.memory_mode.as_str() {
        "ultra-low" => 48,
        "performance" => 128,
        _ => 72,
    };

    let mut args = vec![
        // Preserve wry defaults + disable unused Edge/WebView2 background features to save RAM
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,msWebView2EnableTrackingPrevention,msWebView2EnableShoppingFeatures,msWebView2EnableFamilySafety,CalculateNativeWinOcclusion".to_string(),
        // Never throttle animations/RAF when transparent overlay is unfocused or over games
        "--disable-background-timer-throttling".to_string(),
        "--disable-renderer-backgrounding".to_string(),
        "--disable-backgrounding-occluded-windows".to_string(),
        // Hardware GPU compositing for native 144Hz/240Hz/360Hz DirectComposition
        "--enable-gpu-rasterization".to_string(),
        "--enable-zero-copy".to_string(),
        // Minimize WebView2 disk/media cache & background service RAM
        "--disk-cache-size=1".to_string(),
        "--media-cache-size=1".to_string(),
        "--disable-component-update".to_string(),
        "--disable-background-networking".to_string(),
        "--disable-sync".to_string(),
        "--disable-default-apps".to_string(),
        format!("--js-flags=--max-old-space-size={heap_mb}"),
    ];

    if cfg.memory_mode != "performance" {
        args.push("--renderer-process-limit=1".to_string());
    }

    if cfg.uncap_fps || (cfg.target_fps > 0 && cfg.target_fps > detected_hz) {
        args.push("--disable-frame-rate-limit".to_string());
        args.push("--disable-gpu-vsync".to_string());
    }

    args.join(" ")
}

/// Detects the primary monitor's native refresh rate using DWM composition timing + GDI EnumDisplaySettingsW.
#[cfg(windows)]
pub fn detect_monitor_refresh_hz() -> u32 {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS,
    };

    let mut gdi_hz: u32 = 0;
    unsafe {
        let mut dm = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        if EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut dm).as_bool() {
            if dm.dmDisplayFrequency >= 30 && dm.dmDisplayFrequency <= 1000 {
                gdi_hz = dm.dmDisplayFrequency;
            }
        }
    }

    let mut dwm_hz: u32 = 0;
    unsafe {
        let mut info = DWM_TIMING_INFO {
            cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
            ..Default::default()
        };
        if DwmGetCompositionTimingInfo(HWND::default(), &mut info).is_ok()
            && info.rateRefresh.uiDenominator > 0
        {
            let hz = (info.rateRefresh.uiNumerator as f64
                / info.rateRefresh.uiDenominator as f64)
                .round() as u32;
            if (30..=1000).contains(&hz) {
                dwm_hz = hz;
            }
        }
    }

    let best = gdi_hz.max(dwm_hz);
    if best >= 30 {
        best
    } else {
        60
    }
}

#[cfg(not(windows))]
pub fn detect_monitor_refresh_hz() -> u32 {
    60
}

#[cfg(windows)]
pub fn read_system_memory_gb() -> (f32, f32) {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    unsafe {
        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut mem).is_ok() && mem.ullTotalPhys > 0 {
            let gb = 1024.0 * 1024.0 * 1024.0;
            let total = ((mem.ullTotalPhys as f64 / gb) * 10.0).round() as f32 / 10.0;
            let used = (((mem.ullTotalPhys.saturating_sub(mem.ullAvailPhys)) as f64 / gb) * 10.0)
                .round() as f32
                / 10.0;
            return (total, used);
        }
    }
    (0.0, 0.0)
}

#[cfg(not(windows))]
pub fn read_system_memory_gb() -> (f32, f32) {
    (0.0, 0.0)
}

#[cfg(windows)]
pub fn read_app_ram_mb() -> f32 {
    use windows::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let mut pmc = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        if K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut pmc,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
        .as_bool()
        {
            let mb = pmc.WorkingSetSize as f64 / (1024.0 * 1024.0);
            return ((mb * 10.0).round() as f32) / 10.0;
        }
    }
    0.0
}

#[cfg(not(windows))]
pub fn read_app_ram_mb() -> f32 {
    0.0
}

/// Releases unused working set pages of the Rust host process back to Windows immediately.
#[cfg(windows)]
pub fn trim_process_working_set() {
    use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    use windows::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}

#[cfg(not(windows))]
pub fn trim_process_working_set() {}

/// Uses WebView2's native `ICoreWebView2_19::SetMemoryUsageTargetLevel` to keep Chromium's
/// V8 heap & Blink caches minimal when idle or in ultra-low RAM mode.
#[cfg(windows)]
pub fn apply_webview_memory_level(window: &WebviewWindow, low_memory: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows_core::Interface;

    let _ = window.with_webview(move |wv| unsafe {
        if let Ok(core) = wv.controller().CoreWebView2() {
            if let Ok(wv19) = core.cast::<ICoreWebView2_19>() {
                let level = if low_memory {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                };
                let _ = wv19.SetMemoryUsageTargetLevel(level);
            }
        }
    });
}

#[cfg(not(windows))]
pub fn apply_webview_memory_level(_window: &WebviewWindow, _low_memory: bool) {}

/// Persistent high-resolution Win32 waitable timer (Windows 10 1803+) for sub-millisecond
/// 144Hz / 240Hz / 360Hz hit-testing WITHOUT global `timeBeginPeriod(1)` power overhead.
#[cfg(windows)]
pub struct HighResTimer {
    handle: Option<windows::Win32::Foundation::HANDLE>,
}

#[cfg(windows)]
impl HighResTimer {
    pub fn new() -> Self {
        use windows::Win32::System::Threading::{
            CreateWaitableTimerExW, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
        };
        const TIMER_ALL_ACCESS: u32 = 0x001F_0003;
        let handle = unsafe {
            CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
            .ok()
            .filter(|h| !h.is_invalid())
        };
        Self { handle }
    }

    pub fn sleep_us(&self, us: u64) {
        use windows::Win32::System::Threading::{SetWaitableTimer, WaitForSingleObject, INFINITE};
        if let Some(h) = self.handle {
            let due_time: i64 = -((us.max(500) as i64) * 10);
            unsafe {
                if SetWaitableTimer(h, &due_time, 0, None, None, false).is_ok() {
                    let _ = WaitForSingleObject(h, INFINITE);
                    return;
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_micros(us.max(1000)));
    }
}

#[cfg(windows)]
impl Drop for HighResTimer {
    fn drop(&mut self) {
        if let Some(h) = self.handle.take() {
            unsafe {
                let _ = windows::Win32::Foundation::CloseHandle(h);
            }
        }
    }
}

#[cfg(not(windows))]
pub struct HighResTimer;

#[cfg(not(windows))]
impl HighResTimer {
    pub fn new() -> Self {
        Self
    }
    pub fn sleep_us(&self, us: u64) {
        std::thread::sleep(std::time::Duration::from_micros(us.max(1000)));
    }
}
