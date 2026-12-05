use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub has_session: bool,
    pub is_playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub app_name: String,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub thumbnail: Option<String>,
    pub thumbnail_id: u64,
    pub session_index: usize,
    pub session_count: usize,
}

#[derive(Debug, Clone)]
pub enum MediaCommand {
    TogglePlay,
    Next,
    Previous,
    Seek(f64),
    SwitchSession(i32),
}

pub struct MediaController {
    pub latest: Arc<Mutex<MediaInfo>>,
    pub tx: std::sync::mpsc::Sender<MediaCommand>,
}

#[cfg(windows)]
mod win_media {
    use super::{MediaCommand, MediaInfo};
    use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
    use std::sync::mpsc::Receiver;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    use tauri::{AppHandle, Emitter};
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    use windows::Storage::Streams::DataReader;
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
        VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible,
    };

    fn current_winrt_ticks() -> i64 {
        let dur = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        (dur.as_secs() as i64 + 11_644_473_600) * 10_000_000 + (dur.subsec_nanos() as i64 / 100)
    }

    fn prettify_app_id(raw: &str) -> String {
        let lower = raw.to_lowercase();
        if lower.contains("spotify") {
            return "Spotify".to_string();
        }
        if lower.contains("coccoc") || lower.contains("browser.exe") {
            return "Cốc Cốc".to_string();
        }
        if lower.contains("chrome") {
            return "Chrome".to_string();
        }
        if lower.contains("msedge") || lower.contains("edge") {
            return "Edge".to_string();
        }
        if lower.contains("firefox") {
            return "Firefox".to_string();
        }
        if lower.contains("brave") {
            return "Brave".to_string();
        }
        if lower.contains("opera") {
            return "Opera".to_string();
        }
        if lower.contains("vivaldi") {
            return "Vivaldi".to_string();
        }
        if lower.contains("zen") {
            return "Zen".to_string();
        }
        if lower.contains("vlc") {
            return "VLC".to_string();
        }
        if lower.contains("applemusic") || lower.contains("itunes") {
            return "Apple Music".to_string();
        }
        if lower.contains("youtube") {
            return "YouTube".to_string();
        }
        let cleaned = raw
            .split('!')
            .next()
            .unwrap_or(raw)
            .split('.')
            .last()
            .unwrap_or(raw)
            .trim_end_matches(".exe");
        if cleaned.is_empty() {
            "Media".to_string()
        } else {
            cleaned.to_string()
        }
    }

    fn send_hardware_media_key(vk: VIRTUAL_KEY) {
        let inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            },
        ];
        unsafe {
            SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }

    fn detect_youtube_window_fallback() -> Option<MediaInfo> {
        struct YtSearch {
            found: Option<(String, String)>,
        }
        unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = &mut *(lparam.0 as *mut YtSearch);
            if ctx.found.is_some() || !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 8 {
                return BOOL(1);
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let copied = GetWindowTextW(hwnd, &mut buf);
            if copied <= 0 {
                return BOOL(1);
            }
            let title = String::from_utf16_lossy(&buf[..copied as usize]);
            if let Some(pos) = title.find(" - YouTube Music") {
                let song = title[..pos].trim().to_string();
                if !song.is_empty() {
                    ctx.found = Some((song, "YouTube Music".to_string()));
                    return BOOL(0);
                }
            } else if let Some(pos) = title.find(" - YouTube") {
                let song = title[..pos].trim().to_string();
                if !song.is_empty() {
                    ctx.found = Some((song, "YouTube".to_string()));
                    return BOOL(0);
                }
            }
            BOOL(1)
        }

        let mut search = YtSearch { found: None };
        unsafe {
            let _ = EnumWindows(Some(cb), LPARAM(&mut search as *mut _ as isize));
        }

        search.found.map(|(song, source)| MediaInfo {
            has_session: true,
            is_playing: true,
            title: song,
            artist: "YouTube Browser Tab".to_string(),
            album: String::new(),
            app_name: source,
            position_secs: 0.0,
            duration_secs: 0.0,
            thumbnail: None,
            thumbnail_id: 0,
            session_index: 0,
            session_count: 1,
        })
    }

    fn read_thumbnail(session: &GlobalSystemMediaTransportControlsSession) -> Option<String> {
        let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
        let thumb_ref = props.Thumbnail().ok()?;
        let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
        let size = stream.Size().ok()?;
        if size == 0 || size > 1_500_000 {
            return None;
        }
        let reader = DataReader::CreateDataReader(&stream).ok()?;
        let loaded = reader.LoadAsync(size as u32).ok()?.get().ok()?;
        let mut buf = vec![0u8; loaded as usize];
        reader.ReadBytes(&mut buf).ok()?;

        let mime = if buf.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
            "image/png"
        } else if buf.starts_with(&[0xFF, 0xD8, 0xFF]) {
            "image/jpeg"
        } else if buf.starts_with(b"RIFF") {
            "image/webp"
        } else {
            "image/png"
        };
        Some(format!("data:{mime};base64,{}", B64.encode(&buf)))
    }

    fn pick_session(
        manager: &GlobalSystemMediaTransportControlsSessionManager,
        pinned_index: &mut Option<usize>,
    ) -> Result<(Option<GlobalSystemMediaTransportControlsSession>, usize, usize), ()> {
        let sessions = manager.GetSessions().map_err(|_| ())?;
        let count = sessions.Size().unwrap_or(0) as usize;
        if count == 0 {
            *pinned_index = None;
            return Ok((None, 0, 0));
        }

        if let Some(idx) = *pinned_index {
            if idx < count {
                if let Ok(s) = sessions.GetAt(idx as u32) {
                    return Ok((Some(s), idx, count));
                }
            } else {
                *pinned_index = None;
            }
        }

        for i in 0..count {
            if let Ok(s) = sessions.GetAt(i as u32) {
                if let Ok(info) = s.GetPlaybackInfo() {
                    if info.PlaybackStatus().ok()
                        == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                    {
                        return Ok((Some(s), i, count));
                    }
                }
            }
        }

        if let Ok(curr) = manager.GetCurrentSession() {
            let curr_id = curr.SourceAppUserModelId().ok().map(|s| s.to_string());
            for i in 0..count {
                if let Ok(s) = sessions.GetAt(i as u32) {
                    if s.SourceAppUserModelId().ok().map(|v| v.to_string()) == curr_id {
                        return Ok((Some(s), i, count));
                    }
                }
            }
            return Ok((Some(curr), 0, count));
        }

        Ok((sessions.GetAt(0).ok(), 0, count))
    }

    fn execute_command(
        cmd: MediaCommand,
        manager: &Option<GlobalSystemMediaTransportControlsSessionManager>,
        pinned_index: &mut Option<usize>,
    ) {
        let mut handled_by_smtc = false;
        if let Some(ref mgr) = manager {
            match cmd {
                MediaCommand::SwitchSession(delta) => {
                    let count = mgr
                        .GetSessions()
                        .ok()
                        .and_then(|s| s.Size().ok())
                        .unwrap_or(0) as usize;
                    if count > 1 {
                        let cur = pinned_index.unwrap_or(0) as i32;
                        let next = (cur + delta).rem_euclid(count as i32) as usize;
                        *pinned_index = Some(next);
                    }
                    handled_by_smtc = true;
                }
                ref other => {
                    if let Ok((Some(s), _, _)) = pick_session(mgr, pinned_index) {
                        handled_by_smtc = true;
                        match other {
                            MediaCommand::TogglePlay => {
                                if let Ok(op) = s.TryTogglePlayPauseAsync() {
                                    let _ = op.get();
                                }
                            }
                            MediaCommand::Next => {
                                if let Ok(op) = s.TrySkipNextAsync() {
                                    let _ = op.get();
                                }
                            }
                            MediaCommand::Previous => {
                                if let Ok(op) = s.TrySkipPreviousAsync() {
                                    let _ = op.get();
                                }
                            }
                            MediaCommand::Seek(secs) => {
                                let start_ticks = s
                                    .GetTimelineProperties()
                                    .ok()
                                    .and_then(|t| t.StartTime().ok())
                                    .map(|t| t.Duration)
                                    .unwrap_or(0);
                                let target_ticks =
                                    start_ticks + (secs.max(0.0) * 10_000_000.0).round() as i64;
                                if let Ok(op) = s.TryChangePlaybackPositionAsync(target_ticks) {
                                    let _ = op.get();
                                }
                            }
                            MediaCommand::SwitchSession(_) => {}
                        }
                    }
                }
            }
        }

        if !handled_by_smtc {
            match cmd {
                MediaCommand::TogglePlay => send_hardware_media_key(VK_MEDIA_PLAY_PAUSE),
                MediaCommand::Next => send_hardware_media_key(VK_MEDIA_NEXT_TRACK),
                MediaCommand::Previous => send_hardware_media_key(VK_MEDIA_PREV_TRACK),
                _ => {}
            }
        }
    }

    pub fn spawn_media_thread(
        app: AppHandle,
        latest: Arc<Mutex<MediaInfo>>,
        rx: Receiver<MediaCommand>,
    ) {
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }

            let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
            let mut pinned_index: Option<usize> = None;
            let mut cached_track_key = String::new();
            let mut cached_thumb: Option<String> = None;
            let mut cached_thumb_id: u64 = 0;
            let mut last_emitted_thumb_id: u64 = 0;
            let mut thumb_retries: u8 = 0;
            let mut pending_cmd: Option<MediaCommand> = None;

            loop {
                if manager.is_none() {
                    if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                    {
                        if let Ok(m) = op.get() {
                            manager = Some(m);
                        }
                    }
                }

                // Execute the woken command AND any queued commands — NEVER drop commands!
                let mut had_command = false;
                if let Some(cmd) = pending_cmd.take() {
                    execute_command(cmd, &manager, &mut pinned_index);
                    had_command = true;
                }
                while let Ok(cmd) = rx.try_recv() {
                    execute_command(cmd, &manager, &mut pinned_index);
                    had_command = true;
                }
                if had_command {
                    // Brief settle so browser/Spotify updates SMTC timeline before we re-read
                    std::thread::sleep(Duration::from_millis(60));
                }

                let mut next_info = MediaInfo::default();
                let mut manager_failed = false;

                if let Some(ref mgr) = manager {
                    match pick_session(mgr, &mut pinned_index) {
                        Ok((Some(session), idx, count)) => {
                            next_info.has_session = true;
                            next_info.session_index = idx;
                            next_info.session_count = count;

                            if let Ok(app_id) = session.SourceAppUserModelId() {
                                next_info.app_name = prettify_app_id(&app_id.to_string());
                            }

                            if let Ok(pb) = session.GetPlaybackInfo() {
                                next_info.is_playing = pb.PlaybackStatus().ok()
                                    == Some(
                                        GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing,
                                    );
                            }

                            if let Ok(op) = session.TryGetMediaPropertiesAsync() {
                                if let Ok(props) = op.get() {
                                    next_info.title =
                                        props.Title().map(|s| s.to_string()).unwrap_or_default();
                                    next_info.artist =
                                        props.Artist().map(|s| s.to_string()).unwrap_or_default();
                                    next_info.album = props
                                        .AlbumTitle()
                                        .map(|s| s.to_string())
                                        .unwrap_or_default();
                                }
                            }

                            if let Ok(tl) = session.GetTimelineProperties() {
                                let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0) as f64;
                                let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0) as f64;
                                let raw_pos = tl.Position().map(|t| t.Duration).unwrap_or(0) as f64;
                                let dur_secs = ((end - start).max(0.0)) / 10_000_000.0;
                                let mut pos_secs = ((raw_pos - start).max(0.0)) / 10_000_000.0;

                                // Compensate for elapsed time since SMTC's LastUpdatedTime when playing!
                                if next_info.is_playing && dur_secs > 0.0 {
                                    if let Ok(updated) = tl.LastUpdatedTime() {
                                        if updated.UniversalTime > 0 {
                                            let elapsed = (current_winrt_ticks()
                                                - updated.UniversalTime)
                                                as f64
                                                / 10_000_000.0;
                                            if elapsed > 0.0 && elapsed < dur_secs + 5.0 {
                                                pos_secs = (pos_secs + elapsed).min(dur_secs);
                                            }
                                        }
                                    }
                                }

                                next_info.duration_secs = dur_secs.floor();
                                next_info.position_secs = pos_secs.floor();
                            }

                            let key = format!(
                                "{}|{}|{}",
                                next_info.app_name, next_info.title, next_info.artist
                            );
                            if key != cached_track_key {
                                cached_track_key = key;
                                cached_thumb = read_thumbnail(&session);
                                cached_thumb_id = if cached_thumb.is_some() {
                                    cached_thumb_id.wrapping_add(1).max(1)
                                } else {
                                    0
                                };
                                thumb_retries = 0;
                            } else if cached_thumb.is_none() && thumb_retries < 4 {
                                thumb_retries += 1;
                                cached_thumb = read_thumbnail(&session);
                                if cached_thumb.is_some() {
                                    cached_thumb_id = cached_thumb_id.wrapping_add(1).max(1);
                                }
                            }
                            next_info.thumbnail = cached_thumb.clone();
                            next_info.thumbnail_id = cached_thumb_id;
                        }
                        Ok((None, _, _)) => {
                            cached_track_key.clear();
                            cached_thumb = None;
                            cached_thumb_id = 0;
                            thumb_retries = 0;
                            if let Some(yt) = detect_youtube_window_fallback() {
                                next_info = yt;
                            }
                        }
                        Err(_) => {
                            manager_failed = true;
                        }
                    }
                }

                if manager_failed {
                    manager = None;
                }

                let mut changed = false;
                if let Ok(mut guard) = latest.lock() {
                    if *guard != next_info {
                        *guard = next_info.clone();
                        changed = true;
                    }
                }
                if changed {
                    // Zero-bloat IPC: omit repeating massive base64 album art every second when thumbnail_id is unchanged
                    let mut emit_payload = next_info.clone();
                    if emit_payload.thumbnail_id != 0
                        && emit_payload.thumbnail_id == last_emitted_thumb_id
                    {
                        emit_payload.thumbnail = None;
                    } else {
                        last_emitted_thumb_id = emit_payload.thumbnail_id;
                    }
                    let _ = app.emit("media-updated", emit_payload);
                }

                // Adaptive polling: 750ms while playing, 1500ms while paused/idle; wakes immediately on commands
                let wait_ms = if next_info.is_playing { 750 } else { 1500 };
                if let Ok(cmd) = rx.recv_timeout(Duration::from_millis(wait_ms)) {
                    pending_cmd = Some(cmd);
                }
            }
        });
    }
}

pub fn start_media_service(app: AppHandle) -> MediaController {
    let latest = Arc::new(Mutex::new(MediaInfo::default()));
    let (tx, rx) = std::sync::mpsc::channel();

    #[cfg(windows)]
    win_media::spawn_media_thread(app, latest.clone(), rx);

    #[cfg(not(windows))]
    {
        let _ = (app, rx);
    }

    MediaController { latest, tx }
}
