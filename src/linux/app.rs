use crate::audio::{self, AudioDevice, VolumeState};
use crate::config;
use crate::lyrics::{self, LyricsController};
use crate::media::{self, MediaCommand, MediaController};
use crate::notifications::{self, NotifWake, NotificationController};
use crate::perf::{self, PerfState};
use crate::renderer::NativeRenderer;
use crate::system::{self, SystemController};
use crate::tray::{TrayIcon, CMD_OPEN_STUDIO, CMD_QUIT, CMD_TOGGLE_VISIBLE};
use crate::ui::{RectF, UiEffect, UiState, CANVAS_H, CANVAS_W};
use std::fs::{File, OpenOptions};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

enum AppEvent {
    MediaUpdated,
    LyricsUpdated,
    VolumeUpdated(bool),
    AudioDevicesUpdated,
    StatsUpdated,
    NotifUpdated,
    TrayCmd(u32),
}

struct WakePipe {
    read_fd: OwnedFd,
    write_fd: OwnedFd,
}

impl WakePipe {
    fn new() -> Result<Self, String> {
        let mut fds = [0 as libc::c_int; 2];
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) } != 0 {
            return Err("pipe2 failed".to_string());
        }
        unsafe {
            Ok(Self {
                read_fd: OwnedFd::from_raw_fd(fds[0]),
                write_fd: OwnedFd::from_raw_fd(fds[1]),
            })
        }
    }

    fn read_raw(&self) -> RawFd {
        self.read_fd.as_raw_fd()
    }

    fn write_raw(&self) -> RawFd {
        self.write_fd.as_raw_fd()
    }

    fn drain(&self) {
        let mut buf = [0u8; 64];
        loop {
            let n = unsafe {
                libc::read(
                    self.read_fd.as_raw_fd(),
                    buf.as_mut_ptr() as *mut _,
                    buf.len(),
                )
            };
            if n <= 0 {
                break;
            }
        }
    }
}

struct SingleInstanceLock {
    _file: File,
}

impl SingleInstanceLock {
    fn acquire() -> Option<Self> {
        let dir = std::env::var("XDG_RUNTIME_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        let path = dir.join("rustamic.lock");
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(path)
            .ok()?;
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            return None;
        }
        Some(Self { _file: file })
    }
}

struct CoreRuntime {
    ui: UiState,
    perf: PerfState,
    media_ctrl: MediaController,
    lyrics_ctrl: LyricsController,
    notif_ctrl: NotificationController,
    sys_ctrl: SystemController,
    volume_latest: Arc<Mutex<VolumeState>>,
    audio_devices_latest: Arc<Mutex<Vec<AudioDevice>>>,
    _tray: TrayIcon,
    ev_rx: Receiver<AppEvent>,
    visible: bool,
    should_quit: bool,
    reposition_requested: bool,
    focusable_requested: Option<bool>,
    last_capsule_click: Option<(Instant, (f32, f32), bool)>,
    last_clock_minute: u64,
    last_trim_at: Instant,
}

impl CoreRuntime {
    fn new(wake_write_fd: RawFd, initial_hz: u32) -> Self {
        let mut cfg = config::load_config();
        cfg.start_with_windows = system::is_start_with_windows();
        let mut perf = PerfState::new(&cfg);
        if (30..=500).contains(&initial_hz) {
            perf.detected_refresh_hz = initial_hz;
            perf.update_from_config(&cfg);
        }
        let hw = perf.profile(&cfg);

        let (ev_tx, ev_rx) = mpsc::channel::<AppEvent>();
        let signal_pipe = move || {
            let b = [1u8];
            unsafe {
                let _ = libc::write(wake_write_fd, b.as_ptr() as *const _, 1);
            }
        };
        let make_wake = |tx: Sender<AppEvent>, ev_fn: fn() -> AppEvent| -> Arc<dyn Fn() + Send + Sync> {
            Arc::new(move || {
                let _ = tx.send(ev_fn());
                signal_pipe();
            })
        };

        let media_ctrl = media::start_media_service(
            make_wake(ev_tx.clone(), || AppEvent::MediaUpdated),
            cfg.web_browsing_mode,
        );
        let lyrics_ctrl = lyrics::start_lyrics_service(make_wake(ev_tx.clone(), || {
            AppEvent::LyricsUpdated
        }));
        let notif_ctrl = notifications::start_notification_service(
            make_wake(ev_tx.clone(), || AppEvent::NotifUpdated),
            cfg.show_notifications,
        );
        let sys_ctrl = system::start_system_monitor(
            make_wake(ev_tx.clone(), || AppEvent::StatsUpdated),
            cfg.show_sys_stats,
            cfg.show_battery,
            cfg.show_privacy_dots,
        );
        let volume_latest = Arc::new(Mutex::new(VolumeState::default()));
        let audio_devices_latest = Arc::new(Mutex::new(Vec::<AudioDevice>::new()));
        let tx_vol = ev_tx.clone();
        let wake_vol: Arc<dyn Fn(bool) + Send + Sync> = Arc::new(move |silent| {
            let _ = tx_vol.send(AppEvent::VolumeUpdated(silent));
            signal_pipe();
        });
        audio::start_volume_monitor(
            wake_vol,
            make_wake(ev_tx.clone(), || AppEvent::AudioDevicesUpdated),
            volume_latest.clone(),
            audio_devices_latest.clone(),
        );

        let tx_tray = ev_tx.clone();
        let tray = TrayIcon::new(Arc::new(move |cmd| {
            let _ = tx_tray.send(AppEvent::TrayCmd(cmd));
            signal_pipe();
        }));

        let mut ui = UiState::new(cfg.clone(), hw);
        let (expand_up, align) = anchor_for_config(&cfg);
        ui.set_anchor(expand_up, align);

        Self {
            ui,
            perf,
            media_ctrl,
            lyrics_ctrl,
            notif_ctrl,
            sys_ctrl,
            volume_latest,
            audio_devices_latest,
            _tray: tray,
            ev_rx,
            visible: true,
            should_quit: false,
            reposition_requested: false,
            focusable_requested: None,
            last_capsule_click: None,
            last_clock_minute: current_unix_minute(),
            last_trim_at: Instant::now(),
        }
    }

