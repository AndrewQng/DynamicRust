#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const REDIRECT_URI: &str = "http://127.0.0.1:27183/callback";
const REDIRECT_BIND: &str = "127.0.0.1:27183";
const SCOPES: &str = "user-library-read user-library-modify user-read-currently-playing";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SpotifyToken {
    access_token: String,
    refresh_token: String,
    expires_at_unix: u64,
    #[serde(default)]
    api_verified: bool,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default = "default_expires_in")]
    expires_in: u64,
}

fn default_expires_in() -> u64 {
    3600
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn token_file_path() -> PathBuf {
    crate::config::config_file_path().with_file_name("spotify_token.json")
}

fn load_token() -> Option<SpotifyToken> {
    let path = token_file_path();
    let meta = fs::metadata(&path).ok()?;
    if meta.len() > 65_536 {
        return None;
    }
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str::<SpotifyToken>(&content).ok()
}

fn save_token(tok: &SpotifyToken) -> Result<(), String> {
    let path = token_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(tok).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    if fs::rename(&tmp, &path).is_err() {
        let _ = fs::remove_file(&path);
        fs::rename(&tmp, &path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            e.to_string()
        })?;
    }
    Ok(())
}

pub fn is_connected() -> bool {
    load_token().is_some_and(|t| t.api_verified && !t.refresh_token.trim().is_empty())
}

fn verify_api_access(access_token: &str) -> Result<(), String> {
    let auth_hdr = format!("Authorization: Bearer {access_token}\r\n");
    let (status, _) = https_request("GET", "api.spotify.com", "/v1/me", &auth_hdr, &[])?;
    if (200..300).contains(&status) {
        Ok(())
    } else if status == 403 {
        Err("Spotify Premium required".to_string())
    } else {
        Err(format!("Spotify API error ({status})"))
    }
}

pub fn disconnect() {
    let _ = fs::remove_file(token_file_path());
}

/// Standard FIPS 180-4 SHA-256 digest.
fn sha256_bytes(input: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity((input.len() + 9 + 63) & !63);
    padded.extend_from_slice(input);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// RFC 4648 URL-safe base64 without padding.
fn base64url_encode(bytes: &[u8]) -> String {
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((bytes.len() * 4).div_ceil(3));
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[((n >> 18) & 0x3f) as usize] as char);
        out.push(TBL[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TBL[((n >> 6) & 0x3f) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TBL[(n & 0x3f) as usize] as char);
        }
    }
    out
}

