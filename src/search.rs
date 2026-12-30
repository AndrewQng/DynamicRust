use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::lyrics::{url_encode_component, WinHttpClient};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchTarget {
    #[default]
    Auto,
    Spotify,
    YouTubeMusic,
    YouTube,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchTrack {
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub duration_secs: u32,
    #[serde(default)]
    pub source: SearchTarget,
    #[serde(default)]
    pub spotify_id: Option<String>,
    #[serde(default)]
    pub yt_video_id: Option<String>,
}

impl SearchTrack {
    pub fn dedup_key(&self) -> String {
        format!(
            "{}|{}",
            self.title.trim().to_ascii_lowercase(),
            self.artist.trim().to_ascii_lowercase()
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchAction {
    SpotifyUri(String),
    SpotifySearch(String),
    BrowserUrl { url: String, is_ytm: bool },
}

pub fn build_launch_action(track: &SearchTrack, target: SearchTarget) -> LaunchAction {
    let q = if track.artist.trim().is_empty() {
        track.title.trim().to_string()
    } else {
        format!("{} {}", track.title.trim(), track.artist.trim())
    };
    let enc = url_encode_component(&q);
    match target {
        // Never hijack an explicit Spotify target to YouTube / YouTube Music
        SearchTarget::Spotify => {
            if let Some(ref sid) = track.spotify_id {
                if !sid.is_empty() {
                    return LaunchAction::SpotifyUri(format!("spotify:track:{sid}"));
                }
            }
            LaunchAction::SpotifySearch(format!("spotify:search:{enc}"))
        }
        SearchTarget::YouTubeMusic => {
            if let Some(ref vid) = track.yt_video_id {
                if vid.len() == 11 {
                    return LaunchAction::BrowserUrl {
                        url: format!("https://music.youtube.com/watch?v={vid}"),
                        is_ytm: true,
                    };
                }
            }
            LaunchAction::BrowserUrl {
                url: format!("https://music.youtube.com/search?q={enc}"),
                is_ytm: true,
            }
        }
        SearchTarget::YouTube => {
            if let Some(ref vid) = track.yt_video_id {
                if vid.len() == 11 {
                    return LaunchAction::BrowserUrl {
                        url: format!("https://www.youtube.com/watch?v={vid}"),
                        is_ytm: false,
                    };
                }
            }
            LaunchAction::BrowserUrl {
                url: format!("https://www.youtube.com/results?search_query={enc}"),
                is_ytm: false,
            }
        }
        SearchTarget::Auto => {
            if track.source == SearchTarget::Spotify {
                if let Some(ref sid) = track.spotify_id {
                    if !sid.is_empty() {
                        return LaunchAction::SpotifyUri(format!("spotify:track:{sid}"));
                    }
                }
            }
            if let Some(ref vid) = track.yt_video_id {
                if vid.len() == 11 {
                    let is_ytm = track.source != SearchTarget::YouTube;
                    let host = if is_ytm {
                        "music.youtube.com"
                    } else {
                        "www.youtube.com"
                    };
                    return LaunchAction::BrowserUrl {
                        url: format!("https://{host}/watch?v={vid}"),
                        is_ytm,
                    };
                }
            }
            LaunchAction::BrowserUrl {
                url: format!("https://music.youtube.com/search?q={enc}"),
                is_ytm: true,
            }
        }
    }
}

pub fn launch_action_os(action: &LaunchAction) {
    match action {
        LaunchAction::BrowserUrl { url, .. } => {
            if crate::browser_bridge::is_client_connected()
                && crate::browser_bridge::send_navigate(url)
            {
                return;
            }
            open_uri_os(url);
        }
        LaunchAction::SpotifyUri(uri) | LaunchAction::SpotifySearch(uri) => {
            open_uri_os(uri);
        }
    }
}

fn open_uri_os(uri: &str) {
    #[cfg(target_os = "windows")]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let w_uri: Vec<u16> = uri.encode_utf16().chain(std::iter::once(0)).collect();
        let w_op: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = ShellExecuteW(
                HWND::default(),
                PCWSTR(w_op.as_ptr()),
                PCWSTR(w_uri.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(uri).spawn();
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(uri).spawn();
    }
}

// ------------------------------------------------------------------- Cross-Source Playlist

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlaylistState {
    pub items: Vec<SearchTrack>,
    #[serde(skip)]
    pub active: bool,
    #[serde(skip)]
    pub current_idx: Option<usize>,
    pub shuffle: bool,
    pub loop_all: bool,
}

impl PlaylistState {
    pub fn add_unique(&mut self, track: SearchTrack) -> bool {
        let key = track.dedup_key();
        if self.items.iter().any(|t| t.dedup_key() == key) {
            return false;
        }
        if self.items.len() >= 100 {
            return false;
        }
        self.items.push(track);
        true
    }

    pub fn remove(&mut self, idx: usize) {
        if idx >= self.items.len() {
            return;
        }
        self.items.remove(idx);
        if self.items.is_empty() {
            self.active = false;
            self.current_idx = None;
        } else if let Some(cur) = self.current_idx {
            // Removing the current track steps back too, so Next plays the one that took its place
            if idx <= cur {
                self.current_idx = cur.checked_sub(1);
            }
        }
    }

    pub fn move_up(&mut self, idx: usize) {
        if idx > 0 && idx < self.items.len() {
            self.items.swap(idx, idx - 1);
            if self.current_idx == Some(idx) {
                self.current_idx = Some(idx - 1);
            } else if self.current_idx == Some(idx - 1) {
                self.current_idx = Some(idx);
            }
        }
    }

    pub fn move_down(&mut self, idx: usize) {
        if idx + 1 < self.items.len() {
            self.items.swap(idx, idx + 1);
            if self.current_idx == Some(idx) {
                self.current_idx = Some(idx + 1);
            } else if self.current_idx == Some(idx + 1) {
                self.current_idx = Some(idx);
            }
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.active = false;
        self.current_idx = None;
    }

    pub fn select(&mut self, idx: usize) -> Option<SearchTrack> {
        let track = self.items.get(idx)?.clone();
        self.active = true;
        self.current_idx = Some(idx);
        Some(track)
    }

    /// Starts the queued playlist if inactive, or advances to the next track.
    pub fn advance_next(&mut self) -> Option<SearchTrack> {
        if self.items.is_empty() {
            self.active = false;
            self.current_idx = None;
            return None;
        }
        if !self.active {
            self.active = true;
            self.current_idx = Some(0);
            return self.items.first().cloned();
        }
        let len = self.items.len();
        let Some(cur) = self.current_idx else {
            self.current_idx = Some(0);
            return self.items.first().cloned();
        };
        let next = if self.shuffle && len > 1 {
            let seed = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as usize)
                .unwrap_or(1);
            let mut pick = seed % len;
            if pick == cur {
                pick = (pick + 1) % len;
            }
            pick
        } else if cur + 1 < len {
            cur + 1
        } else if self.loop_all {
            0
        } else {
            self.active = false;
            self.current_idx = None;
            return None;
        };
        self.current_idx = Some(next);
        self.items.get(next).cloned()
    }
}

fn playlist_file_path() -> PathBuf {
    crate::config::config_file_path().with_file_name("playlist.json")
}

pub fn load_playlist() -> PlaylistState {
    let path = playlist_file_path();
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() <= 262_144 {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(parsed) = serde_json::from_str::<PlaylistState>(&raw) {
                    return parsed;
                }
            }
        }
    }
    PlaylistState::default()
}

pub fn save_playlist(pl: &PlaylistState) {
    let path = playlist_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(pl) {
        let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
        if fs::write(&tmp, json).is_ok() && fs::rename(&tmp, &path).is_err() {
            let _ = fs::remove_file(&path);
            let _ = fs::rename(&tmp, &path);
        }
    }
}

// ------------------------------------------------------------------- Generation-Guarded Async Search

#[derive(Debug, Clone, Default)]
pub struct SearchSnapshot {
    pub generation: u64,
    pub query: String,
    pub loading: bool,
    pub results: Vec<SearchTrack>,
}

struct SearchReq {
    generation: u64,
    query: String,
    target: SearchTarget,
}

pub struct MusicSearchController {
    pub latest: Arc<Mutex<SearchSnapshot>>,
    pub generation: Arc<AtomicU64>,
    tx: mpsc::Sender<SearchReq>,
}

impl MusicSearchController {
    pub fn search(&self, query: &str, target: SearchTarget) -> u64 {
        let gen = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let q = query.trim().to_string();
        if q.is_empty() {
            if let Ok(mut g) = self.latest.lock() {
                *g = SearchSnapshot {
                    generation: gen,
                    query: String::new(),
                    loading: false,
                    results: Vec::new(),
                };
            }
            return gen;
        }
        let _ = self.tx.send(SearchReq {
            generation: gen,
            query: q,
            target,
        });
        gen
    }

    pub fn clear(&self) {
        let gen = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        if let Ok(mut g) = self.latest.lock() {
            *g = SearchSnapshot {
                generation: gen,
                query: String::new(),
                loading: false,
                results: Vec::new(),
            };
        }
    }
}

pub fn should_apply_search_result(current_gen: u64, result_gen: u64) -> bool {
    result_gen == current_gen
}

fn parse_yt_search_tracks(body: &str, source: SearchTarget) -> Vec<SearchTrack> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect_yt_tracks_recursive(&val, source, &mut out);
    out
}

fn collect_yt_tracks_recursive(val: &Value, source: SearchTarget, out: &mut Vec<SearchTrack>) {
    if out.len() >= 8 {
        return;
    }
    match val {
        Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer") {
                if let Some(vid) = vr["videoId"].as_str().filter(|v| v.len() == 11) {
                    let title = vr["title"]["runs"]
                        .as_array()
                        .and_then(|a| a.first())
                        .and_then(|r| r["text"].as_str())
                        .unwrap_or("")
                        .trim();
                    let artist = vr["ownerText"]["runs"]
                        .as_array()
                        .and_then(|a| a.first())
                        .and_then(|r| r["text"].as_str())
                        .unwrap_or("")
                        .trim();
                    if !title.is_empty()
                        && !out
                            .iter()
                            .any(|t| t.yt_video_id.as_deref() == Some(vid))
                    {
                        out.push(SearchTrack {
                            title: title.to_string(),
                            artist: artist.to_string(),
                            duration_secs: 0,
                            source,
                            spotify_id: None,
                            yt_video_id: Some(vid.to_string()),
                        });
                    }
                }
                return;
            }
            if let Some(mrl) = map.get("musicResponsiveListItemRenderer") {
                let vid = mrl["playlistItemData"]["videoId"]
                    .as_str()
                    .filter(|v| v.len() == 11);
                if let Some(vid) = vid {
                    let cols = mrl["flexColumns"].as_array();
                    let title = cols
                        .and_then(|c| c.first())
                        .and_then(|c| {
                            c["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"]
                                .as_array()
                        })
                        .and_then(|a| a.first())
                        .and_then(|r| r["text"].as_str())
                        .unwrap_or("")
                        .trim();
                    let artist = cols
                        .and_then(|c| c.get(1))
                        .and_then(|c| {
                            c["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"]
                                .as_array()
                        })
                        .and_then(|a| a.first())
                        .and_then(|r| r["text"].as_str())
                        .unwrap_or("")
                        .trim();
                    if !title.is_empty()
                        && !out
                            .iter()
                            .any(|t| t.yt_video_id.as_deref() == Some(vid))
                    {
                        out.push(SearchTrack {
                            title: title.to_string(),
                            artist: artist.to_string(),
                            duration_secs: 0,
                            source: SearchTarget::YouTubeMusic,
                            spotify_id: None,
                            yt_video_id: Some(vid.to_string()),
                        });
                    }
                }
                return;
            }
            for v in map.values() {
                collect_yt_tracks_recursive(v, source, out);
                if out.len() >= 8 {
                    break;
                }
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_yt_tracks_recursive(v, source, out);
                if out.len() >= 8 {
                    break;
                }
            }
        }
        _ => {}
    }
}

