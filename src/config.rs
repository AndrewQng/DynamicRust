use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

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
    pub glass_preset: String,       // material: "liquid" | "frosted" | "smoked" | "crystal"
    pub glass_opacity: f32,         // 0.20..0.88
    pub specular_intensity: f32,    // 0.0..1.0
    pub shadow_intensity: f32,      // 0.0..1.0 (0.0 = Off)
    pub accent_color: String,       // hex color
    /// Zodiac sign tinting the glass ("leo", "pisces", …), independent of the material.
    pub zodiac: Option<String>,
    /// Accent the user had before picking a sign; restored when they deselect it.
    pub pre_zodiac_accent: Option<String>,
    pub dock_position: String,      // "taskbar-left" | "top-center" | "top-left" | "top-right" | "custom"
    pub top_offset: i32,            // 0..60
    pub horizontal_offset: i32,     // -300..300
    pub custom_x: i32,              // legacy primary-monitor DIP anchor X (-1 = unset)
    pub custom_y: i32,              // legacy primary-monitor DIP anchor Y (-1 = unset)
    pub custom_screen_x: Option<i32>, // multi-monitor virtual-screen physical anchor X (supports negative coords)
    pub custom_screen_y: Option<i32>, // multi-monitor virtual-screen physical anchor Y (supports negative coords)
    pub monitor_anchor_x: Option<i32>, // virtual-screen physical X identifying the target monitor for presets
    pub monitor_anchor_y: Option<i32>, // virtual-screen physical Y identifying the target monitor for presets
    pub scale: f32,                 // 0.85..1.25
    pub hover_to_open: bool,        // auto-expand on hover
    pub hover_open_delay_ms: u32,   // 0..1000
    pub instant_collapse: bool,     // collapse immediately when cursor leaves border
    pub auto_collapse_ms: u32,      // 0..12000 (used when instant_collapse is false)
    pub clock_24h: bool,
    pub show_clock: bool,
    pub show_battery: bool,
    pub show_sys_stats: bool,
    pub telemetry_cpu_pct: bool,
    pub telemetry_cpu_temp: bool,
    pub telemetry_ram_pct: bool,
    pub telemetry_gpu_pct: bool,
    pub telemetry_gpu_temp: bool,
    pub telemetry_show_prefix: bool,
    pub telemetry_temp_hot_only: bool,
    pub show_control_center: bool,
    /// Expanded pages the user turned off, by id (Music cannot be; Control Center uses `show_control_center`).
    pub hidden_pages: Vec<String>,
    /// Page order chosen on the dot rail, by id; pages not listed follow in the default order.
    pub page_order: Vec<String>,
    pub toolbar_show_bell: bool,
    pub toolbar_show_pin: bool,
    pub toolbar_show_lock: bool,
    pub toolbar_show_cc: bool,
    pub toolbar_show_audio: bool,
    pub toolbar_show_search: bool,
    pub show_media_in_idle: bool,
    pub title_marquee: bool,        // auto-scroll overflowing song titles/artists
    pub show_app_badge: bool,       // show source app name badge (e.g. SPOTIFY) on player
    pub web_browsing_mode: bool,    // auto-ignore short social/feed video sounds (TikTok, Reels, Threads, Shorts)
    pub show_lyrics: bool,          // show live synced lyrics in collapsed pill (hides EQ & right widgets)
    pub lyrics_show_icon: bool,     // show album art circle on left of lyric pill (false = pure centered lyrics)
    pub lyrics_idle_lines: u8,      // 1..=3 lines visible in collapsed lyric pill
    pub lyrics_dynamic_width: bool,   // true = spring-stretch pill width to each sentence; false = fixed per-song width
    pub lyrics_align: String,         // "left" | "center" | "right"
    pub lyrics_transition: String,    // "fade" | "slide" | "wipe" | "karaoke" | "none" (1-line compact mode)
    pub lyrics_transition_speed: f32, // 0.3..2.5 (1.0 = normal ~320ms, <1 slower, >1 snappier)
    pub lyrics_expanded_font_scale: f32, // 0.80..1.80 independent font scale for expanded/hovered lyrics
    pub lyrics_offset_secs: f32,      // -60.0..60.0s wired/default sync offset (+delays lyrics, -advances)
    pub lyrics_bt_offset_secs: f32,   // -60.0..60.0s automatic Bluetooth output sync offset
    pub auto_bt_lyrics_offset: bool,  // switch offset automatically when default output is Bluetooth
    pub song_lyrics_offsets: BTreeMap<String, f32>, // per-track saved fine-tune offset ("yt:<videoId>" or "title|artist")
    pub visualizer_style: String,     // "bars" (WASAPI FFT) | "pulse" (beat orb) | "classic" (lightweight sine)
    pub progress_style: String,       // "wavy" | "slim"
    pub island_shape: String,         // "pill" | "notch" (flush top bezel)
    pub ctrl_click_through: bool,     // hold Ctrl while hovering to pass clicks through Island
    pub show_system_huds: bool,       // CapsLock/NumLock, laptop brightness, USB/Bluetooth device HUDs
    pub lock_position: bool,          // lock Island position in place (prevent accidental drag-move)
    pub keep_expanded: bool,          // keep Dynamic Island pinned in expanded view until toggled off
    pub auto_hide_edge: bool,         // auto-tuck pill into top screen edge when idle, reveal on hover
    pub auto_hide_edge_mode: String,  // "always" (Edge-Tuck) | "tab-strip" (Tab-Strip Dodge)
    pub magnetic_snap: bool,          // magnetically snap pill to top-center/corners/edges while dragging
    pub pinned_files: Vec<String>,    // persisted File Drop Shelf references (never copied/moved)
    pub show_volume_hud: bool,
    pub ambient_glow: bool,
    pub enable_island: bool,
    pub enable_dock: bool,
    pub dock_bottom_offset: i32,    // 4..64
    pub dock_icon_size: u32,        // 32..64
    pub dock_magnification: f32,    // 1.0..1.55
    pub dock_show_running_apps: bool,
    pub dock_show_dynamic_pill: bool,
    pub auto_hide_win_taskbar: bool,
    // Performance, Refresh Rate (60Hz-360Hz+), Memory & Crisp Typography
    pub target_fps: u32,            // 0 = Auto (monitor native Hz), or 30..500
    pub hit_test_hz: u32,           // 0 = Auto (monitor native Hz up to 360), or 30..500
    pub uncap_fps: bool,            // true = pass --disable-frame-rate-limit on launch
    pub animation_speed: f32,       // 0.3..2.0 (1.0 = normal, >1 = snappier)
    pub reduce_motion: bool,        // disable spring animations
    pub memory_mode: String,        // "ultra-low" | "balanced" | "performance"
    pub font_family: String,        // "Segoe UI Variable Text" | "Inter" | custom
    pub font_scale: f32,            // 0.85..1.35
    pub font_weight: u16,           // 400..700
    pub font_sharpness: String,     // "crisp" | "smooth" | "native"
    pub show_fps_overlay: bool,     // live FPS readout in Studio / idle
    pub fullscreen_auto_hide: bool, // auto-hide when a fullscreen game or video is active
    pub ghost_mode: bool,           // exclude Island from screenshots / screen capture
    pub show_privacy_dots: bool,    // show green (camera) / orange (mic) privacy dots
    pub show_notifications: bool,   // show Dynamic Island popups for IG/FB/Messenger/Windows toasts
    pub notif_duration_ms: u32,     // 2000..15000ms auto-dismiss delay for notifications
    pub start_with_windows: bool,   // launch automatically on Windows login
    pub language: String,           // "en" | "vi"
    pub spotify_client_id: String,  // optional Spotify Developer Client ID for OAuth PKCE Like sync
    pub focus_default_mins: u32,   // 1..=180 custom Pomodoro focus duration (minutes)
    pub weather_city: String,      // optional city name for Weather widget (empty = Auto by IP)
    pub weather_fahrenheit: bool,  // display temperatures in °F instead of °C
    pub enabled_tabs: Vec<String>,
    pub quick_apps: Vec<QuickApp>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            glass_preset: "liquid".to_string(),
            glass_opacity: 0.46,
            specular_intensity: 0.86,
            shadow_intensity: 0.45,
            accent_color: "#38bdf8".to_string(),
            zodiac: None,
            pre_zodiac_accent: None,
            dock_position: "top-center".to_string(),
            top_offset: 10,
            horizontal_offset: 0,
            custom_x: -1,
            custom_y: -1,
            custom_screen_x: None,
            custom_screen_y: None,
            monitor_anchor_x: None,
            monitor_anchor_y: None,
            scale: 1.0,
            hover_to_open: true,
            hover_open_delay_ms: 90,
            instant_collapse: true,
            auto_collapse_ms: 120,
            clock_24h: true,
            show_clock: true,
            show_battery: true,
            show_sys_stats: false,
            telemetry_cpu_pct: true,
            telemetry_cpu_temp: false,
            telemetry_ram_pct: true,
            telemetry_gpu_pct: false,
            telemetry_gpu_temp: false,
            telemetry_show_prefix: false,
            telemetry_temp_hot_only: false,
            show_control_center: true,
            hidden_pages: Vec::new(),
            page_order: Vec::new(),
            toolbar_show_bell: true,
            toolbar_show_pin: true,
            toolbar_show_lock: true,
            toolbar_show_cc: true,
            toolbar_show_audio: true,
            toolbar_show_search: true,
            show_media_in_idle: true,
            title_marquee: true,
            show_app_badge: true,
            web_browsing_mode: true,
            show_lyrics: true,
            lyrics_show_icon: false,
            lyrics_idle_lines: 1,
            lyrics_dynamic_width: true,
            lyrics_align: "center".to_string(),
            lyrics_transition: "fade".to_string(),
            lyrics_transition_speed: 1.0,
            lyrics_expanded_font_scale: 1.0,
            lyrics_offset_secs: 0.0,
            lyrics_bt_offset_secs: 0.22,
            auto_bt_lyrics_offset: true,
            song_lyrics_offsets: BTreeMap::new(),
            visualizer_style: "bars".to_string(),
            progress_style: "wavy".to_string(),
            island_shape: "pill".to_string(),
            ctrl_click_through: true,
            show_system_huds: true,
            lock_position: false,
            keep_expanded: false,
            auto_hide_edge: false,
            auto_hide_edge_mode: "always".to_string(),
            magnetic_snap: true,
            pinned_files: Vec::new(),
            show_volume_hud: true,
            ambient_glow: true,
            enable_island: true,
            enable_dock: false,
            dock_bottom_offset: 10,
            dock_icon_size: 46,
            dock_magnification: 1.36,
            dock_show_running_apps: true,
            dock_show_dynamic_pill: true,
            auto_hide_win_taskbar: false,
            target_fps: 0,
            hit_test_hz: 0,
            uncap_fps: false,
            animation_speed: 1.0,
            reduce_motion: false,
            memory_mode: "ultra-low".to_string(),
            font_family: "Segoe UI Variable Text".to_string(),
            font_scale: 1.0,
            font_weight: 500,
            font_sharpness: "crisp".to_string(),
            show_fps_overlay: false,
            fullscreen_auto_hide: true,
            ghost_mode: false,
            show_privacy_dots: true,
            show_notifications: true,
            notif_duration_ms: 5000,
            start_with_windows: false,
            language: "en".to_string(),
            spotify_client_id: String::new(),
            focus_default_mins: 25,
            weather_city: String::new(),
            weather_fahrenheit: false,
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
            ],
        }
    }
}

