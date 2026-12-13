use crate::lyrics::WinHttpClient;
use crate::media::MediaInfo;
use crate::notifications::BrowserTabHint;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamSource {
    YouTube,
    SoundCloud,
}

impl StreamSource {
    pub fn app_name(self) -> &'static str {
        match self {
            StreamSource::YouTube => "YouTube",
            StreamSource::SoundCloud => "SoundCloud",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedStreamUrl {
    pub url: String,
    pub source: StreamSource,
}

#[derive(Debug, Clone, Default)]
pub struct BgPlayerState {
    pub active: bool,
    pub loading: bool,
    pub is_playing: bool,
    pub url: String,
    pub title: String,
    pub artist: String,
    pub source_name: String,
    pub video_id: Option<String>,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub error_msg: Option<String>,
    pub updated_at: Option<Instant>,
}

impl BgPlayerState {
    pub fn to_media_info(&self) -> MediaInfo {
        let app_name = if self.source_name.is_empty() {
            "Background Stream".to_string()
        } else {
            self.source_name.clone()
        };
        let browser_tab_hint = self.video_id.as_ref().map(|vid| BrowserTabHint {
            hwnd: 0,
            tab_index: None,
            tab_title: self.title.clone(),
            video_id: Some(vid.clone()),
            is_spotify_web: false,
        });
        MediaInfo {
            has_session: self.active,
            is_playing: self.is_playing,
            title: if self.title.is_empty() {
                self.url.clone()
            } else {
                self.title.clone()
            },
            artist: self.artist.clone(),
            app_name,
            raw_app_id: "rustamic.bg_player".to_string(),
            position_secs: self.position_secs,
            duration_secs: self.duration_secs,
            position_updated_at: self.updated_at,
            has_valid_position: self.active,
            playback_rate: if self.is_playing { 1.0 } else { 0.0 },
            session_count: 1,
            session_index: 0,
            browser_tab_hint,
            ..MediaInfo::default()
        }
    }
}

enum BgCmd {
    PlayUrl { url: String, gen: u64 },
    TogglePlay,
    Seek(f64),
    Stop { gen: u64 },
    Shutdown,
}

pub struct BgPlayerController {
    pub latest: Arc<Mutex<BgPlayerState>>,
    tx: Sender<BgCmd>,
    gen: Arc<AtomicU64>,
}

impl BgPlayerController {
    pub fn play_url(&self, url: String) {
        let gen = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = self.tx.send(BgCmd::PlayUrl { url, gen });
    }

    pub fn toggle_play(&self) {
        let _ = self.tx.send(BgCmd::TogglePlay);
    }

    pub fn seek(&self, secs: f64) {
        let _ = self.tx.send(BgCmd::Seek(secs.max(0.0)));
    }

    pub fn stop(&self) {
        let gen = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = self.tx.send(BgCmd::Stop { gen });
    }
}

impl Drop for BgPlayerController {
    fn drop(&mut self) {
        self.gen.fetch_add(1, Ordering::SeqCst);
        let _ = self.tx.send(BgCmd::Shutdown);
    }
}

/// Validates and normalizes a user-supplied URL, allowing ONLY HTTPS YouTube or SoundCloud URLs.
pub fn validate_stream_url(raw: &str) -> Result<ValidatedStreamUrl, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        return Err("Invalid URL length");
    }
    if trimmed
        .bytes()
        .any(|b| b <= 0x20 || b == 0x7f || matches!(b, b'"' | b'\'' | b'`' | b'\\' | b';' | b'|'))
    {
        return Err("Invalid characters in URL");
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .ok_or("Only http(s) YouTube or SoundCloud URLs are supported")?;
    let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host_port.is_empty() || host_port.contains('@') {
        return Err("Invalid host");
    }
    let host = host_port
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let source = match host.as_str() {
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be" => {
            StreamSource::YouTube
        }
        "soundcloud.com" | "www.soundcloud.com" | "m.soundcloud.com" | "on.soundcloud.com" => {
            StreamSource::SoundCloud
        }
        _ => return Err("Only YouTube and SoundCloud URLs are supported"),
    };
    let normalized = if let Some(stripped) = trimmed.strip_prefix("http://") {
        format!("https://{stripped}")
    } else {
        trimmed.to_string()
    };
    Ok(ValidatedStreamUrl {
        url: normalized,
        source,
    })
}

