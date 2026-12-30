use std::collections::VecDeque;
use std::sync::{mpsc, Arc, Mutex};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlCenterState {
    pub brightness: u8,
    pub brightness_supported: bool,
    pub wifi_available: bool,
    pub wifi_on: bool,
    pub wifi_busy: bool,
    pub bluetooth_available: bool,
    pub bluetooth_on: bool,
    pub bluetooth_busy: bool,
    /// Connected Wi-Fi network and Bluetooth device, when Windows tells us.
    pub wifi_name: Option<String>,
    pub bluetooth_name: Option<String>,
    pub power_saver_on: bool,
    pub power_mode_supported: bool,
    pub loaded: bool,
}

impl Default for ControlCenterState {
    fn default() -> Self {
        Self {
            brightness: 100,
            brightness_supported: false,
            wifi_available: false,
            wifi_on: false,
            wifi_busy: false,
            bluetooth_available: false,
            bluetooth_on: false,
            bluetooth_busy: false,
            wifi_name: None,
            bluetooth_name: None,
            power_saver_on: false,
            power_mode_supported: false,
            loaded: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ControlCenterCmd {
    Refresh,
    SetBrightness(u8),
    ToggleWifi,
    ToggleBluetooth,
    TogglePowerSaver,
    LockScreen,
}

pub struct ControlCenterController {
    pub latest: Arc<Mutex<ControlCenterState>>,
    tx: Option<mpsc::Sender<ControlCenterCmd>>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl ControlCenterController {
    pub fn refresh(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(ControlCenterCmd::Refresh);
        }
    }

    pub fn set_brightness(&self, pct: u8) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(ControlCenterCmd::SetBrightness(pct.min(100)));
        }
    }

    pub fn toggle_wifi(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(ControlCenterCmd::ToggleWifi);
        }
    }

    pub fn toggle_bluetooth(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(ControlCenterCmd::ToggleBluetooth);
        }
    }

    pub fn toggle_power_saver(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(ControlCenterCmd::TogglePowerSaver);
        }
    }

    pub fn lock_screen(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(ControlCenterCmd::LockScreen);
        }
    }
}

impl Drop for ControlCenterController {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(target_os = "windows")]
pub fn start_control_center_service(hwnd_raw: isize, msg_id: u32) -> ControlCenterController {
    start_control_center_inner(
        hwnd_raw,
        Arc::new(move || unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                windows::Win32::Foundation::HWND(hwnd_raw as *mut std::ffi::c_void),
                msg_id,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
            );
        }),
    )
}

#[cfg(not(target_os = "windows"))]
pub fn start_control_center_service(
    wake: Arc<dyn Fn() + Send + Sync>,
) -> ControlCenterController {
    start_control_center_inner(0, wake)
}

fn start_control_center_inner(
    hwnd_raw: isize,
    wake_ui: Arc<dyn Fn() + Send + Sync>,
) -> ControlCenterController {
    let latest = Arc::new(Mutex::new(ControlCenterState::default()));
    let (tx, rx) = mpsc::channel::<ControlCenterCmd>();
    let latest_bg = latest.clone();

    let worker = std::thread::Builder::new()
        .name("control-center".to_string())
        .spawn(move || {
            let mut backend = PlatformBackend::new(hwnd_raw);
            let mut pending: VecDeque<ControlCenterCmd> = VecDeque::new();

            loop {
                let first = if let Some(cmd) = pending.pop_front() {
                    cmd
                } else {
                    match rx.recv() {
                        Ok(cmd) => cmd,
                        Err(_) => break,
                    }
                };

                // coalesce rapid slider drags while preserving discrete button commands
                let mut latest_bright = match first {
                    ControlCenterCmd::SetBrightness(p) => Some(p),
                    _ => {
                        pending.push_back(first);
                        None
                    }
                };
                while let Ok(next) = rx.try_recv() {
                    match next {
                        ControlCenterCmd::SetBrightness(p) => latest_bright = Some(p),
                        other => pending.push_back(other),
                    }
                }

                while let Some(cmd) = pending.pop_front() {
                    match cmd {
                        ControlCenterCmd::Refresh => {
                            let st = backend.query_state();
                            if let Ok(mut g) = latest_bg.lock() {
                                *g = st;
                            }
                            wake_ui();
                        }
                        ControlCenterCmd::ToggleWifi => {
                            if let Ok(mut g) = latest_bg.lock() {
                                g.wifi_busy = true;
                            }
                            wake_ui();
                            backend.toggle_wifi();
                            let st = backend.query_state();
                            if let Ok(mut g) = latest_bg.lock() {
                                *g = st;
                            }
                            wake_ui();
                        }
                        ControlCenterCmd::ToggleBluetooth => {
                            if let Ok(mut g) = latest_bg.lock() {
                                g.bluetooth_busy = true;
                            }
                            wake_ui();
                            backend.toggle_bluetooth();
                            let st = backend.query_state();
                            if let Ok(mut g) = latest_bg.lock() {
                                *g = st;
                            }
                            wake_ui();
                        }
                        ControlCenterCmd::TogglePowerSaver => {
                            backend.toggle_power_saver();
                            let st = backend.query_state();
                            if let Ok(mut g) = latest_bg.lock() {
                                *g = st;
                            }
                            wake_ui();
                        }
                        ControlCenterCmd::LockScreen => {
                            backend.lock_screen();
                        }
                        ControlCenterCmd::SetBrightness(p) => {
                            latest_bright = Some(p);
                        }
                    }
                }

                if let Some(pct) = latest_bright {
                    if backend.set_brightness(pct) {
                        let mut should_wake = false;
                        if let Ok(mut g) = latest_bg.lock() {
                            if !g.brightness_supported || !g.loaded {
                                should_wake = true;
                            }
                            g.brightness = pct;
                            g.brightness_supported = true;
                            g.loaded = true;
                        }
                        if should_wake {
                            wake_ui();
                        }
                    }
                }
            }
        })
        .ok();

    ControlCenterController {
        latest,
        tx: Some(tx),
        worker,
    }
}

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub(crate) fn scale_gamma_ramp(baseline: &[u16; 768], pct: u8) -> [u16; 768] {
    if pct >= 100 {
        return *baseline;
    }
    let factor = 0.35 + 0.65 * (pct as f32 / 100.0);
    let mut out = [0u16; 768];
    for (dst, &src) in out.iter_mut().zip(baseline.iter()) {
        *dst = (src as f32 * factor).round().clamp(0.0, 65535.0) as u16;
    }
    out
}

