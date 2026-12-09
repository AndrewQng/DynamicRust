use objc2_core_foundation::{CFRetained, CFString};
use std::ffi::c_void;
use std::ptr::NonNull;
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

const K_AUDIO_OBJECT_SYSTEM_OBJECT: u32 = 1;
const K_AUDIO_HARDWARE_PROPERTY_DEVICES: u32 = u32::from_be_bytes(*b"dev#");
const K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE: u32 = u32::from_be_bytes(*b"dOut");
const K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL: u32 = u32::from_be_bytes(*b"glob");
const K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT: u32 = u32::from_be_bytes(*b"outp");
const K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN: u32 = 0;
const K_AUDIO_DEVICE_PROPERTY_STREAMS: u32 = u32::from_be_bytes(*b"stm#");
const K_AUDIO_DEVICE_PROPERTY_NAME_CFSTRING: u32 = u32::from_be_bytes(*b"lnam");
const K_AUDIO_DEVICE_PROPERTY_MUTE: u32 = u32::from_be_bytes(*b"mute");
const K_AUDIO_DEVICE_PROPERTY_VOLUME_SCALAR: u32 = u32::from_be_bytes(*b"volm");
const K_AUDIO_HW_SERVICE_VIRTUAL_MAIN_VOLUME: u32 = u32::from_be_bytes(*b"vmvc");

#[repr(C)]
#[derive(Clone, Copy)]
struct AudioObjectPropertyAddress {
    selector: u32,
    scope: u32,
    element: u32,
}

#[link(name = "CoreAudio", kind = "framework")]
extern "C" {
    fn AudioObjectGetPropertyDataSize(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
        in_qualifier_data_size: u32,
        in_qualifier_data: *const c_void,
        out_data_size: *mut u32,
    ) -> i32;

    fn AudioObjectGetPropertyData(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
        in_qualifier_data_size: u32,
        in_qualifier_data: *const c_void,
        io_data_size: *mut u32,
        out_data: *mut c_void,
    ) -> i32;

    fn AudioObjectSetPropertyData(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
        in_qualifier_data_size: u32,
        in_qualifier_data: *const c_void,
        in_data_size: u32,
        in_data: *const c_void,
    ) -> i32;

    fn AudioObjectHasProperty(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
    ) -> u8;
}

#[link(name = "AudioToolbox", kind = "framework")]
extern "C" {
    fn AudioHardwareServiceGetPropertyData(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
        in_qualifier_data_size: u32,
        in_qualifier_data: *const c_void,
        io_data_size: *mut u32,
        out_data: *mut c_void,
    ) -> i32;

    fn AudioHardwareServiceSetPropertyData(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
        in_qualifier_data_size: u32,
        in_qualifier_data: *const c_void,
        in_data_size: u32,
        in_data: *const c_void,
    ) -> i32;

    fn AudioHardwareServiceHasProperty(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
    ) -> u8;
}

fn default_output_device_id() -> Option<u32> {
    let addr = AudioObjectPropertyAddress {
        selector: K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE,
        scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
    };
    let mut dev_id: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(
            K_AUDIO_OBJECT_SYSTEM_OBJECT,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            (&mut dev_id as *mut u32).cast(),
        )
    };
    if status == 0 && dev_id != 0 {
        Some(dev_id)
    } else {
        None
    }
}

fn read_device_volume_scalar(dev_id: u32) -> Option<f32> {
    let virt_addr = AudioObjectPropertyAddress {
        selector: K_AUDIO_HW_SERVICE_VIRTUAL_MAIN_VOLUME,
        scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
    };
    let mut vol: f32 = 0.0;
    let mut size = std::mem::size_of::<f32>() as u32;
    if unsafe { AudioHardwareServiceHasProperty(dev_id, &virt_addr) } != 0 {
        let st = unsafe {
            AudioHardwareServiceGetPropertyData(
                dev_id,
                &virt_addr,
                0,
                std::ptr::null(),
                &mut size,
                (&mut vol as *mut f32).cast(),
            )
        };
        if st == 0 && vol.is_finite() {
            return Some(vol.clamp(0.0, 1.0));
        }
    }
    for ch in [0u32, 1u32, 2u32] {
        let addr = AudioObjectPropertyAddress {
            selector: K_AUDIO_DEVICE_PROPERTY_VOLUME_SCALAR,
            scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
            element: ch,
        };
        if unsafe { AudioObjectHasProperty(dev_id, &addr) } == 0 {
            continue;
        }
        size = std::mem::size_of::<f32>() as u32;
        let st = unsafe {
            AudioObjectGetPropertyData(
                dev_id,
                &addr,
                0,
                std::ptr::null(),
                &mut size,
                (&mut vol as *mut f32).cast(),
            )
        };
        if st == 0 && vol.is_finite() {
            return Some(vol.clamp(0.0, 1.0));
        }
    }
    None
}