impl AppConfig {
    pub fn any_telemetry_metric_enabled(&self) -> bool {
        self.telemetry_cpu_pct
            || self.telemetry_cpu_temp
            || self.telemetry_ram_pct
            || self.telemetry_gpu_pct
            || self.telemetry_gpu_temp
    }
}

pub fn config_file_path() -> &'static Path {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(build_config_file_path)
}

fn build_config_file_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."));
        base.join("DynamicRust").join("config.json")
    }
    #[cfg(target_os = "macos")]
    {
        let base = std::env::var("HOME")
            .map(|h| {
                PathBuf::from(h)
                    .join("Library")
                    .join("Application Support")
            })
            .unwrap_or_else(|_| PathBuf::from("."));
        base.join("Rustamic").join("config.json")
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let base = std::env::var("XDG_CONFIG_HOME")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var("HOME")
                    .ok()
                    .map(|h| PathBuf::from(h).join(".config"))
            })
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("rustamic").join("config.json")
    }
}

pub fn load_config() -> AppConfig {
    let path = config_file_path();
    // Guard against oversized/corrupted config files (max 256 KB)
    if let Ok(meta) = fs::metadata(path) {
        if meta.len() <= 262_144 {
            if let Ok(content) = fs::read_to_string(path) {
                if let Ok(mut parsed) = serde_json::from_str::<AppConfig>(&content) {
                    if !parsed.language.eq_ignore_ascii_case("vi")
                        && !parsed.language.eq_ignore_ascii_case("vi-vn")
                    {
                        parsed.language = "en".to_string();
                    }
                    parsed.migrate();
                    return parsed;
                }
            }
        }
    }
    // Unreadable or malformed: keep a copy so the user's settings can still be recovered
    backup_invalid_config(path);
    let default = AppConfig::default();
    let _ = save_config(&default);
    default
}

