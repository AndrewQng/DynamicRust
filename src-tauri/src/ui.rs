use crate::audio::VolumeState;
use crate::config::AppConfig;
use crate::i18n::{self, Lang};
use crate::media::{MediaCommand, MediaInfo};
use crate::perf::HardwareProfile;
use crate::renderer::{DecodedArt, NativeRenderer, Rgba, TextAlign};
use crate::system::SystemStats;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const CANVAS_W: f32 = 640.0;
pub const CANVAS_H: f32 = 460.0;

#[derive(Clone, Copy, Debug)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StudioTab {
    Engine,
    Glass,
    Island,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FieldId {
    TargetFps,
    HitTestHz,
    AnimSpeed,
    FontScale,
    FontWeight,
    GlassOpacity,
    Specular,
    Shadow,
    HoverDelay,
    AutoCollapse,
    IslandScale,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SliderId {
    Seek,
    Volume,
    AnimSpeed,
    FontScale,
    FontWeight,
    GlassOpacity,
    Specular,
    Shadow,
    HoverDelay,
    AutoCollapse,
    IslandScale,
}

#[derive(Clone, Debug)]
pub enum WidgetAction {
    MediaPrev,
    MediaToggle,
    MediaNext,
    MediaSwitch,
    ToggleMute,
    OpenStudio,
    CloseStudio,
    CollapseAll,
    SelectTab(StudioTab),
    TrimRam,
    ResetConfig,
    SetTargetFpsAuto,
    SetHitTestAuto,
    SetMemoryMode(&'static str),
    ToggleUncap,
    ToggleReduceMotion,
    ToggleShowFps,
    SetFontSharpness(&'static str),
    SetFontFamily(&'static str),
    SetGlassPreset(&'static str),
    ToggleAmbientGlow,
    SetAccent(&'static str),
    SetDockPosition(&'static str),
    ToggleHoverOpen,
    ToggleInstantCollapse,
    ToggleClock,
    ToggleClock24h,
    ToggleSysStats,
    SetLanguage(&'static str),
    FocusField(FieldId),
    DragSlider {
        id: SliderId,
        min: f32,
        max: f32,
    },
}

struct HitItem {
    rect: RectF,
    action: WidgetAction,
}

pub enum UiEffect {
    SaveConfig,
    RepositionWindow,
    SetFocusable(bool),
    MediaCmd(MediaCommand),
    SetVolume(u32),
    AdjustVolume(i32),
    ToggleMute,
    TrimRam,
    ResetConfig,
}

pub struct UiState {
    pub config: AppConfig,
    pub hardware: HardwareProfile,
    pub media: MediaInfo,
    pub volume: VolumeState,
    pub stats: SystemStats,

    pub expanded: bool,
    pub settings_open: bool,
    pub studio_tab: StudioTab,
    pub hovered: bool,
    pub hover_open_at: Option<Instant>,
    pub collapse_at: Option<Instant>,
    pub volume_hud_until: Option<Instant>,
    pub idle_trim_at: Option<Instant>,

    // Animated spring values (logical px)
    pub cur_w: f32,
    pub cur_h: f32,
    pub cur_r: f32,
    pub cur_x: f32,
    pub expand_up: bool,
    pub anchor_align: u8, // 0 = left, 1 = center, 2 = right
    pub eq_phase: f32,
    pub idle_measured_w: f32,
    idle_width_sig: u64,

    // Playback position smooth ticker
    pub display_pos_secs: f64,
    pub last_pos_tick: Instant,
    pub seek_hold_until: Option<Instant>,

    // Interaction state
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub active_slider: Option<(SliderId, RectF, f32, f32)>,
    pub focused_field: Option<FieldId>,
    pub edit_buffer: String,
    pub scroll_y: f32,
    pub max_scroll: f32,

    // Live FPS measurement
    pub live_fps: u32,
    fps_frames: u32,
    fps_last_sample: Instant,

    // Decoded GPU album artwork cache
    pub art_id: u64,
    pub art: Option<DecodedArt>,

    // Per-frame interactive hit widgets
    widgets: Vec<HitItem>,
    pub capsule_rect: RectF,
    pub dirty: bool,
}

const ACCENT_PALETTE: [&str; 8] = [
    "#38bdf8", "#60a5fa", "#a78bfa", "#f472b6", "#34d399", "#fb923c", "#facc15", "#ffffff",
];

impl UiState {
    pub fn new(config: AppConfig, hardware: HardwareProfile) -> Self {
        let mut s = Self {
            config,
            hardware,
            media: MediaInfo::default(),
            volume: VolumeState::default(),
            stats: SystemStats::default(),
            expanded: false,
            settings_open: false,
            studio_tab: StudioTab::Engine,
            hovered: false,
            hover_open_at: None,
            collapse_at: None,
            volume_hud_until: None,
            idle_trim_at: None,
            cur_w: 170.0,
            cur_h: 38.0,
            cur_r: 19.0,
            cur_x: (CANVAS_W - 170.0) * 0.5,
            expand_up: false,
            anchor_align: 1,
            eq_phase: 0.0,
            idle_measured_w: 170.0,
            idle_width_sig: 0,
            display_pos_secs: 0.0,
            last_pos_tick: Instant::now(),
            seek_hold_until: None,
            mouse_x: -100.0,
            mouse_y: -100.0,
            active_slider: None,
            focused_field: None,
            edit_buffer: String::new(),
            scroll_y: 0.0,
            max_scroll: 0.0,
            live_fps: 0,
            fps_frames: 0,
            fps_last_sample: Instant::now(),
            art_id: 0,
            art: None,
            widgets: Vec::with_capacity(64),
            capsule_rect: RectF {
                x: (CANVAS_W - 170.0) * 0.5,
                y: 12.0,
                w: 170.0,
                h: 38.0,
            },
            dirty: true,
        };
        s.cur_x = s.target_x(s.cur_w);
        s.capsule_rect.x = s.cur_x;
        s.capsule_rect.y = s.capsule_y(s.cur_h);
        s
    }

    pub fn capsule_y(&self, h: f32) -> f32 {
        if self.expand_up {
            (CANVAS_H - 14.0 - h).max(12.0)
        } else {
            12.0
        }
    }

    pub fn set_anchor(&mut self, expand_up: bool, anchor_align: u8) {
        self.expand_up = expand_up;
        self.anchor_align = anchor_align;
        self.cur_x = self.target_x(self.cur_w);
        self.capsule_rect = RectF {
            x: self.cur_x,
            y: self.capsule_y(self.cur_h),
            w: self.cur_w,
            h: self.cur_h,
        };
        self.dirty = true;
    }

    pub fn on_pill_click(&mut self) {
        if !self.expanded {
            self.volume_hud_until = None;
            self.expanded = true;
            self.dirty = true;
        }
    }

    pub fn show_vol_hud(&self) -> bool {
        !self.expanded
            && self
                .volume_hud_until
                .map(|t| Instant::now() < t)
                .unwrap_or(false)
    }

    pub fn show_now_playing(&self) -> bool {
        self.expanded && !self.settings_open
    }

    pub fn show_studio(&self) -> bool {
        self.expanded && self.settings_open
    }

    pub fn target_size(&self) -> (f32, f32, f32) {
        let scale = self.config.scale.clamp(0.85, 1.25);
        if self.show_studio() {
            // Keep Studio at crisp 1.0x so controls never shrink or clip
            (536.0, 412.0, 26.0)
        } else if self.show_now_playing() {
            (
                (448.0 * scale).min(CANVAS_W - 16.0),
                (192.0 * scale).min(CANVAS_H - 16.0),
                28.0 * scale,
            )
        } else if self.show_vol_hud() {
            (
                (288.0 * scale).min(CANVAS_W - 16.0),
                (46.0 * scale).min(CANVAS_H - 16.0),
                23.0 * scale,
            )
        } else {
            // idle_measured_w already includes exact `scale`!
            (
                self.idle_measured_w.clamp(92.0, 420.0),
                (38.0 * scale).round(),
                19.0 * scale,
            )
        }
    }

    pub fn target_x(&self, w: f32) -> f32 {
        match self.anchor_align {
            0 => 12.0,
            2 => (CANVAS_W - w - 12.0).max(10.0),
            _ => (CANVAS_W - w) * 0.5,
        }
    }

    pub fn is_spring_moving(&self) -> bool {
        let (tw, th, tr) = self.target_size();
        let tx = self.target_x(tw);
        (self.cur_w - tw).abs() > 0.2
            || (self.cur_h - th).abs() > 0.2
            || (self.cur_r - tr).abs() > 0.15
            || (self.cur_x - tx).abs() > 0.2
    }

    pub fn is_animating(&self) -> bool {
        let eq_active = self.media.has_session
            && self.media.is_playing
            && (self.show_now_playing() || (!self.expanded && self.config.show_media_in_idle));

        let pending_timers = self.hover_open_at.is_some()
            || self.collapse_at.is_some()
            || self.volume_hud_until.is_some();

        // Only spin continuously for FPS meter when explicitly enabled (Studio idle = 0.0% CPU!)
        let fps_live = self.config.show_fps_overlay;

        self.is_spring_moving()
            || eq_active
            || pending_timers
            || fps_live
            || self.focused_field.is_some()
    }

    /// Returns desired frame interval in microseconds:
    /// - Full monitor Hz (e.g. 240Hz = 4166us) ONLY during spring morphs, slider drags, or FPS overlay
    /// - 24Hz/45Hz when ONLY tiny EQ bars are moving, 4Hz for blinking caret (ultra-low CPU!)
    pub fn desired_frame_us(&self, effective_hz: u32) -> u64 {
        let full_us = (1_000_000 / effective_hz.clamp(30, 500) as u64).max(1800);
        if self.is_spring_moving()
            || self.active_slider.is_some()
            || self.config.show_fps_overlay
        {
            full_us
        } else if self.media.has_session && self.media.is_playing {
            if self.expanded {
                22_222 // 45Hz smooth EQ when expanded
            } else {
                41_666 // 24Hz ultra-low-CPU EQ when collapsed pill
            }
        } else if self.hover_open_at.is_some()
            || self.collapse_at.is_some()
            || self.volume_hud_until.is_some()
        {
            16_000
        } else {
            // Caret blink only
            250_000
        }
    }

    /// Advances frame-rate-independent damped springs & timers. Returns any side effects.
    pub fn tick(&mut self, dt: f32) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        let now = Instant::now();

        // Count live FPS when actively rendering frames
        self.fps_frames += 1;
        let fps_elapsed = now.duration_since(self.fps_last_sample).as_secs_f32();
        if fps_elapsed >= 0.45 {
            self.live_fps = ((self.fps_frames as f32) / fps_elapsed).round() as u32;
            self.fps_frames = 0;
            self.fps_last_sample = now;
        }

        // Hover-to-open timer
        if let Some(open_at) = self.hover_open_at {
            if now >= open_at {
                self.hover_open_at = None;
                if self.hovered && !self.expanded {
                    self.volume_hud_until = None;
                    self.expanded = true;
                    self.dirty = true;
                }
            }
        }

        // Delayed collapse timer (when instantCollapse is OFF)
        if let Some(col_at) = self.collapse_at {
            if now >= col_at {
                self.collapse_at = None;
                if !self.hovered && !self.settings_open && self.active_slider.is_none() {
                    self.expanded = false;
                    self.idle_trim_at = Some(now + std::time::Duration::from_millis(1200));
                    self.dirty = true;
                }
            }
        }

        // Volume HUD auto-dismiss
        if let Some(until) = self.volume_hud_until {
            if now >= until {
                self.volume_hud_until = None;
                self.dirty = true;
            }
        }

        // Idle RAM & GPU working-set trim (runs in both ultra-low and balanced modes!)
        if let Some(trim_at) = self.idle_trim_at {
            if now >= trim_at {
                self.idle_trim_at = None;
                if !self.expanded && self.config.memory_mode != "performance" {
                    effects.push(UiEffect::TrimRam);
                }
            }
        }

        // Smooth playback timeline ticker while expanded
        if self.media.is_playing
            && self.active_slider.map(|s| s.0) != Some(SliderId::Seek)
            && self.seek_hold_until.map(|t| now > t).unwrap_or(true)
        {
            let elapsed = now.duration_since(self.last_pos_tick).as_secs_f64();
            if elapsed >= 0.25 {
                self.last_pos_tick = now;
                if self.media.duration_secs > 0.0 {
                    self.display_pos_secs =
                        (self.display_pos_secs + elapsed).min(self.media.duration_secs);
                } else {
                    self.display_pos_secs += elapsed;
                }
            }
        } else {
            self.last_pos_tick = now;
        }

        // Equalizer phase
        if self.media.has_session && self.media.is_playing {
            self.eq_phase = (self.eq_phase + dt * 6.5) % (std::f32::consts::TAU * 100.0);
        }

        // Critically-damped exponential spring interpolation (identically silky at 60Hz..360Hz!)
        let (tw, th, tr) = self.target_size();
        let tx = self.target_x(tw);
        if self.config.reduce_motion {
            self.cur_w = tw;
            self.cur_h = th;
            self.cur_r = tr;
            self.cur_x = tx;
        } else {
            let speed = 18.0 * self.config.animation_speed.clamp(0.3, 2.0);
            let alpha = 1.0 - (-speed * dt.clamp(0.001, 0.05)).exp();
            self.cur_w += (tw - self.cur_w) * alpha;
            self.cur_h += (th - self.cur_h) * alpha;
            self.cur_r += (tr - self.cur_r) * alpha;
            self.cur_x += (tx - self.cur_x) * alpha;
            if (self.cur_w - tw).abs() < 0.18 {
                self.cur_w = tw;
            }
            if (self.cur_h - th).abs() < 0.18 {
                self.cur_h = th;
            }
            if (self.cur_r - tr).abs() < 0.12 {
                self.cur_r = tr;
            }
            if (self.cur_x - tx).abs() < 0.18 {
                self.cur_x = tx;
            }
        }

        self.capsule_rect = RectF {
            x: self.cur_x,
            y: self.capsule_y(self.cur_h),
            w: self.cur_w,
            h: self.cur_h,
        };
        effects
    }

    pub fn on_hover_enter(&mut self) {
        self.hovered = true;
        self.collapse_at = None;
        self.idle_trim_at = None;
        if !self.expanded && self.config.hover_to_open {
            let delay_ms = self.config.hover_open_delay_ms as u64;
            if delay_ms == 0 {
                self.volume_hud_until = None;
                self.expanded = true;
            } else {
                self.hover_open_at =
                    Some(Instant::now() + std::time::Duration::from_millis(delay_ms));
            }
        }
        self.dirty = true;
    }

    pub fn on_hover_leave(&mut self) {
        self.hovered = false;
        self.hover_open_at = None;

        // While Settings Studio is open, NEVER auto-collapse on cursor leave!
        if self.settings_open || self.active_slider.is_some() {
            return;
        }

        if self.expanded {
            if self.config.instant_collapse {
                // Instant 0ms collapse the exact moment cursor exits Dynamic Island border!
                self.expanded = false;
                self.idle_trim_at = Some(Instant::now() + std::time::Duration::from_millis(1200));
            } else if self.config.auto_collapse_ms > 0 {
                self.collapse_at = Some(
                    Instant::now()
                        + std::time::Duration::from_millis(self.config.auto_collapse_ms as u64),
                );
            }
            self.dirty = true;
        }
    }

    pub fn on_volume_external(&mut self, vol: VolumeState) {
        self.volume = vol;
        if self.config.show_volume_hud && !self.expanded {
            self.volume_hud_until = Some(Instant::now() + std::time::Duration::from_millis(1600));
        }
        self.dirty = true;
    }

    pub fn on_media_update(&mut self, media: MediaInfo) {
        let seek_locked = self
            .seek_hold_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);
        if self.active_slider.map(|s| s.0) != Some(SliderId::Seek) && !seek_locked {
            self.display_pos_secs = media.position_secs;
            self.last_pos_tick = Instant::now();
        }
        self.media = media;
        self.dirty = true;
    }

    pub fn on_mouse_move(&mut self, x: f32, y: f32) -> Vec<UiEffect> {
        self.mouse_x = x;
        self.mouse_y = y;
        let mut effects = Vec::new();
        if let Some((sid, rect, min, max)) = self.active_slider {
            self.apply_slider_pos(sid, rect, min, max, x, &mut effects, false);
            self.dirty = true;
        }
        effects
    }

    /// Returns `(effects, can_start_drag)`.
    pub fn on_mouse_down(&mut self, x: f32, y: f32) -> (Vec<UiEffect>, bool) {
        self.mouse_x = x;
        self.mouse_y = y;
        let mut effects = Vec::new();

        // Commit any open text field if clicking outside it
        let clicked_widget = self
            .widgets
            .iter()
            .rev()
            .find(|w| w.rect.contains(x, y))
            .map(|w| (w.rect, w.action.clone()));

        if let Some(prev_field) = self.focused_field {
            let same_field = matches!(
                clicked_widget,
                Some((_, WidgetAction::FocusField(f))) if f == prev_field
            );
            if !same_field {
                self.commit_focused_field(&mut effects);
                effects.push(UiEffect::SetFocusable(false));
            }
        }

        if let Some((rect, action)) = clicked_widget {
            match action {
                WidgetAction::MediaPrev => effects.push(UiEffect::MediaCmd(MediaCommand::Previous)),
                WidgetAction::MediaToggle => {
                    effects.push(UiEffect::MediaCmd(MediaCommand::TogglePlay))
                }
                WidgetAction::MediaNext => effects.push(UiEffect::MediaCmd(MediaCommand::Next)),
                WidgetAction::MediaSwitch => {
                    effects.push(UiEffect::MediaCmd(MediaCommand::SwitchSession(1)))
                }
                WidgetAction::ToggleMute => effects.push(UiEffect::ToggleMute),
                WidgetAction::OpenStudio => {
                    self.expanded = true;
                    self.settings_open = true;
                    self.scroll_y = 0.0;
                }
                WidgetAction::CloseStudio => {
                    self.settings_open = false;
                    self.focused_field = None;
                    effects.push(UiEffect::SetFocusable(false));
                }
                WidgetAction::CollapseAll => {
                    self.settings_open = false;
                    self.expanded = false;
                    self.focused_field = None;
                    self.idle_trim_at = Some(Instant::now() + std::time::Duration::from_millis(1200));
                    effects.push(UiEffect::SetFocusable(false));
                }
                WidgetAction::SelectTab(tab) => {
                    self.studio_tab = tab;
                    self.scroll_y = 0.0;
                }
                WidgetAction::TrimRam => effects.push(UiEffect::TrimRam),
                WidgetAction::ResetConfig => effects.push(UiEffect::ResetConfig),
                WidgetAction::SetTargetFpsAuto => {
                    self.config.target_fps = 0;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetHitTestAuto => {
                    self.config.hit_test_hz = 0;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetMemoryMode(m) => {
                    self.config.memory_mode = m.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleUncap => {
                    self.config.uncap_fps = !self.config.uncap_fps;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleReduceMotion => {
                    self.config.reduce_motion = !self.config.reduce_motion;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleShowFps => {
                    self.config.show_fps_overlay = !self.config.show_fps_overlay;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetFontSharpness(m) => {
                    self.config.font_sharpness = m.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetFontFamily(f) => {
                    self.config.font_family = f.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetGlassPreset(p) => {
                    self.config.glass_preset = p.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleAmbientGlow => {
                    self.config.ambient_glow = !self.config.ambient_glow;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetAccent(hex) => {
                    self.config.accent_color = hex.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetDockPosition(pos) => {
                    self.config.dock_position = pos.to_string();
                    effects.push(UiEffect::SaveConfig);
                    effects.push(UiEffect::RepositionWindow);
                }
                WidgetAction::ToggleHoverOpen => {
                    self.config.hover_to_open = !self.config.hover_to_open;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleInstantCollapse => {
                    self.config.instant_collapse = !self.config.instant_collapse;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleClock => {
                    self.config.show_clock = !self.config.show_clock;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleClock24h => {
                    self.config.clock_24h = !self.config.clock_24h;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleSysStats => {
                    self.config.show_sys_stats = !self.config.show_sys_stats;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetLanguage(code) => {
                    self.config.language = code.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::FocusField(field) => {
                    self.focused_field = Some(field);
                    self.edit_buffer = self.read_field_text(field);
                    effects.push(UiEffect::SetFocusable(true));
                }
                WidgetAction::DragSlider { id, min, max } => {
                    self.active_slider = Some((id, rect, min, max));
                    self.apply_slider_pos(id, rect, min, max, x, &mut effects, false);
                }
            }
            self.dirty = true;
            return (effects, false);
        }

        // Clicking empty surface inside capsule arms free drag-anywhere
        // (short click without drag expands collapsed pill via on_pill_click on mouse-up!)
        let in_capsule = self.capsule_rect.contains(x, y);
        let drag_ok = in_capsule
            && (!self.expanded
                || self.show_now_playing()
                || (self.show_studio() && y <= self.capsule_rect.y + 48.0));
        (effects, drag_ok)
    }

    pub fn on_mouse_up(&mut self, x: f32) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        if let Some((sid, rect, min, max)) = self.active_slider.take() {
            self.apply_slider_pos(sid, rect, min, max, x, &mut effects, true);
            if matches!(
                sid,
                SliderId::AnimSpeed
                    | SliderId::FontScale
                    | SliderId::FontWeight
                    | SliderId::GlassOpacity
                    | SliderId::Specular
                    | SliderId::Shadow
                    | SliderId::HoverDelay
                    | SliderId::AutoCollapse
                    | SliderId::IslandScale
            ) {
                effects.push(UiEffect::SaveConfig);
            }
            if !self.hovered && !self.settings_open && self.config.instant_collapse {
                self.expanded = false;
            }
            self.dirty = true;
        }
        effects
    }

    pub fn on_wheel(&mut self, delta: i32) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        if self.show_studio() {
            self.scroll_y = (self.scroll_y - (delta as f32) * 0.35).clamp(0.0, self.max_scroll);
            self.dirty = true;
        } else {
            let step = if delta > 0 { 4 } else { -4 };
            effects.push(UiEffect::AdjustVolume(step));
        }
        effects
    }

    pub fn on_char(&mut self, ch: char) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        let Some(field) = self.focused_field else {
            return effects;
        };
        if ch == '\r' || ch == '\n' {
            self.commit_focused_field(&mut effects);
            effects.push(UiEffect::SetFocusable(false));
            self.dirty = true;
            return effects;
        }
        if ch == '\x1b' {
            self.focused_field = None;
            effects.push(UiEffect::SetFocusable(false));
            self.dirty = true;
            return effects;
        }
        if ch == '\x08' {
            self.edit_buffer.pop();
            self.dirty = true;
            return effects;
        }
        if ch.is_control() {
            return effects;
        }
        let allowed = match field {
            FieldId::AnimSpeed => {
                (ch.is_ascii_digit() || ch == '.') && self.edit_buffer.len() < 6
            }
            _ => ch.is_ascii_digit() && self.edit_buffer.len() < 5,
        };
        if allowed {
            self.edit_buffer.push(ch);
            self.dirty = true;
        }
        effects
    }

    fn apply_slider_pos(
        &mut self,
        id: SliderId,
        rect: RectF,
        min: f32,
        max: f32,
        mouse_x: f32,
        effects: &mut Vec<UiEffect>,
        is_release: bool,
    ) {
        let ratio = ((mouse_x - rect.x) / rect.w.max(1.0)).clamp(0.0, 1.0);
        let val = min + ratio * (max - min);
        match id {
            SliderId::Seek => {
                if self.media.duration_secs > 0.0 {
                    let target = (ratio as f64 * self.media.duration_secs).round();
                    self.display_pos_secs = target;
                    if is_release {
                        self.seek_hold_until =
                            Some(Instant::now() + std::time::Duration::from_millis(1200));
                        effects.push(UiEffect::MediaCmd(MediaCommand::Seek(target)));
                    }
                }
            }
            SliderId::Volume => {
                let lvl = val.round().clamp(0.0, 100.0) as u32;
                self.volume = VolumeState {
                    level: lvl,
                    muted: lvl == 0,
                };
                effects.push(UiEffect::SetVolume(lvl));
                if !self.expanded {
                    self.volume_hud_until =
                        Some(Instant::now() + std::time::Duration::from_millis(1600));
                }
            }
            SliderId::AnimSpeed => {
                self.config.animation_speed = ((val * 20.0).round() / 20.0).clamp(0.3, 2.0);
            }
            SliderId::FontScale => {
                self.config.font_scale = (val.round() / 100.0).clamp(0.85, 1.35);
            }
            SliderId::FontWeight => {
                self.config.font_weight = (((val / 50.0).round() * 50.0).clamp(400.0, 700.0)) as u16;
            }
            SliderId::GlassOpacity => {
                self.config.glass_opacity = (val.round() / 100.0).clamp(0.20, 0.88);
            }
            SliderId::Specular => {
                self.config.specular_intensity = (val.round() / 100.0).clamp(0.0, 1.0);
            }
            SliderId::Shadow => {
                self.config.shadow_intensity = (val.round() / 100.0).clamp(0.0, 1.0);
            }
            SliderId::HoverDelay => {
                self.config.hover_open_delay_ms =
                    (((val / 10.0).round() * 10.0).clamp(0.0, 800.0)) as u32;
            }
            SliderId::AutoCollapse => {
                self.config.auto_collapse_ms =
                    (((val / 50.0).round() * 50.0).clamp(0.0, 6000.0)) as u32;
            }
            SliderId::IslandScale => {
                self.config.scale = (val.round() / 100.0).clamp(0.85, 1.25);
            }
        }
    }

    fn read_field_text(&self, field: FieldId) -> String {
        match field {
            FieldId::TargetFps => {
                if self.config.target_fps == 0 {
                    self.hardware.detected_refresh_hz.to_string()
                } else {
                    self.config.target_fps.to_string()
                }
            }
            FieldId::HitTestHz => {
                if self.config.hit_test_hz == 0 {
                    self.hardware.effective_hit_test_hz.to_string()
                } else {
                    self.config.hit_test_hz.to_string()
                }
            }
            FieldId::AnimSpeed => format!("{:.2}", self.config.animation_speed),
            FieldId::FontScale => format!("{}", (self.config.font_scale * 100.0).round() as u32),
            FieldId::FontWeight => self.config.font_weight.to_string(),
            FieldId::GlassOpacity => {
                format!("{}", (self.config.glass_opacity * 100.0).round() as u32)
            }
            FieldId::Specular => {
                format!("{}", (self.config.specular_intensity * 100.0).round() as u32)
            }
            FieldId::Shadow => {
                format!("{}", (self.config.shadow_intensity * 100.0).round() as u32)
            }
            FieldId::HoverDelay => self.config.hover_open_delay_ms.to_string(),
            FieldId::AutoCollapse => self.config.auto_collapse_ms.to_string(),
            FieldId::IslandScale => format!("{}", (self.config.scale * 100.0).round() as u32),
        }
    }

    fn commit_focused_field(&mut self, effects: &mut Vec<UiEffect>) {
        let Some(field) = self.focused_field.take() else {
            return;
        };
        let raw = self.edit_buffer.trim().to_string();
        let mut changed = true;

        match field {
            FieldId::TargetFps => {
                if let Ok(v) = raw.parse::<u32>() {
                    self.config.target_fps = if v == 0 { 0 } else { v.clamp(30, 500) };
                } else {
                    changed = false;
                }
            }
            FieldId::HitTestHz => {
                if let Ok(v) = raw.parse::<u32>() {
                    self.config.hit_test_hz = if v == 0 { 0 } else { v.clamp(30, 500) };
                } else {
                    changed = false;
                }
            }
            FieldId::AnimSpeed => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.animation_speed = v.clamp(0.3, 2.0);
                } else {
                    changed = false;
                }
            }
            FieldId::FontScale => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.font_scale = (v / 100.0).clamp(0.85, 1.35);
                } else {
                    changed = false;
                }
            }
            FieldId::FontWeight => {
                if let Ok(v) = raw.parse::<u16>() {
                    self.config.font_weight = v.clamp(400, 700);
                } else {
                    changed = false;
                }
            }
            FieldId::GlassOpacity => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.glass_opacity = (v / 100.0).clamp(0.20, 0.88);
                } else {
                    changed = false;
                }
            }
            FieldId::Specular => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.specular_intensity = (v / 100.0).clamp(0.0, 1.0);
                } else {
                    changed = false;
                }
            }
            FieldId::Shadow => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.shadow_intensity = (v / 100.0).clamp(0.0, 1.0);
                } else {
                    changed = false;
                }
            }
            FieldId::HoverDelay => {
                if let Ok(v) = raw.parse::<u32>() {
                    self.config.hover_open_delay_ms = v.clamp(0, 1000);
                } else {
                    changed = false;
                }
            }
            FieldId::AutoCollapse => {
                if let Ok(v) = raw.parse::<u32>() {
                    self.config.auto_collapse_ms = v.clamp(0, 12000);
                } else {
                    changed = false;
                }
            }
            FieldId::IslandScale => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.scale = (v / 100.0).clamp(0.85, 1.25);
                } else {
                    changed = false;
                }
            }
        }
        if changed {
            effects.push(UiEffect::SaveConfig);
        }
    }

    /// Renders a complete GPU Direct2D frame!
    pub fn render(&mut self, r: &mut NativeRenderer) {
        self.widgets.clear();

        // Decode updated album art lazily on GPU only when thumbnail_id changes
        if self.media.thumbnail_id != self.art_id {
            self.art_id = self.media.thumbnail_id;
            self.art = self
                .media
                .thumbnail_bytes
                .as_ref()
                .and_then(|bytes| r.decode_art(bytes));
        }

        // Measure dynamic idle pill width only when collapsed/idle inputs change (zero per-frame DirectWrite allocs!)
        if !self.show_studio() {
            let minute = (SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                / 60) as u64;
            let sig = ((self.media.has_session as u64) << 63)
                ^ ((self.config.show_media_in_idle as u64) << 62)
                ^ ((self.config.show_clock as u64) << 61)
                ^ ((self.config.clock_24h as u64) << 60)
                ^ ((self.config.show_sys_stats as u64) << 59)
                ^ ((self.config.show_fps_overlay as u64) << 58)
                ^ ((self.stats.cpu_percent as u64) << 48)
                ^ ((self.stats.ram_percent as u64) << 40)
                ^ ((self.live_fps as u64) << 28)
                ^ (((self.config.scale * 100.0).round() as u64) << 20)
                ^ (((self.config.font_scale * 100.0).round() as u64) << 12)
                ^ (self.config.font_family.len() as u64)
                ^ minute.wrapping_mul(2654435761);
            if sig != self.idle_width_sig {
                self.idle_width_sig = sig;
                self.update_idle_width(r);
            }
        }

        let accent = Rgba::from_hex(&self.config.accent_color, 1.0);
        let crisp = self.config.font_sharpness == "crisp";
        let family = self.config.font_family.clone();
        let fscale = self.config.font_scale.clamp(0.85, 1.35);
        let base_w = self.config.font_weight.clamp(400, 700);

        r.begin_frame(&self.config.font_sharpness);

        let cx = self.capsule_rect.x;
        let cy = self.capsule_rect.y;
        let cw = self.capsule_rect.w;
        let ch = self.capsule_rect.h;
        let cr = self.cur_r;

        let (ambient_art, ambient_opacity) =
            if self.config.ambient_glow && self.media.has_session && !self.show_studio() {
                let op = if self.show_now_playing() { 0.58 } else { 0.34 };
                (self.art.as_ref(), op)
            } else {
                (None, 0.0)
            };

        // Sync real-time DWM GPU Gaussian-blurred backdrop strictly to our morphing capsule!
        r.sync_backdrop(cx, cy, cw, ch, cr, &self.config.glass_preset, 1.0);

        r.draw_liquid_capsule(
            cx,
            cy,
            cw,
            ch,
            cr,
            &self.config.glass_preset,
            self.config.glass_opacity,
            self.config.specular_intensity,
            self.config.shadow_intensity,
            self.show_studio(),
            ambient_art,
            ambient_opacity,
        );

        // Clip interior cleanly inside capsule bounds
        r.push_rect_clip(cx + 2.0, cy + 2.0, (cw - 4.0).max(1.0), (ch - 4.0).max(1.0));

        if self.show_studio() && ch > 230.0 {
            self.render_studio(r, cx, cy, cw, ch, accent, &family, fscale, base_w, crisp);
        } else if self.show_now_playing() && ch > 110.0 {
            self.render_now_playing(r, cx, cy, cw, ch, accent, &family, fscale, base_w, crisp);
        } else if self.show_vol_hud() && cw > 210.0 {
            self.render_volume_hud(r, cx, cy, cw, ch, accent, &family, fscale, crisp);
        } else {
            self.render_idle_pill(r, cx, cy, cw, ch, accent, &family, fscale, base_w, crisp);
        }

        r.pop_rect_clip();
        r.end_frame(!self.config.uncap_fps);
        self.dirty = false;
    }

    fn update_idle_width(&mut self, r: &mut NativeRenderer) {
        let s = self.config.scale.clamp(0.85, 1.25);
        let family = self.config.font_family.clone();
        let fscale = self.config.font_scale.clamp(0.85, 1.35) * s;

        let has_media = self.config.show_media_in_idle && self.media.has_session;
        let has_right =
            self.config.show_clock || self.config.show_sys_stats || self.config.show_fps_overlay;

        // Compact minimal media group: album art + equalizer bars (song title hidden!)
        let thumb_sz = 22.0 * s;
        let eq_w = 16.5 * s;
        let media_gap = 8.0 * s;
        let left_w = if has_media {
            thumb_sz + media_gap + eq_w
        } else {
            0.0
        };

        let mut right_w = 0.0f32;
        let mut r_items = 0;
        if self.config.show_clock {
            let clk = format_clock_now(self.config.clock_24h);
            right_w += r.measure_text_width(&clk, &family, 13.0 * fscale, 600).ceil() + 2.0 * s;
            r_items += 1;
        }
        if self.config.show_sys_stats {
            if r_items > 0 {
                right_w += 8.0 * s;
            }
            let txt = format!("{}% \u{00B7} {}%", self.stats.cpu_percent, self.stats.ram_percent);
            right_w += r.measure_text_width(&txt, &family, 11.5 * fscale, 600).ceil() + 2.0 * s;
            r_items += 1;
        }
        if self.config.show_fps_overlay {
            if r_items > 0 {
                right_w += 8.0 * s;
            }
            let fps_val = if self.live_fps > 0 {
                self.live_fps
            } else {
                self.hardware.effective_fps_target
            };
            let txt = format!("{fps_val}Hz");
            right_w += r.measure_text_width(&txt, &family, 11.5 * fscale, 700).ceil() + 2.0 * s;
        }

        let side_pad = 14.0 * s;
        let div_gap = 10.0 * s;

        let total = if has_media && has_right {
            // Symmetrical width so the vertical divider `|` sits at the EXACT 50% center of the Island!
            let half = left_w.max(right_w) + div_gap + side_pad;
            (half * 2.0).ceil()
        } else if has_media {
            (left_w + side_pad * 2.0).ceil()
        } else if has_right {
            (right_w + side_pad * 2.0).ceil()
        } else {
            (120.0 * s).ceil()
        };

        self.idle_measured_w = total.clamp(92.0, 410.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn render_idle_pill(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        _base_w: u16,
        crisp: bool,
    ) {
        let s = self.config.scale.clamp(0.85, 1.25);
        let eff_fscale = fscale * s;
        let mid_y = cy + ch * 0.5;
        let mid_x = cx + cw * 0.5;

        let has_media = self.config.show_media_in_idle && self.media.has_session;
        let has_right =
            self.config.show_clock || self.config.show_sys_stats || self.config.show_fps_overlay;

        let thumb_sz = 22.0 * s;
        let thumb_r = 6.0 * s;
        let media_gap = 8.0 * s;
        let eq_w = 16.5 * s;
        let left_w = thumb_sz + media_gap + eq_w;
        let div_gap = 10.0 * s;

        let draw_media_group = |r: &mut NativeRenderer,
                                start_x: f32,
                                art: Option<&DecodedArt>,
                                is_playing: bool,
                                eq_phase: f32| {
            let ty = mid_y - thumb_sz * 0.5;
            if let Some(art) = art {
                r.draw_art_cover(art, start_x, ty, thumb_sz, thumb_sz, thumb_r);
            } else {
                r.fill_rounded_rect(
                    start_x,
                    ty,
                    thumb_sz,
                    thumb_sz,
                    thumb_r,
                    Rgba::new(1.0, 1.0, 1.0, 0.14),
                );
                draw_music_icon(r, start_x + thumb_sz * 0.5, mid_y, 5.5 * s, accent);
            }
            draw_eq_bars_scaled(
                r,
                start_x + thumb_sz + media_gap,
                mid_y,
                s,
                is_playing,
                eq_phase,
                accent,
            );
        };

        let clk_str = if self.config.show_clock {
            Some(format_clock_now(self.config.clock_24h))
        } else {
            None
        };
        let clk_w = clk_str
            .as_ref()
            .map(|t| r.measure_text_width(t, family, 13.0 * eff_fscale, 600).ceil() + 2.0 * s)
            .unwrap_or(0.0);

        let sys_str = if self.config.show_sys_stats {
            Some(format!("{}% \u{00B7} {}%", self.stats.cpu_percent, self.stats.ram_percent))
        } else {
            None
        };
        let sys_w = sys_str
            .as_ref()
            .map(|t| r.measure_text_width(t, family, 11.5 * eff_fscale, 600).ceil() + 2.0 * s)
            .unwrap_or(0.0);

        let fps_str = if self.config.show_fps_overlay {
            let fps_val = if self.live_fps > 0 {
                self.live_fps
            } else {
                self.hardware.effective_fps_target
            };
            Some(format!("{fps_val}Hz"))
        } else {
            None
        };
        let fps_w = fps_str
            .as_ref()
            .map(|t| r.measure_text_width(t, family, 11.5 * eff_fscale, 700).ceil() + 2.0 * s)
            .unwrap_or(0.0);

        let mut right_total = 0.0f32;
        let mut r_cnt = 0;
        if clk_w > 0.0 {
            right_total += clk_w;
            r_cnt += 1;
        }
        if sys_w > 0.0 {
            if r_cnt > 0 {
                right_total += 8.0 * s;
            }
            right_total += sys_w;
            r_cnt += 1;
        }
        if fps_w > 0.0 {
            if r_cnt > 0 {
                right_total += 8.0 * s;
            }
            right_total += fps_w;
        }

        if has_media && has_right {
            // Vertical divider dead-center horizontally & vertically inside the Dynamic Island!
            let div_h = 14.0 * s;
            r.fill_rounded_rect(
                (mid_x - 0.5).round(),
                mid_y - div_h * 0.5,
                1.0,
                div_h,
                0.5,
                Rgba::new(1.0, 1.0, 1.0, 0.28),
            );

            let left_start = (mid_x - div_gap - left_w).max(cx + 8.0 * s);
            draw_media_group(
                r,
                left_start,
                self.art.as_ref(),
                self.media.is_playing,
                self.eq_phase,
            );

            let mut rx = mid_x + div_gap;
            if let Some(ref clk) = clk_str {
                r.draw_text(
                    clk,
                    rx,
                    cy,
                    clk_w + 4.0,
                    ch,
                    family,
                    13.0 * eff_fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Left,
                    crisp,
                );
                rx += clk_w + 8.0 * s;
            }
            if let Some(ref sys) = sys_str {
                r.draw_text(
                    sys,
                    rx,
                    cy,
                    sys_w + 4.0,
                    ch,
                    family,
                    11.5 * eff_fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.85),
                    TextAlign::Left,
                    crisp,
                );
                rx += sys_w + 8.0 * s;
            }
            if let Some(ref fps) = fps_str {
                r.draw_text(
                    fps,
                    rx,
                    cy,
                    fps_w + 4.0,
                    ch,
                    family,
                    11.5 * eff_fscale,
                    700,
                    accent,
                    TextAlign::Left,
                    crisp,
                );
            }
        } else if has_media {
            draw_media_group(
                r,
                mid_x - left_w * 0.5,
                self.art.as_ref(),
                self.media.is_playing,
                self.eq_phase,
            );
        } else if has_right {
            let mut rx = mid_x - right_total * 0.5;
            if let Some(ref clk) = clk_str {
                r.draw_text(
                    clk,
                    rx,
                    cy,
                    clk_w + 4.0,
                    ch,
                    family,
                    13.0 * eff_fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Left,
                    crisp,
                );
                rx += clk_w + 8.0 * s;
            }
            if let Some(ref sys) = sys_str {
                r.draw_text(
                    sys,
                    rx,
                    cy,
                    sys_w + 4.0,
                    ch,
                    family,
                    11.5 * eff_fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.85),
                    TextAlign::Left,
                    crisp,
                );
                rx += sys_w + 8.0 * s;
            }
            if let Some(ref fps) = fps_str {
                r.draw_text(
                    fps,
                    rx,
                    cy,
                    fps_w + 4.0,
                    ch,
                    family,
                    11.5 * eff_fscale,
                    700,
                    accent,
                    TextAlign::Left,
                    crisp,
                );
            }
        } else {
            let s_tr = i18n::tr(Lang::from_code(&self.config.language));
            r.draw_text(
                s_tr.app_name,
                cx,
                cy,
                cw,
                ch,
                family,
                13.0 * eff_fscale,
                600,
                accent,
                TextAlign::Center,
                crisp,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_volume_hud(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        crisp: bool,
    ) {
        let mid_y = cy + ch * 0.5;
        let btn = RectF {
            x: cx + 12.0,
            y: mid_y - 14.0,
            w: 28.0,
            h: 28.0,
        };
        let hovered = btn.contains(self.mouse_x, self.mouse_y);
        r.fill_circle(
            btn.x + 14.0,
            mid_y,
            14.0,
            Rgba::new(1.0, 1.0, 1.0, if hovered { 0.24 } else { 0.14 }),
        );
        draw_volume_icon(
            r,
            btn.x + 14.0,
            mid_y,
            self.volume.muted || self.volume.level == 0,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
        );
        self.widgets.push(HitItem {
            rect: btn,
            action: WidgetAction::ToggleMute,
        });

        let track_x = cx + 52.0;
        let track_w = (cw - 110.0).max(40.0);
        let track_rect = RectF {
            x: track_x,
            y: mid_y - 10.0,
            w: track_w,
            h: 20.0,
        };
        let pct = if self.volume.muted {
            0.0
        } else {
            self.volume.level as f32 / 100.0
        };
        draw_slider(r, track_rect, pct, accent);
        self.widgets.push(HitItem {
            rect: track_rect,
            action: WidgetAction::DragSlider {
                id: SliderId::Volume,
                min: 0.0,
                max: 100.0,
            },
        });

        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let lbl = if self.volume.muted {
            tr.mute.to_string()
        } else {
            format!("{}%", self.volume.level)
        };
        r.draw_text(
            &lbl,
            cx + cw - 62.0,
            cy,
            50.0,
            ch,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Right,
            crisp,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn render_now_playing(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) {
        let s = self.config.scale.clamp(0.85, 1.0);
        let pad_x = 18.0 * s;
        let pad_y = 14.0 * s;
        let art_sz = (64.0 * s).round();
        let art_x = cx + pad_x;
        let art_y = cy + pad_y;
        let art_r = 14.0 * s;

        if let Some(ref art) = self.art {
            r.draw_art_cover(art, art_x, art_y, art_sz, art_sz, art_r);
            r.draw_rounded_rect(
                art_x,
                art_y,
                art_sz,
                art_sz,
                art_r,
                1.0,
                Rgba::new(1.0, 1.0, 1.0, 0.22),
            );
        } else {
            r.fill_rounded_rect(
                art_x,
                art_y,
                art_sz,
                art_sz,
                art_r,
                Rgba::new(1.0, 1.0, 1.0, 0.12),
            );
            draw_music_icon(r, art_x + art_sz * 0.5, art_y + art_sz * 0.5, 13.0 * s, accent);
        }

        // Metadata column
        let meta_x = art_x + art_sz + 14.0;
        let meta_w = (cw - pad_x * 2.0 - art_sz - 14.0).max(120.0);

        let tr = i18n::tr(Lang::from_code(&self.config.language));
        // Source badge + session switch + Settings gear button
        let source_txt = if self.media.has_session {
            if self.media.app_name.is_empty() {
                tr.source_media.to_string()
            } else {
                self.media.app_name.to_uppercase()
            }
        } else {
            tr.source_fallback.to_string()
        };
        let badge_w = (r.measure_text_width(&source_txt, family, 10.5 * fscale, 700) + 22.0).min(160.0);
        r.fill_rounded_rect(
            meta_x,
            art_y + 1.0,
            badge_w,
            19.0,
            9.5,
            Rgba::new(1.0, 1.0, 1.0, 0.14),
        );
        r.draw_text(
            &source_txt,
            meta_x + 8.0,
            art_y + 1.0,
            badge_w - 16.0,
            19.0,
            family,
            10.5 * fscale,
            700,
            accent,
            TextAlign::Left,
            crisp,
        );

        if self.media.session_count > 1 {
            let sw_txt = format!("{}/{}", self.media.session_index + 1, self.media.session_count);
            let sw_rect = RectF {
                x: meta_x + badge_w + 6.0,
                y: art_y + 1.0,
                w: 34.0,
                h: 19.0,
            };
            let hov = sw_rect.contains(self.mouse_x, self.mouse_y);
            r.fill_rounded_rect(
                sw_rect.x,
                sw_rect.y,
                sw_rect.w,
                sw_rect.h,
                9.5,
                Rgba::new(1.0, 1.0, 1.0, if hov { 0.24 } else { 0.13 }),
            );
            r.draw_text(
                &sw_txt,
                sw_rect.x,
                sw_rect.y,
                sw_rect.w,
                sw_rect.h,
                family,
                10.5 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, 0.92),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: sw_rect,
                action: WidgetAction::MediaSwitch,
            });
        }

        // Settings gear button (top-right)
        let gear_rect = RectF {
            x: cx + cw - pad_x - 26.0,
            y: art_y - 2.0,
            w: 26.0,
            h: 26.0,
        };
        let gear_hov = gear_rect.contains(self.mouse_x, self.mouse_y);
        r.fill_circle(
            gear_rect.x + 13.0,
            gear_rect.y + 13.0,
            13.0,
            Rgba::new(1.0, 1.0, 1.0, if gear_hov { 0.25 } else { 0.12 }),
        );
        draw_gear_icon(
            r,
            gear_rect.x + 13.0,
            gear_rect.y + 13.0,
            Rgba::new(1.0, 1.0, 1.0, 0.92),
        );
        self.widgets.push(HitItem {
            rect: gear_rect,
            action: WidgetAction::OpenStudio,
        });

        let title = if self.media.has_session {
            if self.media.title.is_empty() {
                tr.now_playing
            } else {
                &self.media.title
            }
        } else {
            tr.ready_title
        };
        let artist = if self.media.has_session {
            if !self.media.artist.is_empty() {
                self.media.artist.as_str()
            } else if !self.media.album.is_empty() {
                self.media.album.as_str()
            } else {
                tr.playing_windows
            }
        } else {
            tr.ready_sub
        };

        r.draw_text(
            title,
            meta_x,
            art_y + 23.0,
            meta_w - 30.0,
            22.0,
            family,
            14.5 * fscale,
            700,
            Rgba::new(1.0, 1.0, 1.0, 0.98),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            artist,
            meta_x,
            art_y + 45.0,
            meta_w,
            18.0,
            family,
            12.0 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.74),
            TextAlign::Left,
            crisp,
        );

        // Seekbar row
        let seek_y = cy + ch - 76.0 * s;
        let pos_txt = format_duration(self.display_pos_secs);
        let dur_txt = format_duration(self.media.duration_secs);
        r.draw_text(
            &pos_txt,
            cx + pad_x,
            seek_y,
            36.0,
            20.0,
            family,
            11.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.76),
            TextAlign::Left,
            crisp,
        );
        let track_rect = RectF {
            x: cx + pad_x + 42.0,
            y: seek_y,
            w: (cw - pad_x * 2.0 - 84.0).max(40.0),
            h: 20.0,
        };
        let pct = if self.media.duration_secs > 0.0 {
            (self.display_pos_secs / self.media.duration_secs).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        draw_slider(r, track_rect, pct, accent);
        if self.media.has_session && self.media.duration_secs > 0.0 {
            self.widgets.push(HitItem {
                rect: track_rect,
                action: WidgetAction::DragSlider {
                    id: SliderId::Seek,
                    min: 0.0,
                    max: self.media.duration_secs as f32,
                },
            });
        }
        r.draw_text(
            &dur_txt,
            cx + cw - pad_x - 36.0,
            seek_y,
            36.0,
            20.0,
            family,
            11.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.76),
            TextAlign::Right,
            crisp,
        );

        // Bottom controls row: Prev, Play/Pause, Next, EQ, and inline volume
        let ctrl_y = cy + ch - 31.0 * s;
        let prev_rect = RectF {
            x: cx + pad_x,
            y: ctrl_y - 16.0,
            w: 32.0,
            h: 32.0,
        };
        let play_rect = RectF {
            x: cx + pad_x + 40.0,
            y: ctrl_y - 18.0,
            w: 36.0,
            h: 36.0,
        };
        let next_rect = RectF {
            x: cx + pad_x + 84.0,
            y: ctrl_y - 16.0,
            w: 32.0,
            h: 32.0,
        };

        let prev_hov = prev_rect.contains(self.mouse_x, self.mouse_y);
        r.fill_circle(
            prev_rect.x + 16.0,
            ctrl_y,
            16.0,
            Rgba::new(1.0, 1.0, 1.0, if prev_hov { 0.24 } else { 0.12 }),
        );
        draw_skip_icon(r, prev_rect.x + 16.0, ctrl_y, false, Rgba::new(1.0, 1.0, 1.0, 0.96));
        self.widgets.push(HitItem {
            rect: prev_rect,
            action: WidgetAction::MediaPrev,
        });

        let play_hov = play_rect.contains(self.mouse_x, self.mouse_y);
        r.fill_circle(
            play_rect.x + 18.0,
            ctrl_y,
            if play_hov { 19.0 } else { 18.0 },
            Rgba::new(1.0, 1.0, 1.0, 0.95),
        );
        draw_play_pause_icon(
            r,
            play_rect.x + 18.0,
            ctrl_y,
            self.media.is_playing,
            Rgba::u8(11, 17, 32, 1.0),
        );
        self.widgets.push(HitItem {
            rect: play_rect,
            action: WidgetAction::MediaToggle,
        });

        let next_hov = next_rect.contains(self.mouse_x, self.mouse_y);
        r.fill_circle(
            next_rect.x + 16.0,
            ctrl_y,
            16.0,
            Rgba::new(1.0, 1.0, 1.0, if next_hov { 0.24 } else { 0.12 }),
        );
        draw_skip_icon(r, next_rect.x + 16.0, ctrl_y, true, Rgba::new(1.0, 1.0, 1.0, 0.96));
        self.widgets.push(HitItem {
            rect: next_rect,
            action: WidgetAction::MediaNext,
        });

        draw_eq_bars(
            r,
            cx + pad_x + 128.0,
            ctrl_y,
            self.media.is_playing,
            self.eq_phase,
            accent,
        );

        // Inline Volume
        let vol_btn = RectF {
            x: cx + cw - pad_x - 134.0,
            y: ctrl_y - 13.0,
            w: 26.0,
            h: 26.0,
        };
        let vol_hov = vol_btn.contains(self.mouse_x, self.mouse_y);
        r.fill_circle(
            vol_btn.x + 13.0,
            ctrl_y,
            13.0,
            Rgba::new(1.0, 1.0, 1.0, if vol_hov { 0.24 } else { 0.12 }),
        );
        draw_volume_icon(
            r,
            vol_btn.x + 13.0,
            ctrl_y,
            self.volume.muted || self.volume.level == 0,
            Rgba::new(1.0, 1.0, 1.0, 0.94),
        );
        self.widgets.push(HitItem {
            rect: vol_btn,
            action: WidgetAction::ToggleMute,
        });

        let vol_track = RectF {
            x: vol_btn.x + 34.0,
            y: ctrl_y - 10.0,
            w: 100.0,
            h: 20.0,
        };
        let vol_pct = if self.volume.muted {
            0.0
        } else {
            self.volume.level as f32 / 100.0
        };
        draw_slider(r, vol_track, vol_pct, accent);
        self.widgets.push(HitItem {
            rect: vol_track,
            action: WidgetAction::DragSlider {
                id: SliderId::Volume,
                min: 0.0,
                max: 100.0,
            },
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_studio(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) {
        let pad = 16.0;
        let inner_x = cx + pad;
        let inner_w = cw - pad * 2.0;
        let lang = Lang::from_code(&self.config.language);
        let tr = i18n::tr(lang);

        // Top Row: Back + Title + [EN | VI | 中文] + Close X
        let back_rect = RectF {
            x: inner_x,
            y: cy + 14.0,
            w: 28.0,
            h: 28.0,
        };
        r.fill_circle(
            back_rect.x + 14.0,
            back_rect.y + 14.0,
            14.0,
            Rgba::new(
                1.0,
                1.0,
                1.0,
                if back_rect.contains(self.mouse_x, self.mouse_y) {
                    0.24
                } else {
                    0.12
                },
            ),
        );
        draw_back_icon(r, back_rect.x + 14.0, back_rect.y + 14.0, Rgba::new(1.0, 1.0, 1.0, 0.94));
        self.widgets.push(HitItem {
            rect: back_rect,
            action: WidgetAction::CloseStudio,
        });

        r.draw_text(
            tr.studio_title,
            inner_x + 36.0,
            cy + 14.0,
            inner_w - 190.0,
            28.0,
            family,
            13.5 * fscale,
            700,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Left,
            crisp,
        );

        // Compact 1-click language switcher (EN | VI | 中文) in Studio header
        let lang_box_w = 114.0;
        let lang_box_h = 24.0;
        let lang_box_x = inner_x + inner_w - 28.0 - 8.0 - lang_box_w;
        let lang_box_y = cy + 16.0;
        r.fill_rounded_rect(
            lang_box_x,
            lang_box_y,
            lang_box_w,
            lang_box_h,
            12.0,
            Rgba::new(1.0, 1.0, 1.0, 0.10),
        );
        let lang_items = [("EN", "en", Lang::En), ("VI", "vi", Lang::Vi), ("中文", "zh", Lang::Zh)];
        let seg_w = (lang_box_w - 4.0) / 3.0;
        for (i, (lbl, code, l)) in lang_items.iter().enumerate() {
            let lr = RectF {
                x: lang_box_x + 2.0 + i as f32 * seg_w,
                y: lang_box_y + 2.0,
                w: seg_w,
                h: lang_box_h - 4.0,
            };
            let active = lang == *l;
            let hov = lr.contains(self.mouse_x, self.mouse_y);
            if active || hov {
                r.fill_rounded_rect(
                    lr.x,
                    lr.y,
                    lr.w,
                    lr.h,
                    10.0,
                    if active {
                        accent.with_alpha(0.38)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.14)
                    },
                );
            }
            r.draw_text(
                lbl,
                lr.x,
                lr.y,
                lr.w,
                lr.h,
                family,
                10.5 * fscale,
                if active { 700 } else { 600 },
                Rgba::new(1.0, 1.0, 1.0, if active { 1.0 } else { 0.78 }),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: lr,
                action: WidgetAction::SetLanguage(code),
            });
        }

        let close_rect = RectF {
            x: inner_x + inner_w - 28.0,
            y: cy + 14.0,
            w: 28.0,
            h: 28.0,
        };
        r.fill_circle(
            close_rect.x + 14.0,
            close_rect.y + 14.0,
            14.0,
            Rgba::new(
                1.0,
                1.0,
                1.0,
                if close_rect.contains(self.mouse_x, self.mouse_y) {
                    0.24
                } else {
                    0.12
                },
            ),
        );
        draw_close_icon(
            r,
            close_rect.x + 14.0,
            close_rect.y + 14.0,
            Rgba::new(1.0, 1.0, 1.0, 0.94),
        );
        self.widgets.push(HitItem {
            rect: close_rect,
            action: WidgetAction::CollapseAll,
        });

        // Row 2: 3 Clean Tabs (Engine / Glass / Island)
        let nav_y = cy + 50.0;
        let nav_h = 30.0;
        r.fill_rounded_rect(inner_x, nav_y, inner_w, nav_h, 15.0, Rgba::new(1.0, 1.0, 1.0, 0.08));
        let tabs = [
            (StudioTab::Engine, tr.tab_engine),
            (StudioTab::Glass, tr.tab_glass),
            (StudioTab::Island, tr.tab_island),
        ];
        let tab_w = (inner_w - 8.0) / 3.0;
        for (i, (tab, label)) in tabs.iter().enumerate() {
            let tr = RectF {
                x: inner_x + 4.0 + i as f32 * tab_w,
                y: nav_y + 3.0,
                w: tab_w - 2.0,
                h: nav_h - 6.0,
            };
            let active = self.studio_tab == *tab;
            let hov = tr.contains(self.mouse_x, self.mouse_y);
            if active || hov {
                r.fill_rounded_rect(
                    tr.x,
                    tr.y,
                    tr.w,
                    tr.h,
                    12.0,
                    Rgba::new(1.0, 1.0, 1.0, if active { 0.24 } else { 0.10 }),
                );
            }
            r.draw_text(
                label,
                tr.x,
                tr.y,
                tr.w,
                tr.h,
                family,
                12.0 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, if active { 1.0 } else { 0.76 }),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: tr,
                action: WidgetAction::SelectTab(*tab),
            });
        }

        // Scrollable content viewport
        let view_y = nav_y + nav_h + 10.0;
        let view_h = (cy + ch - view_y - 12.0).max(60.0);
        r.push_rect_clip(inner_x, view_y, inner_w, view_h);

        let mut y = view_y - self.scroll_y;
        let start_y = y;
        let row_w = inner_w;

        match self.studio_tab {
            StudioTab::Engine => {
                // Hardware Telemetry Strip (TRUE Total RAM!)
                let strip_h = 36.0;
                r.fill_rounded_rect(inner_x, y, row_w, strip_h, 12.0, accent.with_alpha(0.14));
                r.draw_rounded_rect(inner_x, y, row_w, strip_h, 12.0, 1.0, accent.with_alpha(0.32));
                let fps_now = if self.live_fps > 0 {
                    self.live_fps
                } else {
                    self.hardware.effective_fps_target
                };
                let hw_txt = format!(
                    "{}Hz · {} FPS  |  RAM: {:.1} MB  |  {}C · {:.0}GB",
                    self.hardware.detected_refresh_hz,
                    fps_now,
                    self.hardware.app_ram_mb,
                    self.hardware.cpu_cores,
                    self.hardware.total_ram_gb,
                );
                r.draw_text(
                    &hw_txt,
                    inner_x + 12.0,
                    y,
                    row_w - 94.0,
                    strip_h,
                    family,
                    11.5 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.95),
                    TextAlign::Left,
                    crisp,
                );
                let trim_btn = RectF {
                    x: inner_x + row_w - 78.0,
                    y: y + 6.0,
                    w: 70.0,
                    h: 24.0,
                };
                let hov = trim_btn.contains(self.mouse_x, self.mouse_y);
                r.fill_rounded_rect(
                    trim_btn.x,
                    trim_btn.y,
                    trim_btn.w,
                    trim_btn.h,
                    12.0,
                    Rgba::u8(52, 211, 153, if hov { 0.36 } else { 0.22 }),
                );
                r.draw_rounded_rect(
                    trim_btn.x,
                    trim_btn.y,
                    trim_btn.w,
                    trim_btn.h,
                    12.0,
                    1.0,
                    Rgba::u8(52, 211, 153, 0.5),
                );
                r.draw_text(
                    tr.trim_ram,
                    trim_btn.x,
                    trim_btn.y,
                    trim_btn.w,
                    trim_btn.h,
                    family,
                    11.0 * fscale,
                    700,
                    Rgba::u8(167, 243, 208, 1.0),
                    TextAlign::Center,
                    crisp,
                );
                if trim_btn.y + trim_btn.h > view_y && trim_btn.y < view_y + view_h {
                    self.widgets.push(HitItem {
                        rect: trim_btn,
                        action: WidgetAction::TrimRam,
                    });
                }
                y += strip_h + 8.0;

                // Target Refresh Rate (Hz)
                let det = self.hardware.detected_refresh_hz;
                let fps_sub = i18n::target_fps_sub(lang, self.config.target_fps, det);
                let fps_auto = self.config.target_fps == 0;
                y = self.draw_auto_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.target_fps_title,
                    &fps_sub,
                    tr.auto,
                    fps_auto,
                    WidgetAction::SetTargetFpsAuto,
                    FieldId::TargetFps,
                    "Hz",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Hit-Test Polling Rate (Hz)
                let eff_hit = self.hardware.effective_hit_test_hz;
                let hit_sub = i18n::hit_test_sub(lang, self.config.hit_test_hz, eff_hit);
                let hit_auto = self.config.hit_test_hz == 0;
                y = self.draw_auto_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.hit_test_title,
                    &hit_sub,
                    tr.auto,
                    hit_auto,
                    WidgetAction::SetHitTestAuto,
                    FieldId::HitTestHz,
                    "Hz",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // RAM Mode (1 clean row!)
                let mem_mode = self.config.memory_mode.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.ram_mode_title,
                    tr.ram_mode_sub,
                    &[
                        (tr.ram_ultra, mem_mode == "ultra-low", WidgetAction::SetMemoryMode("ultra-low")),
                        (tr.ram_balanced, mem_mode == "balanced", WidgetAction::SetMemoryMode("balanced")),
                        (tr.ram_perf, mem_mode == "performance", WidgetAction::SetMemoryMode("performance")),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Animation Speed
                let anim_sub = i18n::anim_speed_sub(lang, self.config.animation_speed);
                let anim_val = self.config.animation_speed;
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.anim_speed_title,
                    &anim_sub,
                    SliderId::AnimSpeed,
                    anim_val,
                    0.3,
                    2.0,
                    FieldId::AnimSpeed,
                    "x",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // VSync & Motion pills
                let uncap = self.config.uncap_fps;
                let red = self.config.reduce_motion;
                let show_fps = self.config.show_fps_overlay;
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.vsync_title,
                    tr.vsync_sub,
                    &[
                        (
                            if uncap { tr.pill_uncap } else { tr.pill_vsync },
                            uncap,
                            WidgetAction::ToggleUncap,
                        ),
                        (
                            if red { tr.pill_no_anim } else { tr.pill_smooth },
                            red,
                            WidgetAction::ToggleReduceMotion,
                        ),
                        (tr.pill_fps, show_fps, WidgetAction::ToggleShowFps),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Font Rendering Sharpness
                let sharp = self.config.font_sharpness.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.font_render_title,
                    tr.font_render_sub,
                    &[
                        (tr.sharp_crisp, sharp == "crisp", WidgetAction::SetFontSharpness("crisp")),
                        (tr.sharp_smooth, sharp == "smooth", WidgetAction::SetFontSharpness("smooth")),
                        (tr.sharp_native, sharp == "native", WidgetAction::SetFontSharpness("native")),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Font Family (2-row clean card: 4 presets on row 1 + editable font box on row 2)
                let cur_font = self.config.font_family.clone();
                y = self.draw_font_family_card(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.font_family_title,
                    tr.font_family_sub,
                    &cur_font,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Font Scale
                let fs_pct = (self.config.font_scale * 100.0).round();
                let fs_sub = i18n::font_scale_sub(lang, fs_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.font_scale_title,
                    &fs_sub,
                    SliderId::FontScale,
                    fs_pct,
                    85.0,
                    135.0,
                    FieldId::FontScale,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Font Weight
                let fw = self.config.font_weight as f32;
                let fw_sub = i18n::font_weight_sub(lang, self.config.font_weight);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.font_weight_title,
                    &fw_sub,
                    SliderId::FontWeight,
                    fw,
                    400.0,
                    700.0,
                    FieldId::FontWeight,
                    "",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );
            }

            StudioTab::Glass => {
                // 4 Glass Preset Cards
                let presets = [
                    ("liquid", tr.preset_liquid),
                    ("crystal", tr.preset_crystal),
                    ("frosted", tr.preset_frosted),
                    ("smoked", tr.preset_smoked),
                ];
                let pw = (row_w - 18.0) / 4.0;
                for (i, (id, lbl)) in presets.iter().enumerate() {
                    let pr = RectF {
                        x: inner_x + i as f32 * (pw + 6.0),
                        y,
                        w: pw,
                        h: 34.0,
                    };
                    let active = self.config.glass_preset == *id;
                    let hov = pr.contains(self.mouse_x, self.mouse_y);
                    r.fill_rounded_rect(
                        pr.x,
                        pr.y,
                        pr.w,
                        pr.h,
                        12.0,
                        if active {
                            accent.with_alpha(0.28)
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, if hov { 0.16 } else { 0.08 })
                        },
                    );
                    r.draw_rounded_rect(
                        pr.x,
                        pr.y,
                        pr.w,
                        pr.h,
                        12.0,
                        1.0,
                        if active {
                            accent.with_alpha(0.85)
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, 0.16)
                        },
                    );
                    r.draw_text(
                        lbl,
                        pr.x,
                        pr.y,
                        pr.w,
                        pr.h,
                        family,
                        12.0 * fscale,
                        600,
                        Rgba::new(1.0, 1.0, 1.0, 0.96),
                        TextAlign::Center,
                        crisp,
                    );
                    if pr.y + pr.h > view_y && pr.y < view_y + view_h {
                        self.widgets.push(HitItem {
                            rect: pr,
                            action: WidgetAction::SetGlassPreset(id),
                        });
                    }
                }
                y += 42.0;

                let op_pct = (self.config.glass_opacity * 100.0).round();
                let op_sub = i18n::glass_opacity_sub(lang, op_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.glass_opacity_title,
                    &op_sub,
                    SliderId::GlassOpacity,
                    op_pct,
                    20.0,
                    88.0,
                    FieldId::GlassOpacity,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let sp_pct = (self.config.specular_intensity * 100.0).round();
                let sp_sub = i18n::specular_sub(lang, sp_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.specular_title,
                    &sp_sub,
                    SliderId::Specular,
                    sp_pct,
                    0.0,
                    100.0,
                    FieldId::Specular,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let sh_pct = (self.config.shadow_intensity * 100.0).round();
                let sh_sub = i18n::shadow_sub(lang, sh_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.shadow_title,
                    &sh_sub,
                    SliderId::Shadow,
                    sh_pct,
                    0.0,
                    100.0,
                    FieldId::Shadow,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let amb = self.config.ambient_glow;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.ambient_title,
                    tr.ambient_sub,
                    amb,
                    WidgetAction::ToggleAmbientGlow,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Accent Color Row
                let rh = 48.0;
                r.fill_rounded_rect(inner_x, y, row_w, rh, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));
                r.draw_text(
                    tr.accent_title,
                    inner_x + 12.0,
                    y + 7.0,
                    180.0,
                    17.0,
                    family,
                    12.0 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Left,
                    crisp,
                );
                r.draw_text(
                    tr.accent_sub,
                    inner_x + 12.0,
                    y + 24.0,
                    200.0,
                    16.0,
                    family,
                    11.0 * fscale,
                    base_w,
                    Rgba::new(1.0, 1.0, 1.0, 0.65),
                    TextAlign::Left,
                    crisp,
                );
                let dots_start = inner_x + row_w - (ACCENT_PALETTE.len() as f32 * 26.0) - 8.0;
                for (i, hex) in ACCENT_PALETTE.iter().enumerate() {
                    let dr = RectF {
                        x: dots_start + i as f32 * 26.0,
                        y: y + 14.0,
                        w: 20.0,
                        h: 20.0,
                    };
                    let col = Rgba::from_hex(hex, 1.0);
                    let active = self.config.accent_color.eq_ignore_ascii_case(hex);
                    r.fill_circle(dr.x + 10.0, dr.y + 10.0, if active { 10.0 } else { 8.5 }, col);
                    if active {
                        r.draw_circle(
                            dr.x + 10.0,
                            dr.y + 10.0,
                            10.0,
                            2.0,
                            Rgba::new(1.0, 1.0, 1.0, 0.95),
                        );
                    }
                    if dr.y + dr.h > view_y && dr.y < view_y + view_h {
                        self.widgets.push(HitItem {
                            rect: dr,
                            action: WidgetAction::SetAccent(hex),
                        });
                    }
                }
                y += rh + 8.0;
            }

            StudioTab::Island => {
                // Language selector (English / Tiếng Việt / 中文)
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.language_title,
                    tr.language_sub,
                    &[
                        ("English", lang == Lang::En, WidgetAction::SetLanguage("en")),
                        ("Tiếng Việt", lang == Lang::Vi, WidgetAction::SetLanguage("vi")),
                        ("中文", lang == Lang::Zh, WidgetAction::SetLanguage("zh")),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let pos = self.config.dock_position.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.align_title,
                    tr.align_sub,
                    &[
                        (
                            tr.align_taskbar,
                            pos == "taskbar-left",
                            WidgetAction::SetDockPosition("taskbar-left"),
                        ),
                        (
                            tr.align_center,
                            pos == "top-center",
                            WidgetAction::SetDockPosition("top-center"),
                        ),
                        (
                            tr.align_left,
                            pos == "top-left",
                            WidgetAction::SetDockPosition("top-left"),
                        ),
                        (
                            tr.align_right,
                            pos == "top-right",
                            WidgetAction::SetDockPosition("top-right"),
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let hover_open = self.config.hover_to_open;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.hover_open_title,
                    tr.hover_open_sub,
                    hover_open,
                    WidgetAction::ToggleHoverOpen,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let hd = self.config.hover_open_delay_ms as f32;
                let hd_sub = i18n::hover_delay_sub(lang, self.config.hover_open_delay_ms);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.hover_delay_title,
                    &hd_sub,
                    SliderId::HoverDelay,
                    hd,
                    0.0,
                    800.0,
                    FieldId::HoverDelay,
                    "ms",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let inst = self.config.instant_collapse;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.instant_collapse_title,
                    tr.instant_collapse_sub,
                    inst,
                    WidgetAction::ToggleInstantCollapse,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                if !inst {
                    let ac = self.config.auto_collapse_ms as f32;
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.auto_collapse_title,
                        if self.config.auto_collapse_ms == 0 {
                            tr.auto_collapse_manual
                        } else {
                            tr.auto_collapse_sub
                        },
                        SliderId::AutoCollapse,
                        ac,
                        0.0,
                        6000.0,
                        FieldId::AutoCollapse,
                        "ms",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                }

                let sc_pct = (self.config.scale * 100.0).round();
                let sc_sub = i18n::island_scale_sub(lang, sc_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.scale_title,
                    &sc_sub,
                    SliderId::IslandScale,
                    sc_pct,
                    85.0,
                    125.0,
                    FieldId::IslandScale,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Clock + 24h row
                let show_clk = self.config.show_clock;
                let c24 = self.config.clock_24h;
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.clock_title,
                    tr.clock_sub,
                    &[
                        (
                            if c24 { "24h" } else { "12h" },
                            c24,
                            WidgetAction::ToggleClock24h,
                        ),
                        (
                            if show_clk { tr.clock_shown } else { tr.clock_hidden },
                            show_clk,
                            WidgetAction::ToggleClock,
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let sys_on = self.config.show_sys_stats;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.sys_stats_title,
                    tr.sys_stats_sub,
                    sys_on,
                    WidgetAction::ToggleSysStats,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Reset row
                let rrow_h = 46.0;
                r.fill_rounded_rect(inner_x, y, row_w, rrow_h, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));
                r.draw_text(
                    tr.reset_title,
                    inner_x + 12.0,
                    y + 7.0,
                    240.0,
                    17.0,
                    family,
                    12.0 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Left,
                    crisp,
                );
                r.draw_text(
                    tr.reset_sub,
                    inner_x + 12.0,
                    y + 23.0,
                    280.0,
                    16.0,
                    family,
                    11.0 * fscale,
                    base_w,
                    Rgba::new(1.0, 1.0, 1.0, 0.65),
                    TextAlign::Left,
                    crisp,
                );
                let reset_btn = RectF {
                    x: inner_x + row_w - 76.0,
                    y: y + 10.0,
                    w: 66.0,
                    h: 26.0,
                };
                let rhov = reset_btn.contains(self.mouse_x, self.mouse_y);
                r.fill_rounded_rect(
                    reset_btn.x,
                    reset_btn.y,
                    reset_btn.w,
                    reset_btn.h,
                    10.0,
                    Rgba::u8(248, 113, 113, if rhov { 0.34 } else { 0.22 }),
                );
                r.draw_text(
                    tr.reset_btn,
                    reset_btn.x,
                    reset_btn.y,
                    reset_btn.w,
                    reset_btn.h,
                    family,
                    11.5 * fscale,
                    700,
                    Rgba::u8(254, 202, 202, 1.0),
                    TextAlign::Center,
                    crisp,
                );
                if reset_btn.y + reset_btn.h > view_y && reset_btn.y < view_y + view_h {
                    self.widgets.push(HitItem {
                        rect: reset_btn,
                        action: WidgetAction::ResetConfig,
                    });
                }
                y += rrow_h + 6.0;
            }
        }

        let content_h = y - start_y;
        self.max_scroll = (content_h - view_h).max(0.0);
        if self.scroll_y > self.max_scroll {
            self.scroll_y = self.max_scroll;
        }

        r.pop_rect_clip();
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_auto_num_row(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        auto_label: &str,
        is_auto: bool,
        auto_action: WidgetAction,
        field: FieldId,
        unit: &str,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        r.fill_rounded_rect(x, y, w, h, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));
        let auto_w = (r.measure_text_width(auto_label, family, 11.0 * fscale, 600) + 18.0).max(48.0);
        let right_reserved = 86.0 + auto_w + 18.0;
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            (w - right_reserved).max(120.0),
            17.0,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            (w - right_reserved).max(120.0),
            16.0,
            family,
            11.0 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.65),
            TextAlign::Left,
            crisp,
        );

        let auto_btn = RectF {
            x: x + w - 86.0 - auto_w,
            y: y + 12.0,
            w: auto_w,
            h: 24.0,
        };
        let hov = auto_btn.contains(self.mouse_x, self.mouse_y);
        r.fill_rounded_rect(
            auto_btn.x,
            auto_btn.y,
            auto_btn.w,
            auto_btn.h,
            12.0,
            if is_auto {
                accent.with_alpha(0.32)
            } else {
                Rgba::new(1.0, 1.0, 1.0, if hov { 0.18 } else { 0.10 })
            },
        );
        if is_auto {
            r.draw_rounded_rect(
                auto_btn.x,
                auto_btn.y,
                auto_btn.w,
                auto_btn.h,
                12.0,
                1.0,
                accent.with_alpha(0.6),
            );
        }
        r.draw_text(
            auto_label,
            auto_btn.x,
            auto_btn.y,
            auto_btn.w,
            auto_btn.h,
            family,
            11.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, if is_auto { 1.0 } else { 0.8 }),
            TextAlign::Center,
            crisp,
        );
        if auto_btn.y + auto_btn.h > view_y && auto_btn.y < view_y + view_h {
            self.widgets.push(HitItem {
                rect: auto_btn,
                action: auto_action,
            });
        }

        self.draw_field_box(
            r,
            RectF {
                x: x + w - 80.0,
                y: y + 11.0,
                w: 70.0,
                h: 26.0,
            },
            field,
            unit,
            view_y,
            view_h,
            accent,
            family,
            fscale,
            crisp,
        );

        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_pills_row(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        pills: &[(&str, bool, WidgetAction)],
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        r.fill_rounded_rect(x, y, w, h, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));

        // Measure total pills width first so they NEVER wrap!
        let mut widths: Vec<f32> = Vec::with_capacity(pills.len());
        let mut total_pw = 0.0f32;
        for (lbl, _, _) in pills {
            let pw = (r.measure_text_width(lbl, family, 11.0 * fscale, 600) + 18.0).max(40.0);
            widths.push(pw);
            total_pw += pw;
        }
        total_pw += (pills.len().saturating_sub(1) as f32) * 5.0;

        let label_w = (w - total_pw - 26.0).max(110.0);
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            label_w,
            17.0,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            label_w,
            16.0,
            family,
            11.0 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.65),
            TextAlign::Left,
            crisp,
        );

        let mut px = x + w - 10.0 - total_pw;
        for (i, (lbl, active, act)) in pills.iter().enumerate() {
            let pw = widths[i];
            let pr = RectF {
                x: px,
                y: y + 12.0,
                w: pw,
                h: 24.0,
            };
            let hov = pr.contains(self.mouse_x, self.mouse_y);
            r.fill_rounded_rect(
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                12.0,
                if *active {
                    accent.with_alpha(0.32)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, if hov { 0.18 } else { 0.10 })
                },
            );
            if *active {
                r.draw_rounded_rect(
                    pr.x,
                    pr.y,
                    pr.w,
                    pr.h,
                    12.0,
                    1.0,
                    accent.with_alpha(0.6),
                );
            }
            r.draw_text(
                lbl,
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                family,
                11.0 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, if *active { 1.0 } else { 0.82 }),
                TextAlign::Center,
                crisp,
            );
            if pr.y + pr.h > view_y && pr.y < view_y + view_h {
                self.widgets.push(HitItem {
                    rect: pr,
                    action: act.clone(),
                });
            }
            px += pw + 5.0;
        }
        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_font_family_card(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        cur_font: &str,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        r.fill_rounded_rect(x, y, w, h, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));

        // 3 clean presets rendered in their own font: native Segoe Var + embedded Inter & Plus Jakarta Sans (SIL OFL)
        let presets = [
            ("Segoe Var", "Segoe UI Variable Text"),
            ("Inter", "Inter"),
            ("Jakarta", "Plus Jakarta Sans"),
        ];
        let mut widths = [0.0f32; 3];
        let mut total = 0.0f32;
        for (i, (lbl, font_id)) in presets.iter().enumerate() {
            widths[i] = (r.measure_text_width(lbl, font_id, 11.5 * fscale, 600) + 20.0).max(56.0);
            total += widths[i];
        }
        total += 10.0;

        let label_w = (w - total - 26.0).max(120.0);
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            label_w,
            17.0,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            label_w,
            16.0,
            family,
            11.0 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.65),
            TextAlign::Left,
            crisp,
        );

        let mut px = x + w - 10.0 - total;
        for (i, (lbl, font_id)) in presets.iter().enumerate() {
            let pr = RectF {
                x: px,
                y: y + 12.0,
                w: widths[i],
                h: 24.0,
            };
            let active = cur_font.eq_ignore_ascii_case(font_id);
            let hov = pr.contains(self.mouse_x, self.mouse_y);
            r.fill_rounded_rect(
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                12.0,
                if active {
                    accent.with_alpha(0.32)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, if hov { 0.18 } else { 0.10 })
                },
            );
            if active {
                r.draw_rounded_rect(
                    pr.x,
                    pr.y,
                    pr.w,
                    pr.h,
                    12.0,
                    1.0,
                    accent.with_alpha(0.6),
                );
            }
            r.draw_text(
                lbl,
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                font_id,
                11.5 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, if active { 1.0 } else { 0.86 }),
                TextAlign::Center,
                crisp,
            );
            if pr.y + pr.h > view_y && pr.y < view_y + view_h {
                self.widgets.push(HitItem {
                    rect: pr,
                    action: WidgetAction::SetFontFamily(font_id),
                });
            }
            px += widths[i] + 5.0;
        }

        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_slider_num_row(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        slider_id: SliderId,
        val: f32,
        min: f32,
        max: f32,
        field: FieldId,
        unit: &str,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        r.fill_rounded_rect(x, y, w, h, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            w - 208.0,
            17.0,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            w - 208.0,
            16.0,
            family,
            11.0 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.65),
            TextAlign::Left,
            crisp,
        );

        let track = RectF {
            x: x + w - 194.0,
            y: y + 14.0,
            w: 106.0,
            h: 20.0,
        };
        let ratio = ((val - min) / (max - min).max(0.001)).clamp(0.0, 1.0);
        draw_slider(r, track, ratio, accent);
        if track.y + track.h > view_y && track.y < view_y + view_h {
            self.widgets.push(HitItem {
                rect: track,
                action: WidgetAction::DragSlider {
                    id: slider_id,
                    min,
                    max,
                },
            });
        }

        self.draw_field_box(
            r,
            RectF {
                x: x + w - 80.0,
                y: y + 11.0,
                w: 70.0,
                h: 26.0,
            },
            field,
            unit,
            view_y,
            view_h,
            accent,
            family,
            fscale,
            crisp,
        );

        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_toggle_row(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        on: bool,
        action: WidgetAction,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        r.fill_rounded_rect(x, y, w, h, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            w - 68.0,
            17.0,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            w - 68.0,
            16.0,
            family,
            11.0 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.65),
            TextAlign::Left,
            crisp,
        );

        let sw = RectF {
            x: x + w - 50.0,
            y: y + 13.0,
            w: 38.0,
            h: 22.0,
        };
        r.fill_rounded_rect(
            sw.x,
            sw.y,
            sw.w,
            sw.h,
            11.0,
            if on {
                accent
            } else {
                Rgba::new(1.0, 1.0, 1.0, 0.22)
            },
        );
        let knob_x = if on { sw.x + 27.0 } else { sw.x + 11.0 };
        r.fill_circle(knob_x, sw.y + 11.0, 8.5, Rgba::new(1.0, 1.0, 1.0, 0.98));

        if sw.y + sw.h > view_y && sw.y < view_y + view_h {
            self.widgets.push(HitItem { rect: sw, action });
        }
        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_field_box(
        &mut self,
        r: &mut NativeRenderer,
        rect: RectF,
        field: FieldId,
        unit: &str,
        view_y: f32,
        view_h: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        crisp: bool,
    ) {
        let focused = self.focused_field == Some(field);
        let hov = rect.contains(self.mouse_x, self.mouse_y);
        r.fill_rounded_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            8.0,
            if focused {
                accent.with_alpha(0.18)
            } else {
                Rgba::new(1.0, 1.0, 1.0, if hov { 0.16 } else { 0.11 })
            },
        );
        r.draw_rounded_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            8.0,
            1.0,
            if focused {
                accent.with_alpha(0.9)
            } else {
                Rgba::new(1.0, 1.0, 1.0, 0.22)
            },
        );

        let blink = (SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            / 500)
            % 2
            == 0;
        let text = if focused {
            if blink {
                format!("{}|", self.edit_buffer)
            } else {
                self.edit_buffer.clone()
            }
        } else {
            self.read_field_text(field)
        };

        let unit_w = if unit.is_empty() { 0.0 } else { 20.0 };
        r.draw_text(
            &text,
            rect.x + 8.0,
            rect.y,
            (rect.w - 16.0 - unit_w).max(10.0),
            rect.h,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.98),
            TextAlign::Right,
            crisp,
        );
        if !unit.is_empty() {
            r.draw_text(
                unit,
                rect.x + rect.w - unit_w - 6.0,
                rect.y,
                unit_w,
                rect.h,
                family,
                10.5 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, 0.56),
                TextAlign::Right,
                crisp,
            );
        }

        if rect.y + rect.h > view_y && rect.y < view_y + view_h {
            self.widgets.push(HitItem {
                rect,
                action: WidgetAction::FocusField(field),
            });
        }
    }
}

fn draw_slider(r: &NativeRenderer, rect: RectF, ratio: f32, accent: Rgba) {
    let mid_y = rect.y + rect.h * 0.5;
    let rail_h = 5.0;
    r.fill_rounded_rect(
        rect.x,
        mid_y - rail_h * 0.5,
        rect.w,
        rail_h,
        2.5,
        Rgba::new(1.0, 1.0, 1.0, 0.22),
    );
    let fill_w = (rect.w * ratio.clamp(0.0, 1.0)).max(0.0);
    if fill_w > 1.0 {
        r.fill_rounded_rect(rect.x, mid_y - rail_h * 0.5, fill_w, rail_h, 2.5, accent);
    }
    let thumb_x = rect.x + fill_w;
    r.fill_circle(thumb_x, mid_y, 6.2, Rgba::new(1.0, 1.0, 1.0, 0.98));
}

fn draw_eq_bars(
    r: &NativeRenderer,
    x: f32,
    mid_y: f32,
    playing: bool,
    phase: f32,
    accent: Rgba,
) {
    draw_eq_bars_scaled(r, x, mid_y, 1.0, playing, phase, accent);
}

fn draw_eq_bars_scaled(
    r: &NativeRenderer,
    x: f32,
    mid_y: f32,
    scale: f32,
    playing: bool,
    phase: f32,
    accent: Rgba,
) {
    let freqs = [1.0f32, 1.35, 0.85, 1.18];
    let offsets = [0.0f32, 1.2, 2.4, 0.6];
    let max_h = 13.0 * scale;
    let bar_w = 2.4 * scale;
    let step = 4.5 * scale;
    for i in 0..4 {
        let level = if playing {
            0.28 + 0.72 * ((phase * freqs[i] + offsets[i]).sin() * 0.5 + 0.5)
        } else {
            0.28
        };
        let bh = max_h * level;
        r.fill_rounded_rect(
            x + i as f32 * step,
            mid_y + max_h * 0.5 - bh,
            bar_w,
            bh,
            bar_w * 0.5,
            accent.with_alpha(if playing { 0.95 } else { 0.65 }),
        );
    }
}

fn draw_music_icon(r: &NativeRenderer, cx: f32, cy: f32, s: f32, color: Rgba) {
    r.fill_circle(cx - s * 0.35, cy + s * 0.45, s * 0.28, color);
    r.fill_circle(cx + s * 0.45, cy + s * 0.30, s * 0.28, color);
    r.draw_line(
        cx - s * 0.12,
        cy + s * 0.4,
        cx - s * 0.12,
        cy - s * 0.55,
        1.6,
        color,
    );
    r.draw_line(
        cx + s * 0.68,
        cy + s * 0.25,
        cx + s * 0.68,
        cy - s * 0.70,
        1.6,
        color,
    );
    r.draw_line(
        cx - s * 0.12,
        cy - s * 0.55,
        cx + s * 0.68,
        cy - s * 0.70,
        2.0,
        color,
    );
}

fn draw_play_pause_icon(r: &NativeRenderer, cx: f32, cy: f32, playing: bool, color: Rgba) {
    if playing {
        r.fill_rounded_rect(cx - 5.0, cy - 6.0, 3.4, 12.0, 1.2, color);
        r.fill_rounded_rect(cx + 1.6, cy - 6.0, 3.4, 12.0, 1.2, color);
    } else {
        r.fill_triangle((cx - 4.0, cy - 6.5), (cx - 4.0, cy + 6.5), (cx + 6.5, cy), color);
    }
}

fn draw_skip_icon(r: &NativeRenderer, cx: f32, cy: f32, forward: bool, color: Rgba) {
    if forward {
        r.fill_triangle((cx - 5.5, cy - 5.0), (cx - 5.5, cy + 5.0), (cx + 2.5, cy), color);
        r.fill_rounded_rect(cx + 3.2, cy - 5.0, 2.2, 10.0, 1.0, color);
    } else {
        r.fill_rounded_rect(cx - 5.4, cy - 5.0, 2.2, 10.0, 1.0, color);
        r.fill_triangle((cx + 5.5, cy - 5.0), (cx + 5.5, cy + 5.0), (cx - 2.5, cy), color);
    }
}

fn draw_volume_icon(r: &NativeRenderer, cx: f32, cy: f32, muted: bool, color: Rgba) {
    r.fill_rounded_rect(cx - 6.0, cy - 2.5, 3.5, 5.0, 1.0, color);
    r.fill_triangle((cx - 3.0, cy - 2.5), (cx - 3.0, cy + 2.5), (cx + 1.5, cy - 5.5), color);
    r.fill_triangle((cx - 3.0, cy + 2.5), (cx + 1.5, cy - 5.5), (cx + 1.5, cy + 5.5), color);
    if muted {
        r.draw_line(cx + 3.5, cy - 3.0, cx + 7.5, cy + 3.0, 1.4, Rgba::u8(248, 113, 113, 1.0));
        r.draw_line(cx + 7.5, cy - 3.0, cx + 3.5, cy + 3.0, 1.4, Rgba::u8(248, 113, 113, 1.0));
    } else {
        r.draw_line(cx + 4.0, cy - 2.5, cx + 4.0, cy + 2.5, 1.4, color);
        r.draw_line(cx + 6.5, cy - 4.2, cx + 6.5, cy + 4.2, 1.4, color.with_alpha(0.75));
    }
}

fn draw_gear_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_circle(cx, cy, 4.2, 1.6, color);
    for i in 0..6 {
        let ang = i as f32 * std::f32::consts::PI / 3.0;
        let x1 = cx + ang.cos() * 4.8;
        let y1 = cy + ang.sin() * 4.8;
        let x2 = cx + ang.cos() * 6.5;
        let y2 = cy + ang.sin() * 6.5;
        r.draw_line(x1, y1, x2, y2, 1.5, color);
    }
}

fn draw_back_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_line(cx + 4.0, cy, cx - 4.0, cy, 1.7, color);
    r.draw_line(cx - 4.0, cy, cx - 0.5, cy - 3.8, 1.7, color);
    r.draw_line(cx - 4.0, cy, cx - 0.5, cy + 3.8, 1.7, color);
}

fn draw_close_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_line(cx - 4.2, cy - 4.2, cx + 4.2, cy + 4.2, 1.7, color);
    r.draw_line(cx + 4.2, cy - 4.2, cx - 4.2, cy + 4.2, 1.7, color);
}

fn format_clock_now(is24h: bool) -> String {
    unsafe {
        use windows::Win32::Foundation::SYSTEMTIME;
        use windows::Win32::System::SystemInformation::GetLocalTime;
        let st: SYSTEMTIME = GetLocalTime();
        let h = st.wHour;
        let m = st.wMinute;
        if is24h {
            format!("{h:02}:{m:02}")
        } else {
            let suffix = if h >= 12 { "PM" } else { "AM" };
            let h12 = if h % 12 == 0 { 12 } else { h % 12 };
            format!("{h12}:{m:02} {suffix}")
        }
    }
}

fn format_duration(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "0:00".to_string();
    }
    let total = secs.floor() as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m}:{s:02}")
}
