#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

const BRIDGE_ADDR: &str = "127.0.0.1:27184";
const MAX_STATE_AGE: Duration = Duration::from_secs(18);
const MAX_POLL_AGE: Duration = Duration::from_secs(30);
const LONG_POLL_WAIT: Duration = Duration::from_secs(20);
/// Commands not picked up within this window are dropped rather than run late.
const MAX_CMD_AGE: Duration = Duration::from_secs(10);
const MAX_CONCURRENT_CONNS: usize = 8;
const MAX_HEAD_BYTES: usize = 16_384;
const MAX_BODY_BYTES: usize = 32_768;

static ACTIVE_CONNS: AtomicUsize = AtomicUsize::new(0);

struct ConnGuard;
impl Drop for ConnGuard {
    fn drop(&mut self) {
        ACTIVE_CONNS.fetch_sub(1, Ordering::Relaxed);
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BridgeQueueItem {
    #[serde(default)]
    pub index: usize,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub duration: String,
    #[serde(default)]
    pub video_id: Option<String>,
    #[serde(default)]
    pub active: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrowserMediaState {
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub shuffle: Option<bool>,
    #[serde(default)]
    pub repeat: Option<u8>,
    #[serde(default)]
    pub liked: Option<bool>,
    #[serde(default)]
    pub can_shuffle: bool,
    #[serde(default)]
    pub can_repeat: bool,
    #[serde(default)]
    pub can_like: bool,
    #[serde(default)]
    pub video_id: Option<String>,
    #[serde(default)]
    pub queue: Vec<BridgeQueueItem>,
}

struct BridgeState {
    seq: u64,
    cmds: VecDeque<(u64, Instant, String)>,
    media: Option<BrowserMediaState>,
    media_at: Option<Instant>,
    last_poll_at: Option<Instant>,
}

impl Default for BridgeState {
    fn default() -> Self {
        Self {
            seq: 0,
            cmds: VecDeque::with_capacity(8),
            media: None,
            media_at: None,
            last_poll_at: None,
        }
    }
}

struct BridgeHub {
    mu: Mutex<BridgeState>,
    cv: Condvar,
}

static HUB: OnceLock<Arc<BridgeHub>> = OnceLock::new();
static STARTED: OnceLock<()> = OnceLock::new();
static SESSION_ID: OnceLock<String> = OnceLock::new();

pub fn session_id() -> &'static str {
    SESSION_ID.get_or_init(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        format!("{}-{:x}", std::process::id(), nanos)
    })
}

fn hub() -> &'static Arc<BridgeHub> {
    HUB.get_or_init(|| {
        Arc::new(BridgeHub {
            mu: Mutex::new(BridgeState::default()),
            cv: Condvar::new(),
        })
    })
}

pub fn start(on_state_change: Arc<dyn Fn() + Send + Sync>) {
    STARTED.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("browser-bridge".to_string())
            .stack_size(256 * 1024)
            .spawn(move || run_server(on_state_change));
    });
}

pub fn live_state() -> Option<BrowserMediaState> {
    let g = hub().mu.lock().ok()?;
    let at = g.media_at?;
    if at.elapsed() <= MAX_STATE_AGE {
        g.media.clone()
    } else {
        None
    }
}

pub fn is_client_connected() -> bool {
    let Ok(g) = hub().mu.lock() else {
        return false;
    };
    g.last_poll_at
        .is_some_and(|at| at.elapsed() <= MAX_POLL_AGE)
}

pub fn send_command(cmd: &str) -> bool {
    let h = hub();
    let Ok(mut g) = h.mu.lock() else {
        return false;
    };
    let connected = g
        .last_poll_at
        .is_some_and(|at| at.elapsed() <= MAX_POLL_AGE);
    if !connected {
        // Callers fall back to opening the URL; queueing it too would run it twice later
        return false;
    }
    g.seq = g.seq.wrapping_add(1).max(1);
    let seq = g.seq;
    if g.cmds.len() >= 16 {
        g.cmds.pop_front();
    }
    g.cmds.push_back((seq, Instant::now(), cmd.to_string()));
    h.cv.notify_all();
    true
}