    fn drain_events(&mut self) {
        while let Ok(ev) = self.ev_rx.try_recv() {
            match ev {
                AppEvent::MediaUpdated => {
                    let next = self.media_ctrl.latest.lock().ok().map(|mut m| {
                        let mut info = m.clone();
                        info.thumbnail_bytes = m.thumbnail_bytes.take();
                        info
                    });
                    if let Some(info) = next {
                        if !info.has_session || info.thumbnail_id == 0 {
                            self.ui.art = None;
                            self.ui.art_id = 0;
                        }
                        self.ui.on_media_update(info);
                        self.sync_lyrics_request();
                    }
                }
                AppEvent::LyricsUpdated => {
                    if let Ok(lyr) = self.lyrics_ctrl.latest.lock() {
                        let data = lyr.clone();
                        drop(lyr);
                        self.ui.on_lyrics_update(data);
                    }
                }
                AppEvent::VolumeUpdated(silent) => {
                    if let Ok(v) = self.volume_latest.lock() {
                        let vol = *v;
                        drop(v);
                        if silent {
                            self.ui.volume = vol;
                            self.ui.dirty = true;
                        } else {
                            self.ui.on_volume_external(vol);
                        }
                    }
                }
                AppEvent::AudioDevicesUpdated => {
                    if let Ok(devs) = self.audio_devices_latest.lock() {
                        self.ui.audio_devices = devs.clone();
                        self.ui.dirty = true;
                    }
                }
                AppEvent::StatsUpdated => {
                    if let Ok(st) = self.sys_ctrl.latest.lock() {
                        self.ui.stats = st.clone();
                        self.ui.hardware.app_ram_mb = perf::read_app_ram_mb();
                        self.ui.dirty = true;
                    }
                }
                AppEvent::NotifUpdated => {
                    let banner = self
                        .notif_ctrl
                        .latest
                        .lock()
                        .ok()
                        .and_then(|mut g| g.take());
                    if let Some(b) = banner {
                        self.ui.on_notification(b);
                    }
                }
                AppEvent::TrayCmd(cmd) => match cmd {
                    CMD_TOGGLE_VISIBLE => {
                        self.visible = !self.visible;
                        self.ui.dirty = true;
                    }
                    CMD_OPEN_STUDIO => {
                        self.visible = true;
                        self.ui.expanded = true;
                        self.ui.settings_open = true;
                        self.ui.audio_picker_open = false;
                        self.ui.hardware = self.perf.profile(&self.ui.config);
                        self.ui.dirty = true;
                    }
                    CMD_QUIT => {
                        self.should_quit = true;
                    }
                    _ => {}
                },
            }
        }
    }

    fn sync_lyrics_request(&mut self) {
        let want = self.ui.config.show_lyrics
            && self.ui.media.has_session
            && !self.ui.media.title.trim().is_empty();
        if want {
            let source_hint = self
                .ui
                .media
                .browser_tab_hint
                .as_ref()
                .map(|h| h.tab_title.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(&self.ui.media.app_name);
            let video_id = self
                .ui
                .media
                .browser_tab_hint
                .as_ref()
                .and_then(|h| h.video_id.as_deref());
            self.lyrics_ctrl.request(
                &self.ui.media.title,
                &self.ui.media.artist,
                &self.ui.media.album,
                self.ui.media.duration_secs,
                source_hint,
                video_id,
            );
        } else {
            self.lyrics_ctrl.clear();
        }
    }

    fn apply_effects(&mut self, effects: Vec<UiEffect>, renderer: &mut NativeRenderer) {
        for eff in effects {
            match eff {
                UiEffect::SaveConfig => {
                    let _ = config::save_config(&self.ui.config);
                    self.perf.update_from_config(&self.ui.config);
                    self.ui.hardware = self.perf.profile(&self.ui.config);
                    self.media_ctrl
                        .set_web_browsing_mode(self.ui.config.web_browsing_mode);
                    self.sys_ctrl
                        .active_flag
                        .store(self.ui.config.show_sys_stats, Ordering::Relaxed);
                    self.sys_ctrl
                        .battery_flag
                        .store(self.ui.config.show_battery, Ordering::Relaxed);
                    self.sys_ctrl
                        .privacy_flag
                        .store(self.ui.config.show_privacy_dots, Ordering::Relaxed);
                    self.sys_ctrl.trigger_refresh();
                    self.notif_ctrl
                        .enabled_flag
                        .store(self.ui.config.show_notifications, Ordering::Relaxed);
                    let _ = self.notif_ctrl.wake_tx.send(NotifWake::ConfigChanged);
                    self.sync_lyrics_request();
                }
                UiEffect::RepositionWindow => {
                    let (expand_up, align) = anchor_for_config(&self.ui.config);
                    self.ui.set_anchor(expand_up, align);
                    self.reposition_requested = true;
                    self.ui.dirty = true;
                }
                UiEffect::SetFocusable(f) => {
                    self.focusable_requested = Some(f);
                }
                UiEffect::MediaCmd(cmd) => self.media_ctrl.send(cmd),
                UiEffect::SetVolume(lvl) => {
                    if let Ok(v) = audio::set_volume(lvl) {
                        self.ui.volume = v;
                        self.ui.dirty = true;
                    }
                }
                UiEffect::AdjustVolume(delta) => {
                    if let Ok(v) = audio::adjust_volume(delta) {
                        self.ui.on_volume_external(v);
                    }
                }
                UiEffect::ToggleMute => {
                    if let Ok(v) = audio::toggle_mute() {
                        self.ui.volume = v;
                        self.ui.dirty = true;
                    }
                }
                UiEffect::RefreshAudioDevices => {
                    self.ui.audio_devices = audio::list_output_devices();
                    self.ui.dirty = true;
                }
                UiEffect::SetAudioOutputDevice(id) => {
                    if audio::set_default_output_device(&id) {
                        self.ui.audio_devices = audio::list_output_devices();
                        if let Ok(v) = audio::get_volume() {
                            self.ui.volume = v;
                        }
                        self.ui.dirty = true;
                    }
                }
                UiEffect::ApplyGhostMode(_) => {}
                UiEffect::ApplyStartWithWindows(enable) => {
                    self.ui.config.start_with_windows = system::set_start_with_windows(enable);
                    let _ = config::save_config(&self.ui.config);
                    self.ui.dirty = true;
                }
                UiEffect::ActivateNotification {
                    target_hwnd,
                    app_match_hint,
                } => {
                    notifications::activate_notification_target(target_hwnd, &app_match_hint);
                }
                UiEffect::ActivateMediaSource => {
                    notifications::activate_media_target(
                        &self.ui.media.raw_app_id,
                        &self.ui.media.app_name,
                        &self.ui.media.title,
                        &self.ui.media.artist,
                        &self.ui.media.album,
                        self.ui.media.is_playing,
                        self.ui.media.browser_tab_hint.clone(),
                    );
                }
                UiEffect::OpenFilePath(path) => {
                    system::open_file_path(&path);
                }
                UiEffect::StartFileDragOut(path) => {
                    let _ = system::start_file_drag_out(&path);
                }
                UiEffect::TrimRam => {
                    renderer.trim_gpu_memory();
                    perf::trim_process_working_set();
                    self.ui.hardware.app_ram_mb = perf::read_app_ram_mb();
                    self.ui.dirty = true;
                }
                UiEffect::ResetConfig => {
                    self.ui.config = config::AppConfig::default();
                    let _ = config::save_config(&self.ui.config);
                    let (expand_up, align) = anchor_for_config(&self.ui.config);
                    self.ui.set_anchor(expand_up, align);
                    self.reposition_requested = true;
                    self.ui.dirty = true;
                }
            }
        }
    }

    fn handle_capsule_click(&mut self, x: f32, y: f32) {
        let now = Instant::now();
        let is_dbl = self
            .last_capsule_click
            .map(|(prev_at, (px, py), _)| {
                now.duration_since(prev_at) <= Duration::from_millis(520)
                    && (x - px).abs() <= 14.0
                    && (y - py).abs() <= 14.0
            })
            .unwrap_or(false);
        if is_dbl {
            let was_collapsed = self.last_capsule_click.map(|(_, _, c)| c).unwrap_or(false);
            self.last_capsule_click = None;
            if self.ui.media.has_session && !self.ui.show_studio() {
                notifications::activate_media_target(
                    &self.ui.media.raw_app_id,
                    &self.ui.media.app_name,
                    &self.ui.media.title,
                    &self.ui.media.artist,
                    &self.ui.media.album,
                    self.ui.media.is_playing,
                    self.ui.media.browser_tab_hint.clone(),
                );
                if was_collapsed && !self.ui.config.hover_to_open {
                    self.ui.expanded = false;
                    self.ui.dirty = true;
                }
            }
        } else {
            let was_collapsed = !self.ui.expanded;
            self.last_capsule_click = Some((now, (x, y), was_collapsed));
            self.ui.on_pill_click();
        }
    }

    /// Runs one tick + render pass if needed. Returns `(rendered, next_wait_ms)`.
    fn step(&mut self, renderer: &mut NativeRenderer, last_frame: &mut Instant) -> (bool, i32) {
        self.drain_events();

        // Minute clock tick
        let cur_min = current_unix_minute();
        if cur_min != self.last_clock_minute {
            self.last_clock_minute = cur_min;
            if self.ui.config.show_clock {
                self.ui.dirty = true;
            }
        }

        // Gentle 60s heap trim when idle
        if self.last_trim_at.elapsed() >= Duration::from_secs(60) {
            self.last_trim_at = Instant::now();
            if self.ui.media.is_playing {
                renderer.trim_transient_caches();
            } else {
                renderer.trim_gpu_memory();
                perf::trim_process_working_set();
            }
            self.ui.hardware.app_ram_mb = perf::read_app_ram_mb();
        }

        let want_sys = self.ui.wants_live_sys_stats();
        if self.sys_ctrl.active_flag.swap(want_sys, Ordering::Relaxed) != want_sys && want_sys {
            self.ui.hardware.app_ram_mb = perf::read_app_ram_mb();
            self.sys_ctrl.trigger_refresh();
        }

        let mut rendered = false;
        let animating = self.ui.is_animating();
        let deadline_due = self
            .ui
            .next_deadline_us()
            .map(|us| us <= 1_500)
            .unwrap_or(false);

        let mut wait_us: Option<u64> = None;

        if self.visible && (animating || self.ui.dirty || deadline_due) {
            let now = Instant::now();
            let dt = if animating {
                now.duration_since(*last_frame)
                    .as_secs_f32()
                    .clamp(0.001, 0.033)
            } else {
                1.0 / 120.0
            };
            *last_frame = now;

            let effects = self.ui.tick(dt);
            self.apply_effects(effects, renderer);

            if animating || self.ui.dirty {
                self.ui.render(renderer);
                rendered = true;
            }

            if self.ui.is_animating() {
                let target_hz = perf::resolve_fps_target(
                    self.perf.detected_refresh_hz,
                    self.ui.config.target_fps,
                );
                let frame_budget_us = self.ui.desired_frame_us(target_hz);
                let spent_us = now.elapsed().as_micros() as u64;
                let frame_sleep = frame_budget_us.saturating_sub(spent_us).max(1_000);
                wait_us = Some(match self.ui.next_deadline_us() {
                    Some(d) => frame_sleep.min(d),
                    None => frame_sleep,
                });
            } else if let Some(d) = self.ui.next_deadline_us() {
                wait_us = Some(d);
            }
        } else if let Some(d) = self.ui.next_deadline_us() {
            wait_us = Some(d);
        }

        // Also wake on next clock minute boundary if clock is shown
        let clock_ms = if self.ui.config.show_clock {
            ms_until_next_minute() as i32
        } else {
            60_000
        };
        let timeout_ms = match wait_us {
            Some(us) => ((us / 1000).max(1) as i32).min(clock_ms),
            None => clock_ms,
        };
        (rendered, timeout_ms)
    }
}

fn anchor_for_config(cfg: &config::AppConfig) -> (bool, u8) {
    match cfg.dock_position.as_str() {
        "taskbar-left" => (true, 0),
        "top-left" => (false, 0),
        "top-right" => (false, 2),
        _ => (false, 1),
    }
}

fn current_unix_minute() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 60
}

