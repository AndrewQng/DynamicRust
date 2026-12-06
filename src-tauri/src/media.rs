use std::hash::{Hash, Hasher};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
use windows::Media::Control::{
    CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionMediaProperties,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus, MediaPropertiesChangedEventArgs,
    PlaybackInfoChangedEventArgs, SessionsChangedEventArgs, TimelinePropertiesChangedEventArgs,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible, PostMessageW,
};

#[derive(Debug, Clone, Default)]
pub struct MediaInfo {
    pub has_session: bool,
    pub is_playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub app_name: String,
    pub position_secs: f64,
    pub duration_secs: f64,
    /// Raw encoded image bytes (PNG/JPEG/WebP) delivered ONCE on track change and immediately released after GPU decode.
    pub thumbnail_bytes: Option<Arc<Vec<u8>>>,
    pub thumbnail_id: u64,
    pub session_index: usize,
    pub session_count: usize,
}

impl PartialEq for MediaInfo {
    fn eq(&self, other: &Self) -> bool {
        self.has_session == other.has_session
            && self.is_playing == other.is_playing
            && self.title == other.title
            && self.artist == other.artist
            && self.album == other.album
            && self.app_name == other.app_name
            && self.position_secs == other.position_secs
            && self.duration_secs == other.duration_secs
            && self.thumbnail_id == other.thumbnail_id
            && self.session_index == other.session_index
            && self.session_count == other.session_count
    }
}

#[derive(Debug, Clone)]
pub enum MediaCommand {
    TogglePlay,
    Next,
    Previous,
    Seek(f64),
    SwitchSession(i32),
}

enum MediaMsg {
    Cmd(MediaCommand),
    PropsChanged,
    SmcEvent,
}

pub struct MediaController {
    pub latest: Arc<Mutex<MediaInfo>>,
    tx: Sender<MediaMsg>,
}

impl MediaController {
    pub fn send(&self, cmd: MediaCommand) {
        let _ = self.tx.send(MediaMsg::Cmd(cmd));
    }
}

fn current_winrt_ticks() -> i64 {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    (dur.as_secs() as i64 + 11_644_473_600) * 10_000_000 + (dur.subsec_nanos() as i64 / 100)
}

fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    let nb = needle.as_bytes();
    let hb = haystack.as_bytes();
    if nb.is_empty() || nb.len() > hb.len() {
        return false;
    }
    hb.windows(nb.len()).any(|w| w.eq_ignore_ascii_case(nb))
}

fn prettify_app_id(raw: &str) -> String {
    if contains_ascii_ci(raw, "spotify") {
        return "Spotify".to_string();
    }
    if contains_ascii_ci(raw, "coccoc") || contains_ascii_ci(raw, "browser.exe") {
        return "Cốc Cốc".to_string();
    }
    if contains_ascii_ci(raw, "chrome") {
        return "Chrome".to_string();
    }
    if contains_ascii_ci(raw, "msedge") || contains_ascii_ci(raw, "edge") {
        return "Edge".to_string();
    }
    if contains_ascii_ci(raw, "firefox") {
        return "Firefox".to_string();
    }
    if contains_ascii_ci(raw, "brave") {
        return "Brave".to_string();
    }
    if contains_ascii_ci(raw, "opera") {
        return "Opera".to_string();
    }
    if contains_ascii_ci(raw, "vivaldi") {
        return "Vivaldi".to_string();
    }
    if contains_ascii_ci(raw, "zen") {
        return "Zen".to_string();
    }
    if contains_ascii_ci(raw, "vlc") {
        return "VLC".to_string();
    }
    if contains_ascii_ci(raw, "applemusic") || contains_ascii_ci(raw, "itunes") {
        return "Apple Music".to_string();
    }
    if contains_ascii_ci(raw, "youtube") {
        return "YouTube".to_string();
    }
    let cleaned = raw
        .split('!')
        .next()
        .unwrap_or(raw)
        .split('.')
        .next_back()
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
        buf: [u16; 256],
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
        let copied = GetWindowTextW(hwnd, &mut ctx.buf);
        if copied <= 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&ctx.buf[..copied as usize]);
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

    let mut search = YtSearch {
        buf: [0u16; 256],
        found: None,
    };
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
        thumbnail_bytes: None,
        thumbnail_id: 0,
        session_index: 0,
        session_count: 1,
    })
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.len().hash(&mut h);
    bytes.hash(&mut h);
    h.finish()
}