fn generate_pkce_verifier() -> String {
    let mut entropy = [0u8; 48];
    let t_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    for (idx, chunk) in entropy.chunks_mut(8).enumerate() {
        let mut h = DefaultHasher::new();
        t_unix.hash(&mut h);
        Instant::now().hash(&mut h);
        pid.hash(&mut h);
        idx.hash(&mut h);
        chunk.copy_from_slice(&h.finish().to_le_bytes());
    }
    base64url_encode(&entropy)
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

fn parse_query_param(query: &str, key: &str) -> Option<String> {
    let q = query.split('?').nth(1).unwrap_or(query);
    for pair in q.split('&') {
        let (k, v) = pair.split_once('=')?;
        if k == key {
            return Some(v.to_string());
        }
    }
    None
}

#[cfg(windows)]
fn https_request(
    method: &str,
    host: &str,
    path_and_query: &str,
    headers: &str,
    body: &[u8],
) -> Result<(u32, String), String> {
    use std::ffi::c_void;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
        WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
        WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe {
        let sess = WinHttpOpen(
            w!("Rustamic/1.6"),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if sess.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let _ = WinHttpSetTimeouts(sess, 4000, 4000, 5000, 5000);
        let wide_host = to_wide(host);
        let conn = WinHttpConnect(sess, PCWSTR(wide_host.as_ptr()), 443, 0);
        if conn.is_null() {
            let _ = WinHttpCloseHandle(sess);
            return Err("WinHttpConnect failed".to_string());
        }
        let wide_method = to_wide(method);
        let wide_path = to_wide(path_and_query);
        let req = WinHttpOpenRequest(
            conn,
            PCWSTR(wide_method.as_ptr()),
            PCWSTR(wide_path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if req.is_null() {
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(sess);
            return Err("WinHttpOpenRequest failed".to_string());
        }
        let headers_wide: Vec<u16> = headers.encode_utf16().collect();
        let headers_opt = if headers_wide.is_empty() {
            None
        } else {
            Some(headers_wide.as_slice())
        };
        let (opt_ptr, opt_len) = if body.is_empty() {
            (None, 0u32)
        } else {
            (Some(body.as_ptr() as *const c_void), body.len() as u32)
        };
        let sent = WinHttpSendRequest(req, headers_opt, opt_ptr, opt_len, opt_len, 0).is_ok()
            && WinHttpReceiveResponse(req, std::ptr::null_mut()).is_ok();
        if !sent {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(sess);
            return Err("WinHttpSendRequest failed".to_string());
        }

        let mut status: u32 = 0;
        let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut _),
            &mut status_len,
            std::ptr::null_mut(),
        );

        let mut out = Vec::with_capacity(2048);
        let mut buf = [0u8; 8192];
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(req, &mut avail).is_err() || avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(buf.len()) as u32;
            let mut read = 0u32;
            if WinHttpReadData(req, buf.as_mut_ptr() as *mut c_void, to_read, &mut read).is_err()
                || read == 0
            {
                break;
            }
            out.extend_from_slice(&buf[..read as usize]);
            if out.len() > 512 * 1024 {
                break;
            }
        }
        let _ = WinHttpCloseHandle(req);
        let _ = WinHttpCloseHandle(conn);
        let _ = WinHttpCloseHandle(sess);
        Ok((status, String::from_utf8_lossy(&out).to_string()))
    }
}

#[cfg(not(windows))]
fn https_request(
    method: &str,
    host: &str,
    path_and_query: &str,
    headers: &str,
    body: &[u8],
) -> Result<(u32, String), String> {
    let url = format!("https://{host}{path_and_query}");
    let mut cmd = std::process::Command::new("curl");
    cmd.args(["-sS", "--max-time", "5", "-X", method, "-w", "\n%{http_code}"]);
    for line in headers.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            cmd.args(["-H", trimmed]);
        }
    }
    if !body.is_empty() {
        cmd.args(["--data-binary", &String::from_utf8_lossy(body)]);
    }
    cmd.arg(&url);
    let output = cmd.output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&output.stdout);
    let (resp_body, code_str) = text.rsplit_once('\n').unwrap_or(("", text.trim()));
    let status = code_str.trim().parse::<u32>().unwrap_or(0);
    Ok((status, resp_body.to_string()))
}