pub fn extract_youtube_video_id(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let (host_port, path_q) = rest.split_once('/')?;
    let host = host_port.split(':').next()?.to_ascii_lowercase();
    let candidate = if host == "youtu.be" {
        path_q.split(['?', '#', '/']).next()?
    } else if matches!(
        host.as_str(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com"
    ) {
        if let Some(q) = path_q.split_once('?').map(|(_, q)| q) {
            if let Some(v) = q
                .split('&')
                .find_map(|kv| kv.strip_prefix("v="))
                .map(|v| v.split('#').next().unwrap_or(v))
            {
                if is_valid_yt_id(v) {
                    return Some(v.to_string());
                }
            }
        }
        let path = path_q.split(['?', '#']).next().unwrap_or("");
        let id = path
            .strip_prefix("shorts/")
            .or_else(|| path.strip_prefix("live/"))
            .or_else(|| path.strip_prefix("embed/"))?;
        id.split('/').next()?
    } else {
        return None;
    };
    if is_valid_yt_id(candidate) {
        Some(candidate.to_string())
    } else {
        None
    }
}

fn is_valid_yt_id(s: &str) -> bool {
    s.len() == 11
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

#[derive(Debug, Clone, PartialEq)]
struct ResolvedStream {
    stream_url: String,
    title: String,
    artist: String,
    duration_secs: f64,
    video_id: Option<String>,
    source: StreamSource,
}

fn parse_youtube_innertube_response(
    body: &str,
    video_id: &str,
) -> Result<ResolvedStream, String> {
    let v: serde_json::Value =
        serde_json::from_str(body).map_err(|_| "Invalid YouTube player response".to_string())?;
    if let Some(status) = v
        .pointer("/playabilityStatus/status")
        .and_then(|s| s.as_str())
    {
        if status != "OK" {
            let reason = v
                .pointer("/playabilityStatus/reason")
                .and_then(|s| s.as_str())
                .unwrap_or("Video unavailable");
            return Err(format!("YouTube: {reason}"));
        }
    }
    let title = v
        .pointer("/videoDetails/title")
        .and_then(|s| s.as_str())
        .unwrap_or("YouTube Audio")
        .trim()
        .to_string();
    let artist = v
        .pointer("/videoDetails/author")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let duration_secs = v
        .pointer("/videoDetails/lengthSeconds")
        .and_then(|s| s.as_str().and_then(|n| n.parse::<f64>().ok()).or_else(|| s.as_f64()))
        .unwrap_or(0.0);

    let mut best_mp4: Option<(u64, String)> = None;
    let mut best_any: Option<(u64, String)> = None;
    if let Some(formats) = v
        .pointer("/streamingData/adaptiveFormats")
        .and_then(|a| a.as_array())
    {
        for fmt in formats {
            let mime = fmt.get("mimeType").and_then(|s| s.as_str()).unwrap_or("");
            if !mime.starts_with("audio/") {
                continue;
            }
            let Some(url) = fmt.get("url").and_then(|s| s.as_str()) else {
                continue;
            };
            if !url.starts_with("https://") {
                continue;
            }
            let bitrate = fmt
                .get("averageBitrate")
                .or_else(|| fmt.get("bitrate"))
                .and_then(|n| n.as_u64())
                .unwrap_or(0);
            if mime.starts_with("audio/mp4") {
                if best_mp4.as_ref().map(|b| bitrate > b.0).unwrap_or(true) {
                    best_mp4 = Some((bitrate, url.to_string()));
                }
            } else if best_any.as_ref().map(|b| bitrate > b.0).unwrap_or(true) {
                best_any = Some((bitrate, url.to_string()));
            }
        }
    }
    let stream_url = best_mp4
        .or(best_any)
        .map(|(_, u)| u)
        .ok_or_else(|| "No direct YouTube audio stream found".to_string())?;

    Ok(ResolvedStream {
        stream_url,
        title,
        artist,
        duration_secs,
        video_id: Some(video_id.to_string()),
        source: StreamSource::YouTube,
    })
}

fn resolve_youtube_innertube(
    http: &mut WinHttpClient,
    url: &str,
) -> Result<ResolvedStream, String> {
    let vid = extract_youtube_video_id(url)
        .ok_or_else(|| "Could not extract YouTube video ID from URL".to_string())?;

    let clients = [
        (
            serde_json::json!({
                "videoId": vid,
                "context": {
                    "client": {
                        "clientName": "IOS",
                        "clientVersion": "20.10.4",
                        "deviceMake": "Apple",
                        "deviceModel": "iPhone16,2",
                        "osName": "iPhone",
                        "osVersion": "18.3.2.22D82",
                        "hl": "en",
                        "gl": "US"
                    }
                },
                "contentCheckOk": true,
                "racyCheckOk": true
            }),
            "Content-Type: application/json\r\nAccept: application/json\r\nX-YouTube-Client-Name: 5\r\nX-YouTube-Client-Version: 20.10.4\r\n",
        ),
        (
            serde_json::json!({
                "videoId": vid,
                "context": {
                    "client": {
                        "clientName": "ANDROID_VR",
                        "clientVersion": "1.60.19",
                        "deviceMake": "Oculus",
                        "deviceModel": "Quest 3",
                        "osName": "Android",
                        "osVersion": "12L",
                        "hl": "en",
                        "gl": "US"
                    }
                },
                "contentCheckOk": true,
                "racyCheckOk": true
            }),
            "Content-Type: application/json\r\nAccept: application/json\r\nX-YouTube-Client-Name: 28\r\nX-YouTube-Client-Version: 1.60.19\r\n",
        ),
    ];

    let mut last_err = "Failed to resolve YouTube audio stream".to_string();
    for (payload, hdrs) in &clients {
        let body_bytes = serde_json::to_vec(payload).map_err(|_| "JSON error".to_string())?;
        match http.post(
            "www.youtube.com",
            "/youtubei/v1/player?prettyPrint=false",
            hdrs,
            &body_bytes,
        ) {
            Ok((200, body)) => match parse_youtube_innertube_response(&body, &vid) {
                Ok(res) => return Ok(res),
                Err(e) => last_err = e,
            },
            Ok((code, _)) => last_err = format!("YouTube HTTP {code}"),
            Err(()) => last_err = "Network error reaching YouTube".to_string(),
        }
    }
    Err(last_err)
}

#[derive(Debug, Clone, PartialEq)]
struct SoundCloudTrackMeta {
    title: String,
    artist: String,
    duration_secs: f64,
    transcoding_url: String,
}

fn parse_soundcloud_hydration(html: &str) -> Result<SoundCloudTrackMeta, String> {
    let marker = "window.__sc_hydration = ";
    let start = html
        .find(marker)
        .ok_or_else(|| "SoundCloud track metadata not found".to_string())?
        + marker.len();
    let rest = &html[start..];
    let end = rest
        .find(";</script>")
        .ok_or_else(|| "Malformed SoundCloud metadata".to_string())?;
    let items: Vec<serde_json::Value> = serde_json::from_str(&rest[..end])
        .map_err(|_| "Invalid SoundCloud hydration JSON".to_string())?;
    let sound = items
        .iter()
        .find(|item| item.get("hydratable").and_then(|s| s.as_str()) == Some("sound"))
        .and_then(|item| item.get("data"))
        .ok_or_else(|| "SoundCloud track entry missing".to_string())?;

    let title = sound
        .get("title")
        .and_then(|s| s.as_str())
        .unwrap_or("SoundCloud Track")
        .trim()
        .to_string();
    let artist = sound
        .pointer("/user/username")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let duration_secs = sound
        .get("duration")
        .and_then(|n| n.as_f64())
        .map(|ms| ms / 1000.0)
        .unwrap_or(0.0);

    let transcodings = sound
        .pointer("/media/transcodings")
        .and_then(|a| a.as_array())
        .ok_or_else(|| "No SoundCloud audio transcodings available".to_string())?;

    let progressive = transcodings
        .iter()
        .find(|t| {
            t.pointer("/format/protocol").and_then(|s| s.as_str()) == Some("progressive")
                && t.get("url").and_then(|s| s.as_str()).is_some()
        })
        .and_then(|t| t.get("url").and_then(|s| s.as_str()));

    let transcoding_url = progressive
        .ok_or_else(|| "No progressive MP3 stream available for this SoundCloud track".to_string())?
        .to_string();

    Ok(SoundCloudTrackMeta {
        title,
        artist,
        duration_secs,
        transcoding_url,
    })
}

fn extract_soundcloud_client_id(js: &str) -> Option<String> {
    for needle in ["client_id:\"", "client_id=\"", "client_id='"] {
        if let Some(pos) = js.find(needle) {
            let rest = &js[pos + needle.len()..];
            let quote = needle.as_bytes()[needle.len() - 1] as char;
            if let Some(end) = rest.find(quote) {
                let cid = &rest[..end];
                if (16..=64).contains(&cid.len())
                    && cid.bytes().all(|b| b.is_ascii_alphanumeric())
                {
                    return Some(cid.to_string());
                }
            }
        }
    }
    None
}

static SC_CLIENT_ID: OnceLock<String> = OnceLock::new();

fn resolve_soundcloud_native(
    http: &mut WinHttpClient,
    url: &str,
) -> Result<ResolvedStream, String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "Invalid SoundCloud URL".to_string())?;
    let (host, path) = rest
        .split_once('/')
        .ok_or_else(|| "Provide a direct SoundCloud track URL".to_string())?;
    if host.eq_ignore_ascii_case("on.soundcloud.com") {
        return Err("Paste the full soundcloud.com/<artist>/<track> URL".to_string());
    }
    let page_path = format!("/{path}");
    let (status, html) = http
        .get("soundcloud.com", &page_path, "Accept: text/html\r\n")
        .map_err(|_| "Network error reaching SoundCloud".to_string())?;
    if status != 200 {
        return Err(format!("SoundCloud HTTP {status}"));
    }
    let meta = parse_soundcloud_hydration(&html)?;

    let client_id = if let Some(cached) = SC_CLIENT_ID.get() {
        cached.clone()
    } else {
        let mut found = None;
        let mut script_paths = Vec::new();
        let mut scan = html.as_str();
        while let Some(pos) = scan.find("https://a-v2.sndcdn.com/assets/") {
            let tail = &scan[pos + "https://a-v2.sndcdn.com".len()..];
            if let Some(end) = tail.find('"') {
                let p = &tail[..end];
                if p.ends_with(".js") {
                    script_paths.push(p.to_string());
                }
                scan = &tail[end..];
            } else {
                break;
            }
        }
        // SoundCloud places client_id near the last app bundles
        for p in script_paths.into_iter().rev().take(4) {
            if let Ok((200, js)) = http.get("a-v2.sndcdn.com", &p, "") {
                if let Some(cid) = extract_soundcloud_client_id(&js) {
                    let _ = SC_CLIENT_ID.set(cid.clone());
                    found = Some(cid);
                    break;
                }
            }
        }
        found.ok_or_else(|| "Could not extract SoundCloud client_id".to_string())?
    };

    let api_path = meta
        .transcoding_url
        .strip_prefix("https://api-v2.soundcloud.com")
        .ok_or_else(|| "Unexpected SoundCloud transcoding host".to_string())?;
    let sep = if api_path.contains('?') { '&' } else { '?' };
    let full_api_path = format!("{api_path}{sep}client_id={client_id}");
    let (tstatus, tbody) = http
        .get(
            "api-v2.soundcloud.com",
            &full_api_path,
            "Accept: application/json\r\n",
        )
        .map_err(|_| "Network error fetching SoundCloud stream URL".to_string())?;
    if tstatus != 200 {
        return Err(format!("SoundCloud stream HTTP {tstatus}"));
    }
    let parsed: serde_json::Value = serde_json::from_str(&tbody)
        .map_err(|_| "Invalid SoundCloud stream JSON".to_string())?;
    let stream_url = parsed
        .get("url")
        .and_then(|s| s.as_str())
        .filter(|u| u.starts_with("https://"))
        .ok_or_else(|| "Missing direct SoundCloud stream URL".to_string())?
        .to_string();

    Ok(ResolvedStream {
        stream_url,
        title: meta.title,
        artist: meta.artist,
        duration_secs: meta.duration_secs,
        video_id: None,
        source: StreamSource::SoundCloud,
    })
}

