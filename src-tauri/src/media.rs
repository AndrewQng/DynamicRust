use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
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
    use std::time::Duration;
    use tauri::{AppHandle, Emitter};
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    use windows::Storage::Streams::DataReader;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    fn prettify_app_id(raw: &str) -> String {
        let lower = raw.to_lowercase();
        if lower.contains("spotify") {
            return "Spotify".to_string();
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
        if lower.contains("vlc") {
            return "VLC".to_string();
        }
        if lower.contains("applemusic") || lower.contains("itunes") {
            return "Apple Music".to_string();
        }
        if lower.contains("music") {
            return "Music".to_string();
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

    fn read_thumbnail(
        session: &GlobalSystemMediaTransportControlsSession,
    ) -> Option<String> {
        let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
        let thumb_ref = props.Thumbnail().ok()?;
        let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
        let size = stream.Size().ok()?;
        if size == 0 || size > 3_000_000 {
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
    ) -> (Option<GlobalSystemMediaTransportControlsSession>, usize, usize) {
        let sessions = match manager.GetSessions() {
            Ok(s) => s,
            Err(_) => return (None, 0, 0),
        };
        let count = sessions.Size().unwrap_or(0) as usize;
        if count == 0 {
            *pinned_index = None;
            return (None, 0, 0);
        }

        if let Some(idx) = *pinned_index {
            if idx < count {
                if let Ok(s) = sessions.GetAt(idx as u32) {
                    return (Some(s), idx, count);
                }
            } else {
                *pinned_index = None;
            }
        }

        // Prefer currently playing session, else current session, else index 0
        for i in 0..count {
            if let Ok(s) = sessions.GetAt(i as u32) {
                if let Ok(info) = s.GetPlaybackInfo() {
                    if info.PlaybackStatus().ok()
                        == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                    {
                        return (Some(s), i, count);
                    }
                }
            }
        }

        if let Ok(curr) = manager.GetCurrentSession() {
            let curr_id = curr.SourceAppUserModelId().ok().map(|s| s.to_string());
            for i in 0..count {
                if let Ok(s) = sessions.GetAt(i as u32) {
                    if s.SourceAppUserModelId().ok().map(|v| v.to_string()) == curr_id {
                        return (Some(s), i, count);
                    }
                }
            }
            return (Some(curr), 0, count);
        }

        (sessions.GetAt(0).ok(), 0, count)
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

            loop {
                if manager.is_none() {
                    if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                    {
                        if let Ok(m) = op.get() {
                            manager = Some(m);
                        }
                    }
                }

                // Process queued commands promptly
                while let Ok(cmd) = rx.try_recv() {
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
                                    pinned_index = Some(next);
                                }
                            }
                            other => {
                                let (sess, _, _) = pick_session(mgr, &mut pinned_index);
                                if let Some(s) = sess {
                                    match other {
                                        MediaCommand::TogglePlay => {
                                            let _ = s.TryTogglePlayPauseAsync();
                                        }
                                        MediaCommand::Next => {
                                            let _ = s.TrySkipNextAsync();
                                        }
                                        MediaCommand::Previous => {
                                            let _ = s.TrySkipPreviousAsync();
                                        }
                                        MediaCommand::Seek(secs) => {
                                            let ticks = (secs.max(0.0) * 10_000_000.0) as i64;
                                            let _ = s.TryChangePlaybackPositionAsync(ticks);
                                        }
                                        MediaCommand::SwitchSession(_) => {}
                                    }
                                }
                            }
                        }
                    }
                }

                let mut next_info = MediaInfo::default();
                if let Some(ref mgr) = manager {
                    let (sess_opt, idx, count) = pick_session(mgr, &mut pinned_index);
                    if let Some(session) = sess_opt {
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
                                next_info.album =
                                    props.AlbumTitle().map(|s| s.to_string()).unwrap_or_default();
                            }
                        }

                        if let Ok(tl) = session.GetTimelineProperties() {
                            let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0) as f64;
                            let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0) as f64;
                            let pos = tl.Position().map(|t| t.Duration).unwrap_or(0) as f64;
                            next_info.duration_secs = ((end - start).max(0.0)) / 10_000_000.0;
                            next_info.position_secs = ((pos - start).max(0.0)) / 10_000_000.0;
                        }

                        let key = format!(
                            "{}|{}|{}",
                            next_info.app_name, next_info.title, next_info.artist
                        );
                        if key != cached_track_key {
                            cached_track_key = key;
                            cached_thumb = read_thumbnail(&session);
                        }
                        next_info.thumbnail = cached_thumb.clone();
                    } else {
                        cached_track_key.clear();
                        cached_thumb = None;
                    }
                }

                if let Ok(mut guard) = latest.lock() {
                    *guard = next_info.clone();
                }
                let _ = app.emit("media-updated", next_info);
                std::thread::sleep(Duration::from_millis(450));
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