fn open_browser_url(url: &str) {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let wide_op: Vec<u16> = "open\0".encode_utf16().collect();
        let wide_url: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = ShellExecuteW(
                None,
                PCWSTR(wide_op.as_ptr()),
                PCWSTR(wide_url.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

pub fn start_oauth_login(
    client_id: String,
    on_done: Box<dyn FnOnce(Result<(), String>) + Send>,
) {
    let cid = client_id.trim().to_string();
    if cid.is_empty() {
        on_done(Err("Missing Spotify Client ID".to_string()));
        return;
    }
    let _ = std::thread::Builder::new()
        .name("spotify-oauth".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            let res = (|| -> Result<(), String> {
                let listener = TcpListener::bind(REDIRECT_BIND).map_err(|e| e.to_string())?;
                let _ = listener.set_nonblocking(true);

                let verifier = generate_pkce_verifier();
                let challenge = base64url_encode(&sha256_bytes(verifier.as_bytes()));
                let state = generate_pkce_verifier();
                let state_short: String = state.chars().take(24).collect();

                let auth_url = format!(
                    "https://accounts.spotify.com/authorize?client_id={}&response_type=code&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}&scope={}",
                    url_encode(&cid),
                    url_encode(REDIRECT_URI),
                    url_encode(&challenge),
                    url_encode(&state_short),
                    url_encode(SCOPES),
                );
                open_browser_url(&auth_url);

                let deadline = Instant::now() + Duration::from_secs(90);
                let mut code_opt: Option<String> = None;
                while Instant::now() < deadline {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                            let mut buf = [0u8; 4096];
                            let n = stream.read(&mut buf).unwrap_or(0);
                            let req = String::from_utf8_lossy(&buf[..n]);
                            let first_line = req.lines().next().unwrap_or("");
                            let path = first_line.split_whitespace().nth(1).unwrap_or("");
                            let got_state = parse_query_param(path, "state");
                            let got_code = parse_query_param(path, "code");

                            let ok = got_state.as_deref() == Some(state_short.as_str())
                                && got_code.as_ref().is_some_and(|c| !c.is_empty());
                            let html = if ok {
                                "<html><body style='font-family:sans-serif;background:#111;color:#fff;text-align:center;padding-top:60px'><h2>Connected to Rustamic!</h2><p>You can close this tab and return to Rustamic.</p></body></html>"
                            } else {
                                "<html><body style='font-family:sans-serif;background:#111;color:#f87171;text-align:center;padding-top:60px'><h2>Spotify authorization failed</h2><p>Please try again from Rustamic Studio.</p></body></html>"
                            };
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                html.len(),
                                html
                            );
                            let _ = stream.write_all(resp.as_bytes());
                            let _ = stream.flush();
                            if ok {
                                code_opt = got_code;
                                break;
                            }
                        }
                        Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(80));
                        }
                        Err(e) => return Err(e.to_string()),
                    }
                }
                drop(listener);
                let code = code_opt.ok_or_else(|| "OAuth login timed out".to_string())?;

                let form = format!(
                    "client_id={}&grant_type=authorization_code&code={}&redirect_uri={}&code_verifier={}",
                    url_encode(&cid),
                    url_encode(&code),
                    url_encode(REDIRECT_URI),
                    url_encode(&verifier),
                );
                let (status, body) = https_request(
                    "POST",
                    "accounts.spotify.com",
                    "/api/token",
                    "Content-Type: application/x-www-form-urlencoded\r\n",
                    form.as_bytes(),
                )?;
                if !(200..300).contains(&status) {
                    return Err(format!("Token exchange failed ({status})"));
                }
                let parsed: TokenResponse =
                    serde_json::from_str(&body).map_err(|e| e.to_string())?;
                let mut tok = SpotifyToken {
                    access_token: parsed.access_token,
                    refresh_token: parsed.refresh_token.unwrap_or_default(),
                    expires_at_unix: now_unix() + parsed.expires_in,
                    api_verified: false,
                };
                if tok.refresh_token.is_empty() {
                    return Err("Missing refresh_token".to_string());
                }
                if let Err(err) = verify_api_access(&tok.access_token) {
                    disconnect();
                    return Err(err);
                }
                tok.api_verified = true;
                save_token(&tok)
            })();
            on_done(res);
        });
}

