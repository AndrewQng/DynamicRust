use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowTextW, IsIconic, IsWindow, IsWindowVisible,
    PostMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotifBanner {
    pub id: u64,
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub accent_hex: &'static str,
    pub badge_text: &'static str,
    pub target_hwnd: isize,
    pub app_match_hint: String,
    /// If > 0, indicates a browser-tab unread count fallback (e.g. "(3) Instagram").
    pub unread_count: u32,
}

pub struct NotificationController {
    pub latest: Arc<Mutex<Option<NotifBanner>>>,
    pub enabled_flag: Arc<AtomicBool>,
}

fn hash_text(a: &str, b: &str, c: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    a.hash(&mut h);
    0xffu8.hash(&mut h);
    b.hash(&mut h);
    0xffu8.hash(&mut h);
    c.hash(&mut h);
    h.finish()
}

fn classify_brand(
    app_name: &str,
    title: &str,
    body: &str,
) -> (&'static str, &'static str, Option<&'static str>) {
    let combined = format!(
        "{} {} {}",
        app_name.to_lowercase(),
        title.to_lowercase(),
        body.to_lowercase()
    );
    // Check Threads before Instagram (Threads notifications sometimes mention Instagram/Meta)
    if combined.contains("threads.net")
        || combined.contains("threads.com")
        || combined.contains("threads")
    {
        return ("#E2E8F0", "@", Some("Threads"));
    }
    if combined.contains("instagram") {
        return ("#E1306C", "IG", Some("Instagram"));
    }
    if combined.contains("messenger") {
        return ("#A033FF", "M", Some("Messenger"));
    }
    if combined.contains("facebook") {
        return ("#1877F2", "f", Some("Facebook"));
    }
    if combined.contains("zalo") {
        return ("#0068FF", "Z", Some("Zalo"));
    }
    if combined.contains("discord") {
        return ("#5865F2", "D", Some("Discord"));
    }
    if combined.contains("telegram") {
        return ("#26A5E4", "TG", Some("Telegram"));
    }
    if combined.contains("whatsapp") {
        return ("#25D366", "WA", Some("WhatsApp"));
    }
    if combined.contains("tiktok") {
        return ("#FE2C55", "TT", Some("TikTok"));
    }
    if combined.contains("youtube") {
        return ("#FF0033", "YT", Some("YouTube"));
    }
    if combined.contains("gmail") || combined.contains("mail") || combined.contains("outlook") {
        return ("#EA4335", "M", None);
    }
    if combined.contains("chrome") {
        return ("#4285F4", "C", None);
    }
    if combined.contains("edge") {
        return ("#0078D4", "E", None);
    }
    if combined.contains("cốc cốc") || combined.contains("coccoc") {
        return ("#34D399", "CC", None);
    }
    ("#38BDF8", "!", None)
}

fn strip_browser_suffix(raw: &str) -> String {
    raw.split(" - Google Chrome")
        .next()
        .unwrap_or(raw)
        .split(" - Microsoft")
        .next()
        .unwrap_or(raw)
        .split(" - Cốc Cốc")
        .next()
        .unwrap_or(raw)
        .split(" - Brave")
        .next()
        .unwrap_or(raw)
        .split(" — Mozilla Firefox")
        .next()
        .unwrap_or(raw)
        .split(" - Opera")
        .next()
        .unwrap_or(raw)
        .split(" — Zen Browser")
        .next()
        .unwrap_or(raw)
        .trim()
        .to_string()
}

/// Parses a browser window title like "(2) Threads - Google Chrome", "(1) Instagram", "(9+) Messenger".
fn parse_social_tab_unread(window_title: &str) -> Option<(&'static str, u32, String)> {
    let trimmed = window_title.trim();
    if !trimmed.starts_with('(') {
        return None;
    }
    let close_idx = trimmed.find(')')?;
    let num_str = trimmed[1..close_idx].trim().trim_end_matches('+');
    let count: u32 = num_str.parse().ok()?;
    if count == 0 {
        return None;
    }
    let rest = trimmed[close_idx + 1..].trim();
    let lower = rest.to_lowercase();
    let clean_tab = strip_browser_suffix(rest);

    if lower.contains("threads") {
        Some(("Threads", count, clean_tab))
    } else if lower.contains("instagram") {
        Some(("Instagram", count, clean_tab))
    } else if lower.contains("messenger") {
        Some(("Messenger", count, clean_tab))
    } else if lower.contains("facebook") {
        Some(("Facebook", count, clean_tab))
    } else if lower.contains("zalo") {
        Some(("Zalo", count, clean_tab))
    } else {
        None
    }
}

fn is_generic_brand_title(brand: &str, clean_tab: &str) -> bool {
    let t = clean_tab.trim().to_lowercase();
    t == brand.to_lowercase() || t.is_empty()
}

