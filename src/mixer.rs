//! Per-app volume, like the Windows Volume Mixer. Windows only for now; elsewhere the page shows
//! just the main speaker.

/// Id of the "System sounds" entry.
pub const SYSTEM_SOUNDS_ID: u64 = 1;

/// One app (all of its audio sessions together) in the mixer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixerApp {
    pub id: u64,
    pub name: String,
    pub level: u32,
    pub muted: bool,
}

#[cfg(target_os = "windows")]
pub use platform::{start_mixer_service, MixerController};

#[cfg(target_os = "windows")]
mod platform {
    use super::{MixerApp, SYSTEM_SOUNDS_ID};
    use std::collections::HashMap;
    use std::hash::{Hash, Hasher};
    use std::sync::mpsc::{self, RecvTimeoutError, Sender};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use windows::core::{Interface, GUID, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, S_OK, WPARAM};
    use windows::Win32::Media::Audio::{
        eRender, AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionManager2,
        IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

    enum Cmd {
        Refresh,
        SetLevel(u64, u32),
        SetMute(u64, bool),
    }

    pub struct MixerController {
        pub latest: Arc<Mutex<Vec<MixerApp>>>,
        tx: Sender<Cmd>,
    }

    impl MixerController {
        pub fn refresh(&self) {
            let _ = self.tx.send(Cmd::Refresh);
        }
        pub fn set_level(&self, id: u64, level: u32) {
            let _ = self.tx.send(Cmd::SetLevel(id, level.min(100)));
        }
        pub fn set_mute(&self, id: u64, muted: bool) {
            let _ = self.tx.send(Cmd::SetMute(id, muted));
        }
    }

    /// Starts the worker that talks to Core Audio. It sleeps until the mixer page asks for
    /// something, and posts `msg_id` when the list has changed.
    pub fn start_mixer_service(hwnd_raw: isize, msg_id: u32) -> MixerController {
        let latest = Arc::new(Mutex::new(Vec::new()));
        let (tx, rx) = mpsc::channel::<Cmd>();
        let latest_bg = latest.clone();
        let _ = std::thread::Builder::new()
            .name("audio-mixer".to_string())
            .stack_size(256 * 1024)
            .spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                let mut sessions: Vec<Session> = Vec::new();
                loop {
                    let first = if sessions.is_empty() {
                        match rx.recv() {
                            Ok(c) => c,
                            Err(_) => break,
                        }
                    } else {
                        match rx.recv_timeout(Duration::from_secs(5)) {
                            Ok(c) => c,
                            // Page closed: do not keep other apps' sessions alive.
                            Err(RecvTimeoutError::Timeout) => {
                                sessions.clear();
                                continue;
                            }
                            Err(RecvTimeoutError::Disconnected) => break,
                        }
                    };
                    let mut refresh = false;
                    let mut sets: Vec<Cmd> = Vec::new();
                    for cmd in std::iter::once(first).chain(rx.try_iter()) {
                        match cmd {
                            Cmd::Refresh => refresh = true,
                            // While dragging, only the newest level for an app matters.
                            Cmd::SetLevel(id, _) => {
                                sets.retain(|c| !matches!(c, Cmd::SetLevel(i, _) if *i == id));
                                sets.push(cmd);
                            }
                            Cmd::SetMute(..) => sets.push(cmd),
                        }
                    }
                    if sessions.is_empty() || refresh {
                        sessions = list_sessions();
                    }
                    for cmd in &sets {
                        apply(&sessions, cmd);
                    }
                    if !refresh {
                        continue;
                    }
                    let next = group(&sessions);
                    let changed = latest_bg.lock().is_ok_and(|mut g| {
                        let changed = *g != next;
                        *g = next;
                        changed
                    });
                    if changed {
                        unsafe {
                            let hwnd = HWND(hwnd_raw as *mut _);
                            let _ = PostMessageW(hwnd, msg_id, WPARAM(0), LPARAM(0));
                        }
                    }
                }
            });
        MixerController { latest, tx }
    }

    struct Session {
        id: u64,
        name: String,
        volume: ISimpleAudioVolume,
    }

    fn apply(sessions: &[Session], cmd: &Cmd) {
        let ctx: *const GUID = std::ptr::null();
        for s in sessions {
            unsafe {
                match *cmd {
                    Cmd::SetLevel(id, level) if id == s.id => {
                        let _ = s.volume.SetMasterVolume(level as f32 / 100.0, ctx);
                        if level > 0 {
                            let _ = s.volume.SetMute(false, ctx);
                        }
                    }
                    Cmd::SetMute(id, muted) if id == s.id => {
                        let _ = s.volume.SetMute(muted, ctx);
                    }
                    _ => {}
                }
            }
        }
    }

    /// One entry per app: system sounds first, then apps by name.
    fn group(sessions: &[Session]) -> Vec<MixerApp> {
        let mut out: Vec<MixerApp> = Vec::new();
        for s in sessions {
            let (Ok(level), Ok(muted)) =
                (unsafe { s.volume.GetMasterVolume() }, unsafe { s.volume.GetMute() })
            else {
                continue;
            };
            let level = (level * 100.0).round().clamp(0.0, 100.0) as u32;
            let muted = muted.as_bool();
            if let Some(app) = out.iter_mut().find(|a| a.id == s.id) {
                app.level = app.level.max(level);
                app.muted &= muted;
            } else {
                out.push(MixerApp { id: s.id, name: s.name.clone(), level, muted });
            }
        }
        out.sort_by_cached_key(|a| (a.id != SYSTEM_SOUNDS_ID, a.name.to_lowercase(), a.id));
        out
    }

    /// Every open audio session on every active output, so apps sent to another device show too.
    fn list_sessions() -> Vec<Session> {
        let mut out = Vec::new();
        let mut paths: HashMap<u32, Option<String>> = HashMap::new();
        unsafe {
            let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            else {
                return out;
            };
            let Ok(devices) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else {
                return out;
            };
            for d in 0..devices.GetCount().unwrap_or(0) {
                let Ok(list) = devices
                    .Item(d)
                    .and_then(|dev| dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None))
                    .and_then(|m| m.GetSessionEnumerator())
                else {
                    continue;
                };
                for i in 0..list.GetCount().unwrap_or(0) {
                    let Ok(ctl) = list.GetSession(i) else { continue };
                    if ctl.GetState().is_ok_and(|st| st == AudioSessionStateExpired) {
                        continue;
                    }
                    let (Ok(ctl2), Ok(volume)) =
                        (ctl.cast::<IAudioSessionControl2>(), ctl.cast::<ISimpleAudioVolume>())
                    else {
                        continue;
                    };
                    if ctl2.IsSystemSoundsSession() == S_OK {
                        out.push(Session { id: SYSTEM_SOUNDS_ID, name: String::new(), volume });
                        continue;
                    }
                    let pid = ctl2.GetProcessId().unwrap_or(0);
                    if pid == 0 || pid == std::process::id() {
                        continue;
                    }
                    let Some(path) = paths.entry(pid).or_insert_with(|| process_path(pid)) else {
                        continue;
                    };
                    out.push(Session {
                        id: app_id(path),
                        name: crate::media::prettify_app_id(path),
                        volume,
                    });
                }
            }
        }
        out
    }

    fn app_id(path: &str) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        path.to_lowercase().hash(&mut h);
        h.finish().max(SYSTEM_SOUNDS_ID + 1)
    }

    fn process_path(pid: u32) -> Option<String> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(handle);
            (ok && len > 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn app_ids_ignore_case_and_never_collide_with_system_sounds() {
            let a = app_id(r"C:\Apps\Discord.exe");
            assert_eq!(a, app_id(r"c:\apps\discord.EXE"));
            assert_ne!(a, app_id(r"C:\Apps\firefox.exe"));
            assert!(a > SYSTEM_SOUNDS_ID);
        }
    }
}
