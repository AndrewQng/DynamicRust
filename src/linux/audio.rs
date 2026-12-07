use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VolumeState {
    pub level: u32,
    pub muted: bool,
}

impl Default for VolumeState {
    fn default() -> Self {
        Self {
            level: 50,
            muted: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_headphone: bool,
    pub is_bluetooth: bool,
}

#[allow(dead_code)]
pub struct AudioSpectrum;

#[allow(dead_code)]
impl AudioSpectrum {
    pub fn start() -> Self {
        Self
    }
    pub fn set_active(&self, _want: bool) {}
    pub fn read(&self) -> ([f32; 5], f32) {
        ([0.0; 5], 0.0)
    }
}

fn parse_pactl_percent(output: &str) -> Option<u32> {
    for tok in output.split_whitespace() {
        if let Some(num) = tok.strip_suffix('%') {
            if let Ok(v) = num.parse::<u32>() {
                return Some(v.min(100));
            }
        }
    }
    None
}

fn get_volume_pactl() -> Option<VolumeState> {
    let vol_out = Command::new("pactl")
        .args(["get-sink-volume", "@DEFAULT_SINK@"])
        .output()
        .ok()?;
    if !vol_out.status.success() {
        return None;
    }
    let level = parse_pactl_percent(&String::from_utf8_lossy(&vol_out.stdout))?;
    let mute_out = Command::new("pactl")
        .args(["get-sink-mute", "@DEFAULT_SINK@"])
        .output()
        .ok();
    let muted = mute_out
        .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains("yes"))
        .unwrap_or(false);
    Some(VolumeState { level, muted })
}

fn get_volume_wpctl() -> Option<VolumeState> {
    let out = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    let muted = s.contains("[MUTED]");
    let val = s
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse::<f32>().ok())?;
    Some(VolumeState {
        level: (val * 100.0).round().clamp(0.0, 100.0) as u32,
        muted,
    })
}

pub fn get_volume() -> Result<VolumeState, String> {
    get_volume_pactl()
        .or_else(get_volume_wpctl)
        .ok_or_else(|| "No PipeWire/PulseAudio control found".to_string())
}

pub fn set_volume(level: u32) -> Result<VolumeState, String> {
    let lvl = level.min(100);
    let ok_pactl = Command::new("pactl")
        .args(["set-sink-volume", "@DEFAULT_SINK@", &format!("{lvl}%")])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok_pactl {
        let _ = Command::new("pactl")
            .args(["set-sink-mute", "@DEFAULT_SINK@", "0"])
            .status();
        return Ok(VolumeState {
            level: lvl,
            muted: false,
        });
    }
    let ok_wpctl = Command::new("wpctl")
        .args([
            "set-volume",
            "@DEFAULT_AUDIO_SINK@",
            &format!("{:.2}", lvl as f32 / 100.0),
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok_wpctl {
        let _ = Command::new("wpctl")
            .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "0"])
            .status();
        return Ok(VolumeState {
            level: lvl,
            muted: false,
        });
    }
    Err("Failed to set volume".to_string())
}

pub fn adjust_volume(delta: i32) -> Result<VolumeState, String> {
    let cur = get_volume().unwrap_or_default();
    let next = (cur.level as i32 + delta).clamp(0, 100) as u32;
    set_volume(next)
}

pub fn toggle_mute() -> Result<VolumeState, String> {
    let ok_pactl = Command::new("pactl")
        .args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok_pactl {
        let _ = Command::new("wpctl")
            .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
            .status();
    }
    get_volume()
}

pub fn list_output_devices() -> Vec<AudioDevice> {
    let default_sink = Command::new("pactl")
        .args(["get-default-sink"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    let Ok(out) = Command::new("pactl").args(["list", "sinks"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut devices = Vec::new();
    let mut cur_id = String::new();
    let mut cur_desc = String::new();

    let flush = |id: &mut String, desc: &mut String, out_vec: &mut Vec<AudioDevice>| {
        if id.is_empty() {
            return;
        }
        let name = if desc.is_empty() {
            id.clone()
        } else {
            desc.clone()
        };
        let low = name.to_lowercase();
        let is_bluetooth = low.contains("bluetooth")
            || low.contains("bluez")
            || low.contains("airpod")
            || low.contains("buds")
            || low.contains("a2dp");
        let is_headphone = is_bluetooth
            || low.contains("headphone")
            || low.contains("headset")
            || low.contains("earbud")
            || low.contains("usb audio");
        out_vec.push(AudioDevice {
            is_default: *id == default_sink,
            id: std::mem::take(id),
            name,
            is_headphone,
            is_bluetooth,
        });
        desc.clear();
    };

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Sink #") {
            flush(&mut cur_id, &mut cur_desc, &mut devices);
        } else if let Some(rest) = trimmed.strip_prefix("Name:") {
            cur_id = rest.trim().to_string();
        } else if let Some(rest) = trimmed.strip_prefix("Description:") {
            cur_desc = rest.trim().to_string();
        }
    }
    flush(&mut cur_id, &mut cur_desc, &mut devices);
    devices
}

pub fn set_default_output_device(device_id: &str) -> bool {
    Command::new("pactl")
        .args(["set-default-sink", device_id])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Event-driven PipeWire/PulseAudio monitor using `pactl subscribe` (0% idle CPU!).
pub fn start_volume_monitor(
    wake_volume: Arc<dyn Fn(bool) + Send + Sync>,
    wake_devices: Arc<dyn Fn() + Send + Sync>,
    volume_latest: Arc<Mutex<VolumeState>>,
    devices_latest: Arc<Mutex<Vec<AudioDevice>>>,
) {
    let _ = std::thread::Builder::new()
        .name("audio-linux".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            let sync_all = |silent: bool| {
                if let Ok(v) = get_volume() {
                    let mut changed = false;
                    if let Ok(mut g) = volume_latest.lock() {
                        if *g != v {
                            *g = v;
                            changed = true;
                        }
                    }
                    if changed {
                        wake_volume(silent);
                    }
                }
                let devs = list_output_devices();
                let mut d_changed = false;
                if let Ok(mut g) = devices_latest.lock() {
                    if *g != devs {
                        *g = devs;
                        d_changed = true;
                    }
                }
                if d_changed {
                    wake_devices();
                }
            };

            sync_all(true);

            loop {
                let child = Command::new("pactl")
                    .arg("subscribe")
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn();

                match child {
                    Ok(mut proc_child) => {
                        if let Some(stdout) = proc_child.stdout.take() {
                            let reader = BufReader::new(stdout);
                            for line in reader.lines().map_while(Result::ok) {
                                let low = line.to_lowercase();
                                if low.contains("sink") || low.contains("server") {
                                    sync_all(false);
                                }
                            }
                        }
                        let _ = proc_child.wait();
                    }
                    Err(_) => {
                        std::thread::sleep(Duration::from_secs(4));
                        sync_all(true);
                    }
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_pactl_volume_output() {
        let sample = "Volume: front-left: 42598 /  65% / -11.24 dB,   front-right: 42598 /  65% / -11.24 dB";
        assert_eq!(parse_pactl_percent(sample), Some(65));
        assert_eq!(parse_pactl_percent("Volume: mono: 98304 / 150%"), Some(100));
    }
}
