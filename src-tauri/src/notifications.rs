use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::VARIANT;
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationCondition, IUIAutomationSelectionItemPattern,
    TreeScope_Descendants, UIA_ControlTypePropertyId, UIA_SelectionItemPatternId,
    UIA_TabItemControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowTextLengthW, GetWindowTextW, IsIconic, IsWindow,
    IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE,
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

fn sanitize_notif_text(raw: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(raw.len().min(max_chars));
    let mut prev_space = false;
    for ch in raw.chars() {
        let mapped = if ch.is_control() { ' ' } else { ch };
        if mapped == ' ' {
            if prev_space || out.is_empty() {
                continue;
            }
            prev_space = true;
        } else {
            prev_space = false;
        }
        out.push(mapped);
        if out.chars().count() >= max_chars {
            break;
        }
    }
    out.trim().to_string()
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
        .split(" - Audio playing")
        .next()
        .unwrap_or(raw)
        .split(" - Đang phát âm thanh")
        .next()
        .unwrap_or(raw)
        .trim()
        .to_string()
}

/// Parses a browser window or background tab title like "(2) Threads", "(1) Instagram", "(9+) Messenger".
fn parse_social_tab_unread(raw_title: &str) -> Option<(&'static str, u32, String)> {
    let trimmed = raw_title.trim();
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

/// Enumerates visible top-level Chromium/Firefox browser windows (0 heap allocs!).
fn collect_browser_windows() -> Vec<HWND> {
    struct Ctx {
        cls: [u16; 48],
        wins: Vec<HWND>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let tlen = GetWindowTextLengthW(hwnd);
        if tlen <= 0 {
            return BOOL(1);
        }
        let clen = GetClassNameW(hwnd, &mut ctx.cls);
        if clen <= 0 {
            return BOOL(1);
        }
        let s = &ctx.cls[..clen as usize];
        // Match Chrome_WidgetWin_1 (Chrome, Edge, Cốc Cốc, Brave, Opera, Vivaldi) & MozillaWindowClass (Firefox, Zen)
        let is_chromium = s
            == [
                b'C' as u16, b'h' as u16, b'r' as u16, b'o' as u16, b'm' as u16, b'e' as u16,
                b'_' as u16, b'W' as u16, b'i' as u16, b'd' as u16, b'g' as u16, b'e' as u16,
                b't' as u16, b'W' as u16, b'i' as u16, b'n' as u16, b'_' as u16, b'1' as u16,
            ];
        let is_firefox = s
            == [
                b'M' as u16, b'o' as u16, b'z' as u16, b'i' as u16, b'l' as u16, b'l' as u16,
                b'a' as u16, b'W' as u16, b'i' as u16, b'n' as u16, b'd' as u16, b'o' as u16,
                b'w' as u16, b'C' as u16, b'l' as u16, b'a' as u16, b's' as u16, b's' as u16,
            ];
        if is_chromium || is_firefox {
            ctx.wins.push(hwnd);
        }
        BOOL(1)
    }
    let mut ctx = Ctx {
        cls: [0u16; 48],
        wins: Vec::with_capacity(4),
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.wins
}

/// Scans BOTH active browser titles AND ALL background browser tabs via Windows UI Automation!
/// This detects `(1) Instagram`, `(2) Facebook`, `(1) Threads`, `(3) Messenger` EVEN WHEN YOU ARE
/// ON A DIFFERENT TAB OR IN ANOTHER APP (and even if Windows Notifications for Chrome are OFF)!
fn scan_all_social_tabs(
    uia: Option<&IUIAutomation>,
    tab_cond: Option<&IUIAutomationCondition>,
    scan_background_uia: bool,
) -> Vec<(isize, &'static str, u32, String)> {
    let mut found: Vec<(isize, &'static str, u32, String)> = Vec::new();
    let mut seen_brand_in_win: HashSet<(isize, &'static str)> = HashSet::new();
    let browser_wins = collect_browser_windows();

    // Fast path: check active window titles first (zero allocs unless starting with '(')
    let mut buf = [0u16; 256];
    for &hwnd in &browser_wins {
        let copied = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if copied >= 6 && buf[0] == b'(' as u16 {
            let title = String::from_utf16_lossy(&buf[..copied as usize]);
            if let Some((brand, count, clean_tab)) = parse_social_tab_unread(&title) {
                let h = hwnd.0 as isize;
                if seen_brand_in_win.insert((h, brand)) {
                    found.push((h, brand, count, sanitize_notif_text(&clean_tab, 120)));
                }
            }
        }
    }

    // Background tabs path via UI Automation (reusing pre-built tab condition for 0 COM alloc churn!)
    if scan_background_uia {
        if let (Some(uia), Some(cond)) = (uia, tab_cond) {
            unsafe {
                for &hwnd in &browser_wins {
                    let Ok(root_el) = uia.ElementFromHandle(hwnd) else {
                        continue;
                    };
                    let Ok(tabs) = root_el.FindAll(TreeScope_Descendants, cond) else {
                        continue;
                    };
                    let len = tabs.Length().unwrap_or(0);
                    let h = hwnd.0 as isize;
                    for i in 0..len {
                        let Ok(tab_el) = tabs.GetElement(i) else {
                            continue;
                        };
                        let Ok(bstr_name) = tab_el.CurrentName() else {
                            continue;
                        };
                        let name = bstr_name.to_string();
                        if !name.starts_with('(') {
                            continue;
                        }
                        if let Some((brand, count, clean_tab)) = parse_social_tab_unread(&name) {
                            if seen_brand_in_win.insert((h, brand)) {
                                found.push((h, brand, count, sanitize_notif_text(&clean_tab, 120)));
                            }
                        }
                    }
                }
            }
        }
    }

    found
}

/// Switches a browser window directly to the matching background tab via UI Automation (returns true if found).
fn try_select_browser_tab(hwnd: HWND, brand_hint: &str) -> bool {
    if brand_hint.is_empty() {
        return false;
    }
    let needle = brand_hint.to_lowercase();
    unsafe {
        let Ok(uia): Result<IUIAutomation, _> =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
        else {
            return false;
        };
        let Ok(root_el) = uia.ElementFromHandle(hwnd) else {
            return false;
        };
        let tab_val = VARIANT::from(UIA_TabItemControlTypeId.0);
        let Ok(cond) = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &tab_val) else {
            return false;
        };
        let Ok(tabs) = root_el.FindAll(TreeScope_Descendants, &cond) else {
            return false;
        };
        let len = tabs.Length().unwrap_or(0);
        for i in 0..len {
            let Ok(tab_el) = tabs.GetElement(i) else {
                continue;
            };
            let Ok(name) = tab_el.CurrentName() else {
                continue;
            };
            let lower = name.to_string().to_lowercase();
            if lower.contains(&needle) {
                if let Ok(sel) =
                    tab_el.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                        UIA_SelectionItemPatternId,
                    )
                {
                    let _ = sel.Select();
                    return true;
                }
            }
        }
    }
    false
}

/// Brings the notification's source browser/app window to the foreground (and switches to the exact tab!).
pub fn activate_notification_target(target_hwnd: isize, app_match_hint: &str) {
    let hint = app_match_hint.to_string();
    std::thread::spawn(move || unsafe {
        let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        if target_hwnd != 0 {
            let hwnd = HWND(target_hwnd as *mut _);
            if IsWindow(hwnd).as_bool() {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(hwnd);
                let _ = try_select_browser_tab(hwnd, &hint);
                if com_ok {
                    CoUninitialize();
                }
                return;
            }
        }
        if !hint.is_empty() {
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
                needle: hint.to_lowercase(),
                found: None,
            };
            let _ = EnumWindows(Some(find_cb), LPARAM(&mut ctx as *mut _ as isize));
            if let Some(hwnd) = ctx.found {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(hwnd);
            } else {
                // Only focus the specific browser window that actually owns the matching background tab!
                for hwnd in collect_browser_windows() {
                    if try_select_browser_tab(hwnd, &hint) {
                        if IsIconic(hwnd).as_bool() {
                            let _ = ShowWindow(hwnd, SW_RESTORE);
                        }
                        let _ = SetForegroundWindow(hwnd);
                        break;
                    }
                }
            }
        }
        if com_ok {
            CoUninitialize();
        }
    });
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

        let uia: Option<IUIAutomation> =
            unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok() };
        let tab_cond: Option<IUIAutomationCondition> = uia.as_ref().and_then(|u| unsafe {
            let tab_val = VARIANT::from(UIA_TabItemControlTypeId.0);
            u.CreatePropertyCondition(UIA_ControlTypePropertyId, &tab_val)
                .ok()
        });

        let mut winrt_listener: Option<UserNotificationListener> = None;
        let mut winrt_allowed = false;
        let mut winrt_seeded = false;
        let mut seen_toasts: HashMap<u32, ToastSig> = HashMap::new();
        let mut access_retry_ticks: u32 = 0;

        // Browser tab unread state: (hwnd, brand) -> (last_count, last_clean_title)
        let mut tab_states: HashMap<(isize, &'static str), (u32, String)> = HashMap::new();
        let mut tabs_seeded = false;
        let mut last_uia_scan = Instant::now() - Duration::from_secs(5);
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
                // Scrub any cached notification metadata from RAM immediately when disabled
                if !seen_toasts.is_empty() || !tab_states.is_empty() {
                    seen_toasts.clear();
                    tab_states.clear();
                    winrt_seeded = false;
                    tabs_seeded = false;
                    if let Ok(mut g) = latest_ref.lock() {
                        *g = None;
                    }
                }
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }

            if !winrt_allowed {
                access_retry_ticks = access_retry_ticks.wrapping_add(1);
                if access_retry_ticks.is_multiple_of(20) {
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

                                let title = sanitize_notif_text(
                                    lines.first().map(|s| s.as_str()).unwrap_or(&raw_app),
                                    160,
                                );
                                let body = if lines.len() > 1 {
                                    sanitize_notif_text(&lines[1..].join(" · "), 240)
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

                            seen_toasts.retain(|id, _| live_ids.contains(id));
                            winrt_seeded = true;
                        }
                    }
                }
            }

            // 2. Background & Active Browser Tab Watcher (Threads / Instagram / Facebook / Messenger / Zalo)
            // Runs UIA background tab scan every ~1.6s so you NEVER have to switch to the tab to get alerts!
            let do_uia = !tabs_seeded || last_uia_scan.elapsed() >= Duration::from_millis(1600);
            if do_uia {
                last_uia_scan = Instant::now();
                let active_tabs = scan_all_social_tabs(uia.as_ref(), tab_cond.as_ref(), true);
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
                            let (accent_hex, badge_text, _) =
                                classify_brand(brand, &clean_tab, "");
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
            }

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