fn resolve_stream_native(
    http: &mut WinHttpClient,
    validated: &ValidatedStreamUrl,
) -> Result<ResolvedStream, String> {
    match validated.source {
        StreamSource::YouTube => resolve_youtube_innertube(http, &validated.url),
        StreamSource::SoundCloud => resolve_soundcloud_native(http, &validated.url),
    }
}

#[derive(Debug, Clone, Copy)]
struct PlaybackSample {
    is_playing: bool,
    position_secs: f64,
    duration_secs: f64,
    ended: bool,
}

// ------------------------------------------------------------------- Native OS Backends (ZERO external binaries)

#[cfg(target_os = "windows")]
mod native_backend {
    use super::PlaybackSample;
    use windows::core::HSTRING;
    use windows::Foundation::{TimeSpan, Uri};
    use windows::Media::Core::MediaSource;
    use windows::Media::Playback::{MediaPlaybackState, MediaPlayer, MediaPlayerAudioCategory};

    pub struct NativeAudioBackend {
        player: Option<MediaPlayer>,
        has_started: bool,
    }

    impl NativeAudioBackend {
        pub fn new() -> Self {
            Self {
                player: None,
                has_started: false,
            }
        }

        pub fn play(&mut self, stream_url: &str) -> Result<(), String> {
            self.stop();
            let uri = Uri::CreateUri(&HSTRING::from(stream_url))
                .map_err(|e| format!("Invalid stream URI: {e}"))?;
            let source = MediaSource::CreateFromUri(&uri)
                .map_err(|e| format!("MediaSource failed: {e}"))?;
            let player =
                MediaPlayer::new().map_err(|e| format!("Windows MediaPlayer failed: {e}"))?;
            let _ = player.SetAudioCategory(MediaPlayerAudioCategory::Media);
            let _ = player.SetAutoPlay(true);
            player
                .SetSource(&source)
                .map_err(|e| format!("MediaPlayer SetSource failed: {e}"))?;
            let _ = player.Play();
            self.player = Some(player);
            self.has_started = false;
            Ok(())
        }

