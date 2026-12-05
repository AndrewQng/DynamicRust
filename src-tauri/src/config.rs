use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickApp {
    pub id: String,
    pub name: String,
    pub target: String,
    pub icon: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub glass_preset: String,       // "liquid" | "frosted" | "smoked" | "crystal"
    pub blur_strength: u32,         // 8..32
    pub glass_opacity: f32,         // 0.12..0.85
    pub specular_intensity: f32,    // 0.0..1.0
    pub refraction_enabled: bool,
    pub live_backdrop: bool,
    pub backdrop_fps: u32,          // 4..20
    pub accent_color: String,       // hex color
    pub dock_position: String,      // "top-center" | "top-left" | "top-right"
    pub top_offset: i32,            // 0..80
    pub horizontal_offset: i32,     // -400..400
    pub scale: f32,                 // 0.85..1.25
    pub auto_collapse_ms: u32,      // 2000..15000 (0 = disabled)
    pub clock_24h: bool,
    pub show_clock: bool,
    pub show_battery: bool,
    pub show_sys_stats: bool,
    pub show_media_in_idle: bool,
    pub show_volume_hud: bool,
    pub ambient_glow: bool,
    pub enabled_tabs: Vec<String>,
    pub quick_apps: Vec<QuickApp>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            glass_preset: "liquid".to_string(),
            blur_strength: 18,
            glass_opacity: 0.34,
            specular_intensity: 0.82,
            refraction_enabled: true,
            live_backdrop: true,
            backdrop_fps: 12,
            accent_color: "#38bdf8".to_string(),
            dock_position: "top-center".to_string(),
            top_offset: 10,
            horizontal_offset: 0,
            scale: 1.0,
            auto_collapse_ms: 4800,
            clock_24h: true,
            show_clock: true,
            show_battery: true,
            show_sys_stats: false,
            show_media_in_idle: true,
            show_volume_hud: true,
            ambient_glow: true,
            enabled_tabs: vec![
                "media".to_string(),
                "timer".to_string(),
                "apps".to_string(),
                "clipboard".to_string(),
            ],
            quick_apps: vec![
                QuickApp {
                    id: "explorer".to_string(),
                    name: "Files".to_string(),
                    target: "explorer.exe".to_string(),
                    icon: "folder".to_string(),
                    color: "#38bdf8".to_string(),
                },
                QuickApp {
                    id: "terminal".to_string(),
                    name: "Terminal".to_string(),
                    target: "wt.exe".to_string(),
                    icon: "terminal".to_string(),
                    color: "#a78bfa".to_string(),
                },
                QuickApp {
                    id: "taskmgr".to_string(),
                    name: "Task Mgr".to_string(),
                    target: "taskmgr.exe".to_string(),
                    icon: "activity".to_string(),
                    color: "#34d399".to_string(),
                },
                QuickApp {
                    id: "calc".to_string(),
                    name: "Calc".to_string(),
                    target: "calc.exe".to_string(),
                    icon: "calculator".to_string(),
                    color: "#fb923c".to_string(),
                },
                QuickApp {
                    id: "settings".to_string(),
                    name: "Win Settings".to_string(),
                    target: "ms-settings:".to_string(),
                    icon: "sliders".to_string(),
                    color: "#60a5fa".to_string(),
                },
            ],
        }
    }
}

pub struct ConfigState(pub Mutex<AppConfig>);

fn config_file_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("DynamicRust").join("config.json")
}

pub fn load_config() -> AppConfig {
    let path = config_file_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<AppConfig>(&content) {
            return parsed;
        }
    }
    let default = AppConfig::default();
    let _ = save_config(&default);
    default
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = config_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}