pub fn send_navigate(url: &str) -> bool {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://music.youtube.com/")
        || trimmed.starts_with("https://www.youtube.com/"))
        || trimmed.len() > 512
        || trimmed.bytes().any(|b| b <= 0x20 || b == 0x7f)
    {
        return false;
    }
    send_command(&format!("navigate:{trimmed}"))
}

pub fn send_pause_bg() -> bool {
    send_command("pause_bg")
}

pub fn is_valid_yt_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn format_play_queue_cmd(index: usize, video_id: Option<&str>) -> String {
    match video_id.map(str::trim).filter(|v| is_valid_yt_video_id(v)) {
        Some(vid) => format!("play_queue:{index}|{vid}"),
        None => format!("play_queue:{index}"),
    }
}

pub fn send_play_queue_item(index: usize, video_id: Option<&str>) -> bool {
    let cmd = format_play_queue_cmd(index, video_id);
    send_command(&cmd)
}

fn is_origin_allowed(origin_header: Option<&str>) -> bool {
    let Some(raw) = origin_header else {
        return true;
    };
    let o = raw.trim().to_ascii_lowercase();
    if o.is_empty() {
        return false;
    }
    o.starts_with("chrome-extension://")
        || o.starts_with("moz-extension://")
        || o.starts_with("extension://")
}

fn is_host_allowed(host_header: Option<&str>) -> bool {
    let Some(raw) = host_header else {
        return true;
    };
    let h = raw.trim().to_ascii_lowercase();
    h == "127.0.0.1:27184" || h == "127.0.0.1"
}

fn parse_poll_params(path: &str) -> (u64, Option<String>) {
    let Some(q) = path.split('?').nth(1) else {
        return (0, None);
    };
    let mut after = 0u64;
    let mut session = None;
    for pair in q.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == "after" {
                after = v.trim().parse::<u64>().unwrap_or(0);
            } else if k == "session" {
                let s = v.trim();
                if !s.is_empty() {
                    session = Some(s.to_string());
                }
            }
        }
    }
    (after, session)
}

/// A client with no matching session (browser or Rustamic restarted) starts at `latest`, so
/// commands that already ran are never replayed.
fn effective_poll_after(
    after: u64,
    client_session: Option<&str>,
    current_session: &str,
    latest: u64,
) -> u64 {
    match client_session {
        Some(s) if s != current_session => latest,
        None if after == 0 => latest,
        _ => after,
    }
}

fn write_http_response(
    stream: &mut TcpStream,
    status: &str,
    body: &str,
    allowed_origin: Option<&str>,
) {
    let cors_hdr = match allowed_origin {
        Some(o) if !o.trim().is_empty() => format!(
            "Access-Control-Allow-Origin: {}\r\nVary: Origin\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\n",
            o.trim()
        ),
        _ => String::new(),
    };
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\n{cors_hdr}Cache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

/// Reads one HTTP request as raw bytes, so a multi-byte character split across two TCP reads
/// survives intact. Returns the header block and the `Content-Length` body.
fn read_request(stream: &mut impl Read) -> Option<(String, Vec<u8>)> {
    let mut data = Vec::with_capacity(4096);
    let mut buf = [0u8; 4096];
    let head_end = loop {
        if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if data.len() > MAX_HEAD_BYTES {
            return None;
        }
        match stream.read(&mut buf) {
            Ok(n) if n > 0 => data.extend_from_slice(&buf[..n]),
            _ => return None,
        }
    };
    let mut body = data.split_off(head_end + 4);
    data.truncate(head_end);
    let head = String::from_utf8_lossy(&data).into_owned();
    let content_len = head
        .lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.eq_ignore_ascii_case("Content-Length"))
        .and_then(|(_, v)| v.trim().parse::<usize>().ok())
        .unwrap_or(0)
        .min(MAX_BODY_BYTES);
    while body.len() < content_len {
        match stream.read(&mut buf) {
            Ok(n) if n > 0 => body.extend_from_slice(&buf[..n]),
            _ => break,
        }
    }
    body.truncate(content_len);
    Some((head, body))
}