        pub fn toggle_play(&mut self) -> Option<bool> {
            let player = self.player.as_ref()?;
            let session = player.PlaybackSession().ok()?;
            let st = session.PlaybackState().ok()?;
            if st == MediaPlaybackState::Playing {
                let _ = player.Pause();
                Some(false)
            } else {
                let _ = player.Play();
                Some(true)
            }
        }

        pub fn seek(&mut self, secs: f64) {
            if let Some(player) = self.player.as_ref() {
                if let Ok(session) = player.PlaybackSession() {
                    let ticks = (secs.max(0.0) * 10_000_000.0) as i64;
                    let _ = session.SetPosition(TimeSpan { Duration: ticks });
                }
            }
        }

        pub fn poll(&mut self) -> Option<PlaybackSample> {
            let player = self.player.as_ref()?;
            let session = player.PlaybackSession().ok()?;
            let st = session.PlaybackState().ok()?;
            let pos = session
                .Position()
                .map(|t| (t.Duration as f64 / 10_000_000.0).max(0.0))
                .unwrap_or(0.0);
            let dur = session
                .NaturalDuration()
                .map(|t| (t.Duration as f64 / 10_000_000.0).max(0.0))
                .unwrap_or(0.0);
            let playing = st == MediaPlaybackState::Playing;
            if playing || pos > 0.25 {
                self.has_started = true;
            }
            let ended = self.has_started && dur > 1.0 && pos + 0.5 >= dur && !playing;
            Some(PlaybackSample {
                is_playing: playing,
                position_secs: pos,
                duration_secs: dur,
                ended,
            })
        }

        pub fn stop(&mut self) {
            if let Some(player) = self.player.take() {
                let _ = player.Pause();
                let _ = player.Close();
            }
            self.has_started = false;
        }
    }

    impl Drop for NativeAudioBackend {
        fn drop(&mut self) {
            self.stop();
        }
    }
}

#[cfg(target_os = "macos")]
mod native_backend {
    use super::PlaybackSample;
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::NSString;
    use std::ffi::c_void;
    use std::sync::Once;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CmTime {
        value: i64,
        timescale: i32,
        flags: u32,
        epoch: i64,
    }

    unsafe impl objc2::encode::Encode for CmTime {
        const ENCODING: objc2::encode::Encoding = objc2::encode::Encoding::Struct(
            "?",
            &[
                i64::ENCODING,
                i32::ENCODING,
                u32::ENCODING,
                i64::ENCODING,
            ],
        );
    }