fn ms_until_next_minute() -> u64 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let rem = 60 - (secs % 60);
    (rem * 1000 + 80).clamp(500, 61_000)
}

static QUIT_SIGNAL: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_posix_signal(_sig: libc::c_int) {
    QUIT_SIGNAL.store(true, Ordering::Relaxed);
}

pub fn run() {
    let Some(_lock) = SingleInstanceLock::acquire() else {
        eprintln!("Rustamic is already running.");
        return;
    };

    unsafe {
        libc::signal(libc::SIGINT, handle_posix_signal as *const () as usize);
        libc::signal(libc::SIGTERM, handle_posix_signal as *const () as usize);
    }

    // 1. Prefer native Wayland Layer-Shell (`zwlr_layer_shell_v1` — Hyprland, KDE Plasma 6, Sway, COSMIC, Wayfire)
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        match wayland_backend::run_wayland() {
            Ok(()) => return,
            Err(reason) => {
                eprintln!("Wayland Layer-Shell unavailable ({reason}); falling back to X11/XWayland.");
            }
        }
    }

    // 2. Universal X11 / XWayland fallback (Ubuntu GNOME via XWayland, Linux Mint, XFCE, i3, bspwm, Cinnamon...)
    if let Err(err) = x11_backend::run_x11() {
        eprintln!("Rustamic Linux error: {err}");
    }
}

// =========================================================================
// Backend 1: Native Wayland Layer-Shell (`zwlr_layer_shell_v1`)
// =========================================================================
mod wayland_backend {
    use super::*;
    use std::os::fd::AsFd;
    use wayland_client::protocol::{
        wl_buffer, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_region, wl_registry,
        wl_seat, wl_shm, wl_shm_pool, wl_surface,
    };
    use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
    use wayland_protocols_plasma::blur::client::{
        org_kde_kwin_blur, org_kde_kwin_blur_manager,
    };
    use wayland_protocols_wlr::layer_shell::v1::client::{
        zwlr_layer_shell_v1::{self, Layer},
        zwlr_layer_surface_v1::{self, Anchor, KeyboardInteractivity},
    };

    struct ShmBuffer {
        fd: OwnedFd,
        ptr: *mut u8,
        len: usize,
        width: u32,
        height: u32,
        wl_buf: wl_buffer::WlBuffer,
        pool: wl_shm_pool::WlShmPool,
    }

