use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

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

struct CachedAudioMonitor {
    enumerator: Option<IMMDeviceEnumerator>,
    endpoint: Option<IAudioEndpointVolume>,
    ticks: u32,
}

impl CachedAudioMonitor {
    fn new() -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        Self {
            enumerator: None,
            endpoint: None,
            ticks: 0,
        }
    }

    fn ensure_endpoint(&mut self) -> Option<&IAudioEndpointVolume> {
        self.ticks = self.ticks.wrapping_add(1);
        if self.endpoint.is_none() || self.ticks % 20 == 0 {
            unsafe {
                if self.enumerator.is_none() {
                    self.enumerator =
                        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
                }
                self.endpoint = self
                    .enumerator
                    .as_ref()
                    .and_then(|en| en.GetDefaultAudioEndpoint(eRender, eMultimedia).ok())
                    .and_then(|dev| dev.Activate(CLSCTX_ALL, None).ok());
            }
        }
        self.endpoint.as_ref()
    }

    fn poll_volume(&mut self) -> Option<VolumeState> {
        let ep = self.ensure_endpoint()?;
        unsafe {
            match (ep.GetMasterVolumeLevelScalar(), ep.GetMute()) {
                (Ok(scalar), Ok(muted)) => Some(VolumeState {
                    level: (scalar * 100.0).round().clamp(0.0, 100.0) as u32,
                    muted: muted.as_bool(),
                }),
                _ => {
                    self.endpoint = None;
                    None
                }
            }
        }
    }
}

fn with_endpoint<F, R>(f: F) -> Result<R, String>
where
    F: FnOnce(&IAudioEndpointVolume) -> Result<R, String>,
{
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("CoCreateInstance failed: {e}"))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .map_err(|e| format!("GetDefaultAudioEndpoint failed: {e}"))?;
        let endpoint: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate IAudioEndpointVolume failed: {e}"))?;
        f(&endpoint)
    }
}

pub fn get_volume() -> Result<VolumeState, String> {
    with_endpoint(|ep| unsafe {
        let scalar = ep
            .GetMasterVolumeLevelScalar()
            .map_err(|e| e.to_string())?;
        let muted = ep.GetMute().map_err(|e| e.to_string())?.as_bool();
        Ok(VolumeState {
            level: (scalar * 100.0).round().clamp(0.0, 100.0) as u32,
            muted,
        })
    })
}

pub fn set_volume(level: u32) -> Result<VolumeState, String> {
    let clamped = level.min(100);
    with_endpoint(|ep| unsafe {
        let scalar = (clamped as f32) / 100.0;
        ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null())
            .map_err(|e| e.to_string())?;
        if clamped > 0 {
            let _ = ep.SetMute(false, std::ptr::null());
        }
        let muted = ep.GetMute().map_err(|e| e.to_string())?.as_bool();
        Ok(VolumeState {
            level: clamped,
            muted,
        })
    })
}

pub fn adjust_volume(delta: i32) -> Result<VolumeState, String> {
    let current = get_volume()?;
    let next = (current.level as i32 + delta).clamp(0, 100) as u32;
    set_volume(next)
}

pub fn toggle_mute() -> Result<VolumeState, String> {
    with_endpoint(|ep| unsafe {
        let muted = ep.GetMute().map_err(|e| e.to_string())?.as_bool();
        ep.SetMute(!muted, std::ptr::null())
            .map_err(|e| e.to_string())?;
        let scalar = ep
            .GetMasterVolumeLevelScalar()
            .map_err(|e| e.to_string())?;
        Ok(VolumeState {
            level: (scalar * 100.0).round().clamp(0.0, 100.0) as u32,
            muted: !muted,
        })
    })
}

pub fn start_volume_monitor(
    hwnd_raw: isize,
    msg_id: u32,
    latest: Arc<Mutex<VolumeState>>,
) {
    std::thread::spawn(move || {
        let mut monitor = CachedAudioMonitor::new();
        let mut last = monitor.poll_volume();
        if let Some(v) = last {
            if let Ok(mut g) = latest.lock() {
                *g = v;
            }
        }
        loop {
            std::thread::sleep(Duration::from_millis(320));
            if let Some(curr) = monitor.poll_volume() {
                if last != Some(curr) {
                    last = Some(curr);
                    if let Ok(mut g) = latest.lock() {
                        *g = curr;
                    }
                    unsafe {
                        let _ = PostMessageW(
                            HWND(hwnd_raw as *mut _),
                            msg_id,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
            }
        }
    });
}