    static LOAD_AVF: Once = Once::new();

    fn ensure_avfoundation_loaded() {
        LOAD_AVF.call_once(|| unsafe {
            let path = c"/System/Library/Frameworks/AVFoundation.framework/AVFoundation";
            let _ = libc::dlopen(path.as_ptr(), libc::RTLD_LAZY | libc::RTLD_GLOBAL);
        });
    }

    pub struct NativeAudioBackend {
        player: Option<*mut AnyObject>,
        is_playing: bool,
        pos_secs: f64,
        dur_secs: f64,
        last_tick: Option<std::time::Instant>,
    }

    // Worker thread owns this exclusively
    unsafe impl Send for NativeAudioBackend {}

    impl NativeAudioBackend {
        pub fn new() -> Self {
            Self {
                player: None,
                is_playing: false,
                pos_secs: 0.0,
                dur_secs: 0.0,
                last_tick: None,
            }
        }

        pub fn play(&mut self, stream_url: &str) -> Result<(), String> {
            self.stop();
            ensure_avfoundation_loaded();
            unsafe {
                let ns_url_cls = AnyClass::get(c"NSURL")
                    .ok_or_else(|| "NSURL class unavailable".to_string())?;
                let av_player_cls = AnyClass::get(c"AVPlayer")
                    .ok_or_else(|| "AVFoundation AVPlayer unavailable".to_string())?;
                let ns_str = NSString::from_str(stream_url);
                let url_obj: *mut AnyObject = msg_send![ns_url_cls, URLWithString: &*ns_str];
                if url_obj.is_null() {
                    return Err("Invalid stream URL for AVPlayer".to_string());
                }
                let player: *mut AnyObject = msg_send![av_player_cls, playerWithURL: url_obj];
                if player.is_null() {
                    return Err("Failed to initialize AVPlayer".to_string());
                }
                let _: *mut AnyObject = msg_send![player, retain];
                let _: () = msg_send![player, play];
                self.player = Some(player);
                self.is_playing = true;
                self.pos_secs = 0.0;
                self.dur_secs = 0.0;
                self.last_tick = Some(std::time::Instant::now());
            }
            Ok(())
        }

        pub fn toggle_play(&mut self) -> Option<bool> {
            let player = self.player?;
            unsafe {
                if self.is_playing {
                    let _: () = msg_send![player, pause];
                    self.is_playing = false;
                } else {
                    let _: () = msg_send![player, play];
                    self.is_playing = true;
                }
                self.last_tick = Some(std::time::Instant::now());
            }
            Some(self.is_playing)
        }

        pub fn seek(&mut self, secs: f64) {
            if let Some(player) = self.player {
                let t = CmTime {
                    value: (secs.max(0.0) * 1000.0) as i64,
                    timescale: 1000,
                    flags: 1, // kCMTimeFlags_Valid
                    epoch: 0,
                };
                unsafe {
                    let _: () = msg_send![player, seekToTime: t];
                }
                self.pos_secs = secs.max(0.0);
                self.last_tick = Some(std::time::Instant::now());
            }
        }

        pub fn poll(&mut self) -> Option<PlaybackSample> {
            let player = self.player?;
            let now = std::time::Instant::now();
            if self.is_playing {
                if let Some(prev) = self.last_tick {
                    self.pos_secs += now.duration_since(prev).as_secs_f64();
                }
            }
            self.last_tick = Some(now);
            let rate: f32 = unsafe { msg_send![player, rate] };
            let playing = rate > 0.01;
            self.is_playing = playing;
            Some(PlaybackSample {
                is_playing: playing,
                position_secs: self.pos_secs,
                duration_secs: self.dur_secs,
                ended: false,
            })
        }

        pub fn stop(&mut self) {
            if let Some(player) = self.player.take() {
                unsafe {
                    let _: () = msg_send![player, pause];
                    let nil: *mut c_void = std::ptr::null_mut();
                    let _: () = msg_send![player, replaceCurrentItemWithPlayerItem: nil];
                    let _: () = msg_send![player, release];
                }
            }
            self.is_playing = false;
            self.pos_secs = 0.0;
            self.last_tick = None;
        }
    }

    impl Drop for NativeAudioBackend {
        fn drop(&mut self) {
            self.stop();
        }
    }
}

#[cfg(target_os = "linux")]
mod native_backend {
    use super::PlaybackSample;
    use std::ffi::{c_char, c_int, c_void, CString};

    const GST_STATE_NULL: c_int = 1;
    const GST_STATE_PAUSED: c_int = 3;
    const GST_STATE_PLAYING: c_int = 4;
    const GST_FORMAT_TIME: c_int = 3;
    const GST_SEEK_FLAG_FLUSH: c_int = 1;