#[cfg(target_os = "windows")]
mod platform {
    use super::{scale_gamma_ramp, ControlCenterState};
    use std::sync::mpsc;
    use std::time::Duration;
    use windows::core::{w, BSTR, GUID, PCSTR, PCWSTR, VARIANT};
    use windows::Devices::Radios::{Radio, RadioKind, RadioState};
    use windows::Foundation::{AsyncOperationCompletedHandler, AsyncStatus, IAsyncOperation};
    use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
    use windows::Win32::Devices::Bluetooth::{
        BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS,
    };
    use windows::Win32::Devices::Display::{
        DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
        GetPhysicalMonitorsFromHMONITOR, GetVCPFeatureAndVCPFeatureReply, SetMonitorBrightness,
        SetVCPFeature, PHYSICAL_MONITOR,
    };
    use windows::Win32::Foundation::{BOOL, HLOCAL, HWND, LPARAM, HANDLE, LocalFree, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        CreateDCW, DeleteDC, EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint,
        MonitorFromWindow, HDC, HMONITOR, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
        MONITOR_DEFAULTTOPRIMARY,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
        SAFEARRAY,
    };
    use windows::Win32::System::LibraryLoader::{
        GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };
    use windows::Win32::System::Ole::{
        SafeArrayAccessData, SafeArrayGetDim, SafeArrayGetLBound, SafeArrayGetUBound,
        SafeArrayUnaccessData,
    };
    use windows::Win32::System::Power::{
        GetSystemPowerStatus, PowerGetActiveScheme, PowerSetActiveScheme, SYSTEM_POWER_STATUS,
    };
    use windows::Win32::System::Registry::HKEY;
    use windows::Win32::System::Shutdown::LockWorkStation;
    use windows::Win32::System::Wmi::{
        IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
        WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_GENERIC_FLAG_TYPE,
    };

    const RPC_C_AUTHN_WINNT: u32 = 10;
    const RPC_C_AUTHZ_NONE: u32 = 0;
    const WMI_NEXT_TIMEOUT_MS: i32 = 2_000;
    const WINRT_RADIO_TIMEOUT: Duration = Duration::from_millis(2_500);

