use crate::config::AppConfig;
use objc2_core_graphics::{CGDisplayCopyDisplayMode, CGDisplayMode, CGMainDisplayID};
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
        let (_, _, total_ram_gb) = crate::system::read_memory();
        let cpu_cores = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(8);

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

pub fn detect_monitor_refresh_hz() -> u32 {
    let main_id = CGMainDisplayID();
    if let Some(mode) = CGDisplayCopyDisplayMode(main_id) {
        let hz = CGDisplayMode::refresh_rate(Some(&mode)).round() as u32;
        if (30..=500).contains(&hz) {
            return hz;
        }
    }
    60
}

const MACH_TASK_BASIC_INFO: i32 = 20;

#[repr(C)]
#[derive(Default)]
struct MachTaskBasicInfo {
    virtual_size: u64,
    resident_size: u64,
    resident_size_max: u64,
    user_time: [u32; 2],
    system_time: [u32; 2],
    policy: i32,
    suspend_count: i32,
}

extern "C" {
    static mach_task_self_: u32;
    fn task_info(
        target_task: u32,
        flavor: i32,
        task_info_out: *mut i32,
        task_info_out_cnt: *mut u32,
    ) -> i32;
}

pub fn read_app_ram_mb() -> f32 {
    let mut info = MachTaskBasicInfo::default();
    let mut count = (std::mem::size_of::<MachTaskBasicInfo>() / std::mem::size_of::<u32>()) as u32;
    let kr = unsafe {
        task_info(
            mach_task_self_,
            MACH_TASK_BASIC_INFO,
            (&mut info as *mut MachTaskBasicInfo).cast(),
            &mut count,
        )
    };
    if kr != 0 {
        return 0.0;
    }
    let mb = info.resident_size as f32 / (1024.0 * 1024.0);
    (mb * 10.0).round() / 10.0
}

pub fn trim_process_working_set() {
    extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
    }
    unsafe {
        let _ = malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
    }
}