    type GstInitCheck = unsafe extern "C" fn(*mut c_int, *mut *mut *mut c_char, *mut *mut c_void) -> c_int;
    type GstElementFactoryMake = unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_void;
    type GstElementSetState = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    type GstElementQueryPosition = unsafe extern "C" fn(*mut c_void, c_int, *mut i64) -> c_int;
    type GstElementQueryDuration = unsafe extern "C" fn(*mut c_void, c_int, *mut i64) -> c_int;
    type GstElementSeekSimple = unsafe extern "C" fn(*mut c_void, c_int, c_int, i64) -> c_int;
    type GstObjectUnref = unsafe extern "C" fn(*mut c_void);
    type GObjectSetStr = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, ...);

    struct GstApi {
        _lib: *mut c_void,
        init_check: GstInitCheck,
        factory_make: GstElementFactoryMake,
        set_state: GstElementSetState,
        query_position: GstElementQueryPosition,
        query_duration: GstElementQueryDuration,
        seek_simple: GstElementSeekSimple,
        object_unref: GstObjectUnref,
        g_object_set_str: GObjectSetStr,
    }

    impl GstApi {
        unsafe fn load() -> Result<Self, String> {
            let lib = libc::dlopen(c"libgstreamer-1.0.so.0".as_ptr(), libc::RTLD_LAZY);
            if lib.is_null() {
                return Err("Native audio requires libgstreamer-1.0 on Linux".to_string());
            }
            macro_rules! sym {
                ($name:literal, $ty:ty) => {{
                    let p = libc::dlsym(lib, $name.as_ptr() as *const c_char);
                    if p.is_null() {
                        libc::dlclose(lib);
                        return Err(format!("Missing GStreamer symbol {}", $name));
                    }
                    std::mem::transmute::<*mut c_void, $ty>(p)
                }};
            }
            let api = Self {
                _lib: lib,
                init_check: sym!("gst_init_check\0", GstInitCheck),
                factory_make: sym!("gst_element_factory_make\0", GstElementFactoryMake),
                set_state: sym!("gst_element_set_state\0", GstElementSetState),
                query_position: sym!("gst_element_query_position\0", GstElementQueryPosition),
                query_duration: sym!("gst_element_query_duration\0", GstElementQueryDuration),
                seek_simple: sym!("gst_element_seek_simple\0", GstElementSeekSimple),
                object_unref: sym!("gst_object_unref\0", GstObjectUnref),
                g_object_set_str: sym!("g_object_set\0", GObjectSetStr),
            };
            let ok = (api.init_check)(std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
            if ok == 0 {
                return Err("gst_init_check failed".to_string());
            }
            Ok(api)
        }
    }

    pub struct NativeAudioBackend {
        api: Option<GstApi>,
        playbin: *mut c_void,
        is_playing: bool,
        has_started: bool,
    }

    unsafe impl Send for NativeAudioBackend {}

    impl NativeAudioBackend {
        pub fn new() -> Self {
            Self {
                api: None,
                playbin: std::ptr::null_mut(),
                is_playing: false,
                has_started: false,
            }
        }

        pub fn play(&mut self, stream_url: &str) -> Result<(), String> {
            self.stop();
            if self.api.is_none() {
                self.api = Some(unsafe { GstApi::load()? });
            }
            let api = self.api.as_ref().unwrap();
            let c_uri = CString::new(stream_url).map_err(|_| "Invalid URI".to_string())?;
            unsafe {
                let pb = (api.factory_make)(c"playbin".as_ptr(), c"rustamic-bg".as_ptr());
                if pb.is_null() {
                    return Err("GStreamer playbin plugin unavailable".to_string());
                }
                (api.g_object_set_str)(pb, c"uri".as_ptr(), c_uri.as_ptr(), std::ptr::null::<c_void>());
                (api.set_state)(pb, GST_STATE_PLAYING);
                self.playbin = pb;
                self.is_playing = true;
                self.has_started = false;
            }
            Ok(())
        }

        pub fn toggle_play(&mut self) -> Option<bool> {
            if self.playbin.is_null() {
                return None;
            }
            let api = self.api.as_ref()?;
            unsafe {
                if self.is_playing {
                    (api.set_state)(self.playbin, GST_STATE_PAUSED);
                    self.is_playing = false;
                } else {
                    (api.set_state)(self.playbin, GST_STATE_PLAYING);
                    self.is_playing = true;
                }
            }
            Some(self.is_playing)
        }

        pub fn seek(&mut self, secs: f64) {
            if self.playbin.is_null() {
                return;
            }
            if let Some(api) = self.api.as_ref() {
                let ns = (secs.max(0.0) * 1_000_000_000.0) as i64;
                unsafe {
                    let _ = (api.seek_simple)(self.playbin, GST_FORMAT_TIME, GST_SEEK_FLAG_FLUSH, ns);
                }
            }
        }

        pub fn poll(&mut self) -> Option<PlaybackSample> {
            if self.playbin.is_null() {
                return None;
            }
            let api = self.api.as_ref()?;
            let mut pos_ns = 0i64;
            let mut dur_ns = 0i64;
            unsafe {
                let _ = (api.query_position)(self.playbin, GST_FORMAT_TIME, &mut pos_ns);
                let _ = (api.query_duration)(self.playbin, GST_FORMAT_TIME, &mut dur_ns);
            }
            let pos = (pos_ns as f64 / 1_000_000_000.0).max(0.0);
            let dur = (dur_ns as f64 / 1_000_000_000.0).max(0.0);
            if pos > 0.25 {
                self.has_started = true;
            }
            let ended = self.has_started && dur > 1.0 && pos + 0.5 >= dur;
            Some(PlaybackSample {
                is_playing: self.is_playing && !ended,
                position_secs: pos,
                duration_secs: dur,
                ended,
            })
        }

        pub fn stop(&mut self) {
            if !self.playbin.is_null() {
                if let Some(api) = self.api.as_ref() {
                    unsafe {
                        (api.set_state)(self.playbin, GST_STATE_NULL);
                        (api.object_unref)(self.playbin);
                    }
                }
                self.playbin = std::ptr::null_mut();
            }
            self.is_playing = false;
            self.has_started = false;
        }
    }

    impl Drop for NativeAudioBackend {
        fn drop(&mut self) {
            self.stop();
        }
    }
}

