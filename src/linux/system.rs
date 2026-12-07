use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct SystemStats {
    pub has_battery: bool,
    pub battery_percent: u8,
    pub is_charging: bool,
    pub cpu_percent: u8,
    pub ram_percent: u8,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub camera_active: bool,
    pub mic_active: bool,
}

impl Default for SystemStats {
    fn default() -> Self {
        Self {
            has_battery: false,
            battery_percent: 100,
            is_charging: true,
            cpu_percent: 0,
            ram_percent: 0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            camera_active: false,
            mic_active: false,
        }
    }
}

pub struct SystemController {
    pub latest: Arc<Mutex<SystemStats>>,
    wake_tx: Sender<()>,
    pub active_flag: Arc<AtomicBool>,
    pub battery_flag: Arc<AtomicBool>,
    pub privacy_flag: Arc<AtomicBool>,
}

impl SystemController {
    pub fn trigger_refresh(&self) {
        let _ = self.wake_tx.send(());
    }
}

#[derive(Default)]
struct CpuSampler {
    prev_total: u64,
    prev_idle: u64,
    initialized: bool,
}

impl CpuSampler {
    fn sample(&mut self) -> u8 {
        let Ok(content) = fs::read_to_string("/proc/stat") else {
            return 0;
        };
        let Some(first) = content.lines().next() else {
            return 0;
        };
        let mut parts = first.split_whitespace();
        if parts.next() != Some("cpu") {
            return 0;
        }
        let vals: Vec<u64> = parts.filter_map(|s| s.parse().ok()).collect();
        if vals.len() < 4 {
            return 0;
        }
        let idle = vals[3].saturating_add(*vals.get(4).unwrap_or(&0));
        let total: u64 = vals.iter().copied().sum();
        if !self.initialized {
            self.prev_total = total;
            self.prev_idle = idle;
            self.initialized = true;
            return 0;
        }
        let dt = total.saturating_sub(self.prev_total);
        let di = idle.saturating_sub(self.prev_idle);
        self.prev_total = total;
        self.prev_idle = idle;
        if dt == 0 {
            return 0;
        }
        let busy = dt.saturating_sub(di);
        ((busy * 100) / dt).min(100) as u8
    }
}

fn read_memory() -> (u8, f32, f32) {
    let (total_gb, used_gb) = crate::perf::read_system_memory_gb();
    let pct = if total_gb > 0.01 {
        ((used_gb / total_gb) * 100.0).round().clamp(0.0, 100.0) as u8
    } else {
        0
    };
    (pct, used_gb, total_gb)
}