fn handle_client(mut stream: TcpStream, on_state_change: Arc<dyn Fn() + Send + Sync>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

    let Some((head, body)) = read_request(&mut stream) else {
        return;
    };
    let mut lines = head.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let mut origin: Option<&str> = None;
    let mut host: Option<&str> = None;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("Origin") {
                origin = Some(v.trim());
            } else if k.eq_ignore_ascii_case("Host") {
                host = Some(v.trim());
            }
        }
    }

    if !is_host_allowed(host) || !is_origin_allowed(origin) {
        write_http_response(&mut stream, "403 Forbidden", r#"{"ok":false}"#, None);
        return;
    }

    if method.eq_ignore_ascii_case("OPTIONS") {
        write_http_response(&mut stream, "204 No Content", "", origin);
        return;
    }

    if method.eq_ignore_ascii_case("GET") && path.starts_with("/status") {
        let sid = session_id();
        let body = format!(r#"{{"ok":true,"app":"rustamic","sessionId":"{sid}"}}"#);
        write_http_response(&mut stream, "200 OK", &body, origin);
        return;
    }

    if method.eq_ignore_ascii_case("GET") && path.starts_with("/poll") {
        let (raw_after, client_sid) = parse_poll_params(path);
        let sid = session_id();
        let h = hub();
        let mut g = match h.mu.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let after = effective_poll_after(raw_after, client_sid.as_deref(), sid, g.seq);
        g.last_poll_at = Some(Instant::now());
        if g.seq <= after {
            let (guard, _) = match h.cv.wait_timeout_while(g, LONG_POLL_WAIT, |st| st.seq <= after) {
                Ok(res) => res,
                Err(_) => return,
            };
            g = guard;
        }
        g.last_poll_at = Some(Instant::now());
        let next_cmd = g
            .cmds
            .iter()
            .find(|(s, at, _)| *s > after && at.elapsed() <= MAX_CMD_AGE)
            .cloned();
        let (resp_seq, cmd_json) = if let Some((s, _, c)) = next_cmd {
            (
                s,
                serde_json::to_string(&c).unwrap_or_else(|_| "null".to_string()),
            )
        } else {
            (g.seq, "null".to_string())
        };
        drop(g);
        let json = format!(r#"{{"sessionId":"{sid}","seq":{resp_seq},"cmd":{cmd_json}}}"#);
        write_http_response(&mut stream, "200 OK", &json, origin);
        return;
    }

    if method.eq_ignore_ascii_case("POST") && path.starts_with("/state") {
        if let Ok(mut parsed) = serde_json::from_slice::<BrowserMediaState>(&body) {
            parsed.queue.truncate(25);
            let h = hub();
            if let Ok(mut g) = h.mu.lock() {
                let changed = g.media.as_ref() != Some(&parsed);
                g.media = Some(parsed);
                g.media_at = Some(Instant::now());
                g.last_poll_at = Some(Instant::now());
                drop(g);
                if changed {
                    on_state_change();
                }
            }
            write_http_response(&mut stream, "200 OK", r#"{"ok":true}"#, origin);
        } else {
            write_http_response(&mut stream, "400 Bad Request", r#"{"ok":false}"#, origin);
        }
        return;
    }

    write_http_response(&mut stream, "404 Not Found", r#"{"ok":false}"#, origin);
}

fn run_server(on_state_change: Arc<dyn Fn() + Send + Sync>) {
    let Ok(listener) = TcpListener::bind(BRIDGE_ADDR) else {
        return;
    };
    for incoming in listener.incoming() {
        let Ok(stream) = incoming else {
            // One failed accept (e.g. a reset connection) must not stop the bridge
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        if ACTIVE_CONNS.load(Ordering::Relaxed) >= MAX_CONCURRENT_CONNS {
            drop(stream);
            continue;
        }
        ACTIVE_CONNS.fetch_add(1, Ordering::Relaxed);
        let cb = on_state_change.clone();
        if std::thread::Builder::new()
            .name("bridge-req".to_string())
            .stack_size(128 * 1024)
            .spawn(move || {
                let _guard = ConnGuard;
                handle_client(stream, cb);
            })
            .is_err()
        {
            ACTIVE_CONNS.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_poll_after_extracts_seq() {
        assert_eq!(parse_poll_params("/poll?after=42"), (42, None));
        assert_eq!(
            parse_poll_params("/poll?foo=1&after=19&session=abc-123&bar=2"),
            (19, Some("abc-123".to_string()))
        );
        assert_eq!(parse_poll_params("/poll"), (0, None));
        assert_eq!(effective_poll_after(42, Some("old-sid"), "new-sid", 7), 7);
        assert_eq!(effective_poll_after(42, Some("same-sid"), "same-sid", 50), 42);
        // Browser restarted: session storage is empty, so past commands are skipped
        assert_eq!(effective_poll_after(0, None, "sid", 9), 9);
        assert_eq!(effective_poll_after(5, None, "sid", 9), 5);
    }

    #[test]
    fn read_request_keeps_multibyte_text_split_across_reads() {
        struct Chunks(Vec<u8>, usize);
        impl Read for Chunks {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                let n = self.1.min(self.0.len()).min(out.len());
                out[..n].copy_from_slice(&self.0[..n]);
                self.0.drain(..n);
                Ok(n)
            }
        }
        let body = r#"{"source":"ytmusic","queue":[{"title":"Đường về nhà"}]}"#;
        let raw = format!(
            "POST /state HTTP/1.1\r\nHost: 127.0.0.1:27184\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        for step in 1..raw.len() {
            let (head, got) =
                read_request(&mut Chunks(raw.clone().into_bytes(), step)).expect("request");
            assert!(head.starts_with("POST /state"));
            assert_eq!(got, body.as_bytes());
        }
    }

    #[test]
    fn origin_guard_strictly_allows_only_extensions_and_rejects_null_and_web() {
        assert!(!is_origin_allowed(Some("https://evil.example.com")));
        assert!(!is_origin_allowed(Some("http://localhost:3000")));
        assert!(!is_origin_allowed(Some("null")));
        assert!(!is_origin_allowed(Some("file:///C:/test.html")));
        assert!(!is_origin_allowed(Some("")));
        assert!(is_origin_allowed(Some("chrome-extension://abcdef123456")));
        assert!(is_origin_allowed(Some("moz-extension://abcdef123456")));
        assert!(is_origin_allowed(Some("extension://abcdef123456")));
        assert!(is_origin_allowed(None));
    }

    #[test]
    fn host_guard_blocks_dns_rebinding() {
        assert!(is_host_allowed(Some("127.0.0.1:27184")));
        assert!(is_host_allowed(Some("127.0.0.1")));
        assert!(is_host_allowed(None));
        assert!(!is_host_allowed(Some("evil.attacker.com:27184")));
        assert!(!is_host_allowed(Some("localhost:27184")));
    }

    #[test]
    fn queue_state_deserializes_and_play_queue_cmd_validates_video_id() {
        let json = r#"{
            "source":"ytmusic",
            "video_id":"dQw4w9WgXcQ",
            "queue":[
                {"index":3,"title":"Track A","artist":"Artist 1","duration":"3:45","video_id":"dQw4w9WgXcQ","active":true},
                {"index":4,"title":"Track B","artist":"Artist 2","duration":"4:10","video_id":"9bZkp7q19f0","active":false}
            ]
        }"#;
        let parsed: BrowserMediaState = serde_json::from_str(json).expect("valid state json");
        assert_eq!(parsed.source, "ytmusic");
        assert_eq!(parsed.queue.len(), 2);
        assert!(parsed.queue[0].active);
        assert_eq!(parsed.queue[1].index, 4);
        assert_eq!(parsed.queue[1].title, "Track B");

        assert_eq!(
            format_play_queue_cmd(4, Some("9bZkp7q19f0")),
            "play_queue:4|9bZkp7q19f0"
        );
        assert_eq!(
            format_play_queue_cmd(4, Some("bad;id")),
            "play_queue:4"
        );
        assert_eq!(format_play_queue_cmd(2, None), "play_queue:2");
    }
}
