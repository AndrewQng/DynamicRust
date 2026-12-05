use crate::i18n::{self, Lang};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, DestroyIcon, DestroyMenu,
    GetCursorPos, LoadIconW, LookupIconIdFromDirectoryEx, SetForegroundWindow, TrackPopupMenu,
    HICON, IDI_APPLICATION, LR_DEFAULTCOLOR, MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_RIGHTBUTTON,
};

pub const CMD_TOGGLE_VISIBLE: u32 = 1001;
pub const CMD_OPEN_STUDIO: u32 = 1002;
pub const CMD_TRIM_RAM: u32 = 1003;
pub const CMD_QUIT: u32 = 1004;

const ICON_BYTES: &[u8] = include_bytes!("../icons/icon.ico");

pub struct TrayIcon {
    hwnd: HWND,
    hicon: HICON,
    owns_icon: bool,
    added: bool,
}

fn load_embedded_icon() -> (HICON, bool) {
    unsafe {
        if ICON_BYTES.len() > 22 {
            // Parse ICO directory entry and pass resource bytes to CreateIconFromResourceEx
            let count = u16::from_le_bytes([ICON_BYTES[4], ICON_BYTES[5]]) as usize;
            let mut best_offset = 0usize;
            let mut best_size = 0usize;
            let mut best_dim = 0u32;
            for i in 0..count {
                let base = 6 + i * 16;
                if base + 16 > ICON_BYTES.len() {
                    break;
                }
                let w = if ICON_BYTES[base] == 0 {
                    256
                } else {
                    ICON_BYTES[base] as u32
                };
                let size = u32::from_le_bytes([
                    ICON_BYTES[base + 8],
                    ICON_BYTES[base + 9],
                    ICON_BYTES[base + 10],
                    ICON_BYTES[base + 11],
                ]) as usize;
                let offset = u32::from_le_bytes([
                    ICON_BYTES[base + 12],
                    ICON_BYTES[base + 13],
                    ICON_BYTES[base + 14],
                    ICON_BYTES[base + 15],
                ]) as usize;
                if offset + size <= ICON_BYTES.len() && (w >= best_dim && w <= 64 || best_size == 0)
                {
                    best_dim = w;
                    best_offset = offset;
                    best_size = size;
                }
            }
            if best_size > 0 {
                if let Ok(h) = CreateIconFromResourceEx(
                    &ICON_BYTES[best_offset..best_offset + best_size],
                    true,
                    0x0003_0000,
                    32,
                    32,
                    LR_DEFAULTCOLOR,
                ) {
                    if !h.is_invalid() {
                        return (h, true);
                    }
                }
            }
            // Fallback using LookupIconIdFromDirectoryEx
            let _ = LookupIconIdFromDirectoryEx(ICON_BYTES.as_ptr(), true, 32, 32, LR_DEFAULTCOLOR);
        }

        let fallback = LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
        (fallback, false)
    }
}

impl TrayIcon {
    pub fn new(hwnd: HWND, callback_msg: u32) -> Self {
        let (hicon, owns_icon) = load_embedded_icon();
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: callback_msg,
            hIcon: hicon,
            ..Default::default()
        };
        let tip = "Rustamic — Native 240Hz Liquid Island";
        for (i, ch) in tip.encode_utf16().take(127).enumerate() {
            nid.szTip[i] = ch;
        }
        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() };
        Self {
            hwnd,
            hicon,
            owns_icon,
            added,
        }
    }

    pub fn show_menu(&self, lang: Lang) {
        let s = i18n::tr(lang);
        let to_w = |txt: &str| -> Vec<u16> {
            txt.encode_utf16().chain(std::iter::once(0)).collect()
        };
        let w_toggle = to_w(s.tray_toggle);
        let w_studio = to_w(s.tray_studio);
        let w_trim = to_w(s.tray_trim);
        let w_quit = to_w(s.tray_quit);
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_VISIBLE as usize, PCWSTR(w_toggle.as_ptr()));
            let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN_STUDIO as usize, PCWSTR(w_studio.as_ptr()));
            let _ = AppendMenuW(menu, MF_STRING, CMD_TRIM_RAM as usize, PCWSTR(w_trim.as_ptr()));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT as usize, PCWSTR(w_quit.as_ptr()));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe {
            if self.added {
                let nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.hwnd,
                    uID: 1,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            if self.owns_icon && !self.hicon.is_invalid() {
                let _ = DestroyIcon(self.hicon);
            }
        }
    }
}