    impl ShmBuffer {
        fn new(
            shm: &wl_shm::WlShm,
            qh: &QueueHandle<WlState>,
            width: u32,
            height: u32,
        ) -> Result<Self, String> {
            let stride = width * 4;
            let len = (stride * height) as usize;
            let name = std::ffi::CString::new("rustamic-shm").unwrap();
            let raw_fd = unsafe { libc::memfd_create(name.as_ptr(), libc::MFD_CLOEXEC) };
            if raw_fd < 0 {
                return Err("memfd_create failed".to_string());
            }
            let fd = unsafe { OwnedFd::from_raw_fd(raw_fd) };
            if unsafe { libc::ftruncate(fd.as_raw_fd(), len as libc::off_t) } != 0 {
                return Err("ftruncate shm failed".to_string());
            }
            let ptr = unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    len,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    fd.as_raw_fd(),
                    0,
                )
            };
            if ptr == libc::MAP_FAILED {
                return Err("mmap shm failed".to_string());
            }
            let pool = shm.create_pool(fd.as_fd(), len as i32, qh, ());
            let wl_buf = pool.create_buffer(
                0,
                width as i32,
                height as i32,
                stride as i32,
                wl_shm::Format::Argb8888,
                qh,
                (),
            );
            Ok(Self {
                fd,
                ptr: ptr as *mut u8,
                len,
                width,
                height,
                wl_buf,
                pool,
            })
        }

        fn copy_from(&mut self, bgra: &[u8]) {
            let n = bgra.len().min(self.len);
            unsafe {
                std::ptr::copy_nonoverlapping(bgra.as_ptr(), self.ptr, n);
            }
        }
    }

    impl Drop for ShmBuffer {
        fn drop(&mut self) {
            self.wl_buf.destroy();
            self.pool.destroy();
            unsafe {
                let _ = libc::munmap(self.ptr as *mut _, self.len);
            }
            let _ = &self.fd;
        }
    }

    struct WlState {
        compositor: Option<wl_compositor::WlCompositor>,
        shm: Option<wl_shm::WlShm>,
        layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
        kde_blur_mgr: Option<org_kde_kwin_blur_manager::OrgKdeKwinBlurManager>,
        seat: Option<wl_seat::WlSeat>,
        pointer: Option<wl_pointer::WlPointer>,
        keyboard: Option<wl_keyboard::WlKeyboard>,
        surface: Option<wl_surface::WlSurface>,
        layer_surface: Option<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1>,
        kde_blur: Option<org_kde_kwin_blur::OrgKdeKwinBlur>,
        configured: bool,
        closed: bool,
        output_hz: u32,
        scale: i32,
        pointer_x: f32,
        pointer_y: f32,
        pointer_inside: bool,
        pending_events: Vec<WlInputEvent>,
    }

    enum WlInputEvent {
        Enter,
        Leave,
        Motion(f32, f32),
        ButtonDown(u32, f32, f32),
        ButtonUp(u32, f32, f32),
        Scroll(i32),
        KeyChar(char),
        Backspace,
        EnterKey,
        EscapeKey,
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for WlState {
        fn event(
            state: &mut Self,
            reg: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            if let wl_registry::Event::Global {
                name,
                interface,
                version,
            } = event
            {
                match interface.as_str() {
                    "wl_compositor" => {
                        state.compositor =
                            Some(reg.bind::<wl_compositor::WlCompositor, _, _>(name, version.min(5), qh, ()));
                    }
                    "wl_shm" => {
                        state.shm = Some(reg.bind::<wl_shm::WlShm, _, _>(name, 1, qh, ()));
                    }
                    "zwlr_layer_shell_v1" => {
                        state.layer_shell = Some(
                            reg.bind::<zwlr_layer_shell_v1::ZwlrLayerShellV1, _, _>(
                                name,
                                version.min(4),
                                qh,
                                (),
                            ),
                        );
                    }
                    "org_kde_kwin_blur_manager" => {
                        state.kde_blur_mgr = Some(
                            reg.bind::<org_kde_kwin_blur_manager::OrgKdeKwinBlurManager, _, _>(
                                name, 1, qh, (),
                            ),
                        );
                    }
                    "wl_seat" => {
                        state.seat =
                            Some(reg.bind::<wl_seat::WlSeat, _, _>(name, version.min(7), qh, ()));
                    }
                    "wl_output" => {
                        let _ = reg.bind::<wl_output::WlOutput, _, _>(name, version.min(4), qh, ());
                    }
                    _ => {}
                }
            }
        }
    }

    impl Dispatch<wl_compositor::WlCompositor, ()> for WlState {
        fn event(_: &mut Self, _: &wl_compositor::WlCompositor, _: wl_compositor::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }
    impl Dispatch<wl_shm::WlShm, ()> for WlState {
        fn event(_: &mut Self, _: &wl_shm::WlShm, _: wl_shm::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }
    impl Dispatch<wl_shm_pool::WlShmPool, ()> for WlState {
        fn event(_: &mut Self, _: &wl_shm_pool::WlShmPool, _: wl_shm_pool::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }
    impl Dispatch<wl_buffer::WlBuffer, ()> for WlState {
        fn event(_: &mut Self, _: &wl_buffer::WlBuffer, _: wl_buffer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }
    impl Dispatch<wl_region::WlRegion, ()> for WlState {
        fn event(_: &mut Self, _: &wl_region::WlRegion, _: wl_region::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }
    impl Dispatch<wl_surface::WlSurface, ()> for WlState {
        fn event(
            state: &mut Self,
            _: &wl_surface::WlSurface,
            event: wl_surface::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_surface::Event::PreferredBufferScale { factor } = event {
                state.scale = factor.clamp(1, 4);
            }
        }
    }
    impl Dispatch<zwlr_layer_shell_v1::ZwlrLayerShellV1, ()> for WlState {
        fn event(_: &mut Self, _: &zwlr_layer_shell_v1::ZwlrLayerShellV1, _: zwlr_layer_shell_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }
    impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, ()> for WlState {
        fn event(
            state: &mut Self,
            ls: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
            event: zwlr_layer_surface_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                zwlr_layer_surface_v1::Event::Configure { serial, .. } => {
                    ls.ack_configure(serial);
                    state.configured = true;
                }
                zwlr_layer_surface_v1::Event::Closed => {
                    state.closed = true;
                }
                _ => {}
            }
        }
    }
    impl Dispatch<org_kde_kwin_blur_manager::OrgKdeKwinBlurManager, ()> for WlState {
        fn event(_: &mut Self, _: &org_kde_kwin_blur_manager::OrgKdeKwinBlurManager, _: org_kde_kwin_blur_manager::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }
    impl Dispatch<org_kde_kwin_blur::OrgKdeKwinBlur, ()> for WlState {
        fn event(_: &mut Self, _: &org_kde_kwin_blur::OrgKdeKwinBlur, _: org_kde_kwin_blur::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }
    impl Dispatch<wl_output::WlOutput, ()> for WlState {
        fn event(
            state: &mut Self,
            _: &wl_output::WlOutput,
            event: wl_output::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_output::Event::Mode {
                    flags: WEnum::Value(f),
                    refresh,
                    ..
                } => {
                    if f.contains(wl_output::Mode::Current) && refresh > 0 {
                        let hz = ((refresh as f32) / 1000.0).round() as u32;
                        if (30..=500).contains(&hz) {
                            state.output_hz = state.output_hz.max(hz);
                        }
                    }
                }
                wl_output::Event::Scale { factor } if factor >= 1 => {
                    state.scale = state.scale.max(factor.min(4));
                }
                _ => {}
            }
        }
    }
    impl Dispatch<wl_seat::WlSeat, ()> for WlState {
        fn event(
            state: &mut Self,
            seat: &wl_seat::WlSeat,
            event: wl_seat::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            if let wl_seat::Event::Capabilities {
                capabilities: WEnum::Value(caps),
            } = event
            {
                if caps.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                    state.pointer = Some(seat.get_pointer(qh, ()));
                }
                if caps.contains(wl_seat::Capability::Keyboard) && state.keyboard.is_none() {
                    state.keyboard = Some(seat.get_keyboard(qh, ()));
                }
            }
        }
    }
    impl Dispatch<wl_pointer::WlPointer, ()> for WlState {
        fn event(
            state: &mut Self,
            _: &wl_pointer::WlPointer,
            event: wl_pointer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_pointer::Event::Enter {
                    surface_x,
                    surface_y,
                    ..
                } => {
                    state.pointer_x = surface_x as f32;
                    state.pointer_y = surface_y as f32;
                    state.pointer_inside = true;
                    state.pending_events.push(WlInputEvent::Enter);
                    state
                        .pending_events
                        .push(WlInputEvent::Motion(state.pointer_x, state.pointer_y));
                }
                wl_pointer::Event::Leave { .. } => {
                    state.pointer_inside = false;
                    state.pending_events.push(WlInputEvent::Leave);
                }
                wl_pointer::Event::Motion {
                    surface_x,
                    surface_y,
                    ..
                } => {
                    state.pointer_x = surface_x as f32;
                    state.pointer_y = surface_y as f32;
                    state
                        .pending_events
                        .push(WlInputEvent::Motion(state.pointer_x, state.pointer_y));
                }
                wl_pointer::Event::Button {
                    button,
                    state: WEnum::Value(s),
                    ..
                } => match s {
                    wl_pointer::ButtonState::Pressed => {
                        state.pending_events.push(WlInputEvent::ButtonDown(
                            button,
                            state.pointer_x,
                            state.pointer_y,
                        ));
                    }
                    wl_pointer::ButtonState::Released => {
                        state.pending_events.push(WlInputEvent::ButtonUp(
                            button,
                            state.pointer_x,
                            state.pointer_y,
                        ));
                    }
                    _ => {}
                },
                wl_pointer::Event::Axis {
                    axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                    value,
                    ..
                } => {
                    let delta = if value < 0.0 { 120 } else { -120 };
                    state.pending_events.push(WlInputEvent::Scroll(delta));
                }
                _ => {}
            }
        }
    }
    impl Dispatch<wl_keyboard::WlKeyboard, ()> for WlState {
        fn event(
            state: &mut Self,
            _: &wl_keyboard::WlKeyboard,
            event: wl_keyboard::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } = event
            {
                // Linux evdev keycodes for numeric/text Studio input fields
                match key {
                    1 => state.pending_events.push(WlInputEvent::EscapeKey),
                    14 => state.pending_events.push(WlInputEvent::Backspace),
                    28 | 96 => state.pending_events.push(WlInputEvent::EnterKey),
                    11 => state.pending_events.push(WlInputEvent::KeyChar('0')),
                    2..=10 => {
                        let digit = (b'1' + (key - 2) as u8) as char;
                        state.pending_events.push(WlInputEvent::KeyChar(digit));
                    }
                    12 => state.pending_events.push(WlInputEvent::KeyChar('-')),
                    52 => state.pending_events.push(WlInputEvent::KeyChar('.')),
                    57 => state.pending_events.push(WlInputEvent::KeyChar(' ')),
                    _ => {}
                }
            }
        }
    }

    fn apply_layer_anchor(
        ls: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        cfg: &config::AppConfig,
    ) {
        let (anchor, top, right, bottom, left) = match cfg.dock_position.as_str() {
            "top-left" => (Anchor::Top | Anchor::Left, 4, 0, 0, 8),
            "top-right" => (Anchor::Top | Anchor::Right, 4, 8, 0, 0),
            "taskbar-left" => (Anchor::Bottom | Anchor::Left, 0, 0, 8, 8),
            _ => (Anchor::Top, 4, 0, 0, 0),
        };
        ls.set_anchor(anchor);
        ls.set_margin(top, right, bottom, left);
    }

    fn update_input_and_blur_regions(
        compositor: &wl_compositor::WlCompositor,
        surface: &wl_surface::WlSurface,
        kde_blur: Option<&org_kde_kwin_blur::OrgKdeKwinBlur>,
        qh: &QueueHandle<WlState>,
        cap: RectF,
        visible: bool,
    ) {
        let input_region = compositor.create_region(qh, ());
        if visible && cap.w > 2.0 && cap.h > 2.0 {
            input_region.add(
                (cap.x - 2.0).floor().max(0.0) as i32,
                (cap.y - 2.0).floor().max(0.0) as i32,
                (cap.w + 4.0).ceil() as i32,
                (cap.h + 4.0).ceil() as i32,
            );
        }
        surface.set_input_region(Some(&input_region));
        input_region.destroy();

        if let Some(blur) = kde_blur {
            let blur_region = compositor.create_region(qh, ());
            if visible && cap.w > 2.0 && cap.h > 2.0 {
                blur_region.add(
                    cap.x.round().max(0.0) as i32,
                    cap.y.round().max(0.0) as i32,
                    cap.w.round() as i32,
                    cap.h.round() as i32,
                );
            }
            blur.set_region(Some(&blur_region));
            blur.commit();
            blur_region.destroy();
        }
    }

    pub fn run_wayland() -> Result<(), String> {
        let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        let _registry = conn.display().get_registry(&qh, ());

        let mut wl = WlState {
            compositor: None,
            shm: None,
            layer_shell: None,
            kde_blur_mgr: None,
            seat: None,
            pointer: None,
            keyboard: None,
            surface: None,
            layer_surface: None,
            kde_blur: None,
            configured: false,
            closed: false,
            output_hz: 60,
            scale: 1,
            pointer_x: 0.0,
            pointer_y: 0.0,
            pointer_inside: false,
            pending_events: Vec::new(),
        };

        queue.roundtrip(&mut wl).map_err(|e| e.to_string())?;
        queue.roundtrip(&mut wl).map_err(|e| e.to_string())?;

        let compositor = wl
            .compositor
            .clone()
            .ok_or_else(|| "missing wl_compositor".to_string())?;
        let shm = wl.shm.clone().ok_or_else(|| "missing wl_shm".to_string())?;
        let layer_shell = wl
            .layer_shell
            .clone()
            .ok_or_else(|| "compositor does not expose zwlr_layer_shell_v1".to_string())?;

        let wake = WakePipe::new()?;
        let mut core = CoreRuntime::new(wake.write_raw(), wl.output_hz);

        let surface = compositor.create_surface(&qh, ());
        let ls = layer_shell.get_layer_surface(
            &surface,
            None,
            Layer::Overlay,
            "rustamic".to_string(),
            &qh,
            (),
        );
        ls.set_size(CANVAS_W as u32, CANVAS_H as u32);
        ls.set_exclusive_zone(-1);
        ls.set_keyboard_interactivity(KeyboardInteractivity::None);
        apply_layer_anchor(&ls, &core.ui.config);

        let kde_blur = wl
            .kde_blur_mgr
            .as_ref()
            .map(|mgr| mgr.create(&surface, &qh, ()));

        surface.commit();
        wl.surface = Some(surface.clone());
        wl.layer_surface = Some(ls.clone());
        wl.kde_blur = kde_blur.clone();

        while !wl.configured && !wl.closed {
            queue.blocking_dispatch(&mut wl).map_err(|e| e.to_string())?;
        }
        if wl.closed {
            return Ok(());
        }

        let mut cur_scale = wl.scale.max(1);
        let mut phys_w = (CANVAS_W as u32) * cur_scale as u32;
        let mut phys_h = (CANVAS_H as u32) * cur_scale as u32;
        let mut renderer = NativeRenderer::new(phys_w, phys_h, 96.0 * cur_scale as f32)?;
        let mut shm_buf = ShmBuffer::new(&shm, &qh, phys_w, phys_h)?;
        let mut last_frame = Instant::now();
        let mut last_cap = RectF {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        };
        let mut was_visible = true;
        let mut btn_drag_armed = false;

        loop {
            if QUIT_SIGNAL.load(Ordering::Relaxed) || core.should_quit || wl.closed {
                break;
            }
            wake.drain();
            let _ = queue.dispatch_pending(&mut wl);

            if wl.scale.max(1) != cur_scale {
                cur_scale = wl.scale.max(1);
                phys_w = (CANVAS_W as u32) * cur_scale as u32;
                phys_h = (CANVAS_H as u32) * cur_scale as u32;
                renderer.resize(phys_w, phys_h, 96.0 * cur_scale as f32);
                if let Ok(nb) = ShmBuffer::new(&shm, &qh, phys_w, phys_h) {
                    shm_buf = nb;
                }
                core.ui.dirty = true;
            }

            let input_evs = std::mem::take(&mut wl.pending_events);
            for ev in input_evs {
                match ev {
                    WlInputEvent::Enter => core.ui.on_hover_enter(),
                    WlInputEvent::Leave => {
                        btn_drag_armed = false;
                        core.ui.on_hover_leave();
                    }
                    WlInputEvent::Motion(x, y) => {
                        let eff = core.ui.on_mouse_move(x, y);
                        core.apply_effects(eff, &mut renderer);
                    }
                    WlInputEvent::ButtonDown(btn, x, y) => {
                        // Linux BTN_LEFT = 272, BTN_MIDDLE = 274
                        if btn == 272 {
                            let (eff, can_drag) = core.ui.on_mouse_down(x, y);
                            core.apply_effects(eff, &mut renderer);
                            btn_drag_armed = can_drag;
                        } else if btn == 274 {
                            core.media_ctrl.send(MediaCommand::TogglePlay);
                        }
                    }
                    WlInputEvent::ButtonUp(btn, x, y) => {
                        if btn == 272 {
                            if btn_drag_armed {
                                btn_drag_armed = false;
                                core.handle_capsule_click(x, y);
                            } else {
                                let eff = core.ui.on_mouse_up(x);
                                core.apply_effects(eff, &mut renderer);
                            }
                        }
                    }
                    WlInputEvent::Scroll(delta) => {
                        let eff = core.ui.on_wheel(delta);
                        core.apply_effects(eff, &mut renderer);
                    }
                    WlInputEvent::KeyChar(ch) => {
                        let eff = core.ui.on_char(ch);
                        core.apply_effects(eff, &mut renderer);
                    }
                    WlInputEvent::Backspace => {
                        let eff = core.ui.on_char('\u{0008}');
                        core.apply_effects(eff, &mut renderer);
                    }
                    WlInputEvent::EnterKey => {
                        let eff = core.ui.on_char('\r');
                        core.apply_effects(eff, &mut renderer);
                    }
                    WlInputEvent::EscapeKey => {
                        let eff = core.ui.on_char('\u{001b}');
                        core.apply_effects(eff, &mut renderer);
                    }
                }
            }

            if core.reposition_requested {
                core.reposition_requested = false;
                apply_layer_anchor(&ls, &core.ui.config);
                surface.commit();
            }
            if let Some(focusable) = core.focusable_requested.take() {
                ls.set_keyboard_interactivity(if focusable {
                    KeyboardInteractivity::OnDemand
                } else {
                    KeyboardInteractivity::None
                });
                surface.commit();
            }

            let (rendered, timeout_ms) = core.step(&mut renderer, &mut last_frame);
            let cap = core.ui.capsule_rect;
            let cap_changed = was_visible != core.visible
                || (cap.x - last_cap.x).abs() > 0.5
                || (cap.y - last_cap.y).abs() > 0.5
                || (cap.w - last_cap.w).abs() > 0.5
                || (cap.h - last_cap.h).abs() > 0.5;

            if rendered || cap_changed {
                if !core.visible {
                    renderer.begin_frame("crisp");
                }
                if cur_scale > 1 {
                    surface.set_buffer_scale(cur_scale);
                }
                shm_buf.copy_from(renderer.as_bgra_premul());
                surface.attach(Some(&shm_buf.wl_buf), 0, 0);
                surface.damage_buffer(0, 0, shm_buf.width as i32, shm_buf.height as i32);
                if cap_changed {
                    update_input_and_blur_regions(
                        &compositor,
                        &surface,
                        kde_blur.as_ref(),
                        &qh,
                        cap,
                        core.visible,
                    );
                    last_cap = cap;
                    was_visible = core.visible;
                }
                surface.commit();
            }

            let _ = conn.flush();
            if let Some(guard) = queue.prepare_read() {
                let wl_fd = guard.connection_fd().as_raw_fd();
                let mut fds = [
                    libc::pollfd {
                        fd: wl_fd,
                        events: libc::POLLIN,
                        revents: 0,
                    },
                    libc::pollfd {
                        fd: wake.read_raw(),
                        events: libc::POLLIN,
                        revents: 0,
                    },
                ];
                let ready = unsafe { libc::poll(fds.as_mut_ptr(), 2, timeout_ms) };
                if ready > 0 && (fds[0].revents & libc::POLLIN) != 0 {
                    let _ = guard.read();
                } else {
                    drop(guard);
                }
            }
        }

        if let Some(b) = kde_blur {
            b.release();
        }
        ls.destroy();
        surface.destroy();
        let _ = conn.flush();
        Ok(())
    }
}

// =========================================================================
// Backend 2: Native X11 / XWayland Fallback (`x11rb`)
// Works on Ubuntu GNOME (via XWayland), Linux Mint, XFCE, i3, bspwm, MATE...
// =========================================================================
mod x11_backend {
    use super::*;
    use x11rb::connection::Connection as X11Connection;
    use x11rb::protocol::randr::ConnectionExt as RandrExt;
    use x11rb::protocol::shape::{self, ConnectionExt as ShapeExt};
    use x11rb::protocol::xproto::{
        AtomEnum, ColormapAlloc, ConfigureWindowAux, ConnectionExt, CreateGCAux, CreateWindowAux,
        EventMask, ImageFormat, PropMode, Rectangle, VisualClass, WindowClass,
    };
    use x11rb::protocol::Event;
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as WrapperExt;

    fn intern(conn: &RustConnection, name: &str) -> u32 {
        conn.intern_atom(false, name.as_bytes())
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| r.atom)
            .unwrap_or(0)
    }

    fn find_argb_visual(screen: &x11rb::protocol::xproto::Screen) -> Option<(u8, u32)> {
        for depth in &screen.allowed_depths {
            if depth.depth == 32 {
                for vis in &depth.visuals {
                    if vis.class == VisualClass::TRUE_COLOR {
                        return Some((32, vis.visual_id));
                    }
                }
            }
        }
        None
    }

    fn detect_primary_monitor(conn: &RustConnection, root: u32, fallback_w: i32, fallback_h: i32) -> (i32, i32, i32, i32, u32) {
        let mut hz = 60u32;
        if let Ok(res_cookie) = conn.randr_get_screen_resources_current(root) {
            if let Ok(res) = res_cookie.reply() {
                if let Ok(out_cookie) = conn.randr_get_output_primary(root) {
                    if let Ok(primary) = out_cookie.reply() {
                        if let Ok(oi) = conn.randr_get_output_info(primary.output, res.config_timestamp) {
                            if let Ok(info) = oi.reply() {
                                if info.crtc != 0 {
                                    if let Ok(cc) = conn.randr_get_crtc_info(info.crtc, res.config_timestamp) {
                                        if let Ok(crtc) = cc.reply() {
                                            if let Some(mode) = res.modes.iter().find(|m| m.id == crtc.mode) {
                                                let denom = (mode.htotal as u64) * (mode.vtotal as u64);
                                                if let Some(computed) =
                                                    (mode.dot_clock as u64 + denom / 2).checked_div(denom)
                                                {
                                                    let computed = computed as u32;
                                                    if (30..=500).contains(&computed) {
                                                        hz = computed;
                                                    }
                                                }
                                            }
                                            if crtc.width > 0 && crtc.height > 0 {
                                                return (
                                                    crtc.x as i32,
                                                    crtc.y as i32,
                                                    crtc.width as i32,
                                                    crtc.height as i32,
                                                    hz,
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        (0, 0, fallback_w.max(800), fallback_h.max(600), hz)
    }

    fn compute_x11_pos(
        cfg: &config::AppConfig,
        mon: (i32, i32, i32, i32),
        w: i32,
        h: i32,
    ) -> (i32, i32) {
        let (mx, my, mw, mh) = mon;
        let (x, y) = match cfg.dock_position.as_str() {
            "top-left" => (mx, my),
            "top-right" => (mx + mw - w, my),
            "taskbar-left" => (mx, my + mh - h - 8),
            "custom" if cfg.custom_screen_x.is_some() && cfg.custom_screen_y.is_some() => (
                cfg.custom_screen_x.unwrap_or(mx + (mw - w) / 2),
                cfg.custom_screen_y.unwrap_or(my),
            ),
            _ => (mx + (mw - w) / 2, my),
        };
        let cx = if mw >= w { x.clamp(mx, mx + mw - w) } else { mx };
        let cy = if mh >= h { y.clamp(my, my + mh - h) } else { my };
        (cx, cy)
    }

    fn update_xshape_input(conn: &RustConnection, win: u32, cap: RectF, visible: bool) {
        let rects = if visible && cap.w > 2.0 && cap.h > 2.0 {
            vec![Rectangle {
                x: (cap.x - 2.0).floor().max(0.0) as i16,
                y: (cap.y - 2.0).floor().max(0.0) as i16,
                width: (cap.w + 4.0).ceil() as u16,
                height: (cap.h + 4.0).ceil() as u16,
            }]
        } else {
            Vec::new()
        };
        let _ = conn.shape_rectangles(
            shape::SO::SET,
            shape::SK::INPUT,
            x11rb::protocol::xproto::ClipOrdering::UNSORTED,
            win,
            0,
            0,
            &rects,
        );
    }

    pub fn run_x11() -> Result<(), String> {
        let (conn, screen_num) = RustConnection::connect(None).map_err(|e| e.to_string())?;
        let screen = &conn.setup().roots[screen_num];
        let root = screen.root;
        let (depth, visual_id) =
            find_argb_visual(screen).unwrap_or((screen.root_depth, screen.root_visual));

        let mon = detect_primary_monitor(
            &conn,
            root,
            screen.width_in_pixels as i32,
            screen.height_in_pixels as i32,
        );
        let mon_rect = (mon.0, mon.1, mon.2, mon.3);
        let mon_hz = mon.4;

        let wake = WakePipe::new()?;
        let mut core = CoreRuntime::new(wake.write_raw(), mon_hz);

        let win_w = CANVAS_W as u16;
        let win_h = CANVAS_H as u16;
        let (mut win_x, mut win_y) =
            compute_x11_pos(&core.ui.config, mon_rect, win_w as i32, win_h as i32);

        let colormap = conn.generate_id().map_err(|e| e.to_string())?;
        conn.create_colormap(ColormapAlloc::NONE, colormap, root, visual_id)
            .map_err(|e| e.to_string())?;

        let win = conn.generate_id().map_err(|e| e.to_string())?;
        let values = CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .colormap(colormap)
            .override_redirect(0)
            .event_mask(
                EventMask::EXPOSURE
                    | EventMask::POINTER_MOTION
                    | EventMask::ENTER_WINDOW
                    | EventMask::LEAVE_WINDOW
                    | EventMask::BUTTON_PRESS
                    | EventMask::BUTTON_RELEASE
                    | EventMask::KEY_PRESS,
            );
        conn.create_window(
            depth,
            win,
            root,
            win_x as i16,
            win_y as i16,
            win_w,
            win_h,
            0,
            WindowClass::INPUT_OUTPUT,
            visual_id,
            &values,
        )
        .map_err(|e| e.to_string())?;

        // Set EWMH dock/topmost/sticky/skip-taskbar hints for universal X11 & XWayland WMs
        let wm_type = intern(&conn, "_NET_WM_WINDOW_TYPE");
        let wm_type_dock = intern(&conn, "_NET_WM_WINDOW_TYPE_DOCK");
        let wm_state = intern(&conn, "_NET_WM_STATE");
        let state_above = intern(&conn, "_NET_WM_STATE_ABOVE");
        let state_sticky = intern(&conn, "_NET_WM_STATE_STICKY");
        let state_skip_tb = intern(&conn, "_NET_WM_STATE_SKIP_TASKBAR");
        let state_skip_pg = intern(&conn, "_NET_WM_STATE_SKIP_PAGER");
        let _ = conn.change_property32(
            PropMode::REPLACE,
            win,
            wm_type,
            AtomEnum::ATOM,
            &[wm_type_dock],
        );
        let _ = conn.change_property32(
            PropMode::REPLACE,
            win,
            wm_state,
            AtomEnum::ATOM,
            &[state_above, state_sticky, state_skip_tb, state_skip_pg],
        );
        let _ = conn.change_property8(
            PropMode::REPLACE,
            win,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            b"Rustamic",
        );

        let gc = conn.generate_id().map_err(|e| e.to_string())?;
        conn.create_gc(gc, win, &CreateGCAux::new())
            .map_err(|e| e.to_string())?;

        let mut renderer = NativeRenderer::new(win_w as u32, win_h as u32, 96.0)?;
        core.ui.render(&mut renderer);
        update_xshape_input(&conn, win, core.ui.capsule_rect, true);
        conn.map_window(win).map_err(|e| e.to_string())?;
        let _ = conn.configure_window(
            win,
            &ConfigureWindowAux::new().x(win_x).y(win_y),
        );
        let _ = conn.flush();

        let mut last_frame = Instant::now();
        let mut last_cap = core.ui.capsule_rect;
        let mut was_visible = true;
        let mut drag_armed = false;
        let mut drag_active = false;
        let mut drag_start_root = (0i32, 0i32);
        let mut drag_start_win = (win_x, win_y);

        loop {
            if QUIT_SIGNAL.load(Ordering::Relaxed) || core.should_quit {
                break;
            }
            wake.drain();

            while let Ok(Some(ev)) = conn.poll_for_event() {
                match ev {
                    Event::Expose(_) => core.ui.dirty = true,
                    Event::EnterNotify(_) => core.ui.on_hover_enter(),
                    Event::LeaveNotify(_) => {
                        if !drag_active {
                            core.ui.on_hover_leave();
                        }
                    }
                    Event::MotionNotify(m) => {
                        if drag_armed {
                            let dx = m.root_x as i32 - drag_start_root.0;
                            let dy = m.root_y as i32 - drag_start_root.1;
                            if !drag_active
                                && !core.ui.config.lock_position
                                && (dx.abs() + dy.abs() > 5)
                            {
                                drag_active = true;
                                core.ui.hover_open_at = None;
                            }
                            if drag_active {
                                win_x = drag_start_win.0 + dx;
                                win_y = drag_start_win.1 + dy;
                                let _ = conn.configure_window(
                                    win,
                                    &ConfigureWindowAux::new().x(win_x).y(win_y),
                                );
                                continue;
                            }
                        }
                        let eff = core.ui.on_mouse_move(m.event_x as f32, m.event_y as f32);
                        core.apply_effects(eff, &mut renderer);
                    }
                    Event::ButtonPress(b) => match b.detail {
                        1 => {
                            let (eff, can_drag) =
                                core.ui.on_mouse_down(b.event_x as f32, b.event_y as f32);
                            core.apply_effects(eff, &mut renderer);
                            if can_drag {
                                drag_armed = true;
                                drag_active = false;
                                drag_start_root = (b.root_x as i32, b.root_y as i32);
                                drag_start_win = (win_x, win_y);
                            }
                        }
                        2 => core.media_ctrl.send(MediaCommand::TogglePlay),
                        4 => {
                            let eff = core.ui.on_wheel(120);
                            core.apply_effects(eff, &mut renderer);
                        }
                        5 => {
                            let eff = core.ui.on_wheel(-120);
                            core.apply_effects(eff, &mut renderer);
                        }
                        _ => {}
                    },
                    Event::ButtonRelease(b) if b.detail == 1 => {
                        if drag_armed {
                            let was_drag = drag_active;
                            drag_armed = false;
                            drag_active = false;
                            if was_drag {
                                core.ui.config.dock_position = "custom".to_string();
                                core.ui.config.custom_screen_x = Some(win_x);
                                core.ui.config.custom_screen_y = Some(win_y);
                                let _ = config::save_config(&core.ui.config);
                            } else {
                                core.handle_capsule_click(b.event_x as f32, b.event_y as f32);
                            }
                        } else {
                            let eff = core.ui.on_mouse_up(b.event_x as f32);
                            core.apply_effects(eff, &mut renderer);
                        }
                    }
                    Event::KeyPress(k) => {
                        // X11 keycodes = evdev + 8
                        let evdev = k.detail.saturating_sub(8);
                        match evdev {
                            1 => {
                                let eff = core.ui.on_char('\u{001b}');
                                core.apply_effects(eff, &mut renderer);
                            }
                            14 => {
                                let eff = core.ui.on_char('\u{0008}');
                                core.apply_effects(eff, &mut renderer);
                            }
                            28 | 96 => {
                                let eff = core.ui.on_char('\r');
                                core.apply_effects(eff, &mut renderer);
                            }
                            11 => {
                                let eff = core.ui.on_char('0');
                                core.apply_effects(eff, &mut renderer);
                            }
                            2..=10 => {
                                let ch = (b'1' + (evdev - 2)) as char;
                                let eff = core.ui.on_char(ch);
                                core.apply_effects(eff, &mut renderer);
                            }
                            12 => {
                                let eff = core.ui.on_char('-');
                                core.apply_effects(eff, &mut renderer);
                            }
                            52 => {
                                let eff = core.ui.on_char('.');
                                core.apply_effects(eff, &mut renderer);
                            }
                            57 => {
                                let eff = core.ui.on_char(' ');
                                core.apply_effects(eff, &mut renderer);
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }

            if core.reposition_requested {
                core.reposition_requested = false;
                let (nx, ny) =
                    compute_x11_pos(&core.ui.config, mon_rect, win_w as i32, win_h as i32);
                win_x = nx;
                win_y = ny;
                let _ = conn.configure_window(
                    win,
                    &ConfigureWindowAux::new().x(win_x).y(win_y),
                );
            }

            let (rendered, timeout_ms) = core.step(&mut renderer, &mut last_frame);
            let cap = core.ui.capsule_rect;
            let cap_changed = was_visible != core.visible
                || (cap.x - last_cap.x).abs() > 0.5
                || (cap.y - last_cap.y).abs() > 0.5
                || (cap.w - last_cap.w).abs() > 0.5
                || (cap.h - last_cap.h).abs() > 0.5;

            if rendered || cap_changed {
                if !core.visible {
                    renderer.begin_frame("crisp");
                }
                let (rw, rh) = renderer.size();
                let bgra = renderer.as_bgra_premul();
                // Send in 64-row strips so each X11 PutImage request stays well below max-request-size
                let strip_rows = 64u32;
                let row_bytes = (rw * 4) as usize;
                let mut y = 0u32;
                while y < rh {
                    let rows = strip_rows.min(rh - y);
                    let start = (y as usize) * row_bytes;
                    let end = start + (rows as usize) * row_bytes;
                    let _ = conn.put_image(
                        ImageFormat::Z_PIXMAP,
                        win,
                        gc,
                        rw as u16,
                        rows as u16,
                        0,
                        y as i16,
                        0,
                        depth,
                        &bgra[start..end],
                    );
                    y += rows;
                }
                if cap_changed {
                    update_xshape_input(&conn, win, cap, core.visible);
                    last_cap = cap;
                    was_visible = core.visible;
                }
                let _ = conn.flush();
            }

            let x_fd = conn.stream().as_raw_fd();
            let mut fds = [
                libc::pollfd {
                    fd: x_fd,
                    events: libc::POLLIN,
                    revents: 0,
                },
                libc::pollfd {
                    fd: wake.read_raw(),
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            let _ = unsafe { libc::poll(fds.as_mut_ptr(), 2, timeout_ms) };
        }

        let _ = conn.destroy_window(win);
        let _ = conn.free_gc(gc);
        let _ = conn.free_colormap(colormap);
        let _ = conn.flush();
        Ok(())
    }
}