pub fn read_power() -> (bool, u8, bool) {
    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return (false, 100, true);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let kind = fs::read_to_string(path.join("type")).unwrap_or_default();
        if kind.trim() != "Battery" {
            continue;
        }
        let cap: u8 = fs::read_to_string(path.join("capacity"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(100)
            .min(100);
        let status = fs::read_to_string(path.join("status")).unwrap_or_default();
        let st = status.trim();
        let charging = st.eq_ignore_ascii_case("Charging") || st.eq_ignore_ascii_case("Full");
        return (true, cap, charging);
    }
    (false, 100, true)
}

fn is_mic_active() -> bool {
    // Check ALSA capture PCM substreams for active recording (works under PipeWire/Pulse/ALSA)
    if let Ok(cards) = fs::read_dir("/proc/asound") {
        for card in cards.flatten() {
            let name = card.file_name();
            if !name.to_string_lossy().starts_with("card") {
                continue;
            }
            if let Ok(pcms) = fs::read_dir(card.path()) {
                for pcm in pcms.flatten() {
                    let pname = pcm.file_name();
                    let pstr = pname.to_string_lossy();
                    if !(pstr.starts_with("pcm") && pstr.ends_with('c')) {
                        continue;
                    }
                    let status_path = pcm.path().join("sub0").join("status");
                    if let Ok(st) = fs::read_to_string(status_path) {
                        if st.contains("RUNNING") {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

fn is_camera_active() -> bool {
    // Check if any user-owned process has `/dev/video*` open
    let Ok(procs) = fs::read_dir("/proc") else {
        return false;
    };
    for proc_entry in procs.flatten() {
        let fname = proc_entry.file_name();
        if !fname
            .to_string_lossy()
            .bytes()
            .all(|b| b.is_ascii_digit())
        {
            continue;
        }
        let fd_dir = proc_entry.path().join("fd");
        if let Ok(fds) = fs::read_dir(fd_dir) {
            for fd in fds.flatten() {
                if let Ok(target) = fs::read_link(fd.path()) {
                    if target.to_string_lossy().starts_with("/dev/video") {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn autostart_desktop_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .map(|h| PathBuf::from(h).join(".config"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("autostart").join("rustamic.desktop")
}

pub fn is_start_with_windows() -> bool {
    autostart_desktop_path().is_file()
}

pub fn set_start_with_windows(enable: bool) -> bool {
    let path = autostart_desktop_path();
    if !enable {
        let _ = fs::remove_file(path);
        return true;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    if let Some(parent) = path.parent() {
        if fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    let content = format!(
        "[Desktop Entry]\nType=Application\nName=Rustamic\nComment=Native Rust Liquid Glass Dynamic Island\nExec=\"{}\"\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    );
    fs::write(path, content).is_ok()
}

#[allow(dead_code)]
pub fn read_laptop_brightness() -> Option<u8> {
    None
}

pub fn open_file_path(path: &str) {
    if !path.trim().is_empty() {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

#[allow(dead_code)]
pub fn start_file_drag_out(_path: &str) -> bool {
    false
}

pub fn start_system_monitor(
    wake_ui: Arc<dyn Fn() + Send + Sync>,
    initial_sys_stats: bool,
    initial_battery: bool,
    initial_privacy: bool,
) -> SystemController {
    let latest = Arc::new(Mutex::new(SystemStats::default()));
    let active_flag = Arc::new(AtomicBool::new(initial_sys_stats));
    let battery_flag = Arc::new(AtomicBool::new(initial_battery));
    let privacy_flag = Arc::new(AtomicBool::new(initial_privacy));
    let (wake_tx, wake_rx) = mpsc::channel::<()>();

    let latest_bg = latest.clone();
    let active_bg = active_flag.clone();
    let battery_bg = battery_flag.clone();
    let privacy_bg = privacy_flag.clone();

    let _ = std::thread::Builder::new()
        .name("sys-monitor".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            let mut cpu = CpuSampler::default();
            loop {
                let want_sys = active_bg.load(Ordering::Relaxed);
                let want_bat = battery_bg.load(Ordering::Relaxed);
                let want_priv = privacy_bg.load(Ordering::Relaxed);

                if !want_sys && !want_bat && !want_priv {
                    if wake_rx.recv().is_err() {
                        break;
                    }
                    continue;
                }

                let (has_battery, battery_percent, is_charging) = if want_bat {
                    read_power()
                } else {
                    (false, 100, true)
                };
                let (cpu_percent, ram_percent, ram_used_gb, ram_total_gb) = if want_sys {
                    let c = cpu.sample();
                    let (rp, ru, rt) = read_memory();
                    (c, rp, ru, rt)
                } else {
                    (0, 0, 0.0, 0.0)
                };
                let (camera_active, mic_active) = if want_priv {
                    (is_camera_active(), is_mic_active())
                } else {
                    (false, false)
                };

                let next = SystemStats {
                    has_battery,
                    battery_percent,
                    is_charging,
                    cpu_percent,
                    ram_percent,
                    ram_used_gb,
                    ram_total_gb,
                    camera_active,
                    mic_active,
                };

                let mut changed = false;
                if let Ok(mut g) = latest_bg.lock() {
                    if *g != next {
                        *g = next;
                        changed = true;
                    }
                }
                if changed {
                    wake_ui();
                }

                let sleep_secs = if want_sys {
                    2
                } else if want_priv {
                    4
                } else {
                    20
                };
                match wake_rx.recv_timeout(Duration::from_secs(sleep_secs)) {
                    Ok(()) => {}
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        });

    SystemController {
        latest,
        wake_tx,
        active_flag,
        battery_flag,
        privacy_flag,
    }
}
