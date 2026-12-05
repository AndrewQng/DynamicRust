use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardItem {
    pub id: String,
    pub content: String,
    pub kind: String, // "url" | "text"
    pub timestamp: u64,
}

pub struct ClipboardState {
    pub items: Arc<Mutex<Vec<ClipboardItem>>>,
}

#[cfg(windows)]
mod win_clip {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
        OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::CF_UNICODETEXT;

    pub fn sequence_number() -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }

    pub fn read_text() -> Option<String> {
        unsafe {
            if OpenClipboard(HWND::default()).is_err() {
                return None;
            }
            let result = (|| {
                let handle = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
                let ptr = GlobalLock(HGLOBAL(handle.0)) as *const u16;
                if ptr.is_null() {
                    return None;
                }
                let mut len = 0usize;
                while *ptr.add(len) != 0 && len < 65536 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let text = String::from_utf16_lossy(slice);
                let _ = GlobalUnlock(HGLOBAL(handle.0));
                Some(text)
            })();
            let _ = CloseClipboard();
            result
        }
    }

    pub fn write_text(text: &str) -> Result<(), String> {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes_len = wide.len() * std::mem::size_of::<u16>();

        unsafe {
            OpenClipboard(HWND::default()).map_err(|e| e.to_string())?;
            let res = (|| {
                EmptyClipboard().map_err(|e| e.to_string())?;
                let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes_len).map_err(|e| e.to_string())?;
                let ptr = GlobalLock(hmem) as *mut u16;
                if ptr.is_null() {
                    return Err("GlobalLock failed".to_string());
                }
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                let _ = GlobalUnlock(hmem);
                SetClipboardData(CF_UNICODETEXT.0 as u32, HANDLE(hmem.0))
                    .map_err(|e| e.to_string())?;
                Ok(())
            })();
            let _ = CloseClipboard();
            res
        }
    }
}

pub fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_clip::write_text(text)
    }
    #[cfg(not(windows))]
    {
        let _ = text;
        Ok(())
    }
}

fn classify_text(s: &str) -> &'static str {
    let t = s.trim();
    if t.starts_with("http://") || t.starts_with("https://") || t.starts_with("www.") {
        "url"
    } else {
        "text"
    }
}

pub fn start_clipboard_monitor(app: AppHandle) -> ClipboardState {
    let items: Arc<Mutex<Vec<ClipboardItem>>> = Arc::new(Mutex::new(Vec::new()));
    let items_clone = items.clone();

    #[cfg(windows)]
    std::thread::spawn(move || {
        let mut last_seq = 0u32;
        loop {
            let seq = win_clip::sequence_number();
            if seq != last_seq {
                last_seq = seq;
                if let Some(raw) = win_clip::read_text() {
                    let trimmed = raw.trim().to_string();
                    if !trimmed.is_empty() {
                        let now = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        let item = ClipboardItem {
                            id: format!("cb-{now}-{seq}"),
                            kind: classify_text(&trimmed).to_string(),
                            content: if trimmed.chars().count() > 600 {
                                trimmed.chars().take(600).collect()
                            } else {
                                trimmed
                            },
                            timestamp: now,
                        };
                        if let Ok(mut guard) = items_clone.lock() {
                            guard.retain(|existing| existing.content != item.content);
                            guard.insert(0, item);
                            guard.truncate(24);
                            let _ = app.emit("clipboard-updated", guard.clone());
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(550));
        }
    });

    #[cfg(not(windows))]
    {
        let _ = app;
    }

    ClipboardState { items }
}
