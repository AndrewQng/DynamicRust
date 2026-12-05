use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DockWindowItem {
    pub hwnd: isize,
    pub title: String,
    pub app_name: String,
    pub exe_path: String,
    pub icon: Option<String>,
    pub is_active: bool,
    pub is_minimized: bool,
}

pub struct DockState {
    pub windows: Arc<Mutex<Vec<DockWindowItem>>>,
    pub refresh_tx: Sender<()>,
    pub active_flag: Arc<AtomicBool>,
    pub reset_sent_icons: Arc<AtomicBool>,
}

#[cfg(windows)]
mod win_dock {
    use super::DockWindowItem;
    use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
    use std::collections::HashMap;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::sync::{Arc, Mutex};
    use windows::core::{w, PWSTR};
    use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, SIZE, WPARAM};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
    };
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Shell::{
        ExtractIconExW, IShellItemImageFactory, SHAppBarMessage, SHCreateItemFromParsingName,
        ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, EnumWindows, FindWindowW, GetForegroundWindow, GetIconInfo, GetWindow,
        GetWindowLongW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindow, GWL_EXSTYLE, GW_OWNER,
        HICON, ICONINFO, SW_MINIMIZE, SW_RESTORE, SW_SHOW, WM_CLOSE, WM_COMMAND, WS_EX_APPWINDOW,
        WS_EX_TOOLWINDOW,
    };

    fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
        let mut png_bytes = Vec::with_capacity((width * height) as usize);
        {
            let mut encoder = png::Encoder::new(&mut png_bytes, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_compression(png::Compression::Best);
            let mut writer = encoder.write_header().ok()?;
            writer.write_image_data(rgba).ok()?;
        }
        Some(format!("data:image/png;base64,{}", B64.encode(&png_bytes)))
    }

    fn hicon_to_data_url(hicon: HICON) -> Option<String> {
        unsafe {
            let mut info = ICONINFO::default();
            if GetIconInfo(hicon, &mut info).is_err() {
                return None;
            }
            let hbm_color = info.hbmColor;
            let hbm_mask = info.hbmMask;

            let result = (|| -> Option<String> {
                if hbm_color.is_invalid() {
                    return None;
                }
                let mut bmp = BITMAP::default();
                if GetObjectW(
                    hbm_color,
                    std::mem::size_of::<BITMAP>() as i32,
                    Some(&mut bmp as *mut _ as *mut _),
                ) == 0
                {
                    return None;
                }
                let w = bmp.bmWidth.clamp(16, 64);
                let h = bmp.bmHeight.clamp(16, 64);

                let hdc = GetDC(HWND::default());
                if hdc.is_invalid() {
                    return None;
                }

                let mut bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };

                let mut pixels = vec![0u8; (w * h * 4) as usize];
                let lines = GetDIBits(
                    hdc,
                    hbm_color,
                    0,
                    h as u32,
                    Some(pixels.as_mut_ptr() as *mut _),
                    &mut bmi,
                    DIB_RGB_COLORS,
                );

                let any_alpha = pixels.chunks_exact(4).any(|p| p[3] != 0);
                let mut mask_pixels = Vec::new();
                if !any_alpha && !hbm_mask.is_invalid() {
                    mask_pixels.resize((w * h * 4) as usize, 0u8);
                    let _ = GetDIBits(
                        hdc,
                        hbm_mask,
                        0,
                        h as u32,
                        Some(mask_pixels.as_mut_ptr() as *mut _),
                        &mut bmi,
                        DIB_RGB_COLORS,
                    );
                }

                ReleaseDC(HWND::default(), hdc);
                if lines == 0 {
                    return None;
                }

                for (idx, px) in pixels.chunks_exact_mut(4).enumerate() {
                    px.swap(0, 2);
                    if !any_alpha {
                        let mask_val = mask_pixels.get(idx * 4).copied().unwrap_or(0);
                        px[3] = if mask_val == 0 { 255 } else { 0 };
                    }
                }

                encode_rgba_png(w as u32, h as u32, &pixels)
            })();

            if !hbm_color.is_invalid() {
                let _ = DeleteObject(HBITMAP(hbm_color.0));
            }
            if !hbm_mask.is_invalid() {
                let _ = DeleteObject(HBITMAP(hbm_mask.0));
            }
            result
        }
    }

    fn hbitmap_to_data_url(hbm: HBITMAP) -> Option<String> {
        unsafe {
            if hbm.is_invalid() {
                return None;
            }
            let mut bmp = BITMAP::default();
            if GetObjectW(
                hbm,
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bmp as *mut _ as *mut _),
            ) == 0
            {
                return None;
            }
            let w = bmp.bmWidth.clamp(16, 256);
            let h = bmp.bmHeight.clamp(16, 256);

            let hdc = GetDC(HWND::default());
            if hdc.is_invalid() {
                return None;
            }

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut pixels = vec![0u8; (w * h * 4) as usize];
            let lines = GetDIBits(
                hdc,
                hbm,
                0,
                h as u32,
                Some(pixels.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            ReleaseDC(HWND::default(), hdc);
            if lines == 0 {
                return None;
            }

            // Convert premultiplied BGRA -> straight RGBA for razor-sharp edges
            for px in pixels.chunks_exact_mut(4) {
                let b = px[0];
                let g = px[1];
                let r = px[2];
                let a = px[3];
                if a > 0 && a < 255 {
                    let af = a as u16;
                    px[0] = (((r as u16) * 255) / af).min(255) as u8;
                    px[1] = (((g as u16) * 255) / af).min(255) as u8;
                    px[2] = (((b as u16) * 255) / af).min(255) as u8;
                } else {
                    px[0] = r;
                    px[1] = g;
                    px[2] = b;
                }
            }

            encode_rgba_png(w as u32, h as u32, &pixels)
        }
    }

    pub fn extract_icon_once(path: &str, size_px: i32) -> Option<String> {
        if path.is_empty() {
            return None;
        }
        let wide: Vec<u16> = OsStr::new(path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let extracted = unsafe {
            let factory: Result<IShellItemImageFactory, _> =
                SHCreateItemFromParsingName(windows::core::PCWSTR(wide.as_ptr()), None);
            if let Ok(f) = factory {
                if let Ok(hbm) = f.GetImage(
                    SIZE { cx: size_px, cy: size_px },
                    SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
                ) {
                    let data = hbitmap_to_data_url(hbm);
                    let _ = DeleteObject(hbm);
                    data
                } else {
                    None
                }
            } else {
                None
            }
        };

        if extracted.is_some() {
            return extracted;
        }

        unsafe {
            let mut large_icon = HICON::default();
            let count = ExtractIconExW(
                windows::core::PCWSTR(wide.as_ptr()),
                0,
                Some(&mut large_icon),
                None,
                1,
            );
            if count > 0 && !large_icon.is_invalid() {
                let data = hicon_to_data_url(large_icon);
                let _ = DestroyIcon(large_icon);
                data
            } else {
                None
            }
        }
    }

    pub fn extract_icon_cached(
        exe_path: &str,
        cache: &Arc<Mutex<HashMap<String, Option<String>>>>,
    ) -> Option<String> {
        if exe_path.is_empty() {
            return None;
        }
        let key = exe_path.to_lowercase();
        if let Ok(guard) = cache.lock() {
            if let Some(cached) = guard.get(&key) {
                return cached.clone();
            }
        }

        // 64px is razor-sharp for 36-56px dock icons while using 4x less RAM than 128px
        let extracted = extract_icon_once(exe_path, 64);

        if let Ok(mut guard) = cache.lock() {
            // Bounded cache (max 40 entries) prevents unbounded RAM growth over long sessions
            if guard.len() >= 40 {
                if let Some(evict_key) = guard.keys().next().cloned() {
                    guard.remove(&evict_key);
                }
            }
            guard.insert(key, extracted.clone());
        }
        extracted
    }

    pub fn init_com_for_dock_thread() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
    }

    fn get_process_exe(hwnd: HWND) -> String {
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 {
                return String::new();
            }
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return String::new();
            };
            let mut buf = [0u16; 512];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut size,
            );
            let _ = CloseHandle(handle);
            if ok.is_ok() && size > 0 {
                String::from_utf16_lossy(&buf[..size as usize])
            } else {
                String::new()
            }
        }
    }

    fn prettify_exe_name(exe_path: &str, title: &str) -> String {
        let stem = std::path::Path::new(exe_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        let lower = stem.to_lowercase();
        match lower.as_str() {
            "chrome" => "Chrome".to_string(),
            "msedge" => "Edge".to_string(),
            "firefox" => "Firefox".to_string(),
            "brave" => "Brave".to_string(),
            "browser" => "Cốc Cốc".to_string(),
            "code" => "VS Code".to_string(),
            "discord" => "Discord".to_string(),
            "spotify" => "Spotify".to_string(),
            "explorer" => "Files".to_string(),
            "windowsterminal" => "Terminal".to_string(),
            "taskmgr" => "Task Mgr".to_string(),
            "notepad" => "Notepad".to_string(),
            "applicationframehost" => title.split(" - ").last().unwrap_or(title).to_string(),
            "" => title.to_string(),
            _ => {
                let mut chars = stem.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                    None => title.to_string(),
                }
            }
        }
    }

    struct EnumContext<'a> {
        items: Vec<DockWindowItem>,
        foreground: HWND,
        own_pid: u32,
        cache: &'a Arc<Mutex<HashMap<String, Option<String>>>>,
    }

    unsafe extern "system" fn enum_callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut EnumContext);

        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == ctx.own_pid {
            return BOOL(1);
        }

        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
            return BOOL(1);
        }
        let owner = GetWindow(hwnd, GW_OWNER).unwrap_or(HWND::default());
        if !owner.0.is_null() && (ex_style & WS_EX_APPWINDOW.0) == 0 {
            return BOOL(1);
        }

        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut _ as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }

        let title_len = GetWindowTextLengthW(hwnd);
        if title_len <= 0 {
            return BOOL(1);
        }
        let mut title_buf = vec![0u16; (title_len + 1) as usize];
        let copied = GetWindowTextW(hwnd, &mut title_buf);
        if copied <= 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&title_buf[..copied as usize])
            .trim()
            .to_string();
        if title.is_empty()
            || title == "Program Manager"
            || title == "Windows Input Experience"
        {
            return BOOL(1);
        }

        let exe_path = get_process_exe(hwnd);
        let lower_exe = exe_path.to_lowercase();
        if lower_exe.ends_with("textinputhost.exe")
            || lower_exe.ends_with("shellexperiencehost.exe")
            || lower_exe.ends_with("searchhost.exe")
            || lower_exe.ends_with("startmenuexperiencehost.exe")
        {
            return BOOL(1);
        }

        let app_name = prettify_exe_name(&exe_path, &title);
        let icon = extract_icon_cached(&exe_path, ctx.cache);
        let is_active = hwnd == ctx.foreground;
        let is_minimized = IsIconic(hwnd).as_bool();

        ctx.items.push(DockWindowItem {
            hwnd: hwnd.0 as isize,
            title,
            app_name,
            exe_path,
            icon,
            is_active,
            is_minimized,
        });

        BOOL(1)
    }

    /// Enumerates visible taskbar windows while preserving a ROCK-SOLID STABLE ORDER
    /// so clicking an app NEVER shuffles or swaps icon positions!
    pub fn enumerate_windows_stable(
        cache: &Arc<Mutex<HashMap<String, Option<String>>>>,
        stable_order: &mut Vec<isize>,
    ) -> Vec<DockWindowItem> {
        let mut ctx = EnumContext {
            items: Vec::with_capacity(16),
            foreground: unsafe { GetForegroundWindow() },
            own_pid: std::process::id(),
            cache,
        };
        unsafe {
            let _ = EnumWindows(Some(enum_callback), LPARAM(&mut ctx as *mut _ as isize));
        }

        let mut by_hwnd: HashMap<isize, DockWindowItem> = HashMap::new();
        for item in ctx.items {
            by_hwnd.insert(item.hwnd, item);
        }

        // 1. Keep only still-open HWNDs in their exact existing order
        stable_order.retain(|h| by_hwnd.contains_key(h));

        // 2. Append newly opened windows at the end (sorted by hwnd for deterministic initial load)
        let mut new_hwnds: Vec<isize> = by_hwnd
            .keys()
            .copied()
            .filter(|h| !stable_order.contains(h))
            .collect();
        new_hwnds.sort_unstable();
        stable_order.extend(new_hwnds);

        // 3. Emit items strictly in stable_order
        let mut ordered = Vec::with_capacity(stable_order.len().min(14));
        for hwnd in stable_order.iter().take(14) {
            if let Some(item) = by_hwnd.remove(hwnd) {
                ordered.push(item);
            }
        }
        ordered
    }

    pub fn focus_or_toggle_window(hwnd_val: isize) -> Result<(), String> {
        let hwnd = HWND(hwnd_val as *mut _);
        unsafe {
            let fg = GetForegroundWindow();
            let minimized = IsIconic(hwnd).as_bool();
            if hwnd == fg && !minimized {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            } else {
                if minimized {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                } else {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                }
                let _ = SetForegroundWindow(hwnd);
            }
        }
        Ok(())
    }

    pub fn close_window(hwnd_val: isize) -> Result<(), String> {
        let hwnd = HWND(hwnd_val as *mut _);
        unsafe {
            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        Ok(())
    }

    pub fn toggle_show_desktop() -> Result<(), String> {
        unsafe {
            if let Ok(tray) = FindWindowW(w!("Shell_TrayWnd"), None) {
                let _ = PostMessageW(tray, WM_COMMAND, WPARAM(419), LPARAM(0));
            }
        }
        Ok(())
    }

    pub fn set_taskbar_autohide(enable: bool) -> Result<(), String> {
        use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, SW_HIDE};
        unsafe {
            // 1. Toggle Windows AppBar auto-hide state so maximized windows reclaim bottom space
            let mut abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                lParam: LPARAM(if enable { ABS_AUTOHIDE as isize } else { 0 }),
                ..Default::default()
            };
            SHAppBarMessage(ABM_SETSTATE, &mut abd);

            // 2. Completely hide or restore primary Windows Taskbar (Shell_TrayWnd)
            let cmd = if enable { SW_HIDE } else { SW_SHOW };
            if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), None) {
                if !primary.0.is_null() {
                    let _ = ShowWindow(primary, cmd);
                }
            }

            // 3. Also hide or restore any secondary monitor taskbars (Shell_SecondaryTrayWnd)
            let mut prev = HWND::default();
            for _ in 0..8 {
                match FindWindowExW(HWND::default(), prev, w!("Shell_SecondaryTrayWnd"), None) {
                    Ok(sec) if !sec.0.is_null() => {
                        let _ = ShowWindow(sec, cmd);
                        prev = sec;
                    }
                    _ => break,
                }
            }
        }
        Ok(())
    }

    /// Fires Windows shell actions asynchronously on a non-blocking thread with proper
    /// scan codes & extended flags so taskbar clicks feel instant and synchronized.
    pub fn trigger_shell_action(action: String) {
        std::thread::spawn(move || {
            use windows::Win32::UI::Input::KeyboardAndMouse::{
                MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
                KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC,
                VIRTUAL_KEY, VK_A, VK_B, VK_LWIN, VK_N, VK_RETURN, VK_S, VK_SPACE, VK_TAB,
            };

            fn make_key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
                let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) as u16 };
                let mut flags = KEYBD_EVENT_FLAGS(0);
                if vk == VK_LWIN {
                    flags |= KEYEVENTF_EXTENDEDKEY;
                }
                if up {
                    flags |= KEYEVENTF_KEYUP;
                }
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: vk,
                            wScan: scan,
                            dwFlags: flags,
                            ..Default::default()
                        },
                    },
                }
            }

            fn send_combo(keys: &[VIRTUAL_KEY]) {
                let mut inputs = Vec::with_capacity(keys.len() * 2);
                for &k in keys {
                    inputs.push(make_key(k, false));
                }
                for &k in keys.iter().rev() {
                    inputs.push(make_key(k, true));
                }
                unsafe {
                    SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
                }
            }

            // Tiny settle so mouse-up finishes cleanly before Windows opens the flyout
            std::thread::sleep(std::time::Duration::from_millis(18));

            match action.as_str() {
                "start" => send_combo(&[VK_LWIN]),
                "search" => send_combo(&[VK_LWIN, VK_S]),
                "taskview" => send_combo(&[VK_LWIN, VK_TAB]),
                "quick_settings" => send_combo(&[VK_LWIN, VK_A]),
                "notifications" => send_combo(&[VK_LWIN, VK_N]),
                "switch_lang" => send_combo(&[VK_LWIN, VK_SPACE]),
                "tray_overflow" => {
                    send_combo(&[VK_LWIN, VK_B]);
                    std::thread::sleep(std::time::Duration::from_millis(75));
                    send_combo(&[VK_RETURN]);
                }
                _ => {}
            }
        });
    }
}