fn scan_social_browser_tabs() -> Vec<(isize, &'static str, u32, String)> {
    struct ScanCtx {
        buf: [u16; 256],
        found: Vec<(isize, &'static str, u32, String)>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut ScanCtx);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let len = GetWindowTextLengthW(hwnd);
        if len < 6 || len >= ctx.buf.len() as i32 {
            return BOOL(1);
        }
        let copied = GetWindowTextW(hwnd, &mut ctx.buf);
        // Zero-alloc fast-reject: unread social browser tabs ALWAYS start with '('!
        if copied < 6 || ctx.buf[0] != b'(' as u16 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&ctx.buf[..copied as usize]);
        if let Some((brand, count, clean_tab)) = parse_social_tab_unread(&title) {
            ctx.found.push((hwnd.0 as isize, brand, count, clean_tab));
        }
        BOOL(1)
    }
    let mut ctx = ScanCtx {
        buf: [0u16; 256],
        found: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.found
}

/// Brings the notification's source browser/app window to the foreground when clicked.
pub fn activate_notification_target(target_hwnd: isize, app_match_hint: &str) {
    unsafe {
        if target_hwnd != 0 {
            let hwnd = HWND(target_hwnd as *mut _);
            if IsWindow(hwnd).as_bool() {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(hwnd);
                return;
            }
        }
        if app_match_hint.is_empty() {
            return;
        }
        struct FindCtx {
            needle: String,
            found: Option<HWND>,
        }
        unsafe extern "system" fn find_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = &mut *(lparam.0 as *mut FindCtx);
            if ctx.found.is_some() || !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 1 || len > 300 {
                return BOOL(1);
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let copied = GetWindowTextW(hwnd, &mut buf);
            if copied > 0 {
                let t = String::from_utf16_lossy(&buf[..copied as usize]).to_lowercase();
                if t.contains(&ctx.needle) {
                    ctx.found = Some(hwnd);
                    return BOOL(0);
                }
            }
            BOOL(1)
        }
        let mut ctx = FindCtx {
            needle: app_match_hint.to_lowercase(),
            found: None,
        };
        let _ = EnumWindows(Some(find_cb), LPARAM(&mut ctx as *mut _ as isize));
        if let Some(hwnd) = ctx.found {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Snapshot fingerprint of a WinRT toast so in-place replaced/spammed toasts
/// with the SAME `Id` still trigger whenever their CreationTime or text changes!
#[derive(Clone, Copy, PartialEq, Eq)]
struct ToastSig {
    creation_ticks: i64,
    content_hash: u64,
}

pub fn start_notification_service(
    hwnd_raw: isize,
    msg_id: u32,
    initially_enabled: bool,
) -> NotificationController {
    let latest: Arc<Mutex<Option<NotifBanner>>> = Arc::new(Mutex::new(None));
    let enabled_flag = Arc::new(AtomicBool::new(initially_enabled));

    let latest_ref = latest.clone();
    let enabled_ref = enabled_flag.clone();

    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }

        let mut winrt_listener: Option<UserNotificationListener> = None;
        let mut winrt_allowed = false;
        let mut winrt_seeded = false;
        let mut seen_toasts: HashMap<u32, ToastSig> = HashMap::new();
        let mut access_retry_ticks: u32 = 0;

        // Browser tab unread state: (hwnd, brand) -> (last_count, last_clean_title)
        let mut tab_states: HashMap<(isize, &'static str), (u32, String)> = HashMap::new();
        let mut tabs_seeded = false;
        let mut next_banner_id: u64 = 1;

        if let Ok(listener) = UserNotificationListener::Current() {
            if let Ok(op) = listener.RequestAccessAsync() {
                if let Ok(status) = op.get() {
                    if status == UserNotificationListenerAccessStatus::Allowed {
                        winrt_allowed = true;
                    }
                }
            }
            winrt_listener = Some(listener);
        }

        loop {
            if !enabled_ref.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }

            // Re-check permission occasionally if user just enabled Windows Notification access
            if !winrt_allowed {
                access_retry_ticks = access_retry_ticks.wrapping_add(1);
                if access_retry_ticks % 20 == 0 {
                    if let Some(ref listener) = winrt_listener {
                        if listener.GetAccessStatus().ok()
                            == Some(UserNotificationListenerAccessStatus::Allowed)
                        {
                            winrt_allowed = true;
                            winrt_seeded = false;
                            seen_toasts.clear();
                        }
                    }
                }
            }

            let mut fresh_banner: Option<NotifBanner> = None;
            let mut newest_creation_ticks: i64 = i64::MIN;

            // 1. Poll WinRT Windows Action Center Toasts (Instagram, Threads, Facebook, Messenger, Zalo, Discord...)
            if winrt_allowed {
                if let Some(ref listener) = winrt_listener {
                    if let Ok(op) = listener.GetNotificationsAsync(NotificationKinds::Toast) {
                        if let Ok(list) = op.get() {
                            let count = list.Size().unwrap_or(0);
                            let mut live_ids = HashSet::with_capacity(count as usize);

                            for i in 0..count {
                                let Ok(n) = list.GetAt(i) else { continue };
                                let Ok(id) = n.Id() else { continue };
                                live_ids.insert(id);

                                let creation_ticks =
                                    n.CreationTime().map(|t| t.UniversalTime).unwrap_or(0);

                                let raw_app = n
                                    .AppInfo()
                                    .ok()
                                    .and_then(|a| a.DisplayInfo().ok())
                                    .and_then(|d| d.DisplayName().ok())
                                    .map(|s| s.to_string())
                                    .unwrap_or_else(|| "Notification".to_string());

                                let mut lines: Vec<String> = Vec::new();
                                if let Ok(notif) = n.Notification() {
                                    if let Ok(vis) = notif.Visual() {
                                        if let Ok(binding_name) =
                                            KnownNotificationBindings::ToastGeneric()
                                        {
                                            if let Ok(binding) = vis.GetBinding(&binding_name) {
                                                if let Ok(texts) = binding.GetTextElements() {
                                                    let tcount = texts.Size().unwrap_or(0);
                                                    for j in 0..tcount {
                                                        if let Ok(el) = texts.GetAt(j) {
                                                            if let Ok(t) = el.Text() {
                                                                let s = t.to_string();
                                                                let tr = s.trim();
                                                                if !tr.is_empty() {
                                                                    lines.push(tr.to_string());
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                let title = lines
                                    .first()
                                    .cloned()
                                    .unwrap_or_else(|| raw_app.clone());
                                let body = if lines.len() > 1 {
                                    lines[1..].join(" · ")
                                } else {
                                    String::new()
                                };

                                let sig = ToastSig {
                                    creation_ticks,
                                    content_hash: hash_text(&raw_app, &title, &body),
                                };

                                if !winrt_seeded {
                                    seen_toasts.insert(id, sig);
                                    continue;
                                }

                                // Detect BOTH brand-new IDs AND in-place replaced/spammed toasts
                                // (where Windows reuses the same ID but updates CreationTime or body!)
                                let is_new_or_updated = seen_toasts
                                    .get(&id)
                                    .map(|prev| *prev != sig)
                                    .unwrap_or(true);
                                seen_toasts.insert(id, sig);

                                if is_new_or_updated && creation_ticks >= newest_creation_ticks {
                                    newest_creation_ticks = creation_ticks;
                                    let (accent_hex, badge_text, brand_override) =
                                        classify_brand(&raw_app, &title, &body);
                                    let display_app = brand_override
                                        .map(|s| s.to_string())
                                        .unwrap_or_else(|| raw_app.clone());
                                    let hint = brand_override
                                        .unwrap_or(raw_app.as_str())
                                        .to_string();

                                    next_banner_id = next_banner_id.wrapping_add(1).max(1);
                                    fresh_banner = Some(NotifBanner {
                                        id: next_banner_id,
                                        app_name: display_app,
                                        title,
                                        body,
                                        accent_hex,
                                        badge_text,
                                        target_hwnd: 0,
                                        app_match_hint: hint,
                                        unread_count: 0,
                                    });
                                }
                            }

                            // Prune dismissed/expired toast IDs so reused IDs always re-trigger cleanly!
                            seen_toasts.retain(|id, _| live_ids.contains(id));
                            winrt_seeded = true;
                        }
                    }
                }
            }

            // 2. Browser Tab Unread Watcher (Threads / Instagram / Facebook / Messenger / Zalo)
            // Handles continuous message spam even when count stays capped or title flashes!
            let active_tabs = scan_social_browser_tabs();
            let mut live_keys = HashSet::with_capacity(active_tabs.len());
            for (tab_hwnd, brand, count, clean_tab) in active_tabs {
                let key = (tab_hwnd, brand);
                live_keys.insert(key);
                let prev = tab_states.get(&key).cloned();
                tab_states.insert(key, (count, clean_tab.clone()));

                if tabs_seeded && fresh_banner.is_none() {
                    let triggered = match prev {
                        None => true,
                        Some((prev_count, prev_title)) => {
                            count > prev_count
                                || (clean_tab != prev_title
                                    && !is_generic_brand_title(brand, &clean_tab))
                        }
                    };
                    if triggered {
                        let (accent_hex, badge_text, _) = classify_brand(brand, &clean_tab, "");
                        next_banner_id = next_banner_id.wrapping_add(1).max(1);
                        fresh_banner = Some(NotifBanner {
                            id: next_banner_id,
                            app_name: brand.to_string(),
                            title: clean_tab,
                            body: String::new(),
                            accent_hex,
                            badge_text,
                            target_hwnd: tab_hwnd,
                            app_match_hint: brand.to_string(),
                            unread_count: count,
                        });
                    }
                }
            }
            tab_states.retain(|k, _| live_keys.contains(k));
            tabs_seeded = true;

            if let Some(banner) = fresh_banner {
                if let Ok(mut g) = latest_ref.lock() {
                    *g = Some(banner);
                }
                unsafe {
                    let _ = PostMessageW(
                        HWND(hwnd_raw as *mut _),
                        msg_id,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }

            std::thread::sleep(Duration::from_millis(550));
        }
    });

    NotificationController {
        latest,
        enabled_flag,
    }
}
