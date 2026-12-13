use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use crate::media::MediaInfo;
use crate::notifications::BrowserTabHint;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamSource {
    YouTube,
    SoundCloud,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamUrl {
    pub url: String,
    pub source: StreamSource,
    pub video_id: Option<String>,
}

fn is_valid_yt_id(s: &str) -> bool {
    s.len() == 11
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn extract_yt_id(url: &str, host: &str) -> Option<String> {
    if host == "youtu.be" {
        let after_scheme = url.split("://").nth(1)?;
        let path = after_scheme.split_once('/')?.1;
        let seg = path.split(['?', '#', '/']).next()?;
        return is_valid_yt_id(seg).then(|| seg.to_string());
    }
    if let Some((_, q)) = url.split_once('?') {
        let q_clean = q.split('#').next().unwrap_or(q);
        for pair in q_clean.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                if k == "v" && is_valid_yt_id(v) {
                    return Some(v.to_string());
                }
            }
        }
    }
    let after_scheme = url.split("://").nth(1)?;
    let path = after_scheme.split_once('/')?.1;
    let clean_path = path.split(['?', '#']).next().unwrap_or(path);
    for prefix in ["shorts/", "live/", "embed/"] {
        if let Some(rest) = clean_path.strip_prefix(prefix) {
            let seg = rest.split('/').next().unwrap_or("");
            if is_valid_yt_id(seg) {
                return Some(seg.to_string());
            }
        }
    }
    None
}

pub fn validate_stream_url(raw: &str) -> Result<StreamUrl, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Empty URL");
    }
    if trimmed.len() > 512 {
        return Err("URL too long");
    }
    if trimmed
        .bytes()
        .any(|b| b <= 0x20 || b == 0x7f || b == b'"' || b == b'\'' || b == b'`')
    {
        return Err("Invalid characters in URL");
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .ok_or("Only https:// or http:// URLs are supported")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err("Invalid host");
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let source = match host.as_str() {
        "youtube.com"
        | "www.youtube.com"
        | "m.youtube.com"
        | "music.youtube.com"
        | "youtu.be" => StreamSource::YouTube,
        "soundcloud.com"
        | "www.soundcloud.com"
        | "m.soundcloud.com"
        | "on.soundcloud.com" => StreamSource::SoundCloud,
        _ => return Err("Only YouTube & SoundCloud URLs are supported"),
    };
    let video_id = match source {
        StreamSource::YouTube => extract_yt_id(trimmed, &host),
        StreamSource::SoundCloud => None,
    };
    Ok(StreamUrl {
        url: trimmed.to_string(),
        source,
        video_id,
    })
}

#[derive(Debug, Clone, Default)]
pub struct BgPlayerState {
    pub active: bool,
    pub loading: bool,
    pub is_playing: bool,
    pub source: Option<StreamSource>,
    pub url: String,
    pub video_id: Option<String>,
    pub title: String,
    pub artist: String,
    pub duration_secs: f64,
    pub position_secs: f64,
    pub position_updated_at: Option<Instant>,
    pub thumbnail_id: u64,
    pub thumbnail_bytes: Option<Arc<Vec<u8>>>,
    pub error_msg: Option<String>,
}

impl BgPlayerState {
    pub fn to_media_info(&self) -> MediaInfo {
        let app_name = match self.source {
            Some(StreamSource::SoundCloud) => "SoundCloud BG",
            _ => "YouTube BG",
        };
        let hint = BrowserTabHint {
            hwnd: 0,
            tab_index: None,
            tab_title: if self.source == Some(StreamSource::SoundCloud) {
                format!("{} - SoundCloud", self.title)
            } else {
                format!("{} - YouTube", self.title)
            },
            video_id: self.video_id.clone(),
            is_spotify_web: false,
        };
        MediaInfo {
            has_session: self.active,
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: String::new(),
            app_name: app_name.to_string(),
            raw_app_id: app_name.to_string(),
            is_apple_music: false,
            is_playing: self.is_playing,
            playback_rate: 1.0,
            position_secs: self.position_secs,
            position_updated_at: self.position_updated_at,
            has_valid_position: true,
            duration_secs: self.duration_secs,
            thumbnail_id: self.thumbnail_id,
            thumbnail_bytes: self.thumbnail_bytes.clone(),
            session_index: 0,
            session_count: 1,
            spotify_liked: None,
            can_shuffle: false,
            can_repeat: false,
            can_like: false,
            shuffle_active: false,
            repeat_mode: 0,
            browser_tab_hint: Some(hint),
        }
    }
}