fn read_thumbnail_from_props(
    props: &GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<Arc<Vec<u8>>> {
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
    Some(Arc::new(buf))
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

/// Manages WinRT SMTC event subscriptions cleanly (unregisters previous tokens on session switch).
struct WatchedSession {
    app_id: String,
    session: GlobalSystemMediaTransportControlsSession,
    tok_props: Option<EventRegistrationToken>,
    tok_playback: Option<EventRegistrationToken>,
    tok_timeline: Option<EventRegistrationToken>,
}

impl WatchedSession {
    fn attach(
        app_id: String,
        session: GlobalSystemMediaTransportControlsSession,
        tx: &Sender<MediaMsg>,
    ) -> Self {
        let tx1 = tx.clone();
        let tok_props = session
            .MediaPropertiesChanged(&TypedEventHandler::<
                GlobalSystemMediaTransportControlsSession,
                MediaPropertiesChangedEventArgs,
            >::new(move |_, _| {
                let _ = tx1.send(MediaMsg::PropsChanged);
                Ok(())
            }))
            .ok();

        let tx2 = tx.clone();
        let tok_playback = session
            .PlaybackInfoChanged(&TypedEventHandler::<
                GlobalSystemMediaTransportControlsSession,
                PlaybackInfoChangedEventArgs,
            >::new(move |_, _| {
                let _ = tx2.send(MediaMsg::SmcEvent);
                Ok(())
            }))
            .ok();

        let tx3 = tx.clone();
        let tok_timeline = session
            .TimelinePropertiesChanged(&TypedEventHandler::<
                GlobalSystemMediaTransportControlsSession,
                TimelinePropertiesChangedEventArgs,
            >::new(move |_, _| {
                let _ = tx3.send(MediaMsg::SmcEvent);
                Ok(())
            }))
            .ok();

        Self {
            app_id,
            session,
            tok_props,
            tok_playback,
            tok_timeline,
        }
    }
}

impl Drop for WatchedSession {
    fn drop(&mut self) {
        if let Some(tok) = self.tok_props.take() {
            let _ = self.session.RemoveMediaPropertiesChanged(tok);
        }
        if let Some(tok) = self.tok_playback.take() {
            let _ = self.session.RemovePlaybackInfoChanged(tok);
        }
        if let Some(tok) = self.tok_timeline.take() {
            let _ = self.session.RemoveTimelinePropertiesChanged(tok);
        }
    }
}

fn attach_manager_events(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
    tx: &Sender<MediaMsg>,
) -> bool {
    let tx1 = tx.clone();
    let ok1 = mgr
        .SessionsChanged(&TypedEventHandler::<
            GlobalSystemMediaTransportControlsSessionManager,
            SessionsChangedEventArgs,
        >::new(move |_, _| {
            let _ = tx1.send(MediaMsg::SmcEvent);
            Ok(())
        }))
        .is_ok();

    let tx2 = tx.clone();
    let ok2 = mgr
        .CurrentSessionChanged(&TypedEventHandler::<
            GlobalSystemMediaTransportControlsSessionManager,
            CurrentSessionChangedEventArgs,
        >::new(move |_, _| {
            let _ = tx2.send(MediaMsg::SmcEvent);
            Ok(())
        }))
        .is_ok();

    ok1 || ok2
}

fn spawn_media_thread(
    hwnd_raw: isize,
    msg_id: u32,
    latest: Arc<Mutex<MediaInfo>>,
    tx_events: Sender<MediaMsg>,
    rx: Receiver<MediaMsg>,
) {
    let _ = std::thread::Builder::new()
        .name("media-smtc".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }

            let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
            let mut mgr_events_ok = false;
            let mut watched_session: Option<WatchedSession> = None;
            let mut pinned_index: Option<usize> = None;
            let mut cached_track_key = String::new();
            let mut next_thumb_id: u64 = 0;
            let mut cached_thumb_id: u64 = 0;
            let mut cached_thumb_hash: u64 = 0;
            let mut post_track_thumb_checks: u8 = 8;
            let mut session_lost_at: Option<Instant> = None;
            let mut empty_title_since: Option<Instant> = None;
            let mut pending_msg: Option<MediaMsg> = None;

            loop {
                if manager.is_none() {
                    if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                    {
                        if let Ok(m) = op.get() {
                            mgr_events_ok = attach_manager_events(&m, &tx_events);
                            manager = Some(m);
                        }
                    }
                }

                let mut had_command = false;
                let mut props_changed = false;
                let mut handle_msg = |msg: MediaMsg,
                                      mgr: &Option<GlobalSystemMediaTransportControlsSessionManager>,
                                      pinned: &mut Option<usize>| match msg {
                    MediaMsg::Cmd(cmd) => {
                        execute_command(cmd, mgr, pinned);
                        had_command = true;
                        props_changed = true;
                    }
                    MediaMsg::PropsChanged => {
                        props_changed = true;
                    }
                    MediaMsg::SmcEvent => {}
                };

                if let Some(msg) = pending_msg.take() {
                    handle_msg(msg, &manager, &mut pinned_index);
                }
                while let Ok(msg) = rx.try_recv() {
                    handle_msg(msg, &manager, &mut pinned_index);
                }
                if had_command {
                    std::thread::sleep(Duration::from_millis(45));
                }

                let mut next_info = MediaInfo::default();
                let mut manager_failed = false;
                let mut hold_previous_ui = false;

                if let Some(ref mgr) = manager {
                    match pick_session(mgr, &mut pinned_index) {
                        Ok((Some(session), idx, count)) => {
                            session_lost_at = None;
                            let raw_app_id = session
                                .SourceAppUserModelId()
                                .map(|s| s.to_string())
                                .unwrap_or_default();

                            // Subscribe to WinRT events for the active session (0 polling!)
                            let need_rebind = watched_session
                                .as_ref()
                                .map(|w| w.app_id != raw_app_id)
                                .unwrap_or(true);
                            if need_rebind {
                                drop(watched_session.take());
                                watched_session = Some(WatchedSession::attach(
                                    raw_app_id.clone(),
                                    session.clone(),
                                    &tx_events,
                                ));
                            }

                            next_info.has_session = true;
                            next_info.session_index = idx;
                            next_info.session_count = count;
                            next_info.app_name = prettify_app_id(&raw_app_id);

                            if let Ok(pb) = session.GetPlaybackInfo() {
                                next_info.is_playing = pb.PlaybackStatus().ok()
                                    == Some(
                                        GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing,
                                    );
                            }
                            let media_props = session
                                .TryGetMediaPropertiesAsync()
                                .ok()
                                .and_then(|op| op.get().ok());
                            if let Some(ref props) = media_props {
                                next_info.title =
                                    props.Title().map(|s| s.to_string()).unwrap_or_default();
                                next_info.artist =
                                    props.Artist().map(|s| s.to_string()).unwrap_or_default();
                                next_info.album = props
                                    .AlbumTitle()
                                    .map(|s| s.to_string())
                                    .unwrap_or_default();
                            }

                            // Chrome/YouTube briefly creates a new SMTC session with empty title
                            // while navigating between tracks — hold previous UI smoothly for up to 2.2s!
                            if next_info.title.trim().is_empty() && !cached_track_key.is_empty() {
                                let started = *empty_title_since.get_or_insert_with(Instant::now);
                                if started.elapsed() < Duration::from_millis(2200) {
                                    hold_previous_ui = true;
                                }
                            } else {
                                empty_title_since = None;
                            }

                            if !hold_previous_ui {
                                if let Ok(tl) = session.GetTimelineProperties() {
                                    let start =
                                        tl.StartTime().map(|t| t.Duration).unwrap_or(0) as f64;
                                    let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0) as f64;
                                    let raw_pos =
                                        tl.Position().map(|t| t.Duration).unwrap_or(0) as f64;
                                    let dur_secs = ((end - start).max(0.0)) / 10_000_000.0;
                                    let mut pos_secs = ((raw_pos - start).max(0.0)) / 10_000_000.0;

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

                                // Re-check thumbnail whenever track changes, MediaPropertiesChanged fires
                                // (e.g. Chrome replaces temporary Chrome logo with real YouTube art!),
                                // or during the first ~2s after switching tracks — while retaining 0 raw bytes in RAM!
                                let key = format!(
                                    "{}|{}|{}",
                                    next_info.app_name, next_info.title, next_info.artist
                                );
                                let track_changed = key != cached_track_key;
                                if track_changed {
                                    cached_track_key = key;
                                    // Do NOT clear cached_thumb_id here so UI seamlessly holds the previous
                                    // artwork with ZERO blank gap until the new track's real artwork arrives!
                                    post_track_thumb_checks = 0;
                                }
                                let should_check_thumb =
                                    track_changed || props_changed || post_track_thumb_checks < 8;
                                let mut fresh_thumb: Option<Arc<Vec<u8>>> = None;
                                if should_check_thumb {
                                    if !track_changed && post_track_thumb_checks < 8 {
                                        post_track_thumb_checks += 1;
                                    }
                                    if let Some(bytes) =
                                        media_props.as_ref().and_then(read_thumbnail_from_props)
                                    {
                                        let h = hash_bytes(&bytes);
                                        if h != cached_thumb_hash {
                                            cached_thumb_hash = h;
                                            next_thumb_id = next_thumb_id.wrapping_add(1).max(1);
                                            cached_thumb_id = next_thumb_id;
                                            fresh_thumb = Some(bytes);
                                        }
                                    }
                                }
                                next_info.thumbnail_bytes = fresh_thumb;
                                next_info.thumbnail_id = cached_thumb_id;
                            }
                        }
                        Ok((None, _, _)) => {
                            watched_session = None;
                            empty_title_since = None;
                            // Grace period (2.2s): Chrome tears down the old SMTC session briefly while
                            // navigating YouTube Video 1 -> Video 2. Hold previous track smoothly so
                            // "Ready for Music" NEVER flashes between songs!
                            if !cached_track_key.is_empty() {
                                let lost = *session_lost_at.get_or_insert_with(Instant::now);
                                if lost.elapsed() < Duration::from_millis(2200) {
                                    hold_previous_ui = true;
                                }
                            }
                            if !hold_previous_ui {
                                session_lost_at = None;
                                cached_track_key.clear();
                                cached_thumb_id = 0;
                                cached_thumb_hash = 0;
                                post_track_thumb_checks = 8;
                                if let Some(yt) = detect_youtube_window_fallback() {
                                    next_info = yt;
                                }
                            }
                        }
                        Err(_) => {
                            manager_failed = true;
                        }
                    }
                }

                if manager_failed {
                    watched_session = None;
                    manager = None;
                    mgr_events_ok = false;
                }

                let mut changed = false;
                if !hold_previous_ui {
                    if let Ok(mut guard) = latest.lock() {
                        // Preserve unread fresh thumbnail bytes if UI hasn't picked up the previous frame yet
                        let had_pending_bytes = guard.thumbnail_id == next_info.thumbnail_id
                            && next_info.thumbnail_bytes.is_none()
                            && guard.thumbnail_bytes.is_some();
                        if *guard != next_info || next_info.thumbnail_bytes.is_some() {
                            if had_pending_bytes {
                                next_info.thumbnail_bytes = guard.thumbnail_bytes.take();
                            }
                            *guard = next_info;
                            changed = true;
                        }
                    }
                }
                if changed {
                    unsafe {
                        let _ = PostMessageW(
                            HWND(hwnd_raw as *mut _),
                            msg_id,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }

                // Event-driven wait: SMTC events & user commands wake us instantaneously (<2ms)!
                // Fast check only during 2s track-transition / session-grace window.
                let (playing, has_sess) = latest
                    .lock()
                    .map(|g| (g.is_playing, g.has_session))
                    .unwrap_or((false, false));

                let wait_ms = if hold_previous_ui || (has_sess && post_track_thumb_checks < 8) {
                    250
                } else if !mgr_events_ok {
                    if playing { 1500 } else { 4000 }
                } else if playing {
                    10_000 // Sparse timeline drift resync; UI extrapolates smoothly & events fire instantly
                } else if has_sess {
                    30_000 // Paused session: 100% event-driven wake on resume/track change
                } else {
                    8_000 // Deep idle (only for YouTube window title fallback)
                };

                match rx.recv_timeout(Duration::from_millis(wait_ms)) {
                    Ok(msg) => pending_msg = Some(msg),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        });
}

pub fn start_media_service(hwnd_raw: isize, msg_id: u32) -> MediaController {
    let latest = Arc::new(Mutex::new(MediaInfo::default()));
    let (tx, rx) = mpsc::channel();
    spawn_media_thread(hwnd_raw, msg_id, latest.clone(), tx.clone(), rx);
    MediaController { latest, tx }
}
