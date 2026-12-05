use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SystemStats {
    pub has_battery: bool,
    pub battery_percent: u8,
    pub is_charging: bool,
    pub cpu_percent: u8,
    pub ram_percent: u8,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub input_lang: String,
    pub is_online: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerEvent {
    pub is_charging: bool,
    pub battery_percent: u8,
}

pub struct SystemController {
    pub refresh_tx: Sender<()>,
    pub active_flag: Arc<AtomicBool>,
}

/// Zero-allocation Win32 CPU usage sampler using `GetSystemTimes` (replaces `sysinfo` crate).
#[derive(Default)]
pub struct CpuSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    initialized: bool,
}

impl CpuSampler {
    #[cfg(windows)]
    pub fn sample_percent(&mut self) -> u8 {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::GetSystemTimes;

        fn ft_to_u64(ft: FILETIME) -> u64 {
            ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
        }

        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe {
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() {
                return 0;
            }
        }

        let i = ft_to_u64(idle);
        let k = ft_to_u64(kernel);
        let u = ft_to_u64(user);

        if !self.initialized {
            self.prev_idle = i;
            self.prev_kernel = k;
            self.prev_user = u;
            self.initialized = true;
            return 0;
        }

        let d_idle = i.saturating_sub(self.prev_idle);
        let d_kernel = k.saturating_sub(self.prev_kernel);
        let d_user = u.saturating_sub(self.prev_user);

        self.prev_idle = i;
        self.prev_kernel = k;
        self.prev_user = u;

        // `kernel` includes `idle` time on Windows
        let total = d_kernel.saturating_add(d_user);
        if total == 0 {
            return 0;
        }
        let busy = total.saturating_sub(d_idle);
        (((busy as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0)) as u8
    }

    #[cfg(not(windows))]
    pub fn sample_percent(&mut self) -> u8 {
        0
    }
}

#[cfg(windows)]
fn read_memory() -> (u8, f32, f32) {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    unsafe {
        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut mem).is_ok() && mem.ullTotalPhys > 0 {
            let gb = 1024.0 * 1024.0 * 1024.0;
            let total_gb = ((mem.ullTotalPhys as f64 / gb) * 10.0).round() as f32 / 10.0;
            let used_bytes = mem.ullTotalPhys.saturating_sub(mem.ullAvailPhys);
            let used_gb = ((used_bytes as f64 / gb) * 10.0).round() as f32 / 10.0;
            let pct = mem.dwMemoryLoad.min(100) as u8;
            return (pct, used_gb, total_gb);
        }
    }
    (0, 0.0, 0.0)
}

#[cfg(not(windows))]
fn read_memory() -> (u8, f32, f32) {
    (0, 0.0, 0.0)
}

#[cfg(windows)]
fn read_power() -> (bool, u8, bool) {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut status).is_ok() {
            let no_battery = (status.BatteryFlag & 128) != 0 || status.BatteryLifePercent == 255;
            let has_battery = !no_battery;
            let percent = if has_battery {
                status.BatteryLifePercent.min(100)
            } else {
                100
            };
            let is_charging = status.ACLineStatus == 1;
            return (has_battery, percent, is_charging);
        }
    }
    (false, 100, true)
}

#[cfg(not(windows))]
fn read_power() -> (bool, u8, bool) {
    (false, 100, true)
}

#[cfg(windows)]
fn read_input_language() -> String {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let fg = GetForegroundWindow();
        let tid = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let hkl = GetKeyboardLayout(tid);
        let lang_id = (hkl.0 as usize) & 0xFFFF;
        let primary = lang_id & 0x03FF;
        match primary {
            0x2A => "VIE".to_string(),
            0x09 => "ENG".to_string(),
            0x11 => "JPN".to_string(),
            0x12 => "KOR".to_string(),
            0x04 => "CHN".to_string(),
            0x0C => "FRA".to_string(),
            0x07 => "DEU".to_string(),
            0x0A => "ESP".to_string(),
            0x19 => "RUS".to_string(),
            _ => "ENG".to_string(),
        }
    }
}

#[cfg(not(windows))]
fn read_input_language() -> String {
    "ENG".to_string()
}

#[cfg(windows)]
fn read_network_online() -> bool {
    use windows::Win32::Networking::WinInet::{InternetGetConnectedState, INTERNET_CONNECTION};
    let mut flags = INTERNET_CONNECTION::default();
    unsafe { InternetGetConnectedState(&mut flags, 0).is_ok() }
}

#[cfg(not(windows))]
fn read_network_online() -> bool {
    true
}

pub fn snapshot_stats(sampler: &mut CpuSampler) -> SystemStats {
    let (has_battery, battery_percent, is_charging) = read_power();
    let cpu_percent = sampler.sample_percent();
    let (ram_percent, ram_used_gb, ram_total_gb) = read_memory();

    SystemStats {
        has_battery,
        battery_percent,
        is_charging,
        cpu_percent,
        ram_percent,
        ram_used_gb,
        ram_total_gb,
        input_lang: read_input_language(),
        is_online: read_network_online(),
    }
}

pub fn snapshot_stats_oneshot() -> SystemStats {
    let mut sampler = CpuSampler::default();
    let _ = sampler.sample_percent();
    snapshot_stats(&mut sampler)
}

pub fn start_system_monitor(app: AppHandle, initially_active: bool) -> SystemController {
    let (refresh_tx, refresh_rx) = std::sync::mpsc::channel::<()>();
    let active_flag = Arc::new(AtomicBool::new(initially_active));
    let active_ref = active_flag.clone();

    std::thread::spawn(move || {
        let mut sampler = CpuSampler::default();
        let _ = sampler.sample_percent();
        std::thread::sleep(Duration::from_millis(200));

        let mut last_charging: Option<bool> = None;
        let mut last_stats: Option<SystemStats> = None;

        loop {
            let active = active_ref.load(Ordering::Relaxed);
            if active {
                let stats = snapshot_stats(&mut sampler);
                if stats.has_battery {
                    if let Some(prev) = last_charging {
                        if prev != stats.is_charging {
                            let _ = app.emit(
                                "power-changed",
                                PowerEvent {
                                    is_charging: stats.is_charging,
                                    battery_percent: stats.battery_percent,
                                },
                            );
                        }
                    }
                    last_charging = Some(stats.is_charging);
                }

                if last_stats.as_ref() != Some(&stats) {
                    last_stats = Some(stats.clone());
                    let _ = app.emit("system-stats", stats);
                }
            }

            let wait = if active {
                Duration::from_millis(1400)
            } else {
                Duration::from_secs(6)
            };
            let _ = refresh_rx.recv_timeout(wait);
            while refresh_rx.try_recv().is_ok() {}
        }
    });

    SystemController {
        refresh_tx,
        active_flag,
    }
}