enum BgCmd {
    PlayUrl(String),
    TogglePlay,
    Pause,
    Seek(f64),
    Stop,
}

pub struct BgPlayerController {
    pub latest: Arc<Mutex<BgPlayerState>>,
    tx: mpsc::Sender<BgCmd>,
}

impl BgPlayerController {
    pub fn play_url(&self, url: String) {
        let _ = self.tx.send(BgCmd::PlayUrl(url));
    }

    pub fn toggle_play(&self) {
        let _ = self.tx.send(BgCmd::TogglePlay);
    }

    pub fn pause(&self) {
        let _ = self.tx.send(BgCmd::Pause);
    }

    pub fn seek(&self, secs: f64) {
        let _ = self.tx.send(BgCmd::Seek(secs.max(0.0)));
    }

    pub fn stop(&self) {
        let _ = self.tx.send(BgCmd::Stop);
    }
}

impl Drop for BgPlayerController {
    fn drop(&mut self) {
        let _ = self.tx.send(BgCmd::Stop);
    }
}

fn configure_hidden_cmd(cmd: &mut Command) {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

fn local_bin_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("DynamicRust").join("bin"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("HOME").map(|h| {
            PathBuf::from(h)
                .join(".local")
                .join("share")
                .join("rustamic")
                .join("bin")
        })
    }
}