fn run_search_query(http: &mut WinHttpClient, query: &str, target: SearchTarget) -> Vec<SearchTrack> {
    let q_json = serde_json::to_string(query).unwrap_or_else(|_| "\"\"".to_string());
    if target == SearchTarget::YouTube {
        let body = format!(
            r#"{{"context":{{"client":{{"clientName":"WEB","clientVersion":"2.20240101.00.00"}}}},"query":{q_json}}}"#
        );
        if let Ok((200, resp)) = http.post(
            "www.youtube.com",
            "/youtubei/v1/search?prettyPrint=false",
            "Content-Type: application/json\r\nAccept: application/json\r\n",
            body.as_bytes(),
        ) {
            return parse_yt_search_tracks(&resp, SearchTarget::YouTube);
        }
        return Vec::new();
    }

    // Default / YouTubeMusic / Auto / Spotify fallback search via YouTube Music Innertube
    let body = format!(
        r#"{{"context":{{"client":{{"clientName":"WEB_REMIX","clientVersion":"1.20240101.01.00"}}}},"query":{q_json},"params":"EgWKAQIIAWoMEAMQBBAJEAoQBRAV"}}"#
    );
    if let Ok((200, resp)) = http.post(
        "music.youtube.com",
        "/youtubei/v1/search?prettyPrint=false",
        "Content-Type: application/json\r\nAccept: application/json\r\nOrigin: https://music.youtube.com\r\n",
        body.as_bytes(),
    ) {
        let mut tracks = parse_yt_search_tracks(&resp, target);
        if target == SearchTarget::Spotify {
            // Preserve Spotify source tag without hijacking to YT on launch
            for t in &mut tracks {
                t.source = SearchTarget::Spotify;
            }
        }
        if !tracks.is_empty() {
            return tracks;
        }
    }
    Vec::new()
}