fn read_device_muted(dev_id: u32) -> bool {
    for ch in [0u32, 1u32] {
        let addr = AudioObjectPropertyAddress {
            selector: K_AUDIO_DEVICE_PROPERTY_MUTE,
            scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
            element: ch,
        };
        if unsafe { AudioObjectHasProperty(dev_id, &addr) } == 0 {
            continue;
        }
        let mut muted: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let st = unsafe {
            AudioObjectGetPropertyData(
                dev_id,
                &addr,
                0,
                std::ptr::null(),
                &mut size,
                (&mut muted as *mut u32).cast(),
            )
        };
        if st == 0 {
            return muted != 0;
        }
    }
    false
}

fn device_name(dev_id: u32) -> Option<String> {
    let addr = AudioObjectPropertyAddress {
        selector: K_AUDIO_DEVICE_PROPERTY_NAME_CFSTRING,
        scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
    };
    let mut raw: *mut CFString = std::ptr::null_mut();
    let mut size = std::mem::size_of::<*mut CFString>() as u32;
    let st = unsafe {
        AudioObjectGetPropertyData(
            dev_id,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            (&mut raw as *mut *mut CFString).cast(),
        )
    };
    if st != 0 {
        return None;
    }
    let ptr = NonNull::new(raw)?;
    let cf = unsafe { CFRetained::from_raw(ptr) };
    let s = cf.to_string();
    let trimmed = s.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn device_has_output_streams(dev_id: u32) -> bool {
    let addr = AudioObjectPropertyAddress {
        selector: K_AUDIO_DEVICE_PROPERTY_STREAMS,
        scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
    };
    let mut size: u32 = 0;
    let st = unsafe {
        AudioObjectGetPropertyDataSize(dev_id, &addr, 0, std::ptr::null(), &mut size)
    };
    st == 0 && size > 0
}

pub fn get_volume() -> Result<VolumeState, String> {
    let dev_id = default_output_device_id().ok_or_else(|| "No default output device".to_string())?;
    let scalar = read_device_volume_scalar(dev_id).unwrap_or(0.5);
    let muted = read_device_muted(dev_id);
    Ok(VolumeState {
        level: (scalar * 100.0).round().clamp(0.0, 100.0) as u32,
        muted,
    })
}

pub fn set_volume(level: u32) -> Result<VolumeState, String> {
    let clamped = level.min(100);
    let dev_id = default_output_device_id().ok_or_else(|| "No default output device".to_string())?;
    let scalar = (clamped as f32 / 100.0).clamp(0.0, 1.0);

    let virt_addr = AudioObjectPropertyAddress {
        selector: K_AUDIO_HW_SERVICE_VIRTUAL_MAIN_VOLUME,
        scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
    };
    let mut ok = false;
    if unsafe { AudioHardwareServiceHasProperty(dev_id, &virt_addr) } != 0 {
        let st = unsafe {
            AudioHardwareServiceSetPropertyData(
                dev_id,
                &virt_addr,
                0,
                std::ptr::null(),
                std::mem::size_of::<f32>() as u32,
                (&scalar as *const f32).cast(),
            )
        };
        ok = st == 0;
    }
    if !ok {
        for ch in [0u32, 1u32, 2u32] {
            let addr = AudioObjectPropertyAddress {
                selector: K_AUDIO_DEVICE_PROPERTY_VOLUME_SCALAR,
                scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
                element: ch,
            };
            if unsafe { AudioObjectHasProperty(dev_id, &addr) } != 0 {
                let st = unsafe {
                    AudioObjectSetPropertyData(
                        dev_id,
                        &addr,
                        0,
                        std::ptr::null(),
                        std::mem::size_of::<f32>() as u32,
                        (&scalar as *const f32).cast(),
                    )
                };
                if st == 0 {
                    ok = true;
                }
            }
        }
    }

    if clamped > 0 {
        let _ = set_muted(dev_id, false);
    }

    if ok {
        Ok(VolumeState {
            level: clamped,
            muted: false,
        })
    } else {
        get_volume()
    }
}

fn set_muted(dev_id: u32, muted: bool) -> bool {
    let val: u32 = u32::from(muted);
    let mut any = false;
    for ch in [0u32, 1u32] {
        let addr = AudioObjectPropertyAddress {
            selector: K_AUDIO_DEVICE_PROPERTY_MUTE,
            scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
            element: ch,
        };
        if unsafe { AudioObjectHasProperty(dev_id, &addr) } != 0 {
            let st = unsafe {
                AudioObjectSetPropertyData(
                    dev_id,
                    &addr,
                    0,
                    std::ptr::null(),
                    std::mem::size_of::<u32>() as u32,
                    (&val as *const u32).cast(),
                )
            };
            if st == 0 {
                any = true;
            }
        }
    }
    any
}

pub fn toggle_mute() -> Result<VolumeState, String> {
    let dev_id = default_output_device_id().ok_or_else(|| "No default output device".to_string())?;
    let cur = read_device_muted(dev_id);
    let _ = set_muted(dev_id, !cur);
    get_volume()
}

pub fn adjust_volume(delta: i32) -> Result<VolumeState, String> {
    let cur = get_volume()?;
    let next = (cur.level as i32 + delta).clamp(0, 100) as u32;
    set_volume(next)
}

pub fn list_output_devices() -> Vec<AudioDevice> {
    let default_id = default_output_device_id().unwrap_or(0);
    let addr = AudioObjectPropertyAddress {
        selector: K_AUDIO_HARDWARE_PROPERTY_DEVICES,
        scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
    };
    let mut size: u32 = 0;
    let st = unsafe {
        AudioObjectGetPropertyDataSize(
            K_AUDIO_OBJECT_SYSTEM_OBJECT,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
        )
    };
    if st != 0 || size == 0 {
        return Vec::new();
    }
    let count = (size as usize) / std::mem::size_of::<u32>();
    let mut ids = vec![0u32; count];
    let st = unsafe {
        AudioObjectGetPropertyData(
            K_AUDIO_OBJECT_SYSTEM_OBJECT,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            ids.as_mut_ptr().cast(),
        )
    };
    if st != 0 {
        return Vec::new();
    }

    let mut out = Vec::new();
    for id in ids {
        if !device_has_output_streams(id) {
            continue;
        }
        let Some(name) = device_name(id) else {
            continue;
        };
        let mut transport: u32 = 0;
        let mut t_sz = std::mem::size_of::<u32>() as u32;
        let t_addr = AudioObjectPropertyAddress {
            selector: u32::from_be_bytes(*b"tran"),
            scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
            element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
        };
        let is_bt_transport = unsafe {
            AudioObjectGetPropertyData(
                id,
                &t_addr,
                0,
                std::ptr::null(),
                &mut t_sz,
                (&mut transport as *mut u32).cast(),
            )
        } == 0
            && (transport == u32::from_be_bytes(*b"blue")
                || transport == u32::from_be_bytes(*b"blea"));
        let low = name.to_lowercase();
        let is_bluetooth = is_bt_transport
            || low.contains("airpods")
            || low.contains("bluetooth")
            || low.contains("buds")
            || low.contains("beats")
            || low.contains("bose")
            || low.contains("wh-1000")
            || low.contains("wf-1000");
        let is_headphone = is_bluetooth
            || low.contains("headphone")
            || low.contains("headset")
            || low.contains("sony");
        out.push(AudioDevice {
            id: id.to_string(),
            name,
            is_default: id == default_id,
            is_headphone,
            is_bluetooth,
        });
    }
    out
}

pub fn set_default_output_device(device_id: &str) -> bool {
    let Ok(id) = device_id.trim().parse::<u32>() else {
        return false;
    };
    let addr = AudioObjectPropertyAddress {
        selector: K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE,
        scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
    };
    let st = unsafe {
        AudioObjectSetPropertyData(
            K_AUDIO_OBJECT_SYSTEM_OBJECT,
            &addr,
            0,
            std::ptr::null(),
            std::mem::size_of::<u32>() as u32,
            (&id as *const u32).cast(),
        )
    };
    st == 0
}

pub fn start_volume_monitor(
    wake_volume: Arc<dyn Fn(bool) + Send + Sync>,
    wake_devices: Arc<dyn Fn() + Send + Sync>,
    volume_latest: Arc<Mutex<VolumeState>>,
    devices_latest: Arc<Mutex<Vec<AudioDevice>>>,
) {
    let _ = std::thread::Builder::new()
        .name("audio-macos".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            let sync = |silent: bool, check_devices: bool| {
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
                if check_devices {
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
                }
            };

            sync(true, true);
            let mut tick: u32 = 0;
            loop {
                std::thread::sleep(Duration::from_millis(600));
                tick = tick.wrapping_add(1);
                sync(false, tick.is_multiple_of(5));
            }
        });
}

/// Plays a 3-chime completion alert asynchronously via `afplay` on macOS without blocking UI.
pub fn play_focus_complete_chime() {
    let _ = std::thread::Builder::new()
        .name("focus-chime".to_string())
        .stack_size(256 * 1024)
        .spawn(|| {
            for i in 0..3 {
                let _ = std::process::Command::new("afplay")
                    .arg("/System/Library/Sounds/Glass.aiff")
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
                if i < 2 {
                    std::thread::sleep(Duration::from_millis(1500));
                }
            }
        });
}