/// Copies an existing config that could not be loaded to `config.json.bak`.
fn backup_invalid_config(path: &Path) -> Option<PathBuf> {
    if !path.is_file() {
        return None;
    }
    let bak = path.with_extension("json.bak");
    fs::copy(path, &bak).ok().map(|_| bak)
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = config_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    if fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(path);
        fs::rename(&tmp, path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            e.to_string()
        })?;
    }
    Ok(())
}

impl AppConfig {
    /// Up to 1.5 a zodiac sign was stored as the glass preset. Such configs looked like the sign
    /// on Liquid glass, so that is what they become.
    fn migrate(&mut self) {
        if crate::zodiac::theme(&self.glass_preset).is_some() {
            let id = std::mem::replace(&mut self.glass_preset, "liquid".to_string());
            self.zodiac.get_or_insert(id);
        }
    }

    /// The selected sign's theme, if any.
    pub fn sign(&self) -> Option<(usize, &'static crate::zodiac::ZodiacTheme)> {
        self.zodiac.as_deref().and_then(crate::zodiac::theme)
    }

    /// Tints the glass with a sign and takes its accent. The accent in use before the first sign
    /// is remembered. The material is left alone.
    pub fn set_zodiac(&mut self, id: &str) {
        let Some((_, z)) = crate::zodiac::theme(id) else {
            return;
        };
        if self.sign().is_none() {
            self.pre_zodiac_accent = Some(self.accent_color.clone());
        }
        self.accent_color = z.accent.to_string();
        self.zodiac = Some(id.to_string());
    }