#[cfg(target_os = "windows")]
pub fn start_search_service(hwnd_raw: isize, msg_id: u32) -> MusicSearchController {
    start_search_service_inner(Arc::new(move || unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            windows::Win32::Foundation::HWND(hwnd_raw as *mut std::ffi::c_void),
            msg_id,
            windows::Win32::Foundation::WPARAM(0),
            windows::Win32::Foundation::LPARAM(0),
        );
    }))
}

#[cfg(not(target_os = "windows"))]
pub fn start_search_service(wake: Arc<dyn Fn() + Send + Sync>) -> MusicSearchController {
    start_search_service_inner(wake)
}

fn start_search_service_inner(wake_ui: Arc<dyn Fn() + Send + Sync>) -> MusicSearchController {
    let latest = Arc::new(Mutex::new(SearchSnapshot::default()));
    let generation = Arc::new(AtomicU64::new(0));
    let (tx, rx) = mpsc::channel::<SearchReq>();
    let latest_bg = latest.clone();
    let gen_bg = generation.clone();

    let _ = std::thread::Builder::new()
        .name("music-search".to_string())
        .stack_size(384 * 1024)
        .spawn(move || {
            let mut http: Option<WinHttpClient> = None;
            while let Ok(mut req) = rx.recv() {
                while let Ok(newer) = rx.try_recv() {
                    req = newer;
                }
                if !should_apply_search_result(gen_bg.load(Ordering::Acquire), req.generation) {
                    continue;
                }
                if let Ok(mut g) = latest_bg.lock() {
                    g.generation = req.generation;
                    g.query = req.query.clone();
                    g.loading = true;
                }
                wake_ui();

                let client = http.get_or_insert_with(WinHttpClient::new);
                let results = run_search_query(client, &req.query, req.target);
                if !should_apply_search_result(gen_bg.load(Ordering::Acquire), req.generation) {
                    continue;
                }
                if let Ok(mut g) = latest_bg.lock() {
                    *g = SearchSnapshot {
                        generation: req.generation,
                        query: req.query,
                        loading: false,
                        results,
                    };
                }
                wake_ui();
            }
        });

    MusicSearchController {
        latest,
        generation,
        tx,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spotify_target_never_hijacks_to_youtube_when_spotify_id_missing() {
        let track = SearchTrack {
            title: "Blinding Lights".into(),
            artist: "The Weeknd".into(),
            duration_secs: 200,
            source: SearchTarget::YouTubeMusic,
            spotify_id: None,
            yt_video_id: Some("4NRXx6U8ABQ".into()),
        };
        let act = build_launch_action(&track, SearchTarget::Spotify);
        assert!(
            matches!(act, LaunchAction::SpotifySearch(ref s) if s.starts_with("spotify:search:")),
            "Spotify target must never launch YouTube: got {act:?}"
        );
    }

    #[test]
    fn playlist_next_starts_queued_playlist_when_inactive_and_advances() {
        let mut pl = PlaylistState::default();
        assert!(pl.add_unique(SearchTrack {
            title: "Track 1".into(),
            artist: "A".into(),
            duration_secs: 180,
            source: SearchTarget::YouTubeMusic,
            spotify_id: None,
            yt_video_id: Some("aaaaaaaaaaa".into()),
        }));
        assert!(pl.add_unique(SearchTrack {
            title: "Track 2".into(),
            artist: "B".into(),
            duration_secs: 190,
            source: SearchTarget::Spotify,
            spotify_id: Some("sp123".into()),
            yt_video_id: None,
        }));
        assert!(!pl.active);
        let first = pl.advance_next().expect("starts queued playlist");
        assert!(pl.active);
        assert_eq!(first.title, "Track 1");
        let second = pl.advance_next().expect("advances to track 2");
        assert_eq!(second.title, "Track 2");
        assert!(pl.advance_next().is_none());
        assert!(!pl.active);
    }

    #[test]
    fn removing_tracks_keeps_next_in_order() {
        let playlist = || PlaylistState {
            items: ["A", "B", "C", "D"]
                .into_iter()
                .map(|t| SearchTrack {
                    title: t.into(),
                    artist: String::new(),
                    duration_secs: 0,
                    source: SearchTarget::Auto,
                    spotify_id: None,
                    yt_video_id: None,
                })
                .collect(),
            ..PlaylistState::default()
        };
        // (playing, removed, expected next)
        for (playing, removed, next) in [(2, 0, "D"), (1, 3, "C"), (1, 1, "C"), (0, 0, "B")] {
            let mut pl = playlist();
            pl.select(playing);
            pl.remove(removed);
            assert_eq!(pl.advance_next().expect("next track").title, next);
        }
    }

    #[test]
    fn search_generation_guard_drops_stale_responses() {
        assert!(!should_apply_search_result(5, 4));
        assert!(should_apply_search_result(5, 5));
    }
}
