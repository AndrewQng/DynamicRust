use crate::audio::{AudioDevice, VolumeState};
use crate::config::AppConfig;
use crate::i18n::{self, Lang};
use crate::lyrics::{LyricStatus, TrackLyrics};
use crate::media::{MediaCommand, MediaInfo};
use crate::notifications::NotifBanner;
use crate::perf::HardwareProfile;
use crate::renderer::{DecodedArt, NativeRenderer, Rgba, TextAlign};
use crate::system::SystemStats;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const CANVAS_W: f32 = 640.0;
#[cfg(target_os = "windows")]
pub const CANVAS_H: f32 = 640.0;
#[cfg(not(target_os = "windows"))]
pub const CANVAS_H: f32 = 520.0;
pub const BOTTOM_PAD: f32 = 5.0;
/// Media header metrics: top padding (scaled), artist row offset from the title, artist row height.
const MEDIA_PAD_Y: f32 = 14.0;
const MEDIA_ARTIST_DY: f32 = 20.0;
const MEDIA_ARTIST_H: f32 = 17.0;
/// Opacity of the lyric lines before and after the active one.
const LYRIC_PREV_ALPHA: f32 = 0.56;
const LYRIC_NEXT_ALPHA: f32 = 0.62;
/// Load levels at which a performance bar turns amber, then red.
const LOAD_WARM_PCT: u8 = 70;
const LOAD_HOT_PCT: u8 = 88;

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

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, Debug)]
pub enum SystemHudKind {
    CapsLock(bool),
    NumLock(bool),
    Brightness(u8),
    DeviceConnected(String),
    DeviceDisconnected(String),
    FocusComplete,
}

#[derive(Clone, Debug)]
pub struct NotifEntry {
    pub banner: NotifBanner,
    pub received_at: Instant,
    pub read: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExpandedPanel {
    Media,
    ControlCenter,
    Mixer,
    Widgets,
    Focus,
    Shelf,
    Perf,
}

impl ExpandedPanel {
    /// Every page, in the default order.
    pub const ALL: [Self; 7] = [
        Self::Media,
        Self::ControlCenter,
        Self::Mixer,
        Self::Widgets,
        Self::Focus,
        Self::Shelf,
        Self::Perf,
    ];

    /// Name used in the config file.
    fn id(self) -> &'static str {
        match self {
            Self::Media => "media",
            Self::ControlCenter => "control-center",
            Self::Mixer => "mixer",
            Self::Widgets => "widgets",
            Self::Focus => "focus",
            Self::Shelf => "shelf",
            Self::Perf => "perf",
        }
    }
}

/// What a press on the page dots has turned into.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DotDragMode {
    /// Held still so far.
    Press,
    /// Moved right away: skim through the pages.
    Skim,
    /// Held first: move the page to a new place.
    Reorder,
}

#[derive(Clone, Copy, Debug)]
struct DotDrag {
    mode: DotDragMode,
    /// Rail position of the pressed dot.
    from: usize,
    y0: f32,
    /// Where the cursor is now.
    y: f32,
    at: Instant,
    /// Where the rail was, so it stays put under the cursor while page heights change.
    rail_top: f32,
    order_changed: bool,
}

/// What the page rail looks like right now, easing towards where it belongs.
/// Positions count in dots from the top of the rail.
#[derive(Clone, Copy, Debug)]
struct RailAnim {
    /// Each page's dot, by `ExpandedPanel` value.
    dots: [f32; ExpandedPanel::ALL.len()],
    /// The bright marker of the current page.
    marker: f32,
    /// How far the reorder highlight has faded in.
    glow: f32,
    /// Pixels the rail sits off centre; it slides back after a drag.
    offset: f32,
}

/// Least height of the calendar and weather cards, enough for a six-week month.
const WIDGET_CARD_H: f32 = 146.0;
/// Shared by both cards: side margin, header button height, and the footer under the divider.
const WIDGET_PAD: f32 = 10.0;
const WIDGET_BTN_H: f32 = 17.0;
const WIDGET_FOOT_H: f32 = 24.0;
/// Distance between page dots.
const DOT_STEP: f32 = 12.0;
/// How long a dot has to be held still before it can be moved.
const DOT_HOLD: std::time::Duration = std::time::Duration::from_millis(350);
/// Most rows the volume page shows before it scrolls.
const MIXER_MAX_ROWS: usize = 6;
const MIXER_ROW_H: f32 = 31.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SearchTab {
    Recent,
    Playlist,
    UpNext,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FieldId {
    TargetFps,
    AnimSpeed,
    LyricsTransSpeed,
    LyricsExpandedFontScale,
    LyricsOffset,
    LyricsBtOffset,
    FontScale,
    FontWeight,
    GlassOpacity,
    Specular,
    Shadow,
    HoverDelay,
    AutoCollapse,
    NotifDuration,
    IslandScale,
    SpotifyClientId,
    MusicSearch,
    WeatherCity,
    SettingsSearch,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SliderId {
    Seek,
    Volume,
    Brightness,
    /// One app in the volume mixer, by id.
    Mixer(u64),
    AnimSpeed,
    LyricsTransSpeed,
    LyricsExpandedFontScale,
    LyricsOffset,
    LyricsBtOffset,
    FontScale,
    FontWeight,
    GlassOpacity,
    Specular,
    Shadow,
    HoverDelay,
    AutoCollapse,
    NotifDuration,
    IslandScale,
}

#[derive(Clone, Debug)]
pub enum WidgetAction {
    MediaPrev,
    MediaToggle,
    MediaNext,
    MediaShuffle,
    MediaRepeat,
    MediaLike,
    MediaSwitch,
    ActivateMediaSource,
    ToggleMute,
    ToggleAudioPicker,
    SelectAudioDevice(String),
    OpenStudio,
    CloseStudio,
    OpenZodiacPage,
    CloseZodiacPage,
    ClearZodiac,
    CollapseAll,
    SelectTab(StudioTab),
    ResetConfig,
    SetTargetFpsAuto,
    SetMemoryMode(&'static str),
    ToggleUncap,
    ToggleReduceMotion,
    ToggleShowFps,
    SetFontSharpness(&'static str),
    SetFontFamily(&'static str),
    SetGlassPreset(&'static str),
    SetZodiac(&'static str),
    ToggleAmbientGlow,
    ToggleTitleMarquee,
    ToggleShowAppBadge,
    SetAccent(&'static str),
    SetDockPosition(&'static str),
    ToggleHoverOpen,
    ToggleInstantCollapse,
    ToggleLyrics,
    ToggleLyricsIcon,
    ToggleWebBrowsingMode,
    SetLyricsIdleLines(u8),
    ToggleLyricsDynamicWidth,
    SetLyricsAlign(&'static str),
    SetLyricsTransition(&'static str),
    ToggleAutoBtLyricsOffset,
    NudgeSongLyricOffset(f32),
    ResetSongLyricOffset,
    SetVisualizerStyle(&'static str),
    SetProgressStyle(&'static str),
    SetIslandShape(&'static str),
    ToggleCtrlClickThrough,
    ToggleAutoHideEdge,
    SetAutoHideEdgeMode(&'static str),
    ToggleKeepExpanded,
    ToggleMagneticSnap,
    ToggleSystemHuds,
    ToggleLockPosition,
    SelectExpandedPanel(ExpandedPanel),
    ToggleControlCenterPanel,
    TogglePage(ExpandedPanel),
    /// A dot on the page rail: click, skim or reorder.
    PageDot(ExpandedPanel),
    MixerToggleMute(u64),
    CcToggleWifi,
    CcToggleBluetooth,
    CcTogglePowerSaver,
    CcLockScreen,
    ToggleTelemetryMetric(TelemetryMetric),
    ToggleTelemetryPrefix,
    ToggleTelemetryTempHotOnly,
    ToggleToolbarButton(ToolbarButton),
    FocusToggleRun,
    FocusReset,
    FocusSetMinutes(u32),
    FocusAdjustMinutes(i32),
    CalendarPrevMonth,
    CalendarNextMonth,
    CalendarToday,
    CalendarSelectDay(u32),
    RefreshWeather,
    ToggleWeatherFahrenheit,
    ShelfPressFile(usize),
    ToggleSearchPanel,
    SelectSearchTab(SearchTab),
    SetSearchTarget(crate::search::SearchTarget),
    PlaySearchResult(usize),
    QueueSearchResult(usize),
    PlayRecentTrack(usize),
    PlayPlaylistTrack(usize),
    PlayBridgeQueueItem(usize),
    RemovePlaylistTrack(usize),
    MovePlaylistTrack(usize, i8),
    TogglePlaylistShuffle,
    TogglePlaylistLoop,
    ClearPlaylist,
    ShelfDragFile(usize),
    ShelfRemoveFile(usize),
    ShelfClearAll,
    ToggleClock,
    ToggleClock24h,
    ToggleSysStats,
    ToggleBattery,
    TogglePrivacyDots,
    ToggleNotifications,
    OpenNotif,
    DismissNotif,
    ToggleNotifCenter,
    OpenNotifHistory(usize),
    DismissNotifHistory(usize),
    ClearNotifHistory,
    ToggleFullscreenHide,
    ToggleGhostMode,
    ToggleStartWithWindows,
    ToggleAdminStartup,
    SetLanguage(&'static str),
    SpotifyConnect,
    SpotifyDisconnect,
    CopySpotifyUri,
    ClearSettingsSearch,
    JumpToSetting(StudioTab, f32, &'static str),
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
    RefreshAudioDevices,
    SetAudioOutputDevice(String),
    #[allow(dead_code)]
    ApplyGhostMode(bool),
    ApplyStartWithWindows(bool),
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    ApplyAdminStartup(bool),
    ActivateNotification {
        target_hwnd: isize,
        app_match_hint: String,
    },
    ActivateMediaSource,
    OpenFilePath(String),
    StartFileDragOut(String),
    TrimRam,
    ResetConfig,
    PasteFocusedField,
    #[allow(dead_code)]
    CopyText(String),
    SpotifyConnect,
    SpotifyDisconnect,
    FocusTimerCompleted,
    SearchMusic {
        query: String,
        target: crate::search::SearchTarget,
    },
    LaunchTrack {
        track: crate::search::SearchTrack,
        target: crate::search::SearchTarget,
    },
    SavePlaylist,
    PlayBridgeQueueItem {
        index: usize,
        video_id: Option<String>,
        source: String,
    },
    RefreshWeather { force: bool },
    RefreshControlCenter,
    RefreshMixer,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    SetMixerLevel(u64, u32),
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    SetMixerMute(u64, bool),
    SetBrightness(u8),
    ToggleWifi,
    ToggleBluetooth,
    TogglePowerSaver,
    LockScreen,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TelemetryMetric {
    CpuPct,
    CpuTemp,
    RamPct,
    GpuPct,
    GpuTemp,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolbarButton {
    Bell,
    Pin,
    Lock,
    ControlCenter,
    Audio,
    Search,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TelemetryTone {
    Normal,
    Dim,
    Warm,
    Hot,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TelemetrySeg {
    pub text: String,
    pub measure_tmpl: &'static str,
    pub tone: TelemetryTone,
    pub width: f32,
}

#[derive(Default)]
struct IdleTextMetrics {
    focus_str: Option<String>,
    focus_w: f32,
    clk_str: Option<String>,
    clk_w: f32,
    bat_str: Option<String>,
    bat_txt_w: f32,
    bat_w: f32,
    sys_segs: Vec<TelemetrySeg>,
    sys_w: f32,
    fps_str: Option<String>,
    fps_w: f32,
    priv_w: f32,
    right_total: f32,
    /// Leading zodiac glyph + its gap (0 when no zodiac glass is active).
    zodiac_w: f32,
}

#[derive(Clone, Default)]
struct WrappedBlock {
    lines: Vec<String>,
    widths: Vec<f32>,
    fit_sz: f32,
}

pub struct UiState {
    pub config: AppConfig,
    pub hardware: HardwareProfile,
    pub media: MediaInfo,
    pub lyrics: TrackLyrics,
    pub volume: VolumeState,
    pub audio_devices: Vec<AudioDevice>,
    pub stats: SystemStats,

    pub expanded: bool,
    pub settings_open: bool,
    /// Studio is showing the 12-sign zodiac picker page instead of its tabs.
    pub zodiac_page_open: bool,
    /// Glass tab scroll offset to restore when the zodiac page closes.
    zodiac_return_scroll: f32,
    pub audio_picker_open: bool,
    pub picker_scroll_y: f32,
    pub picker_max_scroll: f32,
    pub studio_tab: StudioTab,
    pub hovered: bool,
    pub hover_open_at: Option<Instant>,
    pub collapse_at: Option<Instant>,
    pub volume_hud_until: Option<Instant>,
    pub active_notif: Option<NotifBanner>,
    pub notif_until: Option<Instant>,
    pub notif_history: Vec<NotifEntry>,
    pub notif_center_open: bool,
    pub notif_scroll_y: f32,
    pub notif_max_scroll: f32,
    pub idle_trim_at: Option<Instant>,

    // Animated spring values (logical px)
    pub cur_w: f32,
    pub cur_h: f32,
    pub cur_r: f32,
    pub cur_x: f32,
    vel_w: f32,
    vel_h: f32,
    vel_r: f32,
    vel_x: f32,
    pub expand_up: bool,
    pub anchor_align: u8, // 0 = left, 1 = center, 2 = right
    pub eq_phase: f32,
    pub wavy_phase: f32,
    pub spectrum_bands: [f32; 5],
    pub spectrum_beat: f32,
    viz_smooth: [f32; 4],
    viz_live_seen: f32,
    pub ctrl_passthrough: bool,
    pub system_hud: Option<(SystemHudKind, Instant)>,
    pub expanded_panel: ExpandedPanel,
    pub focus_total_secs: u32,
    pub focus_rem_secs: u32,
    pub focus_running: bool,
    pub focus_last_tick: Instant,
    pub idle_measured_w: f32,
    idle_width_sig: u64,
    idle_metrics: IdleTextMetrics,

    // Playback position smooth monotonic clock
    pub display_pos_secs: f64,
    pub last_pos_tick: Instant,
    smtc_anchor: Option<(f64, Instant)>,
    pub seek_hold_until: Option<Instant>,

    // Live synced lyric pill animation & marquee state
    lyric_line_idx: Option<usize>,
    lyric_cur_text: String,
    lyric_prev_text: String,
    lyric_is_real: bool,
    lyric_anim: f32,
    lyric_line_started_at: Instant,
    lyric_cur_w: f32,
    lyric_prev_w: f32,
    lyric_prev_scroll_px: f32,
    lyric_overflow_px: f32,
    lyric_scroll_px: f32,
    lyric_pill_measured_w: f32,
    lyric_pill_w_sig: u64,
    lyric_prev_sublines: u8,
    lyric_active_sublines: u8,
    lyric_next_sublines: u8,
    lyric_cache_prev2: WrappedBlock,
    lyric_cache_prev: WrappedBlock,
    lyric_cache_cur: WrappedBlock,
    lyric_cache_next: WrappedBlock,
    lyric_cache_prev_anim: WrappedBlock,
    lyric_fixed_col_w: f32,
    lyric_fixed_h: f32,
    lyric_fixed_song_key: String,
    title_marquee_secs: f32,
    title_has_overflow: bool,
    np_badge_w_sig: u64,
    np_badge_w: f32,
    np_title_w_sig: u64,
    np_title_w: f32,
    np_artist_w_sig: u64,
    np_artist_w: f32,
    fb_lyr_w_sig: u64,
    fb_lyr_w: f32,
    exp_lyr_sig: u64,
    exp_lyr_prev2: WrappedBlock,
    exp_lyr_prev: WrappedBlock,
    exp_lyr_prev_big: WrappedBlock,
    exp_lyr_cur: WrappedBlock,
    exp_lyr_cur_small: WrappedBlock,
    exp_lyr_next: WrappedBlock,
    exp_lyr_intro: WrappedBlock,

    // Interaction state
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub active_slider: Option<(SliderId, RectF, f32, f32)>,
    pending_shelf_row: Option<(usize, f32, f32)>,
    pub focused_field: Option<FieldId>,
    pub edit_buffer: String,
    pub scroll_y: f32,
    /// Row a settings search jumped to, and where it was drawn once found.
    jump_row: Option<(&'static str, Option<f32>)>,
    /// Draw once more after this frame.
    redraw: bool,
    pub max_scroll: f32,
    pub settings_search_query: String,
    pub spotify_connected: bool,
    spotify_uri_copied_until: Option<Instant>,
    edge_reveal_until: Option<Instant>,
    lyrics_stage_hold_until: Option<Instant>,
    track_switch_hold_until: Option<Instant>,
    pub top_strip_hovered: bool,
    pub search_open: bool,
    pub search_tab: SearchTab,
    pub search_target: crate::search::SearchTarget,
    pub search_query: String,
    pub search_loading: bool,
    search_debounce_at: Option<Instant>,
    pub search_results: Vec<crate::search::SearchTrack>,
    pub bridge_queue: Vec<crate::browser_bridge::BridgeQueueItem>,
    pub bridge_queue_source: String,
    pub queue_scroll_y: f32,
    pub queue_max_scroll: f32,
    pub recent_tracks: Vec<crate::search::SearchTrack>,
    pub playlist: crate::search::PlaylistState,
    pub weather: crate::widgets::WeatherInfo,
    pub control_center: crate::control_center::ControlCenterState,
    cc_last_refresh: Option<Instant>,
    pub mixer: Vec<crate::mixer::MixerApp>,
    mixer_last_refresh: Option<Instant>,
    weather_asked_at: Option<Instant>,
    mixer_last_sent: Option<Instant>,
    /// App the user just changed; its own echo from Windows is ignored until then.
    mixer_hold: Option<(u64, Instant)>,
    mixer_scroll: usize,
    mixer_list_rect: Option<RectF>,
    dot_drag: Option<DotDrag>,
    rail: Option<RailAnim>,
    /// When the wheel last turned a page. Sliders that slide under the cursor ignore that spin.
    page_wheel_at: Option<Instant>,
    /// The page is open for a reason (dropped file) even if the user turned it off.
    page_forced: bool,
    /// Windows starts us as administrator at sign-in.
    pub admin_startup: bool,
    /// Waiting for the user to answer the Windows prompt.
    pub admin_startup_busy: bool,
    cc_brightness_hold_until: Option<Instant>,
    /// When the user last moved our own brightness slider.
    cc_brightness_set_at: Option<Instant>,
    cc_brightness_last_sent: Option<Instant>,
    pub cal_year: i32,
    pub cal_month: u32,
    pub cal_selected: Option<(i32, u32, u32)>,
    pub spotify_liked_local: Option<bool>,
    was_spotify_track: bool,
    shuffle_local: Option<bool>,
    repeat_local: Option<u8>,

    // Live FPS measurement
    pub live_fps: u32,
    fps_frames: u32,
    fps_last_sample: Instant,

    // Decoded GPU album artwork cache
    pub art_id: u64,
    pub art: Option<DecodedArt>,

    // Per-frame interactive hit widgets
    widgets: Vec<HitItem>,
    lyrics_stage_rect: Option<RectF>,
    pub capsule_rect: RectF,
    pub dirty: bool,
}

const ACCENT_PALETTE: [&str; 8] = [
    "#38bdf8", "#60a5fa", "#a78bfa", "#f472b6", "#34d399", "#fb923c", "#facc15", "#ffffff",
];

/// Advances a 2nd-order damped harmonic spring using 4 semi-implicit Euler substeps
/// for unconditional stability at any refresh rate and organic zero-velocity ease-in.
#[inline]
fn step_spring(
    pos: &mut f32,
    vel: &mut f32,
    target: f32,
    omega: f32,
    zeta: f32,
    dt: f32,
    snap_eps: f32,
) {
    let sub_dt = dt.clamp(0.001, 0.033) * 0.25;
    let k = omega * omega;
    let c = 2.0 * zeta * omega;
    for _ in 0..4 {
        let force = (target - *pos) * k - c * (*vel);
        *vel += force * sub_dt;
        *pos += *vel * sub_dt;
    }
    if (target - *pos).abs() < snap_eps && vel.abs() < 4.0 {
        *pos = target;
        *vel = 0.0;
    }
}

impl UiState {
    pub fn new(config: AppConfig, hardware: HardwareProfile) -> Self {
        let init_expanded = config.keep_expanded;
        let focus_secs = config.focus_default_mins.clamp(1, 180) * 60;
        let today = crate::widgets::today_local();
        let mut s = Self {
            config,
            hardware,
            media: MediaInfo::default(),
            lyrics: TrackLyrics::default(),
            volume: VolumeState::default(),
            audio_devices: Vec::new(),
            stats: SystemStats::default(),
            expanded: init_expanded,
            settings_open: false,
            zodiac_page_open: false,
            zodiac_return_scroll: 0.0,
            audio_picker_open: false,
            picker_scroll_y: 0.0,
            picker_max_scroll: 0.0,
            studio_tab: StudioTab::Engine,
            hovered: false,
            hover_open_at: None,
            collapse_at: None,
            volume_hud_until: None,
            active_notif: None,
            notif_until: None,
            notif_history: Vec::new(),
            notif_center_open: false,
            notif_scroll_y: 0.0,
            notif_max_scroll: 0.0,
            idle_trim_at: None,
            cur_w: 170.0,
            cur_h: 38.0,
            cur_r: 19.0,
            cur_x: (CANVAS_W - 170.0) * 0.5,
            vel_w: 0.0,
            vel_h: 0.0,
            vel_r: 0.0,
            vel_x: 0.0,
            expand_up: false,
            anchor_align: 1,
            eq_phase: 0.0,
            wavy_phase: 0.0,
            spectrum_bands: [0.0; 5],
            spectrum_beat: 0.0,
            viz_smooth: [0.28; 4],
            viz_live_seen: 0.0,
            ctrl_passthrough: false,
            system_hud: None,
            expanded_panel: ExpandedPanel::Media,
            focus_total_secs: focus_secs,
            focus_rem_secs: focus_secs,
            focus_running: false,
            focus_last_tick: Instant::now(),
            idle_measured_w: 170.0,
            idle_width_sig: 0,
            idle_metrics: IdleTextMetrics::default(),
            display_pos_secs: 0.0,
            last_pos_tick: Instant::now(),
            smtc_anchor: None,
            seek_hold_until: None,
            lyric_line_idx: None,
            lyric_cur_text: String::new(),
            lyric_prev_text: String::new(),
            lyric_is_real: false,
            lyric_anim: 1.0,
            lyric_line_started_at: Instant::now(),
            lyric_cur_w: 0.0,
            lyric_prev_w: 0.0,
            lyric_prev_scroll_px: 0.0,
            lyric_overflow_px: 0.0,
            lyric_scroll_px: 0.0,
            lyric_pill_measured_w: 280.0,
            lyric_pill_w_sig: 0,
            lyric_prev_sublines: 1,
            lyric_active_sublines: 1,
            lyric_next_sublines: 1,
            lyric_cache_prev2: WrappedBlock::default(),
            lyric_cache_prev: WrappedBlock::default(),
            lyric_cache_cur: WrappedBlock::default(),
            lyric_cache_next: WrappedBlock::default(),
            lyric_cache_prev_anim: WrappedBlock::default(),
            lyric_fixed_col_w: 0.0,
            lyric_fixed_h: 0.0,
            lyric_fixed_song_key: String::new(),
            title_marquee_secs: 0.0,
            title_has_overflow: false,
            np_badge_w_sig: 0,
            np_badge_w: 0.0,
            np_title_w_sig: 0,
            np_title_w: 0.0,
            np_artist_w_sig: 0,
            np_artist_w: 0.0,
            fb_lyr_w_sig: 0,
            fb_lyr_w: 0.0,
            exp_lyr_sig: 0,
            exp_lyr_prev2: WrappedBlock::default(),
            exp_lyr_prev: WrappedBlock::default(),
            exp_lyr_prev_big: WrappedBlock::default(),
            exp_lyr_cur: WrappedBlock::default(),
            exp_lyr_cur_small: WrappedBlock::default(),
            exp_lyr_next: WrappedBlock::default(),
            exp_lyr_intro: WrappedBlock::default(),
            mouse_x: -100.0,
            mouse_y: -100.0,
            active_slider: None,
            pending_shelf_row: None,
            focused_field: None,
            edit_buffer: String::new(),
            scroll_y: 0.0,
            jump_row: None,
            redraw: false,
            max_scroll: 0.0,
            settings_search_query: String::new(),
            spotify_connected: crate::spotify_auth::is_connected(),
            spotify_uri_copied_until: None,
            edge_reveal_until: None,
            lyrics_stage_hold_until: None,
            track_switch_hold_until: None,
            top_strip_hovered: false,
            search_open: false,
            search_tab: SearchTab::Recent,
            search_target: crate::search::SearchTarget::Auto,
            search_query: String::new(),
            search_loading: false,
            search_debounce_at: None,
            search_results: Vec::new(),
            bridge_queue: Vec::new(),
            bridge_queue_source: String::new(),
            queue_scroll_y: 0.0,
            queue_max_scroll: 0.0,
            recent_tracks: Vec::new(),
            playlist: crate::search::PlaylistState::default(),
            weather: crate::widgets::WeatherInfo::default(),
            control_center: crate::control_center::ControlCenterState::default(),
            cc_last_refresh: None,
            mixer: Vec::new(),
            mixer_last_refresh: None,
            weather_asked_at: None,
            mixer_last_sent: None,
            mixer_hold: None,
            mixer_scroll: 0,
            mixer_list_rect: None,
            dot_drag: None,
            rail: None,
            page_wheel_at: None,
            page_forced: false,
            admin_startup: false,
            admin_startup_busy: false,
            cc_brightness_hold_until: None,
            cc_brightness_set_at: None,
            cc_brightness_last_sent: None,
            cal_year: today.year,
            cal_month: today.month,
            cal_selected: None,
            spotify_liked_local: None,
            was_spotify_track: false,
            shuffle_local: None,
            repeat_local: None,
            live_fps: 0,
            fps_frames: 0,
            fps_last_sample: Instant::now(),
            art_id: 0,
            art: None,
            widgets: Vec::with_capacity(64),
            lyrics_stage_rect: None,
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

    pub fn is_notch_mode(&self) -> bool {
        self.config.island_shape == "notch" && !self.expand_up
    }

    /// True when the compact pill would otherwise fall back to the empty/idle state
    /// (no visible media in idle, no lyric pill, and no right-side compact widgets).
    fn is_idle_brand_pill(&self) -> bool {
        !(self.config.show_media_in_idle && self.media.has_session)
            && !self.is_lyric_pill_active()
            && self.idle_metrics.right_total <= 0.5
    }

    fn is_spotify_active(&self) -> bool {
        self.media.has_session
            && !self.media.is_apple_music
            && (self.was_spotify_track
                || self.media.app_name.eq_ignore_ascii_case("Spotify")
                || self
                    .media
                    .browser_tab_hint
                    .as_ref()
                    .is_some_and(|h| h.is_spotify_web))
    }

    pub fn is_auto_hide_tab_strip_mode(&self) -> bool {
        self.config.auto_hide_edge && self.config.auto_hide_edge_mode != "always"
    }

    pub fn update_top_strip_cursor(
        &mut self,
        on_same_monitor: bool,
        y_from_top_dip: f32,
        in_capsule: bool,
    ) {
        if !self.is_auto_hide_tab_strip_mode() || self.expand_up {
            if self.top_strip_hovered {
                self.top_strip_hovered = false;
                self.dirty = true;
            }
            return;
        }
        const ENTER_DIP: f32 = 48.0;
        const EXIT_DIP: f32 = 58.0;
        let next = if !on_same_monitor || y_from_top_dip < 0.0 {
            false
        } else if self.top_strip_hovered {
            y_from_top_dip <= EXIT_DIP
        } else if self.expanded || self.settings_open || in_capsule {
            false
        } else {
            y_from_top_dip <= ENTER_DIP
        };
        if self.top_strip_hovered != next {
            self.top_strip_hovered = next;
            self.dirty = true;
        }
    }

    /// True when "Auto-Hide at Top Edge" is active and the Island should tuck into a slim edge lip
    /// directly, skipping the compact pill until expanded or woken by a HUD/notification.
    pub fn is_edge_tucked(&self) -> bool {
        self.config.auto_hide_edge
            && !self.expand_up
            && !self.expanded
            && !self.settings_open
            && !self.show_vol_hud()
            && !self.show_system_hud()
            && !self.show_notif_banner()
            && ((self.config.auto_hide_edge_mode == "always"
                && (self.config.hover_to_open || !self.hovered))
                || (self.config.auto_hide_edge_mode != "always" && self.top_strip_hovered))
    }

    /// Interactive hover hit-box: widens along the top monitor edge while tucked AND bridges the
    /// `0..cap.y` top bezel gap while revealed so holding the cursor at the top edge never falls
    /// into a dead zone and oscillates open/closed!
    pub fn hover_hit_rect(&self) -> RectF {
        if self.config.auto_hide_edge && !self.expand_up {
            if self.config.auto_hide_edge_mode != "always" {
                if self.top_strip_hovered && !self.expanded && !self.settings_open {
                    return RectF {
                        x: 0.0,
                        y: 0.0,
                        w: 0.0,
                        h: 0.0,
                    };
                }
                return self.capsule_rect;
            }
            let s = self.config.scale.clamp(0.85, 1.25);
            let edge_min_w = (160.0 * s).min(CANVAS_W);
            let cap = self.capsule_rect;
            let cx = cap.x + cap.w * 0.5;
            if cap.h < 18.0 {
                let w = edge_min_w.max(cap.w + 48.0).min(CANVAS_W);
                let x = (cx - w * 0.5).clamp(0.0, (CANVAS_W - w).max(0.0));
                RectF {
                    x,
                    y: 0.0,
                    w,
                    h: 16.0,
                }
            } else {
                let w = cap.w.max(edge_min_w).min(CANVAS_W);
                let x = (cx - w * 0.5).clamp(0.0, (CANVAS_W - w).max(0.0));
                RectF {
                    x,
                    y: 0.0,
                    w,
                    h: (cap.y + cap.h).max(16.0),
                }
            }
        } else {
            self.capsule_rect
        }
    }

    pub fn capsule_y(&self, h: f32) -> f32 {
        if self.expand_up {
            (CANVAS_H - BOTTOM_PAD - h).max(12.0)
        } else {
            let base_y = if self.is_notch_mode() { 0.0 } else { 12.0 };
            if self.config.auto_hide_edge && h < 22.0 {
                let tuck_t = ((22.0 - h) / 17.5).clamp(0.0, 1.0);
                base_y + (2.0 - base_y) * tuck_t
            } else {
                base_y
            }
        }
    }

    pub fn is_bluetooth_output_active(&self) -> bool {
        self.audio_devices
            .iter()
            .any(|d| d.is_default && d.is_bluetooth)
    }

    pub fn active_song_offset_key(&self) -> Option<String> {
        if let Some(vid) = self
            .media
            .browser_tab_hint
            .as_ref()
            .and_then(|h| h.video_id.as_deref())
            .filter(|v| v.len() == 11)
        {
            return Some(format!("yt:{vid}"));
        }
        let title = self.media.title.trim();
        if title.is_empty() {
            return None;
        }
        Some(format!(
            "{}|{}",
            title.to_lowercase(),
            self.media.artist.trim().to_lowercase()
        ))
    }

    pub fn current_song_offset(&self) -> f32 {
        if self.config.song_lyrics_offsets.is_empty() {
            return 0.0;
        }
        if let Some(vid) = self
            .media
            .browser_tab_hint
            .as_ref()
            .and_then(|h| h.video_id.as_deref())
            .filter(|v| v.len() == 11)
        {
            let mut buf = [0u8; 14];
            buf[..3].copy_from_slice(b"yt:");
            buf[3..14].copy_from_slice(vid.as_bytes());
            if let Ok(key) = std::str::from_utf8(&buf) {
                return self
                    .config
                    .song_lyrics_offsets
                    .get(key)
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(-60.0, 60.0);
            }
        }
        let title = self.media.title.trim();
        if title.is_empty() {
            return 0.0;
        }
        let artist = self.media.artist.trim();
        if title.is_ascii() && artist.is_ascii() && title.len() + 1 + artist.len() <= 256 {
            let mut buf = [0u8; 256];
            let mut n = 0usize;
            for &b in title.as_bytes() {
                buf[n] = b.to_ascii_lowercase();
                n += 1;
            }
            buf[n] = b'|';
            n += 1;
            for &b in artist.as_bytes() {
                buf[n] = b.to_ascii_lowercase();
                n += 1;
            }
            if let Ok(key) = std::str::from_utf8(&buf[..n]) {
                return self
                    .config
                    .song_lyrics_offsets
                    .get(key)
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(-60.0, 60.0);
            }
        }
        self.active_song_offset_key()
            .and_then(|k| self.config.song_lyrics_offsets.get(&k).copied())
            .unwrap_or(0.0)
            .clamp(-60.0, 60.0)
    }

    pub fn effective_lyrics_offset(&self) -> f64 {
        let base = if self.config.auto_bt_lyrics_offset && self.is_bluetooth_output_active() {
            self.config.lyrics_bt_offset_secs as f64
        } else {
            self.config.lyrics_offset_secs as f64
        };
        base + self.current_song_offset() as f64
    }

    pub fn show_system_hud(&self) -> bool {
        !self.expanded
            && !self.show_vol_hud()
            && self
                .system_hud
                .as_ref()
                .map(|(_, until)| Instant::now() < *until)
                .unwrap_or(false)
    }

    /// The screen's brightness was seen to change. Shows the HUD for outside changes (brightness
    /// keys, Windows settings) but not for our own: the screen steps through levels and settles
    /// on the nearest one it supports, so it rarely matches the slider right away.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn on_brightness_polled(&mut self, pct: u8) {
        let slider_in_view =
            self.show_now_playing() && self.expanded_panel == ExpandedPanel::ControlCenter;
        let settling = self
            .cc_brightness_set_at
            .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(2500));
        if !slider_in_view && !settling {
            self.on_system_hud(SystemHudKind::Brightness(pct));
        }
    }

    pub fn on_system_hud(&mut self, kind: SystemHudKind) {
        if !self.config.show_system_huds && !matches!(kind, SystemHudKind::FocusComplete) {
            return;
        }
        let dur_ms = match kind {
            SystemHudKind::FocusComplete
            | SystemHudKind::DeviceConnected(_)
            | SystemHudKind::DeviceDisconnected(_) => 2400,
            SystemHudKind::CapsLock(_)
            | SystemHudKind::NumLock(_)
            | SystemHudKind::Brightness(_) => 1500,
        };
        self.system_hud = Some((
            kind,
            Instant::now() + std::time::Duration::from_millis(dur_ms),
        ));
        self.dirty = true;
    }

    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn on_external_drag_hover(&mut self) {
        if self.settings_open
            || self.pending_shelf_row.is_some()
            || (self.expanded && self.expanded_panel == ExpandedPanel::Shelf)
        {
            return;
        }
        self.hover_open_at = None;
        self.collapse_at = None;
        self.volume_hud_until = None;
        self.expanded = true;
        self.audio_picker_open = false;
        self.expanded_panel = ExpandedPanel::Shelf;
        self.page_forced = true;
        self.dirty = true;
    }

    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn on_files_dropped(&mut self, paths: Vec<String>) -> Vec<UiEffect> {
        let mut valid_count = 0usize;
        let mut changed = false;
        for path in paths {
            let trimmed = path.trim();
            if trimmed.is_empty() {
                continue;
            }
            valid_count += 1;
            let exists = self
                .config
                .pinned_files
                .iter()
                .any(|p| p.eq_ignore_ascii_case(trimmed));
            if !exists {
                self.config.pinned_files.insert(0, trimmed.to_string());
                if self.config.pinned_files.len() > 12 {
                    self.config.pinned_files.truncate(12);
                }
                changed = true;
            }
        }
        if valid_count == 0 {
            return Vec::new();
        }
        self.hover_open_at = None;
        self.expanded = true;
        self.settings_open = false;
        self.zodiac_page_open = false;
        self.audio_picker_open = false;
        self.expanded_panel = ExpandedPanel::Shelf;
        self.page_forced = true;
        // If Explorer drag capture prevented hover tracking (or cursor left on drop), schedule a
        // graceful auto-collapse so the File Shelf NEVER gets permanently stuck expanded!
        if !self.hovered {
            self.collapse_at = Some(Instant::now() + std::time::Duration::from_millis(3500));
        } else {
            self.collapse_at = None;
        }
        self.dirty = true;
        if changed {
            vec![UiEffect::SaveConfig]
        } else {
            Vec::new()
        }
    }

    pub fn telemetry_sensor_mask(&self) -> u8 {
        if self.show_now_playing() && self.expanded_panel == ExpandedPanel::Perf {
            return crate::telemetry::MASK_ALL;
        }
        if !self.config.show_sys_stats {
            return 0;
        }
        let mut mask = 0u8;
        if self.config.telemetry_cpu_pct {
            mask |= crate::telemetry::BIT_CPU_PCT;
        }
        if self.config.telemetry_cpu_temp {
            mask |= crate::telemetry::BIT_CPU_TEMP;
        }
        if self.config.telemetry_ram_pct {
            mask |= crate::telemetry::BIT_RAM_PCT;
        }
        if self.config.telemetry_gpu_pct {
            mask |= crate::telemetry::BIT_GPU_PCT;
        }
        if self.config.telemetry_gpu_temp {
            mask |= crate::telemetry::BIT_GPU_TEMP;
        }
        mask
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn wants_live_sys_stats(&self) -> bool {
        self.telemetry_sensor_mask() != 0
    }

    fn show_media_telemetry_row(&self) -> bool {
        self.config.show_sys_stats
            && self.config.any_telemetry_metric_enabled()
            && !self.audio_picker_open
            && !self.notif_center_open
            && !self.search_open
    }

    pub fn wants_live_spectrum(&self) -> bool {
        self.media.has_session
            && self.media.is_playing
            && !self.is_edge_tucked()
            && self.config.visualizer_style != "classic"
            && ((self.show_now_playing() && self.expanded_panel == ExpandedPanel::Media)
                || (!self.expanded
                    && !self.show_vol_hud()
                    && !self.show_system_hud()
                    && !self.show_notif_banner()
                    && self.config.show_media_in_idle
                    && !self.is_lyric_pill_active()))
    }

    fn karaoke_progress(&self) -> f32 {
        let Some(idx) = self.lyric_line_idx else {
            return 1.0;
        };
        let Some(cur_line) = self.lyrics.lines.get(idx) else {
            return 1.0;
        };
        let next_time = self
            .lyrics
            .lines
            .iter()
            .skip(idx + 1)
            .find(|l| !l.text.trim().is_empty())
            .map(|l| l.time_secs)
            .unwrap_or(cur_line.time_secs + 4.0);
        let span = (next_time - cur_line.time_secs).clamp(1.0, 12.0);
        let eff_pos = (self.display_pos_secs
            - (crate::lyrics::BASE_LYRIC_DELAY_SECS + self.effective_lyrics_offset()))
        .max(0.0);
        ((eff_pos - cur_line.time_secs) / span).clamp(0.0, 1.0) as f32
    }

    fn is_taskbar_docked(&self) -> bool {
        self.config.dock_position == "taskbar-left"
    }

    fn compact_pill_h(&self, scale: f32) -> f32 {
        if self.is_taskbar_docked() {
            36.0 * scale
        } else {
            38.0 * scale
        }
    }

    pub fn set_anchor(&mut self, expand_up: bool, anchor_align: u8) {
        self.expand_up = expand_up;
        if expand_up {
            self.top_strip_hovered = false;
        }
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

    pub fn show_notif_banner(&self) -> bool {
        !self.expanded
            && !self.show_vol_hud()
            && !self.show_system_hud()
            && self.active_notif.is_some()
            && self
                .notif_until
                .map(|t| Instant::now() < t || self.hovered)
                .unwrap_or(false)
    }

    pub fn unread_notif_count(&self) -> usize {
        self.notif_history.iter().filter(|e| !e.read).count()
    }

    pub fn on_bridge_queue_update(
        &mut self,
        source: String,
        queue: Vec<crate::browser_bridge::BridgeQueueItem>,
    ) {
        if self.bridge_queue == queue && self.bridge_queue_source == source {
            return;
        }
        self.bridge_queue_source = source;
        self.bridge_queue = queue;
        if self.bridge_queue.is_empty() {
            self.queue_scroll_y = 0.0;
            self.queue_max_scroll = 0.0;
        }
        self.dirty = true;
    }

    pub fn on_notification(&mut self, banner: NotifBanner) {
        if !self.config.show_notifications {
            return;
        }
        let now = Instant::now();
        self.notif_history.retain(|e| {
            !(e.banner.app_name == banner.app_name
                && e.banner.title == banner.title
                && e.banner.body == banner.body)
        });
        self.notif_history.insert(
            0,
            NotifEntry {
                banner: banner.clone(),
                received_at: now,
                read: self.notif_center_open,
            },
        );
        self.notif_history.truncate(20);
        let dur_ms = self.config.notif_duration_ms.clamp(2000, 15000) as u64;
        self.active_notif = Some(banner);
        self.notif_until = Some(now + std::time::Duration::from_millis(dur_ms));
        self.dirty = true;
    }

    pub fn show_now_playing(&self) -> bool {
        self.expanded && !self.settings_open
    }

    pub fn show_studio(&self) -> bool {
        self.expanded && self.settings_open
    }

    /// True ONLY when synced lyrics are actually available for the playing track — if no lyrics
    /// are found (e.g. non-music YouTube video, podcast, or 90s preview), automatically hides lyrics
    /// and reverts to the original compact Dynamic Island pill (album art + EQ + clock/widgets)!
    pub fn is_lyric_pill_active(&self) -> bool {
        self.config.show_media_in_idle
            && self.media.is_playing
            && self.has_expanded_lyrics()
    }

    #[inline]
    fn track_key_matches(&self) -> bool {
        let t = self.media.title.trim().as_bytes();
        let a = self.media.artist.trim().as_bytes();
        let tk = self.lyrics.track_key.as_bytes();
        tk.len() == t.len() + 1 + a.len()
            && tk[t.len()] == b'|'
            && &tk[..t.len()] == t
            && &tk[t.len() + 1..] == a
    }

    /// True when the expanded Now Playing card should show the centered 3-line Live Lyrics stage.
    pub fn has_expanded_lyrics(&self) -> bool {
        if !self.config.show_lyrics
            || !self.media.has_session
            || self.media.title.trim().is_empty()
        {
            return false;
        }
        self.lyrics.status == LyricStatus::Ready
            && self.track_key_matches()
            && !self.lyrics.lines.is_empty()
    }

    pub fn should_show_expanded_lyrics_stage(&self) -> bool {
        self.has_expanded_lyrics()
            || (self.config.show_lyrics
                && self.media.has_session
                && !self.media.title.trim().is_empty()
                && self
                    .lyrics_stage_hold_until
                    .is_some_and(|t| Instant::now() < t))
    }

    pub fn on_lyrics_update(&mut self, lyrics: TrackLyrics) {
        if self.media.duration_secs <= 0.0 {
            if let Some(dur) = lyrics.duration_secs {
                if dur > 0.0 {
                    self.media.duration_secs = dur.round();
                }
            }
        }
        if lyrics.status != LyricStatus::Loading {
            self.lyrics_stage_hold_until = None;
        }
        self.lyrics = lyrics;
        self.sync_active_lyric(Instant::now(), 0.0);
        self.dirty = true;
    }

    pub fn on_search_update(&mut self, snap: crate::search::SearchSnapshot) {
        self.search_loading = snap.loading;
        self.search_results = snap.results;
        self.dirty = true;
    }

    fn record_recent_track(&mut self, track: crate::search::SearchTrack) {
        if track.title.trim().is_empty() {
            return;
        }
        let key = track.dedup_key();
        self.recent_tracks.retain(|t| t.dedup_key() != key);
        self.recent_tracks.insert(0, track);
        if self.recent_tracks.len() > 8 {
            self.recent_tracks.truncate(8);
        }
    }

    pub fn on_weather_update(&mut self, weather: crate::widgets::WeatherInfo) {
        self.weather = weather;
        self.dirty = true;
    }

    pub fn on_control_center_update(&mut self, mut state: crate::control_center::ControlCenterState) {
        let hold_bright = matches!(self.active_slider, Some((SliderId::Brightness, ..)))
            || self
                .cc_brightness_hold_until
                .map(|t| Instant::now() < t)
                .unwrap_or(false);
        if hold_bright {
            state.brightness = self.control_center.brightness;
        }
        self.control_center = state;
        self.dirty = true;
    }

    /// All pages in the user's order, hidden ones included.
    fn page_order(&self) -> Vec<ExpandedPanel> {
        let mut out: Vec<ExpandedPanel> = Vec::with_capacity(ExpandedPanel::ALL.len());
        for id in &self.config.page_order {
            if let Some(p) = ExpandedPanel::ALL.into_iter().find(|p| p.id() == id) {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        for (i, p) in ExpandedPanel::ALL.into_iter().enumerate() {
            if !out.contains(&p) {
                // A page newer than the saved order goes after its usual neighbour.
                let after = ExpandedPanel::ALL[..i]
                    .iter()
                    .rev()
                    .find_map(|q| out.iter().position(|o| o == q));
                out.insert(after.map_or(0, |k| k + 1), p);
            }
        }
        out
    }

    fn page_enabled(&self, page: ExpandedPanel) -> bool {
        match page {
            // The main page: notifications, search and the speaker list open on it.
            ExpandedPanel::Media => true,
            ExpandedPanel::ControlCenter => self.config.show_control_center,
            _ => !self.config.hidden_pages.iter().any(|id| id == page.id()),
        }
    }

    /// The pages on the rail, in order. Never empty, since Music is always there.
    fn expanded_panels(&self) -> Vec<ExpandedPanel> {
        let mut pages = self.page_order();
        pages.retain(|p| self.page_enabled(*p));
        pages
    }

    /// Turns a page on or off. Music, the main one, stays on.
    fn toggle_page(&mut self, page: ExpandedPanel) -> bool {
        if page == ExpandedPanel::Media {
            return false;
        }
        let on = self.page_enabled(page);
        if page == ExpandedPanel::ControlCenter {
            self.config.show_control_center = !on;
        } else if on {
            self.config.hidden_pages.push(page.id().to_string());
        } else {
            self.config.hidden_pages.retain(|id| id != page.id());
        }
        true
    }

    /// Moves a page to place `to` among the visible ones. Hidden pages keep their places.
    fn move_page(&mut self, page: ExpandedPanel, to: usize) -> bool {
        let mut visible = self.expanded_panels();
        let Some(from) = visible.iter().position(|p| *p == page) else {
            return false;
        };
        let to = to.min(visible.len() - 1);
        if from == to {
            return false;
        }
        let p = visible.remove(from);
        visible.insert(to, p);
        let mut next = visible.into_iter();
        let mut order = self.page_order();
        for slot in &mut order {
            if self.page_enabled(*slot) {
                if let Some(p) = next.next() {
                    *slot = p;
                }
            }
        }
        self.config.page_order = order.iter().map(|p| p.id().to_string()).collect();
        true
    }

    /// Shows a page and asks for the data it needs.
    fn enter_page(&mut self, page: ExpandedPanel, effects: &mut Vec<UiEffect>) {
        self.expanded_panel = page;
        self.page_forced = false;
        match page {
            ExpandedPanel::Widgets => {
                self.weather_asked_at = Some(Instant::now());
                effects.push(UiEffect::RefreshWeather { force: false });
            }
            ExpandedPanel::ControlCenter => {
                self.cc_last_refresh = Some(Instant::now());
                effects.push(UiEffect::RefreshControlCenter);
            }
            ExpandedPanel::Mixer => {
                self.mixer_scroll = 0;
                self.mixer_last_refresh = Some(Instant::now());
                effects.push(UiEffect::RefreshMixer);
            }
            _ => {}
        }
        self.dirty = true;
    }

    /// Leaves a page that is turned off, unless it is open for a dropped file.
    fn leave_hidden_page(&mut self, effects: &mut Vec<UiEffect>) {
        if !self.expanded {
            self.page_forced = false;
        }
        if self.page_forced {
            return;
        }
        let pages = self.expanded_panels();
        if !pages.contains(&self.expanded_panel) {
            self.enter_page(pages[0], effects);
        }
    }

    /// Follows a held page dot: skims through pages, or moves the page once it is unlocked.
    fn drag_page_dot(&mut self, y: f32, effects: &mut Vec<UiEffect>) {
        let Some(mut d) = self.dot_drag else {
            return;
        };
        d.y = y;
        let dy = y - d.y0;
        if d.mode == DotDragMode::Press {
            if d.at.elapsed() >= DOT_HOLD {
                d.mode = DotDragMode::Reorder;
            } else if dy.abs() > 4.0 {
                d.mode = DotDragMode::Skim;
            }
        }
        let pages = self.expanded_panels();
        // A little past halfway before switching, so it does not flicker on the boundary.
        let at = (d.from as f32 + dy / DOT_STEP).clamp(0.0, pages.len() as f32 - 1.0);
        let cur = pages.iter().position(|p| *p == self.expanded_panel).unwrap_or(d.from);
        let to = if (at - cur as f32).abs() > 0.6 { at.round() as usize } else { cur };
        match d.mode {
            DotDragMode::Press => {}
            DotDragMode::Skim => {
                if pages[to] != self.expanded_panel {
                    self.enter_page(pages[to], effects);
                }
            }
            DotDragMode::Reorder => d.order_changed |= self.move_page(self.expanded_panel, to),
        }
        self.dot_drag = Some(d);
        self.dirty = true;
    }

    /// Where the page rail should come to rest.
    fn rail_target(&self) -> RailAnim {
        let pages = self.expanded_panels();
        let mut t = RailAnim { dots: [0.0; ExpandedPanel::ALL.len()], marker: 0.0, glow: 0.0, offset: 0.0 };
        for (i, p) in pages.iter().enumerate() {
            t.dots[*p as usize] = i as f32;
        }
        t.marker = t.dots[self.expanded_panel as usize];
        if let Some(d) = self.dot_drag {
            if d.mode != DotDragMode::Press {
                // Stick to the cursor between dots too.
                t.marker = (d.from as f32 + (d.y - d.y0) / DOT_STEP)
                    .clamp(0.0, pages.len() as f32 - 1.0);
            }
            t.glow = f32::from(d.mode == DotDragMode::Reorder);
            // Held in place under the cursor while drawing.
            t.offset = self.rail.map_or(0.0, |r| r.offset);
        }
        t
    }

    fn rail_moving(&self) -> bool {
        let Some(r) = self.rail.filter(|_| self.show_now_playing()) else {
            return false;
        };
        let t = self.rail_target();
        (r.marker - t.marker).abs() > 0.01
            || (r.glow - t.glow).abs() > 0.01
            || (r.offset - t.offset).abs() > 0.1
            || r.dots.iter().zip(t.dots).any(|(a, b)| (a - b).abs() > 0.01)
    }

    fn step_rail(&mut self, dt: f32) {
        let t = self.rail_target();
        let r = match self.rail {
            Some(r) if self.show_now_playing() && !self.config.reduce_motion => r,
            _ => {
                self.rail = Some(t);
                return;
            }
        };
        let speed = self.config.animation_speed.clamp(0.3, 2.0);
        let ease = |from: f32, to: f32, rate: f32, snap: f32| {
            let v = from + (to - from) * (1.0 - (-rate * dt).exp());
            if (v - to).abs() <= snap { to } else { v }
        };
        let dragged = self.dot_drag.is_some_and(|d| d.mode != DotDragMode::Press);
        // Under the hand it only smooths out the steps between mouse reports.
        let follow = if dragged { 45.0 } else { 16.0 * speed };
        let mut next = t;
        next.marker = ease(r.marker, t.marker, follow, 0.01);
        next.glow = ease(r.glow, t.glow, 14.0 * speed, 0.01);
        next.offset = ease(r.offset, t.offset, 12.0 * speed, 0.1);
        for (n, from) in next.dots.iter_mut().zip(r.dots) {
            *n = ease(from, *n, 16.0 * speed, 0.01);
        }
        self.rail = Some(next);
    }

    /// New list from the mixer worker. Keeps the user's own value while they are changing it.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn on_mixer_update(&mut self, mut apps: Vec<crate::mixer::MixerApp>) {
        let held = match self.active_slider {
            Some((SliderId::Mixer(id), ..)) => Some(id),
            _ => self.mixer_hold.filter(|(_, t)| Instant::now() < *t).map(|(id, _)| id),
        };
        if let Some(mine) = held.and_then(|id| self.mixer.iter().find(|a| a.id == id)) {
            if let Some(a) = apps.iter_mut().find(|a| a.id == mine.id) {
                a.level = mine.level;
                a.muted = mine.muted;
            }
        }
        self.mixer = apps;
        self.mixer_scroll = self.mixer_scroll.min(self.mixer_max_scroll());
        self.dirty = true;
    }

    fn mixer_max_scroll(&self) -> usize {
        (self.mixer.len() + 1).saturating_sub(MIXER_MAX_ROWS)
    }

    fn set_mixer_level(&mut self, id: u64, level: u32, send: bool, effects: &mut Vec<UiEffect>) {
        let now = Instant::now();
        let Some(app) = self.mixer.iter_mut().find(|a| a.id == id) else {
            return;
        };
        app.level = level.min(100);
        if level > 0 {
            app.muted = false;
        }
        self.mixer_hold = Some((id, now + std::time::Duration::from_millis(1200)));
        let due = self
            .mixer_last_sent
            .is_none_or(|t| now.duration_since(t) >= std::time::Duration::from_millis(35));
        if send || due {
            self.mixer_last_sent = Some(now);
            effects.push(UiEffect::SetMixerLevel(id, level.min(100)));
        }
        self.dirty = true;
    }

    /// The user is holding a slider or a page dot.
    pub fn dragging(&self) -> bool {
        self.active_slider.is_some() || self.dot_drag.is_some()
    }

    fn lyric_fallback_text(&self) -> String {
        let title = self.media.title.trim();
        format!("\u{266A}  {title}")
    }

    fn lyric_text_align(&self) -> TextAlign {
        match self.config.lyrics_align.as_str() {
            "left" => TextAlign::Left,
            "right" => TextAlign::Right,
            _ => TextAlign::Center,
        }
    }

    fn sync_active_lyric(&mut self, now: Instant, dt: f32) {
        let want_lyrics =
            self.is_lyric_pill_active() || (self.show_now_playing() && self.has_expanded_lyrics());
        if !want_lyrics {
            return;
        }
        let offset = self.effective_lyrics_offset();
        let matched = self.lyrics.status == LyricStatus::Ready && self.track_key_matches();
        let (next_idx, next_real_line): (Option<usize>, Option<&str>) = if matched {
            match self.lyrics.line_at(self.display_pos_secs, offset).0 {
                Some((idx, line)) => (Some(idx), Some(line)),
                None => (None, None),
            }
        } else {
            (None, None)
        };
        let is_real = next_real_line.is_some();
        let text_changed = if let Some(line) = next_real_line {
            self.lyric_cur_text != line
        } else {
            let title = self.media.title.trim();
            match self.lyric_cur_text.strip_prefix("\u{266A}  ") {
                Some(rest) => rest != title,
                None => true,
            }
        };

        if next_idx != self.lyric_line_idx || text_changed || is_real != self.lyric_is_real {
            let next_text = match next_real_line {
                Some(line) => line.to_string(),
                None => self.lyric_fallback_text(),
            };
            if !self.lyric_cur_text.is_empty() && next_text != self.lyric_cur_text {
                self.lyric_prev_text = std::mem::take(&mut self.lyric_cur_text);
                self.lyric_prev_w = self.lyric_cur_w;
                self.lyric_prev_scroll_px = self.lyric_scroll_px;
            }
            self.lyric_line_idx = next_idx;
            self.lyric_cur_text = next_text;
            self.lyric_is_real = is_real;
            let instant_1line = !self.expanded
                && self.config.lyrics_idle_lines.clamp(1, 3) == 1
                && self.config.lyrics_transition == "none";
            self.lyric_anim =
                if self.config.reduce_motion || instant_1line || self.lyric_prev_text.is_empty() {
                    1.0
                } else {
                    0.0
                };
            self.lyric_line_started_at = now;
            self.lyric_cur_w = 0.0;
            self.lyric_prev_w = 0.0;
            self.lyric_prev_scroll_px = 0.0;
            self.lyric_overflow_px = 0.0;
            self.lyric_scroll_px = 0.0;
            self.dirty = true;
        } else if dt > 0.0 && now.duration_since(self.lyric_line_started_at).as_micros() > 500 {
            if self.lyric_anim < 1.0 {
                if self.config.reduce_motion {
                    self.lyric_anim = 1.0;
                } else {
                    // Lines travel further in the expanded panel, so they get a little longer.
                    let base = if self.expanded { 2.1 } else { 3.1 };
                    let speed = base * self.config.lyrics_transition_speed.clamp(0.3, 2.5);
                    self.lyric_anim = (self.lyric_anim + dt * speed).min(1.0);
                }
                self.dirty = true;
            }
            if self.lyric_overflow_px > 0.5
                && now.duration_since(self.lyric_line_started_at).as_secs_f32() > 0.65
                && self.lyric_scroll_px < self.lyric_overflow_px
            {
                let s = self.config.scale.clamp(0.85, 1.25);
                self.lyric_scroll_px =
                    (self.lyric_scroll_px + dt * 32.0 * s).min(self.lyric_overflow_px);
                self.dirty = true;
            }
        }
    }

    fn expanded_lyrics_stage_h(&self, scale: f32) -> f32 {
        let mul = self.config.lyrics_expanded_font_scale.clamp(0.80, 1.80);
        (124.0 * scale * (1.0 + (mul - 1.0).max(0.0) * 0.55)).round()
    }

    /// Song title offset from the capsule top: below the toolbar buttons and the source badge.
    fn media_title_off(scale: f32) -> f32 {
        let btn_bottom = (11.0 * scale).round() + (25.0 * scale).clamp(22.0, 28.0).round();
        (btn_bottom + 4.0 * scale).max(MEDIA_PAD_Y * scale + 26.0)
    }

    /// Lyrics stage offset from the capsule top. The title and artist rows have a fixed pixel
    /// height, so at small Island scales the stage has to start lower than `82 * scale`.
    fn lyrics_stage_off(scale: f32) -> f32 {
        let artist_bottom = Self::media_title_off(scale) + MEDIA_ARTIST_DY + MEDIA_ARTIST_H;
        (82.0 * scale).max(artist_bottom + 8.0)
    }

    fn expanded_lyrics_extra_h(&self, scale: f32) -> f32 {
        let pushed_down = Self::lyrics_stage_off(scale) - 82.0 * scale;
        self.expanded_lyrics_stage_h(scale) + 8.0 * scale + pushed_down
    }

    fn media_base_height(&self, scale: f32) -> f32 {
        let lyrics_extra = if self.should_show_expanded_lyrics_stage() {
            self.expanded_lyrics_extra_h(scale)
        } else {
            0.0
        };
        // align base height with bottom play button (radius 17)
        Self::media_ctrl_off(scale) + 17.0 + (14.0 * scale).max(14.0) + lyrics_extra
    }

    /// Centre of the media button row. The buttons keep a fixed pixel size, so small Island
    /// scales need more room under the seek bar (centred at `86 * scale + 10`).
    fn media_ctrl_off(scale: f32) -> f32 {
        (131.0 * scale).max(86.0 * scale + 10.0 + 34.0)
    }

    pub fn target_size(&self) -> (f32, f32, f32) {
        let scale = self.config.scale.clamp(0.85, 1.25);
        let (w, h, r) = if self.show_studio() {
            // Keep Studio at crisp 1.0x so controls never shrink or clip
            (536.0, 412.0, 26.0)
        } else if self.show_now_playing() {
            let w = (444.0 * scale).min(CANVAS_W - 16.0);
            let h = match self.expanded_panel {
                ExpandedPanel::ControlCenter => 194.0 * scale,
                ExpandedPanel::Mixer => {
                    let rows = (self.mixer.len() + 1).clamp(2, MIXER_MAX_ROWS) as f32;
                    // Header, list padding and bottom margin around the rows.
                    (74.0 + rows * MIXER_ROW_H) * scale
                }
                ExpandedPanel::Widgets => {
                    // Text keeps its size at small scales, so the cards need a minimum.
                    let around = 33.0 * scale + (25.0 * scale).clamp(22.0, 28.0).round();
                    (218.0 * scale).max(around + WIDGET_CARD_H)
                }
                ExpandedPanel::Focus => 184.0 * scale,
                ExpandedPanel::Perf => 182.0 * scale,
                ExpandedPanel::Shelf => {
                    if self.config.pinned_files.is_empty() {
                        168.0 * scale
                    } else {
                        let rows = self.config.pinned_files.len().clamp(1, 5) as f32;
                        (116.0 + rows * 34.0).max(168.0) * scale
                    }
                }
                ExpandedPanel::Media => {
                    let base_h = self.media_base_height(scale);
                    let picker_extra = if self.audio_picker_open {
                        let count = self.audio_devices.len().clamp(1, 5) as f32;
                        34.0 + count * 34.0 + 10.0
                    } else if self.notif_center_open {
                        let rows = self.notif_history.len().clamp(1, 5) as f32;
                        34.0 + rows * 40.0 + 8.0
                    } else if self.search_open {
                        let rows = if !self.search_query.trim().is_empty() {
                            self.search_results.len().clamp(1, 5)
                        } else if self.search_tab == SearchTab::UpNext {
                            self.bridge_queue.len().clamp(1, 6)
                        } else if self.search_tab == SearchTab::Playlist {
                            self.playlist.items.len().clamp(1, 5)
                        } else {
                            self.recent_tracks.len().clamp(1, 5)
                        } as f32;
                        72.0 + rows * 26.0
                    } else if self.show_media_telemetry_row() {
                        (21.0 * scale).round().max(18.0) + 10.0 * scale
                    } else {
                        0.0
                    };
                    base_h + picker_extra
                }
            };
            (w, h.min(CANVAS_H - 16.0), 26.0 * scale)
        } else if self.show_vol_hud() {
            (
                (288.0 * scale).min(CANVAS_W - 16.0),
                (46.0 * scale).min(CANVAS_H - 16.0),
                23.0 * scale,
            )
        } else if self.show_system_hud() {
            (
                (276.0 * scale).min(CANVAS_W - 16.0),
                (44.0 * scale).min(CANVAS_H - 16.0),
                22.0 * scale,
            )
        } else if self.show_notif_banner() {
            (
                (376.0 * scale).min(CANVAS_W - 16.0),
                (72.0 * scale).min(CANVAS_H - 16.0),
                24.0 * scale,
            )
        } else if self.is_edge_tucked() {
            ((68.0 * scale).round(), 4.5, 2.25)
        } else if self.is_lyric_pill_active() {
            // Uniform Spotify-style compact column width: normal/long lyric sentences wrap into
            // 1, 2, or 3 balanced sub-lines with generous breathing room between sentences 1 / 2 / 3!
            let eff_fscale = self.config.font_scale.clamp(0.85, 1.35) * scale;
            let active_lh = (12.8 * eff_fscale * 1.26).max(15.5 * scale);
            let sub_lh = (11.0 * eff_fscale * 1.26).max(14.0 * scale);
            let sentence_gap = 7.5 * scale;

            let lines = if self.has_expanded_lyrics() && self.lyric_is_real {
                self.config.lyrics_idle_lines.clamp(1, 3)
            } else {
                1
            };
            let (h, r) = if self.has_expanded_lyrics() && self.lyric_is_real {
                if !self.config.lyrics_dynamic_width && self.lyric_fixed_h > 20.0 {
                    let rad = if lines >= 2 { 16.0 * scale } else { 18.0 * scale };
                    (self.lyric_fixed_h.round(), rad)
                } else {
                    let a_n = self.lyric_active_sublines.clamp(1, 4) as f32;
                    let n_n = self.lyric_next_sublines.clamp(1, 4) as f32;
                    let p_n = self.lyric_prev_sublines.clamp(1, 4) as f32;
                    let active_h = (active_lh * a_n).max(16.5 * scale);
                    let next_h = (sub_lh * n_n).max(14.0 * scale);
                    let prev_h = (sub_lh * p_n).max(14.0 * scale);
                    match lines {
                        3 => (
                            (prev_h
                                + sentence_gap
                                + active_h
                                + sentence_gap
                                + next_h
                                + 28.0 * scale)
                                .round(),
                            16.0 * scale,
                        ),
                        2 => (
                            (active_h + sentence_gap + next_h + 26.0 * scale).round(),
                            16.0 * scale,
                        ),
                        _ => {
                            let min_h = self.compact_pill_h(scale);
                            let pad_v = if a_n >= 2.0 {
                                22.0 * scale
                            } else if self.is_taskbar_docked() {
                                16.0 * scale
                            } else {
                                18.0 * scale
                            };
                            let h = (active_h + pad_v).max(min_h).round();
                            (h, (h * 0.5).min(20.0 * scale))
                        }
                    }
                }
            } else {
                let h = self.compact_pill_h(scale).round();
                (h, h * 0.5)
            };
            let cap_w = (if self.config.lyrics_show_icon {
                480.0 * scale
            } else {
                460.0 * scale
            })
            .min(CANVAS_W - 24.0);
            (
                self.lyric_pill_measured_w
                    .clamp(150.0 * scale, cap_w),
                h.min(CANVAS_H - 20.0),
                r,
            )
        } else if self.is_idle_brand_pill() {
            let h = self.compact_pill_h(scale).round();
            (h, h, h * 0.5)
        } else {
            // idle_measured_w already includes exact `scale`!
            let h = self.compact_pill_h(scale).round();
            (self.idle_measured_w.clamp(h, 420.0), h, h * 0.5)
        };
        if !self.expanded
            && self.hovered
            && !self.is_edge_tucked()
            && !self.show_vol_hud()
            && !self.show_system_hud()
            && !self.show_notif_banner()
            && self.config.hover_to_open
            && !self.config.reduce_motion
        {
            (
                (w + 10.0 * scale).min(CANVAS_W - 16.0),
                (h + 3.0 * scale).min(CANVAS_H - 16.0),
                r + 1.5 * scale,
            )
        } else {
            (w, h, r)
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
        (self.cur_w - tw).abs() > 0.15
            || (self.cur_h - th).abs() > 0.15
            || (self.cur_r - tr).abs() > 0.12
            || (self.cur_x - tx).abs() > 0.15
            || self.vel_w.abs() > 4.0
            || self.vel_h.abs() > 4.0
            || self.vel_r.abs() > 4.0
            || self.vel_x.abs() > 4.0
    }

    /// Returns true ONLY when pixels actually change every frame (springs, live EQ, lyric transitions, FPS overlay, blinking caret).
    /// Static deadline timers (Volume HUD, notification banner, hover/collapse delay, steady lyric lines, idle trim) do NOT spin the GPU!
    pub fn is_animating(&self) -> bool {
        let edge_tucked = self.is_edge_tucked();
        let lyric_mode = !self.expanded && !edge_tucked && self.is_lyric_pill_active();
        let eq_active = self.media.has_session
            && self.media.is_playing
            && !edge_tucked
            && ((self.show_now_playing() && self.expanded_panel == ExpandedPanel::Media)
                || (!self.expanded
                    && !self.show_vol_hud()
                    && !self.show_system_hud()
                    && !self.show_notif_banner()
                    && self.config.show_media_in_idle
                    && !lyric_mode));

        let karaoke_active = lyric_mode
            && self.lyric_is_real
            && self.media.is_playing
            && self.config.lyrics_idle_lines.clamp(1, 3) == 1
            && self.config.lyrics_transition == "karaoke";

        let wavy_active = self.show_now_playing()
            && self.expanded_panel == ExpandedPanel::Media
            && self.media.has_session
            && self.media.is_playing
            && self.config.progress_style == "wavy";

        let lyric_animating = (lyric_mode
            && (self.lyric_anim < 0.999
                || (self.lyric_overflow_px > 0.5
                    && self.lyric_scroll_px + 0.25 < self.lyric_overflow_px
                    && Instant::now()
                        .duration_since(self.lyric_line_started_at)
                        .as_secs_f32()
                        >= 0.65)))
            || (self.show_now_playing()
                && self.expanded_panel == ExpandedPanel::Media
                && self.has_expanded_lyrics()
                && self.lyric_anim < 0.999);

        let title_marquee_active = self.config.title_marquee
            && ((self.show_now_playing()
                && self.expanded_panel == ExpandedPanel::Media
                && self.media.is_playing
                && self.title_has_overflow)
                || (lyric_mode && !self.lyric_is_real && self.lyric_overflow_px > 0.5));

        self.is_spring_moving()
            || self.rail_moving()
            || eq_active
            || karaoke_active
            || wavy_active
            || lyric_animating
            || title_marquee_active
            || self.focused_field.is_some()
    }

    /// Returns the exact microseconds until the earliest one-shot UI deadline expires so the main loop
    /// can sleep completely in kernel (0 GPU frames, 0% CPU) instead of redrawing static frames!
    /// When a weather page left open should ask again, so its hours do not go stale.
    fn weather_refresh_at(&self) -> Option<Instant> {
        (self.show_now_playing() && self.expanded_panel == ExpandedPanel::Widgets)
            .then_some(self.weather_asked_at?)
            .map(|t| t + std::time::Duration::from_secs(31 * 60))
    }

    /// When the open volume page should next look for new apps and outside changes.
    fn mixer_refresh_at(&self) -> Option<Instant> {
        (self.show_now_playing() && self.expanded_panel == ExpandedPanel::Mixer).then(|| {
            self.mixer_last_refresh
                .map_or_else(Instant::now, |t| t + std::time::Duration::from_secs(1))
        })
    }

    pub fn next_deadline_us(&self) -> Option<u64> {
        let now = Instant::now();
        let mut soonest: Option<Instant> = None;
        let mut consider = |opt: Option<Instant>| {
            if let Some(t) = opt {
                soonest = Some(match soonest {
                    Some(cur) => cur.min(t),
                    None => t,
                });
            }
        };
        consider(self.hover_open_at);
        consider(self.mixer_refresh_at());
        consider(self.weather_refresh_at());
        if let Some(d) = self.dot_drag.filter(|d| d.mode == DotDragMode::Press) {
            consider(Some(d.at + DOT_HOLD));
        }
        consider(self.collapse_at);
        consider(self.edge_reveal_until);
        consider(self.lyrics_stage_hold_until);
        consider(self.track_switch_hold_until);
        consider(self.volume_hud_until);
        consider(self.system_hud.as_ref().map(|(_, t)| *t));
        if self.focus_running {
            consider(Some(self.focus_last_tick + std::time::Duration::from_secs(1)));
        }
        if !self.hovered {
            consider(self.notif_until);
        }
        consider(self.idle_trim_at);
        consider(self.search_debounce_at);

        // Schedule exact zero-CPU wakeup for the next synced lyric sentence (or marquee start)!
        if !self.expanded && self.is_lyric_pill_active() {
            if self.lyrics.status == LyricStatus::Ready && self.track_key_matches() {
                let offset = self.effective_lyrics_offset();
                let rate = self.media.effective_rate();
                let elapsed = now.duration_since(self.last_pos_tick).as_secs_f64();
                let est_pos = self.estimate_pos_at(now, elapsed, rate);
                let (cur_at_est, next_t) = self.lyrics.line_at(est_pos, offset);
                let est_idx = cur_at_est.map(|(i, _)| i);
                if est_idx != self.lyric_line_idx {
                    // Line boundary already crossed -> trigger immediate deadline_due wakeup!
                    consider(Some(now));
                } else if let Some(nt) = next_t {
                    let delta = (nt - est_pos) / rate;
                    if delta <= 0.002 {
                        consider(Some(now));
                    } else {
                        consider(Some(
                            now + std::time::Duration::from_micros((delta * 1_000_000.0) as u64),
                        ));
                    }
                }
            }
            if self.lyric_overflow_px > 0.5 && self.lyric_scroll_px < 0.1 {
                consider(Some(
                    self.lyric_line_started_at + std::time::Duration::from_millis(650),
                ));
            }
        }

        // If the FPS counter is visible and still displays a non-zero value from a recently
        // completed animation, schedule a single one-shot wake at +900ms to drop it cleanly to 0Hz
        // and then sleep at 0% CPU.
        if (self.config.show_fps_overlay || self.show_studio()) && self.live_fps > 0 {
            consider(Some(
                self.fps_last_sample + std::time::Duration::from_millis(900),
            ));
        }

        soonest.map(|t| {
            if t <= now {
                500
            } else {
                (t.duration_since(now).as_micros() as u64).max(500)
            }
        })
    }

    /// Returns desired frame interval in microseconds for continuous animations only:
    /// - Caps collapsed lyric transitions and Auto springs to 120Hz unless the user explicitly
    ///   selects higher `target_fps` or `uncap_fps` (never forces spin just for `show_fps_overlay`!)
    /// - 20Hz/30Hz when ONLY tiny EQ bars are moving, 4Hz for blinking caret (near-0% GPU/CPU!)
    pub fn desired_frame_us(&self, effective_hz: u32) -> u64 {
        let explicit_high_hz = self.config.target_fps > 0 || self.config.uncap_fps;
        let full_us = (1_000_000 / effective_hz.clamp(30, 500) as u64).max(1800);
        let auto_spring_us = if explicit_high_hz {
            full_us
        } else {
            full_us.max(8_333) // Cap Auto springs at 120Hz (half GPU frames on 240Hz panels!)
        };
        let lyric_trans_us = if explicit_high_hz {
            full_us
        } else {
            full_us.max(8_333) // 120Hz exact 1/2 VSync lock on 240Hz monitors -> zero beat judder, half GPU!
        };

        if self.dragging() {
            full_us
        } else if !self.expanded
            && self.is_lyric_pill_active()
            && (self.lyric_anim < 0.999 || self.is_spring_moving())
        {
            lyric_trans_us
        } else if self.is_spring_moving() || self.rail_moving() {
            auto_spring_us
        } else if self.show_now_playing() && self.has_expanded_lyrics() && self.lyric_anim < 0.999
        {
            lyric_trans_us
        } else if (!self.expanded
            && self.is_lyric_pill_active()
            && self.lyric_overflow_px > 0.5)
            || (self.show_now_playing()
                && self.expanded_panel == ExpandedPanel::Media
                && self.media.is_playing
                && self.title_has_overflow)
        {
            16_666 // 60Hz silky horizontal marquee scroll (long titles/artists or fallback title)
        } else if self.media.has_session && self.media.is_playing {
            if self.expanded {
                if self.wants_live_spectrum() {
                    25_000 // 40Hz crisp live WASAPI FFT visualizer & wavy progress
                } else {
                    33_333 // 30Hz smooth EQ/wavy when expanded
                }
            } else if (self.is_lyric_pill_active()
                && self.config.lyrics_idle_lines.clamp(1, 3) == 1
                && self.config.lyrics_transition == "karaoke")
                || self.wants_live_spectrum()
            {
                33_333 // 30Hz silky low-GPU karaoke sweep or live WASAPI spectrum in collapsed pill
            } else {
                50_000 // 20Hz ultra-low-GPU EQ when collapsed pill
            }
        } else {
            // Caret blink only
            250_000
        }
    }

    /// Advances frame-rate-independent damped springs & timers. Returns any side effects.
    /// Predicts the monotonic smoothed lyric playback position at `now`: advances at
    /// `playback_rate`, smoothly eases toward the SMTC anchor without ever stepping backwards
    /// across a lyric boundary, and snaps cleanly on large seeks (>350ms).
    fn estimate_pos_at(&self, now: Instant, elapsed: f64, rate: f64) -> f64 {
        if !self.media.is_playing {
            return self.display_pos_secs;
        }
        let predicted = self.display_pos_secs + elapsed.max(0.0) * rate;
        let next = if let Some((anchor_pos, anchor_at)) = self.smtc_anchor {
            let target = anchor_pos + now.saturating_duration_since(anchor_at).as_secs_f64() * rate;
            let err = target - predicted;
            if err.abs() > 0.35 {
                target
            } else {
                // Frame-rate-independent exponential convergence toward audio anchor, never backwards!
                let gain = (1.0 - (-6.0 * elapsed.max(0.0)).exp()).clamp(0.0, 1.0);
                (predicted + err * gain).max(self.display_pos_secs)
            }
        } else {
            predicted
        };
        if self.media.duration_secs > 0.0 {
            next.min(self.media.duration_secs).max(0.0)
        } else {
            next.max(0.0)
        }
    }

    pub fn tick(&mut self, dt: f32) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        let now = Instant::now();

        // Count live FPS ONLY during continuous animation bursts (demand-driven idle sleep = 0% GPU, not "1 FPS"!)
        let fps_elapsed = now.duration_since(self.fps_last_sample).as_secs_f32();
        if fps_elapsed > 0.85 {
            if self.live_fps != 0 {
                self.live_fps = 0;
                self.dirty = true;
            }
            self.fps_frames = 1;
            self.fps_last_sample = now;
        } else {
            self.fps_frames += 1;
            if fps_elapsed >= 0.45 {
                let next_fps = if self.fps_frames >= 4 {
                    ((self.fps_frames as f32) / fps_elapsed).round() as u32
                } else {
                    0
                };
                if self.live_fps != next_fps {
                    self.live_fps = next_fps;
                    if self.config.show_fps_overlay || self.show_studio() {
                        self.dirty = true;
                    }
                }
                self.fps_frames = 0;
                self.fps_last_sample = now;
            }
        }

        // Hover-to-open timer
        if let Some(deb_at) = self.search_debounce_at {
            if now >= deb_at {
                self.search_debounce_at = None;
                let q = self.search_query.trim().to_string();
                if !q.is_empty() {
                    self.search_loading = true;
                    effects.push(UiEffect::SearchMusic {
                        query: q,
                        target: self.search_target,
                    });
                    self.dirty = true;
                }
            }
        }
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
        self.leave_hidden_page(&mut effects);
        if let Some(d) = &mut self.dot_drag {
            if d.mode == DotDragMode::Press && d.at.elapsed() >= DOT_HOLD {
                d.mode = DotDragMode::Reorder;
                self.dirty = true;
            }
        }
        if self.weather_refresh_at().is_some_and(|t| now >= t) {
            self.weather_asked_at = Some(now);
            effects.push(UiEffect::RefreshWeather { force: false });
        }
        if self.mixer_refresh_at().is_some_and(|t| now >= t) {
            self.mixer_last_refresh = Some(now);
            effects.push(UiEffect::RefreshMixer);
        }
        if self.show_now_playing()
            && self.expanded_panel == ExpandedPanel::ControlCenter
            && !matches!(self.active_slider, Some((SliderId::Brightness, ..)))
            && !self
                .cc_brightness_hold_until
                .map(|t| now < t)
                .unwrap_or(false)
            && !self.control_center.wifi_busy
            && !self.control_center.bluetooth_busy
        {
            let stale = self
                .cc_last_refresh
                .map(|t| now.duration_since(t) >= std::time::Duration::from_secs(3))
                .unwrap_or(true);
            if stale {
                self.cc_last_refresh = Some(now);
                effects.push(UiEffect::RefreshControlCenter);
            }
        }

        // Delayed collapse timer (when instantCollapse is OFF)
        if let Some(col_at) = self.collapse_at {
            if now >= col_at {
                self.collapse_at = None;
                if !self.hovered
                    && !self.config.keep_expanded
                    && !self.dragging()
                    && self.focused_field.is_none()
                {
                    self.expanded = false;
                    self.settings_open = false;
                    self.audio_picker_open = false;
                    self.notif_center_open = false;
                    self.search_open = false;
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

        // Edge auto-hide grace timer expiry -> smoothly tuck back to top edge
        if let Some(until) = self.edge_reveal_until {
            if now >= until {
                self.edge_reveal_until = None;
                self.dirty = true;
            }
        }

        // System HUD auto-dismiss (Caps/NumLock, Brightness, Bluetooth/USB, Focus complete)
        if let Some((_, until)) = self.system_hud {
            if now >= until {
                self.system_hud = None;
                self.dirty = true;
            }
        }

        // Pomodoro Focus Timer (event-driven 1Hz tick — zero GPU spin when idle!)
        if self.focus_running {
            let elapsed_secs = now.duration_since(self.focus_last_tick).as_secs() as u32;
            if elapsed_secs >= 1 {
                self.focus_last_tick += std::time::Duration::from_secs(elapsed_secs as u64);
                self.focus_rem_secs = self.focus_rem_secs.saturating_sub(elapsed_secs);
                self.dirty = true;
                if self.focus_rem_secs == 0 {
                    self.focus_running = false;
                    self.focus_rem_secs = self.focus_total_secs;
                    self.on_system_hud(SystemHudKind::FocusComplete);
                    effects.push(UiEffect::FocusTimerCompleted);
                }
            }
        }

        // Notification banner auto-dismiss (pauses while hovered so user can read/click!)
        if let Some(until) = self.notif_until {
            if !self.hovered && now >= until {
                self.notif_until = None;
                self.active_notif = None;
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

        // Smooth sub-10ms monotonic playback clock (rate-aware + anchor-convergent, zero backward snap!)
        if self.media.is_playing
            && self.active_slider.map(|s| s.0) != Some(SliderId::Seek)
            && self.seek_hold_until.map(|t| now > t).unwrap_or(true)
        {
            let elapsed = now.duration_since(self.last_pos_tick).as_secs_f64();
            if elapsed > 0.0 {
                let rate = self.media.effective_rate();
                self.display_pos_secs = self.estimate_pos_at(now, elapsed, rate);
                self.last_pos_tick = now;
            }
        } else {
            self.last_pos_tick = now;
            // Clear stale anchor while paused or seeking so resuming NEVER adds paused wall time!
            self.smtc_anchor = None;
        }

        self.sync_active_lyric(now, dt);

        // Ping-pong marquee clock for long song titles/artists (Now Playing or fallback lyric pill)
        if self.config.title_marquee
            && (self.show_now_playing() || (self.is_lyric_pill_active() && !self.lyric_is_real))
        {
            self.title_marquee_secs = (self.title_marquee_secs + dt) % 3600.0;
        } else {
            self.title_marquee_secs = 0.0;
        }

        // Equalizer, smoothed visualizer & wavy progress bar phases
        if self.media.has_session && self.media.is_playing {
            self.eq_phase = (self.eq_phase + dt * 6.5) % (std::f32::consts::TAU * 100.0);
            self.wavy_phase = (self.wavy_phase + dt * 5.2) % (std::f32::consts::TAU * 100.0);
        }
        // Frame-rate-independent 4-bar visualizer smoothing (zero 4<->5 bar geometry flicker!)
        let has_signal = self.spectrum_bands.iter().any(|&v| v > 0.01);
        if has_signal && self.media.is_playing && self.config.visualizer_style != "classic" {
            self.viz_live_seen = (self.viz_live_seen + dt * 4.0).min(1.0);
        } else {
            self.viz_live_seen = (self.viz_live_seen - dt * 0.8).max(0.0);
        }
        let freqs = [1.0f32, 1.35, 0.85, 1.18];
        let offsets = [0.0f32, 1.2, 2.4, 0.6];
        let live_targets = [
            self.spectrum_bands[0],
            (self.spectrum_bands[1] * 0.65 + self.spectrum_bands[2] * 0.35),
            (self.spectrum_bands[2] * 0.45 + self.spectrum_bands[3] * 0.55),
            (self.spectrum_bands[3] * 0.35 + self.spectrum_bands[4] * 0.65),
        ];
        let alpha = (1.0 - (-14.0 * dt.clamp(0.001, 0.05)).exp()).clamp(0.05, 1.0);
        for i in 0..4 {
            let target = if !self.media.is_playing {
                0.30
            } else if self.config.visualizer_style == "classic" || self.viz_live_seen <= 0.01 {
                0.30 + 0.70 * ((self.eq_phase * freqs[i] + offsets[i]).sin() * 0.5 + 0.5)
            } else {
                // Blend smoothly between live FFT energy and classic sine during transitions
                let sine_lvl =
                    0.30 + 0.70 * ((self.eq_phase * freqs[i] + offsets[i]).sin() * 0.5 + 0.5);
                let live_lvl = (0.28 + live_targets[i].clamp(0.0, 1.0) * 0.72).clamp(0.28, 1.0);
                sine_lvl + (live_lvl - sine_lvl) * self.viz_live_seen
            };
            self.viz_smooth[i] += (target - self.viz_smooth[i]) * alpha;
        }

        self.step_rail(dt);

        // True 2nd-order damped harmonic spring (zero-velocity ease-in + soft organic settle!)
        let (tw, th, tr) = self.target_size();
        let tx = self.target_x(tw);
        if self.config.reduce_motion {
            self.cur_w = tw;
            self.cur_h = th;
            self.cur_r = tr;
            self.cur_x = tx;
            self.vel_w = 0.0;
            self.vel_h = 0.0;
            self.vel_r = 0.0;
            self.vel_x = 0.0;
        } else {
            let speed_mul = self.config.animation_speed.clamp(0.3, 2.0);
            let expanding = tw > self.cur_w + 1.0 || th > self.cur_h + 1.0;
            let (omega, zeta) = if self.expanded && self.cur_h > 90.0 {
                // Smooth critically-damped morph while already expanded (lyrics / drawer transitions)
                (14.0 * speed_mul, 0.96)
            } else if expanding {
                (14.5 * speed_mul, 0.86)
            } else {
                (16.5 * speed_mul, 0.96)
            };
            step_spring(&mut self.cur_w, &mut self.vel_w, tw, omega, zeta, dt, 0.15);
            step_spring(&mut self.cur_h, &mut self.vel_h, th, omega, zeta, dt, 0.15);
            step_spring(&mut self.cur_r, &mut self.vel_r, tr, omega, zeta, dt, 0.12);
            step_spring(&mut self.cur_x, &mut self.vel_x, tx, omega, zeta, dt, 0.15);
            self.cur_w = self.cur_w.max(1.0);
            self.cur_h = self.cur_h.max(1.0);
            self.cur_r = self.cur_r.max(0.0);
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
        self.edge_reveal_until = None;
        self.idle_trim_at = None;
        // When a notification banner is showing, hovering keeps it open for reading/clicking
        // instead of immediately replacing it with the media player!
        if self.show_notif_banner() {
            self.dirty = true;
            return;
        }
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

    fn maybe_auto_collapse_on_leave(&mut self, now: Instant) {
        if self.hovered
            || !self.expanded
            || self.config.keep_expanded
            || self.dragging()
            || self.focused_field.is_some()
        {
            return;
        }
        let hold_until = self.track_switch_hold_until.filter(|&u| now < u);
        if hold_until.is_none() {
            self.track_switch_hold_until = None;
        }
        if self.config.instant_collapse {
            if let Some(until) = hold_until {
                self.collapse_at = Some(until);
            } else {
                self.expanded = false;
                self.settings_open = false;
                self.audio_picker_open = false;
                self.notif_center_open = false;
                self.collapse_at = None;
                self.idle_trim_at = Some(now + std::time::Duration::from_millis(1200));
            }
            self.dirty = true;
        } else if self.config.auto_collapse_ms > 0 {
            let normal =
                now + std::time::Duration::from_millis(self.config.auto_collapse_ms as u64);
            self.collapse_at = Some(match hold_until {
                Some(until) => normal.max(until),
                None => normal,
            });
            self.dirty = true;
        }
    }

    pub fn on_hover_leave(&mut self) {
        self.hovered = false;
        self.hover_open_at = None;
        self.pending_shelf_row = None;

        if self.dragging() || self.focused_field.is_some() {
            return;
        }

        if self.active_notif.is_some() && !self.expanded {
            // Give a short grace period after cursor leaves notification banner
            self.notif_until = Some(Instant::now() + std::time::Duration::from_millis(1200));
            self.dirty = true;
        }

        self.maybe_auto_collapse_on_leave(Instant::now());
        if self.config.auto_hide_edge && !self.expand_up {
            // Tuck straight back to the top-edge lip without lingering on any compact pill
            self.edge_reveal_until = None;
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

    pub fn on_media_update(&mut self, mut media: MediaInfo) {
        // The cover comes along only once. Keep it if nothing was drawn since it arrived.
        if media.thumbnail_bytes.is_none() && media.thumbnail_id == self.media.thumbnail_id {
            media.thumbnail_bytes = self.media.thumbnail_bytes.take();
        }
        let track_changed =
            media.title.trim() != self.media.title.trim()
                || media.artist.trim() != self.media.artist.trim();
        let seek_locked = self
            .seek_hold_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);
        let now = Instant::now();
        if self.active_slider.map(|s| s.0) != Some(SliderId::Seek)
            && !seek_locked
            && (track_changed || media.has_valid_position)
        {
            if track_changed && !media.has_valid_position {
                self.display_pos_secs = 0.0;
                self.smtc_anchor = None;
                self.last_pos_tick = now;
            } else {
                let rate = media.effective_rate();
                let hop = if media.is_playing {
                    media
                        .position_updated_at
                        .map(|t| now.saturating_duration_since(t).as_secs_f64())
                        .unwrap_or(0.0)
                        .min(1.0)
                        * rate
                } else {
                    0.0
                };
                let pos = if media.duration_secs > 0.0 {
                    (media.position_secs + hop).min(media.duration_secs)
                } else {
                    media.position_secs + hop
                };
                // Only keep a live convergence anchor when actively playing with a valid SMTC timeline!
                self.smtc_anchor = if media.is_playing && media.has_valid_position {
                    Some((pos, now))
                } else {
                    None
                };
                // Snap immediately on track change, pause/resume, or real seek (>350ms drift).
                // For Apple Music during continuous playback, ignore small backward jitter (<1.2s)
                // so integer-second UIA ticks never stutter or re-trigger a previous lyric line.
                let diff = pos - self.display_pos_secs;
                let apple_back_jitter = !track_changed
                    && media.is_apple_music
                    && media.is_playing
                    && self.media.is_playing
                    && diff < 0.0
                    && diff > -1.2;
                let snap = track_changed
                    || !media.is_playing
                    || !self.media.is_playing
                    || (!apple_back_jitter && diff.abs() > 0.35);
                if snap {
                    self.display_pos_secs = pos;
                    self.last_pos_tick = now;
                }
            }
        } else if !media.is_playing {
            self.smtc_anchor = None;
        }
        if track_changed {
            if self.expanded
                && self.config.show_lyrics
                && (self.has_expanded_lyrics() || self.lyrics_stage_hold_until.is_some())
            {
                self.lyrics_stage_hold_until =
                    Some(now + std::time::Duration::from_millis(2400));
            }
            if self.media.has_session && !self.media.title.trim().is_empty() {
                let prev_src = if self.media.app_name.eq_ignore_ascii_case("Spotify")
                    || self.media.browser_tab_hint.as_ref().is_some_and(|h| h.is_spotify_web)
                {
                    crate::search::SearchTarget::Spotify
                } else if self.media.browser_tab_hint.as_ref().and_then(|h| h.video_id.as_ref()).is_some() {
                    crate::search::SearchTarget::YouTubeMusic
                } else {
                    crate::search::SearchTarget::Auto
                };
                let prev_track = crate::search::SearchTrack {
                    title: self.media.title.trim().to_string(),
                    artist: self.media.artist.trim().to_string(),
                    duration_secs: self.media.duration_secs.max(0.0).round() as u32,
                    source: prev_src,
                    spotify_id: None,
                    yt_video_id: self
                        .media
                        .browser_tab_hint
                        .as_ref()
                        .and_then(|h| h.video_id.clone()),
                };
                self.record_recent_track(prev_track);
            }
            self.spotify_liked_local = None;
            self.was_spotify_track = false;
            self.shuffle_local = None;
            self.repeat_local = None;
            self.art = None;
            self.art_id = 0;
            self.lyric_line_idx = None;
            self.lyric_cur_text.clear();
            self.lyric_prev_text.clear();
            self.title_marquee_secs = 0.0;
            self.title_has_overflow = false;
            self.lyric_is_real = false;
            self.lyric_anim = 1.0;
            self.lyric_cur_w = 0.0;
            self.lyric_prev_w = 0.0;
            self.lyric_prev_scroll_px = 0.0;
            self.lyric_overflow_px = 0.0;
            self.lyric_scroll_px = 0.0;
        }
        if let Some(liked) = media.spotify_liked {
            self.spotify_liked_local = Some(liked);
        }
        if media.shuffle_active != self.media.shuffle_active {
            self.shuffle_local = Some(media.shuffle_active);
        }
        if media.repeat_mode != self.media.repeat_mode {
            self.repeat_local = Some(media.repeat_mode);
        }
        self.media = media;
        if self.is_spotify_active() {
            self.was_spotify_track = true;
        }
        self.sync_active_lyric(now, 0.0);
        self.dirty = true;
    }

    pub fn on_mouse_move(&mut self, x: f32, y: f32) -> Vec<UiEffect> {
        let prev_hov = if self.expanded && self.active_slider.is_none() {
            self.widgets
                .iter()
                .rposition(|w| w.rect.contains(self.mouse_x, self.mouse_y))
        } else {
            None
        };
        let prev_lyr_hov = self
            .lyrics_stage_rect
            .map(|r| r.contains(self.mouse_x, self.mouse_y))
            .unwrap_or(false);
        self.mouse_x = x;
        self.mouse_y = y;
        let mut effects = Vec::new();
        if let Some((sid, rect, min, max)) = self.active_slider {
            self.apply_slider_pos(sid, rect, min, max, x, &mut effects, false);
            self.dirty = true;
        } else if self.dot_drag.is_some() {
            self.drag_page_dot(y, &mut effects);
        } else if let Some((idx, sx, sy)) = self.pending_shelf_row {
            if (x - sx).hypot(y - sy) >= 5.0 {
                self.pending_shelf_row = None;
                if let Some(p) = self.config.pinned_files.get(idx).cloned() {
                    effects.push(UiEffect::StartFileDragOut(p));
                }
            }
        } else if self.expanded {
            let next_hov = self
                .widgets
                .iter()
                .rposition(|w| w.rect.contains(x, y));
            let next_lyr_hov = self
                .lyrics_stage_rect
                .map(|r| r.contains(x, y))
                .unwrap_or(false);
            if next_hov != prev_hov || next_lyr_hov != prev_lyr_hov {
                self.dirty = true;
            }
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
                WidgetAction::MediaPrev => {
                    self.track_switch_hold_until =
                        Some(Instant::now() + std::time::Duration::from_millis(900));
                    if self.should_show_expanded_lyrics_stage() {
                        self.lyrics_stage_hold_until =
                            Some(Instant::now() + std::time::Duration::from_millis(2400));
                    }
                    effects.push(UiEffect::MediaCmd(MediaCommand::Previous));
                }
                WidgetAction::MediaToggle => {
                    effects.push(UiEffect::MediaCmd(MediaCommand::TogglePlay));
                }
                WidgetAction::MediaNext => {
                    self.track_switch_hold_until =
                        Some(Instant::now() + std::time::Duration::from_millis(900));
                    if self.should_show_expanded_lyrics_stage() {
                        self.lyrics_stage_hold_until =
                            Some(Instant::now() + std::time::Duration::from_millis(2400));
                    }
                    if self.playlist.active && !self.playlist.items.is_empty() {
                        if let Some(track) = self.playlist.advance_next() {
                            effects.push(UiEffect::LaunchTrack {
                                track,
                                target: self.search_target,
                            });
                            effects.push(UiEffect::SavePlaylist);
                        } else {
                            effects.push(UiEffect::MediaCmd(MediaCommand::Next));
                        }
                    } else {
                        effects.push(UiEffect::MediaCmd(MediaCommand::Next));
                    }
                }
                WidgetAction::MediaShuffle => {
                    let cur = self.shuffle_local.unwrap_or(self.media.shuffle_active);
                    self.shuffle_local = Some(!cur);
                    effects.push(UiEffect::MediaCmd(MediaCommand::ToggleShuffle));
                }
                WidgetAction::MediaRepeat => {
                    let cur = self.repeat_local.unwrap_or(self.media.repeat_mode);
                    self.repeat_local = Some((cur + 1) % 3);
                    effects.push(UiEffect::MediaCmd(MediaCommand::CycleRepeat));
                }
                WidgetAction::MediaLike => {
                    if self.media.can_like {
                        self.spotify_liked_local = Some(!self.spotify_liked_local.unwrap_or(false));
                        effects.push(UiEffect::MediaCmd(MediaCommand::ToggleLike));
                    } else if !self.spotify_connected || self.config.spotify_client_id.trim().is_empty() {
                        self.settings_open = true;
                        self.studio_tab = StudioTab::Island;
                        self.scroll_y = 0.0;
                    } else {
                        self.spotify_liked_local = Some(!self.spotify_liked_local.unwrap_or(false));
                        effects.push(UiEffect::MediaCmd(MediaCommand::ToggleLike));
                    }
                }
                WidgetAction::MediaSwitch => {
                    effects.push(UiEffect::MediaCmd(MediaCommand::SwitchSession(1)))
                }
                WidgetAction::ActivateMediaSource => {
                    effects.push(UiEffect::ActivateMediaSource);
                }
                WidgetAction::ToggleMute => effects.push(UiEffect::ToggleMute),
                WidgetAction::ToggleAudioPicker => {
                    self.audio_picker_open = !self.audio_picker_open;
                    if self.audio_picker_open {
                        self.expanded_panel = ExpandedPanel::Media;
                        self.notif_center_open = false;
                        self.search_open = false;
                    }
                    self.picker_scroll_y = 0.0;
                    if self.audio_picker_open {
                        effects.push(UiEffect::RefreshAudioDevices);
                    }
                }
                WidgetAction::ToggleNotifCenter => {
                    self.notif_center_open = !self.notif_center_open;
                    if self.notif_center_open {
                        self.expanded_panel = ExpandedPanel::Media;
                        self.audio_picker_open = false;
                        self.search_open = false;
                        self.notif_scroll_y = 0.0;
                        for entry in &mut self.notif_history {
                            entry.read = true;
                        }
                    }
                }
                WidgetAction::ToggleSearchPanel => {
                    self.search_open = !self.search_open;
                    if self.search_open {
                        self.audio_picker_open = false;
                        self.notif_center_open = false;
                        self.queue_scroll_y = 0.0;
                        if !self.bridge_queue.is_empty()
                            && self.search_query.trim().is_empty()
                            && self.search_tab == SearchTab::Recent
                        {
                            self.search_tab = SearchTab::UpNext;
                        }
                    }
                }
WidgetAction::SelectSearchTab(tab) => {
                    self.search_tab = tab;
                    self.queue_scroll_y = 0.0;
                }
                WidgetAction::SetSearchTarget(target) => {
                    self.search_target = target;
                    let q = self.search_query.trim().to_string();
                    if !q.is_empty() {
                        self.search_loading = true;
                        effects.push(UiEffect::SearchMusic { query: q, target });
                    }
                }
                WidgetAction::PlaySearchResult(idx) => {
                    if let Some(track) = self.search_results.get(idx).cloned() {
                        self.record_recent_track(track.clone());
                        effects.push(UiEffect::LaunchTrack {
                            track,
                            target: self.search_target,
                        });
                    }
                }
                WidgetAction::QueueSearchResult(idx) => {
                    if let Some(track) = self.search_results.get(idx).cloned() {
                        if self.playlist.add_unique(track) {
                            effects.push(UiEffect::SavePlaylist);
                        }
                    }
                }
                WidgetAction::PlayRecentTrack(idx) => {
                    let cur_key = format!(
                        "{}|{}",
                        self.media.title.trim().to_ascii_lowercase(),
                        self.media.artist.trim().to_ascii_lowercase()
                    );
                    let picked = self
                        .recent_tracks
                        .iter()
                        .filter(|t| t.dedup_key() != cur_key)
                        .nth(idx)
                        .cloned();
                    if let Some(track) = picked {
                        effects.push(UiEffect::LaunchTrack {
                            track,
                            target: self.search_target,
                        });
                    }
                }
                WidgetAction::PlayPlaylistTrack(idx) => {
                    if let Some(track) = self.playlist.select(idx) {
                        if let Some(q_item) = track.yt_video_id.as_deref().and_then(|vid| {
                            self.bridge_queue
                                .iter()
                                .find(|q| q.video_id.as_deref() == Some(vid))
                        }) {
                            effects.push(UiEffect::PlayBridgeQueueItem {
                                index: q_item.index,
                                video_id: q_item.video_id.clone(),
                                source: self.bridge_queue_source.clone(),
                            });
                        } else {
                            effects.push(UiEffect::LaunchTrack {
                                track,
                                target: self.search_target,
                            });
                        }
                        effects.push(UiEffect::SavePlaylist);
                    }
                }
                WidgetAction::PlayBridgeQueueItem(idx) => {
                    if let Some(item) = self.bridge_queue.get(idx) {
                        self.playlist.active = false;
                        effects.push(UiEffect::PlayBridgeQueueItem {
                            index: item.index,
                            video_id: item.video_id.clone(),
                            source: self.bridge_queue_source.clone(),
                        });
                    }
                }
                WidgetAction::RemovePlaylistTrack(idx) => {
                    self.playlist.remove(idx);
                    effects.push(UiEffect::SavePlaylist);
                }
                WidgetAction::MovePlaylistTrack(idx, dir) => {
                    if dir < 0 {
                        self.playlist.move_up(idx);
                    } else {
                        self.playlist.move_down(idx);
                    }
                    effects.push(UiEffect::SavePlaylist);
                }
                WidgetAction::TogglePlaylistShuffle => {
                    self.playlist.shuffle = !self.playlist.shuffle;
                    effects.push(UiEffect::SavePlaylist);
                }
                WidgetAction::TogglePlaylistLoop => {
                    self.playlist.loop_all = !self.playlist.loop_all;
                    effects.push(UiEffect::SavePlaylist);
                }
                WidgetAction::ClearPlaylist => {
                    self.playlist.clear();
                    effects.push(UiEffect::SavePlaylist);
                }
                WidgetAction::SelectAudioDevice(id) => {
                    for d in &mut self.audio_devices {
                        d.is_default = d.id == id;
                    }
                    effects.push(UiEffect::SetAudioOutputDevice(id));
                }
                WidgetAction::OpenStudio => {
                    self.expanded = true;
                    self.settings_open = true;
                    self.zodiac_page_open = false;
                    self.audio_picker_open = false;
                    self.scroll_y = 0.0;
                }
                WidgetAction::OpenZodiacPage => {
                    self.zodiac_page_open = true;
                    self.zodiac_return_scroll = self.scroll_y;
                    self.scroll_y = 0.0;
                }
                WidgetAction::CloseZodiacPage => {
                    self.zodiac_page_open = false;
                    // Clamped against the Glass tab's real height on the next frame.
                    self.scroll_y = self.zodiac_return_scroll;
                }
                WidgetAction::CloseStudio => {
                    self.settings_open = false;
                    self.zodiac_page_open = false;
                    self.focused_field = None;
                    effects.push(UiEffect::SetFocusable(false));
                }
                WidgetAction::CollapseAll => {
                    self.settings_open = false;
                    self.zodiac_page_open = false;
                    self.expanded = false;
                    self.audio_picker_open = false;
                    self.focused_field = None;
                    self.idle_trim_at = Some(Instant::now() + std::time::Duration::from_millis(1200));
                    effects.push(UiEffect::SetFocusable(false));
                }
                WidgetAction::SelectTab(tab) => {
                    self.studio_tab = tab;
                    self.zodiac_page_open = false;
                    self.scroll_y = 0.0;
                }
                WidgetAction::ResetConfig => effects.push(UiEffect::ResetConfig),
                WidgetAction::SetTargetFpsAuto => {
                    self.config.target_fps = 0;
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
                WidgetAction::SetZodiac(id) => {
                    // The sign brings its accent; the previous one comes back on deselect.
                    self.config.set_zodiac(id);
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ClearZodiac => {
                    self.config.clear_zodiac();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleAmbientGlow => {
                    self.config.ambient_glow = !self.config.ambient_glow;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleTitleMarquee => {
                    self.config.title_marquee = !self.config.title_marquee;
                    self.title_marquee_secs = 0.0;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleShowAppBadge => {
                    self.config.show_app_badge = !self.config.show_app_badge;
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
                WidgetAction::ToggleLyrics => {
                    self.config.show_lyrics = !self.config.show_lyrics;
                    if self.config.show_lyrics {
                        self.sync_active_lyric(Instant::now(), 0.0);
                    }
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleLyricsIcon => {
                    self.config.lyrics_show_icon = !self.config.lyrics_show_icon;
                    self.lyric_cur_w = 0.0;
                    self.lyric_scroll_px = 0.0;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleWebBrowsingMode => {
                    self.config.web_browsing_mode = !self.config.web_browsing_mode;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetLyricsIdleLines(n) => {
                    self.config.lyrics_idle_lines = n.clamp(1, 3);
                    self.lyric_cur_w = 0.0;
                    self.lyric_scroll_px = 0.0;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleLyricsDynamicWidth => {
                    self.config.lyrics_dynamic_width = !self.config.lyrics_dynamic_width;
                    self.lyric_cur_w = 0.0;
                    self.lyric_scroll_px = 0.0;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetLyricsAlign(align) => {
                    self.config.lyrics_align = align.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetLyricsTransition(mode) => {
                    self.config.lyrics_transition = mode.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleAutoBtLyricsOffset => {
                    self.config.auto_bt_lyrics_offset = !self.config.auto_bt_lyrics_offset;
                    self.sync_active_lyric(Instant::now(), 0.0);
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::NudgeSongLyricOffset(delta) => {
                    if let Some(key) = self.active_song_offset_key() {
                        let cur = self
                            .config
                            .song_lyrics_offsets
                            .get(&key)
                            .copied()
                            .unwrap_or(0.0);
                        let next = ((cur + delta) * 10.0).round() / 10.0;
                        let clamped = next.clamp(-60.0, 60.0);
                        if clamped.abs() < 0.05 {
                            self.config.song_lyrics_offsets.remove(&key);
                        } else {
                            if !self.config.song_lyrics_offsets.contains_key(&key)
                                && self.config.song_lyrics_offsets.len() >= 200
                            {
                                if let Some(first_k) =
                                    self.config.song_lyrics_offsets.keys().next().cloned()
                                {
                                    self.config.song_lyrics_offsets.remove(&first_k);
                                }
                            }
                            self.config.song_lyrics_offsets.insert(key, clamped);
                        }
                        self.sync_active_lyric(Instant::now(), 0.0);
                        effects.push(UiEffect::SaveConfig);
                    }
                }
                WidgetAction::ResetSongLyricOffset => {
                    if let Some(key) = self.active_song_offset_key() {
                        if self.config.song_lyrics_offsets.remove(&key).is_some() {
                            self.sync_active_lyric(Instant::now(), 0.0);
                            effects.push(UiEffect::SaveConfig);
                        }
                    }
                }
                WidgetAction::SetVisualizerStyle(style) => {
                    self.config.visualizer_style = style.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetProgressStyle(style) => {
                    self.config.progress_style = style.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetIslandShape(shape) => {
                    self.config.island_shape = shape.to_string();
                    if shape == "notch"
                        && (self.config.dock_position == "custom"
                            || self.config.dock_position == "taskbar-left")
                    {
                        self.config.dock_position = "top-center".to_string();
                        self.expand_up = false;
                        self.anchor_align = 1;
                    }
                    self.capsule_rect.y = self.capsule_y(self.cur_h);
                    effects.push(UiEffect::SaveConfig);
                    effects.push(UiEffect::RepositionWindow);
                }
                WidgetAction::ToggleCtrlClickThrough => {
                    self.config.ctrl_click_through = !self.config.ctrl_click_through;
                    if !self.config.ctrl_click_through {
                        self.ctrl_passthrough = false;
                    }
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleAutoHideEdge => {
                    self.config.auto_hide_edge = !self.config.auto_hide_edge;
                    self.top_strip_hovered = false;
                    self.edge_reveal_until = None;
                    if self.config.auto_hide_edge && self.expand_up {
                        self.config.dock_position = "top-center".to_string();
                        self.expand_up = false;
                        self.anchor_align = 1;
                        effects.push(UiEffect::RepositionWindow);
                    }
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetAutoHideEdgeMode(mode) => {
                    self.config.auto_hide_edge_mode = mode.to_string();
                    self.top_strip_hovered = false;
                    self.edge_reveal_until = None;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleKeepExpanded => {
                    self.config.keep_expanded = !self.config.keep_expanded;
                    if self.config.keep_expanded {
                        self.expanded = true;
                        self.collapse_at = None;
                    }
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleMagneticSnap => {
                    self.config.magnetic_snap = !self.config.magnetic_snap;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleSystemHuds => {
                    self.config.show_system_huds = !self.config.show_system_huds;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleLockPosition => {
                    self.config.lock_position = !self.config.lock_position;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SelectExpandedPanel(panel) => {
                    self.audio_picker_open = false;
                    self.notif_center_open = false;
                    self.search_open = false;
                    self.enter_page(panel, &mut effects);
                }
                WidgetAction::PageDot(panel) => {
                    self.audio_picker_open = false;
                    self.notif_center_open = false;
                    self.search_open = false;
                    let from = self.expanded_panels().iter().position(|p| *p == panel);
                    if let Some(from) = from {
                        self.dot_drag = Some(DotDrag {
                            mode: DotDragMode::Press,
                            from,
                            y0: y,
                            y,
                            at: Instant::now(),
                            rail_top: rect.y + rect.h * 0.5 - from as f32 * DOT_STEP,
                            order_changed: false,
                        });
                    }
                    if panel != self.expanded_panel {
                        self.enter_page(panel, &mut effects);
                    }
                }
                WidgetAction::TogglePage(panel) => {
                    if self.toggle_page(panel) {
                        self.leave_hidden_page(&mut effects);
                        effects.push(UiEffect::SaveConfig);
                    }
                }
                WidgetAction::MixerToggleMute(id) => {
                    if let Some(app) = self.mixer.iter_mut().find(|a| a.id == id) {
                        app.muted = !app.muted;
                        effects.push(UiEffect::SetMixerMute(id, app.muted));
                        self.mixer_hold =
                            Some((id, Instant::now() + std::time::Duration::from_millis(1200)));
                    }
                }
                WidgetAction::ToggleControlCenterPanel => {
                    self.audio_picker_open = false;
                    self.notif_center_open = false;
                    self.search_open = false;
                    if self.expanded_panel == ExpandedPanel::ControlCenter {
                        self.expanded_panel = ExpandedPanel::Media;
                    } else {
                        self.expanded_panel = ExpandedPanel::ControlCenter;
                        self.cc_last_refresh = Some(Instant::now());
                        effects.push(UiEffect::RefreshControlCenter);
                    }
                }
                WidgetAction::CcToggleWifi => {
                    if self.control_center.wifi_available && !self.control_center.wifi_busy {
                        self.control_center.wifi_busy = true;
                        effects.push(UiEffect::ToggleWifi);
                    }
                }
                WidgetAction::CcToggleBluetooth => {
                    if self.control_center.bluetooth_available
                        && !self.control_center.bluetooth_busy
                    {
                        self.control_center.bluetooth_busy = true;
                        effects.push(UiEffect::ToggleBluetooth);
                    }
                }
                WidgetAction::CcTogglePowerSaver => {
                    if self.control_center.power_mode_supported {
                        effects.push(UiEffect::TogglePowerSaver);
                    }
                }
                WidgetAction::CcLockScreen => {
                    effects.push(UiEffect::LockScreen);
                }
                WidgetAction::ToggleTelemetryMetric(metric) => {
                    match metric {
                        TelemetryMetric::CpuPct => {
                            self.config.telemetry_cpu_pct = !self.config.telemetry_cpu_pct;
                        }
                        TelemetryMetric::CpuTemp => {
                            self.config.telemetry_cpu_temp = !self.config.telemetry_cpu_temp;
                        }
                        TelemetryMetric::RamPct => {
                            self.config.telemetry_ram_pct = !self.config.telemetry_ram_pct;
                        }
                        TelemetryMetric::GpuPct => {
                            self.config.telemetry_gpu_pct = !self.config.telemetry_gpu_pct;
                        }
                        TelemetryMetric::GpuTemp => {
                            self.config.telemetry_gpu_temp = !self.config.telemetry_gpu_temp;
                        }
                    }
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleTelemetryPrefix => {
                    self.config.telemetry_show_prefix = !self.config.telemetry_show_prefix;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleTelemetryTempHotOnly => {
                    self.config.telemetry_temp_hot_only = !self.config.telemetry_temp_hot_only;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleToolbarButton(btn) => {
                    match btn {
                        ToolbarButton::Bell => {
                            self.config.toolbar_show_bell = !self.config.toolbar_show_bell;
                        }
                        ToolbarButton::Pin => {
                            self.config.toolbar_show_pin = !self.config.toolbar_show_pin;
                        }
                        ToolbarButton::Lock => {
                            self.config.toolbar_show_lock = !self.config.toolbar_show_lock;
                        }
                        ToolbarButton::ControlCenter => {
                            self.config.toolbar_show_cc = !self.config.toolbar_show_cc;
                        }
                        ToolbarButton::Audio => {
                            self.config.toolbar_show_audio = !self.config.toolbar_show_audio;
                        }
                        ToolbarButton::Search => {
                            self.config.toolbar_show_search = !self.config.toolbar_show_search;
                        }
                    }
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::CalendarPrevMonth => {
                    let (ny, nm) = crate::widgets::shift_month(self.cal_year, self.cal_month, -1);
                    self.cal_year = ny;
                    self.cal_month = nm;
                }
                WidgetAction::CalendarNextMonth => {
                    let (ny, nm) = crate::widgets::shift_month(self.cal_year, self.cal_month, 1);
                    self.cal_year = ny;
                    self.cal_month = nm;
                }
                WidgetAction::CalendarToday => {
                    let today = crate::widgets::today_local();
                    self.cal_year = today.year;
                    self.cal_month = today.month;
                    self.cal_selected = None;
                }
                WidgetAction::CalendarSelectDay(day) => {
                    self.cal_selected = Some((self.cal_year, self.cal_month, day));
                }
                WidgetAction::RefreshWeather => {
                    effects.push(UiEffect::RefreshWeather { force: true });
                }
                WidgetAction::ToggleWeatherFahrenheit => {
                    self.config.weather_fahrenheit = !self.config.weather_fahrenheit;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::FocusToggleRun => {
                    self.focus_running = !self.focus_running;
                    self.focus_last_tick = Instant::now();
                }
                WidgetAction::FocusReset => {
                    self.focus_running = false;
                    self.focus_rem_secs = self.focus_total_secs;
                    self.focus_last_tick = Instant::now();
                }
                WidgetAction::FocusSetMinutes(mins) => {
                    let clamped = mins.clamp(1, 180);
                    let secs = clamped * 60;
                    self.focus_total_secs = secs;
                    self.focus_rem_secs = secs;
                    self.focus_running = false;
                    self.focus_last_tick = Instant::now();
                    self.config.focus_default_mins = clamped;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::FocusAdjustMinutes(delta) => {
                    let cur_mins = (self.focus_total_secs / 60) as i32;
                    let next = (cur_mins + delta).clamp(1, 180) as u32;
                    let secs = next * 60;
                    self.focus_total_secs = secs;
                    self.focus_rem_secs = secs;
                    self.focus_running = false;
                    self.focus_last_tick = Instant::now();
                    self.config.focus_default_mins = next;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ShelfPressFile(idx) => {
                    self.pending_shelf_row = Some((idx, x, y));
                }
                WidgetAction::ShelfDragFile(idx) => {
                    if let Some(p) = self.config.pinned_files.get(idx).cloned() {
                        effects.push(UiEffect::StartFileDragOut(p));
                    }
                }
                WidgetAction::ShelfRemoveFile(idx) => {
                    if idx < self.config.pinned_files.len() {
                        self.config.pinned_files.remove(idx);
                        effects.push(UiEffect::SaveConfig);
                    }
                }
                WidgetAction::ShelfClearAll => {
                    if !self.config.pinned_files.is_empty() {
                        self.config.pinned_files.clear();
                        effects.push(UiEffect::SaveConfig);
                    }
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
                WidgetAction::ToggleBattery => {
                    self.config.show_battery = !self.config.show_battery;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::TogglePrivacyDots => {
                    self.config.show_privacy_dots = !self.config.show_privacy_dots;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleNotifications => {
                    self.config.show_notifications = !self.config.show_notifications;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::OpenNotif => {
                    if let Some(n) = self.active_notif.take() {
                        self.notif_until = None;
                        for entry in &mut self.notif_history {
                            if entry.banner.id == n.id {
                                entry.read = true;
                            }
                        }
                        effects.push(UiEffect::ActivateNotification {
                            target_hwnd: n.target_hwnd,
                            app_match_hint: n.app_match_hint,
                        });
                    }
                }
                WidgetAction::DismissNotif => {
                    self.active_notif = None;
                    self.notif_until = None;
                }
                WidgetAction::OpenNotifHistory(idx) => {
                    if let Some(entry) = self.notif_history.get_mut(idx) {
                        entry.read = true;
                        let target_hwnd = entry.banner.target_hwnd;
                        let app_match_hint = entry.banner.app_match_hint.clone();
                        self.notif_center_open = false;
                        effects.push(UiEffect::ActivateNotification {
                            target_hwnd,
                            app_match_hint,
                        });
                    }
                }
                WidgetAction::DismissNotifHistory(idx) => {
                    if idx < self.notif_history.len() {
                        self.notif_history.remove(idx);
                    }
                }
                WidgetAction::ClearNotifHistory => {
                    self.notif_history.clear();
                    self.notif_scroll_y = 0.0;
                }
                WidgetAction::ToggleFullscreenHide => {
                    self.config.fullscreen_auto_hide = !self.config.fullscreen_auto_hide;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleGhostMode => {
                    self.config.ghost_mode = !self.config.ghost_mode;
                    effects.push(UiEffect::ApplyGhostMode(self.config.ghost_mode));
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleAdminStartup => {
                    if !self.admin_startup_busy {
                        self.admin_startup_busy = true;
                        effects.push(UiEffect::ApplyAdminStartup(!self.admin_startup));
                    }
                }
                WidgetAction::ToggleStartWithWindows => {
                    self.config.start_with_windows = !self.config.start_with_windows;
                    effects.push(UiEffect::ApplyStartWithWindows(self.config.start_with_windows));
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetLanguage(code) => {
                    self.config.language = code.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SpotifyConnect => {
                    effects.push(UiEffect::SpotifyConnect);
                }
                WidgetAction::SpotifyDisconnect => {
                    effects.push(UiEffect::SpotifyDisconnect);
                }
                WidgetAction::CopySpotifyUri => {
                    self.spotify_uri_copied_until =
                        Some(Instant::now() + std::time::Duration::from_secs(2));
                    effects.push(UiEffect::CopyText(
                        crate::spotify_auth::REDIRECT_URI.to_string(),
                    ));
                }
                WidgetAction::ClearSettingsSearch => {
                    self.settings_search_query.clear();
                    if self.focused_field == Some(FieldId::SettingsSearch) {
                        self.edit_buffer.clear();
                    }
                    self.scroll_y = 0.0;
                }
                WidgetAction::JumpToSetting(tab, target_scroll, title) => {
                    self.jump_row = Some((title, None));
                    self.studio_tab = tab;
                    self.scroll_y = target_scroll.max(0.0);
                    self.settings_search_query.clear();
                    if self.focused_field == Some(FieldId::SettingsSearch) {
                        self.focused_field = None;
                        self.edit_buffer.clear();
                        effects.push(UiEffect::SetFocusable(false));
                    }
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
        if let Some((idx, _, _)) = self.pending_shelf_row.take() {
            if let Some(p) = self.config.pinned_files.get(idx).cloned() {
                effects.push(UiEffect::OpenFilePath(p));
            }
            self.dirty = true;
        }
        if let Some(d) = self.dot_drag.take() {
            if d.order_changed {
                effects.push(UiEffect::SaveConfig);
            }
            self.maybe_auto_collapse_on_leave(Instant::now());
            self.dirty = true;
        }
        if let Some((sid, rect, min, max)) = self.active_slider.take() {
            self.apply_slider_pos(sid, rect, min, max, x, &mut effects, true);
            if matches!(
                sid,
                SliderId::AnimSpeed
                    | SliderId::LyricsTransSpeed
                    | SliderId::LyricsExpandedFontScale
                    | SliderId::LyricsOffset
                    | SliderId::LyricsBtOffset
                    | SliderId::FontScale
                    | SliderId::FontWeight
                    | SliderId::GlassOpacity
                    | SliderId::Specular
                    | SliderId::Shadow
                    | SliderId::HoverDelay
                    | SliderId::AutoCollapse
                    | SliderId::NotifDuration
                    | SliderId::IslandScale
            ) {
                effects.push(UiEffect::SaveConfig);
            }
            self.maybe_auto_collapse_on_leave(Instant::now());
            self.dirty = true;
        }
        effects
    }

    pub fn on_wheel(&mut self, delta: i32) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        if self.show_studio() {
            self.scroll_y = (self.scroll_y - (delta as f32) * 0.35).clamp(0.0, self.max_scroll);
            self.dirty = true;
        } else if self.show_now_playing() && self.audio_picker_open && self.picker_max_scroll > 0.0
        {
            self.picker_scroll_y =
                (self.picker_scroll_y - (delta as f32) * 0.35).clamp(0.0, self.picker_max_scroll);
            self.dirty = true;
        } else if self.show_now_playing()
            && self.notif_center_open
            && self.notif_max_scroll > 0.0
        {
            self.notif_scroll_y =
                (self.notif_scroll_y - (delta as f32) * 0.35).clamp(0.0, self.notif_max_scroll);
            self.dirty = true;
        } else if self.show_now_playing()
            && self.search_open
            && matches!(self.search_tab, SearchTab::UpNext | SearchTab::Playlist)
            && self.queue_max_scroll > 0.0
        {
            self.queue_scroll_y =
                (self.queue_scroll_y - (delta as f32) * 0.35).clamp(0.0, self.queue_max_scroll);
            self.dirty = true;
        } else if self.show_now_playing() && !self.audio_picker_open && !self.notif_center_open {
            let over_focus_controls = self.expanded_panel == ExpandedPanel::Focus
                && !self.focus_running
                && delta != 0
                && self.widgets.iter().any(|w| {
                    matches!(
                        w.action,
                        WidgetAction::FocusSetMinutes(_)
                            | WidgetAction::FocusAdjustMinutes(_)
                            | WidgetAction::FocusToggleRun
                            | WidgetAction::FocusReset
                    ) && w.rect.contains(self.mouse_x, self.mouse_y)
                });
            if over_focus_controls {
                let step = if delta > 0 { 1 } else { -1 };
                let cur_mins = (self.focus_total_secs / 60) as i32;
                let next = (cur_mins + step).clamp(1, 180) as u32;
                let secs = next * 60;
                self.focus_total_secs = secs;
                self.focus_rem_secs = secs;
                self.focus_last_tick = Instant::now();
                self.config.focus_default_mins = next;
                self.dirty = true;
                effects.push(UiEffect::SaveConfig);
                return effects;
            }
            // Keep turning pages through one long spin instead of catching on a slider.
            let paging = self
                .page_wheel_at
                .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(500));
            if self.expanded_panel == ExpandedPanel::Mixer && delta != 0 && !paging {
                let over_app = self.widgets.iter().find_map(|w| match w.action {
                    WidgetAction::MixerToggleMute(id)
                    | WidgetAction::DragSlider { id: SliderId::Mixer(id), .. }
                        if w.rect.contains(self.mouse_x, self.mouse_y) =>
                    {
                        Some(id)
                    }
                    _ => None,
                });
                if let Some(app) = over_app.and_then(|id| self.mixer.iter().find(|a| a.id == id)) {
                    let step = if delta > 0 { 4 } else { -4 };
                    let level = (app.level as i32 + step).clamp(0, 100) as u32;
                    self.set_mixer_level(app.id, level, true, &mut effects);
                    return effects;
                }
                let on_master = self.widgets.iter().any(|w| {
                    matches!(
                        w.action,
                        WidgetAction::ToggleMute
                            | WidgetAction::DragSlider { id: SliderId::Volume, .. }
                    ) && w.rect.contains(self.mouse_x, self.mouse_y)
                });
                let on_list = self
                    .mixer_list_rect
                    .is_some_and(|r| r.contains(self.mouse_x, self.mouse_y));
                let next = if delta < 0 {
                    (self.mixer_scroll + 1).min(self.mixer_max_scroll())
                } else {
                    self.mixer_scroll.saturating_sub(1)
                };
                if on_list && !on_master && next != self.mixer_scroll {
                    self.mixer_scroll = next;
                    self.dirty = true;
                    return effects;
                }
            }
            let over_volume = !paging
                && matches!(self.expanded_panel, ExpandedPanel::Media | ExpandedPanel::Mixer)
                && self.widgets.iter().any(|w| {
                    matches!(
                        w.action,
                        WidgetAction::ToggleMute
                            | WidgetAction::DragSlider {
                                id: SliderId::Volume,
                                ..
                            }
                    ) && w.rect.contains(self.mouse_x, self.mouse_y)
                });
            let over_brightness = self.expanded_panel == ExpandedPanel::ControlCenter
                && self.control_center.brightness_supported
                && !paging
                && delta != 0
                && self.widgets.iter().any(|w| {
                    matches!(
                        w.action,
                        WidgetAction::DragSlider {
                            id: SliderId::Brightness,
                            ..
                        }
                    ) && w.rect.contains(self.mouse_x, self.mouse_y)
                });
            if over_brightness {
                let step = if delta > 0 { 5 } else { -5 };
                let next = (self.control_center.brightness as i32 + step).clamp(0, 100) as u8;
                self.control_center.brightness = next;
                self.cc_brightness_hold_until =
                    Some(Instant::now() + std::time::Duration::from_millis(600));
                self.cc_brightness_set_at = Some(Instant::now());
                self.dirty = true;
                effects.push(UiEffect::SetBrightness(next));
                return effects;
            }
            if over_volume {
                let step = if delta > 0 { 4 } else { -4 };
                effects.push(UiEffect::AdjustVolume(step));
            } else if delta != 0 {
                let panels = self.expanded_panels();
                let idx = panels
                    .iter()
                    .position(|p| *p == self.expanded_panel)
                    .unwrap_or(0);
                let next_idx = if delta < 0 {
                    (idx + 1) % panels.len()
                } else {
                    (idx + panels.len() - 1) % panels.len()
                };
                self.page_wheel_at = Some(Instant::now());
                self.enter_page(panels[next_idx], &mut effects);
            }
        } else {
            let step = if delta > 0 { 4 } else { -4 };
            effects.push(UiEffect::AdjustVolume(step));
        }
        effects
    }

    pub fn on_char(&mut self, ch: char) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        // Ctrl+F focuses Settings Search when Settings Studio is open
        if ch == '\x06' && self.show_studio() {
            self.focused_field = Some(FieldId::SettingsSearch);
            self.edit_buffer = self.settings_search_query.clone();
            effects.push(UiEffect::SetFocusable(true));
            self.dirty = true;
            return effects;
        }
        let Some(field) = self.focused_field else {
            return effects;
        };
        if ch == '\r' || ch == '\n' {
            self.commit_focused_field(&mut effects);
            effects.push(UiEffect::SetFocusable(false));
            self.maybe_auto_collapse_on_leave(Instant::now());
            self.dirty = true;
            return effects;
        }
        if ch == '\x1b' {
            if field == FieldId::SettingsSearch {
                self.settings_search_query.clear();
                self.edit_buffer.clear();
                self.scroll_y = 0.0;
            }
            self.focused_field = None;
            effects.push(UiEffect::SetFocusable(false));
            self.maybe_auto_collapse_on_leave(Instant::now());
            self.dirty = true;
            return effects;
        }
        if ch == '\x08' {
            self.edit_buffer.pop();
            if field == FieldId::SettingsSearch {
                self.settings_search_query = self.edit_buffer.clone();
                self.scroll_y = 0.0;
            } else if field == FieldId::MusicSearch {
                self.search_query = self.edit_buffer.clone();
                let q = self.search_query.trim().to_string();
                if q.is_empty() {
                    self.search_debounce_at = None;
                    self.search_loading = false;
                    effects.push(UiEffect::SearchMusic {
                        query: q,
                        target: self.search_target,
                    });
                } else {
                    self.search_loading = true;
                    self.search_debounce_at =
                        Some(Instant::now() + std::time::Duration::from_millis(320));
                }
            }
            self.dirty = true;
            return effects;
        }
        if ch == '\x16' {
            effects.push(UiEffect::PasteFocusedField);
            return effects;
        }
        if ch.is_control() {
            return effects;
        }
        let allowed = match field {
            FieldId::SpotifyClientId => ch.is_ascii_alphanumeric() && self.edit_buffer.len() < 64,
            FieldId::MusicSearch => !ch.is_control() && self.edit_buffer.chars().count() < 120,
            FieldId::SettingsSearch => !ch.is_control() && self.edit_buffer.chars().count() < 64,
            FieldId::WeatherCity => {
                (ch.is_alphanumeric() || matches!(ch, ' ' | ',' | '-' | '.' | '\''))
                    && self.edit_buffer.chars().count() < 40
            }
            FieldId::AnimSpeed | FieldId::LyricsTransSpeed => {
                (ch.is_ascii_digit() || ch == '.') && self.edit_buffer.len() < 6
            }
            FieldId::LyricsOffset | FieldId::LyricsBtOffset => {
                (ch.is_ascii_digit() || ch == '.' || ch == '-' || ch == '+')
                    && self.edit_buffer.len() < 6
            }
            _ => ch.is_ascii_digit() && self.edit_buffer.len() < 5,
        };
        if allowed {
            self.edit_buffer.push(ch);
            if field == FieldId::SettingsSearch {
                self.settings_search_query = self.edit_buffer.clone();
                self.scroll_y = 0.0;
            } else if field == FieldId::MusicSearch {
                self.search_query = self.edit_buffer.clone();
                let q = self.search_query.trim().to_string();
                if q.is_empty() {
                    self.search_debounce_at = None;
                    self.search_loading = false;
                    effects.push(UiEffect::SearchMusic {
                        query: q,
                        target: self.search_target,
                    });
                } else {
                    self.search_loading = true;
                    self.search_debounce_at =
                        Some(Instant::now() + std::time::Duration::from_millis(320));
                }
            }
            self.dirty = true;
        }
        effects
    }

    #[allow(dead_code)]
    pub fn paste_into_focused_field(&mut self, text: &str) {
        let Some(field) = self.focused_field else {
            return;
        };
        for ch in text.trim().chars() {
            let ok = match field {
                FieldId::SpotifyClientId => {
                    ch.is_ascii_alphanumeric() && self.edit_buffer.len() < 64
                }
                FieldId::MusicSearch => !ch.is_control() && self.edit_buffer.chars().count() < 120,
                FieldId::SettingsSearch => {
                    !ch.is_control() && self.edit_buffer.chars().count() < 64
                }
                FieldId::AnimSpeed | FieldId::LyricsTransSpeed => {
                    (ch.is_ascii_digit() || ch == '.') && self.edit_buffer.len() < 6
                }
                FieldId::LyricsOffset | FieldId::LyricsBtOffset => {
                    (ch.is_ascii_digit() || ch == '.' || ch == '-' || ch == '+')
                        && self.edit_buffer.len() < 6
                }
                _ => ch.is_ascii_digit() && self.edit_buffer.len() < 5,
            };
            if ok {
                self.edit_buffer.push(ch);
            }
        }
        if field == FieldId::SettingsSearch {
            self.settings_search_query = self.edit_buffer.clone();
            self.scroll_y = 0.0;
        }
        self.dirty = true;
    }

    #[allow(clippy::too_many_arguments)]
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
                let eff_dur = if self.media.duration_secs > 0.0 {
                    self.media.duration_secs
                } else if self.has_expanded_lyrics() {
                    self.lyrics.duration_secs.unwrap_or(0.0)
                } else {
                    0.0
                };
                if eff_dur > 0.0 {
                    let target = (ratio as f64 * eff_dur).round();
                    self.display_pos_secs = target;
                    self.smtc_anchor = None;
                    self.last_pos_tick = Instant::now();
                    if is_release {
                        self.seek_hold_until =
                            Some(Instant::now() + std::time::Duration::from_millis(1200));
                        effects.push(UiEffect::MediaCmd(MediaCommand::Seek(target)));
                    }
                }
            }
            SliderId::Volume => {
                let lvl = val.round().clamp(0.0, 100.0) as u32;
                let next_muted = lvl == 0;
                if self.volume.level != lvl || self.volume.muted != next_muted {
                    self.volume = VolumeState {
                        level: lvl,
                        muted: next_muted,
                    };
                    effects.push(UiEffect::SetVolume(lvl));
                }
                if !self.expanded {
                    self.volume_hud_until =
                        Some(Instant::now() + std::time::Duration::from_millis(1600));
                }
            }
            SliderId::Mixer(id) => {
                self.set_mixer_level(id, val.round() as u32, is_release, effects);
            }
            SliderId::Brightness => {
                if self.control_center.brightness_supported {
                    let pct = val.round().clamp(0.0, 100.0) as u8;
                    let now = Instant::now();
                    self.cc_brightness_hold_until =
                        Some(now + std::time::Duration::from_millis(600));
                    self.cc_brightness_set_at = Some(now);
                    let changed = self.control_center.brightness != pct;
                    self.control_center.brightness = pct;
                    let due = is_release
                        || self
                            .cc_brightness_last_sent
                            .map(|t| now.duration_since(t) >= std::time::Duration::from_millis(35))
                            .unwrap_or(true);
                    if (changed && due) || is_release {
                        self.cc_brightness_last_sent = Some(now);
                        effects.push(UiEffect::SetBrightness(pct));
                    }
                }
            }
            SliderId::AnimSpeed => {
                self.config.animation_speed = ((val * 20.0).round() / 20.0).clamp(0.3, 2.0);
            }
            SliderId::LyricsTransSpeed => {
                self.config.lyrics_transition_speed = ((val * 20.0).round() / 20.0).clamp(0.3, 2.5);
            }
            SliderId::LyricsExpandedFontScale => {
                self.config.lyrics_expanded_font_scale = (val / 100.0).clamp(0.80, 1.80);
            }
            SliderId::LyricsOffset => {
                self.config.lyrics_offset_secs = ((val * 10.0).round() / 10.0).clamp(-5.0, 5.0);
                self.sync_active_lyric(Instant::now(), 0.0);
            }
            SliderId::LyricsBtOffset => {
                self.config.lyrics_bt_offset_secs =
                    ((val * 10.0).round() / 10.0).clamp(-5.0, 5.0);
                self.sync_active_lyric(Instant::now(), 0.0);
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
            SliderId::NotifDuration => {
                let secs = val.round().clamp(2.0, 15.0) as u32;
                self.config.notif_duration_ms = secs * 1000;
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
            FieldId::AnimSpeed => format!("{:.2}", self.config.animation_speed),
            FieldId::LyricsTransSpeed => format!("{:.2}", self.config.lyrics_transition_speed),
            FieldId::LyricsExpandedFontScale => {
                format!("{}", (self.config.lyrics_expanded_font_scale * 100.0).round() as u32)
            }
            FieldId::LyricsOffset => format!("{:.1}", self.config.lyrics_offset_secs),
            FieldId::LyricsBtOffset => format!("{:.1}", self.config.lyrics_bt_offset_secs),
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
            FieldId::NotifDuration => ((self.config.notif_duration_ms + 500) / 1000)
                .clamp(2, 15)
                .to_string(),
            FieldId::IslandScale => format!("{}", (self.config.scale * 100.0).round() as u32),
            FieldId::SpotifyClientId => self.config.spotify_client_id.clone(),
            FieldId::MusicSearch => self.search_query.clone(),
            FieldId::WeatherCity => self.config.weather_city.clone(),
            FieldId::SettingsSearch => self.settings_search_query.clone(),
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
            FieldId::AnimSpeed => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.animation_speed = v.clamp(0.3, 2.0);
                } else {
                    changed = false;
                }
            }
            FieldId::LyricsTransSpeed => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.lyrics_transition_speed = v.clamp(0.3, 2.5);
                } else {
                    changed = false;
                }
            }
            FieldId::LyricsExpandedFontScale => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.lyrics_expanded_font_scale = (v / 100.0).clamp(0.80, 1.80);
                } else {
                    changed = false;
                }
            }
            FieldId::LyricsOffset => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.lyrics_offset_secs =
                        ((v * 10.0).round() / 10.0).clamp(-60.0, 60.0);
                    self.sync_active_lyric(Instant::now(), 0.0);
                } else {
                    changed = false;
                }
            }
            FieldId::LyricsBtOffset => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.lyrics_bt_offset_secs =
                        ((v * 10.0).round() / 10.0).clamp(-60.0, 60.0);
                    self.sync_active_lyric(Instant::now(), 0.0);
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
            FieldId::NotifDuration => {
                if let Ok(v) = raw.parse::<u32>() {
                    self.config.notif_duration_ms = v.clamp(2, 15) * 1000;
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
            FieldId::SpotifyClientId => {
                self.config.spotify_client_id = raw;
            }
            FieldId::MusicSearch => {
                self.search_query = raw.clone();
                changed = false;
                let had_pending = self.search_debounce_at.take().is_some();
                if !raw.is_empty() {
                    if !had_pending {
                        if let Some(top) = self.search_results.first().cloned() {
                            self.record_recent_track(top.clone());
                            effects.push(UiEffect::LaunchTrack {
                                track: top,
                                target: self.search_target,
                            });
                        } else {
                            self.search_loading = true;
                            effects.push(UiEffect::SearchMusic {
                                query: raw,
                                target: self.search_target,
                            });
                        }
                    } else {
                        self.search_loading = true;
                        effects.push(UiEffect::SearchMusic {
                            query: raw,
                            target: self.search_target,
                        });
                    }
                }
            }
            FieldId::WeatherCity => {
                self.config.weather_city = raw;
                effects.push(UiEffect::RefreshWeather { force: true });
            }
            FieldId::SettingsSearch => {
                self.settings_search_query = raw.clone();
                changed = false;
                if !raw.is_empty() {
                    let lang = Lang::from_code(&self.config.language);
                    if let Some(first) = search_settings_catalog(&raw, lang).first() {
                        self.studio_tab = first.tab;
                        self.scroll_y = first.scroll_y;
                        self.jump_row = Some((first.title, None));
                        self.settings_search_query.clear();
                    }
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
        self.lyrics_stage_rect = None;

        // Decode updated album art lazily on GPU only when thumbnail_id changes,
        // filtering out temporary transparent-corner browser icons (Chrome/Edge logo flash!)
        // and holding the previous artwork cleanly until real artwork arrives!
        if self.media.thumbnail_id != self.art_id {
            self.art_id = self.media.thumbnail_id;
            if let Some(bytes) = self.media.thumbnail_bytes.take() {
                if let Some(decoded) = r.decode_art(&bytes) {
                    let is_browser = matches!(
                        self.media.app_name.as_str(),
                        "Chrome"
                            | "Edge"
                            | "Cốc Cốc"
                            | "Brave"
                            | "Opera"
                            | "Vivaldi"
                            | "Firefox"
                            | "Zen"
                    );
                    if !(is_browser && decoded.is_placeholder_icon) {
                        self.art = Some(decoded);
                    }
                }
            } else if self.media.thumbnail_id == 0 {
                self.art = None;
            }
        } else if self.media.thumbnail_bytes.is_some() {
            self.media.thumbnail_bytes = None;
        }

        // Measure dynamic idle pill width only when collapsed/idle inputs change (zero per-frame DirectWrite allocs!)
        if !self.show_studio() {
            let minute = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                / 60;
            let sig = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                self.media.has_session.hash(&mut h);
                self.config.show_media_in_idle.hash(&mut h);
                self.config.show_clock.hash(&mut h);
                self.config.clock_24h.hash(&mut h);
                self.config.show_sys_stats.hash(&mut h);
                self.config.telemetry_cpu_pct.hash(&mut h);
                self.config.telemetry_cpu_temp.hash(&mut h);
                self.config.telemetry_ram_pct.hash(&mut h);
                self.config.telemetry_gpu_pct.hash(&mut h);
                self.config.telemetry_gpu_temp.hash(&mut h);
                self.config.telemetry_show_prefix.hash(&mut h);
                self.config.telemetry_temp_hot_only.hash(&mut h);
                self.config.show_fps_overlay.hash(&mut h);
                self.config.show_battery.hash(&mut h);
                self.stats.has_battery.hash(&mut h);
                self.stats.is_charging.hash(&mut h);
                self.config.show_privacy_dots.hash(&mut h);
                self.stats.camera_active.hash(&mut h);
                self.stats.mic_active.hash(&mut h);
                self.stats.battery_percent.hash(&mut h);
                self.stats.cpu_percent.hash(&mut h);
                self.stats.cpu_temp_c.hash(&mut h);
                self.stats.ram_percent.hash(&mut h);
                self.stats.gpu_percent.hash(&mut h);
                self.stats.gpu_temp_c.hash(&mut h);
                self.live_fps.hash(&mut h);
                self.focus_running.hash(&mut h);
                (if self.focus_running { self.focus_rem_secs } else { 0 }).hash(&mut h);
                (self.config.scale * 100.0).round().to_bits().hash(&mut h);
                (self.config.font_scale * 100.0).round().to_bits().hash(&mut h);
                self.config.font_family.hash(&mut h);
                self.config.sign().map(|(i, _)| i).hash(&mut h);
                minute.hash(&mut h);
                h.finish()
            };
            if sig != self.idle_width_sig {
                self.idle_width_sig = sig;
                self.update_idle_width(r);
            }

            // Compute Lyric Pill width: dynamic per-sentence spring OR fixed per-song longest line!
            if self.is_lyric_pill_active() {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                self.config.lyrics_show_icon.hash(&mut h);
                self.config.lyrics_idle_lines.hash(&mut h);
                self.config.lyrics_dynamic_width.hash(&mut h);
                self.config.lyrics_align.hash(&mut h);
                (self.lyrics.status as u8).hash(&mut h);
                self.lyrics.lines.len().hash(&mut h);
                self.lyrics.track_key.hash(&mut h);
                self.media.title.hash(&mut h);
                self.media.artist.hash(&mut h);
                // Always re-evaluate width & wrap state when active sentence changes!
                self.lyric_line_idx.hash(&mut h);
                self.lyric_is_real.hash(&mut h);
                self.lyric_cur_text.hash(&mut h);
                (self.config.scale * 100.0).round().to_bits().hash(&mut h);
                (self.config.font_scale * 100.0)
                    .round()
                    .to_bits()
                    .hash(&mut h);
                self.config.font_family.hash(&mut h);
                self.config.dock_position.hash(&mut h);
                let lyr_sig = h.finish();
                if lyr_sig != self.lyric_pill_w_sig {
                    self.lyric_pill_w_sig = lyr_sig;
                    self.update_lyric_pill_width(r);
                }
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

        let notch = self.is_notch_mode();
        let tucked_lip = self.config.auto_hide_edge && !self.expand_up && ch < 16.0;
        let pass_mul = if self.ctrl_passthrough {
            0.42
        } else if tucked_lip {
            0.55
        } else {
            1.0
        };
        let (cap_y, cap_h) = if notch && !tucked_lip {
            (cy - cr, ch + cr)
        } else {
            (cy, ch)
        };

        // Sync real-time DWM GPU Gaussian-blurred backdrop strictly to our morphing capsule!
        r.sync_backdrop(
            cx,
            cap_y,
            cw,
            cap_h,
            cr,
            &self.config.glass_preset,
            if tucked_lip { 0.0 } else { pass_mul },
        );

        if notch && !tucked_lip {
            r.push_rect_clip(0.0, 0.0, CANVAS_W, CANVAS_H);
        }
        if tucked_lip {
            // Ultra-minimal translucent top-edge lip (unobtrusive over browser tabs, reveals on hover)
            let (fill, rim) = edge_lip_colors(self.config.sign().map(|(_, z)| z));
            r.fill_rounded_rect(cx, cy, cw, ch, cr, fill);
            r.draw_rounded_rect(cx, cy, cw, ch, cr, 0.75, rim);
        } else {
            r.draw_liquid_capsule(
                cx,
                cap_y,
                cw,
                cap_h,
                cr,
                &self.config.glass_preset,
                self.config.zodiac.as_deref(),
                self.config.glass_opacity * pass_mul,
                self.config.specular_intensity * pass_mul,
                self.config.shadow_intensity * pass_mul,
                self.show_studio(),
                ambient_art,
                ambient_opacity * pass_mul,
            );
        }
        if notch && !tucked_lip {
            r.pop_rect_clip();
        }

        // Clip interior cleanly inside capsule bounds
        r.push_rect_clip(cx + 2.0, cy + 2.0, (cw - 4.0).max(1.0), (ch - 4.0).max(1.0));

        let scale_now = self.config.scale.clamp(0.85, 1.25);
        if tucked_lip || ch < 20.0 {
            // Slim edge lip: skip interior text/icons cleanly
        } else if self.show_studio() && ch > 230.0 {
            self.render_studio(r, cx, cy, cw, ch, accent, &family, fscale, base_w, crisp);
        } else if self.show_now_playing() && ch > (90.0 * scale_now) {
            // A picked zodiac sign owns the accent; album-art tint would override it.
            let media_accent = if self.config.ambient_glow
                && self.media.has_session
                && self.config.zodiac.is_none()
            {
                self.art
                    .as_ref()
                    .map(|a| vibrant_art_accent(a.tint))
                    .unwrap_or(accent)
            } else {
                accent
            };
            self.render_now_playing(r, cx, cy, cw, ch, media_accent, &family, fscale, base_w, crisp);
        } else if self.show_vol_hud() && cw > 210.0 {
            self.render_volume_hud(r, cx, cy, cw, ch, accent, &family, fscale, crisp);
        } else if self.show_system_hud() && cw > 180.0 {
            self.render_system_hud(r, cx, cy, cw, ch, accent, &family, fscale, crisp);
        } else if self.show_notif_banner() && ch > 54.0 {
            self.render_notif_banner(r, cx, cy, cw, ch, &family, fscale, base_w, crisp);
        } else {
            self.render_idle_pill(r, cx, cy, cw, ch, accent, &family, fscale, base_w, crisp);
        }

        r.pop_rect_clip();
        r.end_frame_dirty(!self.config.uncap_fps, cx, cy, cw, ch);
        self.dirty = std::mem::take(&mut self.redraw);
    }

    /// Resolves `(prev2, prev, cur, next)` non-empty lyric texts around active playback time (0 allocs!).
    fn resolve_lyric_window(&self) -> (&str, &str, &str, &str) {
        let lines = &self.lyrics.lines;
        let find_prev_ne = |from: usize, skip: usize| -> &str {
            let mut rem = skip;
            for i in (0..from).rev() {
                let txt = lines[i].text.trim();
                if !txt.is_empty() {
                    if rem == 0 {
                        return txt;
                    }
                    rem -= 1;
                }
            }
            ""
        };
        let find_next_ne = |from_inclusive: usize, skip: usize| -> &str {
            let mut rem = skip;
            for l in lines.iter().skip(from_inclusive) {
                let txt = l.text.trim();
                if !txt.is_empty() {
                    if rem == 0 {
                        return txt;
                    }
                    rem -= 1;
                }
            }
            ""
        };

        if let Some(idx) = self.lyric_line_idx {
            let cur = lines.get(idx).map(|l| l.text.trim()).unwrap_or("");
            (
                find_prev_ne(idx, 1),
                find_prev_ne(idx, 0),
                cur,
                find_next_ne(idx + 1, 0),
            )
        } else {
            let total_delay =
                crate::lyrics::BASE_LYRIC_DELAY_SECS + self.effective_lyrics_offset();
            let next_start = lines
                .partition_point(|l| l.time_secs <= (self.display_pos_secs - total_delay).max(0.0));
            let intro_label = if !self.lyric_cur_text.is_empty() {
                self.lyric_cur_text.as_str()
            } else {
                self.media.title.trim()
            };
            (
                find_prev_ne(next_start, 1),
                find_prev_ne(next_start, 0),
                intro_label,
                find_next_ne(next_start, 0),
            )
        }
    }

    fn update_lyric_pill_width(&mut self, r: &mut NativeRenderer) {
        let s = self.config.scale.clamp(0.85, 1.25);
        let family = self.config.font_family.clone();
        let eff_fscale = self.config.font_scale.clamp(0.85, 1.35) * s;
        let active_sz = 12.8 * eff_fscale;
        let sub_sz = 11.0 * eff_fscale;

        let extra = if self.config.lyrics_show_icon {
            66.0 * s
        } else {
            40.0 * s
        };
        let min_w = if self.config.lyrics_show_icon {
            170.0 * s
        } else {
            145.0 * s
        };
        let max_w = (if self.config.lyrics_show_icon {
            480.0 * s
        } else {
            460.0 * s
        })
        .min(CANVAS_W - 24.0);
        let max_text_w = (max_w - extra).max(150.0);
        let has_ready = self.has_expanded_lyrics();
        let cfg_lines = self.config.lyrics_idle_lines.clamp(1, 3);
        let vis_lines = if has_ready && self.lyric_is_real {
            cfg_lines
        } else {
            1
        };
        // Sleek horizontal column (`280 * eff_fscale` in 1-line mode, `258 * eff_fscale` in 2/3-line mode)
        // so medium 45-85 char lyrics ALWAYS stay on 2 balanced lines instead of splitting into 3!
        let base_col_w = (if cfg_lines == 1 {
            280.0 * eff_fscale
        } else {
            258.0 * eff_fscale
        })
        .min(max_text_w);

        // In Fixed Width mode, compute BOTH column width (preserving 2-line wraps & full font size!)
        // AND fixed box height ONCE per song so the card stays rock-solid!
        let col_w = if !self.config.lyrics_dynamic_width && has_ready {
            let song_sig = format!(
                "{}|{}|{}|{:.2}|{:.2}|{}",
                self.lyrics.track_key,
                family,
                cfg_lines,
                eff_fscale,
                base_col_w,
                self.is_taskbar_docked() as u8
            );
            if self.lyric_fixed_song_key != song_sig || self.lyric_fixed_col_w < 10.0 {
                let non_empty: Vec<&str> = self
                    .lyrics
                    .lines
                    .iter()
                    .map(|l| l.text.trim())
                    .filter(|t| !t.is_empty())
                    .collect();
                let active_wt = if cfg_lines == 1 { 600 } else { 700 };
                let active_sp = measure_space_width(r, &family, active_sz, active_wt);
                let mut widths: Vec<f32> = Vec::with_capacity(non_empty.len());
                let mut pass1_counts: Vec<u8> = Vec::with_capacity(non_empty.len());
                let mut min_preserve_wrap_w = 0.0f32;
                for &txt in &non_empty {
                    let blk = score_wrap_lyric_dp_with_space(
                        r, txt, base_col_w, max_text_w, &family, active_sz, active_wt, active_sp,
                    );
                    let lc = blk.lines.len().clamp(1, 4) as u8;
                    pass1_counts.push(lc);
                    let w = blk.widths.iter().copied().fold(0.0f32, f32::max);
                    if w > 1.0 {
                        widths.push(w);
                        // Preserve enough column width so sentences that fit on 2 balanced lines
                        // NEVER get squeezed into 3 short lines inside Fixed mode!
                        if blk.lines.len() >= 2 && w > min_preserve_wrap_w {
                            min_preserve_wrap_w = w;
                        }
                    }
                }
                let compact_w = if widths.is_empty() {
                    base_col_w
                } else {
                    widths.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let p90_idx = ((widths.len() - 1) * 9) / 10;
                    widths[p90_idx]
                        .max(min_preserve_wrap_w + 2.0)
                        .clamp(185.0 * eff_fscale, base_col_w)
                };

                // Precompute exact fixed height across every real 1/2/3-sentence window of the song
                let active_lh = (12.8 * eff_fscale * 1.26).max(15.5 * s);
                let sub_lh = (11.0 * eff_fscale * 1.26).max(14.0 * s);
                let sentence_gap = 7.5 * s;
                let fit_lim = compact_w.max(150.0 * s);
                let reuse_pass1 = (compact_w - base_col_w).abs() < 1.0;
                let act_counts: Vec<u8> = if reuse_pass1 {
                    pass1_counts
                } else {
                    let mut v = Vec::with_capacity(non_empty.len());
                    for &txt in &non_empty {
                        let ba = score_wrap_lyric_dp_with_space(
                            r, txt, compact_w, fit_lim, &family, active_sz, active_wt, active_sp,
                        );
                        v.push(ba.lines.len().clamp(1, 4) as u8);
                    }
                    v
                };
                let mut sub_counts: Vec<u8> = if cfg_lines >= 2 {
                    Vec::with_capacity(non_empty.len())
                } else {
                    Vec::new()
                };
                if cfg_lines >= 2 {
                    let sub_sp = measure_space_width(r, &family, sub_sz, 500);
                    for (i, &txt) in non_empty.iter().enumerate() {
                        if act_counts[i] == 1 {
                            sub_counts.push(1);
                        } else {
                            let bs = score_wrap_lyric_dp_with_space(
                                r, txt, compact_w, fit_lim, &family, sub_sz, 500, sub_sp,
                            );
                            sub_counts.push(bs.lines.len().clamp(1, 4) as u8);
                        }
                    }
                }
                let mut win_heights: Vec<f32> = Vec::with_capacity(non_empty.len());
                for i in 0..non_empty.len() {
                    let ah = (active_lh * act_counts[i] as f32).max(16.5 * s);
                    let wh = match cfg_lines {
                        3 => {
                            let ph = if i > 0 {
                                (sub_lh * sub_counts[i - 1] as f32).max(14.0 * s)
                            } else {
                                14.0 * s
                            };
                            let nh = if i + 1 < non_empty.len() {
                                (sub_lh * sub_counts[i + 1] as f32).max(14.0 * s)
                            } else {
                                14.0 * s
                            };
                            ph + sentence_gap + ah + sentence_gap + nh + 24.0 * s
                        }
                        2 => {
                            let nh = if i + 1 < non_empty.len() {
                                (sub_lh * sub_counts[i + 1] as f32).max(14.0 * s)
                            } else {
                                14.0 * s
                            };
                            ah + sentence_gap + nh + 24.0 * s
                        }
                        _ => {
                            let min_h = self.compact_pill_h(s);
                            let pad_v = if act_counts[i] >= 2 {
                                22.0 * s
                            } else if self.is_taskbar_docked() {
                                16.0 * s
                            } else {
                                18.0 * s
                            };
                            (ah + pad_v).max(min_h)
                        }
                    };
                    win_heights.push(wh);
                }
                let min_fixed_h = if cfg_lines == 1 {
                    self.compact_pill_h(s)
                } else {
                    40.0 * s
                };
                let fixed_h = if win_heights.is_empty() {
                    min_fixed_h
                } else {
                    win_heights
                        .sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    // For 1-line mode use P95 + generous 86 DIP cap so 3-4 line rap bars NEVER crowd the border!
                    // For 2/3-line mode keep P80 so normal windows stay snug without tall voids.
                    let idx = if cfg_lines == 1 {
                        ((win_heights.len() - 1) * 19) / 20
                    } else {
                        ((win_heights.len() - 1) * 4) / 5
                    };
                    let max_cap = match cfg_lines {
                        3 => 132.0 * eff_fscale,
                        2 => 96.0 * eff_fscale,
                        _ => 86.0 * eff_fscale,
                    };
                    win_heights[idx].clamp(min_fixed_h, max_cap)
                };
                self.lyric_fixed_col_w = compact_w;
                self.lyric_fixed_h = fixed_h.min(CANVAS_H - 20.0).ceil();
                self.lyric_fixed_song_key = song_sig;
            }
            self.lyric_fixed_col_w
        } else {
            base_col_w
        };

        let mut max_line_w = 0.0f32;
        let mut prev_sub: u8 = 1;
        let mut active_sub: u8 = 1;
        let mut next_sub: u8 = 1;
        let active_wt = if vis_lines == 1 { 600 } else { 700 };

        if has_ready && self.lyric_is_real {
            let (prev2_txt, prev_txt, cur_txt, next_txt) = self.resolve_lyric_window();
            let prev2_s = prev2_txt.to_string();
            let prev_s = prev_txt.to_string();
            let cur_s = cur_txt.to_string();
            let next_s = next_txt.to_string();
            let prev_anim_s = self.lyric_prev_text.clone();

            let fit_lim = if self.config.lyrics_dynamic_width {
                max_text_w
            } else {
                col_w.max(140.0 * s)
            };

            let blk_cur =
                score_wrap_lyric_dp(r, &cur_s, col_w, fit_lim, &family, active_sz, active_wt);
            let cur_w = blk_cur.widths.iter().copied().fold(0.0f32, f32::max);
            active_sub = blk_cur.lines.len().clamp(1, 4) as u8;

            let blk_next = if vis_lines >= 2 && !next_s.is_empty() {
                let raw =
                    score_wrap_lyric_dp(r, &next_s, col_w, fit_lim, &family, active_sz, active_wt);
                restyle_wrapped_block(r, raw, fit_lim, &family, sub_sz, 500)
            } else {
                WrappedBlock::default()
            };
            let next_w = blk_next.widths.iter().copied().fold(0.0f32, f32::max);
            next_sub = blk_next.lines.len().clamp(1, 4) as u8;

            let blk_prev = if vis_lines >= 2 && !prev_s.is_empty() {
                let raw =
                    score_wrap_lyric_dp(r, &prev_s, col_w, fit_lim, &family, active_sz, active_wt);
                let (psz, pwt) = if vis_lines == 2 {
                    (12.4 * eff_fscale, 700)
                } else {
                    (sub_sz, 500)
                };
                restyle_wrapped_block(r, raw, fit_lim, &family, psz, pwt)
            } else {
                WrappedBlock::default()
            };
            let prev_w = if vis_lines >= 3 {
                blk_prev.widths.iter().copied().fold(0.0f32, f32::max)
            } else {
                0.0
            };
            prev_sub = blk_prev.lines.len().clamp(1, 4) as u8;

            let blk_prev2 = if vis_lines >= 3 && !prev2_s.is_empty() {
                let raw = score_wrap_lyric_dp(
                    r, &prev2_s, col_w, fit_lim, &family, active_sz, active_wt,
                );
                restyle_wrapped_block(r, raw, fit_lim, &family, sub_sz, 500)
            } else {
                WrappedBlock::default()
            };

            let blk_prev_anim = if vis_lines == 1 && !prev_anim_s.is_empty() {
                score_wrap_lyric_dp(r, &prev_anim_s, col_w, fit_lim, &family, active_sz, 600)
            } else {
                WrappedBlock::default()
            };

            self.lyric_cache_prev2 = blk_prev2;
            self.lyric_cache_prev = blk_prev;
            self.lyric_cache_cur = blk_cur;
            self.lyric_cache_next = blk_next;
            self.lyric_cache_prev_anim = blk_prev_anim;

            // Chromium Step C: shrink-wrap container tightly to `max(line_widths)` (zero empty right/left space!)
            if self.config.lyrics_dynamic_width {
                max_line_w = (cur_w.max(next_w).max(prev_w) + 2.0 * s).min(max_text_w);
            } else {
                max_line_w = (col_w.max(cur_w).max(next_w).max(prev_w) + 2.0 * s).min(max_text_w);
            }
        } else {
            self.lyric_cache_prev2 = WrappedBlock::default();
            self.lyric_cache_prev = WrappedBlock::default();
            self.lyric_cache_cur = WrappedBlock::default();
            self.lyric_cache_next = WrappedBlock::default();
            self.lyric_cache_prev_anim = WrappedBlock::default();
        }
        if max_line_w < 10.0 {
            // Fallback song title: NEVER 2-line wrap, NEVER truncate — expands cleanly or ping-pong scrolls!
            let fb = self.lyric_fallback_text();
            let w = r.measure_text_width(&fb, &family, active_sz, 600).ceil();
            max_line_w = (w + 10.0 * s).min(max_text_w);
            prev_sub = 1;
            active_sub = 1;
            next_sub = 1;
        }

        self.lyric_prev_sublines = prev_sub;
        self.lyric_active_sublines = active_sub;
        self.lyric_next_sublines = next_sub;
        self.lyric_pill_measured_w = (max_line_w + extra).clamp(min_w, max_w).ceil();
        self.lyric_cur_w = 0.0;
        self.lyric_scroll_px = 0.0;
    }

    fn update_idle_width(&mut self, r: &mut NativeRenderer) {
        let s = self.config.scale.clamp(0.85, 1.25);
        let family = self.config.font_family.clone();
        let fscale = self.config.font_scale.clamp(0.85, 1.35) * s;

        let has_media = self.config.show_media_in_idle && self.media.has_session;
        let has_bat = self.config.show_battery && self.stats.has_battery;
        let has_priv =
            self.config.show_privacy_dots && (self.stats.camera_active || self.stats.mic_active);
        let has_focus = self.focus_running;
        let has_right = has_focus
            || self.config.show_clock
            || has_bat
            || (self.config.show_sys_stats && self.config.any_telemetry_metric_enabled())
            || self.config.show_fps_overlay
            || has_priv;

        // Compact minimal media group: album art + equalizer bars (song title hidden!)
        let thumb_sz = 22.0 * s;
        let eq_w = 16.5 * s;
        let media_gap = 8.0 * s;
        let left_w = if has_media {
            thumb_sz + media_gap + eq_w
        } else {
            0.0
        };

        let focus_str = if has_focus {
            Some(format!(
                "{:02}:{:02}",
                self.focus_rem_secs / 60,
                self.focus_rem_secs % 60
            ))
        } else {
            None
        };
        let focus_w = focus_str
            .as_ref()
            .map(|t| {
                let w = r
                    .measure_text_width(t, &family, 12.2 * fscale, 700)
                    .max(r.measure_text_width("88:88", &family, 12.2 * fscale, 700));
                (w + 12.0 * s).ceil()
            })
            .unwrap_or(0.0);

        let clk_str = if self.config.show_clock {
            Some(format_clock_now(self.config.clock_24h))
        } else {
            None
        };
        let clk_w = clk_str
            .as_ref()
            .map(|t| {
                let tmpl = if self.config.clock_24h {
                    "88:88"
                } else {
                    "12:88 PM"
                };
                let w = r
                    .measure_text_width(t, &family, 13.0 * fscale, 600)
                    .max(r.measure_text_width(tmpl, &family, 13.0 * fscale, 600));
                (w + 2.0 * s).ceil()
            })
            .unwrap_or(0.0);

        let bat_str = if has_bat {
            Some(format!("{}%", self.stats.battery_percent))
        } else {
            None
        };
        let bat_txt_w = bat_str
            .as_ref()
            .map(|t| {
                r.measure_text_width(t, &family, 12.0 * fscale, 600)
                    .max(r.measure_text_width("100%", &family, 12.0 * fscale, 600))
                    .ceil()
            })
            .unwrap_or(0.0);
        let bat_icon_adv = (25.0 * s).round();
        let bat_w = if has_bat { bat_icon_adv + bat_txt_w } else { 0.0 };

        let mut sys_segs = if self.config.show_sys_stats {
            build_telemetry_segments(&self.config, &self.stats)
        } else {
            Vec::new()
        };
        let mut sys_w = 0.0f32;
        if !sys_segs.is_empty() {
            for seg in &mut sys_segs {
                let w = r
                    .measure_text_width(&seg.text, &family, 11.5 * fscale, 600)
                    .max(r.measure_text_width(seg.measure_tmpl, &family, 11.5 * fscale, 600));
                seg.width = w;
                sys_w += w;
            }
            sys_w = (sys_w + 2.0 * s).ceil();
        }

        let fps_str = if self.config.show_fps_overlay {
            Some(format!("{}Hz", self.live_fps))
        } else {
            None
        };
        let fps_w = fps_str
            .as_ref()
            .map(|t| {
                let w = r
                    .measure_text_width(t, &family, 11.5 * fscale, 700)
                    .max(r.measure_text_width("240Hz", &family, 11.5 * fscale, 700));
                (w + 2.0 * s).ceil()
            })
            .unwrap_or(0.0);

        let priv_w = if has_priv {
            let dots = (self.stats.camera_active as usize) + (self.stats.mic_active as usize);
            (dots as f32 * 8.0 * s + (dots.saturating_sub(1) as f32) * 4.0 * s).ceil()
        } else {
            0.0
        };

        // Active zodiac glass: its glyph leads the pill (14 DIP + 8 DIP gap).
        let zg = if self.config.sign().is_some() {
            22.0 * s
        } else {
            0.0
        };

        let gap_sm = (8.0 * s).round();
        let gap_md = (9.0 * s).round();
        let mut right_w = 0.0f32;
        let mut r_items = 0;
        if focus_w > 0.0 {
            right_w += focus_w;
            r_items += 1;
        }
        if clk_w > 0.0 {
            if r_items > 0 {
                right_w += gap_sm;
            }
            right_w += clk_w;
            r_items += 1;
        }
        if bat_w > 0.0 {
            if r_items > 0 {
                right_w += gap_md;
            }
            right_w += bat_w;
            r_items += 1;
        }
        if sys_w > 0.0 {
            if r_items > 0 {
                right_w += gap_sm;
            }
            right_w += sys_w;
            r_items += 1;
        }
        if fps_w > 0.0 {
            if r_items > 0 {
                right_w += gap_sm;
            }
            right_w += fps_w;
            r_items += 1;
        }
        if priv_w > 0.0 {
            if r_items > 0 {
                right_w += gap_sm;
            }
            right_w += priv_w;
        }

        self.idle_metrics = IdleTextMetrics {
            focus_str,
            focus_w,
            clk_str,
            clk_w,
            bat_str,
            bat_txt_w,
            bat_w,
            sys_segs,
            sys_w,
            fps_str,
            fps_w,
            priv_w,
            right_total: right_w,
            zodiac_w: zg,
        };

        let left_pad = if has_media { 9.0 * s } else { 14.0 * s };
        let right_pad = if has_priv { 11.0 * s } else { 14.0 * s };
        let group_gap = 12.0 * s;

        let total = if has_media && has_right {
            (left_pad + zg + left_w + group_gap + right_w + right_pad).ceil()
        } else if has_media {
            (left_w + 18.0 * s + zg).ceil()
        } else if has_right {
            (right_w + 28.0 * s + zg).ceil()
        } else {
            // Nothing to show: a compact dot, just wide enough for the sign's glyph.
            self.compact_pill_h(s).round()
        };

        self.idle_measured_w = total.clamp(self.compact_pill_h(s).round(), 490.0);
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
        if self.is_edge_tucked() {
            return;
        }
        let s = self.config.scale.clamp(0.85, 1.25);
        let eff_fscale = fscale * s;
        let mid_y = cy + ch * 0.5;
        let mid_x = cx + cw * 0.5;

        let has_media = self.config.show_media_in_idle && self.media.has_session;
        let has_bat = self.config.show_battery && self.stats.has_battery;
        let has_priv =
            self.config.show_privacy_dots && (self.stats.camera_active || self.stats.mic_active);
        let has_right = self.focus_running
            || self.config.show_clock
            || has_bat
            || (self.config.show_sys_stats && !self.idle_metrics.sys_segs.is_empty())
            || self.config.show_fps_overlay
            || has_priv;

        let thumb_sz = 22.0 * s;
        let thumb_r = 10.0 * s;
        let media_gap = 8.0 * s;
        let eq_w = 16.5 * s;
        let left_w = thumb_sz + media_gap + eq_w;
        let left_pad = 9.0 * s;
        let group_gap = 12.0 * s;

        // Dedicated Fixed-Width Compact Live Synced Lyrics Pill:
        // Auto-split sentences centered cleanly inside the pill; optional album art icon on left
        // (hides EQ bars & all right-side status widgets as requested!).
        if self.is_lyric_pill_active() {
            let (tx, tw) = if self.config.lyrics_show_icon {
                let art_x = cx + left_pad;
                let ty = mid_y - thumb_sz * 0.5;
                if let Some(ref art) = self.art {
                    r.draw_art_cover(art, art_x, ty, thumb_sz, thumb_sz, thumb_r);
                } else {
                    r.fill_rounded_rect(
                        art_x,
                        ty,
                        thumb_sz,
                        thumb_sz,
                        thumb_r,
                        Rgba::new(1.0, 1.0, 1.0, 0.14),
                    );
                    draw_music_icon(r, art_x + thumb_sz * 0.5, mid_y, 5.5 * s, accent);
                }
                let start = art_x + thumb_sz + 11.0 * s;
                (start, (cx + cw - 18.0 * s - start).max(24.0))
            } else {
                // Generous 20 DIP horizontal inset so 1-line & multi-line text never feels cramped near borders!
                let pad_x = 20.0 * s;
                (cx + pad_x, (cw - pad_x * 2.0).max(24.0))
            };
            let font_sz = 12.8 * eff_fscale;
            let lyr_align = self.lyric_text_align();
            let vis_lines = if self.has_expanded_lyrics() && self.lyric_is_real {
                self.config.lyrics_idle_lines.clamp(1, 3)
            } else {
                1
            };

            // Multi-line compact mode (2 or 3 rolling lines inside the collapsed pill — ZERO per-frame DirectWrite measuring!)
            if vis_lines >= 2 {
                let t = self.lyric_anim.clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - t).powi(3);
                // Clip strictly inside the flat vertical region with comfortable descender headroom
                r.push_rect_clip(tx, cy + 6.0 * s, tw, (ch - 12.0 * s).max(1.0));

                let active_lh = (12.8 * eff_fscale * 1.26).max(15.5 * s);
                let sub_lh = (11.0 * eff_fscale * 1.26).max(14.0 * s);
                let sentence_gap = 7.5 * s;

                if vis_lines == 2 {
                    let active_h = (active_lh * self.lyric_active_sublines.clamp(1, 4) as f32)
                        .max(16.5 * s);
                    let next_h =
                        (sub_lh * self.lyric_next_sublines.clamp(1, 4) as f32).max(14.0 * s);
                    let avail_h = (ch - 12.0 * s).max(24.0);
                    let gap = if active_h + sentence_gap + next_h > avail_h {
                        (avail_h - active_h - next_h).clamp(2.5 * s, sentence_gap)
                    } else {
                        sentence_gap
                    };
                    let total_h = active_h + gap + next_h;
                    let top_y = cy + (ch - total_h) * 0.5;
                    let shift = (18.0 * s) * (1.0 - ease);
                    if t < 0.999 && !self.lyric_cache_prev.lines.is_empty() {
                        let a = 0.96 * (1.0 - ease);
                        if a > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev,
                                tx,
                                top_y - active_lh - gap + shift,
                                tw,
                                active_lh,
                                family,
                                700,
                                Rgba::new(1.0, 1.0, 1.0, a),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        let a = 0.46 + (0.98 - 0.46) * ease;
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            top_y + shift,
                            tw,
                            active_h,
                            family,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, a),
                            lyr_align,
                            crisp,
                        );
                    }
                    if !self.lyric_cache_next.lines.is_empty() {
                        let a = 0.46 * ease;
                        if a > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_next,
                                tx,
                                top_y + active_h + gap + shift,
                                tw,
                                next_h,
                                family,
                                500,
                                Rgba::new(1.0, 1.0, 1.0, a),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                } else {
                    let prev_h =
                        (sub_lh * self.lyric_prev_sublines.clamp(1, 4) as f32).max(14.0 * s);
                    let active_h = (active_lh * self.lyric_active_sublines.clamp(1, 4) as f32)
                        .max(16.5 * s);
                    let next_h =
                        (sub_lh * self.lyric_next_sublines.clamp(1, 4) as f32).max(14.0 * s);
                    let avail_h = (ch - 12.0 * s).max(36.0);
                    let content_h = prev_h + active_h + next_h;
                    let gap = if content_h + sentence_gap * 2.0 > avail_h {
                        ((avail_h - content_h) * 0.5).clamp(2.5 * s, sentence_gap)
                    } else {
                        sentence_gap
                    };
                    let total_h = content_h + gap * 2.0;
                    let top_y = cy + (ch - total_h) * 0.5;
                    let prev_y = top_y;
                    let active_y = prev_y + prev_h + gap;
                    let next_y = active_y + active_h + gap;
                    let shift = (18.0 * s) * (1.0 - ease);
                    if t < 0.999 && !self.lyric_cache_prev2.lines.is_empty() {
                        let a = 0.34 * (1.0 - ease).powi(3);
                        if a > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev2,
                                tx,
                                prev_y - sub_lh - gap + shift,
                                tw,
                                sub_lh,
                                family,
                                500,
                                Rgba::new(1.0, 1.0, 1.0, a),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_prev.lines.is_empty() {
                        let a = 0.38 + (0.96 - 0.38) * (1.0 - ease);
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_prev,
                            tx,
                            prev_y + shift,
                            tw,
                            prev_h,
                            family,
                            500,
                            Rgba::new(1.0, 1.0, 1.0, a),
                            lyr_align,
                            crisp,
                        );
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        let a = 0.44 + (0.98 - 0.44) * ease;
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            active_y + shift,
                            tw,
                            active_h,
                            family,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, a),
                            lyr_align,
                            crisp,
                        );
                    }
                    if !self.lyric_cache_next.lines.is_empty() {
                        let a = 0.44 * ease;
                        if a > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_next,
                                tx,
                                next_y + shift,
                                tw,
                                next_h,
                                family,
                                500,
                                Rgba::new(1.0, 1.0, 1.0, a),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                }
                r.pop_rect_clip();
                return;
            }

            // Fallback song title (intro / instrumental break in 1-line mode):
            // NEVER 2-line wrap, NEVER truncate with "..."! Full width or smooth ping-pong scroll!
            if !self.lyric_is_real {
                let fb_owned;
                let fb: &str = if self.lyric_cur_text.is_empty() {
                    fb_owned = self.lyric_fallback_text();
                    &fb_owned
                } else {
                    self.lyric_cur_text.as_str()
                };
                let fb_sig = hash_measure_sig(fb, family, font_sz, 600);
                let fb_w = if self.fb_lyr_w_sig == fb_sig {
                    self.fb_lyr_w
                } else {
                    let w = r.measure_text_width(fb, family, font_sz, 600).ceil();
                    self.fb_lyr_w_sig = fb_sig;
                    self.fb_lyr_w = w;
                    w
                };
                let ov = (fb_w - tw + 8.0).max(0.0);
                self.lyric_overflow_px = ov;
                r.push_rect_clip(tx, cy + 2.0, tw, (ch - 4.0).max(1.0));
                if ov > 0.5 {
                    let off = ping_pong_offset(self.title_marquee_secs, ov, 26.0 * s);
                    r.draw_text(
                        fb,
                        tx - off,
                        cy,
                        fb_w + 24.0,
                        ch,
                        family,
                        font_sz,
                        600,
                        Rgba::new(1.0, 1.0, 1.0, 0.78),
                        TextAlign::Left,
                        crisp,
                    );
                } else {
                    let box_w = tw.max(fb_w + 16.0);
                    let draw_x = match lyr_align {
                        TextAlign::Left => tx,
                        TextAlign::Right => tx + tw - box_w,
                        TextAlign::Center => tx - (box_w - tw) * 0.5,
                    };
                    r.draw_text(
                        fb,
                        draw_x,
                        cy,
                        box_w,
                        ch,
                        family,
                        font_sz,
                        600,
                        Rgba::new(1.0, 1.0, 1.0, 0.78),
                        lyr_align,
                        crisp,
                    );
                }
                r.pop_rect_clip();
                return;
            }

            // Compact 1-line mode (uses cached DP-wrapped lines — ZERO per-frame DirectWrite measuring!)
            self.lyric_overflow_px = 0.0;
            self.lyric_scroll_px = 0.0;
            let t = self.lyric_anim.clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t).powi(4);
            let trans = self.config.lyrics_transition.as_str();
            let base_alpha = if self.lyric_is_real { 0.96 } else { 0.72 };

            r.push_rect_clip(tx, cy + 3.0 * s, tw, (ch - 6.0 * s).max(1.0));
            match trans {
                "none" => {
                    if !self.lyric_cache_cur.lines.is_empty() {
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy,
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, base_alpha),
                            lyr_align,
                            crisp,
                        );
                    }
                }
                "slide" => {
                    let slide_dist = 6.5 * s;
                    if t < 0.999 && !self.lyric_cache_prev_anim.lines.is_empty() {
                        let out_alpha = 0.92 * (1.0 - ease).powf(1.3);
                        if out_alpha > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev_anim,
                                tx,
                                cy - slide_dist * ease,
                                tw,
                                ch,
                                family,
                                600,
                                Rgba::new(1.0, 1.0, 1.0, out_alpha),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy + slide_dist * (1.0 - ease),
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, base_alpha * ease),
                            lyr_align,
                            crisp,
                        );
                    }
                }
                "wipe" => {
                    if t < 0.999 && !self.lyric_cache_prev_anim.lines.is_empty() {
                        let out_alpha = 0.70 * (1.0 - ease).powf(1.5);
                        if out_alpha > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev_anim,
                                tx,
                                cy,
                                tw,
                                ch,
                                family,
                                600,
                                Rgba::new(1.0, 1.0, 1.0, out_alpha),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        let reveal_w = (tw * ease).max(1.0);
                        r.push_rect_clip(tx, cy + 2.0, reveal_w, (ch - 4.0).max(1.0));
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy,
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, base_alpha * (0.25 + 0.75 * ease)),
                            lyr_align,
                            crisp,
                        );
                        r.pop_rect_clip();
                    }
                }
                "karaoke" => {
                    if !self.lyric_cache_cur.lines.is_empty() {
                        // Dim base layer for unsung portion
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy,
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, 0.36),
                            lyr_align,
                            crisp,
                        );
                        // Bright accent-tinted highlight swept SEQUENTIALLY line-by-line (line 1 -> line 2 -> ...)
                        let kp = self.karaoke_progress();
                        if kp > 0.002 {
                            let glow_col = Rgba::new(
                                (0.78 + accent.r * 0.22).min(1.0),
                                (0.78 + accent.g * 0.22).min(1.0),
                                (0.78 + accent.b * 0.22).min(1.0),
                                base_alpha,
                            );
                            draw_wrapped_block_karaoke(
                                r,
                                &self.lyric_cache_cur,
                                tx,
                                cy,
                                tw,
                                ch,
                                family,
                                600,
                                glow_col,
                                lyr_align,
                                crisp,
                                kp,
                            );
                        }
                    }
                }
                _ => {
                    // Default "fade": silky zero-jitter pure crossfade!
                    if t < 0.999 && !self.lyric_cache_prev_anim.lines.is_empty() {
                        let out_alpha = 0.92 * (1.0 - ease).powf(1.4);
                        if out_alpha > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev_anim,
                                tx,
                                cy,
                                tw,
                                ch,
                                family,
                                600,
                                Rgba::new(1.0, 1.0, 1.0, out_alpha),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy,
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, base_alpha * ease),
                            lyr_align,
                            crisp,
                        );
                    }
                }
            }
            r.pop_rect_clip();
            return;
        }

        let viz_style = self.config.visualizer_style.clone();
        let viz_bars = self.viz_smooth;
        let spec_beat = self.spectrum_beat;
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
            draw_visualizer_scaled(
                r,
                start_x + thumb_sz + media_gap,
                mid_y,
                s,
                is_playing,
                eq_phase,
                &viz_style,
                &viz_bars,
                spec_beat,
                accent,
            );
        };

        // Reuse pre-measured strings & widths from `update_idle_width` (ZERO DirectWrite layout allocs/frame!)
        // Anchor all compact status items to one unified integer origin & fixed compact pill height band
        // so numbers NEVER jitter relative to each other or vertically during expand/collapse morphs!
        let pill_h = self.compact_pill_h(s).round();
        let idle_alpha = if ch > pill_h + 2.0 {
            (1.0 - ((ch - pill_h) / 36.0).clamp(0.0, 1.0)).powf(1.4)
        } else if ch < pill_h - 2.0 {
            ((ch - 20.0) / (pill_h - 22.0).max(1.0)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if idle_alpha <= 0.02 {
            return;
        }
        let text_y = (mid_y - pill_h * 0.5).round();
        let locked_mid_y = text_y + pill_h * 0.5;
        let gap_sm = (8.0 * s).round();
        let gap_md = (9.0 * s).round();
        let bat_icon_adv = (25.0 * s).round();
        let right_total = self.idle_metrics.right_total;
        let m = &self.idle_metrics;

        let draw_right_group = |r: &mut NativeRenderer, raw_rx: f32| {
            let mut rx = raw_rx.round();
            if let Some(ref f_txt) = m.focus_str {
                let bh = (18.0 * s).min(pill_h - 8.0).max(14.0).round();
                let by = (locked_mid_y - bh * 0.5).round();
                r.fill_rounded_rect(
                    rx,
                    by,
                    m.focus_w,
                    bh,
                    bh * 0.5,
                    Rgba::new(1.0, 1.0, 1.0, 0.14 * idle_alpha),
                );
                r.draw_rounded_rect(
                    rx,
                    by,
                    m.focus_w,
                    bh,
                    bh * 0.5,
                    1.0,
                    Rgba::new(1.0, 1.0, 1.0, 0.34 * idle_alpha),
                );
                r.draw_text(
                    f_txt,
                    rx,
                    by,
                    m.focus_w,
                    bh,
                    family,
                    11.5 * eff_fscale,
                    700,
                    accent.with_alpha(accent.a * idle_alpha),
                    TextAlign::Center,
                    crisp,
                );
                rx += m.focus_w + gap_sm;
            }
            if let Some(ref clk) = m.clk_str {
                r.draw_text(
                    clk,
                    rx,
                    text_y,
                    m.clk_w + 4.0,
                    pill_h,
                    family,
                    13.0 * eff_fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96 * idle_alpha),
                    TextAlign::Left,
                    crisp,
                );
                rx += m.clk_w + gap_md;
            }
            if let Some(ref bat) = m.bat_str {
                if idle_alpha > 0.25 {
                    draw_battery_icon(
                        r,
                        rx,
                        locked_mid_y + 0.5 * s,
                        s,
                        self.stats.battery_percent,
                        self.stats.is_charging,
                    );
                }
                let bat_col = battery_tier_color(
                    self.stats.battery_percent,
                    self.stats.is_charging,
                    0.96 * idle_alpha,
                );
                r.draw_text(
                    bat,
                    rx + bat_icon_adv,
                    text_y,
                    m.bat_txt_w + 4.0,
                    pill_h,
                    family,
                    12.0 * eff_fscale,
                    600,
                    bat_col,
                    TextAlign::Left,
                    crisp,
                );
                rx += m.bat_w + gap_sm;
            }
            if !m.sys_segs.is_empty() {
                let mut sx = rx;
                for seg in &m.sys_segs {
                    r.draw_text(
                        &seg.text,
                        sx,
                        text_y,
                        seg.width + 4.0,
                        pill_h,
                        family,
                        11.5 * eff_fscale,
                        600,
                        thermal_color(seg.tone, idle_alpha),
                        TextAlign::Left,
                        crisp,
                    );
                    sx += seg.width;
                }
                rx += m.sys_w + gap_sm;
            }
            if let Some(ref fps) = m.fps_str {
                r.draw_text(
                    fps,
                    rx,
                    text_y,
                    m.fps_w + 4.0,
                    pill_h,
                    family,
                    11.5 * eff_fscale,
                    700,
                    accent.with_alpha(accent.a * idle_alpha),
                    TextAlign::Left,
                    crisp,
                );
                rx += m.fps_w + gap_sm;
            }
            if has_priv && m.priv_w > 0.0 {
                let mut dx = rx + (4.0 * s).round();
                if self.stats.camera_active {
                    r.fill_circle(dx, locked_mid_y, 5.2 * s, Rgba::u8(34, 197, 94, 0.28 * idle_alpha));
                    r.fill_circle(dx, locked_mid_y, 3.1 * s, Rgba::u8(34, 197, 94, idle_alpha));
                    dx += (12.0 * s).round();
                }
                if self.stats.mic_active {
                    r.fill_circle(dx, locked_mid_y, 5.2 * s, Rgba::u8(251, 146, 60, 0.28 * idle_alpha));
                    r.fill_circle(dx, locked_mid_y, 3.1 * s, Rgba::u8(251, 146, 60, idle_alpha));
                }
            }
        };

        // Leading zodiac glyph (sized by `update_idle_width`, which reserves `zodiac_w`).
        let zg = m.zodiac_w;
        let zsign = self.config.sign()
            .and_then(|(_, t)| crate::zodiac::sign(t.id).map(|sg| (sg, t.glow)));
        let draw_zglyph = |r: &mut NativeRenderer, x: f32| {
            if let (true, Some((sg, (gr, gg, gb)))) = (zg > 0.0, zsign) {
                let gs = 14.0 * s;
                r.stroke_glyph(sg.id, sg.glyph, x, mid_y - gs * 0.5, gs, 1.7 * s, Rgba::new(gr, gg, gb, 0.95));
            }
        };

        if has_media && has_right {
            // Clean tight Dynamic Island layout: concentric album art on left, status on right, no divider!
            let content_w = zg + left_w + group_gap + right_total;
            let start_x = if cw >= content_w + left_pad + 10.0 * s {
                cx + left_pad
            } else {
                (mid_x - content_w * 0.5).max(cx + 6.0 * s)
            };
            draw_zglyph(r, start_x);
            draw_media_group(
                r,
                start_x + zg,
                self.art.as_ref(),
                self.media.is_playing,
                self.eq_phase,
            );
            draw_right_group(r, start_x + zg + left_w + group_gap);
        } else if has_media {
            let start_x = mid_x - (zg + left_w) * 0.5;
            draw_zglyph(r, start_x);
            draw_media_group(
                r,
                start_x + zg,
                self.art.as_ref(),
                self.media.is_playing,
                self.eq_phase,
            );
        } else if has_right {
            let start_x = mid_x - (zg + right_total) * 0.5;
            draw_zglyph(r, start_x);
            draw_right_group(r, start_x + zg);
        } else {
            draw_zglyph(r, mid_x - 7.0 * s);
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
        r.draw_glass_circle_btn(btn.x + 14.0, mid_y, 14.0, hovered, false, false, accent);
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
    fn render_system_hud(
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
        let Some((ref kind, _)) = self.system_hud else {
            return;
        };
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let mid_y = cy + ch * 0.5;
        let icon_x = cx + 22.0;

        match kind {
            SystemHudKind::Brightness(pct) => {
                // Crisp sun icon + sleek brightness bar + %
                let sun_col = Rgba::u8(250, 204, 21, 0.98);
                r.fill_circle(icon_x, mid_y, 4.2, sun_col);
                for i in 0..8 {
                    let ang = i as f32 * std::f32::consts::FRAC_PI_4;
                    r.draw_line(
                        icon_x + ang.cos() * 6.0,
                        mid_y + ang.sin() * 6.0,
                        icon_x + ang.cos() * 8.2,
                        mid_y + ang.sin() * 8.2,
                        1.4,
                        sun_col,
                    );
                }
                let track = RectF {
                    x: cx + 44.0,
                    y: mid_y - 10.0,
                    w: (cw - 102.0).max(40.0),
                    h: 20.0,
                };
                draw_slider(r, track, (*pct as f32 / 100.0).clamp(0.0, 1.0), sun_col);
                r.draw_text(
                    &format!("{pct}%"),
                    cx + cw - 54.0,
                    cy,
                    42.0,
                    ch,
                    family,
                    12.0 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Right,
                    crisp,
                );
            }
            SystemHudKind::CapsLock(on) | SystemHudKind::NumLock(on) => {
                let is_caps = matches!(kind, SystemHudKind::CapsLock(_));
                let col = if *on {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.55)
                };
                r.fill_rounded_rect(
                    icon_x - 10.0,
                    mid_y - 9.0,
                    20.0,
                    18.0,
                    5.0,
                    col.with_alpha(if *on { 0.25 } else { 0.12 }),
                );
                r.draw_rounded_rect(
                    icon_x - 10.0,
                    mid_y - 9.0,
                    20.0,
                    18.0,
                    5.0,
                    1.2,
                    col.with_alpha(0.85),
                );
                r.draw_text(
                    if is_caps { "A" } else { "1" },
                    icon_x - 10.0,
                    mid_y - 9.0,
                    20.0,
                    18.0,
                    family,
                    10.5 * fscale,
                    700,
                    col,
                    TextAlign::Center,
                    crisp,
                );
                let title = if is_caps { "Caps Lock" } else { "Num Lock" };
                r.draw_text(
                    title,
                    cx + 42.0,
                    cy,
                    (cw - 106.0).max(60.0),
                    ch,
                    family,
                    12.5 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Left,
                    crisp,
                );
                let state_txt = if *on { "ON" } else { "OFF" };
                let badge_w = 40.0;
                let badge_x = cx + cw - badge_w - 14.0;
                r.fill_rounded_rect(
                    badge_x,
                    mid_y - 10.0,
                    badge_w,
                    20.0,
                    10.0,
                    col.with_alpha(if *on { 0.28 } else { 0.12 }),
                );
                r.draw_text(
                    state_txt,
                    badge_x,
                    mid_y - 10.0,
                    badge_w,
                    20.0,
                    family,
                    10.5 * fscale,
                    700,
                    col,
                    TextAlign::Center,
                    crisp,
                );
            }
            SystemHudKind::DeviceConnected(name) | SystemHudKind::DeviceDisconnected(name) => {
                let connected = matches!(kind, SystemHudKind::DeviceConnected(_));
                let col = if connected {
                    Rgba::u8(52, 211, 153, 0.98)
                } else {
                    Rgba::u8(248, 113, 113, 0.95)
                };
                r.fill_circle(icon_x, mid_y, 7.5, col.with_alpha(0.22));
                r.fill_circle(icon_x, mid_y, 3.6, col);
                r.draw_text(
                    name,
                    cx + 38.0,
                    cy,
                    (cw - 54.0).max(80.0),
                    ch,
                    family,
                    12.0 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Left,
                    crisp,
                );
            }
            SystemHudKind::FocusComplete => {
                let col = Rgba::u8(52, 211, 153, 0.98);
                r.fill_circle(icon_x, mid_y, 8.5, col.with_alpha(0.24));
                draw_check_icon(r, icon_x, mid_y, col);
                r.draw_text(
                    tr.focus_done,
                    cx + 38.0,
                    cy,
                    (cw - 52.0).max(80.0),
                    ch,
                    family,
                    12.2 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.98),
                    TextAlign::Left,
                    crisp,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_notif_banner(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) {
        let Some(notif) = self.active_notif.clone() else {
            return;
        };
        let lang = Lang::from_code(&self.config.language);
        let brand_col = Rgba::from_hex(notif.accent_hex, 1.0);

        // Whole banner body is clickable to focus the notification's app/browser tab
        let open_rect = RectF {
            x: cx + 4.0,
            y: cy + 4.0,
            w: (cw - 40.0).max(40.0),
            h: (ch - 8.0).max(20.0),
        };
        self.widgets.push(HitItem {
            rect: open_rect,
            action: WidgetAction::OpenNotif,
        });

        // Brand badge squircle on left
        let icon_sz = 42.0;
        let ix = cx + 14.0;
        let iy = cy + (ch - icon_sz) * 0.5;
        r.fill_rounded_rect(ix, iy, icon_sz, icon_sz, 13.0, brand_col.with_alpha(0.92));
        r.draw_rounded_rect(
            ix,
            iy,
            icon_sz,
            icon_sz,
            13.0,
            1.0,
            Rgba::new(1.0, 1.0, 1.0, 0.30),
        );
        let badge_txt_col = if notif.accent_hex == "#E2E8F0" {
            Rgba::u8(15, 23, 42, 0.96)
        } else {
            Rgba::new(1.0, 1.0, 1.0, 0.98)
        };
        r.draw_text(
            notif.badge_text,
            ix,
            iy,
            icon_sz,
            icon_sz,
            family,
            if notif.badge_text.len() > 1 {
                13.5 * fscale
            } else {
                17.0 * fscale
            },
            700,
            badge_txt_col,
            TextAlign::Center,
            crisp,
        );

        let tx = ix + icon_sz + 12.0;
        let tw = (cw - (tx - cx) - 38.0).max(80.0);

        let now_lbl = match lang {
            Lang::Vi => "vừa xong",
            Lang::En => "now",
        };
        let header_txt = format!("{}  \u{00B7}  {}", notif.app_name.to_uppercase(), now_lbl);
        r.draw_text(
            &header_txt,
            tx,
            cy + 9.0,
            tw,
            14.0,
            family,
            10.0 * fscale,
            700,
            brand_col.with_alpha(0.95),
            TextAlign::Left,
            crisp,
        );

        let (line1, line2) = if notif.unread_count > 0 {
            let msg = match lang {
                Lang::Vi => format!("{} thông báo mới", notif.unread_count),
                Lang::En => {
                    if notif.unread_count == 1 {
                        "1 new notification".to_string()
                    } else {
                        format!("{} new notifications", notif.unread_count)
                    }
                }
            };
            (msg, notif.title.clone())
        } else if notif.body.is_empty() {
            (notif.title.clone(), notif.app_name.clone())
        } else {
            (notif.title.clone(), notif.body.clone())
        };

        r.draw_text(
            &line1,
            tx,
            cy + 25.0,
            tw,
            19.0,
            family,
            13.0 * fscale,
            700,
            Rgba::new(1.0, 1.0, 1.0, 0.98),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            &line2,
            tx,
            cy + 45.0,
            tw,
            17.0,
            family,
            11.5 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.74),
            TextAlign::Left,
            crisp,
        );

        // Dismiss button on right (Liquid Glass)
        let close_rect = RectF {
            x: cx + cw - 32.0,
            y: cy + (ch - 22.0) * 0.5,
            w: 22.0,
            h: 22.0,
        };
        let hov = close_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            close_rect.x + 11.0,
            close_rect.y + 11.0,
            11.0,
            hov,
            false,
            false,
            brand_col,
        );
        draw_close_icon(
            r,
            close_rect.x + 11.0,
            close_rect.y + 11.0,
            Rgba::new(1.0, 1.0, 1.0, 0.90),
        );
        self.widgets.push(HitItem {
            rect: close_rect,
            action: WidgetAction::DismissNotif,
        });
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
        let s = self.config.scale.clamp(0.85, 1.25);
        let pad_x = 16.0 * s;
        let pad_r = pad_x + 10.0 * s; // Extra right gutter for the vertical page-indicator dots
        let pad_y = MEDIA_PAD_Y * s;
        let art_sz = (60.0 * s).round();
        let art_x = cx + pad_x;
        let art_y = cy + pad_y;
        let art_r = 14.0 * s;
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let panel_tint_src = self.art.as_ref().map(|a| a.tint).unwrap_or(accent);
        let neutral_glass = Rgba::new(
            0.76 + panel_tint_src.r * 0.24,
            0.78 + panel_tint_src.g * 0.22,
            0.82 + panel_tint_src.b * 0.18,
            1.0,
        );

        // top-right utility buttons laid out right-to-left according to visibility settings
        let cc_btn_on = self.config.show_control_center && self.config.toolbar_show_cc;
        let show_audio = self.config.toolbar_show_audio;
        let show_lock = self.config.toolbar_show_lock;
        let show_pin = self.config.toolbar_show_pin;
        let show_bell = self.config.toolbar_show_bell;
        let show_search =
            self.expanded_panel == ExpandedPanel::Media && self.config.toolbar_show_search;
        let vis_count = 1
            + usize::from(show_audio)
            + usize::from(cc_btn_on)
            + usize::from(show_lock)
            + usize::from(show_pin)
            + usize::from(show_bell)
            + usize::from(show_search);

        let btn_sz = (25.0 * s).clamp(22.0, 28.0).round();
        let btn_r = btn_sz * 0.5;
        let btn_y = (cy + 11.0 * s).round();
        let header_panel_y = (btn_y + btn_sz + 10.0 * s).round();
        let pad_bottom = 12.0 * s;
        let hdr_h = (20.0 * s).clamp(18.0, 22.0);
        let hdr_y = btn_y + (btn_sz - hdr_h) * 0.5;
        let btn_gap = if vis_count >= 7 && self.expanded_panel == ExpandedPanel::Media {
            3.5 * s
        } else {
            5.0 * s
        };
        let btn_step = btn_sz + btn_gap;

        let mut cursor_x = cx + cw - pad_r - btn_sz;
        let gear_rect = RectF {
            x: cursor_x,
            y: btn_y,
            w: btn_sz,
            h: btn_sz,
        };
        let out_rect = if show_audio {
            cursor_x -= btn_step;
            Some(RectF {
                x: cursor_x,
                y: btn_y,
                w: btn_sz,
                h: btn_sz,
            })
        } else {
            None
        };
        let cc_rect = if cc_btn_on {
            cursor_x -= btn_step;
            Some(RectF {
                x: cursor_x,
                y: btn_y,
                w: btn_sz,
                h: btn_sz,
            })
        } else {
            None
        };
        let lock_rect = if show_lock {
            cursor_x -= btn_step;
            Some(RectF {
                x: cursor_x,
                y: btn_y,
                w: btn_sz,
                h: btn_sz,
            })
        } else {
            None
        };
        let pin_rect = if show_pin {
            cursor_x -= btn_step;
            Some(RectF {
                x: cursor_x,
                y: btn_y,
                w: btn_sz,
                h: btn_sz,
            })
        } else {
            None
        };
        let bell_rect = if show_bell {
            cursor_x -= btn_step;
            Some(RectF {
                x: cursor_x,
                y: btn_y,
                w: btn_sz,
                h: btn_sz,
            })
        } else {
            None
        };
        let search_rect = if show_search {
            cursor_x -= btn_step;
            Some(RectF {
                x: cursor_x,
                y: btn_y,
                w: btn_sz,
                h: btn_sz,
            })
        } else {
            None
        };
        let leftmost_util_x = cursor_x;

        if let Some(bell_rect) = bell_rect {
            let unread_notifs = self.unread_notif_count();
            let bell_active = self.notif_center_open;
            let bell_hov = bell_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_circle_btn(
                bell_rect.x + btn_r,
                bell_rect.y + btn_r,
                btn_r,
                bell_hov,
                bell_active,
                false,
                accent,
            );
            draw_bell_icon(
                r,
                bell_rect.x + btn_r,
                bell_rect.y + btn_r,
                if bell_active {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.94)
                },
            );
            if unread_notifs > 0 {
                let dot_x = bell_rect.x + btn_sz - 5.5;
                let dot_y = bell_rect.y + 5.5;
                r.fill_circle(dot_x, dot_y, 4.0, Rgba::u8(239, 68, 68, 0.98));
                r.draw_circle(dot_x, dot_y, 4.0, 1.0, Rgba::new(1.0, 1.0, 1.0, 0.85));
            }
            self.widgets.push(HitItem {
                rect: bell_rect,
                action: WidgetAction::ToggleNotifCenter,
            });
        }
        if let Some(search_rect) = search_rect {
            let search_active = self.search_open || self.playlist.active;
            let search_hov = search_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_circle_btn(
                search_rect.x + btn_r,
                search_rect.y + btn_r,
                btn_r,
                search_hov,
                search_active,
                false,
                accent,
            );
            draw_search_icon(
                r,
                search_rect.x + btn_r,
                search_rect.y + btn_r,
                if search_active {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.94)
                },
            );
            self.widgets.push(HitItem {
                rect: search_rect,
                action: WidgetAction::ToggleSearchPanel,
            });
        }

        if let Some(pin_rect) = pin_rect {
            let pin_active = self.config.keep_expanded;
            let pin_hov = pin_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_circle_btn(
                pin_rect.x + btn_r,
                pin_rect.y + btn_r,
                btn_r,
                pin_hov,
                pin_active,
                false,
                accent,
            );
            draw_pin_icon(
                r,
                pin_rect.x + btn_r,
                pin_rect.y + btn_r,
                pin_active,
                if pin_active {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.94)
                },
            );
            self.widgets.push(HitItem {
                rect: pin_rect,
                action: WidgetAction::ToggleKeepExpanded,
            });
        }

        if let Some(lock_rect) = lock_rect {
            let lock_active = self.config.lock_position;
            let lock_hov = lock_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_circle_btn(
                lock_rect.x + btn_r,
                lock_rect.y + btn_r,
                btn_r,
                lock_hov,
                lock_active,
                false,
                accent,
            );
            draw_lock_icon(
                r,
                lock_rect.x + btn_r,
                lock_rect.y + btn_r,
                lock_active,
                if lock_active {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.94)
                },
            );
            self.widgets.push(HitItem {
                rect: lock_rect,
                action: WidgetAction::ToggleLockPosition,
            });
        }

        if let Some(out_rect) = out_rect {
            let out_hov = out_rect.contains(self.mouse_x, self.mouse_y);
            let active_is_hp = self
                .audio_devices
                .iter()
                .find(|d| d.is_default)
                .map(|d| d.is_headphone)
                .unwrap_or(false);
            r.draw_glass_circle_btn(
                out_rect.x + btn_r,
                out_rect.y + btn_r,
                btn_r,
                out_hov,
                self.audio_picker_open,
                false,
                accent,
            );
            let out_icon_col = if self.audio_picker_open {
                accent
            } else {
                Rgba::new(1.0, 1.0, 1.0, 0.94)
            };
            if active_is_hp {
                draw_headphone_icon(r, out_rect.x + btn_r, out_rect.y + btn_r, out_icon_col);
            } else {
                draw_speaker_output_icon(r, out_rect.x + btn_r, out_rect.y + btn_r, out_icon_col);
            }
            self.widgets.push(HitItem {
                rect: out_rect,
                action: WidgetAction::ToggleAudioPicker,
            });
        }

        if let Some(cc_rect) = cc_rect {
            let cc_active = self.expanded_panel == ExpandedPanel::ControlCenter;
            let cc_hov = cc_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_circle_btn(
                cc_rect.x + btn_r,
                cc_rect.y + btn_r,
                btn_r,
                cc_hov,
                cc_active,
                false,
                accent,
            );
            draw_control_center_icon(
                r,
                cc_rect.x + btn_r,
                cc_rect.y + btn_r,
                if cc_active {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.94)
                },
            );
            self.widgets.push(HitItem {
                rect: cc_rect,
                action: WidgetAction::ToggleControlCenterPanel,
            });
        }

        let gear_hov = gear_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            gear_rect.x + btn_r,
            gear_rect.y + btn_r,
            btn_r,
            gear_hov,
            false,
            false,
            accent,
        );
        draw_gear_icon(
            r,
            gear_rect.x + btn_r,
            gear_rect.y + btn_r,
            Rgba::new(1.0, 1.0, 1.0, 0.94),
        );
        self.widgets.push(HitItem {
            rect: gear_rect,
            action: WidgetAction::OpenStudio,
        });

        // Vertical page rail on the right edge matching scroll wheel cycling
        let panels = self.expanded_panels();
        let dot_x = cx + cw - 9.5 * s;
        let total_h = (panels.len() as f32 - 1.0) * DOT_STEP;
        let centred = cy + (ch - total_h) * 0.5;
        let mut rail = self.rail.unwrap_or_else(|| self.rail_target());
        if let Some(d) = self.dot_drag {
            // Stay under the cursor, but inside the Island, while its height changes.
            let lo = (cy + 12.0).min(centred);
            let hi = (cy + ch - total_h - 12.0).max(centred);
            rail.offset = d.rail_top.clamp(lo, hi) - centred;
        }
        self.rail = Some(rail);
        let start_y = centred + rail.offset;
        // While a page is moved, and until it settles, its marker stands in for its dot.
        let draw_page_dots = |r: &mut NativeRenderer,
                              widgets: &mut Vec<HitItem>,
                              active_panel: ExpandedPanel| {
            let g = rail.glow;
            if g > 0.0 {
                let (x, y, w, h) = (dot_x - 6.0, start_y - 11.0, 12.0, total_h + 22.0);
                r.fill_rounded_rect(x, y, w, h, 6.0, accent.with_alpha(0.22 * g));
                r.draw_rounded_rect(x, y, w, h, 6.0, 1.0, accent.with_alpha(0.90 * g));
            }
            for (i, panel) in panels.iter().enumerate() {
                let at = rail.dots[*panel as usize];
                // Dots shrink away under the marker as it passes over them.
                let clear = (((at - rail.marker).abs() - 0.35) / 0.5).clamp(0.0, 1.0);
                if clear > 0.0 && !(g > 0.0 && *panel == active_panel) {
                    let white = Rgba::new(1.0, 1.0, 1.0, (0.34 + 0.26 * g) * clear);
                    let y = start_y + at * DOT_STEP;
                    r.fill_circle(dot_x, y, 2.2 * (0.5 + 0.5 * clear), white);
                }
                widgets.push(HitItem {
                    rect: RectF {
                        x: dot_x - 8.0,
                        y: start_y + (i as f32 - 0.5) * DOT_STEP,
                        w: 16.0,
                        h: DOT_STEP,
                    },
                    action: WidgetAction::PageDot(*panel),
                });
            }
            let (w, h) = (3.8 + 2.2 * g, 11.0 + g);
            let y = start_y + rail.marker * DOT_STEP;
            let on = on_accent(accent);
            let mix = |a: f32, b: f32| a + (b - a) * g;
            let col = Rgba::new(mix(accent.r, on.r), mix(accent.g, on.g), mix(accent.b, on.b), 1.0);
            r.fill_rounded_rect(dot_x - w * 0.5, y - h * 0.5, w, h, w * 0.5, col);
        };

        // Alternate expanded pages (scrolled vertically via mouse wheel): ControlCenter, Widgets, Focus, Shelf, Perf!
        // Drawn cleanly WITHOUT album art underneath and with neutral Liquid Glass surfaces!
        if self.expanded_panel == ExpandedPanel::ControlCenter {
            let hdr_txt = tr.cc_title.to_uppercase();
            let hdr_w = (r.measure_text_width(&hdr_txt, family, 10.0 * fscale, 700).ceil() + 20.0)
                .clamp(86.0, 178.0);
            r.draw_glass_pill_btn(art_x, hdr_y, hdr_w, hdr_h, hdr_h * 0.5, false, false, accent);
            r.draw_text(
                &hdr_txt,
                art_x,
                hdr_y,
                hdr_w,
                hdr_h,
                family,
                10.0 * fscale,
                700,
                accent,
                TextAlign::Center,
                crisp,
            );

            let panel_x = cx + pad_x;
            let panel_y = header_panel_y;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - (panel_y - cy) - pad_bottom).max(60.0);
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );

            let inner_pad = 10.0 * s;
            let gap = 7.0 * s;
            let br_h = (30.0 * s).round();
            let tile_w = ((panel_w - inner_pad * 2.0 - gap) * 0.5).max(80.0);
            let tile_h = ((panel_h - inner_pad * 2.0 - gap * 2.0 - br_h) * 0.5).max(32.0 * s);
            let row1_y = panel_y + inner_pad;
            let row2_y = row1_y + tile_h + gap;
            let col2_x = panel_x + inner_pad + tile_w + gap;

            let cc = &self.control_center;

            let draw_cc_tile = |r: &mut NativeRenderer,
                                widgets: &mut Vec<HitItem>,
                                rect: RectF,
                                label: &str,
                                sub: &str,
                                active: bool,
                                enabled: bool,
                                tint: Rgba,
                                icon: cc_icon::Icon,
                                action: WidgetAction| {
                let hov = enabled && rect.contains(self.mouse_x, self.mouse_y);
                let fill = if active {
                    tint.with_alpha(if hov { 0.40 } else { 0.33 })
                } else {
                    Rgba::new(1.0, 1.0, 1.0, if hov { 0.085 } else { 0.04 })
                };
                let stroke = if active {
                    tint.with_alpha(0.62)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, if hov { 0.18 } else { 0.08 })
                };
                let rad = 11.0 * s;
                r.fill_rounded_rect(rect.x, rect.y, rect.w, rect.h, rad, fill);
                r.draw_rounded_rect(rect.x, rect.y, rect.w, rect.h, rad, 1.0, stroke);

                let icon_cx = rect.x + 19.0 * s;
                let icon_cy = rect.y + rect.h * 0.5;
                let badge_col = if active {
                    tint
                } else {
                    Rgba::new(1.0, 1.0, 1.0, if enabled { 0.10 } else { 0.05 })
                };
                r.fill_circle(icon_cx, icon_cy, 12.0 * s, badge_col);
                let fg = if active {
                    on_accent(tint)
                } else if enabled {
                    Rgba::new(1.0, 1.0, 1.0, 0.72)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.34)
                };
                draw_cc_icon(r, icon, icon_cx, icon_cy, 15.0 * s, fg);

                let tx = rect.x + 38.0 * s;
                let tw = (rect.w - 45.0 * s).max(32.0);
                let title_col = Rgba::new(1.0, 1.0, 1.0, if active { 1.0 } else if enabled { 0.82 } else { 0.42 });
                let block_h = 24.5 * s;
                let text_top = rect.y + (rect.h - block_h) * 0.5;
                r.draw_text(
                    label,
                    tx,
                    text_top,
                    tw,
                    13.5 * s,
                    family,
                    10.6 * fscale,
                    600,
                    title_col,
                    TextAlign::Left,
                    crisp,
                );
                r.draw_text(
                    sub,
                    tx,
                    text_top + 11.0 * s,
                    tw,
                    15.5 * s,
                    family,
                    9.0 * fscale,
                    500,
                    if !enabled {
                        Rgba::new(1.0, 1.0, 1.0, 0.34)
                    } else if active {
                        Rgba::new(1.0, 1.0, 1.0, 0.78)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.55)
                    },
                    TextAlign::Left,
                    crisp,
                );
                if enabled {
                    widgets.push(HitItem { rect, action });
                }
            };

            let wifi_sub = if !cc.loaded {
                tr.cc_busy
            } else if !cc.wifi_available {
                tr.cc_unavailable
            } else if cc.wifi_busy {
                tr.cc_busy
            } else if cc.wifi_on {
                cc.wifi_name.as_deref().unwrap_or(tr.cc_on)
            } else {
                tr.cc_off
            };
            draw_cc_tile(
                r,
                &mut self.widgets,
                RectF {
                    x: panel_x + inner_pad,
                    y: row1_y,
                    w: tile_w,
                    h: tile_h,
                },
                tr.cc_wifi,
                wifi_sub,
                cc.wifi_on,
                cc.wifi_available && !cc.wifi_busy,
                accent,
                cc_icon::WIFI,
                WidgetAction::CcToggleWifi,
            );

            let bt_sub = if !cc.loaded {
                tr.cc_busy
            } else if !cc.bluetooth_available {
                tr.cc_unavailable
            } else if cc.bluetooth_busy {
                tr.cc_busy
            } else if cc.bluetooth_on {
                cc.bluetooth_name.as_deref().unwrap_or(tr.cc_on)
            } else {
                tr.cc_off
            };
            draw_cc_tile(
                r,
                &mut self.widgets,
                RectF {
                    x: col2_x,
                    y: row1_y,
                    w: tile_w,
                    h: tile_h,
                },
                tr.cc_bluetooth,
                bt_sub,
                cc.bluetooth_on,
                cc.bluetooth_available && !cc.bluetooth_busy,
                accent,
                cc_icon::BLUETOOTH,
                WidgetAction::CcToggleBluetooth,
            );

            let pwr_sub = if !cc.loaded {
                tr.cc_busy
            } else if !cc.power_mode_supported {
                tr.cc_unavailable
            } else if cc.power_saver_on {
                tr.cc_on
            } else {
                tr.cc_off
            };
            let pwr_tint = Rgba::u8(52, 211, 153, 1.0);
            draw_cc_tile(
                r,
                &mut self.widgets,
                RectF {
                    x: panel_x + inner_pad,
                    y: row2_y,
                    w: tile_w,
                    h: tile_h,
                },
                tr.cc_power_saver,
                pwr_sub,
                cc.power_saver_on,
                cc.power_mode_supported,
                pwr_tint,
                cc_icon::POWER_SAVER,
                WidgetAction::CcTogglePowerSaver,
            );

            // Lock Screen is an action, not a switch: a centred button with no on/off badge.
            let lock_rect = RectF { x: col2_x, y: row2_y, w: tile_w, h: tile_h };
            let lock_hov = lock_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                lock_rect.x, lock_rect.y, lock_rect.w, lock_rect.h, 11.0 * s, lock_hov, false, accent,
            );
            let (icon_sz, icon_gap, lock_sz) = (15.0 * s, 7.0 * s, 10.6 * fscale);
            let max_txt = (tile_w - icon_sz - icon_gap - 16.0 * s).max(32.0);
            let txt_w = (r.measure_text_width(tr.cc_lock_screen, family, lock_sz, 600).ceil() + 2.0)
                .min(max_txt);
            let left = lock_rect.x + (tile_w - icon_sz - icon_gap - txt_w) * 0.5;
            let lock_cy = lock_rect.y + tile_h * 0.5;
            let lock_fg = Rgba::new(1.0, 1.0, 1.0, 0.95);
            draw_cc_icon(r, cc_icon::LOCK, left + icon_sz * 0.5, lock_cy, icon_sz, lock_fg);
            r.draw_text(
                tr.cc_lock_screen,
                left + icon_sz + icon_gap,
                lock_cy - 7.5 * s,
                txt_w,
                15.0 * s,
                family,
                lock_sz,
                600,
                lock_fg,
                TextAlign::Left,
                crisp,
            );
            self.widgets.push(HitItem { rect: lock_rect, action: WidgetAction::CcLockScreen });

            // Brightness: icon, the same rail and knob as the other sliders, and the percentage.
            let br_y = row2_y + tile_h + gap;
            let br_x = panel_x + inner_pad;
            let br_w = panel_w - inner_pad * 2.0;
            let supported = cc.brightness_supported;
            let br_fg = Rgba::new(1.0, 1.0, 1.0, if supported { 0.92 } else { 0.36 });
            // Lines up with the tile icons above.
            draw_cc_icon(r, cc_icon::SUN, br_x + 19.0 * s, br_y + br_h * 0.5, 17.0 * s, br_fg);
            let pct_w = 36.0 * s;
            let rail_x = br_x + 38.0 * s;
            let rail = RectF {
                x: rail_x,
                y: br_y,
                w: (br_x + br_w - pct_w - 10.0 * s - rail_x).max(40.0),
                h: br_h,
            };
            if supported {
                draw_slider(r, rail, cc.brightness as f32 / 100.0, accent);
                self.widgets.push(HitItem {
                    rect: rail,
                    action: WidgetAction::DragSlider {
                        id: SliderId::Brightness,
                        min: 0.0,
                        max: 100.0,
                    },
                });
            } else {
                let y = br_y + br_h * 0.5 - 2.5;
                r.fill_rounded_rect(rail.x, y, rail.w, 5.0, 2.5, Rgba::new(1.0, 1.0, 1.0, 0.10));
            }
            let pct_txt = if supported {
                format!("{}%", cc.brightness)
            } else {
                "--".to_string()
            };
            r.draw_text(
                &pct_txt,
                br_x + br_w - pct_w - 2.0 * s,
                br_y,
                pct_w,
                br_h,
                family,
                10.6 * fscale,
                700,
                br_fg,
                TextAlign::Right,
                crisp,
            );

            draw_page_dots(r, &mut self.widgets, ExpandedPanel::ControlCenter);
            return;
        }

        if self.expanded_panel == ExpandedPanel::Mixer {
            let hdr_txt = tr.mixer_title.to_uppercase();
            let hdr_w = (r.measure_text_width(&hdr_txt, family, 10.0 * fscale, 700).ceil() + 20.0)
                .clamp(80.0, 200.0);
            r.draw_glass_pill_btn(art_x, hdr_y, hdr_w, hdr_h, hdr_h * 0.5, false, false, accent);
            r.draw_text(
                &hdr_txt,
                art_x,
                hdr_y,
                hdr_w,
                hdr_h,
                family,
                10.0 * fscale,
                700,
                accent,
                TextAlign::Center,
                crisp,
            );
            let panel = RectF {
                x: cx + pad_x,
                y: header_panel_y,
                w: (cw - pad_x - pad_r).max(120.0),
                h: (ch - (header_panel_y - cy) - pad_bottom).max(60.0),
            };
            r.draw_liquid_glass_panel(
                panel.x,
                panel.y,
                panel.w,
                panel.h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );
            self.mixer_list_rect = Some(panel);

            // Main speaker first, then system sounds and the apps.
            let master = (None, tr.mixer_speaker, self.volume.level, self.volume.muted);
            let rows = std::iter::once(master).chain(self.mixer.iter().map(|a| {
                let name = if a.id == crate::mixer::SYSTEM_SOUNDS_ID {
                    tr.mixer_system
                } else {
                    a.name.as_str()
                };
                (Some(a.id), name, a.level, a.muted)
            }));
            let row_h = MIXER_ROW_H * s;
            let max_scroll = self.mixer_max_scroll();
            let icon_r = 11.0 * s;
            let name_x = panel.x + 40.0 * s;
            let name_w = 126.0 * s;
            let pct_w = 34.0 * s;
            let rail_x = name_x + name_w + 12.0 * s;
            let rail_w = (panel.x + panel.w - 14.0 * s - pct_w - 8.0 * s - rail_x).max(40.0);
            let top = panel.y + (panel.h - row_h * (self.mixer.len() + 1).min(MIXER_MAX_ROWS) as f32) * 0.5;
            for (i, (id, name, level, muted)) in
                rows.skip(self.mixer_scroll).take(MIXER_MAX_ROWS).enumerate()
            {
                let mid = top + (i as f32 + 0.5) * row_h;
                let btn = RectF {
                    x: panel.x + 11.0 * s,
                    y: mid - icon_r,
                    w: icon_r * 2.0,
                    h: icon_r * 2.0,
                };
                let hov = btn.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_circle_btn(btn.x + icon_r, mid, icon_r, hov, false, false, accent);
                let dim = if muted { 0.50 } else { 0.95 };
                let fg = Rgba::new(1.0, 1.0, 1.0, dim);
                draw_volume_icon(r, btn.x + icon_r - 0.5, mid, muted, fg);
                self.widgets.push(HitItem {
                    rect: btn,
                    action: id.map_or(WidgetAction::ToggleMute, WidgetAction::MixerToggleMute),
                });
                r.draw_text(
                    name,
                    name_x,
                    mid - 9.0 * s,
                    name_w,
                    18.0 * s,
                    family,
                    11.0 * fscale,
                    if id.is_none() { 700 } else { 600 },
                    fg,
                    TextAlign::Left,
                    crisp,
                );
                let rail = RectF { x: rail_x, y: mid - 10.0 * s, w: rail_w, h: 20.0 * s };
                let col = if muted { Rgba::new(1.0, 1.0, 1.0, 0.30) } else { accent };
                draw_slider(r, rail, level as f32 / 100.0, col);
                self.widgets.push(HitItem {
                    rect: rail,
                    action: WidgetAction::DragSlider {
                        id: id.map_or(SliderId::Volume, SliderId::Mixer),
                        min: 0.0,
                        max: 100.0,
                    },
                });
                r.draw_text(
                    &format!("{level}%"),
                    panel.x + panel.w - 14.0 * s - pct_w,
                    mid - 9.0 * s,
                    pct_w,
                    18.0 * s,
                    family,
                    10.6 * fscale,
                    700,
                    fg,
                    TextAlign::Right,
                    crisp,
                );
            }
            if max_scroll > 0 {
                let track = panel.h - 24.0 * s;
                let total = (self.mixer.len() + 1) as f32;
                let h = track * MIXER_MAX_ROWS as f32 / total;
                let y = panel.y + 12.0 * s + track * self.mixer_scroll as f32 / total;
                let x = panel.x + panel.w - 6.0 * s;
                r.fill_rounded_rect(x, y, 2.5, h, 1.25, Rgba::new(1.0, 1.0, 1.0, 0.35));
            }

            draw_page_dots(r, &mut self.widgets, ExpandedPanel::Mixer);
            return;
        }

        if self.expanded_panel == ExpandedPanel::Widgets {
            let lang = Lang::from_code(&self.config.language);
            let today = crate::widgets::today_local();
            let hdr_txt = tr.widgets_title.to_uppercase();
            let hdr_w = (r.measure_text_width(&hdr_txt, family, 10.0 * fscale, 700).ceil() + 20.0)
                .clamp(92.0, 210.0);
            r.draw_glass_pill_btn(art_x, hdr_y, hdr_w, hdr_h, hdr_h * 0.5, false, false, accent);
            r.draw_text(
                &hdr_txt,
                art_x,
                hdr_y,
                hdr_w,
                hdr_h,
                family,
                10.0 * fscale,
                700,
                accent,
                TextAlign::Center,
                crisp,
            );
            let is_viewing_today = self.cal_year == today.year
                && self.cal_month == today.month
                && self.cal_selected.is_none();
            if !is_viewing_today {
                let today_w = (r
                    .measure_text_width(tr.calendar_today, family, 9.5 * fscale, 600)
                    .ceil()
                    + 16.0)
                    .clamp(48.0, 86.0);
                let today_rect = RectF {
                    x: art_x + hdr_w + 6.0,
                    y: hdr_y,
                    w: today_w,
                    h: hdr_h,
                };
                let hov = today_rect.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(
                    today_rect.x,
                    today_rect.y,
                    today_rect.w,
                    today_rect.h,
                    hdr_h * 0.5,
                    hov,
                    false,
                    accent,
                );
                r.draw_text(
                    tr.calendar_today,
                    today_rect.x,
                    today_rect.y,
                    today_rect.w,
                    today_rect.h,
                    family,
                    9.5 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.90),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: today_rect,
                    action: WidgetAction::CalendarToday,
                });
            }

            let panel_x = cx + pad_x;
            let panel_y = header_panel_y;
            let panel_w = (cw - pad_x - pad_r).max(160.0);
            let panel_h = (ch - (panel_y - cy) - pad_bottom).max(60.0);
            let col_gap = 8.0 * s;
            let cal_w = ((panel_w - col_gap) * 0.50).floor();
            let wx_x = panel_x + cal_w + col_gap;
            let wx_w = (panel_w - cal_w - col_gap).max(96.0);

            // Left card: Solar + Vietnamese/East Asian Lunar Calendar
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                cal_w,
                panel_h,
                15.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );
            let foot_y = panel_y + panel_h - WIDGET_FOOT_H;
            let nav_y = panel_y + 7.0;
            let next_rect = RectF {
                x: panel_x + cal_w - WIDGET_PAD - 18.0,
                y: nav_y,
                w: 18.0,
                h: WIDGET_BTN_H,
            };
            let prev_rect = RectF { x: next_rect.x - 22.0, ..next_rect };
            for (rect, sym, act) in [
                (prev_rect, "\u{2039}", WidgetAction::CalendarPrevMonth),
                (next_rect, "\u{203A}", WidgetAction::CalendarNextMonth),
            ] {
                let hov = rect.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(rect.x, rect.y, rect.w, rect.h, 8.5, hov, false, accent);
                r.draw_text(
                    sym,
                    rect.x,
                    rect.y - 1.0,
                    rect.w,
                    rect.h,
                    family,
                    12.0 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.90),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem { rect, action: act });
            }
            let month_lbl = match lang {
                Lang::Vi => format!("Tháng {} {}", self.cal_month, self.cal_year),
                Lang::En => {
                    const MONTHS: [&str; 12] = [
                        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct",
                        "Nov", "Dec",
                    ];
                    let m = MONTHS[(self.cal_month.saturating_sub(1) as usize).min(11)];
                    format!("{m} {}", self.cal_year)
                }
            };
            r.draw_text(
                &month_lbl,
                panel_x + WIDGET_PAD,
                nav_y,
                (prev_rect.x - panel_x - WIDGET_PAD - 4.0).max(40.0),
                WIDGET_BTN_H,
                family,
                9.8 * fscale,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.82),
                TextAlign::Left,
                crisp,
            );

            let wdays: [&str; 7] = match lang {
                Lang::Vi => ["T2", "T3", "T4", "T5", "T6", "T7", "CN"],
                Lang::En => ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
            };
            // Day numbers are centred in their cells, so a narrower margin lines them up.
            let grid_x = panel_x + 4.0;
            let grid_w = (cal_w - 8.0).max(84.0);
            let cell_w = grid_w / 7.0;
            let wd_y = nav_y + 21.0;
            for (i, wd) in wdays.iter().enumerate() {
                r.draw_text(
                    wd,
                    grid_x + i as f32 * cell_w,
                    wd_y,
                    cell_w,
                    12.0,
                    family,
                    8.5 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, if i == 6 { 0.68 } else { 0.48 }),
                    TextAlign::Center,
                    crisp,
                );
            }

            let first_wd = crate::widgets::first_weekday_of_month(self.cal_year, self.cal_month);
            let total_days = crate::widgets::days_in_month(self.cal_year, self.cal_month);
            let rows_needed = (first_wd + total_days).div_ceil(7).max(5);
            let grid_top = wd_y + 13.0;
            let grid_h = (foot_y - 3.0 - grid_top).max(60.0);
            let cell_h = (grid_h / rows_needed as f32).min(24.0);
            let sel_day = self
                .cal_selected
                .filter(|&(sy, sm, _)| sy == self.cal_year && sm == self.cal_month)
                .map(|(_, _, sd)| sd);

            for d in 1..=total_days {
                let slot = first_wd + d - 1;
                let col = slot % 7;
                let row = slot / 7;
                let cell_rect = RectF {
                    x: grid_x + col as f32 * cell_w,
                    y: grid_top + row as f32 * cell_h,
                    w: cell_w,
                    h: cell_h,
                };
                let is_today =
                    self.cal_year == today.year && self.cal_month == today.month && d == today.day;
                let is_sel = sel_day == Some(d);
                let hov = cell_rect.contains(self.mouse_x, self.mouse_y);
                if is_today || is_sel || hov {
                    let (mw, mh) = ((cell_w - 2.0).min(22.0), (cell_h - 1.0).min(18.0));
                    let col = if is_today {
                        accent
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, if is_sel { 0.22 } else { 0.12 })
                    };
                    let (mx, my) = (cell_rect.x + cell_w * 0.5, cell_rect.y + cell_h * 0.5);
                    r.fill_rounded_rect(mx - mw * 0.5, my - mh * 0.5, mw, mh, mh * 0.5, col);
                }
                let day_txt = d.to_string();
                r.draw_text(
                    &day_txt,
                    cell_rect.x,
                    cell_rect.y,
                    cell_rect.w,
                    cell_rect.h,
                    family,
                    9.2 * fscale,
                    if is_today || is_sel { 700 } else { 500 },
                    if is_today {
                        on_accent(accent)
                    } else if col == 6 {
                        Rgba::u8(252, 165, 165, 0.92)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.88)
                    },
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: cell_rect,
                    action: WidgetAction::CalendarSelectDay(d),
                });
            }

            let (ly_y, ly_m, ly_d) = self
                .cal_selected
                .unwrap_or((today.year, today.month, today.day));
            let lunar = crate::widgets::solar_to_lunar(ly_y, ly_m, ly_d);
            let can_chi = crate::widgets::can_chi_year(lunar.year, lang);
            let leap_tag = if lunar.is_leap {
                format!(" ({})", tr.lunar_leap)
            } else {
                String::new()
            };
            let lunar_txt = format!(
                "{}: {}/{}{} · {}",
                tr.lunar_label, lunar.day, lunar.month, leap_tag, can_chi
            );
            let foot_x = panel_x + WIDGET_PAD;
            let foot_w = cal_w - WIDGET_PAD * 2.0;
            r.fill_rounded_rect(foot_x, foot_y, foot_w, 1.0, 0.5, Rgba::new(1.0, 1.0, 1.0, 0.12));
            let foot_mid = foot_y + WIDGET_FOOT_H * 0.5;
            draw_cc_icon(r, wx_icon::MOON, foot_x + 6.0, foot_mid, 11.0, Rgba::u8(255, 200, 60, 1.0));
            r.draw_text(
                &lunar_txt,
                foot_x + 16.0,
                foot_mid - 8.5,
                foot_w - 16.0,
                17.0,
                family,
                9.8 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, 0.85),
                TextAlign::Left,
                crisp,
            );

            // Right card: Live Weather
            r.draw_liquid_glass_panel(
                wx_x,
                panel_y,
                wx_w,
                panel_h,
                15.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );
            let wx_pad = WIDGET_PAD;
            let unit_rect = RectF {
                x: wx_x + wx_w - wx_pad - 24.0,
                y: panel_y + 7.0,
                w: 24.0,
                h: 17.0,
            };
            let ref_rect = RectF {
                x: unit_rect.x - 22.0,
                y: panel_y + 7.0,
                w: 18.0,
                h: 17.0,
            };
            let unit_hov = unit_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                unit_rect.x,
                unit_rect.y,
                unit_rect.w,
                unit_rect.h,
                8.5,
                unit_hov,
                false,
                accent,
            );
            r.draw_text(
                if self.config.weather_fahrenheit {
                    "\u{00B0}F"
                } else {
                    "\u{00B0}C"
                },
                unit_rect.x,
                unit_rect.y,
                unit_rect.w,
                unit_rect.h,
                family,
                8.5 * fscale,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.90),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: unit_rect,
                action: WidgetAction::ToggleWeatherFahrenheit,
            });
            let ref_hov = ref_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                ref_rect.x,
                ref_rect.y,
                ref_rect.w,
                ref_rect.h,
                8.5,
                ref_hov,
                false,
                accent,
            );
            r.draw_text(
                "\u{21BB}",
                ref_rect.x,
                ref_rect.y - 0.5,
                ref_rect.w,
                ref_rect.h,
                family,
                10.0 * fscale,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.86),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: ref_rect,
                action: WidgetAction::RefreshWeather,
            });

            if self.weather.loaded {
                let fmt_t = |c: f32| -> i32 {
                    if self.config.weather_fahrenheit {
                        (c * 1.8 + 32.0).round() as i32
                    } else {
                        c.round() as i32
                    }
                };
                let city_w = (ref_rect.x - (wx_x + wx_pad) - 4.0).max(40.0);
                r.draw_text(
                    &self.weather.city,
                    wx_x + wx_pad,
                    panel_y + 7.0,
                    city_w,
                    17.0,
                    family,
                    9.8 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.82),
                    TextAlign::Left,
                    crisp,
                );

                let wx = &self.weather;
                let left = wx_x + wx_pad;
                let inner = wx_w - wx_pad * 2.0;
                let white = |a: f32| Rgba::new(1.0, 1.0, 1.0, a);
                let body = panel_h - WIDGET_FOOT_H - 26.0;
                let text = |r: &mut NativeRenderer, t: &str, x: f32, mid: f32, w: f32, size: f32,
                            weight: u16, alpha: f32, align: TextAlign| {
                    let h = size * 1.7;
                    r.draw_text(
                        t, x, mid - h * 0.5, w, h, family, size * fscale, weight, white(alpha),
                        align, crisp,
                    );
                };

                // Now: icon, temperature, then what it is and how it feels.
                let mid = panel_y + 26.0 + body * 0.36;
                draw_weather_icon(r, left + 14.0, mid, 28.0, wx.wmo_code, wx.is_day);
                let temp = format!("{}\u{00B0}", fmt_t(wx.temp_c));
                let temp_x = left + 34.0;
                let temp_w = r.measure_text_width(&temp, family, 26.0 * fscale, 700).ceil() + 2.0;
                text(r, &temp, temp_x, mid, temp_w, 26.0, 700, 0.98, TextAlign::Left);
                let side_x = temp_x + temp_w + 5.0;
                let side_w = (left + inner - side_x).max(30.0);
                let feels = format!("{} {}\u{00B0}", tr.weather_feels, fmt_t(wx.feels_like_c));
                let cond = crate::widgets::weather_label_for_wmo(wx.wmo_code, lang);
                for (t, dy, size, weight, alpha) in
                    [(cond, -7.0, 10.5, 700, 0.95), (feels.as_str(), 7.5, 9.4, 500, 0.72)]
                {
                    // Long names shrink rather than lose their end.
                    let need = r.measure_text_width(t, family, size * fscale, weight) + 1.0;
                    let size = size * (side_w / need).clamp(0.78, 1.0);
                    text(r, t, side_x, mid + dy, side_w, size, weight, alpha, TextAlign::Left);
                }

                // Today's range, cold to warm, with a mark at the current temperature.
                let mid = panel_y + 26.0 + body * 0.79;
                let lo = format!("{}\u{00B0}", fmt_t(wx.temp_min_c));
                let hi = format!("{}\u{00B0}", fmt_t(wx.temp_max_c));
                text(r, &lo, left, mid, 24.0, 9.8, 600, 0.78, TextAlign::Left);
                text(r, &hi, left + inner - 24.0, mid, 24.0, 9.8, 600, 0.95, TextAlign::Right);
                let (bar_x, bar_w) = (left + 25.0, inner - 50.0);
                let (cold, warm) = (Rgba::u8(96, 165, 250, 1.0), Rgba::u8(251, 176, 64, 1.0));
                let steps = 16;
                for i in 0..steps {
                    let f = i as f32 / steps as f32;
                    let mix = |a: f32, b: f32| a + (b - a) * f;
                    let col = Rgba::new(
                        mix(cold.r, warm.r), mix(cold.g, warm.g), mix(cold.b, warm.b), 1.0,
                    );
                    // Each one runs to the end and the next covers it, so no seams show.
                    let from = bar_w * f;
                    r.fill_rounded_rect(bar_x + from, mid - 2.0, bar_w - from, 4.0, 2.0, col);
                }
                let span = (wx.temp_max_c - wx.temp_min_c).max(0.1);
                let f = ((wx.temp_c - wx.temp_min_c) / span).clamp(0.0, 1.0);
                let dot_x = bar_x + 3.0 + (bar_w - 6.0) * f;
                r.fill_circle(dot_x, mid, 5.0, Rgba::new(0.10, 0.08, 0.10, 0.85));
                r.fill_circle(dot_x, mid, 3.4, white(1.0));

                // Humidity and wind.
                r.fill_rounded_rect(left, foot_y, inner, 1.0, 0.5, white(0.12));
                let mid = foot_y + WIDGET_FOOT_H * 0.5;
                let rain_col = Rgba::u8(125, 190, 255, 1.0);
                draw_cc_icon(r, wx_icon::DROP, left + 6.0, mid, 12.0, rain_col);
                let humidity = format!("{}%", wx.humidity);
                text(r, &humidity, left + 16.0, mid, 34.0, 9.8, 600, 0.85, TextAlign::Left);
                let wind_x = left + inner * 0.42;
                draw_cc_icon(r, wx_icon::WIND, wind_x + 6.0, mid, 12.0, white(0.80));
                let wind = format!("{:.0} km/h", wx.wind_kmh);
                let wind_w = left + inner - wind_x - 17.0;
                text(r, &wind, wind_x + 17.0, mid, wind_w, 9.8, 600, 0.85, TextAlign::Left);

            } else {
                let status_txt = if self.weather.failed {
                    tr.weather_retry
                } else {
                    tr.weather_loading
                };
                let retry_rect = RectF {
                    x: wx_x + wx_pad,
                    y: panel_y + 42.0,
                    w: (wx_w - wx_pad * 2.0).max(60.0),
                    h: (panel_h - 56.0).max(40.0),
                };
                r.draw_text(
                    status_txt,
                    retry_rect.x,
                    retry_rect.y,
                    retry_rect.w,
                    retry_rect.h,
                    family,
                    10.5 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.66),
                    TextAlign::Center,
                    crisp,
                );
                if self.weather.failed {
                    self.widgets.push(HitItem {
                        rect: retry_rect,
                        action: WidgetAction::RefreshWeather,
                    });
                }
            }

            draw_page_dots(r, &mut self.widgets, ExpandedPanel::Widgets);
            return;
        }

        if self.expanded_panel == ExpandedPanel::Focus {
            let hdr_txt = tr.focus_title.to_uppercase();
            let hdr_w = (r.measure_text_width(&hdr_txt, family, 10.0 * fscale, 700).ceil() + 20.0)
                .clamp(68.0, 180.0);
            r.draw_glass_pill_btn(art_x, hdr_y, hdr_w, hdr_h, hdr_h * 0.5, false, false, accent);
            r.draw_text(
                &hdr_txt,
                art_x,
                hdr_y,
                hdr_w,
                hdr_h,
                family,
                10.0 * fscale,
                700,
                accent,
                TextAlign::Center,
                crisp,
            );

            let panel_x = cx + pad_x;
            let panel_y = header_panel_y;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - (panel_y - cy) - pad_bottom).max(60.0);
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );
            // preset duration pills + stepper controls on top, clock + action pills centered below
            let pad = (12.0 * s).round();
            let presets: [(u32, &str); 3] = [(25, "25m"), (5, "5m"), (15, "15m")];
            let pw = (42.0 * s).clamp(36.0, 50.0).round();
            let ph = (23.0 * s).clamp(20.0, 27.0).round();
            let pgap = (5.0 * s).round();
            let mut px = panel_x + pad;
            let py = panel_y + pad;
            for (mins, lbl) in presets {
                let pr = RectF {
                    x: px,
                    y: py,
                    w: pw,
                    h: ph,
                };
                let active = self.focus_total_secs == mins * 60;
                let hov = pr.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(pr.x, pr.y, pr.w, pr.h, ph * 0.5, hov, active, accent);
                r.draw_text(
                    lbl,
                    pr.x,
                    pr.y,
                    pr.w,
                    pr.h,
                    family,
                    11.0 * fscale,
                    700,
                    if active {
                        accent_label(accent)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.90)
                    },
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: pr,
                    action: WidgetAction::FocusSetMinutes(mins),
                });
                px += pw + pgap;
            }

            let steppers: [(i32, &str); 4] = [(-5, "-5"), (-1, "-1"), (1, "+1"), (5, "+5")];
            let sw = (30.0 * s).clamp(26.0, 36.0).round();
            let sgap = (4.0 * s).round();
            let mut sx = panel_x + panel_w - pad - (sw * 4.0 + sgap * 3.0);
            for (delta, lbl) in steppers {
                let sr = RectF {
                    x: sx,
                    y: py,
                    w: sw,
                    h: ph,
                };
                let hov = sr.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(sr.x, sr.y, sr.w, sr.h, ph * 0.5, hov, false, accent);
                r.draw_text(
                    lbl,
                    sr.x,
                    sr.y,
                    sr.w,
                    sr.h,
                    family,
                    10.8 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.88),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: sr,
                    action: WidgetAction::FocusAdjustMinutes(delta),
                });
                sx += sw + sgap;
            }

            let div_y = py + ph + (9.0 * s).round();
            r.fill_rounded_rect(
                panel_x + pad,
                div_y,
                (panel_w - pad * 2.0).max(40.0),
                1.0,
                0.5,
                Rgba::new(1.0, 1.0, 1.0, 0.09),
            );

            let body_top = div_y + 1.0;
            let body_bot = panel_y + panel_h - 6.0 * s;
            let body_cy = (body_top + body_bot) * 0.5;

            let act_w = (80.0 * s).clamp(70.0, 96.0).round();
            let act_h = (28.0 * s).clamp(25.0, 32.0).round();
            let act_gap = (7.0 * s).round();
            let act_y = (body_cy - act_h * 0.5).round();

            let reset_rect = RectF {
                x: panel_x + panel_w - pad - act_w,
                y: act_y,
                w: act_w,
                h: act_h,
            };
            let run_rect = RectF {
                x: reset_rect.x - act_gap - act_w,
                y: act_y,
                w: act_w,
                h: act_h,
            };

            let clock_h = (38.0 * s).round();
            let clock_y = (body_cy - clock_h * 0.5 - 1.0 * s).round();
            let clock_w = (run_rect.x - (panel_x + pad) - 8.0 * s).max(80.0);
            let clock_font = (30.0 * s * self.config.font_scale.clamp(0.85, 1.35)).clamp(23.0, 42.0);
            let clock_txt = format!(
                "{:02}:{:02}",
                self.focus_rem_secs / 60,
                self.focus_rem_secs % 60
            );
            r.draw_text(
                &clock_txt,
                panel_x + pad,
                clock_y,
                clock_w,
                clock_h,
                family,
                clock_font,
                700,
                if self.focus_running {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.98)
                },
                TextAlign::Left,
                crisp,
            );

            let run_hov = run_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                run_rect.x,
                run_rect.y,
                run_rect.w,
                run_rect.h,
                act_h * 0.5,
                run_hov,
                self.focus_running,
                accent,
            );
            r.draw_text(
                if self.focus_running {
                    tr.focus_pause
                } else {
                    tr.focus_start
                },
                run_rect.x,
                run_rect.y,
                run_rect.w,
                run_rect.h,
                family,
                11.5 * fscale,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.98),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: run_rect,
                action: WidgetAction::FocusToggleRun,
            });

            let reset_hov = reset_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                reset_rect.x,
                reset_rect.y,
                reset_rect.w,
                reset_rect.h,
                act_h * 0.5,
                reset_hov,
                false,
                accent,
            );
            r.draw_text(
                tr.focus_reset,
                reset_rect.x,
                reset_rect.y,
                reset_rect.w,
                reset_rect.h,
                family,
                11.5 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, 0.88),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: reset_rect,
                action: WidgetAction::FocusReset,
            });
            draw_page_dots(r, &mut self.widgets, ExpandedPanel::Focus);
            return;
        }

        if self.expanded_panel == ExpandedPanel::Shelf {
            let hdr_txt = tr.shelf_title.to_uppercase();
            let hdr_w = (r.measure_text_width(&hdr_txt, family, 10.0 * fscale, 700).ceil() + 20.0)
                .clamp(68.0, 180.0);
            r.draw_glass_pill_btn(art_x, hdr_y, hdr_w, hdr_h, hdr_h * 0.5, false, false, accent);
            r.draw_text(
                &hdr_txt,
                art_x,
                hdr_y,
                hdr_w,
                hdr_h,
                family,
                10.0 * fscale,
                700,
                accent,
                TextAlign::Center,
                crisp,
            );
            if !self.config.pinned_files.is_empty() {
                let clr_rect = RectF {
                    x: art_x + hdr_w + 8.0,
                    y: hdr_y,
                    w: 52.0,
                    h: hdr_h,
                };
                let clr_hov = clr_rect.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(
                    clr_rect.x,
                    clr_rect.y,
                    clr_rect.w,
                    clr_rect.h,
                    hdr_h * 0.5,
                    clr_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    tr.shelf_clear,
                    clr_rect.x,
                    clr_rect.y,
                    clr_rect.w,
                    clr_rect.h,
                    family,
                    10.0 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.88),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: clr_rect,
                    action: WidgetAction::ShelfClearAll,
                });
            }

            let panel_x = cx + pad_x;
            let panel_y = header_panel_y;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - (panel_y - cy) - pad_bottom).max(60.0);
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );

            if self.config.pinned_files.is_empty() {
                r.draw_text(
                    tr.shelf_empty,
                    panel_x + 16.0,
                    panel_y + 8.0,
                    panel_w - 32.0,
                    panel_h - 16.0,
                    family,
                    12.0 * fscale,
                    base_w,
                    Rgba::new(1.0, 1.0, 1.0, 0.66),
                    TextAlign::Center,
                    crisp,
                );
            } else {
                let mut ry = panel_y + 10.0;
                let row_h = 28.0;
                for (idx, path) in self.config.pinned_files.iter().take(5).enumerate() {
                    let row_rect = RectF {
                        x: panel_x + 10.0,
                        y: ry,
                        w: panel_w - 20.0,
                        h: row_h,
                    };
                    let name = std::path::Path::new(path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(path.as_str());
                    let open_rect = RectF {
                        x: row_rect.x,
                        y: row_rect.y,
                        w: (row_rect.w - 58.0).max(40.0),
                        h: row_h,
                    };
                    let drag_rect = RectF {
                        x: row_rect.x + row_rect.w - 54.0,
                        y: row_rect.y + 2.0,
                        w: 24.0,
                        h: 24.0,
                    };
                    let rm_rect = RectF {
                        x: row_rect.x + row_rect.w - 26.0,
                        y: row_rect.y + 2.0,
                        w: 24.0,
                        h: 24.0,
                    };
                    let open_hov = open_rect.contains(self.mouse_x, self.mouse_y);
                    r.fill_rounded_rect(
                        row_rect.x,
                        row_rect.y,
                        row_rect.w,
                        row_rect.h,
                        9.0,
                        Rgba::new(1.0, 1.0, 1.0, if open_hov { 0.12 } else { 0.045 }),
                    );
                    r.draw_rounded_rect(
                        row_rect.x,
                        row_rect.y,
                        row_rect.w,
                        row_rect.h,
                        9.0,
                        1.0,
                        Rgba::new(1.0, 1.0, 1.0, if open_hov { 0.20 } else { 0.08 }),
                    );
                    draw_folder_icon(r, row_rect.x + 14.0, row_rect.y + row_h * 0.5, accent);
                    r.draw_text(
                        name,
                        row_rect.x + 28.0,
                        row_rect.y,
                        (open_rect.w - 32.0).max(20.0),
                        row_h,
                        family,
                        11.5 * fscale,
                        600,
                        Rgba::new(1.0, 1.0, 1.0, 0.94),
                        TextAlign::Left,
                        crisp,
                    );
                    self.widgets.push(HitItem {
                        rect: open_rect,
                        action: WidgetAction::ShelfPressFile(idx),
                    });

                    let drag_hov = drag_rect.contains(self.mouse_x, self.mouse_y);
                    r.draw_glass_circle_btn(
                        drag_rect.x + 12.0,
                        drag_rect.y + 12.0,
                        11.5,
                        drag_hov,
                        false,
                        false,
                        accent,
                    );
                    draw_drag_handle_icon(
                        r,
                        drag_rect.x + 12.0,
                        drag_rect.y + 12.0,
                        Rgba::new(1.0, 1.0, 1.0, 0.85),
                    );
                    self.widgets.push(HitItem {
                        rect: drag_rect,
                        action: WidgetAction::ShelfDragFile(idx),
                    });

                    let rm_hov = rm_rect.contains(self.mouse_x, self.mouse_y);
                    r.draw_glass_circle_btn(
                        rm_rect.x + 12.0,
                        rm_rect.y + 12.0,
                        11.5,
                        rm_hov,
                        false,
                        false,
                        Rgba::u8(248, 113, 113, 1.0),
                    );
                    draw_close_icon(
                        r,
                        rm_rect.x + 12.0,
                        rm_rect.y + 12.0,
                        Rgba::new(1.0, 1.0, 1.0, 0.78),
                    );
                    self.widgets.push(HitItem {
                        rect: rm_rect,
                        action: WidgetAction::ShelfRemoveFile(idx),
                    });
                    ry += row_h + 6.0;
                }
            }
            draw_page_dots(r, &mut self.widgets, ExpandedPanel::Shelf);
            return;
        }

        if self.expanded_panel == ExpandedPanel::Perf {
            let hdr_txt = tr.perf_title.to_uppercase();
            let hdr_w = (r.measure_text_width(&hdr_txt, family, 10.0 * fscale, 700).ceil() + 20.0)
                .clamp(80.0, 200.0);
            r.draw_glass_pill_btn(art_x, hdr_y, hdr_w, hdr_h, hdr_h * 0.5, false, false, accent);
            r.draw_text(
                &hdr_txt,
                art_x,
                hdr_y,
                hdr_w,
                hdr_h,
                family,
                10.0 * fscale,
                700,
                accent,
                TextAlign::Center,
                crisp,
            );

            let panel_x = cx + pad_x;
            let panel_y = header_panel_y;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - (panel_y - cy) - pad_bottom).max(60.0);
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );

            let pad_x_in = 14.0 * s;
            let pad_y_in = 10.0 * s;
            let bar_x = panel_x + pad_x_in;
            let bar_w = (panel_w - pad_x_in * 2.0).max(80.0);
            // Each bar sits right under its own label; the free height goes between the rows.
            let bar_h = (5.0 * s).round().max(4.0);
            let bar_dy = 18.0 * s;
            let row_step = (panel_h - pad_y_in * 2.0 - bar_dy - bar_h) * 0.5;

            let mut draw_perf_row = |idx: usize,
                                 tag: &str,
                                 spec: Option<&str>,
                                 pct: Option<u8>,
                                 temp_c: Option<i16>,
                                 bar_pct: u8| {
                let ry = panel_y + pad_y_in + idx as f32 * row_step;
                let tag_w = r
                    .measure_text_width(tag, family, 10.5 * fscale, 700)
                    .ceil()
                    .max(26.0 * s);
                r.draw_text(
                    tag,
                    bar_x,
                    ry,
                    tag_w,
                    16.0 * s,
                    family,
                    10.5 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.65),
                    TextAlign::Left,
                    crisp,
                );

                let right_end = bar_x + bar_w;
                let load_col = if bar_pct >= LOAD_HOT_PCT {
                    Rgba::u8(248, 113, 113, 0.96)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.95)
                };
                let mut right_reserve = 48.0 * s;

                match (pct, temp_c) {
                    (Some(p), Some(t)) => {
                        let temp_str = format!("{t}\u{00B0}C");
                        let temp_w =
                            r.measure_text_width(&temp_str, family, 10.0 * fscale, 500).ceil() + 2.0;
                        let temp_col = if t < 65 {
                            Rgba::new(1.0, 1.0, 1.0, 0.60)
                        } else {
                            thermal_color(thermal_tone(t), 0.98)
                        };
                        r.draw_text(
                            &temp_str,
                            right_end - temp_w,
                            ry,
                            temp_w,
                            16.0 * s,
                            family,
                            10.0 * fscale,
                            500,
                            temp_col,
                            TextAlign::Right,
                            crisp,
                        );
                        let sep_w = 10.0 * s;
                        let sep_x = right_end - temp_w - sep_w;
                        r.draw_text(
                            "\u{00B7}",
                            sep_x,
                            ry,
                            sep_w,
                            16.0 * s,
                            family,
                            11.0 * fscale,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, 0.35),
                            TextAlign::Center,
                            crisp,
                        );
                        let pct_str = format!("{p}%");
                        let pct_w =
                            r.measure_text_width(&pct_str, family, 11.5 * fscale, 700).ceil() + 2.0;
                        r.draw_text(
                            &pct_str,
                            sep_x - pct_w,
                            ry,
                            pct_w,
                            16.0 * s,
                            family,
                            11.5 * fscale,
                            700,
                            load_col,
                            TextAlign::Right,
                            crisp,
                        );
                        right_reserve = temp_w + sep_w + pct_w + 8.0 * s;
                    }
                    (Some(p), None) => {
                        let pct_str = format!("{p}%");
                        let pct_w =
                            r.measure_text_width(&pct_str, family, 11.5 * fscale, 700).ceil() + 4.0;
                        r.draw_text(
                            &pct_str,
                            right_end - pct_w,
                            ry,
                            pct_w,
                            16.0 * s,
                            family,
                            11.5 * fscale,
                            700,
                            load_col,
                            TextAlign::Right,
                            crisp,
                        );
                        right_reserve = pct_w + 8.0 * s;
                    }
                    (None, Some(t)) => {
                        let temp_str = format!("{t}\u{00B0}C");
                        let temp_w =
                            r.measure_text_width(&temp_str, family, 11.0 * fscale, 700).ceil() + 4.0;
                        let temp_col = if t < 65 {
                            Rgba::new(1.0, 1.0, 1.0, 0.78)
                        } else {
                            thermal_color(thermal_tone(t), 0.98)
                        };
                        r.draw_text(
                            &temp_str,
                            right_end - temp_w,
                            ry,
                            temp_w,
                            16.0 * s,
                            family,
                            11.0 * fscale,
                            700,
                            temp_col,
                            TextAlign::Right,
                            crisp,
                        );
                        right_reserve = temp_w + 8.0 * s;
                    }
                    (None, None) => {
                        let na_w = (bar_w * 0.45).max(52.0 * s);
                        r.draw_text(
                            tr.cc_unavailable,
                            right_end - na_w,
                            ry,
                            na_w,
                            16.0 * s,
                            family,
                            10.2 * fscale,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, 0.44),
                            TextAlign::Right,
                            crisp,
                        );
                    }
                }

                if let Some(spec_str) = spec {
                    let spec_x = bar_x + tag_w + 6.0 * s;
                    let spec_w = (right_end - right_reserve - spec_x).max(0.0);
                    if spec_w > 24.0 * s {
                        r.draw_text(
                            spec_str,
                            spec_x,
                            ry + 0.5 * s,
                            spec_w,
                            15.0 * s,
                            family,
                            9.5 * fscale,
                            500,
                            Rgba::new(1.0, 1.0, 1.0, 0.40),
                            TextAlign::Left,
                            crisp,
                        );
                    }
                }

                let by = ry + bar_dy;
                r.fill_rounded_rect(
                    bar_x,
                    by,
                    bar_w,
                    bar_h,
                    bar_h * 0.5,
                    Rgba::new(1.0, 1.0, 1.0, 0.10),
                );
                let fill_w = if bar_pct > 0 {
                    (bar_w * (bar_pct as f32 / 100.0)).max(bar_h)
                } else {
                    0.0
                };
                if fill_w > 0.5 {
                    r.fill_rounded_rect(
                        bar_x,
                        by,
                        fill_w,
                        bar_h,
                        bar_h * 0.5,
                        load_bar_color(bar_pct, accent),
                    );
                }
            };

            let cpu = self.stats.cpu_percent.min(100);
            let cpu_spec = match crate::telemetry::cpu_name() {
                Some(name) => name.to_string(),
                None => format!("{} {}", self.hardware.cpu_cores, tr.perf_cores),
            };
            draw_perf_row(0, "CPU", Some(&cpu_spec), Some(cpu), self.stats.cpu_temp_c, cpu);

            let ram = self.stats.ram_percent.min(100);
            let total_gb = if self.stats.ram_total_gb > 0.1 {
                self.stats.ram_total_gb
            } else {
                self.hardware.total_ram_gb
            };
            let ram_spec = format!("{:.1} / {:.1} GB", self.stats.ram_used_gb, total_gb);
            draw_perf_row(1, "RAM", Some(&ram_spec), Some(ram), None, ram);

            let gpu_pct = self.stats.gpu_percent.map(|g| g.min(100));
            draw_perf_row(
                2,
                "GPU",
                crate::telemetry::gpu_name(),
                gpu_pct,
                self.stats.gpu_temp_c,
                gpu_pct.unwrap_or(0),
            );

            draw_page_dots(r, &mut self.widgets, ExpandedPanel::Perf);
            return;
        }

        // Media page: Album artwork + source badge + metadata + controls
        let art_rect = RectF {
            x: art_x,
            y: art_y,
            w: art_sz,
            h: art_sz,
        };
        let art_hov = self.media.has_session && art_rect.contains(self.mouse_x, self.mouse_y);
        if let Some(ref art) = self.art {
            r.draw_art_cover(art, art_x, art_y, art_sz, art_sz, art_r);
            r.draw_rounded_rect(
                art_x,
                art_y,
                art_sz,
                art_sz,
                art_r,
                if art_hov { 1.5 } else { 1.0 },
                if art_hov {
                    accent.with_alpha(0.75)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.28)
                },
            );
        } else {
            r.draw_glass_pill_btn(art_x, art_y, art_sz, art_sz, art_r, art_hov, false, accent);
            draw_music_icon(r, art_x + art_sz * 0.5, art_y + art_sz * 0.5, 13.0 * s, accent);
        }
        if self.media.has_session {
            self.widgets.push(HitItem {
                rect: art_rect,
                action: WidgetAction::ActivateMediaSource,
            });
        }

        // Metadata column
        let meta_x = art_x + art_sz + 13.0;
        let meta_w = (cw - pad_x - pad_r - art_sz - 13.0).max(120.0);

        let mut sw_x = meta_x;
        let badge_h = hdr_h;
        let badge_y = hdr_y;
        let sw_w = (34.0 * s).round();
        let sw_gap = (6.0 * s).round();
        if self.config.show_app_badge {
            let source_txt =
                format_media_source_badge(&self.media, tr.source_media, tr.source_fallback);
            let badge_font_sz = 9.8 * fscale;
            let badge_sig = hash_measure_sig(&source_txt, family, badge_font_sz, 700);
            let badge_txt_w = if self.np_badge_w_sig == badge_sig {
                self.np_badge_w
            } else {
                let w = r
                    .measure_text_width(&source_txt, family, badge_font_sz, 700)
                    .ceil();
                self.np_badge_w_sig = badge_sig;
                self.np_badge_w = w;
                w
            };
            let sw_reserve = if self.media.session_count > 1 {
                sw_w + sw_gap + 6.0 * s
            } else {
                6.0 * s
            };
            let avail_badge_w = (leftmost_util_x - meta_x - sw_reserve).max(40.0 * s);
            let max_badge_w = avail_badge_w.min(168.0 * s);
            let min_badge_w = (46.0 * s).min(max_badge_w);

            let dot_r = (2.6 * s).clamp(2.2, 3.2);
            let pad_l = (8.5 * s).round();
            let dot_gap = (5.5 * s).round();
            let pad_r_in = (9.5 * s).round();
            let content_extra = if self.media.has_session {
                pad_l + dot_r * 2.0 + dot_gap + pad_r_in
            } else {
                16.0 * s
            };
            let badge_w = (badge_txt_w + content_extra).clamp(min_badge_w, max_badge_w);
            let badge_rect = RectF {
                x: meta_x,
                y: badge_y,
                w: badge_w,
                h: badge_h,
            };
            let badge_hov = self.media.has_session && badge_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                meta_x,
                badge_y,
                badge_w,
                badge_h,
                badge_h * 0.5,
                badge_hov,
                false,
                accent,
            );
            if self.media.has_session {
                let dot_cx = meta_x + pad_l + dot_r;
                let dot_cy = badge_y + badge_h * 0.5;
                if self.media.is_playing {
                    r.fill_circle(dot_cx, dot_cy, dot_r + 1.8 * s, accent.with_alpha(0.24));
                    r.fill_circle(dot_cx, dot_cy, dot_r, accent);
                } else {
                    r.fill_circle(dot_cx, dot_cy, dot_r, Rgba::new(1.0, 1.0, 1.0, 0.36));
                }
                let txt_x = meta_x + pad_l + dot_r * 2.0 + dot_gap;
                let txt_w = (badge_w - (txt_x - meta_x) - pad_r_in).max(8.0);
                r.push_rect_clip(txt_x, badge_y, txt_w, badge_h);
                r.draw_text(
                    &source_txt,
                    txt_x,
                    badge_y,
                    txt_w,
                    badge_h,
                    family,
                    badge_font_sz,
                    700,
                    accent,
                    TextAlign::Left,
                    crisp,
                );
                r.pop_rect_clip();
                self.widgets.push(HitItem {
                    rect: badge_rect,
                    action: WidgetAction::ActivateMediaSource,
                });
            } else {
                let pad_idle = 8.0 * s;
                let txt_w = (badge_w - pad_idle * 2.0).max(8.0);
                r.push_rect_clip(meta_x + pad_idle, badge_y, txt_w, badge_h);
                r.draw_text(
                    &source_txt,
                    meta_x + pad_idle,
                    badge_y,
                    txt_w,
                    badge_h,
                    family,
                    badge_font_sz,
                    700,
                    accent,
                    TextAlign::Center,
                    crisp,
                );
                r.pop_rect_clip();
            }
            sw_x = meta_x + badge_w + sw_gap;
        }

        if self.media.session_count > 1 {
            let sw_txt = format!("{}/{}", self.media.session_index + 1, self.media.session_count);
            let sw_rect = RectF {
                x: sw_x,
                y: badge_y,
                w: sw_w,
                h: badge_h,
            };
            let hov = sw_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                sw_rect.x,
                sw_rect.y,
                sw_rect.w,
                sw_rect.h,
                badge_h * 0.5,
                hov,
                false,
                accent,
            );
            r.draw_text(
                &sw_txt,
                sw_rect.x,
                sw_rect.y,
                sw_rect.w,
                sw_rect.h,
                family,
                10.0 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, 0.94),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: sw_rect,
                action: WidgetAction::MediaSwitch,
            });
        }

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

        // Ping-pong horizontal marquee for long song titles & artists so NOTHING EVER gets truncated with "..."!
        // Place title cleanly below the top-right toolbar buttons so it can span the full metadata width.
        let title_y = cy + Self::media_title_off(s);
        let artist_y = title_y + MEDIA_ARTIST_DY;
        let title_avail_w = meta_w;
        let title_sz = 14.2 * fscale;
        let title_sig = hash_measure_sig(title, family, title_sz, 700);
        let title_w = if self.np_title_w_sig == title_sig {
            self.np_title_w
        } else {
            let w = r.measure_text_width(title, family, title_sz, 700).ceil();
            self.np_title_w_sig = title_sig;
            self.np_title_w = w;
            w
        };
        let title_overflow = (title_w - title_avail_w + 8.0).max(0.0);
        r.push_rect_clip(meta_x, title_y - 1.0, title_avail_w, 23.0);
        if self.config.title_marquee && title_overflow > 0.5 {
            let off = ping_pong_offset(self.title_marquee_secs, title_overflow, 26.0 * s);
            r.draw_text(
                title,
                meta_x - off,
                title_y,
                title_w + 24.0,
                21.0,
                family,
                title_sz,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.98),
                TextAlign::Left,
                crisp,
            );
        } else {
            r.draw_text(
                title,
                meta_x,
                title_y,
                title_avail_w.max(title_w + 20.0),
                21.0,
                family,
                title_sz,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.98),
                TextAlign::Left,
                crisp,
            );
        }
        r.pop_rect_clip();

        let artist_sz = 11.8 * fscale;
        let artist_sig = hash_measure_sig(artist, family, artist_sz, base_w);
        let artist_w = if self.np_artist_w_sig == artist_sig {
            self.np_artist_w
        } else {
            let w = r.measure_text_width(artist, family, artist_sz, base_w).ceil();
            self.np_artist_w_sig = artist_sig;
            self.np_artist_w = w;
            w
        };
        let artist_overflow = (artist_w - meta_w + 8.0).max(0.0);
        r.push_rect_clip(meta_x, artist_y - 1.0, meta_w, 19.0);
        if self.config.title_marquee && artist_overflow > 0.5 {
            let off = ping_pong_offset(self.title_marquee_secs, artist_overflow, 24.0 * s);
            r.draw_text(
                artist,
                meta_x - off,
                artist_y,
                artist_w + 24.0,
                17.0,
                family,
                artist_sz,
                base_w,
                Rgba::new(1.0, 1.0, 1.0, 0.74),
                TextAlign::Left,
                crisp,
            );
        } else {
            r.draw_text(
                artist,
                meta_x,
                artist_y,
                meta_w.max(artist_w + 20.0),
                17.0,
                family,
                artist_sz,
                base_w,
                Rgba::new(1.0, 1.0, 1.0, 0.74),
                TextAlign::Left,
                crisp,
            );
        }
        r.pop_rect_clip();
        self.title_has_overflow = title_overflow > 0.5 || artist_overflow > 0.5;

        // Tight, balanced vertical rhythm + optional centered 3-line Liquid Glass Live Lyrics stage!
        let show_lyr = self.should_show_expanded_lyrics_stage();
        let lyrics_extra_h = if show_lyr {
            self.expanded_lyrics_extra_h(s)
        } else {
            0.0
        };
        if show_lyr {
            let stage_x = cx + pad_x;
            let stage_y = cy + Self::lyrics_stage_off(s);
            let stage_w = (cw - pad_x - pad_r).max(80.0);
            let stage_h = self.expanded_lyrics_stage_h(s);
            let panel_tint = self.art.as_ref().map(|a| a.tint).unwrap_or(accent);
            r.draw_liquid_glass_panel(
                stage_x,
                stage_y,
                stage_w,
                stage_h,
                15.0 * s,
                panel_tint,
                self.config.specular_intensity,
            );

            let tx = stage_x + 12.0 * s;
            let tw = (stage_w - 24.0 * s).max(40.0);
            let lyr_mul = self.config.lyrics_expanded_font_scale.clamp(0.80, 1.80);
            let cur_sz = 13.0 * fscale * lyr_mul;
            let sub_sz = 11.0 * fscale * lyr_mul;
            let lyr_align = self.lyric_text_align();

            let exp_sig = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                self.lyrics.track_key.hash(&mut h);
                self.lyric_line_idx.hash(&mut h);
                self.lyric_is_real.hash(&mut h);
                self.lyric_cur_text.hash(&mut h);
                (tw * 2.0).round().to_bits().hash(&mut h);
                (cur_sz * 10.0).round().to_bits().hash(&mut h);
                family.hash(&mut h);
                lyr_align.hash(&mut h);
                h.finish()
            };
            if self.exp_lyr_sig != exp_sig {
                self.exp_lyr_sig = exp_sig;
                let (prev2_txt, prev_txt, cur_txt, next_txt) = self.resolve_lyric_window();
                let prev2_s = prev2_txt.to_string();
                let prev_s = prev_txt.to_string();
                let cur_s = cur_txt.to_string();
                let next_s = next_txt.to_string();
                if !self.lyric_is_real {
                    let intro_title = if !self.lyric_cur_text.is_empty() {
                        self.lyric_cur_text.clone()
                    } else {
                        self.media.title.trim().to_string()
                    };
                    self.exp_lyr_intro =
                        wrap_lyric_to_block(r, &intro_title, tw, family, cur_sz, 700, lyr_align);
                    self.exp_lyr_prev2 = WrappedBlock::default();
                    self.exp_lyr_prev = WrappedBlock::default();
                    self.exp_lyr_prev_big = WrappedBlock::default();
                    self.exp_lyr_cur = WrappedBlock::default();
                    self.exp_lyr_cur_small = WrappedBlock::default();
                    self.exp_lyr_next = WrappedBlock::default();
                } else {
                    self.exp_lyr_intro = WrappedBlock::default();
                    self.exp_lyr_prev2 = wrap_lyric_to_block_with_layout(
                        r, &prev2_s, tw, family, cur_sz, 700, sub_sz, 500, lyr_align,
                    );
                    self.exp_lyr_prev = wrap_lyric_to_block_with_layout(
                        r, &prev_s, tw, family, cur_sz, 700, sub_sz, 500, lyr_align,
                    );
                    self.exp_lyr_prev_big =
                        wrap_lyric_to_block(r, &prev_s, tw, family, cur_sz, 700, lyr_align);
                    self.exp_lyr_cur =
                        wrap_lyric_to_block(r, &cur_s, tw, family, cur_sz, 700, lyr_align);
                    self.exp_lyr_cur_small = wrap_lyric_to_block_with_layout(
                        r, &cur_s, tw, family, cur_sz, 700, sub_sz, 500, lyr_align,
                    );
                    self.exp_lyr_next = wrap_lyric_to_block_with_layout(
                        r, &next_s, tw, family, cur_sz, 700, sub_sz, 500, lyr_align,
                    );
                }
            }

            let row_h = (16.5 * s * lyr_mul).max(16.5 * s);
            let sub_lh = (sub_sz * 1.26).max(13.5 * s);
            let cur_lh = (cur_sz * 1.26).max(15.0 * s);
            let small_h = |b: &WrappedBlock| if b.lines.len() > 1 { sub_lh * 2.0 } else { row_h };
            let big_h = |b: &WrappedBlock| {
                if b.lines.len() > 1 {
                    cur_lh * 2.0
                } else {
                    (19.5 * s * lyr_mul).max(19.5 * s)
                }
            };
            // Where the rows rested for the previous line, and where they rest for this one.
            let old_h = [
                small_h(&self.exp_lyr_prev2),
                big_h(&self.exp_lyr_prev_big),
                small_h(&self.exp_lyr_cur_small),
            ];
            let new_h = [
                small_h(&self.exp_lyr_prev),
                big_h(&self.exp_lyr_cur),
                small_h(&self.exp_lyr_next),
            ];
            let old_c = lyric_row_centers(old_h, stage_y, stage_h, row_h, s);
            let new_c = lyric_row_centers(new_h, stage_y, stage_h, row_h, s);
            let t = self.lyric_anim.clamp(0.0, 1.0);
            let ease = t * t * (3.0 - 2.0 * t);

            r.push_rect_clip(tx, stage_y + 2.0 * s, tw, (stage_h - 4.0 * s).max(1.0));
            if !self.lyric_is_real {
                draw_wrapped_block(
                    r,
                    &self.exp_lyr_intro,
                    tx,
                    stage_y + 6.0 * s,
                    tw,
                    (stage_h - 12.0 * s).max(20.0),
                    family,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.92),
                    lyr_align,
                    crisp,
                );
            } else {
                let st = LyricRowStyle { x: tx, w: tw, family, align: lyr_align, crisp };
                let (faint_p, faint_n, full) = (LYRIC_PREV_ALPHA, LYRIC_NEXT_ALPHA, 0.98);
                let lerp = |a: f32, b: f32| a + (b - a) * ease;
                if t < 0.999 {
                    // Every row travels from its old resting place to its new one.
                    let (p2, n) = (&self.exp_lyr_prev2, &self.exp_lyr_next);
                    let p2_c = lerp(old_c[0], old_c[0] + new_c[0] - old_c[1]);
                    draw_lyric_row(r, &st, p2, 500, p2_c, old_h[0], faint_p * (1.0 - ease));
                    let n_c = lerp(new_c[2] + old_c[2] - new_c[1], new_c[2]);
                    draw_lyric_row(r, &st, n, 500, n_c, new_h[2], faint_n * ease);
                    draw_lyric_morph(
                        r,
                        &st,
                        LyricPose { block: &self.exp_lyr_prev_big, weight: 700, cy: old_c[1], h: old_h[1] },
                        LyricPose { block: &self.exp_lyr_prev, weight: 500, cy: new_c[0], h: new_h[0] },
                        ease,
                        lerp(full, faint_p),
                    );
                    draw_lyric_morph(
                        r,
                        &st,
                        LyricPose { block: &self.exp_lyr_cur_small, weight: 500, cy: old_c[2], h: old_h[2] },
                        LyricPose { block: &self.exp_lyr_cur, weight: 700, cy: new_c[1], h: new_h[1] },
                        ease,
                        lerp(faint_n, full),
                    );
                } else {
                    let rows = [
                        (&self.exp_lyr_prev, 500, faint_p),
                        (&self.exp_lyr_cur, 700, full),
                        (&self.exp_lyr_next, 500, faint_n),
                    ];
                    for (k, (block, weight, a)) in rows.into_iter().enumerate() {
                        let (y, h) = (new_c[k] - new_h[k] * 0.5, new_h[k]);
                        let col = Rgba::new(1.0, 1.0, 1.0, a);
                        draw_wrapped_block(
                            r, block, tx, y, tw, h, family, weight, col, lyr_align, crisp,
                        );
                    }
                }
            }
            r.pop_rect_clip();

            // Per-song quick lyric sync nudge pill: invisible unless hovering the lyrics box
            // (or showing a tiny saved offset readout when non-zero for an MV!)
            let stage_rect = RectF {
                x: stage_x,
                y: stage_y,
                w: stage_w,
                h: stage_h,
            };
            self.lyrics_stage_rect = Some(stage_rect);
            let song_off = self.current_song_offset();
            let stage_hov = stage_rect.contains(self.mouse_x, self.mouse_y);
            if stage_hov {
                let bh = 18.0;
                let by = stage_y + 5.0;
                let minus_rect = RectF {
                    x: stage_x + stage_w - 86.0,
                    y: by,
                    w: 22.0,
                    h: bh,
                };
                let val_rect = RectF {
                    x: stage_x + stage_w - 62.0,
                    y: by,
                    w: 36.0,
                    h: bh,
                };
                let plus_rect = RectF {
                    x: stage_x + stage_w - 24.0,
                    y: by,
                    w: 20.0,
                    h: bh,
                };
                let m_hov = minus_rect.contains(self.mouse_x, self.mouse_y);
                let v_hov = val_rect.contains(self.mouse_x, self.mouse_y);
                let p_hov = plus_rect.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(
                    minus_rect.x,
                    minus_rect.y,
                    minus_rect.w,
                    minus_rect.h,
                    9.0,
                    m_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    "-",
                    minus_rect.x,
                    minus_rect.y,
                    minus_rect.w,
                    minus_rect.h,
                    family,
                    11.0 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.95),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: minus_rect,
                    action: WidgetAction::NudgeSongLyricOffset(-0.5),
                });

                r.draw_glass_pill_btn(
                    val_rect.x,
                    val_rect.y,
                    val_rect.w,
                    val_rect.h,
                    9.0,
                    v_hov,
                    song_off.abs() >= 0.05,
                    accent,
                );
                let off_lbl = if song_off.abs() < 0.05 {
                    "0s".to_string()
                } else {
                    format!("{song_off:+.1}s")
                };
                r.draw_text(
                    &off_lbl,
                    val_rect.x,
                    val_rect.y,
                    val_rect.w,
                    val_rect.h,
                    family,
                    9.5 * fscale,
                    700,
                    if song_off.abs() >= 0.05 {
                        accent_label(accent)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.82)
                    },
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: val_rect,
                    action: WidgetAction::ResetSongLyricOffset,
                });

                r.draw_glass_pill_btn(
                    plus_rect.x,
                    plus_rect.y,
                    plus_rect.w,
                    plus_rect.h,
                    9.0,
                    p_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    "+",
                    plus_rect.x,
                    plus_rect.y,
                    plus_rect.w,
                    plus_rect.h,
                    family,
                    11.0 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.95),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: plus_rect,
                    action: WidgetAction::NudgeSongLyricOffset(0.5),
                });
            } else if song_off.abs() >= 0.05 {
                let tag_rect = RectF {
                    x: stage_x + stage_w - 44.0,
                    y: stage_y + 5.0,
                    w: 38.0,
                    h: 16.0,
                };
                r.fill_rounded_rect(
                    tag_rect.x,
                    tag_rect.y,
                    tag_rect.w,
                    tag_rect.h,
                    8.0,
                    Rgba::new(1.0, 1.0, 1.0, 0.12),
                );
                r.draw_text(
                    &format!("{song_off:+.1}s"),
                    tag_rect.x,
                    tag_rect.y,
                    tag_rect.w,
                    tag_rect.h,
                    family,
                    9.0 * fscale,
                    700,
                    accent.with_alpha(0.90),
                    TextAlign::Center,
                    crisp,
                );
            }
        }

        let media_base_target = self.media_base_height(s);
        let media_base_h = media_base_target.min(ch);
        let seek_y = cy + 86.0 * s + lyrics_extra_h;
        let eff_dur = if self.media.duration_secs > 0.0 {
            self.media.duration_secs
        } else if self.has_expanded_lyrics() {
            self.lyrics.duration_secs.unwrap_or(0.0)
        } else {
            0.0
        };
        let mut pos_buf = [0u8; 16];
        let mut dur_buf = [0u8; 16];
        let pos_txt = format_duration_buf(self.display_pos_secs, &mut pos_buf);
        let dur_txt = format_duration_buf(eff_dur, &mut dur_buf);
        r.draw_text(
            pos_txt,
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
            w: (cw - pad_x - pad_r - 84.0).max(40.0),
            h: 20.0,
        };
        let pct = if eff_dur > 0.0 {
            (self.display_pos_secs / eff_dur).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        if self.config.progress_style == "wavy" {
            draw_wavy_progress(
                r,
                track_rect,
                pct,
                self.media.is_playing && !self.config.reduce_motion,
                self.wavy_phase,
                accent,
            );
        } else {
            draw_slider(r, track_rect, pct, accent);
        }
        if self.media.has_session && eff_dur > 0.0 {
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
            dur_txt,
            cx + cw - pad_r - 36.0,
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

        // Bottom controls row: Prev, Play/Pause, Next, Shuffle, Repeat, (Spotify Like), EQ, and inline volume
        let ctrl_y = cy + Self::media_ctrl_off(s) + lyrics_extra_h;
        let prev_rect = RectF {
            x: cx + pad_x,
            y: ctrl_y - 15.0,
            w: 30.0,
            h: 30.0,
        };
        let play_rect = RectF {
            x: cx + pad_x + 36.0,
            y: ctrl_y - 17.0,
            w: 34.0,
            h: 34.0,
        };
        let next_rect = RectF {
            x: cx + pad_x + 76.0,
            y: ctrl_y - 15.0,
            w: 30.0,
            h: 30.0,
        };

        let prev_hov = prev_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            prev_rect.x + 15.0,
            ctrl_y,
            15.0,
            prev_hov,
            false,
            false,
            accent,
        );
        draw_skip_icon(r, prev_rect.x + 15.0, ctrl_y, false, Rgba::new(1.0, 1.0, 1.0, 0.96));
        self.widgets.push(HitItem {
            rect: prev_rect,
            action: WidgetAction::MediaPrev,
        });

        let play_hov = play_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            play_rect.x + 17.0,
            ctrl_y,
            if play_hov { 18.0 } else { 17.0 },
            play_hov,
            false,
            true,
            accent,
        );
        draw_play_pause_icon(
            r,
            play_rect.x + 17.0,
            ctrl_y,
            self.media.is_playing,
            Rgba::new(1.0, 1.0, 1.0, 0.98),
        );
        self.widgets.push(HitItem {
            rect: play_rect,
            action: WidgetAction::MediaToggle,
        });

        let next_hov = next_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            next_rect.x + 15.0,
            ctrl_y,
            15.0,
            next_hov,
            false,
            false,
            accent,
        );
        draw_skip_icon(r, next_rect.x + 15.0, ctrl_y, true, Rgba::new(1.0, 1.0, 1.0, 0.96));
        self.widgets.push(HitItem {
            rect: next_rect,
            action: WidgetAction::MediaNext,
        });

        // Shuffle, Repeat & Like controls (gated by SMTC Controls / UIA / Browser Bridge capability)
        let mut next_btn_x = cx + pad_x + 112.0;
        if self.media.can_shuffle {
            let shuf_rect = RectF {
                x: next_btn_x,
                y: ctrl_y - 13.5,
                w: 27.0,
                h: 27.0,
            };
            let shuf_active = self.shuffle_local.unwrap_or(self.media.shuffle_active);
            let shuf_hov = shuf_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_circle_btn(
                shuf_rect.x + 13.5,
                ctrl_y,
                13.5,
                shuf_hov,
                shuf_active,
                false,
                accent,
            );
            draw_shuffle_icon(
                r,
                shuf_rect.x + 13.5,
                ctrl_y,
                if shuf_active {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.86)
                },
            );
            self.widgets.push(HitItem {
                rect: shuf_rect,
                action: WidgetAction::MediaShuffle,
            });
            next_btn_x += 32.0;
        }

        if self.media.can_repeat {
            let rep_rect = RectF {
                x: next_btn_x,
                y: ctrl_y - 13.5,
                w: 27.0,
                h: 27.0,
            };
            let rep_mode = self.repeat_local.unwrap_or(self.media.repeat_mode);
            let rep_active = rep_mode > 0;
            let rep_hov = rep_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_circle_btn(
                rep_rect.x + 13.5,
                ctrl_y,
                13.5,
                rep_hov,
                rep_active,
                false,
                accent,
            );
            draw_repeat_icon(
                r,
                rep_rect.x + 13.5,
                ctrl_y,
                rep_mode,
                if rep_active {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.86)
                },
            );
            self.widgets.push(HitItem {
                rect: rep_rect,
                action: WidgetAction::MediaRepeat,
            });
            next_btn_x += 32.0;
        }

        if self.media.can_like || (self.is_spotify_active() && self.spotify_connected) {
            let like_rect = RectF {
                x: next_btn_x,
                y: ctrl_y - 13.5,
                w: 27.0,
                h: 27.0,
            };
            let liked = self
                .spotify_liked_local
                .or(self.media.spotify_liked)
                .unwrap_or(false);
            let like_hov = like_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_circle_btn(
                like_rect.x + 13.5,
                ctrl_y,
                13.5,
                like_hov,
                liked,
                false,
                accent,
            );
            draw_heart_icon(
                r,
                like_rect.x + 13.5,
                ctrl_y,
                liked,
                if liked {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.88)
                },
            );
            self.widgets.push(HitItem {
                rect: like_rect,
                action: WidgetAction::MediaLike,
            });
            next_btn_x += 32.0;
        }

        // Inline Volume (Liquid Glass mute button + slider + live percentage readout)
        let vol_btn = RectF {
            x: cx + cw - pad_r - 128.0,
            y: ctrl_y - 13.5,
            w: 27.0,
            h: 27.0,
        };
        let viz_x = next_btn_x + 2.0;
        let viz_shown = vol_btn.x - viz_x >= 24.0;
        if viz_shown {
            draw_visualizer_scaled(
                r,
                viz_x,
                ctrl_y,
                1.0,
                self.media.is_playing,
                self.eq_phase,
                &self.config.visualizer_style,
                &self.viz_smooth,
                self.spectrum_beat,
                accent,
            );
        }
        // Zodiac glass: only the sign's small glyph, centred in the stretch the media controls
        // leave before the volume button. The constellation itself lives in the Studio tiles.
        if let Some((_, z)) = self.config.sign() {
            let gap_l = if viz_shown { viz_x + 16.0 + 8.0 } else { next_btn_x + 4.0 };
            let room = vol_btn.x - 8.0 - gap_l;
            let gsz = 18.0;
            if let (true, Some(sg)) = (room >= gsz, crate::zodiac::sign(z.id)) {
                let fade = if self.ctrl_passthrough { 0.42 } else { 1.0 };
                let (gr, gg, gb) = z.glow;
                let glow = Rgba::new(gr, gg, gb, 0.92 * fade);
                let gx = gap_l + (room - gsz) * 0.5;
                r.stroke_glyph(sg.id, sg.glyph, gx, ctrl_y - gsz * 0.5, gsz, 1.6, glow);
            }
        }

        let vol_hov = vol_btn.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            vol_btn.x + 13.5,
            ctrl_y,
            13.5,
            vol_hov,
            self.volume.muted,
            false,
            Rgba::u8(248, 113, 113, 1.0),
        );
        draw_volume_icon(
            r,
            vol_btn.x + 13.5,
            ctrl_y,
            self.volume.muted || self.volume.level == 0,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
        );
        self.widgets.push(HitItem {
            rect: vol_btn,
            action: WidgetAction::ToggleMute,
        });

        let vol_track = RectF {
            x: vol_btn.x + 31.0,
            y: ctrl_y - 10.0,
            w: 62.0,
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

        let dragging_vol = self.active_slider.map(|s| s.0) == Some(SliderId::Volume);
        let vol_num = if self.volume.muted { 0 } else { self.volume.level };
        let vol_lbl = format!("{vol_num}%");
        r.draw_text(
            &vol_lbl,
            vol_track.x + vol_track.w + 4.0,
            ctrl_y - 9.0,
            31.0,
            18.0,
            family,
            10.2 * fscale,
            if dragging_vol { 700 } else { 600 },
            if dragging_vol {
                accent
            } else if self.volume.muted {
                Rgba::new(1.0, 1.0, 1.0, 0.44)
            } else {
                Rgba::new(1.0, 1.0, 1.0, 0.78)
            },
            TextAlign::Right,
            crisp,
        );
        if dragging_vol {
            let thumb_x = vol_track.x + vol_track.w * vol_pct.clamp(0.0, 1.0);
            let badge_w = 36.0;
            let badge_h = 17.0;
            let badge_x = (thumb_x - badge_w * 0.5).clamp(cx + 8.0, cx + cw - pad_r - badge_w);
            let badge_y = (vol_track.y - badge_h - 2.0).max(cy + 4.0);
            r.fill_rounded_rect(
                badge_x,
                badge_y,
                badge_w,
                badge_h,
                8.5,
                Rgba::new(0.08, 0.10, 0.14, 0.90),
            );
            r.draw_rounded_rect(
                badge_x,
                badge_y,
                badge_w,
                badge_h,
                8.5,
                1.0,
                Rgba::new(accent.r, accent.g, accent.b, 0.85),
            );
            r.draw_text(
                &vol_lbl,
                badge_x,
                badge_y,
                badge_w,
                badge_h,
                family,
                9.5 * fscale,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.98),
                TextAlign::Center,
                crisp,
            );
        }

        // Inline expandable Audio Output Device Switcher (Speakers / Headphones / Bluetooth)
        let chip_h = (21.0 * s).round().max(18.0);
        let telem_y = cy + media_base_target - 2.0 * s;
        let telem_avail = (cy + ch - 8.0 * s) - telem_y;
        let reveal = (telem_avail / chip_h).clamp(0.0, 1.0);
        if self.show_media_telemetry_row() && reveal > 0.02 {
            let ease = reveal * reveal * (3.0 - 2.0 * reveal);
            let draw_y = telem_y + (1.0 - ease) * 4.0 * s;
            let row_w = (cw - pad_x - pad_r).max(120.0);
            draw_telemetry_chip_row(
                r,
                cx + pad_x,
                draw_y,
                row_w,
                chip_h,
                &self.stats,
                &self.config,
                family,
                fscale,
                crisp,
                ease,
            );
            if reveal >= 0.6 && self.page_enabled(ExpandedPanel::Perf) {
                self.widgets.push(HitItem {
                    rect: RectF {
                        x: cx + pad_x,
                        y: telem_y,
                        w: row_w,
                        h: chip_h,
                    },
                    action: WidgetAction::SelectExpandedPanel(ExpandedPanel::Perf),
                });
            }
        }
        let picker_top = cy + media_base_h + 2.0;
        let picker_avail = (cy + ch - 10.0) - picker_top;
        if self.audio_picker_open && picker_avail > 28.0 {
            let picker_w = (cw - pad_x - pad_r).max(80.0);
            r.fill_rounded_rect(
                cx + pad_x,
                picker_top,
                picker_w,
                1.0,
                0.5,
                Rgba::new(1.0, 1.0, 1.0, 0.16),
            );
            r.draw_text(
                &tr.audio_output_title.to_uppercase(),
                cx + pad_x,
                picker_top + 6.0,
                picker_w,
                16.0,
                family,
                10.0 * fscale,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.56),
                TextAlign::Left,
                crisp,
            );

            let list_y = picker_top + 26.0;
            let list_h = (cy + ch - 10.0 - list_y).max(1.0);
            let row_w = picker_w;
            let row_h = 30.0;
            let row_gap = 4.0;

            let total_h = (self.audio_devices.len().max(1) as f32) * (row_h + row_gap) - row_gap;
            self.picker_max_scroll = (total_h - list_h).max(0.0);
            self.picker_scroll_y = self.picker_scroll_y.clamp(0.0, self.picker_max_scroll);

            r.push_rect_clip(cx + pad_x - 2.0, list_y, row_w + 4.0, list_h);
            if self.audio_devices.is_empty() {
                r.draw_text(
                    tr.audio_no_devices,
                    cx + pad_x,
                    list_y,
                    row_w,
                    row_h,
                    family,
                    11.5 * fscale,
                    base_w,
                    Rgba::new(1.0, 1.0, 1.0, 0.62),
                    TextAlign::Center,
                    crisp,
                );
            } else {
                let mut ry = list_y - self.picker_scroll_y;
                for i in 0..self.audio_devices.len() {
                    let row_rect = RectF {
                        x: cx + pad_x,
                        y: ry,
                        w: row_w,
                        h: row_h,
                    };
                    if row_rect.y + row_rect.h > list_y && row_rect.y < list_y + list_h {
                        let hov = row_rect.contains(self.mouse_x, self.mouse_y);
                        let is_def = self.audio_devices[i].is_default;
                        let is_hp = self.audio_devices[i].is_headphone;
                        r.draw_glass_pill_btn(
                            row_rect.x,
                            row_rect.y,
                            row_rect.w,
                            row_rect.h,
                            10.0,
                            hov,
                            is_def,
                            accent,
                        );
                        let icon_col = if is_def {
                            accent
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, 0.80)
                        };
                        if is_hp {
                            draw_headphone_icon(
                                r,
                                row_rect.x + 15.0,
                                row_rect.y + row_rect.h * 0.5,
                                icon_col,
                            );
                        } else {
                            draw_speaker_output_icon(
                                r,
                                row_rect.x + 15.0,
                                row_rect.y + row_rect.h * 0.5,
                                icon_col,
                            );
                        }
                        r.draw_text(
                            &self.audio_devices[i].name,
                            row_rect.x + 30.0,
                            row_rect.y,
                            (row_rect.w - 56.0).max(40.0),
                            row_rect.h,
                            family,
                            11.5 * fscale,
                            if is_def { 600 } else { base_w },
                            Rgba::new(1.0, 1.0, 1.0, if is_def { 0.98 } else { 0.86 }),
                            TextAlign::Left,
                            crisp,
                        );
                        if is_def {
                            draw_check_icon(
                                r,
                                row_rect.x + row_rect.w - 15.0,
                                row_rect.y + row_rect.h * 0.5,
                                accent,
                            );
                        }
                        self.widgets.push(HitItem {
                            rect: row_rect,
                            action: WidgetAction::SelectAudioDevice(
                                self.audio_devices[i].id.clone(),
                            ),
                        });
                    }
                    ry += row_h + row_gap;
                }
            }
            r.pop_rect_clip();
        } else if self.notif_center_open && picker_avail > 28.0 {
            let bw = (cw - pad_x - pad_r).max(160.0);
            let bx = cx + pad_x;
            r.fill_rounded_rect(bx, picker_top, bw, 1.0, 0.5, Rgba::new(1.0, 1.0, 1.0, 0.16));
            let hdr_txt = if self.notif_history.is_empty() {
                tr.notif_center_title.to_uppercase()
            } else {
                format!(
                    "{} ({})",
                    tr.notif_center_title.to_uppercase(),
                    self.notif_history.len()
                )
            };
            r.draw_text(
                &hdr_txt,
                bx,
                picker_top + 6.0,
                bw - 64.0,
                16.0,
                family,
                10.0 * fscale,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.70),
                TextAlign::Left,
                crisp,
            );
            if !self.notif_history.is_empty() {
                let clr_rect = RectF {
                    x: bx + bw - 56.0,
                    y: picker_top + 5.0,
                    w: 56.0,
                    h: 18.0,
                };
                let clr_hov = clr_rect.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(
                    clr_rect.x,
                    clr_rect.y,
                    clr_rect.w,
                    clr_rect.h,
                    7.0,
                    clr_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    tr.notif_center_clear,
                    clr_rect.x,
                    clr_rect.y,
                    clr_rect.w,
                    clr_rect.h,
                    family,
                    8.8 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.86),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: clr_rect,
                    action: WidgetAction::ClearNotifHistory,
                });
            }

            let list_y = picker_top + 28.0;
            let list_h = (cy + ch - 10.0 - list_y).max(20.0);
            let row_h = 36.0;
            let row_gap = 4.0;
            let total_h = (self.notif_history.len().max(1) as f32) * (row_h + row_gap) - row_gap;
            self.notif_max_scroll = (total_h - list_h).max(0.0);
            self.notif_scroll_y = self.notif_scroll_y.clamp(0.0, self.notif_max_scroll);

            r.push_rect_clip(bx - 2.0, list_y, bw + 4.0, list_h);
            if self.notif_history.is_empty() {
                r.draw_text(
                    tr.notif_center_empty,
                    bx,
                    list_y + 4.0,
                    bw,
                    22.0,
                    family,
                    10.0 * fscale,
                    500,
                    Rgba::new(1.0, 1.0, 1.0, 0.54),
                    TextAlign::Center,
                    crisp,
                );
            } else {
                let now = Instant::now();
                let mut ry = list_y - self.notif_scroll_y;
                for i in 0..self.notif_history.len() {
                    if ry + row_h >= list_y && ry <= list_y + list_h {
                        let entry = &self.notif_history[i];
                        let n = &entry.banner;
                        let dismiss_rect = RectF {
                            x: bx + bw - 22.0,
                            y: ry + 7.0,
                            w: 20.0,
                            h: 22.0,
                        };
                        let row_rect = RectF {
                            x: bx,
                            y: ry,
                            w: (bw - 26.0).max(80.0),
                            h: row_h,
                        };
                        let row_hov = row_rect.contains(self.mouse_x, self.mouse_y);
                        let brand_col = Rgba::from_hex(n.accent_hex, 0.92);
                        r.draw_glass_pill_btn(
                            row_rect.x,
                            row_rect.y,
                            row_rect.w,
                            row_rect.h,
                            10.0,
                            row_hov,
                            false,
                            brand_col,
                        );
                        // Brand squircle badge
                        let bsz = 24.0;
                        let bix = row_rect.x + 6.0;
                        let biy = ry + (row_h - bsz) * 0.5;
                        r.fill_rounded_rect(bix, biy, bsz, bsz, 7.0, brand_col);
                        let badge_fg = if n.accent_hex == "#E2E8F0" {
                            Rgba::u8(15, 23, 42, 0.96)
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, 0.98)
                        };
                        r.draw_text(
                            n.badge_text,
                            bix,
                            biy,
                            bsz,
                            bsz,
                            family,
                            if n.badge_text.len() > 1 {
                                9.2 * fscale
                            } else {
                                11.5 * fscale
                            },
                            700,
                            badge_fg,
                            TextAlign::Center,
                            crisp,
                        );

                        let age_secs = now.saturating_duration_since(entry.received_at).as_secs();
                        let age_lbl = if age_secs < 60 {
                            match Lang::from_code(&self.config.language) {
                                Lang::Vi => "vừa xong".to_string(),
                                Lang::En => "now".to_string(),
                            }
                        } else if age_secs < 3600 {
                            format!("{}m", age_secs / 60)
                        } else {
                            format!("{}h", age_secs / 3600)
                        };
                        let tx = bix + bsz + 8.0;
                        let tw = (row_rect.x + row_rect.w - tx - 6.0).max(40.0);
                        let line1 = format!("{}  \u{00B7}  {}  \u{00B7}  {}", n.app_name, age_lbl, n.title);
                        r.draw_text(
                            &line1,
                            tx,
                            ry + 3.0,
                            tw,
                            15.0,
                            family,
                            9.6 * fscale,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, 0.95),
                            TextAlign::Left,
                            crisp,
                        );
                        let line2 = if !n.body.is_empty() {
                            n.body.as_str()
                        } else {
                            tr.notif_center_jump_hint
                        };
                        r.draw_text(
                            line2,
                            tx,
                            ry + 18.0,
                            tw,
                            14.0,
                            family,
                            8.8 * fscale,
                            400,
                            Rgba::new(1.0, 1.0, 1.0, 0.62),
                            TextAlign::Left,
                            crisp,
                        );
                        self.widgets.push(HitItem {
                            rect: row_rect,
                            action: WidgetAction::OpenNotifHistory(i),
                        });

                        let dhov = dismiss_rect.contains(self.mouse_x, self.mouse_y);
                        r.draw_glass_pill_btn(
                            dismiss_rect.x,
                            dismiss_rect.y,
                            dismiss_rect.w,
                            dismiss_rect.h,
                            6.0,
                            dhov,
                            false,
                            accent,
                        );
                        r.draw_text(
                            "\u{00D7}",
                            dismiss_rect.x,
                            dismiss_rect.y,
                            dismiss_rect.w,
                            dismiss_rect.h,
                            family,
                            10.0 * fscale,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, if dhov { 0.96 } else { 0.68 }),
                            TextAlign::Center,
                            crisp,
                        );
                        self.widgets.push(HitItem {
                            rect: dismiss_rect,
                            action: WidgetAction::DismissNotifHistory(i),
                        });
                    }
                    ry += row_h + row_gap;
                }
            }
            r.pop_rect_clip();
        } else if self.search_open && picker_avail > 56.0 {
            let bw = (cw - pad_x - pad_r).max(160.0);
            let bx = cx + pad_x;
            r.fill_rounded_rect(bx, picker_top, bw, 1.0, 0.5, Rgba::new(1.0, 1.0, 1.0, 0.16));

            let row1_y = picker_top + 6.0;
            let targets = [
                ("Auto", crate::search::SearchTarget::Auto, 34.0f32),
                ("Sp", crate::search::SearchTarget::Spotify, 24.0f32),
                ("YTM", crate::search::SearchTarget::YouTubeMusic, 32.0f32),
                ("YT", crate::search::SearchTarget::YouTube, 24.0f32),
            ];
            let pills_total_w: f32 = targets.iter().map(|t| t.2).sum::<f32>() + 3.0 * 3.0;
            let input_w = (bw - pills_total_w - 6.0).max(90.0);
            let input_rect = RectF {
                x: bx,
                y: row1_y,
                w: input_w,
                h: 24.0,
            };
            let focused = self.focused_field == Some(FieldId::MusicSearch);
            r.fill_rounded_rect(
                input_rect.x,
                input_rect.y,
                input_rect.w,
                input_rect.h,
                8.0,
                Rgba::new(0.0, 0.0, 0.0, if focused { 0.44 } else { 0.28 }),
            );
            r.draw_rounded_rect(
                input_rect.x,
                input_rect.y,
                input_rect.w,
                input_rect.h,
                8.0,
                if focused { 1.2 } else { 0.8 },
                if focused {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.18)
                },
            );
            let active_text = if focused {
                self.edit_buffer.as_str()
            } else {
                self.search_query.as_str()
            };
            let disp = if active_text.is_empty() && !focused {
                tr.search_placeholder
            } else {
                active_text
            };
            r.draw_text(
                disp,
                input_rect.x + 8.0,
                input_rect.y,
                (input_rect.w - 14.0).max(40.0),
                input_rect.h,
                family,
                10.0 * fscale,
                500,
                if active_text.is_empty() && !focused {
                    Rgba::new(1.0, 1.0, 1.0, 0.42)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.95)
                },
                TextAlign::Left,
                crisp,
            );
            if focused {
                draw_text_caret(
                    r,
                    input_rect.x + 8.0,
                    input_rect.y,
                    input_rect.h,
                    &self.edit_buffer,
                    family,
                    10.0 * fscale,
                    500,
                    input_rect.x + input_rect.w - 6.0,
                    accent,
                );
            }
            self.widgets.push(HitItem {
                rect: input_rect,
                action: WidgetAction::FocusField(FieldId::MusicSearch),
            });

            let mut px = input_rect.x + input_rect.w + 6.0;
            for (lbl, tgt, pw) in targets {
                let pr = RectF {
                    x: px,
                    y: row1_y + 1.0,
                    w: pw,
                    h: 22.0,
                };
                let act = self.search_target == tgt;
                let hov = pr.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(pr.x, pr.y, pr.w, pr.h, 7.0, hov, act, accent);
                r.draw_text(
                    lbl,
                    pr.x,
                    pr.y,
                    pr.w,
                    pr.h,
                    family,
                    8.8 * fscale,
                    if act { 700 } else { 500 },
                    if act {
                        Rgba::new(1.0, 1.0, 1.0, 0.98)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.72)
                    },
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: pr,
                    action: WidgetAction::SetSearchTarget(tgt),
                });
                px += pw + 3.0;
            }

            let row2_y = row1_y + 28.0;
            let has_query = !self.search_query.trim().is_empty();
            if !has_query {
                let pl_lbl = format!("{} ({})", tr.search_tab_playlist, self.playlist.items.len());
                let up_lbl = if self.bridge_queue.is_empty() {
                    tr.search_tab_up_next.to_string()
                } else {
                    format!("{} ({})", tr.search_tab_up_next, self.bridge_queue.len())
                };
                let rec_w = (r
                    .measure_text_width(tr.search_tab_recent, family, 9.2 * fscale, 600)
                    .ceil()
                    + 14.0)
                    .clamp(50.0, 92.0);
                let pl_w = (r
                    .measure_text_width(&pl_lbl, family, 9.2 * fscale, 600)
                    .ceil()
                    + 14.0)
                    .clamp(64.0, 118.0);
                let up_w = (r
                    .measure_text_width(&up_lbl, family, 9.2 * fscale, 600)
                    .ceil()
                    + 14.0)
                    .clamp(56.0, 118.0);
                let rec_rect = RectF {
                    x: bx,
                    y: row2_y,
                    w: rec_w,
                    h: 20.0,
                };
                let pl_rect = RectF {
                    x: rec_rect.x + rec_rect.w + 4.0,
                    y: row2_y,
                    w: pl_w,
                    h: 20.0,
                };
                let up_rect = RectF {
                    x: pl_rect.x + pl_rect.w + 4.0,
                    y: row2_y,
                    w: up_w,
                    h: 20.0,
                };
                for (rect, label, active, tab) in [
                    (rec_rect, tr.search_tab_recent, self.search_tab == SearchTab::Recent, SearchTab::Recent),
                    (pl_rect, pl_lbl.as_str(), self.search_tab == SearchTab::Playlist, SearchTab::Playlist),
                    (up_rect, up_lbl.as_str(), self.search_tab == SearchTab::UpNext, SearchTab::UpNext),
                ] {
                    let hov = rect.contains(self.mouse_x, self.mouse_y);
                    r.draw_glass_pill_btn(rect.x, rect.y, rect.w, rect.h, 8.0, hov, active, accent);
                    r.draw_text(
                        label,
                        rect.x,
                        rect.y,
                        rect.w,
                        rect.h,
                        family,
                        9.2 * fscale,
                        if active { 700 } else { 500 },
                        Rgba::new(1.0, 1.0, 1.0, if active { 0.96 } else { 0.72 }),
                        TextAlign::Center,
                        crisp,
                    );
                    self.widgets.push(HitItem {
                        rect,
                        action: WidgetAction::SelectSearchTab(tab),
                    });
                }

                if self.search_tab == SearchTab::Playlist && !self.playlist.items.is_empty() {
                    let mut rx = bx + bw;
                    for (lbl, act, action, w_px) in [
                        (tr.search_clear, false, WidgetAction::ClearPlaylist, 40.0f32),
                        (tr.search_loop, self.playlist.loop_all, WidgetAction::TogglePlaylistLoop, 38.0f32),
                        (tr.search_shuffle, self.playlist.shuffle, WidgetAction::TogglePlaylistShuffle, 46.0f32),
                    ] {
                        rx -= w_px;
                        let br = RectF {
                            x: rx,
                            y: row2_y,
                            w: w_px,
                            h: 20.0,
                        };
                        let hov = br.contains(self.mouse_x, self.mouse_y);
                        r.draw_glass_pill_btn(br.x, br.y, br.w, br.h, 7.0, hov, act, accent);
                        r.draw_text(
                            lbl,
                            br.x,
                            br.y,
                            br.w,
                            br.h,
                            family,
                            8.6 * fscale,
                            if act { 700 } else { 500 },
                            Rgba::new(1.0, 1.0, 1.0, if act { 0.96 } else { 0.74 }),
                            TextAlign::Center,
                            crisp,
                        );
                        self.widgets.push(HitItem { rect: br, action });
                        rx -= 4.0;
                    }
                }
            }

            let mut list_y = if has_query { row1_y + 30.0 } else { row2_y + 25.0 };
            let max_y = cy + ch - 6.0;
            if has_query {
                if self.search_loading {
                    r.draw_text(
                        tr.search_searching,
                        bx,
                        list_y,
                        bw,
                        20.0,
                        family,
                        9.8 * fscale,
                        600,
                        accent,
                        TextAlign::Left,
                        crisp,
                    );
                } else if self.search_results.is_empty() {
                    r.draw_text(
                        tr.search_no_results,
                        bx,
                        list_y,
                        bw,
                        20.0,
                        family,
                        9.8 * fscale,
                        500,
                        Rgba::new(1.0, 1.0, 1.0, 0.56),
                        TextAlign::Left,
                        crisp,
                    );
                } else {
                    for i in 0..self.search_results.len().min(5) {
                        if list_y + 22.0 > max_y {
                            break;
                        }
                        let add_rect = RectF {
                            x: bx + bw - 24.0,
                            y: list_y,
                            w: 24.0,
                            h: 22.0,
                        };
                        let row_rect = RectF {
                            x: bx,
                            y: list_y,
                            w: (bw - 28.0).max(80.0),
                            h: 22.0,
                        };
                        let hov = row_rect.contains(self.mouse_x, self.mouse_y);
                        r.draw_glass_pill_btn(
                            row_rect.x,
                            row_rect.y,
                            row_rect.w,
                            row_rect.h,
                            7.0,
                            hov,
                            false,
                            accent,
                        );
                        let t = &self.search_results[i];
                        let lbl = if t.artist.is_empty() {
                            t.title.clone()
                        } else {
                            format!("{} — {}", t.title, t.artist)
                        };
                        r.draw_text(
                            &lbl,
                            row_rect.x + 8.0,
                            row_rect.y,
                            (row_rect.w - 14.0).max(40.0),
                            row_rect.h,
                            family,
                            9.6 * fscale,
                            500,
                            Rgba::new(1.0, 1.0, 1.0, 0.90),
                            TextAlign::Left,
                            crisp,
                        );
                        self.widgets.push(HitItem {
                            rect: row_rect,
                            action: WidgetAction::PlaySearchResult(i),
                        });
                        let add_hov = add_rect.contains(self.mouse_x, self.mouse_y);
                        let in_pl = self
                            .playlist
                            .items
                            .iter()
                            .any(|p| p.dedup_key() == t.dedup_key());
                        r.draw_glass_pill_btn(
                            add_rect.x,
                            add_rect.y,
                            add_rect.w,
                            add_rect.h,
                            7.0,
                            add_hov,
                            in_pl,
                            accent,
                        );
                        r.draw_text(
                            if in_pl { "\u{2713}" } else { "+" },
                            add_rect.x,
                            add_rect.y,
                            add_rect.w,
                            add_rect.h,
                            family,
                            10.5 * fscale,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, 0.94),
                            TextAlign::Center,
                            crisp,
                        );
                        self.widgets.push(HitItem {
                            rect: add_rect,
                            action: WidgetAction::QueueSearchResult(i),
                        });
                        list_y += 26.0;
                    }
                }
            } else if self.search_tab == SearchTab::Recent {
                let cur_key = format!(
                    "{}|{}",
                    self.media.title.trim().to_ascii_lowercase(),
                    self.media.artist.trim().to_ascii_lowercase()
                );
                let recents: Vec<crate::search::SearchTrack> = self
                    .recent_tracks
                    .iter()
                    .filter(|t| t.dedup_key() != cur_key)
                    .take(5)
                    .cloned()
                    .collect();
                if recents.is_empty() {
                    r.draw_text(
                        tr.search_empty_recent,
                        bx,
                        list_y,
                        bw,
                        20.0,
                        family,
                        9.6 * fscale,
                        500,
                        Rgba::new(1.0, 1.0, 1.0, 0.52),
                        TextAlign::Left,
                        crisp,
                    );
                } else {
                    for (i, t) in recents.iter().enumerate() {
                        if list_y + 22.0 > max_y {
                            break;
                        }
                        let row_rect = RectF {
                            x: bx,
                            y: list_y,
                            w: bw,
                            h: 22.0,
                        };
                        let hov = row_rect.contains(self.mouse_x, self.mouse_y);
                        r.draw_glass_pill_btn(
                            row_rect.x,
                            row_rect.y,
                            row_rect.w,
                            row_rect.h,
                            7.0,
                            hov,
                            false,
                            accent,
                        );
                        let lbl = if t.artist.is_empty() {
                            t.title.clone()
                        } else {
                            format!("{} — {}", t.title, t.artist)
                        };
                        r.draw_text(
                            &lbl,
                            row_rect.x + 8.0,
                            row_rect.y,
                            (row_rect.w - 16.0).max(40.0),
                            row_rect.h,
                            family,
                            9.6 * fscale,
                            500,
                            Rgba::new(1.0, 1.0, 1.0, 0.88),
                            TextAlign::Left,
                            crisp,
                        );
                        self.widgets.push(HitItem {
                            rect: row_rect,
                            action: WidgetAction::PlayRecentTrack(i),
                        });
                        list_y += 26.0;
                    }
                }
            } else if self.search_tab == SearchTab::UpNext {
                let list_h = (max_y - list_y).max(20.0);
                let row_h = 24.0;
                let row_gap = 2.0;
                let total_h =
                    (self.bridge_queue.len().max(1) as f32) * (row_h + row_gap) - row_gap;
                self.queue_max_scroll = (total_h - list_h).max(0.0);
                self.queue_scroll_y = self.queue_scroll_y.clamp(0.0, self.queue_max_scroll);

                r.push_rect_clip(bx - 2.0, list_y, bw + 4.0, list_h);
                if self.bridge_queue.is_empty() {
                    r.draw_text(
                        tr.search_empty_up_next,
                        bx,
                        list_y + 2.0,
                        bw,
                        20.0,
                        family,
                        9.4 * fscale,
                        500,
                        Rgba::new(1.0, 1.0, 1.0, 0.52),
                        TextAlign::Left,
                        crisp,
                    );
                } else {
                    let mut ry = list_y - self.queue_scroll_y;
                    for i in 0..self.bridge_queue.len() {
                        if ry + row_h >= list_y && ry <= list_y + list_h {
                            let item = &self.bridge_queue[i];
                            let row_rect = RectF {
                                x: bx,
                                y: ry,
                                w: bw,
                                h: row_h,
                            };
                            let hov = row_rect.contains(self.mouse_x, self.mouse_y);
                            r.draw_glass_pill_btn(
                                row_rect.x,
                                row_rect.y,
                                row_rect.w,
                                row_rect.h,
                                7.0,
                                hov,
                                item.active,
                                accent,
                            );
                            let idx_txt = if item.active {
                                "\u{25B6}".to_string()
                            } else {
                                format!("{}", item.index + 1)
                            };
                            r.draw_text(
                                &idx_txt,
                                row_rect.x + 6.0,
                                row_rect.y,
                                18.0,
                                row_rect.h,
                                family,
                                8.8 * fscale,
                                700,
                                if item.active {
                                    accent_label(accent)
                                } else {
                                    Rgba::new(1.0, 1.0, 1.0, 0.50)
                                },
                                TextAlign::Center,
                                crisp,
                            );
                            let dur_w = if item.duration.is_empty() { 0.0 } else { 38.0 };
                            let lbl = if item.artist.is_empty() {
                                item.title.clone()
                            } else {
                                format!("{} — {}", item.title, item.artist)
                            };
                            r.draw_text(
                                &lbl,
                                row_rect.x + 26.0,
                                row_rect.y,
                                (row_rect.w - 32.0 - dur_w).max(40.0),
                                row_rect.h,
                                family,
                                9.5 * fscale,
                                if item.active { 700 } else { 500 },
                                Rgba::new(1.0, 1.0, 1.0, if item.active { 0.98 } else { 0.88 }),
                                TextAlign::Left,
                                crisp,
                            );
                            if !item.duration.is_empty() {
                                r.draw_text(
                                    &item.duration,
                                    row_rect.x + row_rect.w - dur_w - 6.0,
                                    row_rect.y,
                                    dur_w,
                                    row_rect.h,
                                    family,
                                    8.8 * fscale,
                                    500,
                                    Rgba::new(1.0, 1.0, 1.0, 0.56),
                                    TextAlign::Right,
                                    crisp,
                                );
                            }
                            self.widgets.push(HitItem {
                                rect: row_rect,
                                action: WidgetAction::PlayBridgeQueueItem(i),
                            });
                        }
                        ry += row_h + row_gap;
                    }
                }
                r.pop_rect_clip();
            } else if self.playlist.items.is_empty() {
                r.draw_text(
                    tr.search_empty_playlist,
                    bx,
                    list_y,
                    bw,
                    20.0,
                    family,
                    9.6 * fscale,
                    500,
                    Rgba::new(1.0, 1.0, 1.0, 0.52),
                    TextAlign::Left,
                    crisp,
                );
            } else {
                let row_h = 22.0;
                let row_gap = 4.0;
                let list_h = (max_y - list_y).max(24.0);
                let total_h = (self.playlist.items.len() as f32) * (row_h + row_gap) - row_gap;
                self.queue_max_scroll = (total_h - list_h).max(0.0);
                self.queue_scroll_y = self.queue_scroll_y.clamp(0.0, self.queue_max_scroll);
                r.push_rect_clip(bx, list_y, bw, list_h);
                let mut ry = list_y - self.queue_scroll_y;
                for i in 0..self.playlist.items.len() {
                    if ry + row_h >= list_y && ry <= list_y + list_h {
                        let is_cur = self.playlist.active && self.playlist.current_idx == Some(i);
                        let rm_rect = RectF {
                            x: bx + bw - 20.0,
                            y: ry,
                            w: 20.0,
                            h: row_h,
                        };
                        let dn_rect = RectF {
                            x: rm_rect.x - 20.0,
                            y: ry,
                            w: 18.0,
                            h: row_h,
                        };
                        let up_rect = RectF {
                            x: dn_rect.x - 20.0,
                            y: ry,
                            w: 18.0,
                            h: row_h,
                        };
                        let row_rect = RectF {
                            x: bx,
                            y: ry,
                            w: (up_rect.x - bx - 4.0).max(80.0),
                            h: row_h,
                        };
                        let hov = row_rect.contains(self.mouse_x, self.mouse_y);
                        r.draw_glass_pill_btn(
                            row_rect.x,
                            row_rect.y,
                            row_rect.w,
                            row_rect.h,
                            7.0,
                            hov,
                            is_cur,
                            accent,
                        );
                        let t = &self.playlist.items[i];
                        let lbl = if t.artist.is_empty() {
                            t.title.clone()
                        } else {
                            format!("{} — {}", t.title, t.artist)
                        };
                        r.draw_text(
                            &lbl,
                            row_rect.x + 8.0,
                            row_rect.y,
                            (row_rect.w - 12.0).max(40.0),
                            row_rect.h,
                            family,
                            9.6 * fscale,
                            if is_cur { 700 } else { 500 },
                            Rgba::new(1.0, 1.0, 1.0, if is_cur { 0.98 } else { 0.88 }),
                            TextAlign::Left,
                            crisp,
                        );
                        self.widgets.push(HitItem {
                            rect: row_rect,
                            action: WidgetAction::PlayPlaylistTrack(i),
                        });
                        for (br, sym, act) in [
                            (up_rect, "\u{2191}", WidgetAction::MovePlaylistTrack(i, -1)),
                            (dn_rect, "\u{2193}", WidgetAction::MovePlaylistTrack(i, 1)),
                            (rm_rect, "\u{00D7}", WidgetAction::RemovePlaylistTrack(i)),
                        ] {
                            let bh = br.contains(self.mouse_x, self.mouse_y);
                            r.draw_glass_pill_btn(br.x, br.y, br.w, br.h, 6.0, bh, false, accent);
                            r.draw_text(
                                sym,
                                br.x,
                                br.y,
                                br.w,
                                br.h,
                                family,
                                9.5 * fscale,
                                600,
                                Rgba::new(1.0, 1.0, 1.0, 0.82),
                                TextAlign::Center,
                                crisp,
                            );
                            self.widgets.push(HitItem { rect: br, action: act });
                        }
                    }
                    ry += row_h + row_gap;
                }
                r.pop_rect_clip();
            }
        }
        draw_page_dots(r, &mut self.widgets, ExpandedPanel::Media);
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

        if self.zodiac_page_open {
            self.render_zodiac_page(r, cx, cy, cw, ch, lang, family, fscale, base_w, crisp);
            return;
        }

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

        // Compact 1-click language switcher (EN | VI) in Studio header
        let lang_box_w = 78.0;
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
        let lang_items = [("EN", "en", Lang::En), ("VI", "vi", Lang::Vi)];
        let seg_w = (lang_box_w - 4.0) / 2.0;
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
                        Rgba::new(1.0, 1.0, 1.0, 0.24)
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
                if active {
                    accent_label(accent)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.78)
                },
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

        // Row 3: Multilingual Settings Search Bar (click or Ctrl+F)
        let search_y = nav_y + nav_h + 8.0;
        let search_h = 28.0;
        let search_rect = RectF {
            x: inner_x,
            y: search_y,
            w: inner_w,
            h: search_h,
        };
        let search_focused = self.focused_field == Some(FieldId::SettingsSearch);
        let search_hov = search_rect.contains(self.mouse_x, self.mouse_y);
        r.fill_rounded_rect(
            search_rect.x,
            search_rect.y,
            search_rect.w,
            search_rect.h,
            12.0,
            Rgba::new(
                1.0,
                1.0,
                1.0,
                if search_focused {
                    0.16
                } else if search_hov {
                    0.12
                } else {
                    0.08
                },
            ),
        );
        if search_focused {
            r.draw_rounded_rect(
                search_rect.x,
                search_rect.y,
                search_rect.w,
                search_rect.h,
                12.0,
                1.2,
                accent.with_alpha(0.85),
            );
        }
        draw_search_icon(
            r,
            search_rect.x + 15.0,
            search_rect.y + search_h * 0.5,
            Rgba::new(1.0, 1.0, 1.0, if search_focused { 0.92 } else { 0.58 }),
        );
        let live_query = if search_focused {
            self.edit_buffer.as_str()
        } else {
            self.settings_search_query.as_str()
        };
        let has_query = !live_query.is_empty();
        let display_q = if search_focused {
            if has_query {
                format!("{live_query}|")
            } else {
                "|".to_string()
            }
        } else if has_query {
            live_query.to_string()
        } else {
            tr.settings_search_placeholder.to_string()
        };
        r.draw_text(
            &display_q,
            search_rect.x + 28.0,
            search_rect.y,
            (search_rect.w - if has_query { 56.0 } else { 36.0 }).max(40.0),
            search_h,
            family,
            11.0 * fscale,
            if has_query || search_focused { 500 } else { base_w },
            if !has_query && !search_focused {
                Rgba::new(1.0, 1.0, 1.0, 0.48)
            } else {
                Rgba::new(1.0, 1.0, 1.0, 0.94)
            },
            TextAlign::Left,
            crisp,
        );
        self.widgets.push(HitItem {
            rect: search_rect,
            action: WidgetAction::FocusField(FieldId::SettingsSearch),
        });
        if has_query {
            let clear_r = RectF {
                x: search_rect.x + search_rect.w - 24.0,
                y: search_rect.y + 4.0,
                w: 20.0,
                h: 20.0,
            };
            let chov = clear_r.contains(self.mouse_x, self.mouse_y);
            r.fill_circle(
                clear_r.x + 10.0,
                clear_r.y + 10.0,
                9.0,
                Rgba::new(1.0, 1.0, 1.0, if chov { 0.24 } else { 0.12 }),
            );
            draw_close_icon(
                r,
                clear_r.x + 10.0,
                clear_r.y + 10.0,
                Rgba::new(1.0, 1.0, 1.0, 0.90),
            );
            self.widgets.push(HitItem {
                rect: clear_r,
                action: WidgetAction::ClearSettingsSearch,
            });
        }

        // Scrollable content viewport
        let view_y = search_y + search_h + 8.0;
        let view_h = (cy + ch - view_y - 12.0).max(60.0);
        r.push_rect_clip(inner_x, view_y, inner_w, view_h);

        let mut y = view_y - self.scroll_y;
        let start_y = y;
        let row_w = inner_w;

        let search_trimmed = self.settings_search_query.trim().to_string();
        if !search_trimmed.is_empty() {
            let hits = search_settings_catalog(&search_trimmed, lang);
            if hits.is_empty() {
                r.draw_text(
                    tr.settings_search_no_results,
                    inner_x,
                    y + 24.0,
                    row_w,
                    24.0,
                    family,
                    12.0 * fscale,
                    base_w,
                    Rgba::new(1.0, 1.0, 1.0, 0.56),
                    TextAlign::Center,
                    crisp,
                );
                y += 56.0;
            } else {
                for hit in hits {
                    let rh = 46.0;
                    let card = RectF {
                        x: inner_x,
                        y,
                        w: row_w,
                        h: rh,
                    };
                    let hov = card.contains(self.mouse_x, self.mouse_y)
                        && card.y + card.h > view_y
                        && card.y < view_y + view_h;
                    r.fill_rounded_rect(
                        card.x,
                        card.y,
                        card.w,
                        card.h,
                        13.0,
                        Rgba::new(1.0, 1.0, 1.0, if hov { 0.16 } else { 0.08 }),
                    );
                    let badge_lbl = match hit.tab {
                        StudioTab::Engine => tr.tab_engine,
                        StudioTab::Glass => tr.tab_glass,
                        StudioTab::Island => tr.tab_island,
                    };
                    let badge_w = 82.0;
                    let badge_r = RectF {
                        x: card.x + card.w - badge_w - 10.0,
                        y: card.y + 12.0,
                        w: badge_w,
                        h: 22.0,
                    };
                    r.fill_rounded_rect(
                        badge_r.x,
                        badge_r.y,
                        badge_r.w,
                        badge_r.h,
                        10.0,
                        accent.with_alpha(0.22),
                    );
                    r.draw_text(
                        badge_lbl,
                        badge_r.x + 2.0,
                        badge_r.y,
                        badge_r.w - 4.0,
                        badge_r.h,
                        family,
                        9.8 * fscale,
                        700,
                        accent,
                        TextAlign::Center,
                        crisp,
                    );
                    let text_w = (card.w - badge_w - 28.0).max(80.0);
                    r.draw_text(
                        hit.title,
                        card.x + 12.0,
                        card.y + 6.0,
                        text_w,
                        17.0,
                        family,
                        12.0 * fscale,
                        600,
                        Rgba::new(1.0, 1.0, 1.0, 0.96),
                        TextAlign::Left,
                        crisp,
                    );
                    r.draw_text(
                        hit.subtitle,
                        card.x + 12.0,
                        card.y + 23.0,
                        text_w,
                        16.0,
                        family,
                        10.5 * fscale,
                        base_w,
                        Rgba::new(1.0, 1.0, 1.0, 0.62),
                        TextAlign::Left,
                        crisp,
                    );
                    if card.y + card.h > view_y && card.y < view_y + view_h {
                        self.widgets.push(HitItem {
                            rect: card,
                            action: WidgetAction::JumpToSetting(hit.tab, hit.scroll_y, hit.title),
                        });
                    }
                    y += rh + 6.0;
                }
            }
        } else {
        match self.studio_tab {
            StudioTab::Engine => {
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
                // Island Shape: Floating Pill vs. Top-Edge Flush Notch (top of Glass tab for instant discovery)
                let shape = self.config.island_shape.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.island_shape_title,
                    tr.island_shape_sub,
                    &[
                        (
                            tr.shape_pill,
                            shape != "notch",
                            WidgetAction::SetIslandShape("pill"),
                        ),
                        (
                            tr.shape_notch,
                            shape == "notch",
                            WidgetAction::SetIslandShape("notch"),
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // 4 glass material cards
                y = draw_section_label(r, tr.material_section, inner_x, y, row_w, family, fscale, base_w, crisp);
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
                            Rgba::new(1.0, 1.0, 1.0, 0.24)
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
                            Rgba::new(1.0, 1.0, 1.0, 0.52)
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
                        if active { 700 } else { 600 },
                        if active {
                            accent_label(accent)
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, 0.90)
                        },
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

                // Zodiac Glass: one entry row that opens the 12-sign picker page.
                y = draw_section_label(r, tr.glass_color_section, inner_x, y, row_w, family, fscale, base_w, crisp);
                y = self.draw_zodiac_entry_row(
                    r, inner_x, y, row_w, view_y, view_h, lang, family, fscale, base_w, crisp,
                );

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

                let marq_on = self.config.title_marquee;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.title_marquee_title,
                    tr.title_marquee_sub,
                    marq_on,
                    WidgetAction::ToggleTitleMarquee,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let badge_on = self.config.show_app_badge;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.show_app_badge_title,
                    tr.show_app_badge_sub,
                    badge_on,
                    WidgetAction::ToggleShowAppBadge,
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

                // Audio Visualizer: Live WASAPI 5-Band Bars | Beat Pulse Orb | Classic
                let viz = self.config.visualizer_style.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.viz_style_title,
                    tr.viz_style_sub,
                    &[
                        (
                            tr.viz_bars,
                            viz != "pulse" && viz != "classic",
                            WidgetAction::SetVisualizerStyle("bars"),
                        ),
                        (
                            tr.viz_pulse,
                            viz == "pulse",
                            WidgetAction::SetVisualizerStyle("pulse"),
                        ),
                        (
                            tr.viz_classic,
                            viz == "classic",
                            WidgetAction::SetVisualizerStyle("classic"),
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Progress Bar Style: Animated Wavy vs. Sleek Slim
                let prog = self.config.progress_style.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.progress_style_title,
                    tr.progress_style_sub,
                    &[
                        (
                            tr.prog_wavy,
                            prog != "slim",
                            WidgetAction::SetProgressStyle("wavy"),
                        ),
                        (
                            tr.prog_slim,
                            prog == "slim",
                            WidgetAction::SetProgressStyle("slim"),
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );
            }

            StudioTab::Island => {
                y = self.draw_pages_card(
                    r, inner_x, y, row_w, view_y, view_h, accent, family, fscale, base_w, crisp,
                );
                // Spotify Login (OAuth PKCE) — pinned near the top of Island Behavior
                {
                    let card_h = 122.0;
                    if y + card_h > view_y && y < view_y + view_h {
                        r.fill_rounded_rect(
                            inner_x,
                            y,
                            row_w,
                            card_h,
                            14.0,
                            Rgba::new(1.0, 1.0, 1.0, 0.08),
                        );
                        r.draw_rounded_rect(
                            inner_x,
                            y,
                            row_w,
                            card_h,
                            14.0,
                            1.0,
                            Rgba::new(1.0, 1.0, 1.0, 0.14),
                        );
                        r.draw_text(
                            tr.spotify_auth_title,
                            inner_x + 12.0,
                            y + 7.0,
                            row_w - 110.0,
                            17.0,
                            family,
                            12.5 * fscale,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, 0.96),
                            TextAlign::Left,
                            crisp,
                        );
                        if self.spotify_connected {
                            let status_txt = format!("\u{25CF} {}", tr.spotify_connected);
                            r.draw_text(
                                &status_txt,
                                inner_x + row_w - 102.0,
                                y + 7.0,
                                90.0,
                                17.0,
                                family,
                                11.0 * fscale,
                                700,
                                accent,
                                TextAlign::Right,
                                crisp,
                            );
                        }
                        r.draw_text(
                            tr.spotify_step1,
                            inner_x + 12.0,
                            y + 26.0,
                            row_w - 24.0,
                            16.0,
                            family,
                            11.0 * fscale,
                            base_w,
                            Rgba::new(1.0, 1.0, 1.0, 0.72),
                            TextAlign::Left,
                            crisp,
                        );

                        // Redirect URI box + 1-click Copy URI button
                        let copy_w = 82.0;
                        let uri_w = (row_w - copy_w - 30.0).max(120.0);
                        let uri_y = y + 45.0;
                        r.fill_rounded_rect(
                            inner_x + 12.0,
                            uri_y,
                            uri_w,
                            22.0,
                            7.0,
                            Rgba::new(0.0, 0.0, 0.0, 0.24),
                        );
                        r.draw_text(
                            crate::spotify_auth::REDIRECT_URI,
                            inner_x + 19.0,
                            uri_y,
                            uri_w - 14.0,
                            22.0,
                            family,
                            11.0 * fscale,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, 0.86),
                            TextAlign::Left,
                            crisp,
                        );
                        let copy_rect = RectF {
                            x: inner_x + row_w - copy_w - 10.0,
                            y: uri_y,
                            w: copy_w,
                            h: 22.0,
                        };
                        let copied_active = self
                            .spotify_uri_copied_until
                            .is_some_and(|t| Instant::now() < t);
                        let copy_hov = copy_rect.contains(self.mouse_x, self.mouse_y);
                        r.draw_glass_pill_btn(
                            copy_rect.x,
                            copy_rect.y,
                            copy_rect.w,
                            copy_rect.h,
                            11.0,
                            copy_hov,
                            copied_active,
                            accent,
                        );
                        r.draw_text(
                            if copied_active {
                                tr.spotify_copied
                            } else {
                                tr.spotify_copy_uri
                            },
                            copy_rect.x,
                            copy_rect.y,
                            copy_rect.w,
                            copy_rect.h,
                            family,
                            11.0 * fscale,
                            600,
                            if copied_active {
                                accent_label(accent)
                            } else {
                                Rgba::new(1.0, 1.0, 1.0, 0.92)
                            },
                            TextAlign::Center,
                            crisp,
                        );
                        self.widgets.push(HitItem {
                            rect: copy_rect,
                            action: WidgetAction::CopySpotifyUri,
                        });

                        // Step 2 + Client ID input + Connect/Disconnect
                        r.draw_text(
                            tr.spotify_step2,
                            inner_x + 12.0,
                            y + 71.0,
                            row_w - 24.0,
                            16.0,
                            family,
                            11.0 * fscale,
                            base_w,
                            Rgba::new(1.0, 1.0, 1.0, 0.72),
                            TextAlign::Left,
                            crisp,
                        );
                        let btn_w = 96.0;
                        let input_y = y + 90.0;
                        let btn_rect = RectF {
                            x: inner_x + row_w - btn_w - 10.0,
                            y: input_y,
                            w: btn_w,
                            h: 24.0,
                        };
                        let id_rect = RectF {
                            x: inner_x + 12.0,
                            y: input_y,
                            w: (row_w - btn_w - 30.0).max(120.0),
                            h: 24.0,
                        };
                        self.draw_field_box(
                            r,
                            id_rect,
                            FieldId::SpotifyClientId,
                            "",
                            view_y,
                            view_h,
                            accent,
                            family,
                            fscale,
                            crisp,
                        );
                        let btn_hov = btn_rect.contains(self.mouse_x, self.mouse_y);
                        r.draw_glass_pill_btn(
                            btn_rect.x,
                            btn_rect.y,
                            btn_rect.w,
                            btn_rect.h,
                            11.5,
                            btn_hov,
                            self.spotify_connected,
                            accent,
                        );
                        r.draw_text(
                            if self.spotify_connected {
                                tr.spotify_disconnect
                            } else {
                                tr.spotify_connect
                            },
                            btn_rect.x,
                            btn_rect.y,
                            btn_rect.w,
                            btn_rect.h,
                            family,
                            11.0 * fscale,
                            600,
                            if self.spotify_connected {
                                accent_label(accent)
                            } else {
                                Rgba::new(1.0, 1.0, 1.0, 0.94)
                            },
                            TextAlign::Center,
                            crisp,
                        );
                        self.widgets.push(HitItem {
                            rect: btn_rect,
                            action: if self.spotify_connected {
                                WidgetAction::SpotifyDisconnect
                            } else {
                                WidgetAction::SpotifyConnect
                            },
                        });
                    }
                    y += card_h + 8.0;
                }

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

                if hover_open {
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
                }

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

                // Live Synced Lyrics + optional Icon row
                let lyrics_on = self.config.show_lyrics;
                let lyrics_icon = self.config.lyrics_show_icon;
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.lyrics_title,
                    tr.lyrics_sub,
                    &[
                        (tr.lyrics_icon, lyrics_icon, WidgetAction::ToggleLyricsIcon),
                        (
                            if lyrics_on { tr.clock_shown } else { tr.clock_hidden },
                            lyrics_on,
                            WidgetAction::ToggleLyrics,
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Web Browsing Mode: auto-ignore short social/feed videos (TikTok, Facebook, Threads, Shorts)
                let web_browse = self.config.web_browsing_mode;
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.web_browse_title,
                    tr.web_browse_sub,
                    &[(
                        if web_browse {
                            tr.web_browse_on
                        } else {
                            tr.web_browse_off
                        },
                        web_browse,
                        WidgetAction::ToggleWebBrowsingMode,
                    )],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                if lyrics_on {
                    let idle_lines = self.config.lyrics_idle_lines.clamp(1, 3);
                    let dyn_w = self.config.lyrics_dynamic_width;
                    y = self.draw_pills_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_style_title,
                        tr.lyrics_style_sub,
                        &[
                            ("1", idle_lines == 1, WidgetAction::SetLyricsIdleLines(1)),
                            ("2", idle_lines == 2, WidgetAction::SetLyricsIdleLines(2)),
                            ("3", idle_lines == 3, WidgetAction::SetLyricsIdleLines(3)),
                            (
                                if dyn_w {
                                    tr.lyrics_width_dyn
                                } else {
                                    tr.lyrics_width_fixed
                                },
                                dyn_w,
                                WidgetAction::ToggleLyricsDynamicWidth,
                            ),
                        ],
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );

                    // 1-line transition style selector (ONLY shown & applied for 1-line mode; 2-3 lines use default!)
                    if idle_lines == 1 {
                        let lt = self.config.lyrics_transition.clone();
                        y = self.draw_pills_row(
                            r,
                            inner_x,
                            y,
                            row_w,
                            view_y,
                            view_h,
                            tr.lyrics_trans_title,
                            tr.lyrics_trans_sub,
                            &[
                                (
                                    tr.trans_fade,
                                    lt == "fade" || lt == "wipe",
                                    WidgetAction::SetLyricsTransition("fade"),
                                ),
                                (
                                    tr.trans_slide,
                                    lt == "slide",
                                    WidgetAction::SetLyricsTransition("slide"),
                                ),
                                (
                                    tr.trans_karaoke,
                                    lt == "karaoke",
                                    WidgetAction::SetLyricsTransition("karaoke"),
                                ),
                                (
                                    tr.trans_none,
                                    lt == "none",
                                    WidgetAction::SetLyricsTransition("none"),
                                ),
                            ],
                            accent,
                            family,
                            fscale,
                            base_w,
                            crisp,
                        );
                    }

                    // Lyric text alignment selector (Left | Center | Right)
                    let la = self.config.lyrics_align.clone();
                    y = self.draw_pills_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_align_title,
                        tr.lyrics_align_sub,
                        &[
                            (
                                tr.lyrics_align_left,
                                la == "left",
                                WidgetAction::SetLyricsAlign("left"),
                            ),
                            (
                                tr.lyrics_align_center,
                                la != "left" && la != "right",
                                WidgetAction::SetLyricsAlign("center"),
                            ),
                            (
                                tr.lyrics_align_right,
                                la == "right",
                                WidgetAction::SetLyricsAlign("right"),
                            ),
                        ],
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );

                    let exp_fs_pct =
                        (self.config.lyrics_expanded_font_scale.clamp(0.80, 1.80) * 100.0).round();
                    let exp_fs_sub = i18n::lyrics_exp_font_sub(lang, exp_fs_pct);
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_exp_font_title,
                        &exp_fs_sub,
                        SliderId::LyricsExpandedFontScale,
                        exp_fs_pct,
                        80.0,
                        180.0,
                        FieldId::LyricsExpandedFontScale,
                        "%",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );

                    // Lyric transition speed slider + exact numeric input
                    let lspd = self.config.lyrics_transition_speed.clamp(0.3, 2.5);
                    let lspd_sub = i18n::lyrics_speed_sub(lang, lspd);
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_speed_title,
                        &lspd_sub,
                        SliderId::LyricsTransSpeed,
                        lspd,
                        0.3,
                        2.5,
                        FieldId::LyricsTransSpeed,
                        "x",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                    // Lyric sync offset fine-tuner (slider -5.0s .. +5.0s, direct input -60s .. +60s)
                    let loff = self.config.lyrics_offset_secs.clamp(-60.0, 60.0);
                    let loff_sub = i18n::lyrics_offset_sub(lang, loff);
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_offset_title,
                        &loff_sub,
                        SliderId::LyricsOffset,
                        loff,
                        -5.0,
                        5.0,
                        FieldId::LyricsOffset,
                        "s",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );

                    // Auto Wired vs. Bluetooth Lyrics Offset
                    let auto_bt = self.config.auto_bt_lyrics_offset;
                    y = self.draw_toggle_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_bt_auto_title,
                        tr.lyrics_bt_auto_sub,
                        auto_bt,
                        WidgetAction::ToggleAutoBtLyricsOffset,
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                    if auto_bt {
                        let btoff = self.config.lyrics_bt_offset_secs.clamp(-60.0, 60.0);
                        let btoff_sub = i18n::lyrics_offset_sub(lang, btoff);
                        y = self.draw_slider_num_row(
                            r,
                            inner_x,
                            y,
                            row_w,
                            view_y,
                            view_h,
                            tr.lyrics_bt_offset_title,
                            &btoff_sub,
                            SliderId::LyricsBtOffset,
                            btoff,
                            -5.0,
                            5.0,
                            FieldId::LyricsBtOffset,
                            "s",
                            accent,
                            family,
                            fscale,
                            base_w,
                            crisp,
                        );
                    }
                }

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
                if sys_on {
                    let c_pct = self.config.telemetry_cpu_pct;
                    let c_t = self.config.telemetry_cpu_temp;
                    let r_pct = self.config.telemetry_ram_pct;
                    let g_pct = self.config.telemetry_gpu_pct;
                    let g_t = self.config.telemetry_gpu_temp;
                    y = self.draw_pills_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.telem_metrics_title,
                        tr.telem_metrics_sub,
                        &[
                            ("CPU %", c_pct, WidgetAction::ToggleTelemetryMetric(TelemetryMetric::CpuPct)),
                            ("CPU \u{00B0}C", c_t, WidgetAction::ToggleTelemetryMetric(TelemetryMetric::CpuTemp)),
                            ("RAM %", r_pct, WidgetAction::ToggleTelemetryMetric(TelemetryMetric::RamPct)),
                            ("GPU %", g_pct, WidgetAction::ToggleTelemetryMetric(TelemetryMetric::GpuPct)),
                            ("GPU \u{00B0}C", g_t, WidgetAction::ToggleTelemetryMetric(TelemetryMetric::GpuTemp)),
                        ],
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                    let pref_on = self.config.telemetry_show_prefix;
                    let hot_on = self.config.telemetry_temp_hot_only;
                    y = self.draw_pills_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.telem_options_title,
                        tr.telem_options_sub,
                        &[
                            (tr.telem_prefix_pill, pref_on, WidgetAction::ToggleTelemetryPrefix),
                            (tr.telem_hot_only_pill, hot_on, WidgetAction::ToggleTelemetryTempHotOnly),
                        ],
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                }

                let bat_on = self.config.show_battery;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.battery_title,
                    tr.battery_sub,
                    bat_on,
                    WidgetAction::ToggleBattery,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let priv_on = self.config.show_privacy_dots;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.privacy_dots_title,
                    tr.privacy_dots_sub,
                    priv_on,
                    WidgetAction::TogglePrivacyDots,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let notif_on = self.config.show_notifications;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.notif_title,
                    tr.notif_sub,
                    notif_on,
                    WidgetAction::ToggleNotifications,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                if notif_on {
                    let secs = ((self.config.notif_duration_ms + 500) / 1000).clamp(2, 15);
                    let nd_sub = i18n::notif_duration_sub(lang, secs);
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.notif_duration_title,
                        &nd_sub,
                        SliderId::NotifDuration,
                        secs as f32,
                        2.0,
                        15.0,
                        FieldId::NotifDuration,
                        "s",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                }

                let fs_hide = self.config.fullscreen_auto_hide;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.fullscreen_hide_title,
                    tr.fullscreen_hide_sub,
                    fs_hide,
                    WidgetAction::ToggleFullscreenHide,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let ctrl_pass = self.config.ctrl_click_through;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.ctrl_pass_title,
                    tr.ctrl_pass_sub,
                    ctrl_pass,
                    WidgetAction::ToggleCtrlClickThrough,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let auto_hide_edge = self.config.auto_hide_edge;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.auto_hide_edge_title,
                    tr.auto_hide_edge_sub,
                    auto_hide_edge,
                    WidgetAction::ToggleAutoHideEdge,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                if auto_hide_edge {
                    let hide_mode = self.config.auto_hide_edge_mode.clone();
                    y = self.draw_pills_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.auto_hide_mode_title,
                        tr.auto_hide_mode_sub,
                        &[
                            (
                                tr.auto_hide_always,
                                hide_mode == "always",
                                WidgetAction::SetAutoHideEdgeMode("always"),
                            ),
                            (
                                tr.auto_hide_tab_strip,
                                hide_mode != "always",
                                WidgetAction::SetAutoHideEdgeMode("tab-strip"),
                            ),
                        ],
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                }

                let keep_expanded = self.config.keep_expanded;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.keep_expanded_title,
                    tr.keep_expanded_sub,
                    keep_expanded,
                    WidgetAction::ToggleKeepExpanded,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let magnetic_snap = self.config.magnetic_snap;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.magnetic_snap_title,
                    tr.magnetic_snap_sub,
                    magnetic_snap,
                    WidgetAction::ToggleMagneticSnap,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let sys_huds = self.config.show_system_huds;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.sys_huds_title,
                    tr.sys_huds_sub,
                    sys_huds,
                    WidgetAction::ToggleSystemHuds,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let tb_bell = self.config.toolbar_show_bell;
                let tb_pin = self.config.toolbar_show_pin;
                let tb_lock = self.config.toolbar_show_lock;
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.toolbar_btns_title,
                    tr.toolbar_btns_sub,
                    &[
                        (tr.tb_bell, tb_bell, WidgetAction::ToggleToolbarButton(ToolbarButton::Bell)),
                        (tr.tb_pin, tb_pin, WidgetAction::ToggleToolbarButton(ToolbarButton::Pin)),
                        (tr.tb_lock, tb_lock, WidgetAction::ToggleToolbarButton(ToolbarButton::Lock)),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let tb_cc = self.config.toolbar_show_cc;
                let tb_audio = self.config.toolbar_show_audio;
                let tb_search = self.config.toolbar_show_search;
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.toolbar_more_title,
                    tr.toolbar_more_sub,
                    &[
                        (tr.tb_cc, tb_cc, WidgetAction::ToggleToolbarButton(ToolbarButton::ControlCenter)),
                        (tr.tb_audio, tb_audio, WidgetAction::ToggleToolbarButton(ToolbarButton::Audio)),
                        (tr.tb_search, tb_search, WidgetAction::ToggleToolbarButton(ToolbarButton::Search)),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let wx_f = self.config.weather_fahrenheit;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.weather_unit_title,
                    tr.weather_unit_sub,
                    wx_f,
                    WidgetAction::ToggleWeatherFahrenheit,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                {
                    let row_h = 56.0;
                    if y + row_h > view_y && y < view_y + view_h {
                        r.fill_rounded_rect(
                            inner_x,
                            y,
                            row_w,
                            row_h,
                            12.0,
                            Rgba::new(1.0, 1.0, 1.0, 0.055),
                        );
                        r.draw_rounded_rect(
                            inner_x,
                            y,
                            row_w,
                            row_h,
                            12.0,
                            0.8,
                            Rgba::new(1.0, 1.0, 1.0, 0.12),
                        );
                        let field_w = 136.0;
                        let text_w = (row_w - field_w - 28.0).max(80.0);
                        r.draw_text(
                            tr.weather_city_title,
                            inner_x + 12.0,
                            y + 9.0,
                            text_w,
                            18.0,
                            family,
                            12.0 * fscale,
                            base_w.max(600),
                            Rgba::new(1.0, 1.0, 1.0, 0.95),
                            TextAlign::Left,
                            crisp,
                        );
                        r.draw_text(
                            tr.weather_city_sub,
                            inner_x + 12.0,
                            y + 28.0,
                            text_w,
                            18.0,
                            family,
                            10.0 * fscale,
                            400,
                            Rgba::new(1.0, 1.0, 1.0, 0.56),
                            TextAlign::Left,
                            crisp,
                        );
                        let box_rect = RectF {
                            x: inner_x + row_w - field_w - 10.0,
                            y: y + 14.0,
                            w: field_w,
                            h: 28.0,
                        };
                        let focused = self.focused_field == Some(FieldId::WeatherCity);
                        r.fill_rounded_rect(
                            box_rect.x,
                            box_rect.y,
                            box_rect.w,
                            box_rect.h,
                            8.0,
                            Rgba::new(0.0, 0.0, 0.0, if focused { 0.42 } else { 0.26 }),
                        );
                        r.draw_rounded_rect(
                            box_rect.x,
                            box_rect.y,
                            box_rect.w,
                            box_rect.h,
                            8.0,
                            if focused { 1.3 } else { 0.8 },
                            if focused {
                                accent
                            } else {
                                Rgba::new(1.0, 1.0, 1.0, 0.18)
                            },
                        );
                        let disp = if focused {
                            format!("{}|", self.edit_buffer)
                        } else if self.config.weather_city.trim().is_empty() {
                            tr.weather_city_auto.to_string()
                        } else {
                            self.config.weather_city.clone()
                        };
                        r.draw_text(
                            &disp,
                            box_rect.x + 8.0,
                            box_rect.y,
                            box_rect.w - 16.0,
                            box_rect.h,
                            family,
                            10.5 * fscale,
                            500,
                            if !focused && self.config.weather_city.trim().is_empty() {
                                Rgba::new(1.0, 1.0, 1.0, 0.44)
                            } else {
                                Rgba::new(1.0, 1.0, 1.0, 0.94)
                            },
                            TextAlign::Left,
                            crisp,
                        );
                        self.widgets.push(HitItem {
                            rect: box_rect,
                            action: WidgetAction::FocusField(FieldId::WeatherCity),
                        });
                    }
                    y += row_h + 7.0;
                }

                let ghost_on = self.config.ghost_mode;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.ghost_mode_title,
                    tr.ghost_mode_sub,
                    ghost_on,
                    WidgetAction::ToggleGhostMode,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let startup_on = self.config.start_with_windows;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.startup_title,
                    tr.startup_sub,
                    startup_on,
                    WidgetAction::ToggleStartWithWindows,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );
                if cfg!(target_os = "windows") {
                    let sub = if self.admin_startup_busy {
                        tr.admin_startup_busy
                    } else {
                        tr.admin_startup_sub
                    };
                    y = self.draw_toggle_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.admin_startup_title,
                        sub,
                        self.admin_startup,
                        WidgetAction::ToggleAdminStartup,
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                }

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
        }

        let content_h = y - start_y;
        self.max_scroll = (content_h - view_h).max(0.0);
        if self.scroll_y > self.max_scroll {
            self.scroll_y = self.max_scroll;
        }
        // The catalog position is only a guess, since some rows come and go with other settings.
        if let Some((_, Some(row_y))) = self.jump_row.take() {
            self.scroll_y = (row_y - start_y).clamp(0.0, self.max_scroll);
            self.redraw = true;
        }

        r.pop_rect_clip();
    }

    /// Remembers where the row a search jumped to is.
    fn note_row(&mut self, title: &str, y: f32) {
        if let Some((want, at @ None)) = &mut self.jump_row {
            if *want == title {
                *at = Some(y);
            }
        }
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
        self.note_row(title, y);
        let h = 48.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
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
                Rgba::new(1.0, 1.0, 1.0, 0.24)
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
                Rgba::new(1.0, 1.0, 1.0, 0.48),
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
            if is_auto { 700 } else { 600 },
            if is_auto {
                accent_label(accent)
            } else {
                Rgba::new(1.0, 1.0, 1.0, 0.80)
            },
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

    /// Glass tab row: title + sub on the left, the current sign as a chip (glyph coin + name)
    /// and a chevron on the right. The whole row opens the zodiac picker page.
    #[allow(clippy::too_many_arguments)]
    fn draw_zodiac_entry_row(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        lang: Lang,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let tr = i18n::tr(lang);
        self.note_row(i18n::tr(Lang::from_code(&self.config.language)).zodiac_title, y);
        let h = 48.0;
        let row = RectF { x, y, w, h };
        let hov = row.contains(self.mouse_x, self.mouse_y);
        let glass_acc = Rgba::from_hex(&self.config.accent_color, 1.0);
        r.draw_glass_pill_btn(x, y, w, h, 14.0, hov, false, glass_acc);

        // Chevron
        let chev_x = x + w - 16.0;
        let mid_y = y + h * 0.5;
        let chev_c = Rgba::new(1.0, 1.0, 1.0, if hov { 0.85 } else { 0.55 });
        r.draw_line(chev_x - 2.0, mid_y - 4.0, chev_x + 2.0, mid_y, 1.6, chev_c);
        r.draw_line(chev_x + 2.0, mid_y, chev_x - 2.0, mid_y + 4.0, 1.6, chev_c);

        // Chip: coin + name, or "None"
        let current = self
            .config
            .zodiac
            .as_deref()
            .and_then(crate::zodiac::sign)
            .and_then(|sg| sg.theme().map(|(_, t)| (sg, t)));
        let label = match current {
            Some((sg, _)) => i18n::zodiac_name(lang, sg.id),
            None => tr.zodiac_none,
        };
        let txt_w = r.measure_text_width(label, family, 11.0 * fscale, 600).ceil();
        let coin = 18.0;
        let chip_w = if current.is_some() { 4.0 + coin + 6.0 + txt_w + 10.0 } else { txt_w + 20.0 };
        let chip_h = 24.0;
        let chip_x = chev_x - 12.0 - chip_w;
        let chip_y = mid_y - chip_h * 0.5;
        r.draw_glass_pill_btn(chip_x, chip_y, chip_w, chip_h, 12.0, hov, current.is_some(), glass_acc);
        let mut tx = chip_x + 10.0;
        if let Some((sg, t)) = current {
            let (ccx, ccy) = (chip_x + 4.0, mid_y - coin * 0.5);
            r.fill_rounded_rect_vgradient(ccx, ccy, coin, coin, coin * 0.5, zodiac_stops(t), 0.84);
            r.draw_rounded_rect(ccx, ccy, coin, coin, coin * 0.5, 1.0, Rgba::new(1.0, 1.0, 1.0, 0.55));
            r.stroke_glyph(sg.id, sg.glyph, ccx + 3.0, ccy + 3.0, 12.0, 2.2, Rgba::new(1.0, 1.0, 1.0, 0.96));
            tx = ccx + coin + 6.0;
        }
        r.draw_text(
            label,
            tx,
            chip_y,
            txt_w + 4.0,
            chip_h,
            family,
            11.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, if current.is_some() { 0.96 } else { 0.70 }),
            TextAlign::Left,
            crisp,
        );

        let label_w = (chip_x - x - 22.0).max(110.0);
        r.draw_text(
            tr.zodiac_title,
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
        let material = match self.config.glass_preset.as_str() {
            "crystal" => tr.preset_crystal,
            "frosted" => tr.preset_frosted,
            "smoked" => tr.preset_smoked,
            _ => tr.preset_liquid,
        };
        r.draw_text(
            &i18n::zodiac_tint_sub(lang, material),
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

        if row.y + row.h > view_y && row.y < view_y + view_h {
            self.widgets.push(HitItem {
                rect: row,
                action: WidgetAction::OpenZodiacPage,
            });
        }
        y + h + 8.0
    }

    /// The zodiac picker: back + title header, then all 12 signs as a 4 × 3 grid of glass
    /// swatches in calendar order. Signs without a palette yet are dimmed and not clickable.
    #[allow(clippy::too_many_arguments)]
    fn render_zodiac_page(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        lang: Lang,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) {
        let tr = i18n::tr(lang);
        let pad = 16.0;
        let inner_x = cx + pad;
        let inner_w = cw - pad * 2.0;
        self.max_scroll = 0.0;

        // Header: back (to the Glass tab) + title + close
        let glass_acc = Rgba::from_hex(&self.config.accent_color, 1.0);
        let back = RectF { x: inner_x, y: cy + 14.0, w: 28.0, h: 28.0 };
        let back_hov = back.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(back.x + 14.0, back.y + 14.0, 14.0, back_hov, false, false, glass_acc);
        draw_back_icon(r, back.x + 14.0, back.y + 14.0, Rgba::new(1.0, 1.0, 1.0, 0.94));
        self.widgets.push(HitItem { rect: back, action: WidgetAction::CloseZodiacPage });

        let close = RectF { x: inner_x + inner_w - 28.0, y: cy + 14.0, w: 28.0, h: 28.0 };
        let close_hov = close.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(close.x + 14.0, close.y + 14.0, 14.0, close_hov, false, false, glass_acc);
        draw_close_icon(r, close.x + 14.0, close.y + 14.0, Rgba::new(1.0, 1.0, 1.0, 0.94));
        self.widgets.push(HitItem { rect: close, action: WidgetAction::CollapseAll });

        r.draw_text(
            tr.zodiac_title,
            inner_x + 36.0,
            cy + 14.0,
            inner_w - 72.0,
            28.0,
            family,
            13.5 * fscale,
            700,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Left,
            crisp,
        );

        // 4 × 3 grid
        let gap = 6.0;
        let grid_y = cy + 52.0;
        let tile_w = (inner_w - gap * 3.0) / 4.0;
        let tile_h = ((cy + ch - 14.0 - grid_y - gap * 2.0) / 3.0).clamp(92.0, 112.0);
        // Meta line "dates · element": English month names are wider than a tile, so if any
        // named line overflows, the whole grid switches to numeric dates (keeps the element and
        // keeps tiles consistent). Other languages are numeric already.
        let meta_size = 11.0 * fscale;
        let meta_max = tile_w - 16.0;
        let numeric_dates = crate::zodiac::SIGNS.iter().any(|sg| {
            r.measure_text_width(&i18n::zodiac_meta(lang, sg, false, true), family, meta_size, base_w) > meta_max
        });
        for (i, sg) in crate::zodiac::SIGNS.iter().enumerate() {
            let tx = inner_x + (i % 4) as f32 * (tile_w + gap);
            let ty = grid_y + (i / 4) as f32 * (tile_h + gap);
            let rect = RectF { x: tx, y: ty, w: tile_w, h: tile_h };
            let theme = sg.theme().map(|(_, t)| t);
            let active = theme.is_some() && self.config.zodiac.as_deref() == Some(sg.id);
            let hov = theme.is_some() && rect.contains(self.mouse_x, self.mouse_y);
            let op = if theme.is_some() { 1.0 } else { 0.42 };

            let stops = theme.map(zodiac_stops).unwrap_or([
                Rgba::new(0.30, 0.32, 0.38, 1.0),
                Rgba::new(0.09, 0.10, 0.13, 1.0),
                Rgba::new(0.22, 0.23, 0.28, 1.0),
            ]);
            // Translucent tinted glass body so the blurred backdrop breathes through, topped with
            // Liquid Glass sheen + directional refractive rim and a subtle top catchlight.
            let tile_op = if theme.is_none() {
                0.34
            } else if active {
                0.76
            } else if hov {
                0.68
            } else {
                0.56
            };
            r.fill_rounded_rect_vgradient(tx, ty, tile_w, tile_h, 14.0, stops, tile_op);
            r.draw_glass_pill_btn(tx, ty, tile_w, tile_h, 14.0, hov, active, glass_acc);
            r.draw_line(
                tx + 14.0,
                ty + 0.9,
                tx + tile_w - 14.0,
                ty + 0.9,
                0.9,
                Rgba::new(1.0, 1.0, 1.0, if active { 0.56 } else if hov { 0.42 } else { 0.24 }),
            );
            if active {
                let rim_c = theme
                    .map(|t| Rgba::new(t.glow.0, t.glow.1, t.glow.2, 0.85))
                    .unwrap_or(Rgba::new(1.0, 1.0, 1.0, 0.80));
                r.draw_rounded_rect(tx, ty, tile_w, tile_h, 14.0, 1.4, rim_c);
            }

            let art_bottom = ty + tile_h - 40.0;
            match theme {
                Some(t) => {
                    let (gr, gg, gb) = t.glow;
                    r.stroke_glyph(sg.id, sg.glyph, tx + 8.0, ty + 7.0, 18.0, 1.7, Rgba::new(gr, gg, gb, 0.95));
                    // Constellation to the right of the glyph, above the labels.
                    let (bx, bw) = (tx + 32.0, tile_w - 40.0);
                    let (by, bh) = (ty + 10.0, (art_bottom - ty - 10.0).max(20.0));
                    draw_constellation(r, t, bx + bw * 0.5, by + bh * 0.5, bw, bh, 1.0);
                }
                None => {
                    // No palette or star data yet: the glyph alone, centered, plus "Soon".
                    let gs = 28.0;
                    let gy = ty + ((art_bottom - ty) - gs) * 0.5 + 2.0;
                    r.stroke_glyph(sg.id, sg.glyph, tx + (tile_w - gs) * 0.5, gy, gs, 1.5, Rgba::new(1.0, 1.0, 1.0, 0.70 * op));
                    r.draw_text(
                        tr.zodiac_soon,
                        tx + 8.0,
                        ty + 5.0,
                        tile_w - 16.0,
                        16.0,
                        family,
                        11.0 * fscale,
                        600,
                        Rgba::new(1.0, 1.0, 1.0, 0.9 * op),
                        TextAlign::Right,
                        crisp,
                    );
                }
            }

            if active {
                // ✓ marks the current sign; on hover it turns into × (click again to deselect).
                let (kx, ky) = (tx + tile_w - 15.0, ty + 15.0);
                let acc = theme.map(|t| Rgba::from_hex(t.accent, 0.92)).unwrap_or(Rgba::new(1.0, 1.0, 1.0, 0.92));
                if hov {
                    r.draw_glass_circle_btn(kx, ky, 8.5, true, true, true, acc);
                    draw_close_icon(r, kx, ky, Rgba::new(1.0, 1.0, 1.0, 0.96));
                } else {
                    r.fill_circle(kx, ky, 8.0, acc);
                    r.draw_circle(kx, ky, 7.6, 0.9, Rgba::new(1.0, 1.0, 1.0, 0.55));
                    draw_check_icon(r, kx, ky, Rgba::new(0.06, 0.07, 0.10, 1.0));
                }
            }

            let name = i18n::zodiac_name(lang, sg.id);
            r.draw_text(
                name,
                tx + 9.0,
                ty + tile_h - 37.0,
                tile_w - 14.0,
                17.0,
                family,
                11.5 * fscale,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.98 * op),
                TextAlign::Left,
                crisp,
            );
            let mut meta = i18n::zodiac_meta(lang, sg, numeric_dates, true);
            if r.measure_text_width(&meta, family, meta_size, base_w) > meta_max {
                meta = i18n::zodiac_meta(lang, sg, numeric_dates, false);
            }
            r.draw_text(
                &meta,
                tx + 9.0,
                ty + tile_h - 21.0,
                tile_w - 14.0,
                15.0,
                family,
                meta_size,
                base_w,
                Rgba::new(1.0, 1.0, 1.0, 0.74 * op),
                TextAlign::Left,
                crisp,
            );

            if theme.is_some() {
                let action = if active { WidgetAction::ClearZodiac } else { WidgetAction::SetZodiac(sg.id) };
                self.widgets.push(HitItem { rect, action });
            }
        }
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
        self.note_row(title, y);
        let h = 48.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
        r.fill_rounded_rect(x, y, w, h, 14.0, Rgba::new(1.0, 1.0, 1.0, 0.08));

        // Measure total pills width first so they NEVER wrap!
        let mut widths = [0.0f32; 8];
        let mut total_pw = 0.0f32;
        for (i, (lbl, _, _)) in pills.iter().take(widths.len()).enumerate() {
            let pw = (r.measure_text_width(lbl, family, 11.0 * fscale, 600) + 18.0).max(40.0);
            widths[i] = pw;
            total_pw += pw;
        }
        total_pw += (pills.len().min(widths.len()).saturating_sub(1) as f32) * 5.0;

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
                    Rgba::new(1.0, 1.0, 1.0, 0.24)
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
                    Rgba::new(1.0, 1.0, 1.0, 0.48),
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
                if *active { 700 } else { 600 },
                if *active {
                    accent_label(accent)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.82)
                },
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
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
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
                    Rgba::new(1.0, 1.0, 1.0, 0.24)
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
                    Rgba::new(1.0, 1.0, 1.0, 0.48),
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
                if active { 700 } else { 600 },
                if active {
                    accent_label(accent)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.86)
                },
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
        self.note_row(title, y);
        let h = 48.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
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

    /// Settings card with one switch per expanded page.
    #[allow(clippy::too_many_arguments)]
    fn draw_pages_card(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        self.note_row(tr.pages_title, y);
        const ROW: f32 = 34.0;
        let h = 44.0 + 4.0 * ROW + 6.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
        let white = |a: f32| Rgba::new(1.0, 1.0, 1.0, a);
        r.fill_rounded_rect(x, y, w, h, 14.0, white(0.08));
        for (t, dy, size, weight, a) in
            [(tr.pages_title, 7.0, 12.0, 600, 0.96), (tr.pages_sub, 24.0, 11.0, base_w, 0.65)]
        {
            r.draw_text(
                t, x + 12.0, y + dy, w - 24.0, 17.0, family, size * fscale, weight, white(a),
                TextAlign::Left, crisp,
            );
        }
        let half = (w - 20.0 - 6.0) * 0.5;
        // The main page gets a row of its own, the others go in pairs.
        let cells = [
            (tr.page_media, ExpandedPanel::Media, 0, 0),
            (tr.page_cc, ExpandedPanel::ControlCenter, 1, 0),
            (tr.page_mixer, ExpandedPanel::Mixer, 1, 1),
            (tr.page_widgets, ExpandedPanel::Widgets, 2, 0),
            (tr.page_focus, ExpandedPanel::Focus, 2, 1),
            (tr.page_shelf, ExpandedPanel::Shelf, 3, 0),
            (tr.page_perf, ExpandedPanel::Perf, 3, 1),
        ];
        for (label, page, row, col) in cells {
            let main = page == ExpandedPanel::Media;
            let cell = RectF {
                x: x + 10.0 + col as f32 * (half + 6.0),
                y: y + 44.0 + row as f32 * ROW,
                w: if main { w - 20.0 } else { half },
                h: ROW - 5.0,
            };
            let on = self.page_enabled(page);
            let hov = !main && cell.contains(self.mouse_x, self.mouse_y);
            r.fill_rounded_rect(cell.x, cell.y, cell.w, cell.h, 9.0, white(if hov { 0.13 } else { 0.06 }));
            r.draw_text(
                label, cell.x + 10.0, cell.y, cell.w - 60.0, cell.h, family, 11.5 * fscale, 600,
                white(if on { 0.96 } else { 0.58 }), TextAlign::Left, crisp,
            );
            if main {
                r.draw_text(
                    tr.page_always_on, cell.x + cell.w - 130.0, cell.y, 120.0, cell.h, family,
                    11.0 * fscale, 600, white(0.58), TextAlign::Right, crisp,
                );
                continue;
            }
            let (sw, sh) = (32.0, 18.0);
            let (sx, sy) = (cell.x + cell.w - sw - 9.0, cell.y + (cell.h - sh) * 0.5);
            r.fill_rounded_rect(sx, sy, sw, sh, sh * 0.5, if on { accent } else { white(0.22) });
            let knob = if on { sx + sw - sh * 0.5 } else { sx + sh * 0.5 };
            r.fill_circle(knob, sy + sh * 0.5, 6.8, white(0.98));
            if cell.y + cell.h > view_y && cell.y < view_y + view_h {
                self.widgets.push(HitItem { rect: cell, action: WidgetAction::TogglePage(page) });
            }
        }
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
        self.note_row(title, y);
        let h = 48.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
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

        let text = if focused {
            let blink = (SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                / 500)
                .is_multiple_of(2);
            if blink {
                format!("{}|", self.edit_buffer)
            } else {
                self.edit_buffer.clone()
            }
        } else {
            let val = self.read_field_text(field);
            if field == FieldId::SpotifyClientId && val.is_empty() {
                "Client ID".to_string()
            } else {
                val
            }
        };

        let unit_w = if unit.is_empty() { 0.0 } else { 20.0 };
        let align = if field == FieldId::SpotifyClientId {
            TextAlign::Left
        } else {
            TextAlign::Right
        };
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
            align,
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

/// Fill and rim of the auto-hide edge lip. With a sign, the body takes the sign's saturated glass
/// color (it has to read on a few DIP, over light or dark) and the rim takes its glow.
fn edge_lip_colors(sign: Option<&crate::zodiac::ZodiacTheme>) -> (Rgba, Rgba) {
    match sign {
        Some(z) => (
            Rgba::new(z.top.0, z.top.1, z.top.2, 0.82),
            Rgba::new(z.glow.0, z.glow.1, z.glow.2, 0.80),
        ),
        None => (
            Rgba::new(0.88, 0.92, 0.98, 0.34),
            Rgba::new(1.0, 1.0, 1.0, 0.42),
        ),
    }
}

/// Small caption above a group of Studio controls.
#[allow(clippy::too_many_arguments)]
fn draw_section_label(
    r: &mut NativeRenderer,
    label: &str,
    x: f32,
    y: f32,
    w: f32,
    family: &str,
    fscale: f32,
    base_w: u16,
    crisp: bool,
) -> f32 {
    r.draw_text(label, x + 2.0, y, w, 15.0, family, 11.0 * fscale, base_w, Rgba::new(1.0, 1.0, 1.0, 0.62), TextAlign::Left, crisp);
    y + 19.0
}

/// A zodiac theme's glass body as the three gradient stops used by picker swatches.
fn zodiac_stops(t: &crate::zodiac::ZodiacTheme) -> [Rgba; 3] {
    let c = |(r, g, b): crate::zodiac::Rgb| Rgba::new(r, g, b, 1.0);
    [c(t.top), c(t.mid), c(t.bot)]
}

/// A zodiac sign's star map fitted in a box centered on (`mx`, `my`): soft halo + core per
/// star (sized by magnitude) and hairline links. Static, so it costs nothing while idle.
fn draw_constellation(
    r: &NativeRenderer,
    z: &crate::zodiac::ZodiacTheme,
    mx: f32,
    my: f32,
    max_w: f32,
    max_h: f32,
    fade: f32,
) {
    let c = &z.constellation;
    let pts = c.fit(mx, my, max_w, max_h);
    let (gr, gg, gb) = z.glow;
    let core = crate::zodiac::lerp(z.glow, (1.0, 1.0, 1.0), 0.65);
    let line = Rgba::new(gr, gg, gb, 0.42 * fade);
    for &(a, b) in c.lines {
        let (x1, y1, _, _) = pts[a];
        let (x2, y2, _, _) = pts[b];
        r.draw_line(x1, y1, x2, y2, 0.9, line);
    }
    for &(x, y, rad, halo) in &pts {
        r.fill_circle(x, y, halo, Rgba::new(gr, gg, gb, 0.20 * fade));
        r.fill_circle(x, y, rad, Rgba::new(core.0, core.1, core.2, 0.92 * fade));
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

fn draw_wavy_progress(
    r: &NativeRenderer,
    rect: RectF,
    ratio: f32,
    playing: bool,
    phase: f32,
    accent: Rgba,
) {
    let mid_y = rect.y + rect.h * 0.5;
    let rail_h = 4.4;
    let fill_w = (rect.w * ratio.clamp(0.0, 1.0)).max(0.0);
    // Unplayed flat rail on right
    let rem_x = rect.x + fill_w;
    let rem_w = (rect.w - fill_w).max(0.0);
    if rem_w > 1.0 {
        r.fill_rounded_rect(
            rem_x,
            mid_y - rail_h * 0.5,
            rem_w,
            rail_h,
            2.2,
            Rgba::new(1.0, 1.0, 1.0, 0.22),
        );
    }
    // Animated smooth sinusoidal squiggle along the played portion while playing; flattens when paused!
    if fill_w > 2.0 {
        if playing {
            let amp = 2.6f32;
            let freq = 0.28f32;
            let step = 3.0f32;
            let mut pts = [(0.0f32, 0.0f32); 180];
            let mut n = 0usize;
            let end_x = rect.x + fill_w;
            let mut x = rect.x;
            loop {
                let env = ((x - rect.x) / 8.0)
                    .min((end_x - x) / 8.0)
                    .clamp(0.0, 1.0);
                let py = mid_y + (x * freq - phase).sin() * amp * env;
                pts[n] = (x, py);
                n += 1;
                if x >= end_x || n >= pts.len() {
                    break;
                }
                x = (x + step).min(end_x);
            }
            r.draw_polyline(&pts[..n], 2.8, accent);
        } else {
            r.fill_rounded_rect(rect.x, mid_y - rail_h * 0.5, fill_w, rail_h, 2.2, accent);
        }
    }
    let thumb_x = rect.x + fill_w;
    r.fill_circle(thumb_x, mid_y, 5.8, Rgba::new(1.0, 1.0, 1.0, 0.98));
}

#[allow(clippy::too_many_arguments)]
fn draw_visualizer_scaled(
    r: &NativeRenderer,
    x: f32,
    mid_y: f32,
    scale: f32,
    playing: bool,
    phase: f32,
    style: &str,
    bars: &[f32; 4],
    beat: f32,
    accent: Rgba,
) {
    if style == "pulse" {
        let cx = x + 8.5 * scale;
        let energy = if playing {
            if beat > 0.015 {
                beat.clamp(0.0, 1.0)
            } else {
                (phase * 1.1).sin() * 0.35 + 0.5
            }
        } else {
            0.12
        };
        let outer = (5.0 + energy * 4.5) * scale;
        let core = (3.0 + energy * 2.2) * scale;
        r.fill_circle(cx, mid_y, outer, accent.with_alpha(0.24 + energy * 0.25));
        r.fill_circle(cx, mid_y, core, accent.with_alpha(if playing { 0.98 } else { 0.60 }));
        return;
    }
    // Centered Apple-style 4-bar waveform (tall, symmetric, zero 4<->5 bar jitter!)
    let max_h = 15.5 * scale;
    let bar_w = 2.4 * scale;
    let step = 4.5 * scale;
    for (i, &lvl) in bars.iter().enumerate() {
        let level = if playing {
            lvl.clamp(0.28, 1.0)
        } else {
            0.30
        };
        let bh = max_h * level;
        r.fill_rounded_rect(
            x + i as f32 * step,
            mid_y - bh * 0.5,
            bar_w,
            bh,
            bar_w * 0.5,
            accent.with_alpha(if playing { 0.96 } else { 0.65 }),
        );
    }
}

fn draw_lock_icon(r: &NativeRenderer, cx: f32, cy: f32, locked: bool, color: Rgba) {
    // Crisp padlock body
    r.fill_rounded_rect(cx - 4.6, cy - 0.6, 9.2, 6.6, 1.8, color);
    // Shackle arch (closed when locked, lifted slightly right when unlocked)
    let sh_y = if locked { cy - 0.6 } else { cy - 2.2 };
    r.draw_line(cx - 2.6, cy - 0.6, cx - 2.6, cy - 3.6, 1.45, color);
    r.draw_line(cx - 2.6, cy - 3.6, cx - 1.2, cy - 5.2, 1.45, color);
    r.draw_line(cx - 1.2, cy - 5.2, cx + 1.2, cy - 5.2, 1.45, color);
    r.draw_line(cx + 1.2, cy - 5.2, cx + 2.6, cy - 3.6, 1.45, color);
    r.draw_line(cx + 2.6, cy - 3.6, cx + 2.6, sh_y, 1.45, color);
}

fn draw_pin_icon(r: &NativeRenderer, cx: f32, cy: f32, pinned: bool, color: Rgba) {
    // Minimalist thumbtack / pushpin icon
    let head_r = if pinned { 3.2 } else { 2.7 };
    r.fill_rounded_rect(cx - head_r, cy - 5.0, head_r * 2.0, 2.2, 1.1, color);
    r.fill_rounded_rect(cx - 2.2, cy - 2.8, 4.4, 3.4, 1.0, color);
    r.fill_rounded_rect(cx - 4.4, cy + 0.4, 8.8, 1.8, 0.9, color);
    r.draw_line(cx, cy + 2.2, cx, cy + 5.8, 1.5, color);
}

fn draw_shuffle_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    // Two crossing shuffle paths with small right arrowheads
    r.draw_line(cx - 5.2, cy + 2.8, cx - 1.6, cy + 2.8, 1.4, color);
    r.draw_line(cx - 1.6, cy + 2.8, cx + 1.8, cy - 2.8, 1.4, color);
    r.draw_line(cx + 1.8, cy - 2.8, cx + 5.0, cy - 2.8, 1.4, color);
    r.fill_triangle((cx + 3.4, cy - 4.8), (cx + 3.4, cy - 0.8), (cx + 6.0, cy - 2.8), color);

    r.draw_line(cx - 5.2, cy - 2.8, cx - 1.6, cy - 2.8, 1.4, color);
    r.draw_line(cx - 1.6, cy - 2.8, cx + 1.8, cy + 2.8, 1.4, color);
    r.draw_line(cx + 1.8, cy + 2.8, cx + 5.0, cy + 2.8, 1.4, color);
    r.fill_triangle((cx + 3.4, cy + 0.8), (cx + 3.4, cy + 4.8), (cx + 6.0, cy + 2.8), color);
}

fn draw_repeat_icon(r: &NativeRenderer, cx: f32, cy: f32, mode: u8, color: Rgba) {
    // Top loop left -> right with arrowhead, bottom loop right -> left with arrowhead
    r.draw_line(cx - 4.8, cy - 0.8, cx - 4.8, cy - 3.2, 1.4, color);
    r.draw_line(cx - 4.8, cy - 3.2, cx + 3.8, cy - 3.2, 1.4, color);
    r.fill_triangle((cx + 2.4, cy - 5.2), (cx + 2.4, cy - 1.2), (cx + 5.2, cy - 3.2), color);

    r.draw_line(cx + 4.8, cy + 0.8, cx + 4.8, cy + 3.2, 1.4, color);
    r.draw_line(cx + 4.8, cy + 3.2, cx - 3.8, cy + 3.2, 1.4, color);
    r.fill_triangle((cx - 2.4, cy + 1.2), (cx - 2.4, cy + 5.2), (cx - 5.2, cy + 3.2), color);

    if mode == 2 {
        // Subtle "1" bar in center for Repeat Track
        r.draw_line(cx, cy - 1.6, cx, cy + 1.8, 1.5, color);
    }
}

fn draw_heart_icon(r: &NativeRenderer, cx: f32, cy: f32, filled: bool, color: Rgba) {
    if filled {
        r.fill_circle(cx - 2.8, cy - 1.6, 3.1, color);
        r.fill_circle(cx + 2.8, cy - 1.6, 3.1, color);
        r.fill_triangle(
            (cx - 5.6, cy - 0.5),
            (cx + 5.6, cy - 0.5),
            (cx, cy + 5.6),
            color,
        );
    } else {
        // Crisp outline heart
        r.draw_line(cx, cy - 1.8, cx - 2.0, cy - 4.0, 1.5, color);
        r.draw_line(cx - 2.0, cy - 4.0, cx - 4.6, cy - 3.6, 1.5, color);
        r.draw_line(cx - 4.6, cy - 3.6, cx - 5.6, cy - 1.0, 1.5, color);
        r.draw_line(cx - 5.6, cy - 1.0, cx, cy + 5.0, 1.5, color);
        r.draw_line(cx, cy - 1.8, cx + 2.0, cy - 4.0, 1.5, color);
        r.draw_line(cx + 2.0, cy - 4.0, cx + 4.6, cy - 3.6, 1.5, color);
        r.draw_line(cx + 4.6, cy - 3.6, cx + 5.6, cy - 1.0, 1.5, color);
        r.draw_line(cx + 5.6, cy - 1.0, cx, cy + 5.0, 1.5, color);
    }
}

fn draw_folder_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_rounded_rect(cx - 5.5, cy - 3.2, 11.0, 7.6, 1.8, 1.35, color);
    r.draw_line(cx - 5.0, cy - 4.4, cx - 1.2, cy - 4.4, 1.4, color);
    r.draw_line(cx - 1.2, cy - 4.4, cx + 0.2, cy - 3.2, 1.4, color);
}

fn draw_drag_handle_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    for dy in [-3.2f32, 0.0, 3.2] {
        r.fill_circle(cx - 1.8, cy + dy, 1.0, color);
        r.fill_circle(cx + 1.8, cy + dy, 1.0, color);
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

fn draw_bell_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    // Clean geometric notification bell: dome + flared base + clapper
    r.draw_rounded_rect(cx - 3.8, cy - 5.2, 7.6, 8.2, 3.8, 1.4, color);
    r.draw_line(cx - 5.4, cy + 3.0, cx + 5.4, cy + 3.0, 1.5, color);
    r.fill_circle(cx, cy + 5.2, 1.3, color);
    r.draw_line(cx, cy - 6.6, cx, cy - 5.2, 1.4, color);
}

#[allow(clippy::too_many_arguments)]
fn draw_text_caret(
    r: &mut NativeRenderer,
    text_x: f32,
    box_y: f32,
    box_h: f32,
    text: &str,
    family: &str,
    size: f32,
    weight: u16,
    max_x: f32,
    accent: Rgba,
) {
    let tw = if text.is_empty() {
        0.0
    } else {
        r.measure_text_width(text, family, size, weight)
    };
    let cx = (text_x + tw + 1.0).min(max_x);
    let ch = (box_h * 0.56).clamp(10.0, 16.0);
    let cy = box_y + (box_h - ch) * 0.5;
    r.fill_rounded_rect(cx, cy, 1.4, ch, 0.7, accent);
}

fn draw_search_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_circle(cx - 1.5, cy - 1.5, 4.4, 1.5, color);
    r.draw_line(cx + 1.8, cy + 1.8, cx + 5.8, cy + 5.8, 1.7, color);
}

fn draw_weather_icon(
    r: &NativeRenderer,
    cx: f32,
    cy: f32,
    size: f32,
    wmo_code: u16,
    is_day: bool,
) {
    use crate::widgets::WeatherIcon as W;
    let sun = Rgba::u8(255, 200, 60, 1.0);
    let moon = Rgba::u8(214, 224, 255, 1.0);
    let cloud = Rgba::new(1.0, 1.0, 1.0, 0.94);
    let rain = Rgba::u8(125, 190, 255, 1.0);
    let layers: &[(cc_icon::Icon, Rgba)] = match crate::widgets::weather_icon_for_wmo(wmo_code) {
        W::Clear if is_day => &[(wx_icon::SUN, sun)],
        W::Clear => &[(wx_icon::MOON, moon)],
        W::PartlyCloudy if is_day => &[(wx_icon::SUN_BEHIND, sun), (wx_icon::CLOUD_SMALL, cloud)],
        W::PartlyCloudy => &[(wx_icon::MOON_BEHIND, moon), (wx_icon::CLOUD_SMALL, cloud)],
        W::Cloudy => &[(wx_icon::CLOUD, cloud)],
        W::Fog => &[(wx_icon::CLOUD_OPEN, cloud), (wx_icon::FOG, cloud.with_alpha(0.62))],
        W::Drizzle => &[(wx_icon::CLOUD_OPEN, cloud), (wx_icon::DRIZZLE, rain)],
        W::Rain => &[(wx_icon::CLOUD_OPEN, cloud), (wx_icon::RAIN, rain)],
        W::Snow => &[(wx_icon::CLOUD_OPEN, cloud), (wx_icon::SNOW, moon)],
        W::Storm => &[(wx_icon::CLOUD_OPEN, cloud), (wx_icon::BOLT, sun)],
    };
    for (icon, col) in layers {
        draw_cc_icon(r, *icon, cx, cy, size, *col);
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

fn draw_headphone_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    // Crisp headband arch + left/right ear cups
    r.draw_line(cx - 5.2, cy + 0.5, cx - 4.4, cy - 3.2, 1.5, color);
    r.draw_line(cx - 4.4, cy - 3.2, cx - 1.8, cy - 5.2, 1.5, color);
    r.draw_line(cx - 1.8, cy - 5.2, cx + 1.8, cy - 5.2, 1.5, color);
    r.draw_line(cx + 1.8, cy - 5.2, cx + 4.4, cy - 3.2, 1.5, color);
    r.draw_line(cx + 4.4, cy - 3.2, cx + 5.2, cy + 0.5, 1.5, color);
    r.fill_rounded_rect(cx - 6.5, cy - 0.5, 2.8, 5.8, 1.3, color);
    r.fill_rounded_rect(cx + 3.7, cy - 0.5, 2.8, 5.8, 1.3, color);
}

fn draw_speaker_output_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    // Crisp speaker cabinet with tweeter & woofer
    r.draw_rounded_rect(cx - 4.5, cy - 6.0, 9.0, 12.0, 2.0, 1.4, color);
    r.fill_circle(cx, cy - 2.6, 1.3, color);
    r.draw_circle(cx, cy + 2.2, 2.3, 1.3, color);
}

fn draw_check_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_line(cx - 4.0, cy + 0.2, cx - 1.2, cy + 3.2, 1.8, color);
    r.draw_line(cx - 1.2, cy + 3.2, cx + 4.4, cy - 3.0, 1.8, color);
}

fn draw_control_center_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_line(cx - 5.2, cy - 2.8, cx + 5.2, cy - 2.8, 1.5, color);
    r.fill_circle(cx - 2.0, cy - 2.8, 2.0, color);
    r.draw_line(cx - 5.2, cy + 2.8, cx + 5.2, cy + 2.8, 1.5, color);
    r.fill_circle(cx + 2.0, cy + 2.8, 2.0, color);
}

/// Control Center icons: one set on the same 24 x 24 grid, drawn as outlines of one thickness.
mod cc_icon {
    use crate::zodiac::G::{self, C, L, M, O};

    pub type Icon = (&'static str, &'static [G]);

    pub const WIFI: Icon = (
        "cc-wifi",
        &[
            M(2.1, 9.1),
            C(7.57, 3.63, 16.43, 3.63, 21.9, 9.1),
            M(5.42, 12.42),
            C(9.05, 8.79, 14.95, 8.79, 18.58, 12.42),
            M(8.75, 15.75),
            C(10.55, 13.95, 13.45, 13.95, 15.25, 15.75),
            O(12.0, 19.0, 0.5),
        ],
    );
    pub const BLUETOOTH: Icon = (
        "cc-bluetooth",
        &[M(7.0, 7.0), L(17.0, 17.0), L(12.0, 21.5), L(12.0, 2.5), L(17.0, 7.0), L(7.0, 17.0)],
    );
    /// A nearly empty battery.
    pub const POWER_SAVER: Icon = (
        "cc-power-saver",
        &[
            M(4.5, 7.0),
            L(16.5, 7.0),
            C(17.88, 7.0, 19.0, 8.12, 19.0, 9.5),
            L(19.0, 14.5),
            C(19.0, 15.88, 17.88, 17.0, 16.5, 17.0),
            L(4.5, 17.0),
            C(3.12, 17.0, 2.0, 15.88, 2.0, 14.5),
            L(2.0, 9.5),
            C(2.0, 8.12, 3.12, 7.0, 4.5, 7.0),
            M(22.3, 10.6),
            L(22.3, 13.4),
            M(6.2, 10.6),
            L(6.2, 13.4),
        ],
    );
    pub const LOCK: Icon = (
        "cc-lock",
        &[
            M(7.0, 11.0),
            L(17.0, 11.0),
            C(18.38, 11.0, 19.5, 12.12, 19.5, 13.5),
            L(19.5, 18.5),
            C(19.5, 19.88, 18.38, 21.0, 17.0, 21.0),
            L(7.0, 21.0),
            C(5.62, 21.0, 4.5, 19.88, 4.5, 18.5),
            L(4.5, 13.5),
            C(4.5, 12.12, 5.62, 11.0, 7.0, 11.0),
            M(8.0, 11.0),
            L(8.0, 7.0),
            C(8.0, 4.79, 9.79, 3.0, 12.0, 3.0),
            C(14.21, 3.0, 16.0, 4.79, 16.0, 7.0),
            L(16.0, 11.0),
        ],
    );
    pub const SUN: Icon = (
        "cc-sun",
        &[
            O(12.0, 12.0, 4.0),
            M(12.0, 2.5),
            L(12.0, 4.5),
            M(12.0, 19.5),
            L(12.0, 21.5),
            M(2.5, 12.0),
            L(4.5, 12.0),
            M(19.5, 12.0),
            L(21.5, 12.0),
            M(5.3, 5.3),
            L(6.7, 6.7),
            M(17.3, 17.3),
            L(18.7, 18.7),
            M(5.3, 18.7),
            L(6.7, 17.3),
            M(17.3, 6.7),
            L(18.7, 5.3),
        ],
    );
}

/// Weather icons on the same 24-unit grid as `cc_icon`, in layers so each can have its colour.
/// Shapes after Lucide (https://lucide.dev), ISC License, (c) Lucide Contributors.
#[rustfmt::skip]
mod wx_icon {
    use super::cc_icon::Icon;
    use crate::zodiac::G::{C, L, M, O};

    pub const SUN: Icon = ("wx-sun", &[
        O(12.0, 12.0, 4.0),
        M(12.0, 2.0), L(12.0, 4.0), M(12.0, 20.0), L(12.0, 22.0),
        M(2.0, 12.0), L(4.0, 12.0), M(20.0, 12.0), L(22.0, 12.0),
        M(4.93, 4.93), L(6.34, 6.34), M(17.66, 17.66), L(19.07, 19.07),
        M(4.93, 19.07), L(6.34, 17.66), M(17.66, 6.34), L(19.07, 4.93),
    ]);
    pub const MOON: Icon = ("wx-moon", &[
        M(12.0, 3.0), C(9.515, 5.485, 9.515, 9.515, 12.0, 12.0),
        C(14.485, 14.485, 18.515, 14.485, 21.0, 12.0),
        C(21.0, 16.971, 16.971, 21.0, 12.0, 21.0),
        C(7.029, 21.0, 3.0, 16.971, 3.0, 12.0), C(3.0, 7.029, 7.029, 3.0, 12.0, 3.0),
    ]);
    pub const SUN_BEHIND: Icon = ("wx-sun-behind", &[
        M(12.0, 2.0), L(12.0, 4.0), M(4.93, 4.93), L(6.34, 6.34),
        M(20.0, 12.0), L(22.0, 12.0), M(19.07, 4.93), L(17.66, 6.34),
        M(15.947, 12.65), C(16.198, 11.129, 15.554, 9.601, 14.289, 8.719),
        C(13.024, 7.837, 11.363, 7.76, 10.022, 8.522),
    ]);
    pub const MOON_BEHIND: Icon = ("wx-moon-behind", &[
        M(10.1, 9.0), C(10.593, 6.119, 13.077, 4.0, 16.0, 4.0),
        C(14.343, 5.657, 14.343, 8.343, 16.0, 10.0),
        C(17.657, 11.657, 20.343, 11.657, 22.0, 10.0),
        C(22.0, 12.144, 20.857, 14.125, 19.0, 15.197),
    ]);
    pub const CLOUD_SMALL: Icon = ("wx-cloud-small", &[
        M(7.0, 22.0), C(4.239, 22.0, 2.0, 19.761, 2.0, 17.0),
        C(2.0, 14.239, 4.239, 12.0, 7.0, 12.0), C(9.374, 12.0, 11.425, 13.674, 11.9, 16.0),
        L(13.0, 16.0), C(14.657, 16.0, 16.0, 17.343, 16.0, 19.0),
        C(16.0, 20.657, 14.657, 22.0, 13.0, 22.0), L(7.0, 22.0),
    ]);
    pub const CLOUD: Icon = ("wx-cloud", &[
        M(9.0, 19.0), C(5.134, 19.0, 2.0, 15.866, 2.0, 12.0),
        C(2.0, 8.134, 5.134, 5.0, 9.0, 5.0), C(12.096, 5.0, 14.823, 7.034, 15.71, 10.0),
        L(17.5, 10.0), C(19.985, 10.0, 22.0, 12.015, 22.0, 14.5),
        C(22.0, 16.985, 19.985, 19.0, 17.5, 19.0), L(9.0, 19.0),
    ]);
    /// Open at the bottom, for whatever falls out of it.
    pub const CLOUD_OPEN: Icon = ("wx-cloud-open", &[
        M(4.0, 14.899), C(2.719, 13.591, 2.0, 11.831, 2.0, 10.0),
        C(2.0, 6.134, 5.134, 3.0, 9.0, 3.0), C(12.096, 3.0, 14.823, 5.034, 15.71, 8.0),
        L(17.5, 8.0), C(19.985, 8.0, 22.0, 10.015, 22.0, 12.5),
        C(22.0, 14.002, 21.248, 15.407, 20.0, 16.242),
    ]);
    pub const RAIN: Icon = ("wx-rain", &[
        M(8.0, 14.0), L(8.0, 20.0), M(12.0, 16.0), L(12.0, 22.0), M(16.0, 14.0), L(16.0, 20.0),
    ]);
    pub const DRIZZLE: Icon = ("wx-drizzle", &[
        M(8.0, 14.0), L(8.0, 15.0), M(8.0, 19.0), L(8.0, 20.0),
        M(12.0, 16.0), L(12.0, 17.0), M(12.0, 21.0), L(12.0, 22.0),
        M(16.0, 14.0), L(16.0, 15.0), M(16.0, 19.0), L(16.0, 20.0),
    ]);
    pub const SNOW: Icon = ("wx-snow", &[
        O(8.0, 15.0, 0.4), O(8.0, 19.5, 0.4), O(12.0, 17.0, 0.4),
        O(12.0, 21.5, 0.4), O(16.0, 15.0, 0.4), O(16.0, 19.5, 0.4),
    ]);
    pub const BOLT: Icon =
        ("wx-bolt", &[M(13.0, 12.0), L(10.0, 17.0), L(14.0, 17.0), L(11.0, 22.0)]);
    pub const FOG: Icon = ("wx-fog", &[M(7.0, 17.0), L(16.0, 17.0), M(9.0, 21.0), L(17.0, 21.0)]);
    pub const DROP: Icon = ("wx-drop", &[
        M(12.0, 22.0), C(15.866, 22.0, 19.0, 18.866, 19.0, 15.0),
        C(19.0, 13.0, 18.0, 11.1, 16.0, 9.5), C(14.0, 7.9, 12.5, 5.5, 12.0, 3.0),
        C(11.5, 5.5, 10.0, 7.9, 8.0, 9.5), C(6.0, 11.1, 5.0, 13.0, 5.0, 15.0),
        C(5.0, 18.866, 8.134, 22.0, 12.0, 22.0),
    ]);
    pub const WIND: Icon = ("wx-wind", &[
        M(17.732, 7.732), C(18.169, 7.231, 18.837, 7.0, 19.5, 7.0),
        C(20.881, 7.0, 22.0, 8.119, 22.0, 9.5), C(22.0, 10.881, 20.881, 12.0, 19.5, 12.0),
        L(2.0, 12.0),
        M(9.586, 4.586), C(9.961, 4.211, 10.47, 4.0, 11.0, 4.0),
        C(12.105, 4.0, 13.0, 4.895, 13.0, 6.0), C(13.0, 7.105, 12.105, 8.0, 11.0, 8.0),
        L(2.0, 8.0),
        M(12.586, 19.414), C(12.961, 19.789, 13.47, 20.0, 14.0, 20.0),
        C(15.105, 20.0, 16.0, 19.105, 16.0, 18.0), C(16.0, 16.895, 15.105, 16.0, 14.0, 16.0),
        L(2.0, 16.0),
    ]);
}

fn draw_cc_icon(r: &NativeRenderer, icon: cc_icon::Icon, cx: f32, cy: f32, size: f32, col: Rgba) {
    let (key, glyph) = icon;
    r.stroke_glyph(key, glyph, cx - size * 0.5, cy - size * 0.5, size, size * 0.105, col);
}

/// White, or near-black when the accent itself is too light to carry white.
fn on_accent(accent: Rgba) -> Rgba {
    if 0.299 * accent.r + 0.587 * accent.g + 0.114 * accent.b > 0.68 {
        Rgba::new(0.06, 0.06, 0.08, 0.95)
    } else {
        Rgba::new(1.0, 1.0, 1.0, 0.98)
    }
}

pub(crate) fn thermal_tone(temp_c: i16) -> TelemetryTone {
    if temp_c > 80 {
        TelemetryTone::Hot
    } else if temp_c >= 65 {
        TelemetryTone::Warm
    } else {
        TelemetryTone::Normal
    }
}

/// Performance bar colour: accent, then amber, then red as the load climbs.
fn load_bar_color(pct: u8, accent: Rgba) -> Rgba {
    if pct >= LOAD_HOT_PCT {
        Rgba::u8(248, 113, 113, 0.95)
    } else if pct >= LOAD_WARM_PCT {
        Rgba::u8(251, 191, 36, 0.95)
    } else {
        accent
    }
}

pub(crate) fn thermal_color(tone: TelemetryTone, alpha: f32) -> Rgba {
    match tone {
        TelemetryTone::Normal => Rgba::new(1.0, 1.0, 1.0, 0.88 * alpha),
        TelemetryTone::Dim => Rgba::new(1.0, 1.0, 1.0, 0.52 * alpha),
        TelemetryTone::Warm => Rgba::u8(251, 191, 36, 0.96 * alpha),
        TelemetryTone::Hot => Rgba::u8(248, 113, 113, 0.98 * alpha),
    }
}

pub(crate) fn build_telemetry_segments(cfg: &AppConfig, stats: &SystemStats) -> Vec<TelemetrySeg> {
    let mut out = Vec::with_capacity(12);
    let mut push_comp = |prefix: &'static str, pct: Option<u8>, temp: Option<i16>| {
        let temp_vis = temp.filter(|&t| !cfg.telemetry_temp_hot_only || t > 70);
        if pct.is_none() && temp_vis.is_none() {
            return;
        }
        if !out.is_empty() {
            out.push(TelemetrySeg {
                text: " \u{00B7} ".to_string(),
                measure_tmpl: " \u{00B7} ",
                tone: TelemetryTone::Dim,
                width: 0.0,
            });
        }
        if cfg.telemetry_show_prefix {
            out.push(TelemetrySeg {
                text: prefix.to_string(),
                measure_tmpl: prefix,
                tone: TelemetryTone::Dim,
                width: 0.0,
            });
        }
        if let Some(p) = pct {
            out.push(TelemetrySeg {
                text: format!("{p}%"),
                measure_tmpl: "99%",
                tone: TelemetryTone::Normal,
                width: 0.0,
            });
        }
        if pct.is_some() && temp_vis.is_some() {
            out.push(TelemetrySeg {
                text: "/".to_string(),
                measure_tmpl: "/",
                tone: TelemetryTone::Dim,
                width: 0.0,
            });
        }
        if let Some(t) = temp_vis {
            out.push(TelemetrySeg {
                text: format!("{t}\u{00B0}"),
                measure_tmpl: "99\u{00B0}",
                tone: thermal_tone(t),
                width: 0.0,
            });
        }
    };

    push_comp(
        "C ",
        cfg.telemetry_cpu_pct.then_some(stats.cpu_percent),
        if cfg.telemetry_cpu_temp {
            stats.cpu_temp_c
        } else {
            None
        },
    );
    push_comp(
        "R ",
        cfg.telemetry_ram_pct.then_some(stats.ram_percent),
        None,
    );
    push_comp(
        "G ",
        if cfg.telemetry_gpu_pct {
            stats.gpu_percent
        } else {
            None
        },
        if cfg.telemetry_gpu_temp {
            stats.gpu_temp_c
        } else {
            None
        },
    );
    out
}

#[allow(clippy::too_many_arguments)]
fn draw_telemetry_chip_row(
    r: &mut NativeRenderer,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    stats: &SystemStats,
    cfg: &AppConfig,
    family: &str,
    fscale: f32,
    crisp: bool,
    alpha: f32,
) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.005 {
        return;
    }
    let mut cols: Vec<(String, Rgba)> = Vec::with_capacity(3);
    let show_cpu = cfg.telemetry_cpu_pct || cfg.telemetry_cpu_temp;
    if show_cpu {
        let temp = if cfg.telemetry_cpu_temp {
            stats
                .cpu_temp_c
                .filter(|&t| !cfg.telemetry_temp_hot_only || t >= 70)
        } else {
            None
        };
        let cpu_txt = match (cfg.telemetry_cpu_pct, temp) {
            (true, Some(t)) => format!("CPU {}% \u{00B7} {t}\u{00B0}C", stats.cpu_percent),
            (true, None) => format!("CPU {}%", stats.cpu_percent),
            (false, Some(t)) => format!("CPU {t}\u{00B0}C"),
            (false, None) => "CPU --".to_string(),
        };
        let cpu_col = if let Some(t) = temp {
            if t >= 65 {
                thermal_color(thermal_tone(t), 1.0)
            } else {
                Rgba::new(1.0, 1.0, 1.0, 0.88)
            }
        } else if cfg.telemetry_cpu_pct {
            Rgba::new(1.0, 1.0, 1.0, 0.88)
        } else {
            Rgba::new(1.0, 1.0, 1.0, 0.42)
        };
        cols.push((cpu_txt, cpu_col));
    }
    if cfg.telemetry_ram_pct {
        let ram_txt = format!("RAM {}%", stats.ram_percent);
        let ram_col = if stats.ram_percent >= 88 {
            Rgba::u8(248, 113, 113, 0.96)
        } else {
            Rgba::new(1.0, 1.0, 1.0, 0.88)
        };
        cols.push((ram_txt, ram_col));
    }
    if cfg.telemetry_gpu_pct || cfg.telemetry_gpu_temp {
        let pct = if cfg.telemetry_gpu_pct {
            stats.gpu_percent
        } else {
            None
        };
        let temp = if cfg.telemetry_gpu_temp {
            stats
                .gpu_temp_c
                .filter(|&t| !cfg.telemetry_temp_hot_only || t >= 70)
        } else {
            None
        };
        let (gpu_txt, gpu_col) = match (pct, temp) {
            (Some(g), Some(t)) => (
                format!("GPU {g}% \u{00B7} {t}\u{00B0}C"),
                if t >= 65 {
                    thermal_color(thermal_tone(t), 1.0)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.88)
                },
            ),
            (Some(g), None) => (format!("GPU {g}%"), Rgba::new(1.0, 1.0, 1.0, 0.88)),
            (None, Some(t)) => (
                format!("GPU {t}\u{00B0}C"),
                thermal_color(thermal_tone(t), 1.0),
            ),
            (None, None) => ("GPU --".to_string(), Rgba::new(1.0, 1.0, 1.0, 0.42)),
        };
        cols.push((gpu_txt, gpu_col));
    }
    if cols.is_empty() {
        return;
    }

    r.fill_rounded_rect(x, y, w, h, h * 0.5, Rgba::new(1.0, 1.0, 1.0, 0.05 * a));
    r.draw_rounded_rect(x, y, w, h, h * 0.5, 0.6, Rgba::new(1.0, 1.0, 1.0, 0.10 * a));

    let col_w = (w / cols.len() as f32).max(40.0);
    for (i, (label, col)) in cols.iter().enumerate() {
        let cx = x + i as f32 * col_w;
        if i > 0 {
            r.fill_rounded_rect(
                cx,
                y + 5.0,
                1.0,
                (h - 10.0).max(6.0),
                0.5,
                Rgba::new(1.0, 1.0, 1.0, 0.10 * a),
            );
        }
        r.draw_text(
            label,
            cx + 4.0,
            y,
            col_w - 8.0,
            h,
            family,
            9.6 * fscale,
            600,
            col.with_alpha(col.a * a),
            TextAlign::Center,
            crisp,
        );
    }
}

pub fn battery_tier_color(percent: u8, charging: bool, alpha: f32) -> Rgba {
    if charging {
        Rgba::u8(52, 211, 153, alpha)
    } else if percent <= 20 {
        Rgba::u8(248, 113, 113, alpha)
    } else if percent <= 60 {
        Rgba::u8(250, 204, 21, alpha)
    } else {
        Rgba::u8(74, 222, 128, alpha)
    }
}

pub fn vibrant_art_accent(tint: Rgba) -> Rgba {
    let max_c = tint.r.max(tint.g).max(tint.b).max(0.001);
    let min_c = tint.r.min(tint.g).min(tint.b);
    let lift = if max_c < 0.72 { 0.72 / max_c } else { 1.0 };
    let mut r = (tint.r * lift).clamp(0.0, 1.0);
    let mut g = (tint.g * lift).clamp(0.0, 1.0);
    let mut b = (tint.b * lift).clamp(0.0, 1.0);
    let sat = (max_c - min_c) / max_c;
    if sat > 0.08 && sat < 0.45 {
        let avg = (r + g + b) / 3.0;
        let boost = 1.28;
        r = (avg + (r - avg) * boost).clamp(0.0, 1.0);
        g = (avg + (g - avg) * boost).clamp(0.0, 1.0);
        b = (avg + (b - avg) * boost).clamp(0.0, 1.0);
    }
    let luma = 0.299 * r + 0.587 * g + 0.114 * b;
    if luma < 0.48 {
        let mix = ((0.48 - luma) / 0.48).clamp(0.0, 0.55);
        r += (1.0 - r) * mix;
        g += (1.0 - g) * mix;
        b += (1.0 - b) * mix;
    }
    Rgba::new(r, g, b, 1.0)
}
fn draw_battery_icon(
    r: &NativeRenderer,
    x: f32,
    mid_y: f32,
    s: f32,
    percent: u8,
    charging: bool,
) {
    // Pixel-snapped Direct2D coordinates for razor-sharp outline & symmetrical inner fill
    let bw = (17.0 * s).round();
    let bh = (10.0 * s).round();
    let bx = x.round();
    let by = (mid_y - bh * 0.5).round();
    let col = battery_tier_color(percent, charging, 0.96);
    let stroke = (1.2 * s).max(1.0);
    r.draw_rounded_rect(
        bx + 0.5,
        by + 0.5,
        bw - 1.0,
        bh - 1.0,
        2.5 * s,
        stroke,
        col.with_alpha(0.88),
    );
    // Crisp battery positive terminal nub centered vertically
    let nub_h = (4.0 * s).round().max(3.0);
    r.fill_rounded_rect(
        bx + bw + 1.0,
        (by + (bh - nub_h) * 0.5).round(),
        (1.8 * s).round().max(1.5),
        nub_h,
        0.8,
        col.with_alpha(0.82),
    );
    let inset = (2.2 * s).round().max(2.0);
    let inner_w = (bw - inset * 2.0).max(2.0);
    let inner_h = (bh - inset * 2.0).max(2.0);
    let fill_w = (inner_w * (percent.min(100) as f32 / 100.0)).max(2.0);
    r.fill_rounded_rect(
        bx + inset,
        by + inset,
        fill_w,
        inner_h,
        1.1 * s,
        col,
    );
}

fn format_clock_now(is24h: bool) -> String {
    #[cfg(target_os = "windows")]
    let (h, m) = unsafe {
        use windows::Win32::Foundation::SYSTEMTIME;
        use windows::Win32::System::SystemInformation::GetLocalTime;
        let st: SYSTEMTIME = GetLocalTime();
        (st.wHour, st.wMinute)
    };
    #[cfg(not(target_os = "windows"))]
    let (h, m) = unsafe {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&secs, &mut tm);
        (tm.tm_hour.clamp(0, 23) as u16, tm.tm_min.clamp(0, 59) as u16)
    };
    if is24h {
        format!("{h:02}:{m:02}")
    } else {
        let suffix = if h >= 12 { "PM" } else { "AM" };
        let h12 = if h.is_multiple_of(12) { 12 } else { h % 12 };
        format!("{h12}:{m:02} {suffix}")
    }
}

fn hash_measure_sig(text: &str, family: &str, size: f32, weight: u16) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    0xffu8.hash(&mut h);
    family.hash(&mut h);
    (size * 10.0).round().to_bits().hash(&mut h);
    weight.hash(&mut h);
    h.finish()
}

fn format_media_source_badge(
    media: &MediaInfo,
    fallback_media: &str,
    fallback_idle: &str,
) -> String {
    if !media.has_session {
        return fallback_idle.to_string();
    }
    if media.is_apple_music {
        return "APPLE MUSIC".to_string();
    }
    let is_browser = matches!(
        media.app_name.as_str(),
        "Chrome"
            | "Edge"
            | "Cốc Cốc"
            | "Brave"
            | "Opera"
            | "Vivaldi"
            | "Firefox"
            | "Zen"
            | "Arc"
            | "Floorp"
            | "Waterfox"
            | "LibreWolf"
    );
    if is_browser {
        if let Some(hint) = media.browser_tab_hint.as_ref() {
            if hint.is_spotify_web {
                return "SPOTIFY WEB".to_string();
            }
            let low = hint.tab_title.to_ascii_lowercase();
            const SITES: [(&str, &str); 10] = [
                ("youtube music", "YOUTUBE MUSIC"),
                ("youtube", "YOUTUBE"),
                ("soundcloud", "SOUNDCLOUD"),
                ("zing mp3", "ZING MP3"),
                ("nhaccuatui", "NHACCUATUI"),
                ("apple music", "APPLE MUSIC"),
                ("twitch", "TWITCH"),
                ("bilibili", "BILIBILI"),
                ("deezer", "DEEZER"),
                ("tidal", "TIDAL"),
            ];
            for (needle, label) in SITES {
                if low.contains(needle) {
                    return label.to_string();
                }
            }
            if hint.video_id.is_some() {
                return "YOUTUBE".to_string();
            }
        }
        return media.app_name.to_uppercase();
    }
    let trimmed = media.app_name.trim();
    if trimmed.is_empty() {
        fallback_media.to_string()
    } else {
        trimmed.to_uppercase()
    }
}

fn format_duration_buf(secs: f64, buf: &mut [u8; 16]) -> &str {
    use std::io::Write;
    let total = if !secs.is_finite() || secs < 0.0 {
        0u64
    } else {
        secs.floor() as u64
    };
    let m = total / 60;
    let s = total % 60;
    let mut cur = std::io::Cursor::new(&mut buf[..]);
    let _ = write!(cur, "{m}:{s:02}");
    let len = cur.position() as usize;
    std::str::from_utf8(&buf[..len]).unwrap_or("0:00")
}

/// Smooth Apple Music-style ping-pong horizontal scroll offset (pause -> glide left -> pause -> glide back).
fn ping_pong_offset(elapsed: f32, overflow: f32, speed: f32) -> f32 {
    if overflow <= 0.5 || speed <= 1.0 {
        return 0.0;
    }
    let pause_start = 1.3;
    let pause_end = 1.1;
    let travel = (overflow / speed).max(0.4);
    let period = pause_start + travel + pause_end + travel;
    let t = elapsed.rem_euclid(period);
    if t < pause_start {
        0.0
    } else if t < pause_start + travel {
        let p = ((t - pause_start) / travel).clamp(0.0, 1.0);
        // Smoothstep S-curve for gentle acceleration/deceleration at ends
        let s = p * p * (3.0 - 2.0 * p);
        overflow * s
    } else if t < pause_start + travel + pause_end {
        overflow
    } else {
        let p = ((t - pause_start - travel - pause_end) / travel).clamp(0.0, 1.0);
        let s = p * p * (3.0 - 2.0 * p);
        overflow * (1.0 - s)
    }
}

/// Zero-allocation Spotify-style balanced 2-line split at natural word/comma/parenthesis boundaries
/// (visual wrapping ONLY — keeps the exact same LRC timestamp so sync never drifts!).
fn split_balanced_two_lines(text: &str) -> Option<(&str, &str)> {
    let trimmed = text.trim();
    let total_chars = trimmed.chars().count();
    if total_chars < 14 {
        return None;
    }
    let mid = total_chars as f32 * 0.5;
    let mut best_byte: Option<usize> = None;
    let mut best_score = f32::INFINITY;

    let mut char_idx = 0usize;
    let mut prev_char = '\0';
    let mut iter = trimmed.char_indices().peekable();
    while let Some((byte_idx, ch)) = iter.next() {
        if ch == ' ' && char_idx >= 3 && total_chars.saturating_sub(char_idx) >= 3 {
            let next_char = iter.peek().map(|&(_, c)| c).unwrap_or('\0');
            let dist = (char_idx as f32 - mid).abs();
            // Prefer splitting naturally after ','/';'/'!'/'?' or right before '(' (e.g. ad-lib parentheticals!)
            let bonus = if prev_char == ','
                || prev_char == ';'
                || prev_char == '!'
                || prev_char == '?'
                || next_char == '('
            {
                4.5
            } else {
                0.0
            };
            let score = dist - bonus;
            if score < best_score {
                best_score = score;
                best_byte = Some(byte_idx);
            }
        }
        prev_char = ch;
        char_idx += 1;
    }

    let split_at = best_byte?;
    let a = trimmed[..split_at].trim();
    let b = trimmed[split_at..].trim();
    if a.is_empty() || b.is_empty() {
        None
    } else {
        Some((a, b))
    }
}

/// Accent tint for labels on an active glass pill, mixed toward white just enough to stay readable
/// (about 4.5:1) on the mid-gray pill fill, where dark accents such as purple reach only 2:1.
fn accent_label(accent: Rgba) -> Rgba {
    const MIN_LUMINANCE: f32 = 0.71;
    let lin = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let mut c = accent;
    for step in 0..=20 {
        let t = step as f32 / 20.0;
        c = Rgba::new(
            accent.r + (1.0 - accent.r) * t,
            accent.g + (1.0 - accent.g) * t,
            accent.b + (1.0 - accent.b) * t,
            accent.a,
        );
        if 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b) >= MIN_LUMINANCE {
            break;
        }
    }
    c
}

/// Zero-allocation Spotify-style balanced 3-line split at natural word/comma/parenthesis boundaries
/// for extra-long sentences (e.g. > 2 lines at column width) so pill width stays sleek without wide side gaps!
fn split_balanced_three_lines(text: &str) -> Option<(&str, &str, &str)> {
    let trimmed = text.trim();
    let total_chars = trimmed.chars().count();
    if total_chars < 24 {
        return None;
    }
    let target1 = total_chars as f32 / 3.0;
    let mut best_byte1: Option<usize> = None;
    let mut best_score1 = f32::INFINITY;

    let mut char_idx = 0usize;
    let mut prev_char = '\0';
    let mut iter = trimmed.char_indices().peekable();
    while let Some((byte_idx, ch)) = iter.next() {
        if ch == ' ' && char_idx >= 4 && total_chars.saturating_sub(char_idx) >= 12 {
            let next_char = iter.peek().map(|&(_, c)| c).unwrap_or('\0');
            let dist = (char_idx as f32 - target1).abs();
            let bonus = if prev_char == ','
                || prev_char == ';'
                || prev_char == '!'
                || prev_char == '?'
                || next_char == '('
            {
                4.5
            } else {
                0.0
            };
            let score = dist - bonus;
            if score < best_score1 {
                best_score1 = score;
                best_byte1 = Some(byte_idx);
            }
        }
        prev_char = ch;
        char_idx += 1;
    }

    let s1 = best_byte1?;
    let first = trimmed[..s1].trim();
    let rest = trimmed[s1..].trim();
    let (second, third) = split_balanced_two_lines(rest)?;
    if first.is_empty() || second.is_empty() || third.is_empty() {
        None
    } else {
        Some((first, second, third))
    }
}

/// Wraps a lyric sentence into 1, 2, or 3 balanced sub-lines against `wrap_w` (ZERO heap allocs!).
fn wrap_lyric_lines<'a>(
    r: &mut NativeRenderer,
    text: &'a str,
    wrap_w: f32,
    family: &str,
    size: f32,
    weight: u16,
) -> ([&'a str; 3], usize) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return (["", "", ""], 0);
    }
    let full_w = r.measure_text_width(trimmed, family, size, weight);
    if full_w <= wrap_w + 1.0 {
        return ([trimmed, "", ""], 1);
    }
    if let Some((a, b)) = split_balanced_two_lines(trimmed) {
        let wa = r.measure_text_width(a, family, size, weight);
        let wb = r.measure_text_width(b, family, size, weight);
        if wa.max(wb) <= wrap_w + 8.0 {
            return ([a, b, ""], 2);
        }
        if let Some((x, y, z)) = split_balanced_three_lines(trimmed) {
            return ([x, y, z], 3);
        }
        return ([a, b, ""], 2);
    }
    ([trimmed, "", ""], 1)
}

/// Greedy word-wrapping (1..=3 sub-lines) that fills each line naturally up to `wrap_w`
/// — matches Spotify's left/right lyric layout with ZERO wasted empty space on the trailing edge!
fn wrap_lyric_greedy<'a>(
    r: &mut NativeRenderer,
    text: &'a str,
    wrap_w: f32,
    family: &str,
    size: f32,
    weight: u16,
) -> ([&'a str; 3], usize) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return (["", "", ""], 0);
    }
    if r.measure_text_width(trimmed, family, size, weight) <= wrap_w + 1.0 {
        return ([trimmed, "", ""], 1);
    }

    let mut out = ["", "", ""];
    let mut rem = trimmed;
    let mut count = 0usize;

    while !rem.is_empty() && count < 3 {
        if count == 2 || r.measure_text_width(rem, family, size, weight) <= wrap_w + 1.0 {
            out[count] = rem;
            count += 1;
            break;
        }
        // Greedily pick the longest prefix ending at a space that fits within `wrap_w`
        let mut best_end: Option<usize> = None;
        for (byte_idx, ch) in rem.char_indices() {
            if ch == ' ' && byte_idx > 0 {
                let candidate = rem[..byte_idx].trim_end();
                if !candidate.is_empty() {
                    if r.measure_text_width(candidate, family, size, weight) <= wrap_w + 1.0 {
                        best_end = Some(byte_idx);
                    } else {
                        break;
                    }
                }
            }
        }
        let split_at = best_end.or_else(|| rem.find(' '));
        if let Some(idx) = split_at {
            let line = rem[..idx].trim();
            let tail = rem[idx..].trim();
            if line.is_empty() || tail.is_empty() {
                out[count] = rem;
                count += 1;
                break;
            }
            out[count] = line;
            count += 1;
            rem = tail;
        } else {
            out[count] = rem;
            count += 1;
            break;
        }
    }
    (out, count)
}

/// Alignment-aware lyric wrapper:
/// - `Center`: symmetrical balanced 1 / 2 / 3-line splits
/// - `Left` / `Right`: Spotify-style greedy word-wrap filling each line cleanly without empty side gaps!
fn wrap_lyric_for_align<'a>(
    r: &mut NativeRenderer,
    text: &'a str,
    wrap_w: f32,
    family: &str,
    size: f32,
    weight: u16,
    align: TextAlign,
) -> ([&'a str; 3], usize) {
    match align {
        TextAlign::Center => wrap_lyric_lines(r, text, wrap_w, family, size, weight),
        TextAlign::Left | TextAlign::Right => {
            wrap_lyric_greedy(r, text, wrap_w, family, size, weight)
        }
    }
}

/// Chromium Blink `ScoreLineBreaker` + `ParagraphLineBreaker` DP optimal lyric line wrapper:
/// - Minimizes squared raggedness `(target_w - line_w)^2` across 1..=3 lines so every line is
///   compact & visually balanced (zero lopsided half-empty trailing space!)
/// - Applies Chromium's `kOrphansPenalty` (`12_000`) to prevent stranding a lonely 1-word orphan
/// - Prefers natural musical breaks after `,` / `;` / `!` / `?` or before `(`
/// - Runs ONCE per sentence change and caches pre-measured widths -> ZERO per-frame DirectWrite allocs!
fn measure_space_width(r: &mut NativeRenderer, family: &str, size: f32, weight: u16) -> f32 {
    (r.measure_text_width("a a", family, size, weight)
        - r.measure_text_width("aa", family, size, weight))
    .max(size * 0.24)
}

fn score_wrap_lyric_dp(
    r: &mut NativeRenderer,
    text: &str,
    max_col_w: f32,
    max_fit_w: f32,
    family: &str,
    size: f32,
    weight: u16,
) -> WrappedBlock {
    let sp = measure_space_width(r, family, size, weight);
    score_wrap_lyric_dp_with_space(r, text, max_col_w, max_fit_w, family, size, weight, sp)
}

#[allow(clippy::too_many_arguments)]
fn score_wrap_lyric_dp_with_space(
    r: &mut NativeRenderer,
    text: &str,
    max_col_w: f32,
    max_fit_w: f32,
    family: &str,
    size: f32,
    weight: u16,
    sp: f32,
) -> WrappedBlock {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return WrappedBlock::default();
    }
    let full_w = r.measure_text_width(trimmed, family, size, weight).ceil();
    if full_w <= max_col_w + 1.0 {
        let fit_sz = if full_w > max_fit_w - 2.0 {
            (size * ((max_fit_w - 2.0) / full_w)).clamp(9.0, size)
        } else {
            size
        };
        let eff_w = if (fit_sz - size).abs() > 0.05 {
            r.measure_text_width(trimmed, family, fit_sz, weight).ceil()
        } else {
            full_w
        };
        return WrappedBlock {
            lines: vec![trimmed.to_string()],
            widths: vec![eff_w],
            fit_sz,
        };
    }

    let words: Vec<&str> = trimmed.split_whitespace().collect();
    let m = words.len();
    if m <= 1 {
        let fit_sz = if full_w > max_fit_w - 2.0 {
            (size * ((max_fit_w - 2.0) / full_w)).clamp(9.0, size)
        } else {
            size
        };
        let eff_w = r.measure_text_width(trimmed, family, fit_sz, weight).ceil();
        return WrappedBlock {
            lines: vec![trimmed.to_string()],
            widths: vec![eff_w],
            fit_sz,
        };
    }

    let mut ww: Vec<f32> = Vec::with_capacity(m);
    for &w in &words {
        ww.push(r.measure_text_width(w, family, size, weight));
    }

    // Prefix sum of word widths for O(1) span width queries
    let mut pref: Vec<f32> = Vec::with_capacity(m + 1);
    pref.push(0.0);
    for &w in &ww {
        pref.push(pref.last().copied().unwrap_or(0.0) + w);
    }
    let span_w = |i: usize, j: usize| -> f32 {
        if j <= i {
            0.0
        } else {
            (pref[j] - pref[i]) + sp * ((j - i - 1) as f32)
        }
    };

    let total_w = span_w(0, m);
    let stride = m + 1;
    let max_k = 4.min(m).max(2);
    let mut dp = vec![f32::INFINITY; (max_k + 1) * stride];
    let mut prev = vec![0usize; (max_k + 1) * stride];

    let mut run_dp = |n_lines: usize| -> Vec<(usize, usize)> {
        let target_w = (total_w / n_lines as f32).clamp(max_col_w * 0.45, max_col_w);
        dp[..(n_lines + 1) * stride].fill(f32::INFINITY);
        dp[0] = 0.0;

        for k in 1..=n_lines {
            let row = k * stride;
            let prev_row = (k - 1) * stride;
            for j in k..=m {
                if k == n_lines && j != m {
                    continue;
                }
                for i in (k - 1)..j {
                    let base = dp[prev_row + i];
                    if !base.is_finite() {
                        continue;
                    }
                    let lw = span_w(i, j);
                    let mut penalty = 0.0f32;
                    if lw > max_col_w + 3.0 && (j - i) > 1 {
                        let over = lw - max_col_w;
                        penalty += 50_000.0 + over * over * 50.0;
                    }
                    let diff = target_w - lw;
                    penalty += diff * diff;
                    if k == n_lines && j == m && (j - i) == 1 && m >= 4 && lw < target_w * 0.48 {
                        penalty += 12_000.0;
                    }
                    if j < m {
                        let last_ch = words[j - 1].chars().last().unwrap_or('\0');
                        let next_ch = words[j].chars().next().unwrap_or('\0');
                        if matches!(last_ch, ',' | ';' | '!' | '?') || next_ch == '(' {
                            penalty -= 400.0;
                        }
                    }
                    let total = base + penalty;
                    if total < dp[row + j] {
                        dp[row + j] = total;
                        prev[row + j] = i;
                    }
                }
            }
        }

        let mut bounds: Vec<(usize, usize)> = Vec::with_capacity(n_lines);
        let mut cur = m;
        for k in (1..=n_lines).rev() {
            let start = prev[k * stride + cur];
            bounds.push((start, cur));
            cur = start;
        }
        bounds.reverse();
        bounds
    };

    let mut lines: Vec<String> = Vec::new();
    let mut widths: Vec<f32> = Vec::new();
    let mut widest = 0.0f32;

    for k_try in 2..=max_k {
        let bounds = run_dp(k_try);
        let mut cand_lines: Vec<String> = Vec::with_capacity(bounds.len());
        let mut cand_widths: Vec<f32> = Vec::with_capacity(bounds.len());
        let mut cand_widest = 0.0f32;
        for (s_i, e_i) in bounds {
            if s_i < e_i {
                let line = words[s_i..e_i].join(" ");
                let lw = r.measure_text_width(&line, family, size, weight).ceil();
                if lw > cand_widest {
                    cand_widest = lw;
                }
                cand_lines.push(line);
                cand_widths.push(lw);
            }
        }
        lines = cand_lines;
        widths = cand_widths;
        widest = cand_widest;
        if widest <= max_col_w + 3.0 {
            break;
        }
    }

    let fit_sz = if widest > max_fit_w - 2.0 && widest > 1.0 {
        (size * ((max_fit_w - 2.0) / widest)).clamp(9.0, size)
    } else {
        size
    };
    if (fit_sz - size).abs() > 0.05 {
        for (line, w_slot) in lines.iter().zip(widths.iter_mut()) {
            *w_slot = r.measure_text_width(line, family, fit_sz, weight).ceil();
        }
    }

    WrappedBlock {
        lines,
        widths,
        fit_sz,
    }
}

/// Vertical centres of the previous / active / next lyric rows, centred as a group in the stage.
fn lyric_row_centers(h: [f32; 3], stage_y: f32, stage_h: f32, row_h: f32, s: f32) -> [f32; 3] {
    let sum = h[0] + h[1] + h[2];
    let max_gap = ((stage_h - 14.0 * s - sum) * 0.5).max(8.5 * s);
    // One-line rows are exactly `row_h` / 1.18 * `row_h` tall; anything taller has wrapped.
    let wraps = h[0] > row_h + 0.1 || h[2] > row_h + 0.1 || h[1] > row_h * 1.25;
    let gap = (if wraps { 11.5 * s } else { 12.5 * s }).min(max_gap);
    let top = stage_y + (stage_h - sum - gap * 2.0) * 0.5;
    [
        top + h[0] * 0.5,
        top + h[0] + gap + h[1] * 0.5,
        top + h[0] + h[1] + gap * 2.0 + h[2] * 0.5,
    ]
}

struct LyricRowStyle<'a> {
    x: f32,
    w: f32,
    family: &'a str,
    align: TextAlign,
    crisp: bool,
}

/// One end of a lyric row's transition: how it is set and where it rests.
struct LyricPose<'a> {
    block: &'a WrappedBlock,
    weight: u16,
    cy: f32,
    h: f32,
}

/// `(centre, box height)` of line `i`, on the same whole-pixel row `draw_wrapped_block` rests on,
/// so a transition ends exactly where the still text is drawn.
fn lyric_line_box(block: &WrappedBlock, i: usize, cy: f32, h: f32) -> (f32, f32) {
    let n = block.lines.len();
    let (top, box_h) = if n == 1 {
        (cy - h * 0.5, h)
    } else {
        let line_h = (block.fit_sz * 1.26).max(13.5);
        let first = cy - line_h * n as f32 * 0.5;
        (first + line_h * i as f32 - 2.0, line_h + 4.0)
    };
    (top.round() + box_h * 0.5, box_h)
}

/// Draws a lyric row in motion at a fixed size, centred on `cy`.
fn draw_lyric_row(
    r: &mut NativeRenderer,
    st: &LyricRowStyle,
    block: &WrappedBlock,
    weight: u16,
    cy: f32,
    h: f32,
    alpha: f32,
) {
    let line_h = (block.fit_sz * 1.26).max(13.5);
    let n = block.lines.len();
    for (i, &lw) in block.widths.iter().enumerate() {
        let c = cy + line_h * (i as f32 - (n as f32 - 1.0) * 0.5);
        let box_h = if n == 1 { h } else { line_h + 4.0 };
        draw_lyric_line(r, st, block, i, weight, c, box_h, alpha, lw);
    }
}

/// Draws line `i` of a block centred on `cy`, scaled so that it is `width` wide.
#[allow(clippy::too_many_arguments)]
fn draw_lyric_line(
    r: &mut NativeRenderer,
    st: &LyricRowStyle,
    block: &WrappedBlock,
    i: usize,
    weight: u16,
    cy: f32,
    box_h: f32,
    alpha: f32,
    width: f32,
) {
    if alpha <= 0.01 {
        return;
    }
    let lw = block.widths[i].max(1.0);
    let box_w = st.w.max(lw + 16.0);
    let x = match st.align {
        TextAlign::Left => st.x,
        TextAlign::Right => st.x + st.w - box_w,
        TextAlign::Center => st.x - (box_w - st.w) * 0.5,
    };
    r.draw_text_moving(
        &block.lines[i],
        x.round(),
        cy - box_h * 0.5,
        box_w,
        box_h,
        st.family,
        block.fit_sz,
        weight,
        Rgba::new(1.0, 1.0, 1.0, alpha),
        st.align,
        st.crisp,
        width / lw,
    );
}

/// Moves a lyric row between two poses, blending position, size, weight and opacity together.
fn draw_lyric_morph(
    r: &mut NativeRenderer,
    st: &LyricRowStyle,
    from: LyricPose,
    to: LyricPose,
    ease: f32,
    alpha: f32,
) {
    // Fading both layers linearly would dim the text midway; this keeps their sum at `alpha`.
    let a_to = alpha * ease;
    let a_from = (alpha - a_to) / (1.0 - a_to).max(0.01);
    for i in 0..to.block.lines.len().min(from.block.lines.len()) {
        let (c0, h0) = lyric_line_box(from.block, i, from.cy, from.h);
        let (c1, h1) = lyric_line_box(to.block, i, to.cy, to.h);
        let c = c0 + (c1 - c0) * ease;
        let (w0, w1) = (from.block.widths[i], to.block.widths[i]);
        let width = w0 + (w1 - w0) * ease;
        draw_lyric_line(r, st, from.block, i, from.weight, c, h0, a_from, width);
        draw_lyric_line(r, st, to.block, i, to.weight, c, h1, a_to, width);
    }
}

/// Draws a pre-wrapped `WrappedBlock` with ZERO DirectWrite measuring or allocations per frame!
#[allow(clippy::too_many_arguments)]
fn draw_wrapped_block(
    r: &mut NativeRenderer,
    block: &WrappedBlock,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    family: &str,
    weight: u16,
    color: Rgba,
    align: TextAlign,
    crisp: bool,
) {
    let count = block.lines.len();
    if count == 0 || w <= 2.0 || color.a <= 0.01 {
        return;
    }
    let sz = block.fit_sz;
    let draw_line = |r: &mut NativeRenderer, line: &str, lw: f32, dy: f32, dh: f32| {
        let box_w = w.max(lw + 16.0);
        let draw_x = match align {
            TextAlign::Left => x,
            TextAlign::Right => x + w - box_w,
            TextAlign::Center => x - (box_w - w) * 0.5,
        };
        r.draw_text(
            line,
            draw_x,
            dy,
            box_w,
            dh,
            family,
            sz,
            weight,
            color,
            align,
            crisp,
        );
    };
    if count == 1 {
        draw_line(r, &block.lines[0], block.widths[0], y, h);
    } else {
        let line_h = (sz * 1.26).max(13.5);
        let top = y + (h - line_h * count as f32) * 0.5;
        for (i, (line, &lw)) in block.lines.iter().zip(block.widths.iter()).enumerate() {
            // Give 4 DIP extra vertical headroom so D2D1_DRAW_TEXT_OPTIONS_CLIP never slices descenders/diacritics
            draw_line(r, line, lw, top + line_h * i as f32 - 2.0, line_h + 4.0);
        }
    }
}

/// Draws a sequential line-by-line karaoke highlight overlay across a wrapped lyric block:
/// sweeps sub-line 0 left-to-right from 0%→100% FIRST, then sub-line 1, then sub-line 2...
#[allow(clippy::too_many_arguments)]
fn draw_wrapped_block_karaoke(
    r: &mut NativeRenderer,
    block: &WrappedBlock,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    family: &str,
    weight: u16,
    color: Rgba,
    align: TextAlign,
    crisp: bool,
    progress: f32,
) {
    let count = block.lines.len();
    if count == 0 || w <= 2.0 || color.a <= 0.01 {
        return;
    }
    let sz = block.fit_sz;
    let total_w: f32 = block
        .widths
        .iter()
        .copied()
        .map(|lw| lw.min(w).max(1.0))
        .sum();
    if total_w <= 1.0 {
        return;
    }
    let mut rem = total_w * progress.clamp(0.0, 1.0);
    let line_h = if count == 1 {
        h
    } else {
        (sz * 1.26).max(13.5)
    };
    let top = if count == 1 {
        y
    } else {
        y + (h - line_h * count as f32) * 0.5
    };

    for (i, (line, &raw_lw)) in block.lines.iter().zip(block.widths.iter()).enumerate() {
        let lw = raw_lw.min(w).max(1.0);
        let sub_lit = rem.clamp(0.0, lw);
        rem = (rem - lw).max(0.0);
        if sub_lit <= 0.5 {
            break;
        }
        let dy = if count == 1 {
            y
        } else {
            top + line_h * i as f32
        };
        let box_w = w.max(raw_lw + 16.0);
        let draw_x = match align {
            TextAlign::Left => x,
            TextAlign::Right => x + w - box_w,
            TextAlign::Center => x - (box_w - w) * 0.5,
        };
        let line_left = match align {
            TextAlign::Left => x,
            TextAlign::Right => x + (w - lw).max(0.0),
            TextAlign::Center => x + ((w - lw) * 0.5).max(0.0),
        };
        let (clip_y, clip_h, text_y, text_h) = if count == 1 {
            (dy + 1.0, (line_h - 2.0).max(1.0), dy, line_h)
        } else {
            (dy - 2.0, line_h + 4.0, dy - 2.0, line_h + 4.0)
        };
        r.push_rect_clip(line_left, clip_y, sub_lit, clip_h);
        r.draw_text(
            line,
            draw_x,
            text_y,
            box_w,
            text_h,
            family,
            sz,
            weight,
            color,
            align,
            crisp,
        );
        r.pop_rect_clip();
    }
}

fn restyle_wrapped_block(
    r: &mut NativeRenderer,
    mut block: WrappedBlock,
    max_fit_w: f32,
    family: &str,
    render_size: f32,
    render_weight: u16,
) -> WrappedBlock {
    if block.lines.is_empty() {
        return block;
    }
    let max_fit = max_fit_w.max(20.0);
    let mut widths = Vec::with_capacity(block.lines.len());
    let mut widest = 0.0f32;
    for line in &block.lines {
        let pw = r
            .measure_text_width(line, family, render_size, render_weight)
            .ceil();
        if pw > widest {
            widest = pw;
        }
        widths.push(pw);
    }
    let fit_sz = if widest > max_fit - 2.0 && widest > 1.0 {
        (render_size * ((max_fit - 2.0) / widest)).clamp(9.0, render_size)
    } else {
        render_size
    };
    if (fit_sz - render_size).abs() > 0.05 {
        for (line, slot) in block.lines.iter().zip(widths.iter_mut()) {
            *slot = r
                .measure_text_width(line, family, fit_sz, render_weight)
                .ceil();
        }
    }
    block.widths = widths;
    block.fit_sz = fit_sz;
    block
}

#[allow(clippy::too_many_arguments)]
fn wrap_lyric_to_block_with_layout(
    r: &mut NativeRenderer,
    text: &str,
    max_w: f32,
    family: &str,
    layout_size: f32,
    layout_weight: u16,
    render_size: f32,
    render_weight: u16,
    align: TextAlign,
) -> WrappedBlock {
    if text.trim().is_empty() || max_w <= 2.0 {
        return WrappedBlock::default();
    }
    let max_fit = max_w.max(20.0);
    let (parts, count) = wrap_lyric_for_align(
        r,
        text,
        (max_fit - 2.0).max(20.0),
        family,
        layout_size,
        layout_weight,
        align,
    );
    if count == 0 {
        return WrappedBlock::default();
    }
    let block = WrappedBlock {
        lines: parts.iter().take(count).map(|s| (*s).to_string()).collect(),
        widths: Vec::new(),
        fit_sz: render_size,
    };
    restyle_wrapped_block(r, block, max_fit, family, render_size, render_weight)
}

fn wrap_lyric_to_block(
    r: &mut NativeRenderer,
    text: &str,
    max_w: f32,
    family: &str,
    size: f32,
    weight: u16,
    align: TextAlign,
) -> WrappedBlock {
    wrap_lyric_to_block_with_layout(r, text, max_w, family, size, weight, size, weight, align)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MagneticSnapResult {
    pub left: f32,
    pub top: f32,
    pub preset: Option<&'static str>,
}

/// Magnetically snaps a dragged capsule `(left, top, w, h)` in monitor-relative DIPs to canonical
/// anchor points (top-center, top-left, top-right, taskbar-left, bottom work-area/center/edges)
/// whenever within `threshold` DIPs.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn compute_magnetic_snap(
    left: f32,
    top: f32,
    w: f32,
    h: f32,
    mon_w: f32,
    mon_h: f32,
    work_bottom: f32,
    notch_mode: bool,
    threshold: f32,
) -> MagneticSnapResult {
    let left_edge = 12.0f32;
    let center_x = ((mon_w - w) * 0.5).max(4.0);
    let right_edge = (mon_w - w - 12.0).max(4.0);

    let h_targets: [(u8, f32); 3] = [(0, left_edge), (1, center_x), (2, right_edge)];
    let mut best_h: Option<(u8, f32, f32)> = None;
    for (idx, tx) in h_targets {
        let d = (left - tx).abs();
        if d <= threshold && best_h.is_none_or(|(_, _, bd)| d < bd) {
            best_h = Some((idx, tx, d));
        }
    }

    let top_edge = if notch_mode { 0.0f32 } else { 10.0f32 };
    let tb_h = (mon_h - work_bottom).max(48.0);
    let tb_top = (mon_h - tb_h).max(0.0);
    let tb_pill_top = (tb_top + (tb_h - h) * 0.5).clamp(4.0, (mon_h - h - 2.0).max(4.0));
    let work_pill_top = (work_bottom - h - 8.0).clamp(4.0, (mon_h - h - 4.0).max(4.0));

    let v_targets: [(u8, f32); 3] = [(0, top_edge), (1, tb_pill_top), (2, work_pill_top)];
    let mut best_v: Option<(u8, f32, f32)> = None;
    for (idx, ty) in v_targets {
        let d = (top - ty).abs();
        if d <= threshold && best_v.is_none_or(|(_, _, bd)| d < bd) {
            best_v = Some((idx, ty, d));
        }
    }

    let snapped_left = best_h.map(|(_, tx, _)| tx).unwrap_or(left);
    let snapped_top = best_v.map(|(_, ty, _)| ty).unwrap_or(top);
    let preset = match (best_h.map(|x| x.0), best_v.map(|y| y.0)) {
        (Some(1), Some(0)) => Some("top-center"),
        (Some(0), Some(0)) => Some("top-left"),
        (Some(2), Some(0)) => Some("top-right"),
        (Some(0), Some(1)) => Some("taskbar-left"),
        _ => None,
    };

    MagneticSnapResult {
        left: snapped_left,
        top: snapped_top,
        preset,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingsSearchHit {
    pub id: &'static str,
    pub tab: StudioTab,
    pub scroll_y: f32,
    pub title: &'static str,
    pub subtitle: &'static str,
}

struct SettingsCatalogItem {
    id: &'static str,
    tab: StudioTab,
    scroll_y: f32,
    title: fn(&i18n::Strings) -> &'static str,
    subtitle: fn(&i18n::Strings) -> &'static str,
    keywords: &'static str,
}

const SETTINGS_CATALOG: &[SettingsCatalogItem] = &[
    // Engine tab
    SettingsCatalogItem {
        id: "target_fps",
        tab: StudioTab::Engine,
        scroll_y: 0.0,
        title: |t| t.target_fps_title,
        subtitle: |t| t.vsync_sub,
        keywords: "fps hz refresh rate tan so quet khung hinh",
    },
    SettingsCatalogItem {
        id: "ram_mode",
        tab: StudioTab::Engine,
        scroll_y: 60.0,
        title: |t| t.ram_mode_title,
        subtitle: |t| t.ram_mode_sub,
        keywords: "ram memory trim bo nho ultra low balanced perf",
    },
    SettingsCatalogItem {
        id: "anim_speed",
        tab: StudioTab::Engine,
        scroll_y: 120.0,
        title: |t| t.anim_speed_title,
        subtitle: |t| t.vsync_sub,
        keywords: "animation speed spring toc do hoat anh lo xo",
    },
    SettingsCatalogItem {
        id: "vsync",
        tab: StudioTab::Engine,
        scroll_y: 180.0,
        title: |t| t.vsync_title,
        subtitle: |t| t.vsync_sub,
        keywords: "vsync uncap reduce motion fps overlay",
    },
    SettingsCatalogItem {
        id: "font_render",
        tab: StudioTab::Engine,
        scroll_y: 240.0,
        title: |t| t.font_render_title,
        subtitle: |t| t.font_render_sub,
        keywords: "font sharpness crisp smooth directwrite chu net",
    },
    SettingsCatalogItem {
        id: "font_family",
        tab: StudioTab::Engine,
        scroll_y: 300.0,
        title: |t| t.font_family_title,
        subtitle: |t| t.font_family_sub,
        keywords: "font family kieu chu typeface",
    },
    SettingsCatalogItem {
        id: "font_scale",
        tab: StudioTab::Engine,
        scroll_y: 360.0,
        title: |t| t.font_scale_title,
        subtitle: |t| t.font_render_sub,
        keywords: "font scale size co chu phong to",
    },
    SettingsCatalogItem {
        id: "font_weight",
        tab: StudioTab::Engine,
        scroll_y: 420.0,
        title: |t| t.font_weight_title,
        subtitle: |t| t.font_render_sub,
        keywords: "font weight bold stroke do day net chu",
    },
    // Glass tab
    SettingsCatalogItem {
        id: "island_shape",
        tab: StudioTab::Glass,
        scroll_y: 0.0,
        title: |t| t.island_shape_title,
        subtitle: |t| t.island_shape_sub,
        keywords: "notch tai tho pill shape kieu dang dao bezel macos",
    },
    SettingsCatalogItem {
        id: "glass_preset",
        tab: StudioTab::Glass,
        scroll_y: 48.0,
        title: |t| t.tab_glass,
        subtitle: |t| t.glass_opacity_title,
        keywords: "glass liquid crystal frosted smoked kinh mo preset",
    },
    SettingsCatalogItem {
        id: "zodiac",
        tab: StudioTab::Glass,
        scroll_y: 110.0,
        title: |t| t.zodiac_title,
        subtitle: |t| t.glass_color_section,
        keywords: "zodiac horoscope star sign constellation astrology cung hoang dao chom sao tu vi \
                   aries taurus gemini cancer leo virgo libra scorpio sagittarius capricorn aquarius pisces \
                   bach duong kim nguu song tu cu giai su tu xu nu thien binh bo cap nhan ma ma ket bao binh song ngu",
    },
    SettingsCatalogItem {
        id: "glass_opacity",
        tab: StudioTab::Glass,
        scroll_y: 184.0,
        title: |t| t.glass_opacity_title,
        subtitle: |t| t.tab_glass,
        keywords: "opacity transparency trong suot kinh",
    },
    SettingsCatalogItem {
        id: "specular",
        tab: StudioTab::Glass,
        scroll_y: 240.0,
        title: |t| t.specular_title,
        subtitle: |t| t.tab_glass,
        keywords: "specular rim border highlight vien bong",
    },
    SettingsCatalogItem {
        id: "shadow",
        tab: StudioTab::Glass,
        scroll_y: 296.0,
        title: |t| t.shadow_title,
        subtitle: |t| t.tab_glass,
        keywords: "shadow drop blur bong do",
    },
    SettingsCatalogItem {
        id: "ambient_glow",
        tab: StudioTab::Glass,
        scroll_y: 352.0,
        title: |t| t.ambient_title,
        subtitle: |t| t.ambient_sub,
        keywords: "ambient glow album art color anh nen bia nhac",
    },
    SettingsCatalogItem {
        id: "title_marquee",
        tab: StudioTab::Glass,
        scroll_y: 408.0,
        title: |t| t.title_marquee_title,
        subtitle: |t| t.title_marquee_sub,
        keywords: "marquee scroll title song chay chu ten bai hat",
    },
    SettingsCatalogItem {
        id: "app_badge",
        tab: StudioTab::Glass,
        scroll_y: 464.0,
        title: |t| t.show_app_badge_title,
        subtitle: |t| t.show_app_badge_sub,
        keywords: "app badge source chrome spotify nhan ung dung",
    },
    SettingsCatalogItem {
        id: "accent_color",
        tab: StudioTab::Glass,
        scroll_y: 520.0,
        title: |t| t.accent_title,
        subtitle: |t| t.accent_sub,
        keywords: "accent color theme mau chu dao",
    },
    SettingsCatalogItem {
        id: "visualizer_style",
        tab: StudioTab::Glass,
        scroll_y: 472.0,
        title: |t| t.viz_style_title,
        subtitle: |t| t.viz_style_sub,
        keywords: "visualizer eq bars pulse spectrum song nhac am thanh",
    },
    SettingsCatalogItem {
        id: "progress_style",
        tab: StudioTab::Glass,
        scroll_y: 528.0,
        title: |t| t.progress_style_title,
        subtitle: |t| t.progress_style_sub,
        keywords: "progress bar wavy slim thanh tien trinh gon song",
    },
    // Island tab
    SettingsCatalogItem {
        id: "dock_position",
        tab: StudioTab::Island,
        scroll_y: 194.0,
        title: |t| t.align_title,
        subtitle: |t| t.align_sub,
        keywords: "position dock align taskbar top left right center vi tri",
    },
    SettingsCatalogItem {
        id: "hover_open",
        tab: StudioTab::Island,
        scroll_y: 250.0,
        title: |t| t.hover_open_title,
        subtitle: |t| t.hover_open_sub,
        keywords: "hover open expand re chuot tu mo",
    },
    SettingsCatalogItem {
        id: "instant_collapse",
        tab: StudioTab::Island,
        scroll_y: 358.0,
        title: |t| t.instant_collapse_title,
        subtitle: |t| t.instant_collapse_sub,
        keywords: "collapse thu gon ngay instant auto",
    },
    SettingsCatalogItem {
        id: "island_scale",
        tab: StudioTab::Island,
        scroll_y: 462.0,
        title: |t| t.scale_title,
        subtitle: |t| t.tab_island,
        keywords: "scale zoom size kich thuoc dao",
    },
    SettingsCatalogItem {
        id: "lyrics",
        tab: StudioTab::Island,
        scroll_y: 518.0,
        title: |t| t.lyrics_title,
        subtitle: |t| t.lyrics_sub,
        keywords: "lyrics loi bai hat karaoke sync offset bluetooth font",
    },
    SettingsCatalogItem {
        id: "spotify_auth",
        tab: StudioTab::Island,
        scroll_y: 974.0,
        title: |t| t.spotify_auth_title,
        subtitle: |t| t.spotify_connect,
        keywords: "spotify login auth client id premium dang nhap",
    },
    SettingsCatalogItem {
        id: "web_browse",
        tab: StudioTab::Island,
        scroll_y: 1104.0,
        title: |t| t.web_browse_title,
        subtitle: |t| t.web_browse_sub,
        keywords: "web browse tiktok facebook threads shorts luot web",
    },
    SettingsCatalogItem {
        id: "clock",
        tab: StudioTab::Island,
        scroll_y: 1158.0,
        title: |t| t.clock_title,
        subtitle: |t| t.clock_sub,
        keywords: "clock time 24h dong ho gio",
    },
    SettingsCatalogItem {
        id: "telemetry",
        tab: StudioTab::Island,
        scroll_y: 1212.0,
        title: |t| t.sys_stats_title,
        subtitle: |t| t.sys_stats_sub,
        keywords: "telemetry cpu ram gpu temp temperature thong so hieu nang nhiet do",
    },
    SettingsCatalogItem {
        id: "pages",
        tab: StudioTab::Island,
        scroll_y: 0.0,
        title: |t| t.pages_title,
        subtitle: |t| t.pages_sub,
        keywords: "pages tabs panel pannel bat tat show hide music volume mixer timer files trang an hien nhac am luong tien ich hen gio khay hieu nang control center brightness wifi bluetooth power saver trung tam dieu khien do sang",
    },
    SettingsCatalogItem {
        id: "toolbar_buttons",
        tab: StudioTab::Island,
        scroll_y: 1374.0,
        title: |t| t.toolbar_btns_title,
        subtitle: |t| t.toolbar_btns_sub,
        keywords: "toolbar buttons bell pin lock audio search nut cong cu",
    },
    SettingsCatalogItem {
        id: "battery",
        tab: StudioTab::Island,
        scroll_y: 1482.0,
        title: |t| t.battery_title,
        subtitle: |t| t.battery_sub,
        keywords: "battery pin laptop sac",
    },
    SettingsCatalogItem {
        id: "privacy_dots",
        tab: StudioTab::Island,
        scroll_y: 1536.0,
        title: |t| t.privacy_dots_title,
        subtitle: |t| t.privacy_dots_sub,
        keywords: "privacy dot camera mic orange green cham cam xanh rieng tu",
    },
    SettingsCatalogItem {
        id: "notifications",
        tab: StudioTab::Island,
        scroll_y: 1590.0,
        title: |t| t.notif_title,
        subtitle: |t| t.notif_sub,
        keywords: "notification popup banner thong bao messenger facebook",
    },
    SettingsCatalogItem {
        id: "fullscreen_hide",
        tab: StudioTab::Island,
        scroll_y: 1698.0,
        title: |t| t.fullscreen_hide_title,
        subtitle: |t| t.fullscreen_hide_sub,
        keywords: "fullscreen game video toan man hinh tu an",
    },
    SettingsCatalogItem {
        id: "ctrl_pass",
        tab: StudioTab::Island,
        scroll_y: 1752.0,
        title: |t| t.ctrl_pass_title,
        subtitle: |t| t.ctrl_pass_sub,
        keywords: "ctrl click through passthrough bam xuyen",
    },
    SettingsCatalogItem {
        id: "auto_hide_edge",
        tab: StudioTab::Island,
        scroll_y: 1806.0,
        title: |t| t.auto_hide_edge_title,
        subtitle: |t| t.auto_hide_edge_sub,
        keywords: "auto hide edge tuck tab strip dodge an mep sat vien ne tab",
    },
    SettingsCatalogItem {
        id: "keep_expanded",
        tab: StudioTab::Island,
        scroll_y: 1914.0,
        title: |t| t.keep_expanded_title,
        subtitle: |t| t.keep_expanded_sub,
        keywords: "keep expanded pin giu mo rong ghim",
    },
    SettingsCatalogItem {
        id: "magnetic_snap",
        tab: StudioTab::Island,
        scroll_y: 1968.0,
        title: |t| t.magnetic_snap_title,
        subtitle: |t| t.magnetic_snap_sub,
        keywords: "magnetic snap drag hut canh giua keo tha",
    },
    SettingsCatalogItem {
        id: "sys_huds",
        tab: StudioTab::Island,
        scroll_y: 2022.0,
        title: |t| t.sys_huds_title,
        subtitle: |t| t.sys_huds_sub,
        keywords: "system hud caps lock brightness bluetooth usb he thong",
    },
    SettingsCatalogItem {
        id: "weather",
        tab: StudioTab::Island,
        scroll_y: 2076.0,
        title: |t| t.weather_city_title,
        subtitle: |t| t.weather_city_sub,
        keywords: "weather city fahrenheit celsius thoi tiet thanh pho nhiet do",
    },
    SettingsCatalogItem {
        id: "ghost_mode",
        tab: StudioTab::Island,
        scroll_y: 2184.0,
        title: |t| t.ghost_mode_title,
        subtitle: |t| t.ghost_mode_sub,
        keywords: "ghost mode capture obs discord screen share an danh",
    },
    SettingsCatalogItem {
        id: "startup",
        tab: StudioTab::Island,
        scroll_y: 2238.0,
        title: |t| t.startup_title,
        subtitle: |t| t.startup_sub,
        keywords: "startup boot windows khoi dong cung",
    },
    #[cfg(target_os = "windows")]
    SettingsCatalogItem {
        id: "admin_startup",
        tab: StudioTab::Island,
        scroll_y: 2292.0,
        title: |t| t.admin_startup_title,
        subtitle: |t| t.admin_startup_sub,
        keywords: "admin administrator quyen quan tri startup boot khoi dong uac",
    },
    SettingsCatalogItem {
        id: "reset",
        tab: StudioTab::Island,
        scroll_y: 2348.0,
        title: |t| t.reset_title,
        subtitle: |t| t.reset_sub,
        keywords: "reset default restore khoi phuc mac dinh dat lai",
    },
];

/// Folds Unicode text (including full Vietnamese diacritics and đ/Đ) into lowercase ASCII
/// for fast, zero-dependency, diacritic-insensitive multilingual search.
pub fn fold_search_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = match ch {
            'á' | 'à' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ấ' | 'ầ'
            | 'ẩ' | 'ẫ' | 'ậ' | 'Á' | 'À' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ắ' | 'Ằ' | 'Ẳ' | 'Ẵ' | 'Ặ'
            | 'Â' | 'Ấ' | 'Ầ' | 'Ẩ' | 'Ẫ' | 'Ậ' => 'a',
            'é' | 'è' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' | 'É' | 'È' | 'Ẻ'
            | 'Ẽ' | 'Ẹ' | 'Ê' | 'Ế' | 'Ề' | 'Ể' | 'Ễ' | 'Ệ' => 'e',
            'í' | 'ì' | 'ỉ' | 'ĩ' | 'ị' | 'Í' | 'Ì' | 'Ỉ' | 'Ĩ' | 'Ị' => 'i',
            'ó' | 'ò' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ớ' | 'ờ'
            | 'ở' | 'ỡ' | 'ợ' | 'Ó' | 'Ò' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ố' | 'Ồ' | 'Ổ' | 'Ỗ' | 'Ộ'
            | 'Ơ' | 'Ớ' | 'Ờ' | 'Ở' | 'Ỡ' | 'Ợ' => 'o',
            'ú' | 'ù' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' | 'Ú' | 'Ù' | 'Ủ'
            | 'Ũ' | 'Ụ' | 'Ư' | 'Ứ' | 'Ừ' | 'Ử' | 'Ữ' | 'Ự' => 'u',
            'ý' | 'ỳ' | 'ỷ' | 'ỹ' | 'ỵ' | 'Ý' | 'Ỳ' | 'Ỷ' | 'Ỹ' | 'Ỵ' => 'y',
            'đ' | 'Đ' => 'd',
            c => c.to_ascii_lowercase(),
        };
        out.push(mapped);
    }
    out
}

/// Searches all Settings Studio entries across tabs in both English and Vietnamese
/// (diacritic-insensitive), requiring all whitespace-separated query tokens to match.
pub fn search_settings_catalog(query: &str, lang: Lang) -> Vec<SettingsSearchHit> {
    let folded_q = fold_search_text(query.trim());
    let tokens: Vec<&str> = folded_q.split_whitespace().collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let tr_cur = i18n::tr(lang);
    let tr_en = i18n::tr(Lang::En);
    let tr_vi = i18n::tr(Lang::Vi);
    let mut hits = Vec::new();
    for item in SETTINGS_CATALOG {
        let title_cur = (item.title)(tr_cur);
        let sub_cur = (item.subtitle)(tr_cur);
        let haystack = fold_search_text(&format!(
            "{} {} {} {} {}",
            (item.title)(tr_en),
            (item.subtitle)(tr_en),
            (item.title)(tr_vi),
            (item.subtitle)(tr_vi),
            item.keywords
        ));
        if tokens.iter().all(|tok| haystack.contains(tok)) {
            hits.push(SettingsSearchHit {
                id: item.id,
                tab: item.tab,
                scroll_y: item.scroll_y,
                title: title_cur,
                subtitle: sub_cur,
            });
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_survives_an_update_that_comes_before_it_is_drawn() {
        let hw = HardwareProfile {
            detected_refresh_hz: 144,
            effective_fps_target: 144,
            effective_hit_test_hz: 60,
            cpu_cores: 8,
            total_ram_gb: 16.0,
            app_ram_mb: 12.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        let song = MediaInfo {
            title: "Song".to_string(),
            thumbnail_id: 3,
            ..MediaInfo::default()
        };
        ui.on_media_update(MediaInfo {
            thumbnail_bytes: Some(std::sync::Arc::new(vec![1])),
            ..song.clone()
        });
        ui.on_media_update(song.clone());
        assert!(ui.media.thumbnail_bytes.is_some());
        ui.on_media_update(MediaInfo {
            title: "Next".to_string(),
            thumbnail_id: 0,
            ..song
        });
        assert!(ui.media.thumbnail_bytes.is_none());
    }

    #[test]
    fn show_fps_overlay_does_not_force_continuous_idle_animation() {
        let cfg = AppConfig {
            show_fps_overlay: true,
            dock_position: "taskbar-left".to_string(),
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 144,
            effective_fps_target: 144,
            effective_hit_test_hz: 60,
            cpu_cores: 8,
            total_ram_gb: 16.0,
            app_ram_mb: 12.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.set_anchor(true, 0);
        // Settle springs onto target dimensions
        let (tw, th, tr) = ui.target_size();
        ui.cur_w = tw;
        ui.cur_h = th;
        ui.cur_r = tr;
        ui.cur_x = ui.target_x(tw);
        assert!(
            !ui.is_animating(),
            "show_fps_overlay must observe real FPS without spinning the render loop while idle"
        );
        // When live_fps is still non-zero after an animation finishes, schedule a one-shot reset wake
        ui.live_fps = 120;
        assert!(
            ui.next_deadline_us().is_some(),
            "non-zero live_fps should schedule a single one-shot reset deadline"
        );
        ui.live_fps = 0;
        assert!(
            ui.next_deadline_us().is_none(),
            "once live_fps resets to 0 while idle, main loop must sleep infinitely at 0% CPU"
        );
    }

    #[test]
    fn bluetooth_auto_lyrics_offset_switches_automatically() {
        let cfg = AppConfig {
            lyrics_offset_secs: -0.1,
            lyrics_bt_offset_secs: 0.25,
            auto_bt_lyrics_offset: true,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.audio_devices = vec![
            AudioDevice {
                id: "wired".to_string(),
                name: "Speakers (Realtek)".to_string(),
                is_default: true,
                is_headphone: false,
                is_bluetooth: false,
            },
            AudioDevice {
                id: "bt".to_string(),
                name: "AirPods Pro Stereo".to_string(),
                is_default: false,
                is_headphone: true,
                is_bluetooth: true,
            },
        ];
        assert!((ui.effective_lyrics_offset() - (-0.1)).abs() < 1e-4);

        ui.audio_devices[0].is_default = false;
        ui.audio_devices[1].is_default = true;
        assert!((ui.effective_lyrics_offset() - 0.25).abs() < 1e-4);

        ui.config.auto_bt_lyrics_offset = false;
        assert!((ui.effective_lyrics_offset() - (-0.1)).abs() < 1e-4);
    }

    #[test]
    fn notch_mode_flushes_top_edge_to_zero() {
        let cfg = AppConfig {
            island_shape: "notch".to_string(),
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.set_anchor(false, 1);
        assert!(ui.is_notch_mode());
        assert_eq!(ui.capsule_y(38.0), 0.0);
        // Bottom-docked taskbar never clips top edge
        ui.set_anchor(true, 0);
        assert!(!ui.is_notch_mode());
    }

    #[test]
    fn file_shelf_dedups_and_caps_at_twelve() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        let paths: Vec<String> = (0..15).map(|i| format!("C:\\tmp\\file_{i}.txt")).collect();
        let fx = ui.on_files_dropped(paths);
        assert!(!fx.is_empty());
        assert_eq!(ui.config.pinned_files.len(), 12);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Shelf);
        assert!(ui.expanded);
        // Duplicate drop does not add a second copy
        let fx_dup = ui.on_files_dropped(vec!["c:\\tmp\\FILE_14.TXT".to_string()]);
        assert!(fx_dup.is_empty());
        assert_eq!(ui.config.pinned_files.len(), 12);
    }

    #[test]
    fn focus_timer_uses_one_second_deadline_without_gpu_spin() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        let (tw, th, tr) = ui.target_size();
        ui.cur_w = tw;
        ui.cur_h = th;
        ui.cur_r = tr;
        ui.cur_x = ui.target_x(tw);
        ui.focus_running = true;
        ui.focus_last_tick = Instant::now();
        assert!(
            !ui.is_animating(),
            "Pomodoro focus timer must NOT spin GPU frames between 1s ticks"
        );
        let dl = ui.next_deadline_us().expect("1s focus timer deadline");
        assert!(dl <= 1_050_000);
    }

    #[test]
    fn wheel_cycles_expanded_pages_and_controls_volume_when_collapsed() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        // Collapsed pill -> wheel adjusts volume
        let eff_collapsed = ui.on_wheel(120);
        assert!(matches!(
            eff_collapsed.first(),
            Some(UiEffect::AdjustVolume(4))
        ));

        // Expanded Island -> wheel down cycles Media -> ControlCenter -> Widgets -> Focus -> Shelf -> Perf -> Media
        ui.expanded = true;
        assert_eq!(ui.expanded_panel, ExpandedPanel::Media);
        assert!(!ui.wants_live_sys_stats());
        let fx_cc = ui.on_wheel(-120);
        assert!(matches!(fx_cc.first(), Some(UiEffect::RefreshControlCenter)));
        assert_eq!(ui.expanded_panel, ExpandedPanel::ControlCenter);
        let fx_mix = ui.on_wheel(-120);
        assert!(matches!(fx_mix.first(), Some(UiEffect::RefreshMixer)));
        assert_eq!(ui.expanded_panel, ExpandedPanel::Mixer);
        let fx_wx = ui.on_wheel(-120);
        assert!(matches!(fx_wx.first(), Some(UiEffect::RefreshWeather { force: false })));
        assert_eq!(ui.expanded_panel, ExpandedPanel::Widgets);
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Focus);
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Shelf);
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Perf);
        assert!(ui.wants_live_sys_stats());
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Media);
        assert!(!ui.wants_live_sys_stats());
        // Wheel up cycles backwards
        assert!(ui.on_wheel(120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Perf);

        // Disabling Control Center skips it in page cycling
        ui.config.show_control_center = false;
        ui.expanded_panel = ExpandedPanel::Media;
        ui.on_wheel(-120);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Mixer);
        let fx_wx2 = ui.on_wheel(-120);
        assert!(matches!(fx_wx2.first(), Some(UiEffect::RefreshWeather { force: false })));
        assert_eq!(ui.expanded_panel, ExpandedPanel::Widgets);
    }

    #[test]
    fn telemetry_segments_format_paired_and_omit_unavailable_temps() {
        let mut cfg = AppConfig {
            show_sys_stats: true,
            telemetry_cpu_pct: true,
            telemetry_cpu_temp: true,
            telemetry_ram_pct: true,
            telemetry_gpu_pct: true,
            telemetry_gpu_temp: true,
            telemetry_show_prefix: false,
            telemetry_temp_hot_only: false,
            ..Default::default()
        };
        let stats = SystemStats {
            cpu_percent: 61,
            cpu_temp_c: Some(58),
            ram_percent: 76,
            gpu_percent: Some(34),
            gpu_temp_c: Some(52),
            ..Default::default()
        };
        let joined = |segs: &[TelemetrySeg]| -> String {
            segs.iter().map(|s| s.text.as_str()).collect::<String>()
        };
        let segs = build_telemetry_segments(&cfg, &stats);
        assert_eq!(joined(&segs), "61%/58\u{00B0} \u{00B7} 76% \u{00B7} 34%/52\u{00B0}");

        // Prefix mode
        cfg.telemetry_show_prefix = true;
        assert_eq!(
            joined(&build_telemetry_segments(&cfg, &stats)),
            "C 61%/58\u{00B0} \u{00B7} R 76% \u{00B7} G 34%/52\u{00B0}"
        );

        // Hot-only filter hides temps <= 70 and shows warm/hot tones above 70
        cfg.telemetry_show_prefix = false;
        cfg.telemetry_temp_hot_only = true;
        assert_eq!(
            joined(&build_telemetry_segments(&cfg, &stats)),
            "61% \u{00B7} 76% \u{00B7} 34%"
        );
        let hot_stats = SystemStats {
            cpu_percent: 90,
            cpu_temp_c: Some(84),
            ram_percent: 50,
            gpu_percent: Some(70),
            gpu_temp_c: Some(72),
            ..Default::default()
        };
        let hot_segs = build_telemetry_segments(&cfg, &hot_stats);
        assert_eq!(
            joined(&hot_segs),
            "90%/84\u{00B0} \u{00B7} 50% \u{00B7} 70%/72\u{00B0}"
        );
        assert_eq!(hot_segs[2].tone, TelemetryTone::Hot);
        assert_eq!(hot_segs[8].tone, TelemetryTone::Warm);

        // Unavailable CPU temp is omitted cleanly instead of rendering 0 or N/A
        cfg.telemetry_temp_hot_only = false;
        let no_cpu_temp = SystemStats {
            cpu_percent: 42,
            cpu_temp_c: None,
            ram_percent: 60,
            gpu_percent: None,
            gpu_temp_c: None,
            ..Default::default()
        };
        assert_eq!(
            joined(&build_telemetry_segments(&cfg, &no_cpu_temp)),
            "42% \u{00B7} 60%"
        );
    }

    #[test]
    fn telemetry_sensor_mask_suspends_when_off_and_queries_all_in_perf() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        assert_eq!(ui.telemetry_sensor_mask(), 0);
        ui.config.show_sys_stats = true;
        assert_eq!(
            ui.telemetry_sensor_mask(),
            crate::telemetry::BIT_CPU_PCT | crate::telemetry::BIT_RAM_PCT
        );
        ui.config.telemetry_cpu_pct = false;
        ui.config.telemetry_ram_pct = false;
        assert_eq!(ui.telemetry_sensor_mask(), 0);
        ui.expanded = true;
        ui.expanded_panel = ExpandedPanel::Perf;
        assert_eq!(ui.telemetry_sensor_mask(), crate::telemetry::MASK_ALL);
    }

    #[test]
    fn control_center_brightness_slider_and_toggles_emit_effects() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.on_control_center_update(crate::control_center::ControlCenterState {
            brightness: 40,
            brightness_supported: true,
            wifi_available: true,
            wifi_on: true,
            wifi_busy: false,
            bluetooth_available: true,
            bluetooth_on: false,
            bluetooth_busy: false,
            wifi_name: None,
            bluetooth_name: None,
            power_saver_on: false,
            power_mode_supported: true,
            loaded: true,
        });
        let mut fx = Vec::new();
        ui.apply_slider_pos(
            SliderId::Brightness,
            RectF {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 16.0,
            },
            0.0,
            100.0,
            75.0,
            &mut fx,
            true,
        );
        assert_eq!(ui.control_center.brightness, 75);
        assert!(matches!(fx.as_slice(), [UiEffect::SetBrightness(75)]));
    }

    #[test]
    fn toolbar_button_toggles_flip_config_and_save() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        let btns = [
            ToolbarButton::Bell,
            ToolbarButton::Pin,
            ToolbarButton::Lock,
            ToolbarButton::ControlCenter,
            ToolbarButton::Audio,
            ToolbarButton::Search,
        ];
        for (i, btn) in btns.iter().enumerate() {
            ui.widgets.push(HitItem {
                rect: RectF {
                    x: i as f32 * 30.0,
                    y: 0.0,
                    w: 24.0,
                    h: 24.0,
                },
                action: WidgetAction::ToggleToolbarButton(*btn),
            });
            let (fx, _) = ui.on_mouse_down(i as f32 * 30.0 + 10.0, 10.0);
            assert!(fx.iter().any(|e| matches!(e, UiEffect::SaveConfig)));
        }
        assert!(!ui.config.toolbar_show_bell);
        assert!(!ui.config.toolbar_show_pin);
        assert!(!ui.config.toolbar_show_lock);
        assert!(!ui.config.toolbar_show_cc);
        assert!(!ui.config.toolbar_show_audio);
        assert!(!ui.config.toolbar_show_search);
    }

    #[test]
    fn per_song_lyric_offset_keys_by_youtube_video_id_and_adds_to_base() {
        let cfg = AppConfig {
            lyrics_offset_secs: 0.2,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.media.title = "Nếu Những Tiếc Nuối".to_string();
        ui.media.artist = "Vũ.".to_string();
        ui.media.browser_tab_hint = Some(crate::notifications::BrowserTabHint {
            hwnd: 0,
            tab_index: Some(0),
            tab_title: "Nếu Những Tiếc Nuối - YouTube Music".to_string(),
            video_id: Some("e5Td3zrVdX4".to_string()),
            is_spotify_web: false,
        });
        assert_eq!(
            ui.active_song_offset_key().as_deref(),
            Some("yt:e5Td3zrVdX4")
        );
        ui.config
            .song_lyrics_offsets
            .insert("yt:e5Td3zrVdX4".to_string(), -12.0);
        assert!((ui.effective_lyrics_offset() - (-11.8)).abs() < 1e-4);

        // Switching to the Official Audio cut (different videoId) uses its own 0.0s per-song offset!
        ui.media.browser_tab_hint.as_mut().unwrap().video_id = Some("AAAAAAAAAAA".to_string());
        assert!((ui.effective_lyrics_offset() - 0.2).abs() < 1e-4);
    }

    #[test]
    fn file_drop_shelf_height_stays_above_render_threshold_and_auto_collapses_unhovered() {
        let cfg = AppConfig {
            scale: 0.85,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw.clone());
        let fx = ui.on_files_dropped(vec!["C:\\tmp\\report.pdf".to_string()]);
        assert!(!fx.is_empty());
        assert!(ui.expanded);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Shelf);
        assert!(ui.collapse_at.is_some()); // unhovered drop schedules graceful collapse
        let (_tw, th, _tr) = ui.target_size();
        assert!(th > 90.0 * 0.85 + 20.0);

        // Empty/whitespace drop does not trap the pill expanded
        let mut ui2 = UiState::new(AppConfig::default(), hw);
        assert!(ui2.on_files_dropped(vec!["   ".to_string()]).is_empty());
        assert!(!ui2.expanded);
    }

    #[test]
    fn auto_hide_edge_tucks_to_slim_lip_and_widens_hover_trigger() {
        let cfg = AppConfig {
            auto_hide_edge: true,
            auto_hide_edge_mode: "always".to_string(),
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.set_anchor(false, 1);
        assert!(ui.is_edge_tucked());
        let (tw, th, _tr) = ui.target_size();
        assert!((th - 4.5).abs() < 0.01);
        ui.capsule_rect = RectF {
            x: ui.target_x(tw),
            y: ui.capsule_y(th),
            w: tw,
            h: th,
        };
        assert!(ui.capsule_rect.y <= 2.5);
        let hit = ui.hover_hit_rect();
        assert!(hit.y <= 0.1 && hit.h >= 14.0 && hit.w >= 140.0);

        ui.media.has_session = true;
        ui.on_hover_enter();
        // With hover_open_delay_ms > 0, Island stays tucked until expanded (skipping compact pill)
        assert!(ui.is_edge_tucked());
        ui.expanded = true;
        assert!(!ui.is_edge_tucked());
        // Once revealed (e.g. expanded at y=12, h=164), top-edge cursor (y=4) MUST stay inside hover_hit_rect
        // so holding the cursor at the top monitor bezel never oscillates open/closed!
        ui.capsule_rect = RectF {
            x: ui.target_x(210.0),
            y: 12.0,
            w: 210.0,
            h: 36.0,
        };
        let revealed_hit = ui.hover_hit_rect();
        assert!(revealed_hit.y <= 0.1);
        assert!(revealed_hit.contains(ui.capsule_rect.x + 105.0, 4.0));
        assert!(revealed_hit.contains(ui.capsule_rect.x + 105.0, 30.0));
        assert!(!revealed_hit.contains(ui.capsule_rect.x + 105.0, 56.0));
    }

    #[test]
    fn media_buttons_clear_the_seek_bar_at_every_scale() {
        for pct in 85..=125 {
            let s = pct as f32 / 100.0;
            // Seek row is 20px tall from 86*s; the play button has a 17px radius.
            let gap = UiState::media_ctrl_off(s) - 17.0 - (86.0 * s + 10.0);
            assert!(gap >= 16.5, "scale {s}: gap {gap}");
        }
    }

    #[test]
    fn lyric_rows_start_a_transition_where_they_rested() {
        // Advancing one line: the old active/next rows become the new previous/active rows.
        let (small, tall, big) = (16.5, 28.0, 19.5);
        let rest_before = lyric_row_centers([small, big, tall], 80.0, 124.0, small, 1.0);
        let rest_after = lyric_row_centers([small, big, small], 80.0, 124.0, small, 1.0);
        for c in [rest_before, rest_after] {
            assert!(c[0] < c[1] && c[1] < c[2]);
            assert!(c[0] - small * 0.5 >= 80.0 && c[2] + tall * 0.5 <= 80.0 + 124.0);
        }
        let step = rest_before[1] - rest_after[0];
        assert!(step > small + 5.0, "rows travel a full row, not a fixed nudge: {step}");
        // The end of a transition lands on the pixel row the still text uses.
        let one = WrappedBlock { lines: vec!["a".into()], widths: vec![8.0], fit_sz: 11.0 };
        let (c, h) = lyric_line_box(&one, 0, rest_after[0], small);
        assert!(((c - h * 0.5).fract()).abs() < 1e-3);
    }

    #[test]
    fn lyrics_stage_never_covers_artist_row() {
        for pct in 85..=125 {
            let s = pct as f32 / 100.0;
            let artist_bottom = UiState::media_title_off(s) + MEDIA_ARTIST_DY + MEDIA_ARTIST_H;
            assert!(UiState::lyrics_stage_off(s) >= artist_bottom + 4.0, "scale {s}");
        }
    }

    #[test]
    fn accent_label_is_readable_on_active_pill() {
        let lum = |c: Rgba| {
            let lin = |v: f32| ((v + 0.055) / 1.055).powf(2.4);
            0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
        };
        let pill = lum(Rgba::u8(106, 93, 99, 1.0));
        for hex in ["#9d6bff", "#38bdf8", "#f472b6", "#ff5a3c", "#ffffff"] {
            let label = lum(accent_label(Rgba::from_hex(hex, 1.0)));
            assert!((label + 0.05) / (pill + 0.05) >= 4.5, "{hex}");
        }
    }

    #[test]
    fn auto_hide_edge_skips_idle_rustamic_pill() {
        let cfg = AppConfig {
            auto_hide_edge: true,
            auto_hide_edge_mode: "always".to_string(),
            instant_collapse: true,
            show_clock: false,
            show_battery: false,
            show_sys_stats: false,
            show_media_in_idle: false,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.set_anchor(false, 1);
        // Stays tucked on hover until expanded, even when media is active
        ui.on_hover_enter();
        assert!(ui.is_edge_tucked());
        ui.media.has_session = true;
        assert!(ui.is_edge_tucked());
        ui.media.has_session = false;
        ui.expanded = true;
        assert!(!ui.is_edge_tucked());
        // Collapsing tucks straight back to top edge without lingering on any compact pill
        ui.on_hover_leave();
        assert!(!ui.expanded);
        assert!(ui.is_edge_tucked());

        // When auto_hide_edge is off and nothing is shown in idle, target_size() is a clean circle
        ui.config.auto_hide_edge = false;
        let (cw, ch, cr) = ui.target_size();
        assert!((cw - ch).abs() < 0.01);
        assert!((cr - ch * 0.5).abs() < 0.01);
    }

    #[test]
    fn magnetic_snap_clicks_to_canonical_anchors_and_edges() {
        let top_c = compute_magnetic_snap(855.0, 18.0, 200.0, 36.0, 1920.0, 1080.0, 1032.0, false, 24.0);
        assert_eq!(top_c.preset, Some("top-center"));
        assert!((top_c.left - 860.0).abs() < 0.01);
        assert!((top_c.top - 10.0).abs() < 0.01);

        let tb_l = compute_magnetic_snap(18.0, 1044.0, 200.0, 36.0, 1920.0, 1080.0, 1032.0, false, 24.0);
        assert_eq!(tb_l.preset, Some("taskbar-left"));
        assert!((tb_l.left - 12.0).abs() < 0.01);

        let free = compute_magnetic_snap(420.0, 360.0, 200.0, 36.0, 1920.0, 1080.0, 1032.0, false, 24.0);
        assert_eq!(free.preset, None);
        assert!((free.left - 420.0).abs() < 0.01);
        assert!((free.top - 360.0).abs() < 0.01);
    }

    #[test]
    fn keep_expanded_prevents_auto_collapse_on_leave_and_tick() {
        let cfg = AppConfig {
            keep_expanded: true,
            instant_collapse: true,
            auto_collapse_ms: 500,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        assert!(ui.expanded);
        ui.on_hover_enter();
        ui.on_hover_leave();
        assert!(ui.expanded);
        ui.collapse_at = Some(Instant::now() - std::time::Duration::from_secs(1));
        ui.tick(1.0 / 60.0);
        assert!(ui.expanded);
    }

    #[test]
    fn two_subline_compact_lyric_pill_has_descender_clearance() {
        let cfg = AppConfig {
            show_lyrics: true,
            lyrics_idle_lines: 1,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.media.has_session = true;
        ui.media.is_playing = true;
        ui.media.title = "Song".to_string();
        ui.media.artist = "Artist".to_string();
        ui.lyrics.track_key = "Song|Artist".to_string();
        ui.lyrics.status = LyricStatus::Ready;
        ui.lyrics.lines.push(crate::lyrics::LyricLine {
            time_secs: 1.0,
            text: "Nếu lời nói mày không thể giữ thì còn giá trị gì lời thề?".to_string(),
        });
        ui.lyric_is_real = true;
        ui.lyric_active_sublines = 2;
        let (_w, h, _r) = ui.target_size();
        // 2 * 16.128 + 22.0 = ~54 DIP (ample room for Vietnamese descenders & dot-below diacritics)
        assert!(h >= 52.0, "expected >= 52.0 DIP for 2-subline lyric pill, got {h}");
    }

    #[test]
    fn focus_timer_custom_duration_clamps_and_emits_completion_effect() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.expanded = true;
        ui.expanded_panel = ExpandedPanel::Focus;
        ui.widgets.push(HitItem {
            rect: RectF {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            action: WidgetAction::FocusAdjustMinutes(5),
        });
        let fx = ui.on_mouse_down(5.0, 5.0);
        assert_eq!(ui.focus_total_secs, 30 * 60);
        assert_eq!(ui.config.focus_default_mins, 30);
        assert!(fx.0.iter().any(|e| matches!(e, UiEffect::SaveConfig)));

        // Clamp upper bound at 180 minutes
        ui.widgets.push(HitItem {
            rect: RectF {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            action: WidgetAction::FocusAdjustMinutes(200),
        });
        let _ = ui.on_mouse_down(5.0, 5.0);
        assert_eq!(ui.focus_total_secs, 180 * 60);

        // Completion emits FocusTimerCompleted
        ui.focus_running = true;
        ui.focus_rem_secs = 1;
        ui.focus_last_tick = Instant::now() - std::time::Duration::from_secs(2);
        let tick_fx = ui.tick(0.016);
        assert!(!ui.focus_running);
        assert!(tick_fx
            .iter()
            .any(|e| matches!(e, UiEffect::FocusTimerCompleted)));
    }

    #[test]
    fn second_order_hover_spring_eases_in_softly_and_settles() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        let (w0, h0, r0) = ui.target_size();
        ui.cur_w = w0;
        ui.cur_h = h0;
        ui.cur_r = r0;
        ui.cur_x = ui.target_x(w0);

        // Hovering triggers gentle tactile anticipation swell before full expand
        ui.on_hover_enter();
        let (hw_t, hh_t, _) = ui.target_size();
        assert!(hw_t > w0 && hw_t < w0 + 20.0);
        assert!(hh_t > h0 && hh_t < h0 + 6.0);

        // Expanding uses 2nd-order ease-in: frame 1 at 16ms moves gently (< 12% of total delta)
        ui.expanded = true;
        let (tw, _, _) = ui.target_size();
        let total_dw = (tw - w0).abs();
        let _ = ui.tick(0.016);
        let frame1_dw = (ui.cur_w - w0).abs();
        assert!(
            frame1_dw < total_dw * 0.12,
            "Frame 1 should ease in softly: {frame1_dw} vs {total_dw}"
        );
        assert!(ui.is_spring_moving());

        // Settles cleanly within 1.2s
        for _ in 0..75 {
            let _ = ui.tick(0.016);
        }
        assert!(!ui.is_spring_moving());
    }

    #[test]
    fn settings_auto_collapses_on_hover_leave_unless_editing_or_kept_expanded() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };

        let mut ui = UiState::new(
            AppConfig {
                instant_collapse: true,
                ..Default::default()
            },
            hw.clone(),
        );
        ui.expanded = true;
        ui.settings_open = true;
        ui.on_hover_enter();
        ui.on_hover_leave();
        assert!(!ui.expanded);
        assert!(!ui.settings_open);

        let mut ui_delay = UiState::new(
            AppConfig {
                instant_collapse: false,
                auto_collapse_ms: 200,
                ..Default::default()
            },
            hw.clone(),
        );
        ui_delay.expanded = true;
        ui_delay.settings_open = true;
        ui_delay.on_hover_enter();
        ui_delay.on_hover_leave();
        assert!(ui_delay.expanded);
        assert!(ui_delay.settings_open);
        assert!(ui_delay.collapse_at.is_some());
        ui_delay.collapse_at = Some(Instant::now() - std::time::Duration::from_secs(1));
        let _ = ui_delay.tick(0.016);
        assert!(!ui_delay.expanded);
        assert!(!ui_delay.settings_open);

        let mut ui_edit = UiState::new(
            AppConfig {
                instant_collapse: true,
                ..Default::default()
            },
            hw.clone(),
        );
        ui_edit.expanded = true;
        ui_edit.settings_open = true;
        ui_edit.focused_field = Some(FieldId::FontScale);
        ui_edit.on_hover_enter();
        ui_edit.on_hover_leave();
        assert!(ui_edit.expanded);
        assert!(ui_edit.settings_open);
        let _ = ui_edit.on_char('\x1b');
        assert!(!ui_edit.expanded);
        assert!(!ui_edit.settings_open);

        let mut ui_keep = UiState::new(
            AppConfig {
                keep_expanded: true,
                instant_collapse: true,
                ..Default::default()
            },
            hw.clone(),
        );
        ui_keep.expanded = true;
        ui_keep.settings_open = true;
        ui_keep.on_hover_enter();
        ui_keep.on_hover_leave();
        assert!(ui_keep.expanded);
        assert!(ui_keep.settings_open);
    }

    #[test]
    fn expanded_lyrics_font_scale_grows_stage_independently_of_ui_font_scale() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(
            AppConfig {
                show_lyrics: true,
                lyrics_expanded_font_scale: 1.0,
                ..Default::default()
            },
            hw,
        );
        ui.expanded = true;
        ui.media.has_session = true;
        ui.media.is_playing = true;
        ui.media.title = "Song".into();
        ui.media.artist = "Artist".into();
        ui.lyrics.track_key = "Song|Artist".into();
        ui.lyrics.status = LyricStatus::Ready;
        ui.lyrics.lines.push(crate::lyrics::LyricLine {
            time_secs: 1.0,
            text: "Hello world".into(),
        });

        let (_, h_default, _) = ui.target_size();
        ui.config.lyrics_expanded_font_scale = 1.6;
        let (_, h_large, _) = ui.target_size();
        assert!(h_large > h_default + 30.0);

        ui.settings_open = true;
        let (sw, sh, _) = ui.target_size();
        assert_eq!((sw, sh), (536.0, 412.0));
    }

    #[test]
    fn file_shelf_drag_hover_drag_out_and_battery_color_tiers() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(
            AppConfig {
                pinned_files: vec!["C:\\tmp\\doc.pdf".to_string()],
                ..Default::default()
            },
            hw,
        );
        ui.on_external_drag_hover();
        assert!(ui.expanded);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Shelf);

        // Press row + short click up -> OpenFilePath
        ui.widgets.push(HitItem {
            rect: RectF { x: 0.0, y: 0.0, w: 100.0, h: 28.0 },
            action: WidgetAction::ShelfPressFile(0),
        });
        let _ = ui.on_mouse_down(20.0, 14.0);
        let up_fx = ui.on_mouse_up(21.0);
        assert!(up_fx.iter().any(|e| matches!(e, UiEffect::OpenFilePath(p) if p == "C:\\tmp\\doc.pdf")));

        // Press row + drag >= 5 DIP -> StartFileDragOut
        let _ = ui.on_mouse_down(20.0, 14.0);
        let drag_fx = ui.on_mouse_move(30.0, 14.0);
        assert!(drag_fx.iter().any(|e| matches!(e, UiEffect::StartFileDragOut(p) if p == "C:\\tmp\\doc.pdf")));

        // Battery color tiers: <=20 red, 21..=60 yellow, >60 green
        let red = battery_tier_color(15, false, 1.0);
        assert!(red.r > 0.9 && red.g < 0.6);
        let yellow = battery_tier_color(45, false, 1.0);
        assert!(yellow.r > 0.9 && yellow.g > 0.7 && yellow.b < 0.2);
        let green = battery_tier_color(85, false, 1.0);
        assert!(green.g > 0.8 && green.r < 0.5);
    }

    #[test]
    fn media_player_art_accent_track_switch_hold_and_toggles() {
        let dark_red = Rgba::new(0.22, 0.05, 0.06, 1.0);
        let lifted = vibrant_art_accent(dark_red);
        let luma = 0.299 * lifted.r + 0.587 * lifted.g + 0.114 * lifted.b;
        assert!(luma >= 0.45, "lifted luma should be readable, got {luma}");
        assert!(lifted.r > lifted.g && lifted.r > lifted.b);

        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.expanded = true;
        ui.hovered = true;
        ui.media.has_session = true;
        ui.media.title = "Song A".into();
        ui.media.artist = "Artist".into();
        ui.lyrics.track_key = "Song A|Artist".into();
        ui.lyrics.status = LyricStatus::Ready;
        ui.lyrics.lines.push(crate::lyrics::LyricLine {
            time_secs: 1.0,
            text: "Lyric A".into(),
        });

        ui.widgets.push(HitItem {
            rect: RectF { x: 0.0, y: 0.0, w: 30.0, h: 30.0 },
            action: WidgetAction::MediaNext,
        });
        let _ = ui.on_mouse_down(15.0, 15.0);
        ui.on_hover_leave();
        // Clicking Next must hold the Island expanded instead of collapsing instantly!
        assert!(ui.expanded);
        assert!(ui.collapse_at.is_some());

        // Switching track holds expanded lyrics stage until NotFound clears it
        let mut next_media = ui.media.clone();
        next_media.title = "Song B".into();
        ui.on_media_update(next_media);
        assert!(ui.should_show_expanded_lyrics_stage());
        ui.on_lyrics_update(TrackLyrics {
            track_key: "Song B|Artist".into(),
            status: LyricStatus::NotFound,
            lines: Vec::new(),
            duration_secs: None,
        });
        assert!(!ui.should_show_expanded_lyrics_stage());
    }

    #[test]
    fn notification_backlog_records_dedups_opens_and_clears() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.expanded = true;
        let base_h = ui.target_size().1;

        let mk = |id: u64, app: &str, title: &str, body: &str, hwnd: isize, hint: &str| NotifBanner {
            id,
            app_name: app.into(),
            title: title.into(),
            body: body.into(),
            accent_hex: "#5865F2",
            badge_text: "D",
            target_hwnd: hwnd,
            app_match_hint: hint.into(),
            unread_count: 0,
        };

        ui.on_notification(mk(1, "Discord", "Alex", "Hey!", 0, "Discord|com.squirrel.Discord.Discord"));
        ui.on_notification(mk(2, "Discord", "Alex", "Hey!", 0, "Discord|com.squirrel.Discord.Discord"));
        ui.on_notification(mk(3, "Zalo", "Minh", "Ping", 42, "Zalo"));
        assert_eq!(ui.notif_history.len(), 2, "duplicate notification must deduplicate");
        assert_eq!(ui.notif_history[0].banner.app_name, "Zalo");
        assert_eq!(ui.unread_notif_count(), 2);

        // Clicking live banner activates target app & marks that entry read
        ui.widgets.push(HitItem {
            rect: RectF { x: 0.0, y: 0.0, w: 80.0, h: 40.0 },
            action: WidgetAction::OpenNotif,
        });
        let (fx, _) = ui.on_mouse_down(20.0, 20.0);
        assert!(fx.iter().any(|e| matches!(
            e,
            UiEffect::ActivateNotification { target_hwnd: 42, app_match_hint } if app_match_hint == "Zalo"
        )));
        assert_eq!(ui.unread_notif_count(), 1);

        // Opening Notification Center drawer marks remaining unread as read & expands height
        ui.expanded_panel = ExpandedPanel::Focus;
        ui.widgets.push(HitItem {
            rect: RectF { x: 100.0, y: 0.0, w: 30.0, h: 30.0 },
            action: WidgetAction::ToggleNotifCenter,
        });
        let _ = ui.on_mouse_down(115.0, 15.0);
        assert!(ui.notif_center_open);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Media);
        assert_eq!(ui.unread_notif_count(), 0);
        assert!(ui.target_size().1 > base_h + 60.0);

        // Clicking backlog entry #1 (Discord) activates its app & closes drawer
        ui.widgets.push(HitItem {
            rect: RectF { x: 0.0, y: 60.0, w: 120.0, h: 36.0 },
            action: WidgetAction::OpenNotifHistory(1),
        });
        let (fx2, _) = ui.on_mouse_down(40.0, 75.0);
        assert!(!ui.notif_center_open);
        assert!(fx2.iter().any(|e| matches!(
            e,
            UiEffect::ActivateNotification { target_hwnd: 0, app_match_hint }
                if app_match_hint == "Discord|com.squirrel.Discord.Discord"
        )));

        // Dismiss & Clear
        ui.widgets.push(HitItem {
            rect: RectF { x: 0.0, y: 120.0, w: 20.0, h: 20.0 },
            action: WidgetAction::DismissNotifHistory(0),
        });
        let _ = ui.on_mouse_down(10.0, 130.0);
        assert_eq!(ui.notif_history.len(), 1);

        ui.widgets.push(HitItem {
            rect: RectF { x: 30.0, y: 120.0, w: 40.0, h: 20.0 },
            action: WidgetAction::ClearNotifHistory,
        });
        let _ = ui.on_mouse_down(45.0, 130.0);
        assert!(ui.notif_history.is_empty());
    }

    #[test]
    fn auto_hide_tab_strip_keeps_lyrics_visible_and_tucks_only_on_top_strip() {
        let cfg = AppConfig {
            auto_hide_edge: true,
            auto_hide_edge_mode: "tab-strip".to_string(),
            show_lyrics: true,
            lyrics_idle_lines: 1,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.set_anchor(false, 1);
        ui.media.has_session = true;
        ui.media.is_playing = true;
        ui.media.title = "Song".to_string();
        ui.media.artist = "Artist".to_string();
        ui.lyrics.track_key = "Song|Artist".to_string();
        ui.lyrics.status = LyricStatus::Ready;
        ui.lyrics.lines.push(crate::lyrics::LyricLine {
            time_secs: 1.0,
            text: "Visible lyric line".to_string(),
        });
        ui.lyric_is_real = true;

        ui.update_top_strip_cursor(true, 300.0, false);
        assert!(!ui.is_edge_tucked());
        assert!(ui.target_size().1 > 20.0);
        assert!(ui.hover_hit_rect().w > 0.0);

        ui.update_top_strip_cursor(true, 20.0, false);
        assert!(ui.is_edge_tucked());
        assert!((ui.target_size().1 - 4.5).abs() < 0.01);
        assert_eq!(ui.hover_hit_rect().w, 0.0);

        ui.update_top_strip_cursor(true, 30.0, true);
        assert!(ui.is_edge_tucked());

        ui.update_top_strip_cursor(true, 120.0, false);
        assert!(!ui.is_edge_tucked());
        assert!(ui.target_size().1 > 20.0);

        ui.update_top_strip_cursor(true, 28.0, true);
        assert!(!ui.is_edge_tucked());
    }

    #[test]
    fn bridge_up_next_queue_displays_and_emits_play_effect() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.expanded = true;
        for title in ["Saved One", "Saved Two"] {
            ui.playlist.add_unique(crate::search::SearchTrack {
                title: title.into(),
                artist: "Me".into(),
                duration_secs: 0,
                source: crate::search::SearchTarget::Auto,
                spotify_id: None,
                yt_video_id: None,
            });
        }

        ui.on_bridge_queue_update(
            "ytmusic".into(),
            vec![
                crate::browser_bridge::BridgeQueueItem {
                    index: 0,
                    title: "Current Song".into(),
                    artist: "Artist A".into(),
                    duration: "3:20".into(),
                    video_id: Some("dQw4w9WgXcQ".into()),
                    active: true,
                },
                crate::browser_bridge::BridgeQueueItem {
                    index: 1,
                    title: "Next Song".into(),
                    artist: "Artist B".into(),
                    duration: "4:05".into(),
                    video_id: Some("9bZkp7q19f0".into()),
                    active: false,
                },
            ],
        );

        // Opening search drawer auto-selects UpNext when live queue is available
        ui.widgets.push(HitItem {
            rect: RectF { x: 0.0, y: 0.0, w: 28.0, h: 28.0 },
            action: WidgetAction::ToggleSearchPanel,
        });
        let _ = ui.on_mouse_down(14.0, 14.0);
        assert!(ui.search_open);
        assert_eq!(ui.search_tab, SearchTab::UpNext);

        // The live Up Next queue never replaces the user's saved playlist
        assert_eq!(ui.bridge_queue.len(), 2);
        assert_eq!(ui.playlist.items.len(), 2);
        assert_eq!(ui.playlist.items[0].title, "Saved One");
        assert_eq!(ui.playlist.items[1].title, "Saved Two");
        assert!(!ui.playlist.active);

        // Moving a playlist track up while live bridge queue is active keeps MediaNext working
        ui.widgets.push(HitItem {
            rect: RectF { x: 0.0, y: 80.0, w: 24.0, h: 24.0 },
            action: WidgetAction::MovePlaylistTrack(1, -1),
        });
        let _ = ui.on_mouse_down(12.0, 92.0);
        assert_eq!(ui.playlist.items[0].title, "Saved Two");

        ui.widgets.push(HitItem {
            rect: RectF { x: 0.0, y: 110.0, w: 32.0, h: 32.0 },
            action: WidgetAction::MediaNext,
        });
        let (next_fx, _) = ui.on_mouse_down(16.0, 126.0);
        assert!(next_fx.iter().any(|e| matches!(
            e,
            UiEffect::MediaCmd(crate::media::MediaCommand::Next)
        )));

        // Clicking queue item #1 emits PlayBridgeQueueItem with its exact DOM index & video_id
        ui.widgets.push(HitItem {
            rect: RectF { x: 0.0, y: 50.0, w: 200.0, h: 24.0 },
            action: WidgetAction::PlayBridgeQueueItem(1),
        });
        let (fx, _) = ui.on_mouse_down(40.0, 62.0);
        assert!(fx.iter().any(|e| matches!(
            e,
            UiEffect::PlayBridgeQueueItem {
                index: 1,
                video_id: Some(v),
                source,
            } if v == "9bZkp7q19f0" && source == "ytmusic"
        )));
    }

    fn make_test_ui(cfg: AppConfig) -> UiState {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        UiState::new(cfg, hw)
    }

    fn click_action(ui: &mut UiState, action: WidgetAction) -> Vec<UiEffect> {
        ui.widgets.clear();
        ui.widgets.push(HitItem {
            rect: RectF {
                x: 0.0,
                y: 0.0,
                w: 40.0,
                h: 24.0,
            },
            action,
        });
        let (fx, _) = ui.on_mouse_down(20.0, 12.0);
        fx
    }

    #[test]
    fn notch_mode_auto_anchors_and_mounts_flush_to_top() {
        let cfg = AppConfig {
            dock_position: "custom".to_string(),
            island_shape: "pill".to_string(),
            ..Default::default()
        };
        let mut ui = make_test_ui(cfg);
        ui.set_anchor(true, 0);
        assert!(!ui.is_notch_mode());

        // Switching to Notch from custom/bottom auto-anchors to top-center & mounts flush at y=0
        let fx = click_action(&mut ui, WidgetAction::SetIslandShape("notch"));
        assert_eq!(ui.config.island_shape, "notch");
        assert_eq!(ui.config.dock_position, "top-center");
        assert!(!ui.expand_up);
        assert!(ui.is_notch_mode());
        assert!((ui.capsule_y(36.0) - 0.0).abs() < 0.01);
        assert!(fx.iter().any(|e| matches!(e, UiEffect::RepositionWindow)));
        assert!(fx.iter().any(|e| matches!(e, UiEffect::SaveConfig)));

        // Switching back to Pill restores floating margin at y=12
        let _ = click_action(&mut ui, WidgetAction::SetIslandShape("pill"));
        assert!(!ui.is_notch_mode());
        assert!((ui.capsule_y(36.0) - 12.0).abs() < 0.01);
    }

    #[test]
    fn edge_tuck_is_default_mode_and_handles_hover_off() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.auto_hide_edge_mode, "always");

        let mut ui = make_test_ui(AppConfig {
            auto_hide_edge: false,
            hover_to_open: false,
            dock_position: "taskbar-left".to_string(),
            ..Default::default()
        });
        ui.set_anchor(true, 0);

        // Turning on auto_hide_edge while bottom-docked auto-snaps to top-center
        let fx = click_action(&mut ui, WidgetAction::ToggleAutoHideEdge);
        assert!(ui.config.auto_hide_edge);
        assert_eq!(ui.config.dock_position, "top-center");
        assert!(!ui.expand_up);
        assert!(fx.iter().any(|e| matches!(e, UiEffect::RepositionWindow)));
        assert!(ui.is_edge_tucked());

        // With hover_to_open == false, hovering the slim lip reveals the compact pill so user can click it
        ui.on_hover_enter();
        assert!(!ui.is_edge_tucked());
        ui.on_hover_leave();
        assert!(ui.is_edge_tucked());
    }

    #[test]
    fn hud_and_notification_override_edge_tuck() {
        let mut ui = make_test_ui(AppConfig {
            auto_hide_edge: true,
            auto_hide_edge_mode: "always".to_string(),
            show_volume_hud: true,
            show_system_huds: true,
            show_notifications: true,
            ..Default::default()
        });
        ui.set_anchor(false, 1);
        assert!(ui.is_edge_tucked());

        // Volume HUD overrides Edge-Tuck
        ui.on_volume_external(crate::audio::VolumeState {
            level: 50,
            muted: false,
        });
        assert!(!ui.is_edge_tucked());
        ui.volume_hud_until = None;
        assert!(ui.is_edge_tucked());

        // System HUD overrides Edge-Tuck
        ui.on_system_hud(SystemHudKind::Brightness(75));
        assert!(!ui.is_edge_tucked());
        ui.system_hud = None;
        assert!(ui.is_edge_tucked());

        // Notification Banner overrides Edge-Tuck
        ui.on_notification(NotifBanner {
            id: 101,
            app_name: "Messenger".to_string(),
            title: "Alice".to_string(),
            body: "Hello!".to_string(),
            accent_hex: "#0084FF",
            badge_text: "M",
            target_hwnd: 0,
            app_match_hint: "Messenger".to_string(),
            unread_count: 1,
        });
        assert!(!ui.is_edge_tucked());
    }

    #[test]
    fn settings_search_matches_multilingual_and_diacritics() {
        assert_eq!(fold_search_text("Tai thỏ Đảo"), "tai tho dao");
        assert_eq!(fold_search_text("Độ sáng màn hình"), "do sang man hinh");

        // Vietnamese without diacritics matches Notch in Glass tab
        let notch_vi = search_settings_catalog("tai tho", Lang::Vi);
        assert!(notch_vi
            .iter()
            .any(|h| h.id == "island_shape" && h.tab == StudioTab::Glass));

        // English matches Notch in Glass tab
        let notch_en = search_settings_catalog("notch", Lang::En);
        assert!(notch_en
            .iter()
            .any(|h| h.id == "island_shape" && h.tab == StudioTab::Glass));

        // Vietnamese diacritic-free multi-token matches Auto-Hide Edge & Control Center
        let edge_hits = search_settings_catalog("an mep", Lang::Vi);
        assert!(edge_hits
            .iter()
            .any(|h| h.id == "auto_hide_edge" && h.tab == StudioTab::Island));

        let cc_hits = search_settings_catalog("do sang", Lang::Vi);
        assert!(cc_hits
            .iter()
            .any(|h| h.id == "pages" && h.tab == StudioTab::Island));

        // Zodiac row is findable by English, Vietnamese (diacritic-free) and sign names
        for (q, lang) in [("zodiac", Lang::En), ("cung hoang dao", Lang::Vi), ("Bọ Cạp", Lang::Vi), ("scorpio", Lang::En)] {
            assert!(search_settings_catalog(q, lang)
                .iter()
                .any(|h| h.id == "zodiac" && h.tab == StudioTab::Glass));
        }

        // Empty query returns empty
        assert!(search_settings_catalog("   ", Lang::En).is_empty());
    }

    #[test]
    fn settings_search_keyboard_flow_ctrl_f_enter_esc() {
        let mut ui = make_test_ui(AppConfig {
            language: "vi".to_string(),
            ..Default::default()
        });
        ui.expanded = true;
        ui.hovered = true;
        ui.settings_open = true;
        ui.studio_tab = StudioTab::Engine;

        // Ctrl+F focuses Settings Search
        let fx = ui.on_char('\x06');
        assert_eq!(ui.focused_field, Some(FieldId::SettingsSearch));
        assert!(fx.iter().any(|e| matches!(e, UiEffect::SetFocusable(true))));

        // Typing updates query live
        for ch in "tai tho".chars() {
            let _ = ui.on_char(ch);
        }
        assert_eq!(ui.settings_search_query, "tai tho");

        // Enter jumps directly to Glass tab (where Notch lives) & clears search
        let _ = ui.on_char('\r');
        assert_eq!(ui.studio_tab, StudioTab::Glass);
        assert!(ui.settings_search_query.is_empty());
        assert_eq!(ui.focused_field, None);

        // Ctrl+F -> type -> Esc clears query and unfocuses
        let _ = ui.on_char('\x06');
        ui.paste_into_focused_field("lyrics");
        assert_eq!(ui.settings_search_query, "lyrics");
        let _ = ui.on_char('\x1b');
        assert!(ui.settings_search_query.is_empty());
        assert_eq!(ui.focused_field, None);
    }

    #[test]
    fn i18n_supports_en_vi_and_drops_chinese() {
        assert_eq!(Lang::from_code("en"), Lang::En);
        assert_eq!(Lang::from_code("vi"), Lang::Vi);
        assert_eq!(Lang::from_code("vi-VN"), Lang::Vi);
        // Legacy Chinese codes cleanly fall back to English
        assert_eq!(Lang::from_code("zh"), Lang::En);
        assert_eq!(Lang::from_code("zh-CN"), Lang::En);
        assert_eq!(Lang::from_code("zh-Hans"), Lang::En);
        assert_eq!(i18n::tr(Lang::Vi).shape_notch, "Tai thỏ");
        assert_eq!(i18n::tr(Lang::En).shape_notch, "Notch");
    }

    #[test]
    fn config_roundtrip_and_defaults() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.language, "en");
        assert_eq!(cfg.island_shape, "pill");
        assert_eq!(cfg.auto_hide_edge_mode, "always");
        let json = serde_json::to_string(&cfg).expect("serialize AppConfig");
        let parsed: AppConfig = serde_json::from_str(&json).expect("deserialize AppConfig");
        assert_eq!(parsed.auto_hide_edge_mode, "always");
        assert_eq!(parsed.island_shape, "pill");
        assert_eq!(parsed.language, "en");
    }

    #[test]
    fn expanded_panels_and_toolbar_toggles_work() {
        let mut ui = make_test_ui(AppConfig::default());
        ui.expanded = true;

        for panel in [
            ExpandedPanel::Media,
            ExpandedPanel::Shelf,
            ExpandedPanel::Focus,
            ExpandedPanel::Widgets,
            ExpandedPanel::Perf,
            ExpandedPanel::ControlCenter,
            ExpandedPanel::Mixer,
        ] {
            let _ = click_action(&mut ui, WidgetAction::SelectExpandedPanel(panel));
            assert_eq!(ui.expanded_panel, panel);
        }

        // Ctrl click-through off clears active passthrough
        ui.ctrl_passthrough = true;
        let _ = click_action(&mut ui, WidgetAction::ToggleCtrlClickThrough);
        assert!(!ui.config.ctrl_click_through);
        assert!(!ui.ctrl_passthrough);

        // Lock position & Ghost mode & Fullscreen hide
        let _ = click_action(&mut ui, WidgetAction::ToggleLockPosition);
        assert!(ui.config.lock_position);
        let fx = click_action(&mut ui, WidgetAction::ToggleGhostMode);
        assert!(ui.config.ghost_mode);
        assert!(fx.iter().any(|e| matches!(e, UiEffect::ApplyGhostMode(true))));
        let _ = click_action(&mut ui, WidgetAction::ToggleFullscreenHide);
        assert!(!ui.config.fullscreen_auto_hide);
    }

    #[test]
    fn keep_expanded_and_settings_collapse_behavior() {
        let mut ui = make_test_ui(AppConfig {
            instant_collapse: true,
            ..Default::default()
        });
        ui.expanded = true;
        let _ = click_action(&mut ui, WidgetAction::ToggleKeepExpanded);
        assert!(ui.config.keep_expanded);

        // Leaving hover does NOT collapse while keep_expanded is true
        ui.on_hover_leave();
        assert!(ui.expanded);

        // Turning off keep_expanded allows normal instant collapse on leave
        let _ = click_action(&mut ui, WidgetAction::ToggleKeepExpanded);
        ui.on_hover_leave();
        assert!(!ui.expanded);
    }

    #[test]
    fn pages_can_be_hidden_except_music() {
        // An older config may have Music turned off; it comes back.
        let mut ui = make_test_ui(AppConfig {
            hidden_pages: vec!["media".into()],
            ..Default::default()
        });
        ui.expanded = true;
        ui.expanded_panel = ExpandedPanel::Perf;
        assert_eq!(ui.expanded_panels().len(), ExpandedPanel::ALL.len());
        for page in ExpandedPanel::ALL {
            let fx = click_action(&mut ui, WidgetAction::TogglePage(page));
            assert_eq!(fx.is_empty(), page == ExpandedPanel::Media);
        }
        assert_eq!(ui.expanded_panels(), [ExpandedPanel::Media]);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Media);
        let _ = click_action(&mut ui, WidgetAction::TogglePage(ExpandedPanel::Mixer));
        assert_eq!(ui.expanded_panels(), [ExpandedPanel::Media, ExpandedPanel::Mixer]);
    }

    #[test]
    fn page_order_survives_unknown_new_and_hidden_pages() {
        let mut ui = make_test_ui(AppConfig {
            page_order: vec!["perf".into(), "bogus".into(), "perf".into(), "media".into()],
            hidden_pages: vec!["focus".into()],
            ..Default::default()
        });
        let order = ui.page_order();
        assert_eq!(order.len(), ExpandedPanel::ALL.len());
        assert_eq!(order[0], ExpandedPanel::Perf);
        let focus_at = order.iter().position(|p| *p == ExpandedPanel::Focus);
        assert!(ui.move_page(ExpandedPanel::Perf, 99));
        assert_eq!(ui.expanded_panels().last(), Some(&ExpandedPanel::Perf));
        assert_eq!(ui.page_order().iter().position(|p| *p == ExpandedPanel::Focus), focus_at);
    }

    #[test]
    fn page_dots_click_skim_and_reorder() {
        let mut ui = make_test_ui(AppConfig::default());
        ui.expanded = true;
        ui.hovered = true;
        let dot = |ui: &mut UiState, p: ExpandedPanel| {
            ui.widgets.clear();
            ui.widgets.push(HitItem {
                rect: RectF { x: 0.0, y: 94.0, w: 16.0, h: 12.0 },
                action: WidgetAction::PageDot(p),
            });
            let _ = ui.on_mouse_down(8.0, 100.0);
        };
        // Click jumps there and saves nothing.
        dot(&mut ui, ExpandedPanel::Widgets);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Widgets);
        assert!(ui.on_mouse_up(8.0).is_empty());

        // Moving at once skims two pages down, order untouched.
        dot(&mut ui, ExpandedPanel::Media);
        let _ = ui.on_mouse_move(8.0, 100.0 + 2.0 * DOT_STEP);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Mixer);
        assert!(ui.on_mouse_up(8.0).is_empty());
        assert!(ui.config.page_order.is_empty());

        // Holding first moves the page and saves the order.
        dot(&mut ui, ExpandedPanel::Media);
        ui.dot_drag.as_mut().unwrap().at -= DOT_HOLD;
        let _ = ui.tick(0.016);
        ui.on_hover_leave();
        assert!(ui.expanded);
        let _ = ui.on_mouse_move(8.0, 100.0 + DOT_STEP);
        let fx = ui.on_mouse_up(8.0);
        assert!(matches!(fx.as_slice(), [UiEffect::SaveConfig]));
        assert_eq!(ui.expanded_panel, ExpandedPanel::Media);
        assert_eq!(
            ui.expanded_panels()[..2],
            [ExpandedPanel::ControlCenter, ExpandedPanel::Media]
        );
    }

    #[test]
    fn page_marker_glides_with_the_cursor_and_settles() {
        let mut ui = make_test_ui(AppConfig::default());
        ui.expanded = true;
        ui.hovered = true;
        let _ = ui.tick(0.008);
        ui.widgets.push(HitItem {
            rect: RectF { x: 0.0, y: 94.0, w: 16.0, h: 12.0 },
            action: WidgetAction::PageDot(ExpandedPanel::Media),
        });
        let _ = ui.on_mouse_down(8.0, 100.0);
        ui.dot_drag.as_mut().unwrap().at -= DOT_HOLD;
        // Slow drag down two dots: the marker never jumps and never falls far behind.
        let mut last = 0.0;
        for i in 1..=60 {
            let at = i as f32 / 30.0;
            let _ = ui.on_mouse_move(8.0, 100.0 + at * DOT_STEP);
            let _ = ui.tick(1.0 / 120.0);
            let m = ui.rail.unwrap().marker;
            assert!(m >= last && m - last < 0.06, "step {last} -> {m}");
            assert!((at - m).abs() < 0.15, "cursor {at}, marker {m}");
            last = m;
        }
        let _ = ui.on_mouse_up(8.0);
        assert_eq!(ui.expanded_panels()[2], ExpandedPanel::Media);
        for _ in 0..240 {
            let _ = ui.tick(1.0 / 120.0);
        }
        assert!(!ui.rail_moving());
        assert_eq!(ui.rail.unwrap().marker, 2.0);
    }

    #[test]
    fn mixer_changes_one_app_and_ignores_its_stale_echo() {
        let app = |id, level| crate::mixer::MixerApp {
            id,
            name: format!("App {id}"),
            level,
            muted: true,
        };
        let mut ui = make_test_ui(AppConfig::default());
        ui.on_mixer_update(vec![app(5, 80), app(6, 70)]);
        let rect = RectF { x: 0.0, y: 0.0, w: 100.0, h: 20.0 };
        let mut fx = Vec::new();
        ui.apply_slider_pos(SliderId::Mixer(5), rect, 0.0, 100.0, 30.0, &mut fx, true);
        assert!(matches!(fx.as_slice(), [UiEffect::SetMixerLevel(5, 30)]));
        ui.on_mixer_update(vec![app(5, 80), app(6, 65)]);
        assert_eq!((ui.mixer[0].level, ui.mixer[0].muted), (30, false));
        assert_eq!(ui.mixer[1].level, 65);
        let fx = click_action(&mut ui, WidgetAction::MixerToggleMute(6));
        assert!(matches!(fx.as_slice(), [UiEffect::SetMixerMute(6, false)]));
    }

    #[test]
    fn own_brightness_change_does_not_pop_the_hud() {
        let mut ui = make_test_ui(AppConfig::default());
        ui.control_center.brightness_supported = true;
        let rect = RectF { x: 0.0, y: 0.0, w: 100.0, h: 20.0 };
        let mut fx = Vec::new();
        ui.apply_slider_pos(SliderId::Brightness, rect, 0.0, 100.0, 100.0, &mut fx, true);
        // Panel already collapsed; the screen is still stepping up to 100.
        ui.on_brightness_polled(92);
        assert!(ui.system_hud.is_none());

        // Brightness keys, long after our own change, still show it.
        ui.cc_brightness_set_at = None;
        ui.on_brightness_polled(60);
        assert!(matches!(ui.system_hud, Some((SystemHudKind::Brightness(60), _))));
    }

    #[test]
    fn control_center_brightness_hold_suppresses_echo() {
        let mut ui = make_test_ui(AppConfig::default());
        ui.expanded = true;
        ui.expanded_panel = ExpandedPanel::ControlCenter;
        ui.control_center.brightness_supported = true;
        ui.control_center.brightness = 50;

        // Simulate slider drag -> sets brightness locally and holds against stale backend echo
        let rect = RectF {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 20.0,
        };
        let mut fx = Vec::new();
        ui.apply_slider_pos(SliderId::Brightness, rect, 0.0, 100.0, 80.0, &mut fx, true);
        assert_eq!(ui.control_center.brightness, 80);

        // Stale snapshot from worker arriving within hold window must not overwrite 80 back to 50
        let mut stale = ui.control_center.clone();
        stale.brightness = 50;
        ui.on_control_center_update(stale);
        assert_eq!(ui.control_center.brightness, 80);
    }

    #[test]
    fn telemetry_toggles_and_visibility() {
        let mut ui = make_test_ui(AppConfig::default());
        let before = ui.config.show_sys_stats;
        let _ = click_action(&mut ui, WidgetAction::ToggleSysStats);
        assert_eq!(ui.config.show_sys_stats, !before);

        let before_prefix = ui.config.telemetry_show_prefix;
        let _ = click_action(&mut ui, WidgetAction::ToggleTelemetryPrefix);
        assert_eq!(ui.config.telemetry_show_prefix, !before_prefix);

        let before_hot = ui.config.telemetry_temp_hot_only;
        let _ = click_action(&mut ui, WidgetAction::ToggleTelemetryTempHotOnly);
        assert_eq!(ui.config.telemetry_temp_hot_only, !before_hot);
    }

    #[test]
    fn focus_timer_lifecycle() {
        let mut ui = make_test_ui(AppConfig::default());
        let _ = click_action(&mut ui, WidgetAction::FocusSetMinutes(15));
        assert_eq!(ui.focus_total_secs, 15 * 60);
        assert_eq!(ui.focus_rem_secs, 15 * 60);

        let _ = click_action(&mut ui, WidgetAction::FocusToggleRun);
        assert!(ui.focus_running);

        let _ = click_action(&mut ui, WidgetAction::FocusToggleRun);
        assert!(!ui.focus_running);

        let _ = click_action(&mut ui, WidgetAction::FocusReset);
        assert_eq!(ui.focus_rem_secs, 15 * 60);
    }

    #[test]
    fn file_shelf_pin_remove_clear() {
        let mut ui = make_test_ui(AppConfig::default());
        ui.on_external_drag_hover();
        assert!(ui.expanded);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Shelf);

        ui.on_files_dropped(vec!["C:\\tmp\\a.txt".into(), "C:\\tmp\\b.txt".into()]);
        assert_eq!(ui.config.pinned_files.len(), 2);

        // Newest dropped files are prepended, so index 0 is b.txt and removing it leaves a.txt
        let _ = click_action(&mut ui, WidgetAction::ShelfRemoveFile(0));
        assert_eq!(ui.config.pinned_files, vec!["C:\\tmp\\a.txt".to_string()]);

        let _ = click_action(&mut ui, WidgetAction::ShelfClearAll);
        assert!(ui.config.pinned_files.is_empty());
    }

    #[test]
    fn expanded_panel_bottom_margins_and_media_telemetry_fit_at_all_scales() {
        for s in [0.85f32, 1.0, 1.25] {
            let cfg = AppConfig {
                scale: s,
                show_sys_stats: true,
                telemetry_cpu_pct: true,
                show_lyrics: false,
                ..Default::default()
            };
            let mut ui = make_test_ui(cfg);
            ui.expanded = true;
            ui.media.has_session = true;

            ui.expanded_panel = ExpandedPanel::Media;
            let (_, ch, _) = ui.target_size();
            let media_base_h = ui.media_base_height(s).min(ch);
            let chip_h = (21.0 * s).round().max(18.0);
            let telem_y = media_base_h - 2.0 * s;
            let telem_avail = (ch - 8.0 * s) - telem_y;
            assert!(
                telem_avail >= chip_h,
                "telemetry strip must fit inside Media at scale {s}: avail={telem_avail}, chip_h={chip_h}"
            );

            ui.expanded_panel = ExpandedPanel::Shelf;
            let (_, sh_h, _) = ui.target_size();
            let btn_sz = (25.0 * s).clamp(22.0, 28.0).round();
            let btn_y = (11.0 * s).round();
            let header_panel_y = (btn_y + btn_sz + 10.0 * s).round();
            let panel_h = (sh_h - header_panel_y - 12.0 * s).max(60.0);
            let bottom_margin = sh_h - (header_panel_y + panel_h);
            assert!(
                bottom_margin >= 10.0,
                "Shelf must preserve >=10px bottom margin at scale {s}: got {bottom_margin}"
            );
        }
    }

    #[test]
    fn media_source_badge_formats_apps_and_browser_services() {
        let idle = MediaInfo::default();
        assert_eq!(format_media_source_badge(&idle, "MEDIA", "IDLE"), "IDLE");

        let desktop = MediaInfo {
            has_session: true,
            app_name: "Wavebox".into(),
            ..Default::default()
        };
        assert_eq!(
            format_media_source_badge(&desktop, "MEDIA", "IDLE"),
            "WAVEBOX"
        );

        let empty_name = MediaInfo {
            has_session: true,
            app_name: "   ".into(),
            ..Default::default()
        };
        assert_eq!(
            format_media_source_badge(&empty_name, "MEDIA", "IDLE"),
            "MEDIA"
        );

        let spotify_web = MediaInfo {
            has_session: true,
            app_name: "Edge".into(),
            browser_tab_hint: Some(crate::notifications::BrowserTabHint {
                is_spotify_web: true,
                tab_title: "Song - Artist".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(
            format_media_source_badge(&spotify_web, "MEDIA", "IDLE"),
            "SPOTIFY WEB"
        );

        let yt_music = MediaInfo {
            has_session: true,
            app_name: "Chrome".into(),
            browser_tab_hint: Some(crate::notifications::BrowserTabHint {
                tab_title: "Track - YouTube Music".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(
            format_media_source_badge(&yt_music, "MEDIA", "IDLE"),
            "YOUTUBE MUSIC"
        );

        let yt_id_only = MediaInfo {
            has_session: true,
            app_name: "Firefox".into(),
            browser_tab_hint: Some(crate::notifications::BrowserTabHint {
                video_id: Some("dQw4w9WgXcQ".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(
            format_media_source_badge(&yt_id_only, "MEDIA", "IDLE"),
            "YOUTUBE"
        );

        let browser_fallback = MediaInfo {
            has_session: true,
            app_name: "Brave".into(),
            ..Default::default()
        };
        assert_eq!(
            format_media_source_badge(&browser_fallback, "MEDIA", "IDLE"),
            "BRAVE"
        );
    }
}