pub fn ensure_access_token(client_id: &str) -> Option<String> {
    let cid = client_id.trim();
    if cid.is_empty() {
        return None;
    }
    let tok = load_token()?;
    if !tok.access_token.is_empty() && now_unix() + 60 < tok.expires_at_unix {
        return Some(tok.access_token);
    }
    if tok.refresh_token.trim().is_empty() {
        return None;
    }
    let form = format!(
        "client_id={}&grant_type=refresh_token&refresh_token={}",
        url_encode(cid),
        url_encode(&tok.refresh_token),
    );
    let (status, body) = https_request(
        "POST",
        "accounts.spotify.com",
        "/api/token",
        "Content-Type: application/x-www-form-urlencoded\r\n",
        form.as_bytes(),
    )
    .ok()?;
    if !(200..300).contains(&status) {
        return None;
    }
    let parsed: TokenResponse = serde_json::from_str(&body).ok()?;
    let updated = SpotifyToken {
        access_token: parsed.access_token.clone(),
        refresh_token: parsed.refresh_token.unwrap_or(tok.refresh_token),
        expires_at_unix: now_unix() + parsed.expires_in,
        api_verified: tok.api_verified,
    };
    let _ = save_token(&updated);
    Some(updated.access_token)
}

fn normalize_spotify_uri(id_or_uri: &str) -> String {
    let trimmed = id_or_uri.trim();
    if trimmed.is_empty() || trimmed.starts_with("spotify:") {
        trimmed.to_string()
    } else {
        format!("spotify:track:{trimmed}")
    }
}

pub fn fetch_current_track_liked(client_id: &str) -> Option<(String, bool)> {
    let token = ensure_access_token(client_id)?;
    let auth_hdr = format!("Authorization: Bearer {token}\r\n");
    let (status, body) = https_request(
        "GET",
        "api.spotify.com",
        "/v1/me/player/currently-playing?additional_types=track,episode",
        &auth_hdr,
        &[],
    )
    .ok()?;
    if status != 200 || body.is_empty() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(&body).ok()?;
    let item = val.get("item")?;
    let track_uri = item
        .get("uri")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| {
            item.get("id")
                .and_then(|v| v.as_str())
                .map(normalize_spotify_uri)
                .filter(|s| !s.is_empty())
        })?;
    let check_path = format!("/v1/me/library/contains?uris={}", url_encode(&track_uri));
    let (c_status, c_body) =
        https_request("GET", "api.spotify.com", &check_path, &auth_hdr, &[]).ok()?;
    if c_status != 200 {
        return None;
    }
    let flags: Vec<bool> = serde_json::from_str(&c_body).ok()?;
    let liked = *flags.first()?;
    Some((track_uri, liked))
}

pub fn set_track_liked(client_id: &str, track_id_or_uri: &str, liked: bool) -> bool {
    let Some(token) = ensure_access_token(client_id) else {
        return false;
    };
    let uri = normalize_spotify_uri(track_id_or_uri);
    if uri.is_empty() {
        return false;
    }
    let auth_hdr = format!("Authorization: Bearer {token}\r\n");
    let path = format!("/v1/me/library?uris={}", url_encode(&uri));
    let method = if liked { "PUT" } else { "DELETE" };
    https_request(method, "api.spotify.com", &path, &auth_hdr, &[])
        .map(|(st, _)| (200..300).contains(&st))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_s256_matches_rfc7636_appendix_b() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let challenge = base64url_encode(&sha256_bytes(verifier.as_bytes()));
        assert_eq!(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn callback_query_parser_extracts_code_and_state() {
        let req = "/callback?code=AQBx_test_123&state=abcDEF";
        assert_eq!(parse_query_param(req, "code").as_deref(), Some("AQBx_test_123"));
        assert_eq!(parse_query_param(req, "state").as_deref(), Some("abcDEF"));
        assert_eq!(parse_query_param(req, "missing"), None);
    }

    #[test]
    fn normalize_spotify_uri_handles_raw_id_and_full_uri() {
        assert_eq!(
            normalize_spotify_uri("4VqPOruhp5EdPBeR92t6lQ"),
            "spotify:track:4VqPOruhp5EdPBeR92t6lQ"
        );
        assert_eq!(
            normalize_spotify_uri("  spotify:episode:7a3LWj5xSFhFRYmztS8wgK  "),
            "spotify:episode:7a3LWj5xSFhFRYmztS8wgK"
        );
        assert_eq!(normalize_spotify_uri("   "), "");
    }
}
