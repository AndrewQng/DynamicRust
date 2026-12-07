use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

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
    pub unread_count: u32,
}

pub struct NotificationController {
    pub latest: Arc<Mutex<Option<NotifBanner>>>,
    pub enabled_flag: Arc<AtomicBool>,
    pub wake_tx: Sender<NotifWake>,
}

#[derive(Clone, Copy, Debug)]
pub enum NotifWake {
    #[allow(dead_code)]
    ToastChanged,
    ConfigChanged,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BrowserTabHint {
    pub hwnd: isize,
    pub tab_index: Option<usize>,
    pub tab_title: String,
    pub video_id: Option<String>,
}

pub fn activate_notification_target(_target_hwnd: isize, app_match_hint: &str) {
    focus_linux_app(app_match_hint);
}

pub fn activate_media_target(
    raw_app_id: &str,
    app_name: &str,
    _title: &str,
    _artist: &str,
    _album: &str,
    _is_playing: bool,
    _tab_hint: Option<BrowserTabHint>,
) {
    // 1. Try native MPRIS2 Raise() over D-Bus first (works on Spotify, VLC, Chrome, Firefox, etc.)
    if raw_app_id.starts_with("org.mpris.MediaPlayer2.") {
        if let Ok(conn) = zbus::blocking::Connection::session() {
            let _ = conn.call_method(
                Some(raw_app_id),
                "/org/mpris/MediaPlayer2",
                Some("org.mpris.MediaPlayer2"),
                "Raise",
                &(),
            );
        }
    }
    focus_linux_app(app_name);
}

fn focus_linux_app(hint: &str) {
    let query = hint.trim();
    if query.is_empty() {
        return;
    }
    // Best-effort compositor-specific focus helpers (Hyprland -> X11 wmctrl -> xdotool)
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        let _ = Command::new("hyprctl")
            .args(["dispatch", "focuswindow", &format!("class:(?i){query}")])
            .status();
        return;
    }
    if Command::new("wmctrl")
        .args(["-x", "-a", query])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return;
    }
    let _ = Command::new("xdotool")
        .args(["search", "--name", query, "windowactivate"])
        .status();
}

pub fn start_notification_service(
    _wake_ui: Arc<dyn Fn() + Send + Sync>,
    initial_enabled: bool,
) -> NotificationController {
    let latest = Arc::new(Mutex::new(None));
    let enabled_flag = Arc::new(AtomicBool::new(initial_enabled));
    let (wake_tx, wake_rx) = mpsc::channel::<NotifWake>();

    // Lightweight listener thread that stays asleep at 0% CPU until woken or stopped.
    let _ = std::thread::Builder::new()
        .name("notif-linux".to_string())
        .stack_size(128 * 1024)
        .spawn(move || {
            while wake_rx.recv().is_ok() {}
        });

    NotificationController {
        latest,
        enabled_flag,
        wake_tx,
    }
}
