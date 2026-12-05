use serde::{Deserialize, Serialize};
use std::sync::mpsc::Sender;
use std::time::Duration;
use sysinfo::System;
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

pub fn snapshot_stats(sys: &mut System) -> SystemStats {
    sys.refresh_cpu_usage();
    sys.refresh_memory();

    let (has_battery, battery_percent, is_charging) = read_power();
    let cpu_percent = sys.global_cpu_usage().round().clamp(0.0, 100.0) as u8;

    let total_mem = sys.total_memory() as f64;
    let used_mem = sys.used_memory() as f64;
    let ram_percent = if total_mem > 0.0 {
        ((used_mem / total_mem) * 100.0).round().clamp(0.0, 100.0) as u8
    } else {
        0
    };
    let gb = 1024.0 * 1024.0 * 1024.0;

    SystemStats {
        has_battery,
        battery_percent,
        is_charging,
        cpu_percent,
        ram_percent,
        ram_used_gb: ((used_mem / gb) * 10.0).round() as f32 / 10.0,
        ram_total_gb: ((total_mem / gb) * 10.0).round() as f32 / 10.0,
        input_lang: read_input_language(),
        is_online: read_network_online(),
    }
}

pub fn start_system_monitor(app: AppHandle) -> SystemController {
    let (refresh_tx, refresh_rx) = std::sync::mpsc::channel::<()>();

    std::thread::spawn(move || {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        std::thread::sleep(Duration::from_millis(250));

        let mut last_charging: Option<bool> = None;
        let mut last_stats: Option<SystemStats> = None;

        loop {
            let stats = snapshot_stats(&mut sys);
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
            let _ = refresh_rx.recv_timeout(Duration::from_millis(1200));
            while refresh_rx.try_recv().is_ok() {}
        }
    });

    SystemController { refresh_tx }
}
