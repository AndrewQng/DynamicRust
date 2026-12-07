use std::sync::Arc;

pub const CMD_TOGGLE_VISIBLE: u32 = 1001;
pub const CMD_OPEN_STUDIO: u32 = 1002;
pub const CMD_QUIT: u32 = 1004;

/// Registers a StatusNotifierItem (`org.kde.StatusNotifierItem`) over the session D-Bus
/// when a watcher (KDE Plasma, Waybar, GNOME AppIndicator, XFCE, Cinnamon) is present.
pub struct TrayIcon;

impl TrayIcon {
    pub fn new(on_cmd: Arc<dyn Fn(u32) + Send + Sync>) -> Self {
        let _ = std::thread::Builder::new()
            .name("tray-sni".to_string())
            .stack_size(256 * 1024)
            .spawn(move || {
                let _ = run_sni_tray(on_cmd);
            });
        Self
    }
}

struct RustamicSni {
    on_cmd: Arc<dyn Fn(u32) + Send + Sync>,
}

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl RustamicSni {
    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }

    #[zbus(property)]
    fn id(&self) -> &str {
        "rustamic"
    }

    #[zbus(property)]
    fn title(&self) -> &str {
        "Rustamic"
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }

    #[zbus(property)]
    fn icon_name(&self) -> &str {
        "audio-x-generic"
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    fn activate(&self, _x: i32, _y: i32) {
        (self.on_cmd)(CMD_TOGGLE_VISIBLE);
    }

    fn secondary_activate(&self, _x: i32, _y: i32) {
        (self.on_cmd)(CMD_OPEN_STUDIO);
    }

    fn context_menu(&self, _x: i32, _y: i32) {
        (self.on_cmd)(CMD_OPEN_STUDIO);
    }
}

fn run_sni_tray(on_cmd: Arc<dyn Fn(u32) + Send + Sync>) -> Result<(), zbus::Error> {
    let pid = std::process::id();
    let service_name = format!("org.kde.StatusNotifierItem-{pid}-1");
    let conn = zbus::blocking::connection::Builder::session()?
        .name(service_name.as_str())?
        .serve_at("/StatusNotifierItem", RustamicSni { on_cmd })?
        .build()?;

    let _ = conn.call_method(
        Some("org.kde.StatusNotifierWatcher"),
        "/StatusNotifierWatcher",
        Some("org.kde.StatusNotifierWatcher"),
        "RegisterStatusNotifierItem",
        &(service_name.as_str(),),
    );

    // Keep connection alive cleanly at 0% CPU until process exits
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}