fn publish(latest: &Arc<Mutex<BgPlayerState>>, state: &BgPlayerState, wake: &(dyn Fn() + Send + Sync)) {
    if let Ok(mut g) = latest.lock() {
        *g = state.clone();
    }
    wake();
}

fn run_bg_player_loop(
    latest: Arc<Mutex<BgPlayerState>>,
    rx: mpsc::Receiver<BgCmd>,
    gen: Arc<AtomicU64>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    #[cfg(target_os = "windows")]
    let com_ok = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        )
        .is_ok()
    };

    let mut http = WinHttpClient::new();
    let mut backend = native_backend::NativeAudioBackend::new();
    let mut state = BgPlayerState::default();

    loop {
        let cmd = if state.active {
            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match rx.recv() {
                Ok(c) => Some(c),
                Err(_) => break,
            }
        };

        if let Some(c) = cmd {
            match c {
                BgCmd::Shutdown => {
                    backend.stop();
                    break;
                }
                BgCmd::Stop { gen: cmd_gen } => {
                    if cmd_gen < gen.load(Ordering::SeqCst) {
                        continue;
                    }
                    backend.stop();
                    state = BgPlayerState::default();
                    publish(&latest, &state, &*wake);
                }
                BgCmd::TogglePlay => {
                    if state.active {
                        if let Some(playing) = backend.toggle_play() {
                            state.is_playing = playing;
                            state.updated_at = Some(Instant::now());
                            publish(&latest, &state, &*wake);
                        }
                    }
                }
                BgCmd::Seek(secs) => {
                    if state.active {
                        backend.seek(secs);
                        state.position_secs = secs;
                        state.updated_at = Some(Instant::now());
                        publish(&latest, &state, &*wake);
                    }
                }
                BgCmd::PlayUrl { url, gen: cmd_gen } => {
                    if cmd_gen < gen.load(Ordering::SeqCst) {
                        continue;
                    }
                    backend.stop();
                    let validated = match validate_stream_url(&url) {
                        Ok(v) => v,
                        Err(e) => {
                            state = BgPlayerState {
                                url,
                                error_msg: Some(e.to_string()),
                                updated_at: Some(Instant::now()),
                                ..Default::default()
                            };
                            publish(&latest, &state, &*wake);
                            continue;
                        }
                    };
                    state = BgPlayerState {
                        active: false,
                        loading: true,
                        url: validated.url.clone(),
                        source_name: validated.source.app_name().to_string(),
                        updated_at: Some(Instant::now()),
                        ..Default::default()
                    };
                    publish(&latest, &state, &*wake);

                    let resolved = resolve_stream_native(&mut http, &validated);
                    // Discard stale resolution if user stopped or requested another track
                    if cmd_gen < gen.load(Ordering::SeqCst) {
                        continue;
                    }
                    match resolved {
                        Ok(info) => match backend.play(&info.stream_url) {
                            Ok(()) => {
                                state = BgPlayerState {
                                    active: true,
                                    loading: false,
                                    is_playing: true,
                                    url: validated.url,
                                    title: info.title,
                                    artist: info.artist,
                                    source_name: info.source.app_name().to_string(),
                                    video_id: info.video_id,
                                    position_secs: 0.0,
                                    duration_secs: info.duration_secs,
                                    error_msg: None,
                                    updated_at: Some(Instant::now()),
                                };
                                publish(&latest, &state, &*wake);
                            }
                            Err(e) => {
                                state = BgPlayerState {
                                    url: validated.url,
                                    source_name: validated.source.app_name().to_string(),
                                    error_msg: Some(e),
                                    updated_at: Some(Instant::now()),
                                    ..Default::default()
                                };
                                publish(&latest, &state, &*wake);
                            }
                        },
                        Err(e) => {
                            state = BgPlayerState {
                                url: validated.url,
                                source_name: validated.source.app_name().to_string(),
                                error_msg: Some(e),
                                updated_at: Some(Instant::now()),
                                ..Default::default()
                            };
                            publish(&latest, &state, &*wake);
                        }
                    }
                }
            }
        }

        if state.active {
            if let Some(sample) = backend.poll() {
                if sample.ended {
                    backend.stop();
                    state.is_playing = false;
                    state.position_secs = state.duration_secs;
                    state.updated_at = Some(Instant::now());
                    publish(&latest, &state, &*wake);
                } else {
                    let dur = if sample.duration_secs > 1.0 {
                        sample.duration_secs
                    } else {
                        state.duration_secs
                    };
                    let changed = state.is_playing != sample.is_playing
                        || (state.position_secs - sample.position_secs).abs() >= 0.45
                        || (state.duration_secs - dur).abs() >= 0.5;
                    if changed {
                        state.is_playing = sample.is_playing;
                        state.position_secs = sample.position_secs;
                        state.duration_secs = dur;
                        state.updated_at = Some(Instant::now());
                        publish(&latest, &state, &*wake);
                    }
                }
            }
        }
    }

    backend.stop();
    #[cfg(target_os = "windows")]
    if com_ok {
        unsafe {
            windows::Win32::System::Com::CoUninitialize();
        }
    }
}