pub fn focus_window(hwnd: isize) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_dock::focus_or_toggle_window(hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        Ok(())
    }
}

pub fn close_window(hwnd: isize) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_dock::close_window(hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        Ok(())
    }
}

pub fn toggle_show_desktop() -> Result<(), String> {
    #[cfg(windows)]
    {
        win_dock::toggle_show_desktop()
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

pub fn set_taskbar_autohide(enable: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_dock::set_taskbar_autohide(enable)
    }
    #[cfg(not(windows))]
    {
        let _ = enable;
        Ok(())
    }
}

pub fn extract_file_icon(path: &str, size_px: i32) -> Option<String> {
    #[cfg(windows)]
    {
        win_dock::init_com_for_dock_thread();
        win_dock::extract_icon_once(path, size_px)
    }
    #[cfg(not(windows))]
    {
        let _ = (path, size_px);
        None
    }
}

pub fn trigger_shell_action(action: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_dock::trigger_shell_action(action.to_string());
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = action;
        Ok(())
    }
}

pub fn start_dock_monitor(app: AppHandle, initially_active: bool) -> DockState {
    let windows: Arc<Mutex<Vec<DockWindowItem>>> = Arc::new(Mutex::new(Vec::new()));
    let icon_cache: Arc<Mutex<HashMap<String, Option<String>>>> =
        Arc::new(Mutex::new(HashMap::new()));
    let (refresh_tx, refresh_rx) = std::sync::mpsc::channel::<()>();
    let active_flag = Arc::new(AtomicBool::new(initially_active));
    let reset_sent_icons = Arc::new(AtomicBool::new(true));

    let win_ref = windows.clone();
    let cache_ref = icon_cache.clone();
    let active_ref = active_flag.clone();
    let reset_ref = reset_sent_icons.clone();

    #[cfg(windows)]
    std::thread::spawn(move || {
        win_dock::init_com_for_dock_thread();
        let mut last: Vec<DockWindowItem> = Vec::new();
        let mut stable_order: Vec<isize> = Vec::new();
        let mut sent_icon_keys: HashSet<String> = HashSet::new();

        loop {
            if !active_ref.load(Ordering::Relaxed) {
                // Dock disabled: free cached windows & icon PNGs completely!
                if !last.is_empty() || !sent_icon_keys.is_empty() {
                    last.clear();
                    last.shrink_to_fit();
                    stable_order.clear();
                    stable_order.shrink_to_fit();
                    sent_icon_keys.clear();
                    sent_icon_keys.shrink_to_fit();
                    if let Ok(mut guard) = win_ref.lock() {
                        guard.clear();
                        guard.shrink_to_fit();
                    }
                    if let Ok(mut guard) = cache_ref.lock() {
                        guard.clear();
                        guard.shrink_to_fit();
                    }
                }
                let _ = refresh_rx.recv_timeout(Duration::from_secs(5));
                while refresh_rx.try_recv().is_ok() {}
                continue;
            }

            if reset_ref.swap(false, Ordering::Relaxed) {
                sent_icon_keys.clear();
            }

            let current = win_dock::enumerate_windows_stable(&cache_ref, &mut stable_order);
            if current != last {
                last = current.clone();
                if let Ok(mut guard) = win_ref.lock() {
                    *guard = current.clone();
                }

                // Delta icon IPC: send base64 icon ONLY once per exe_path; frontend caches it in a Map
                let mut emit_items = current;
                for item in &mut emit_items {
                    if !item.exe_path.is_empty() && item.icon.is_some() {
                        let key = item.exe_path.to_lowercase();
                        if !sent_icon_keys.insert(key) {
                            item.icon = None;
                        }
                    }
                }
                let _ = app.emit("dock-windows-updated", emit_items);
            }
            // Wait up to 550ms OR wake immediately when user clicks a dock icon!
            let _ = refresh_rx.recv_timeout(Duration::from_millis(550));
            while refresh_rx.try_recv().is_ok() {}
        }
    });

    #[cfg(not(windows))]
    {
        let _ = (app, refresh_rx, win_ref, cache_ref, active_ref, reset_ref);
    }

    DockState {
        windows,
        refresh_tx,
        active_flag,
        reset_sent_icons,
    }
}