    /// Deselects the sign and gives back the remembered accent, unless the user picked a custom
    /// accent while the sign was active (their later choice wins).
    pub fn clear_zodiac(&mut self) {
        let old = self.sign();
        self.zodiac = None;
        let prev = self.pre_zodiac_accent.take();
        if let (Some((_, old)), Some(prev)) = (old, prev) {
            if self.accent_color.eq_ignore_ascii_case(old.accent) {
                self.accent_color = prev;
            }
        }
    }
}

#[cfg(test)]
mod backup_tests {
    use super::backup_invalid_config;

    #[test]
    fn invalid_config_is_copied_before_defaults_replace_it() {
        let dir = std::env::temp_dir().join(format!("rustamic-cfg-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        assert!(backup_invalid_config(&path).is_none());
        std::fs::write(&path, "{ broken").unwrap();
        let bak = backup_invalid_config(&path).expect("backup written");
        assert_eq!(std::fs::read_to_string(bak).unwrap(), "{ broken");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod zodiac_accent_tests {
    use super::AppConfig;

    fn cfg(preset: &str, accent: &str) -> AppConfig {
        AppConfig {
            glass_preset: preset.into(),
            accent_color: accent.into(),
            ..AppConfig::default()
        }
    }

    #[test]
    fn deselect_restores_the_accent_from_before_the_first_sign() {
        let mut c = cfg("smoked", "#38bdf8");
        c.set_zodiac("leo");
        assert_eq!(c.accent_color, "#f5b301");
        c.set_zodiac("aries");
        assert_eq!(c.accent_color, "#ff5a3c");
        c.clear_zodiac();
        assert_eq!(c.accent_color, "#38bdf8");
        assert_eq!(c.glass_preset, "smoked");
        assert!(c.zodiac.is_none() && c.pre_zodiac_accent.is_none());
    }

    #[test]
    fn changing_material_keeps_the_sign() {
        let mut c = cfg("liquid", "#38bdf8");
        c.set_zodiac("leo");
        c.glass_preset = "crystal".into();
        assert_eq!(c.zodiac.as_deref(), Some("leo"));
        assert_eq!(c.accent_color, "#f5b301");
    }

    #[test]
    fn custom_accent_chosen_during_zodiac_is_kept() {
        let mut c = cfg("liquid", "#38bdf8");
        c.set_zodiac("leo");
        c.accent_color = "#22c55e".into();
        c.clear_zodiac();
        assert_eq!(c.accent_color, "#22c55e");
    }

    #[test]
    fn old_zodiac_preset_becomes_liquid_plus_sign() {
        let mut c: AppConfig = serde_json::from_str(
            r##"{"glassPreset":"leo","accentColor":"#f5b301","preZodiacAccent":"#38bdf8","preZodiacPreset":"smoked"}"##,
        )
        .unwrap();
        c.migrate();
        assert_eq!(c.glass_preset, "liquid");
        assert_eq!(c.zodiac.as_deref(), Some("leo"));
        c.clear_zodiac();
        assert_eq!(c.accent_color, "#38bdf8");
    }
}