#[cfg(target_os = "windows")]
pub fn start_bg_player_service(hwnd_raw: isize, wm_bg_player: u32) -> BgPlayerController {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || unsafe {
        if hwnd_raw != 0 {
            let _ = PostMessageW(HWND(hwnd_raw as *mut _), wm_bg_player, WPARAM(0), LPARAM(0));
        }
    });
    start_bg_player_service_with_wake(wake)
}

#[cfg(not(target_os = "windows"))]
pub fn start_bg_player_service(wake: Arc<dyn Fn() + Send + Sync>) -> BgPlayerController {
    start_bg_player_service_with_wake(wake)
}

fn start_bg_player_service_with_wake(wake: Arc<dyn Fn() + Send + Sync>) -> BgPlayerController {
    let latest = Arc::new(Mutex::new(BgPlayerState::default()));
    let latest_bg = latest.clone();
    let gen = Arc::new(AtomicU64::new(0));
    let gen_bg = gen.clone();
    let (tx, rx) = mpsc::channel();
    let _ = std::thread::Builder::new()
        .name("bg-player".to_string())
        .stack_size(512 * 1024)
        .spawn(move || run_bg_player_loop(latest_bg, rx, gen_bg, wake));
    BgPlayerController { latest, tx, gen }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_only_youtube_and_soundcloud_urls() {
        assert_eq!(
            validate_stream_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
                .unwrap()
                .source,
            StreamSource::YouTube
        );
        assert_eq!(
            validate_stream_url("https://youtu.be/dQw4w9WgXcQ").unwrap().source,
            StreamSource::YouTube
        );
        assert_eq!(
            validate_stream_url("https://music.youtube.com/watch?v=dQw4w9WgXcQ")
                .unwrap()
                .source,
            StreamSource::YouTube
        );
        assert_eq!(
            validate_stream_url("https://soundcloud.com/artist/track")
                .unwrap()
                .source,
            StreamSource::SoundCloud
        );
        assert!(validate_stream_url("file:///etc/passwd").is_err());
        assert!(validate_stream_url("https://evil.example.com/watch?v=123").is_err());
        assert!(validate_stream_url("https://youtube.com/watch?v=abc;rm -rf /").is_err());
        assert!(validate_stream_url("https://user@youtube.com/watch?v=dQw4w9WgXcQ").is_err());
    }

    #[test]
    fn extracts_youtube_video_id_across_formats() {
        assert_eq!(
            extract_youtube_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=12"),
            Some("dQw4w9WgXcQ".to_string())
        );
        assert_eq!(
            extract_youtube_video_id("https://youtu.be/9bZkp7q19f0?si=abc"),
            Some("9bZkp7q19f0".to_string())
        );
        assert_eq!(
            extract_youtube_video_id("https://youtube.com/shorts/dQw4w9WgXcQ"),
            Some("dQw4w9WgXcQ".to_string())
        );
        assert_eq!(extract_youtube_video_id("https://youtube.com/watch?v=short"), None);
    }

    #[test]
    fn parses_youtube_innertube_audio_format() {
        let json = r#"{
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"title": "Test Song", "author": "Test Artist", "lengthSeconds": "213"},
            "streamingData": {
                "adaptiveFormats": [
                    {"mimeType": "video/mp4; codecs=\"avc1\"", "bitrate": 1200000, "url": "https://cdn.example/video.mp4"},
                    {"mimeType": "audio/webm; codecs=\"opus\"", "averageBitrate": 160000, "url": "https://cdn.example/audio.webm"},
                    {"mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "averageBitrate": 128000, "url": "https://cdn.example/audio.m4a"}
                ]
            }
        }"#;
        let resolved = parse_youtube_innertube_response(json, "dQw4w9WgXcQ").unwrap();
        assert_eq!(resolved.title, "Test Song");
        assert_eq!(resolved.artist, "Test Artist");
        assert_eq!(resolved.duration_secs, 213.0);
        assert_eq!(resolved.stream_url, "https://cdn.example/audio.m4a");
        assert_eq!(resolved.video_id.as_deref(), Some("dQw4w9WgXcQ"));
    }

    #[test]
    fn parses_soundcloud_hydration_and_client_id() {
        let html = r#"<html><script>window.__sc_hydration = [{"hydratable":"sound","data":{"title":"SC Track","duration":185000,"user":{"username":"SC Artist"},"media":{"transcodings":[{"url":"https://api-v2.soundcloud.com/media/123/stream/progressive","format":{"protocol":"progressive"}}]}}}];</script></html>"#;
        let meta = parse_soundcloud_hydration(html).unwrap();
        assert_eq!(meta.title, "SC Track");
        assert_eq!(meta.artist, "SC Artist");
        assert!((meta.duration_secs - 185.0).abs() < 0.01);
        assert!(meta.transcoding_url.ends_with("/stream/progressive"));

        let js = r#"foo({client_id:"AbCdEfGhIjKlMnOpQrStUvWxYz123456"});"#;
        assert_eq!(
            extract_soundcloud_client_id(js).as_deref(),
            Some("AbCdEfGhIjKlMnOpQrStUvWxYz123456")
        );
    }
}