fn find_tool(base: &str) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let bin_name = format!("{base}.exe");
    #[cfg(not(target_os = "windows"))]
    let bin_name = base.to_string();

    if let Some(dir) = local_bin_dir() {
        let cand = dir.join(&bin_name);
        if cand.is_file() {
            return Some(cand);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let cand = dir.join(&bin_name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

struct ResolvedTrack {
    title: String,
    artist: String,
    duration_secs: f64,
    stream_url: String,
    video_id: Option<String>,
}

fn resolve_via_yt_dlp(yt_dlp: &PathBuf, validated: &StreamUrl) -> Result<ResolvedTrack, String> {
    let mut cmd = Command::new(yt_dlp);
    configure_hidden_cmd(&mut cmd);
    cmd.args([
        "--dump-single-json",
        "--no-playlist",
        "--no-warnings",
        "--format",
        "bestaudio/best",
        "--",
        &validated.url,
    ]);
    let out = cmd
        .output()
        .map_err(|e| format!("Failed to run yt-dlp: {e}"))?;
    if !out.status.success() {
        return Err("yt-dlp failed to resolve stream URL".to_string());
    }
    let val: Value =
        serde_json::from_slice(&out.stdout).map_err(|_| "Invalid yt-dlp metadata".to_string())?;
    let title = val["title"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Background Stream")
        .to_string();
    let artist = val["artist"]
        .as_str()
        .or_else(|| val["uploader"].as_str())
        .or_else(|| val["channel"].as_str())
        .unwrap_or("")
        .to_string();
    let duration_secs = val["duration"].as_f64().unwrap_or(0.0).max(0.0);
    let stream_url = val["url"]
        .as_str()
        .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
        .map(str::to_string)
        .unwrap_or_else(|| validated.url.clone());
    let video_id = validated.video_id.clone().or_else(|| {
        val["id"]
            .as_str()
            .filter(|id| validated.source == StreamSource::YouTube && is_valid_yt_id(id))
            .map(str::to_string)
    });
    Ok(ResolvedTrack {
        title,
        artist,
        duration_secs,
        stream_url,
        video_id,
    })
}

enum ActiveBackend {
    Mpv {
        child: Child,
        ipc_path: String,
    },
    Ffplay {
        child: Child,
        ffplay_bin: PathBuf,
        stream_url: String,
    },
}

impl ActiveBackend {
    fn kill(&mut self) {
        match self {
            ActiveBackend::Mpv { child, ipc_path } => {
                let _ = mpv_ipc_command(ipc_path, r#"{"command":["quit"]}"#);
                let _ = child.kill();
                let _ = child.wait();
                #[cfg(not(target_os = "windows"))]
                {
                    let _ = std::fs::remove_file(&*ipc_path);
                }
            }
            ActiveBackend::Ffplay { child, .. } => {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    fn has_exited(&mut self) -> bool {
        let child = match self {
            ActiveBackend::Mpv { child, .. } => child,
            ActiveBackend::Ffplay { child, .. } => child,
        };
        matches!(child.try_wait(), Ok(Some(_)))
    }
}

fn mpv_ipc_command(ipc_path: &str, json_line: &str) -> Option<String> {
    #[cfg(not(target_os = "windows"))]
    {
        use std::os::unix::net::UnixStream;
        let mut stream = UnixStream::connect(ipc_path).ok()?;
        let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
        stream.write_all(json_line.as_bytes()).ok()?;
        stream.write_all(b"\n").ok()?;
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        let _ = reader.read_line(&mut line);
        Some(line)
    }
    #[cfg(target_os = "windows")]
    {
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(ipc_path)
            .ok()?;
        file.write_all(json_line.as_bytes()).ok()?;
        file.write_all(b"\n").ok()?;
        let _ = file.flush();
        let mut reader = BufReader::new(file);
        let mut line = String::new();
        let _ = reader.read_line(&mut line);
        Some(line)
    }
}

fn spawn_mpv(mpv_bin: &PathBuf, stream_url: &str, seq: u64) -> Result<ActiveBackend, String> {
    let pid = std::process::id();
    #[cfg(target_os = "windows")]
    let ipc_path = format!(r"\\.\pipe\rustamic-mpv-{pid}-{seq}");
    #[cfg(not(target_os = "windows"))]
    let ipc_path = format!("/tmp/rustamic-mpv-{pid}-{seq}.sock");

    let mut cmd = Command::new(mpv_bin);
    configure_hidden_cmd(&mut cmd);
    cmd.stdout(Stdio::null()).args([
        "--no-video",
        "--no-terminal",
        "--really-quiet",
        "--audio-display=no",
        &format!("--input-ipc-server={ipc_path}"),
        "--",
        stream_url,
    ]);
    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start mpv: {e}"))?;
    Ok(ActiveBackend::Mpv { child, ipc_path })
}

fn spawn_ffplay(
    ffplay_bin: &PathBuf,
    stream_url: &str,
    start_secs: f64,
) -> Result<ActiveBackend, String> {
    let mut cmd = Command::new(ffplay_bin);
    configure_hidden_cmd(&mut cmd);
    cmd.stdout(Stdio::null())
        .args(["-nodisp", "-autoexit", "-vn", "-loglevel", "quiet"]);
    if start_secs > 0.5 {
        cmd.args(["-ss", &format!("{start_secs:.1}")]);
    }
    cmd.args(["--", stream_url]);
    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start ffplay: {e}"))?;
    Ok(ActiveBackend::Ffplay {
        child,
        ffplay_bin: ffplay_bin.clone(),
        stream_url: stream_url.to_string(),
    })
}

static IPC_SEQ: AtomicU64 = AtomicU64::new(1);

#[cfg(target_os = "windows")]
pub fn start_bg_player_service(hwnd_raw: isize, msg_id: u32) -> BgPlayerController {
    start_bg_player_inner(Arc::new(move || unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            windows::Win32::Foundation::HWND(hwnd_raw as *mut std::ffi::c_void),
            msg_id,
            windows::Win32::Foundation::WPARAM(0),
            windows::Win32::Foundation::LPARAM(0),
        );
    }))
}

#[cfg(not(target_os = "windows"))]
pub fn start_bg_player_service(wake: Arc<dyn Fn() + Send + Sync>) -> BgPlayerController {
    start_bg_player_inner(wake)
}

fn start_bg_player_inner(wake_ui: Arc<dyn Fn() + Send + Sync>) -> BgPlayerController {
    let latest = Arc::new(Mutex::new(BgPlayerState::default()));
    let (tx, rx) = mpsc::channel::<BgCmd>();
    let latest_bg = latest.clone();

    let _ = std::thread::Builder::new()
        .name("bg-player".to_string())
        .stack_size(384 * 1024)
        .spawn(move || {
            let mut backend: Option<ActiveBackend> = None;
            let mut state = BgPlayerState::default();
            let mut last_pos_poll = Instant::now();

            let publish = |st: &BgPlayerState| {
                if let Ok(mut g) = latest_bg.lock() {
                    *g = st.clone();
                }
                wake_ui();
            };

            loop {
                let recv_res = if backend.is_some() {
                    rx.recv_timeout(Duration::from_millis(500))
                } else {
                    rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected)
                };

                match recv_res {
                    Ok(cmd) => match cmd {
                        BgCmd::Stop => {
                            if let Some(mut b) = backend.take() {
                                b.kill();
                            }
                            state = BgPlayerState::default();
                            publish(&state);
                        }
                        BgCmd::TogglePlay => {
                            if let Some(ref mut b) = backend {
                                match b {
                                    ActiveBackend::Mpv { ipc_path, .. } => {
                                        let next_play = !state.is_playing;
                                        let pause_str = if next_play { "false" } else { "true" };
                                        let _ = mpv_ipc_command(
                                            ipc_path,
                                            &format!(
                                                r#"{{"command":["set_property","pause",{pause_str}]}}"#
                                            ),
                                        );
                                        if !next_play {
                                            if let Some(at) = state.position_updated_at {
                                                state.position_secs += at.elapsed().as_secs_f64();
                                            }
                                        }
                                        state.is_playing = next_play;
                                        state.position_updated_at = Some(Instant::now());
                                        publish(&state);
                                    }
                                    ActiveBackend::Ffplay { .. } => {
                                        // ffplay has no IPC pause; stop cleanly on toggle
                                        b.kill();
                                        backend = None;
                                        state = BgPlayerState::default();
                                        publish(&state);
                                    }
                                }
                            }
                        }
                        BgCmd::Pause => {
                            if state.is_playing {
                                if let Some(ActiveBackend::Mpv { ref ipc_path, .. }) = backend {
                                    let _ = mpv_ipc_command(
                                        ipc_path,
                                        r#"{"command":["set_property","pause",true]}"#,
                                    );
                                    if let Some(at) = state.position_updated_at {
                                        state.position_secs += at.elapsed().as_secs_f64();
                                    }
                                    state.is_playing = false;
                                    state.position_updated_at = Some(Instant::now());
                                    publish(&state);
                                }
                            }
                        }
                        BgCmd::Seek(target) => {
                            if let Some(ref mut b) = backend {
                                let clamped = if state.duration_secs > 0.0 {
                                    target.clamp(0.0, state.duration_secs)
                                } else {
                                    target.max(0.0)
                                };
                                match b {
                                    ActiveBackend::Mpv { ipc_path, .. } => {
                                        let _ = mpv_ipc_command(
                                            ipc_path,
                                            &format!(
                                                r#"{{"command":["seek",{clamped:.2},"absolute"]}}"#
                                            ),
                                        );
                                        state.position_secs = clamped;
                                        state.position_updated_at = Some(Instant::now());
                                        publish(&state);
                                    }
                                    ActiveBackend::Ffplay {
                                        ffplay_bin,
                                        stream_url,
                                        ..
                                    } => {
                                        let bin = ffplay_bin.clone();
                                        let url = stream_url.clone();
                                        b.kill();
                                        if let Ok(nb) = spawn_ffplay(&bin, &url, clamped) {
                                            *b = nb;
                                            state.position_secs = clamped;
                                            state.position_updated_at = Some(Instant::now());
                                            publish(&state);
                                        }
                                    }
                                }
                            }
                        }
                        BgCmd::PlayUrl(raw_url) => {
                            if let Some(mut b) = backend.take() {
                                b.kill();
                            }
                            let validated = match validate_stream_url(&raw_url) {
                                Ok(v) => v,
                                Err(msg) => {
                                    state = BgPlayerState {
                                        error_msg: Some(msg.to_string()),
                                        ..Default::default()
                                    };
                                    publish(&state);
                                    continue;
                                }
                            };
                            state = BgPlayerState {
                                active: false,
                                loading: true,
                                source: Some(validated.source),
                                url: validated.url.clone(),
                                video_id: validated.video_id.clone(),
                                ..Default::default()
                            };
                            publish(&state);

                            let yt_dlp = find_tool("yt-dlp");
                            let mpv_bin = find_tool("mpv");
                            let ffplay_bin = find_tool("ffplay");

                            let Some(yt_dlp_path) = yt_dlp else {
                                state.loading = false;
                                state.error_msg = Some(
                                    "Install yt-dlp & mpv (winget install yt-dlp mpv)".to_string(),
                                );
                                publish(&state);
                                continue;
                            };
                            if mpv_bin.is_none() && ffplay_bin.is_none() {
                                state.loading = false;
                                state.error_msg = Some(
                                    "Install mpv or ffmpeg/ffplay for audio playback".to_string(),
                                );
                                publish(&state);
                                continue;
                            }

                            let resolved = match resolve_via_yt_dlp(&yt_dlp_path, &validated) {
                                Ok(r) => r,
                                Err(e) => {
                                    state.loading = false;
                                    state.error_msg = Some(e);
                                    publish(&state);
                                    continue;
                                }
                            };

                            let spawned = if let Some(ref mpv) = mpv_bin {
                                let seq = IPC_SEQ.fetch_add(1, Ordering::Relaxed);
                                spawn_mpv(mpv, &resolved.stream_url, seq)
                            } else if let Some(ref ffp) = ffplay_bin {
                                spawn_ffplay(ffp, &resolved.stream_url, 0.0)
                            } else {
                                Err("No audio backend available".to_string())
                            };

                            match spawned {
                                Ok(b) => {
                                    backend = Some(b);
                                    state = BgPlayerState {
                                        active: true,
                                        loading: false,
                                        is_playing: true,
                                        source: Some(validated.source),
                                        url: validated.url,
                                        video_id: resolved.video_id,
                                        title: resolved.title,
                                        artist: resolved.artist,
                                        duration_secs: resolved.duration_secs,
                                        position_secs: 0.0,
                                        position_updated_at: Some(Instant::now()),
                                        thumbnail_id: 0,
                                        thumbnail_bytes: None,
                                        error_msg: None,
                                    };
                                    last_pos_poll = Instant::now();
                                    publish(&state);
                                }
                                Err(e) => {
                                    state.loading = false;
                                    state.error_msg = Some(e);
                                    publish(&state);
                                }
                            }
                        }
                    },
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if let Some(ref mut b) = backend {
                            if b.has_exited() {
                                backend = None;
                                state = BgPlayerState::default();
                                publish(&state);
                                continue;
                            }
                            if state.is_playing && last_pos_poll.elapsed() >= Duration::from_secs(1) {
                                last_pos_poll = Instant::now();
                                if let ActiveBackend::Mpv { ref ipc_path, .. } = b {
                                    if let Some(resp) = mpv_ipc_command(
                                        ipc_path,
                                        r#"{"command":["get_property","time-pos"]}"#,
                                    ) {
                                        if let Ok(v) = serde_json::from_str::<Value>(&resp) {
                                            if let Some(pos) = v["data"].as_f64() {
                                                state.position_secs = pos.max(0.0);
                                                state.position_updated_at = Some(Instant::now());
                                                publish(&state);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        if let Some(mut b) = backend.take() {
                            b.kill();
                        }
                        break;
                    }
                }
            }
        });

    BgPlayerController { latest, tx }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_stream_url_enforces_host_allowlist_and_extracts_yt_id() {
        let yt = validate_stream_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=12s")
            .expect("valid youtube");
        assert_eq!(yt.source, StreamSource::YouTube);
        assert_eq!(yt.video_id.as_deref(), Some("dQw4w9WgXcQ"));

        let ytm = validate_stream_url("https://music.youtube.com/watch?v=WgYQhO5D9uk&list=RD1")
            .expect("valid yt music");
        assert_eq!(ytm.source, StreamSource::YouTube);
        assert_eq!(ytm.video_id.as_deref(), Some("WgYQhO5D9uk"));

        let short = validate_stream_url("https://youtu.be/dQw4w9WgXcQ?si=abc")
            .expect("valid youtu.be");
        assert_eq!(short.video_id.as_deref(), Some("dQw4w9WgXcQ"));

        let sc = validate_stream_url("https://soundcloud.com/artist/track-name")
            .expect("valid soundcloud");
        assert_eq!(sc.source, StreamSource::SoundCloud);
        assert_eq!(sc.video_id, None);

        assert!(validate_stream_url("file:///etc/passwd").is_err());
        assert!(validate_stream_url("https://evil.example.com/watch?v=dQw4w9WgXcQ").is_err());
        assert!(validate_stream_url("--exec=calc").is_err());
        assert!(validate_stream_url("https://youtube.com/watch?v=123\nrm -rf /").is_err());
        assert!(validate_stream_url("https://user@youtube.com/watch?v=dQw4w9WgXcQ").is_err());
    }

    #[test]
    fn bg_player_state_converts_to_media_info_with_video_id() {
        let st = BgPlayerState {
            active: true,
            is_playing: true,
            source: Some(StreamSource::YouTube),
            url: "https://youtu.be/dQw4w9WgXcQ".to_string(),
            video_id: Some("dQw4w9WgXcQ".to_string()),
            title: "Never Gonna Give You Up".to_string(),
            artist: "Rick Astley".to_string(),
            duration_secs: 213.0,
            position_secs: 12.5,
            position_updated_at: Some(Instant::now()),
            ..Default::default()
        };
        let info = st.to_media_info();
        assert!(info.has_session);
        assert_eq!(info.app_name, "YouTube BG");
        assert_eq!(
            info.browser_tab_hint.as_ref().and_then(|h| h.video_id.as_deref()),
            Some("dQw4w9WgXcQ")
        );
    }
}
