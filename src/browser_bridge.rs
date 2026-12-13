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
const MAX_CONCURRENT_CONNS: usize = 8;

static ACTIVE_CONNS: AtomicUsize = AtomicUsize::new(0);

struct ConnGuard;
impl Drop for ConnGuard {
    fn drop(&mut self) {
        ACTIVE_CONNS.fetch_sub(1, Ordering::Relaxed);
    }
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
}

struct BridgeState {
    seq: u64,
    cmds: VecDeque<(u64, String)>,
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
    g.seq = g.seq.wrapping_add(1).max(1);
    let seq = g.seq;
    if g.cmds.len() >= 16 {
        g.cmds.pop_front();
    }
    g.cmds.push_back((seq, cmd.to_string()));
    h.cv.notify_all();
    connected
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

fn parse_poll_after(path: &str) -> u64 {
    let Some(q) = path.split('?').nth(1) else {
        return 0;
    };
    for pair in q.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == "after" {
                return v.trim().parse::<u64>().unwrap_or(0);
            }
        }
    }
    0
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

fn handle_client(mut stream: TcpStream, on_state_change: Arc<dyn Fn() + Send + Sync>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

    let mut buf = [0u8; 8192];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let raw = String::from_utf8_lossy(&buf[..n]);
    let (head, body_part) = raw.split_once("\r\n\r\n").unwrap_or((raw.as_ref(), ""));
    let mut lines = head.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let mut origin: Option<&str> = None;
    let mut host: Option<&str> = None;
    let mut content_len: usize = 0;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("Origin") {
                origin = Some(v.trim());
            } else if k.eq_ignore_ascii_case("Host") {
                host = Some(v.trim());
            } else if k.eq_ignore_ascii_case("Content-Length") {
                content_len = v.trim().parse::<usize>().unwrap_or(0).min(16_384);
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
        write_http_response(&mut stream, "200 OK", r#"{"ok":true,"app":"rustamic"}"#, origin);
        return;
    }

    if method.eq_ignore_ascii_case("GET") && path.starts_with("/poll") {
        let after = parse_poll_after(path);
        let h = hub();
        let mut g = match h.mu.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        g.last_poll_at = Some(Instant::now());
        if g.seq <= after {
            let (guard, _) = match h.cv.wait_timeout_while(g, LONG_POLL_WAIT, |st| st.seq <= after) {
                Ok(res) => res,
                Err(_) => return,
            };
            g = guard;
        }
        g.last_poll_at = Some(Instant::now());
        let next_cmd = g.cmds.iter().find(|(s, _)| *s > after).cloned();
        let (resp_seq, cmd_json) = if let Some((s, c)) = next_cmd {
            (s, format!("\"{c}\""))
        } else {
            (g.seq, "null".to_string())
        };
        drop(g);
        let json = format!(r#"{{"seq":{resp_seq},"cmd":{cmd_json}}}"#);
        write_http_response(&mut stream, "200 OK", &json, origin);
        return;
    }

    if method.eq_ignore_ascii_case("POST") && path.starts_with("/state") {
        let mut body_bytes = body_part.as_bytes().to_vec();
        while body_bytes.len() < content_len {
            let mut extra = [0u8; 2048];
            let Ok(m) = stream.read(&mut extra) else {
                break;
            };
            if m == 0 {
                break;
            }
            body_bytes.extend_from_slice(&extra[..m]);
        }
        if let Ok(parsed) = serde_json::from_slice::<BrowserMediaState>(&body_bytes) {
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
            break;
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
        assert_eq!(parse_poll_after("/poll?after=42"), 42);
        assert_eq!(parse_poll_after("/poll?foo=1&after=19&bar=2"), 19);
        assert_eq!(parse_poll_after("/poll"), 0);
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
}