    fn await_winrt_op<T: windows::core::RuntimeType + 'static>(
        op: &IAsyncOperation<T>,
        timeout: Duration,
    ) -> Option<T> {
        if op.Status().ok() == Some(AsyncStatus::Completed) {
            return op.GetResults().ok();
        }
        let (tx, rx) = mpsc::sync_channel::<()>(1);
        let handler = AsyncOperationCompletedHandler::<T>::new(move |_, _| {
            let _ = tx.try_send(());
            Ok(())
        });
        if op.SetCompleted(&handler).is_err() {
            return None;
        }
        if op.Status().ok() == Some(AsyncStatus::Completed) || rx.recv_timeout(timeout).is_ok() {
            op.GetResults().ok()
        } else {
            let _ = op.Cancel();
            None
        }
    }

    const GUID_OVERLAY_BATTERY_SAVER: GUID =
        GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a);
    const GUID_OVERLAY_BALANCED: GUID = GUID::from_u128(0x00000000_0000_0000_0000_000000000000);
    const GUID_MAX_POWER_SAVINGS: GUID = GUID::from_u128(0xa1841308_3541_4fab_bc81_f71556f20b4a);
    const GUID_TYPICAL_POWER_SAVINGS: GUID =
        GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e);

    const VCP_CODE_LUMINANCE: u8 = 0x10;

    type RawFarProc = unsafe extern "system" fn() -> isize;
    type FnGetOverlay = unsafe extern "system" fn(*mut GUID) -> u32;
    type FnSetOverlay = unsafe extern "system" fn(*const GUID) -> u32;
    type FnGetDeviceGammaRamp = unsafe extern "system" fn(HDC, *mut u16) -> i32;
    type FnSetDeviceGammaRamp = unsafe extern "system" fn(HDC, *const u16) -> i32;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum BrightnessBackend {
        LaptopIoctl,
        Wmi,
        Dxva2,
        Gamma,
    }

    pub struct PlatformBackend {
        hwnd_raw: isize,
        com_inited: bool,
        radio_access_requested: bool,
        wmi_services: Option<IWbemServices>,
        prev_scheme: Option<GUID>,
        get_overlay_fn: Option<FnGetOverlay>,
        set_overlay_fn: Option<FnSetOverlay>,
        gamma_get: Option<FnGetDeviceGammaRamp>,
        gamma_set: Option<FnSetDeviceGammaRamp>,
        gamma_baselines: Vec<(Vec<u16>, [u16; 768])>,
        gamma_pct: Option<u8>,
        wmi_levels: Option<Vec<u8>>,
        brightness_backend: Option<BrightnessBackend>,
    }

    impl PlatformBackend {
        pub fn new(hwnd_raw: isize) -> Self {
            let com_inited = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
            let (get_overlay_fn, set_overlay_fn) = unsafe { load_overlay_fns() };
            let (gamma_get, gamma_set) = unsafe { load_gamma_fns() };
            Self {
                hwnd_raw,
                com_inited,
                radio_access_requested: false,
                wmi_services: None,
                prev_scheme: None,
                get_overlay_fn,
                set_overlay_fn,
                gamma_get,
                gamma_set,
                gamma_baselines: Vec::new(),
                gamma_pct: None,
                wmi_levels: None,
                brightness_backend: None,
            }
        }

        pub fn query_state(&mut self) -> ControlCenterState {
            let (brightness, brightness_supported) = self.read_brightness();
            let (wifi_available, wifi_on, bluetooth_available, bluetooth_on) = self.read_radios();
            let (power_saver_on, power_mode_supported) = self.read_power_saver();
            ControlCenterState {
                brightness,
                brightness_supported,
                wifi_available,
                wifi_on,
                wifi_busy: false,
                bluetooth_available,
                bluetooth_on,
                bluetooth_busy: false,
                wifi_name: if wifi_on { connected_wifi_name() } else { None },
                bluetooth_name: if bluetooth_on { connected_bluetooth_name() } else { None },
                power_saver_on,
                power_mode_supported,
                loaded: true,
            }
        }

        pub fn set_brightness(&mut self, pct: u8) -> bool {
            let clamped = pct.min(100);
            // Fast path: reuse the previously detected working backend so dragging never
            // re-probes slow WMI/DDC/CI tiers on every frame.
            if let Some(kind) = self.brightness_backend {
                let ok = match kind {
                    BrightnessBackend::LaptopIoctl => {
                        crate::system::set_laptop_brightness(clamped)
                    }
                    BrightnessBackend::Wmi => self.set_brightness_wmi(clamped),
                    BrightnessBackend::Dxva2 => {
                        let mut any = false;
                        for hmon in self.enum_all_hmonitors() {
                            if self.set_dxva2_monitor(hmon, clamped) {
                                any = true;
                            }
                        }
                        any
                    }
                    BrightnessBackend::Gamma => self.set_brightness_gamma(clamped),
                };
                if ok {
                    if kind != BrightnessBackend::Gamma {
                        self.restore_gamma_baselines();
                    }
                    return true;
                }
                self.brightness_backend = None;
            }

            if crate::system::set_laptop_brightness(clamped) {
                self.brightness_backend = Some(BrightnessBackend::LaptopIoctl);
                self.restore_gamma_baselines();
                return true;
            }
            if self.set_brightness_wmi(clamped) {
                self.brightness_backend = Some(BrightnessBackend::Wmi);
                self.restore_gamma_baselines();
                return true;
            }
            let mut dxva_ok = false;
            for hmon in self.enum_all_hmonitors() {
                if self.set_dxva2_monitor(hmon, clamped) {
                    dxva_ok = true;
                }
            }
            if dxva_ok {
                self.brightness_backend = Some(BrightnessBackend::Dxva2);
                self.restore_gamma_baselines();
                return true;
            }
            if self.set_brightness_gamma(clamped) {
                self.brightness_backend = Some(BrightnessBackend::Gamma);
                return true;
            }
            false
        }

        pub fn toggle_wifi(&mut self) {
            self.toggle_radio(RadioKind::WiFi);
        }

        pub fn toggle_bluetooth(&mut self) {
            self.toggle_radio(RadioKind::Bluetooth);
        }

        pub fn toggle_power_saver(&mut self) {
            let (currently_on, _) = self.read_power_saver();
            unsafe {
                if currently_on {
                    if let Some(set_fn) = self.set_overlay_fn {
                        let _ = set_fn(&GUID_OVERLAY_BALANCED);
                    }
                    if let Some(active) = get_active_power_scheme() {
                        if active == GUID_MAX_POWER_SAVINGS {
                            let target = self.prev_scheme.unwrap_or(GUID_TYPICAL_POWER_SAVINGS);
                            let _ = PowerSetActiveScheme(HKEY::default(), Some(&target));
                        }
                    }
                } else {
                    let overlay_ok = self
                        .set_overlay_fn
                        .map(|f| f(&GUID_OVERLAY_BATTERY_SAVER) == 0)
                        .unwrap_or(false);
                    if !overlay_ok {
                        if let Some(active) = get_active_power_scheme() {
                            if active != GUID_MAX_POWER_SAVINGS {
                                self.prev_scheme = Some(active);
                            }
                        }
                        let _ =
                            PowerSetActiveScheme(HKEY::default(), Some(&GUID_MAX_POWER_SAVINGS));
                    }
                }
            }
        }

        pub fn lock_screen(&self) {
            unsafe {
                let _ = LockWorkStation();
            }
        }

        fn target_hmonitor(&self) -> HMONITOR {
            unsafe {
                if self.hwnd_raw != 0 {
                    let hwnd = HWND(self.hwnd_raw as *mut _);
                    let hm = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                    if !hm.is_invalid() {
                        return hm;
                    }
                }
                MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)
            }
        }

        fn enum_all_hmonitors(&self) -> Vec<HMONITOR> {
            unsafe extern "system" fn enum_proc(
                hmon: HMONITOR,
                _hdc: HDC,
                _rect: *mut RECT,
                lparam: LPARAM,
            ) -> BOOL {
                let list = &mut *(lparam.0 as *mut Vec<HMONITOR>);
                list.push(hmon);
                BOOL(1)
            }

            let mut list: Vec<HMONITOR> = Vec::new();
            unsafe {
                let _ = EnumDisplayMonitors(
                    HDC::default(),
                    None,
                    Some(enum_proc),
                    LPARAM((&mut list as *mut Vec<HMONITOR>) as isize),
                );
            }
            let target = self.target_hmonitor();
            if list.is_empty() {
                if !target.is_invalid() {
                    list.push(target);
                }
                return list;
            }
            if !target.is_invalid() {
                if let Some(pos) = list.iter().position(|&h| h == target) {
                    if pos > 0 {
                        list.swap(0, pos);
                    }
                }
            }
            list
        }

        fn read_brightness(&mut self) -> (u8, bool) {
            let target = self.target_hmonitor();
            if let Some(b) = self.read_dxva2_monitor(target) {
                return (b, true);
            }
            if let Some(b) = crate::system::read_laptop_brightness() {
                return (b, true);
            }
            for hmon in self.enum_all_hmonitors() {
                if hmon != target {
                    if let Some(b) = self.read_dxva2_monitor(hmon) {
                        return (b, true);
                    }
                }
            }
            if let Some(b) = self.read_brightness_wmi() {
                return (b, true);
            }
            if self.ensure_gamma_baselines() {
                return (self.gamma_pct.unwrap_or(100), true);
            }
            (100, false)
        }

        fn read_dxva2_monitor(&self, hmon: HMONITOR) -> Option<u8> {
            if hmon.is_invalid() {
                return None;
            }
            unsafe {
                let mut count = 0u32;
                if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count).is_err() || count == 0 {
                    return None;
                }
                let mut mons = vec![PHYSICAL_MONITOR::default(); count as usize];
                if GetPhysicalMonitorsFromHMONITOR(hmon, &mut mons).is_err() {
                    return None;
                }
                let mut res = None;
                for pm in &mons {
                    let mut min_b = 0u32;
                    let mut cur_b = 0u32;
                    let mut max_b = 0u32;
                    if GetMonitorBrightness(pm.hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b)
                        != 0
                        && max_b > min_b
                    {
                        let pct = (((cur_b.saturating_sub(min_b)) as f32
                            / (max_b - min_b) as f32)
                            * 100.0)
                            .round()
                            .clamp(0.0, 100.0) as u8;
                        res = Some(pct);
                        break;
                    }
                    let mut vcp_cur = 0u32;
                    let mut vcp_max = 0u32;
                    if GetVCPFeatureAndVCPFeatureReply(
                        pm.hPhysicalMonitor,
                        VCP_CODE_LUMINANCE,
                        None,
                        &mut vcp_cur,
                        Some(&mut vcp_max),
                    ) != 0
                        && vcp_max > 0
                    {
                        let pct = ((vcp_cur.min(vcp_max) as f32 / vcp_max as f32) * 100.0)
                            .round()
                            .clamp(0.0, 100.0) as u8;
                        res = Some(pct);
                        break;
                    }
                }
                let _ = DestroyPhysicalMonitors(&mons);
                res
            }
        }

        fn set_dxva2_monitor(&self, hmon: HMONITOR, pct: u8) -> bool {
            if hmon.is_invalid() {
                return false;
            }
            unsafe {
                let mut count = 0u32;
                if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count).is_err() || count == 0 {
                    return false;
                }
                let mut mons = vec![PHYSICAL_MONITOR::default(); count as usize];
                if GetPhysicalMonitorsFromHMONITOR(hmon, &mut mons).is_err() {
                    return false;
                }
                let mut any_ok = false;
                for pm in &mons {
                    let mut min_b = 0u32;
                    let mut cur_b = 0u32;
                    let mut max_b = 0u32;
                    if GetMonitorBrightness(pm.hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b)
                        != 0
                        && max_b > min_b
                    {
                        let target = min_b
                            + ((pct as f32 / 100.0) * (max_b - min_b) as f32).round() as u32;
                        if SetMonitorBrightness(pm.hPhysicalMonitor, target.clamp(min_b, max_b))
                            != 0
                        {
                            any_ok = true;
                            continue;
                        }
                    }
                    let mut vcp_cur = 0u32;
                    let mut vcp_max = 100u32;
                    let _ = GetVCPFeatureAndVCPFeatureReply(
                        pm.hPhysicalMonitor,
                        VCP_CODE_LUMINANCE,
                        None,
                        &mut vcp_cur,
                        Some(&mut vcp_max),
                    );
                    if vcp_max == 0 {
                        vcp_max = 100;
                    }
                    let target =
                        ((pct as f32 / 100.0) * vcp_max as f32).round().clamp(0.0, vcp_max as f32)
                            as u32;
                    if SetVCPFeature(pm.hPhysicalMonitor, VCP_CODE_LUMINANCE, target) != 0 {
                        any_ok = true;
                    }
                }
                let _ = DestroyPhysicalMonitors(&mons);
                any_ok
            }
        }

        fn ensure_wmi(&mut self) -> Option<IWbemServices> {
            if let Some(ref svc) = self.wmi_services {
                return Some(svc.clone());
            }
            unsafe {
                let locator: IWbemLocator =
                    CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
                let svc = locator
                    .ConnectServer(
                        &BSTR::from("ROOT\\WMI"),
                        &BSTR::new(),
                        &BSTR::new(),
                        &BSTR::new(),
                        0,
                        &BSTR::new(),
                        None,
                    )
                    .ok()?;
                let _ = CoSetProxyBlanket(
                    &svc,
                    RPC_C_AUTHN_WINNT,
                    RPC_C_AUTHZ_NONE,
                    None,
                    RPC_C_AUTHN_LEVEL_CALL,
                    RPC_C_IMP_LEVEL_IMPERSONATE,
                    None,
                    EOAC_NONE,
                );
                self.wmi_services = Some(svc.clone());
                Some(svc)
            }
        }

        fn read_brightness_wmi(&mut self) -> Option<u8> {
            let svc = self.ensure_wmi()?;
            unsafe {
                let flags = WBEM_GENERIC_FLAG_TYPE(
                    WBEM_FLAG_FORWARD_ONLY.0 | WBEM_FLAG_RETURN_IMMEDIATELY.0,
                );
                let enumerator = svc
                    .ExecQuery(
                        &BSTR::from("WQL"),
                        &BSTR::from("SELECT CurrentBrightness, Level FROM WmiMonitorBrightness"),
                        flags,
                        None,
                    )
                    .ok()?;
                let mut objs = [None];
                let mut returned = 0u32;
                let hr = enumerator.Next(WMI_NEXT_TIMEOUT_MS, &mut objs, &mut returned);
                if hr.is_err() || returned == 0 {
                    if hr.is_err() {
                        self.wmi_services = None;
                    }
                    return None;
                }
                let obj = objs[0].as_ref()?;
                let mut lv_var = VARIANT::default();
                if obj.Get(w!("Level"), 0, &mut lv_var, None, None).is_ok() {
                    if let Some(levels) = extract_wmi_u8_array(&lv_var) {
                        self.wmi_levels = Some(levels);
                    }
                }
                let mut val = VARIANT::default();
                obj.Get(w!("CurrentBrightness"), 0, &mut val, None, None)
                    .ok()?;
                if let Ok(v) = i32::try_from(&val) {
                    return Some(v.clamp(0, 100) as u8);
                }
                if let Ok(v) = u32::try_from(&val) {
                    return Some(v.min(100) as u8);
                }
                None
            }
        }

        fn set_brightness_wmi(&mut self, pct: u8) -> bool {
            if self.wmi_levels.is_none() {
                let _ = self.read_brightness_wmi();
            }
            let snapped = self
                .wmi_levels
                .as_deref()
                .map(|lv| crate::system::snap_brightness_level(pct, lv))
                .unwrap_or_else(|| pct.min(100));
            let Some(svc) = self.ensure_wmi() else {
                return false;
            };
            unsafe {
                let flags = WBEM_GENERIC_FLAG_TYPE(
                    WBEM_FLAG_FORWARD_ONLY.0 | WBEM_FLAG_RETURN_IMMEDIATELY.0,
                );
                let Ok(enumerator) = svc.ExecQuery(
                    &BSTR::from("WQL"),
                    &BSTR::from("SELECT * FROM WmiMonitorBrightnessMethods"),
                    flags,
                    None,
                ) else {
                    return false;
                };
                let mut class_obj: Option<IWbemClassObject> = None;
                if svc
                    .GetObject(
                        &BSTR::from("WmiMonitorBrightnessMethods"),
                        WBEM_GENERIC_FLAG_TYPE(0),
                        None,
                        Some(&mut class_obj),
                        None,
                    )
                    .is_err()
                {
                    return false;
                }
                let Some(class_obj) = class_obj else {
                    return false;
                };
                let mut in_sig: Option<IWbemClassObject> = None;
                if class_obj
                    .GetMethod(w!("WmiSetBrightness"), 0, &mut in_sig, std::ptr::null_mut())
                    .is_err()
                {
                    return false;
                }
                let Some(in_sig) = in_sig else {
                    return false;
                };

                let mut any_ok = false;
                loop {
                    let mut objs = [None];
                    let mut returned = 0u32;
                    let hr = enumerator.Next(WMI_NEXT_TIMEOUT_MS, &mut objs, &mut returned);
                    if hr.is_err() || returned == 0 {
                        if hr.is_err() {
                            self.wmi_services = None;
                        }
                        break;
                    }
                    let Some(ref inst) = objs[0] else {
                        continue;
                    };
                    let mut path_var = VARIANT::default();
                    if inst
                        .Get(w!("__RELPATH"), 0, &mut path_var, None, None)
                        .is_err()
                    {
                        continue;
                    }
                    let Ok(relpath) = BSTR::try_from(&path_var) else {
                        continue;
                    };
                    let Ok(in_params) = in_sig.SpawnInstance(0) else {
                        continue;
                    };
                    let timeout_v = VARIANT::from(0u32);
                    let bright_v = VARIANT::from(snapped);
                    if in_params.Put(w!("Timeout"), 0, &timeout_v, 0).is_err()
                        || in_params.Put(w!("Brightness"), 0, &bright_v, 0).is_err()
                    {
                        continue;
                    }
                    if svc
                        .ExecMethod(
                            &relpath,
                            &BSTR::from("WmiSetBrightness"),
                            WBEM_GENERIC_FLAG_TYPE(0),
                            None,
                            &in_params,
                            None,
                            None,
                        )
                        .is_ok()
                    {
                        any_ok = true;
                    }
                }
                any_ok
            }
        }

        fn ensure_gamma_baselines(&mut self) -> bool {
            let Some(get_fn) = self.gamma_get else {
                return false;
            };
            if !self.gamma_baselines.is_empty() {
                return true;
            }
            for hmon in self.enum_all_hmonitors() {
                unsafe {
                    let mut info = MONITORINFOEXW::default();
                    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
                    if GetMonitorInfoW(hmon, (&mut info as *mut MONITORINFOEXW).cast()).as_bool() {
                        let len = info
                            .szDevice
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(info.szDevice.len());
                        let mut dev = info.szDevice[..len].to_vec();
                        dev.push(0);
                        let hdc = CreateDCW(w!("DISPLAY"), PCWSTR(dev.as_ptr()), None, None);
                        if !hdc.is_invalid() {
                            let mut ramp = [0u16; 768];
                            if get_fn(hdc, ramp.as_mut_ptr()) != 0 {
                                self.gamma_baselines.push((dev, ramp));
                            }
                            let _ = DeleteDC(hdc);
                        }
                    }
                }
            }
            !self.gamma_baselines.is_empty()
        }

        fn set_brightness_gamma(&mut self, pct: u8) -> bool {
            let Some(set_fn) = self.gamma_set else {
                return false;
            };
            if !self.ensure_gamma_baselines() {
                return false;
            }
            let clamped = pct.min(100);
            let mut any_ok = false;
            for (dev, base) in &self.gamma_baselines {
                let ramp = scale_gamma_ramp(base, clamped);
                unsafe {
                    let hdc = CreateDCW(w!("DISPLAY"), PCWSTR(dev.as_ptr()), None, None);
                    if !hdc.is_invalid() {
                        if set_fn(hdc, ramp.as_ptr()) != 0 {
                            any_ok = true;
                        }
                        let _ = DeleteDC(hdc);
                    }
                }
            }
            if any_ok {
                self.gamma_pct = if clamped >= 100 { None } else { Some(clamped) };
            }
            any_ok
        }

        fn restore_gamma_baselines(&mut self) {
            if self.gamma_pct.take().is_none() {
                return;
            }
            let Some(set_fn) = self.gamma_set else {
                return;
            };
            for (dev, base) in &self.gamma_baselines {
                unsafe {
                    let hdc = CreateDCW(w!("DISPLAY"), PCWSTR(dev.as_ptr()), None, None);
                    if !hdc.is_invalid() {
                        let _ = set_fn(hdc, base.as_ptr());
                        let _ = DeleteDC(hdc);
                    }
                }
            }
        }

        fn ensure_radio_access(&mut self) {
            if !self.radio_access_requested {
                self.radio_access_requested = true;
                if let Ok(op) = Radio::RequestAccessAsync() {
                    let _ = await_winrt_op(&op, WINRT_RADIO_TIMEOUT);
                }
            }
        }

        fn read_radios(&mut self) -> (bool, bool, bool, bool) {
            self.ensure_radio_access();
            let Ok(op) = Radio::GetRadiosAsync() else {
                return (false, false, false, false);
            };
            let Some(list) = await_winrt_op(&op, WINRT_RADIO_TIMEOUT) else {
                return (false, false, false, false);
            };
            let count = list.Size().unwrap_or(0);
            let mut wifi_avail = false;
            let mut wifi_on = false;
            let mut bt_avail = false;
            let mut bt_on = false;
            for i in 0..count {
                let Ok(radio) = list.GetAt(i) else {
                    continue;
                };
                let Ok(kind) = radio.Kind() else {
                    continue;
                };
                let state = radio.State().unwrap_or(RadioState::Unknown);
                let is_on = state == RadioState::On;
                if kind == RadioKind::WiFi {
                    wifi_avail = true;
                    wifi_on |= is_on;
                } else if kind == RadioKind::Bluetooth {
                    bt_avail = true;
                    bt_on |= is_on;
                }
            }
            (wifi_avail, wifi_on, bt_avail, bt_on)
        }

        fn toggle_radio(&mut self, target_kind: RadioKind) {
            self.ensure_radio_access();
            let Ok(op) = Radio::GetRadiosAsync() else {
                return;
            };
            let Some(list) = await_winrt_op(&op, WINRT_RADIO_TIMEOUT) else {
                return;
            };
            let count = list.Size().unwrap_or(0);
            let mut matches = Vec::new();
            let mut any_on = false;
            for i in 0..count {
                let Ok(radio) = list.GetAt(i) else {
                    continue;
                };
                if radio.Kind().ok() == Some(target_kind) {
                    if radio.State().ok() == Some(RadioState::On) {
                        any_on = true;
                    }
                    matches.push(radio);
                }
            }
            let next_state = if any_on {
                RadioState::Off
            } else {
                RadioState::On
            };
            for radio in matches {
                if let Ok(set_op) = radio.SetStateAsync(next_state) {
                    let _ = await_winrt_op(&set_op, WINRT_RADIO_TIMEOUT);
                }
            }
        }

        fn read_power_saver(&self) -> (bool, bool) {
            unsafe {
                let mut status = SYSTEM_POWER_STATUS::default();
                let saver_flag =
                    GetSystemPowerStatus(&mut status).is_ok() && status.SystemStatusFlag == 1;
                let overlay_saver = self
                    .get_overlay_fn
                    .and_then(|f| {
                        let mut g = GUID::zeroed();
                        if f(&mut g) == 0 {
                            Some(g == GUID_OVERLAY_BATTERY_SAVER)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(false);
                let scheme_saver = get_active_power_scheme()
                    .map(|g| g == GUID_MAX_POWER_SAVINGS)
                    .unwrap_or(false);
                (saver_flag || overlay_saver || scheme_saver, true)
            }
        }
    }

    impl Drop for PlatformBackend {
        fn drop(&mut self) {
            self.restore_gamma_baselines();
            self.wmi_services = None;
            if self.com_inited {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }

    unsafe fn get_active_power_scheme() -> Option<GUID> {
        let mut ptr: *mut GUID = std::ptr::null_mut();
        if PowerGetActiveScheme(HKEY::default(), &mut ptr).0 == 0 && !ptr.is_null() {
            let guid = *ptr;
            let _ = LocalFree(HLOCAL(ptr.cast()));
            Some(guid)
        } else {
            None
        }
    }

    /// Name of the connected Wi-Fi profile. Unlike the WLAN API, this needs no location access.
    fn connected_wifi_name() -> Option<String> {
        let profiles = NetworkInformation::GetConnectionProfiles().ok()?;
        (0..profiles.Size().ok()?)
            .filter_map(|i| profiles.GetAt(i).ok())
            .filter(|p| p.IsWlanConnectionProfile().unwrap_or(false))
            .filter(|p| {
                p.GetNetworkConnectivityLevel()
                    .is_ok_and(|l| l != NetworkConnectivityLevel::None)
            })
            .filter_map(|p| p.ProfileName().ok())
            .map(|n| n.to_string_lossy().trim().to_string())
            .find(|n| !n.is_empty())
    }

    type FnBtFindFirst = unsafe extern "system" fn(
        *const BLUETOOTH_DEVICE_SEARCH_PARAMS,
        *mut BLUETOOTH_DEVICE_INFO,
    ) -> HANDLE;
    type FnBtFindNext = unsafe extern "system" fn(HANDLE, *mut BLUETOOTH_DEVICE_INFO) -> BOOL;
    type FnBtFindClose = unsafe extern "system" fn(HANDLE) -> BOOL;

    /// Name of a connected Bluetooth device, audio devices first. Asks Windows for the devices it
    /// already knows, so no scan is started. Loaded on demand: some editions lack the library.
    fn connected_bluetooth_name() -> Option<String> {
        const MAJOR_CLASS_AUDIO: u32 = 0x04;
        let mut found: Vec<(u32, String)> = Vec::new();
        unsafe {
            let hmod =
                LoadLibraryExW(w!("bluetoothapis.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let first = GetProcAddress(hmod, PCSTR(c"BluetoothFindFirstDevice".as_ptr().cast()))?;
            let next = GetProcAddress(hmod, PCSTR(c"BluetoothFindNextDevice".as_ptr().cast()))?;
            let close = GetProcAddress(hmod, PCSTR(c"BluetoothFindDeviceClose".as_ptr().cast()))?;
            let first = std::mem::transmute::<RawFarProc, FnBtFindFirst>(first);
            let next = std::mem::transmute::<RawFarProc, FnBtFindNext>(next);
            let close = std::mem::transmute::<RawFarProc, FnBtFindClose>(close);

            let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
                dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
                fReturnConnected: true.into(),
                ..Default::default()
            };
            let mut info = BLUETOOTH_DEVICE_INFO {
                dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
                ..Default::default()
            };
            let h = first(&params, &mut info);
            if h.is_invalid() {
                return None;
            }
            loop {
                let len = info.szName.iter().position(|&ch| ch == 0).unwrap_or(info.szName.len());
                let name = String::from_utf16_lossy(&info.szName[..len]).trim().to_string();
                if info.fConnected.as_bool() && !name.is_empty() {
                    found.push(((info.ulClassofDevice >> 8) & 0x1F, name));
                }
                if !next(h, &mut info).as_bool() {
                    break;
                }
            }
            let _ = close(h);
        }
        let pick = found.iter().position(|(class, _)| *class == MAJOR_CLASS_AUDIO).unwrap_or(0);
        (pick < found.len()).then(|| found.swap_remove(pick).1)
    }

    unsafe fn load_overlay_fns() -> (Option<FnGetOverlay>, Option<FnSetOverlay>) {
        let Ok(hmod) = GetModuleHandleW(w!("powrprof.dll")) else {
            return (None, None);
        };
        let get_ptr = GetProcAddress(
            hmod,
            PCSTR(c"PowerGetActualOverlayScheme".as_ptr().cast()),
        );
        let set_ptr = GetProcAddress(
            hmod,
            PCSTR(c"PowerSetActiveOverlayScheme".as_ptr().cast()),
        );
        let get_fn = get_ptr.map(|p| std::mem::transmute::<RawFarProc, FnGetOverlay>(p));
        let set_fn = set_ptr.map(|p| std::mem::transmute::<RawFarProc, FnSetOverlay>(p));
        (get_fn, set_fn)
    }

    unsafe fn load_gamma_fns() -> (Option<FnGetDeviceGammaRamp>, Option<FnSetDeviceGammaRamp>) {
        let Ok(hmod) = GetModuleHandleW(w!("gdi32.dll")) else {
            return (None, None);
        };
        let get_ptr = GetProcAddress(hmod, PCSTR(c"GetDeviceGammaRamp".as_ptr().cast()));
        let set_ptr = GetProcAddress(hmod, PCSTR(c"SetDeviceGammaRamp".as_ptr().cast()));
        let get_fn = get_ptr.map(|p| std::mem::transmute::<RawFarProc, FnGetDeviceGammaRamp>(p));
        let set_fn = set_ptr.map(|p| std::mem::transmute::<RawFarProc, FnSetDeviceGammaRamp>(p));
        (get_fn, set_fn)
    }

    unsafe fn extract_wmi_u8_array(val: &VARIANT) -> Option<Vec<u8>> {
        const VT_ARRAY_UI1: u16 = 0x2011;
        let raw = val.as_raw();
        if raw.Anonymous.Anonymous.vt != VT_ARRAY_UI1 {
            return None;
        }
        let psa = raw.Anonymous.Anonymous.Anonymous.parray as *const SAFEARRAY;
        if psa.is_null() || SafeArrayGetDim(psa) != 1 {
            return None;
        }
        let lbound = SafeArrayGetLBound(psa, 1).ok()?;
        let ubound = SafeArrayGetUBound(psa, 1).ok()?;
        if ubound < lbound {
            return None;
        }
        let len = (ubound as i64 - lbound as i64 + 1) as usize;
        let mut data_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        SafeArrayAccessData(psa, &mut data_ptr).ok()?;
        let out = if data_ptr.is_null() {
            None
        } else {
            Some(std::slice::from_raw_parts(data_ptr as *const u8, len).to_vec())
        };
        let _ = SafeArrayUnaccessData(psa);
        out
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::ControlCenterState;
    use std::fs;
    use std::path::PathBuf;

    pub struct PlatformBackend {
        backlight: Option<(PathBuf, u64)>,
    }

    impl PlatformBackend {
        pub fn new(_hwnd_raw: isize) -> Self {
            Self {
                backlight: find_backlight(),
            }
        }

        pub fn query_state(&mut self) -> ControlCenterState {
            let (brightness, brightness_supported) = self
                .backlight
                .as_ref()
                .and_then(|(p, max_b)| read_brightness(p, *max_b).map(|v| (v, true)))
                .unwrap_or((100, false));
            ControlCenterState {
                brightness,
                brightness_supported,
                loaded: true,
                ..Default::default()
            }
        }

        pub fn set_brightness(&mut self, pct: u8) -> bool {
            let Some((ref path, max_b)) = self.backlight else {
                return false;
            };
            let target = ((pct.min(100) as u64 * max_b + 50) / 100).clamp(1, max_b);
            fs::write(path, target.to_string()).is_ok()
        }

        pub fn toggle_wifi(&mut self) {}
        pub fn toggle_bluetooth(&mut self) {}
        pub fn toggle_power_saver(&mut self) {}
        pub fn lock_screen(&self) {}
    }

    fn find_backlight() -> Option<(PathBuf, u64)> {
        let entries = fs::read_dir("/sys/class/backlight").ok()?;
        for entry in entries.flatten() {
            let p = entry.path();
            let max_b: u64 = fs::read_to_string(p.join("max_brightness"))
                .ok()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(0);
            if max_b == 0 {
                continue;
            }
            let cur = p.join("brightness");
            if cur.exists() {
                return Some((cur, max_b));
            }
        }
        None
    }

    fn read_brightness(path: &std::path::Path, max_b: u64) -> Option<u8> {
        let cur: u64 = fs::read_to_string(path).ok()?.trim().parse().ok()?;
        Some(((cur * 100 + max_b / 2) / max_b).min(100) as u8)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::ControlCenterState;

    pub struct PlatformBackend;

    impl PlatformBackend {
        pub fn new(_hwnd_raw: isize) -> Self {
            Self
        }

        pub fn query_state(&mut self) -> ControlCenterState {
            ControlCenterState {
                loaded: true,
                ..Default::default()
            }
        }

        pub fn set_brightness(&mut self, _pct: u8) -> bool {
            false
        }

        pub fn toggle_wifi(&mut self) {}
        pub fn toggle_bluetooth(&mut self) {}
        pub fn toggle_power_saver(&mut self) {}
        pub fn lock_screen(&self) {}
    }
}

use platform::PlatformBackend;

#[cfg(test)]
mod tests {
    use super::scale_gamma_ramp;

    #[test]
    fn gamma_ramp_scaling_preserves_calibration_and_respects_floor() {
        let mut base = [0u16; 768];
        for (i, slot) in base.iter_mut().enumerate() {
            *slot = ((i % 256) * 256) as u16;
        }
        assert_eq!(scale_gamma_ramp(&base, 100), base);
        let min_ramp = scale_gamma_ramp(&base, 0);
        assert_eq!(min_ramp[100], (base[100] as f32 * 0.35).round() as u16);
        let mid_ramp = scale_gamma_ramp(&base, 50);
        assert_eq!(mid_ramp[200], (base[200] as f32 * 0.675).round() as u16);
        assert_eq!(min_ramp[255], (base[255] as f32 * 0.35).round() as u16);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn laptop_brightness_snaps_to_supported_discrete_levels() {
        let levels = [5u8, 10, 20, 35, 50, 75, 100];
        assert_eq!(crate::system::snap_brightness_level(0, &levels), 5);
        assert_eq!(crate::system::snap_brightness_level(33, &levels), 35);
        assert_eq!(crate::system::snap_brightness_level(63, &levels), 75);
        assert_eq!(crate::system::snap_brightness_level(42, &[]), 42);
    }
}
