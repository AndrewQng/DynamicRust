pub const BIT_CPU_PCT: u8 = 1 << 0;
pub const BIT_CPU_TEMP: u8 = 1 << 1;
pub const BIT_RAM_PCT: u8 = 1 << 2;
pub const BIT_GPU_PCT: u8 = 1 << 3;
pub const BIT_GPU_TEMP: u8 = 1 << 4;
pub const MASK_ALL: u8 = BIT_CPU_PCT | BIT_CPU_TEMP | BIT_RAM_PCT | BIT_GPU_PCT | BIT_GPU_TEMP;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExtraTelemetry {
    pub cpu_temp_c: Option<i16>,
    pub gpu_percent: Option<u8>,
    pub gpu_temp_c: Option<i16>,
}

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub(crate) fn parse_thermal_celsius(raw: f64) -> Option<i16> {
    if !raw.is_finite() {
        return None;
    }
    let c = if raw > 1000.0 {
        // acpi thermal zones report tenths of kelvin
        raw / 10.0 - 273.15
    } else if raw > 200.0 {
        raw - 273.15
    } else {
        raw
    };
    let rounded = c.round();
    if (15.0..=120.0).contains(&rounded) {
        Some(rounded as i16)
    } else {
        None
    }
}

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub(crate) fn parse_acpi_thermal_celsius(raw: f64) -> Option<i16> {
    if !raw.is_finite() {
        return None;
    }
    // reject known BIOS/DSDT dummy constants that never reflect real CPU heat
    const STUBS: [f64; 4] = [2982.0, 3010.0, 2732.0, 298.0];
    if STUBS.iter().any(|&s| (raw - s).abs() < 0.01) {
        return None;
    }
    parse_thermal_celsius(raw)
}

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub(crate) fn decode_intel_msr_temp(
    tj_max: i16,
    msr_val: u64,
    require_valid_bit: bool,
) -> Option<i16> {
    if require_valid_bit && (msr_val & (1 << 31)) == 0 {
        return None;
    }
    let readout = ((msr_val >> 16) & 0x7F) as i16;
    let temp = tj_max - readout;
    if (15..=120).contains(&temp) {
        Some(temp)
    } else {
        None
    }
}

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub(crate) fn decode_amd_smn_temp(raw: u32) -> Option<i16> {
    let mut c = ((raw >> 21) & 0x7FF) as f64 * 0.125;
    if (raw & (1 << 19)) != 0 {
        c -= 49.0;
    }
    let t = c.round();
    if (15.0..=120.0).contains(&t) {
        Some(t as i16)
    } else {
        None
    }
}

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub(crate) fn parse_gpu_temp_deci_celsius(deci_c: u32) -> Option<i16> {
    let c = (deci_c as f64 / 10.0).round();
    if (10.0..=125.0).contains(&c) {
        Some(c as i16)
    } else {
        None
    }
}

static GPU_NAME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

/// Name of the graphics card the GPU load belongs to, once the sampler has looked it up.
/// `None` when it is unknown or the load may come from more than one card.
pub fn gpu_name() -> Option<&'static str> {
    GPU_NAME.get()?.as_deref()
}

/// Short name of the processor, as the chip itself reports it.
pub fn cpu_name() -> Option<&'static str> {
    static NAME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    NAME.get_or_init(|| tidy_cpu_name(&cpu_brand()?)).as_deref()
}

#[cfg(target_arch = "x86_64")]
#[allow(unused_unsafe)] // `__cpuid` is only unsafe on older compilers
fn cpu_brand() -> Option<String> {
    use std::arch::x86_64::__cpuid;
    unsafe {
        if __cpuid(0x8000_0000).eax < 0x8000_0004 {
            return None;
        }
        let bytes: Vec<u8> = (0x8000_0002u32..=0x8000_0004)
            .map(__cpuid)
            .flat_map(|c| [c.eax, c.ebx, c.ecx, c.edx])
            .flat_map(u32::to_le_bytes)
            .take_while(|b| *b != 0)
            .collect();
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
}

#[cfg(not(target_arch = "x86_64"))]
fn cpu_brand() -> Option<String> {
    None
}

/// "12th Gen Intel(R) Core(TM) i7-12700H CPU @ 2.30GHz" -> "Core i7-12700H".
fn tidy_cpu_name(raw: &str) -> Option<String> {
    let s = raw.replace("(R)", " ").replace("(TM)", " ").replace("(tm)", " ");
    let s = s.split(" @ ").next().unwrap_or_default();
    let s = s.split(" with ").next().unwrap_or_default();
    let gen = s.find(" Gen ").map_or(0, |i| i + 5);
    let words: Vec<&str> = s[gen..]
        .split_whitespace()
        .filter(|w| !matches!(*w, "Intel" | "AMD" | "CPU" | "Processor") && !w.ends_with("-Core"))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// Drops trademark marks and the vendor prefix that the model name already implies.
#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub(crate) fn tidy_gpu_name(raw: &str) -> Option<String> {
    let s = raw.replace("(R)", " ").replace("(TM)", " ");
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.strip_prefix("NVIDIA ").or_else(|| s.strip_prefix("AMD ")).unwrap_or(&s);
    (!s.is_empty()).then(|| s.to_string())
}

/// Picks the single card the load reading describes from `(vendor id, name)` pairs. NVML only
/// reports NVIDIA cards; the generic counter reports the busiest of all of them.
#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub(crate) fn pick_gpu_name(cards: &[(u32, String)], from_nvml: bool) -> Option<String> {
    const NVIDIA: u32 = 0x10DE;
    let mut it = cards.iter().filter(|(v, _)| !from_nvml || *v == NVIDIA);
    let first = it.next()?;
    it.all(|c| c.1 == first.1).then(|| tidy_gpu_name(&first.1)).flatten()
}

#[cfg(target_os = "windows")]
mod platform {
    use super::{
        decode_amd_smn_temp, decode_intel_msr_temp, parse_acpi_thermal_celsius,
        parse_gpu_temp_deci_celsius, ExtraTelemetry, BIT_CPU_TEMP, BIT_GPU_PCT, BIT_GPU_TEMP,
    };
    use std::ffi::c_void;
    use std::time::{Duration, Instant};
    use windows::core::{w, BSTR, HSTRING, PCSTR, PCWSTR, VARIANT};
    use windows::Win32::Foundation::{FreeLibrary, HMODULE, LUID};
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, EOAC_NONE,
        RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
    };
    use windows::Win32::System::LibraryLoader::{
        GetModuleHandleW, GetProcAddress, LoadLibraryExW, LoadLibraryW,
        LOAD_LIBRARY_SEARCH_SYSTEM32,
    };
    use windows::Win32::System::Wmi::{
        IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
        WBEM_GENERIC_FLAG_TYPE,
    };

    const RPC_C_AUTHN_WINNT: u32 = 10;
    const RPC_C_AUTHZ_NONE: u32 = 0;

    const D3DKMT_QUERYSTATISTICS_ADAPTER: u32 = 0;
    const D3DKMT_QUERYSTATISTICS_NODE: u32 = 5;
    const KMTQAITYPE_ADAPTERPERFDATA: u32 = 62;

    const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
    const PDH_MORE_DATA: u32 = 0x8000_07D2;

    const MSR_IA32_THERM_STATUS: u64 = 0x0000_019C;
    const MSR_IA32_TEMPERATURE_TARGET: u64 = 0x0000_01A2;
    const MSR_IA32_PACKAGE_THERM_STATUS: u64 = 0x0000_01B1;
    const AMD_SMN_THM_TCON_CUR_TMP: u64 = 0x0005_9800;
    const WMI_NEXT_TIMEOUT_MS: i32 = 1_000;
    const MAX_PAWNIO_MODULE_BYTES: usize = 256 * 1024;

    #[repr(C)]
    struct D3dkmtOpenAdapterFromLuid {
        adapter_luid: LUID,
        h_adapter: u32,
    }

    #[repr(C)]
    struct D3dkmtCloseAdapter {
        h_adapter: u32,
    }

    #[repr(C)]
    struct D3dkmtQueryAdapterInfo {
        h_adapter: u32,
        info_type: u32,
        p_private_driver_data: u64,
        private_driver_data_size: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct D3dkmtAdapterPerfData {
        physical_adapter_index: u32,
        memory_frequency: u64,
        max_memory_frequency: u64,
        max_memory_frequency_oc: u64,
        memory_bandwidth: u64,
        pcie_bandwidth: u64,
        fan_rpm: u32,
        power: u32,
        temperature: u32,
        power_state_override: u8,
    }

    #[repr(C)]
    pub(super) struct D3dkmtQueryStatistics {
        query_type: u32,
        adapter_luid: LUID,
        h_process: u64,
        query_result: [u64; 91],
        query_node: u32,
        _tail_pad: u32,
    }

    impl Default for D3dkmtQueryStatistics {
        fn default() -> Self {
            Self {
                query_type: 0,
                adapter_luid: LUID::default(),
                h_process: 0,
                query_result: [0u64; 91],
                query_node: 0,
                _tail_pad: 0,
            }
        }
    }

    #[repr(C)]
    #[derive(Default)]
    struct NvmlUtilization {
        gpu: u32,
        memory: u32,
    }

    #[repr(C)]
    union PdhFmtCounterValueUnion {
        long_value: i32,
        double_value: f64,
        large_value: i64,
        ptr_value: usize,
    }

    #[repr(C)]
    struct PdhFmtCounterValue {
        c_status: u32,
        value: PdhFmtCounterValueUnion,
    }

    #[repr(C)]
    struct PdhFmtCounterValueItemW {
        sz_name: *mut u16,
        fmt_value: PdhFmtCounterValue,
    }

    type RawFarProc = unsafe extern "system" fn() -> isize;
    type FnOpenAdapterFromLuid = unsafe extern "system" fn(*mut D3dkmtOpenAdapterFromLuid) -> i32;
    type FnCloseAdapter = unsafe extern "system" fn(*const D3dkmtCloseAdapter) -> i32;
    type FnQueryStatistics = unsafe extern "system" fn(*mut D3dkmtQueryStatistics) -> i32;
    type FnQueryAdapterInfo = unsafe extern "system" fn(*const D3dkmtQueryAdapterInfo) -> i32;

    type FnNvmlInit = unsafe extern "C" fn() -> i32;
    type FnNvmlShutdown = unsafe extern "C" fn() -> i32;
    type FnNvmlDeviceGetCount = unsafe extern "C" fn(*mut u32) -> i32;
    type FnNvmlDeviceGetHandleByIndex = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
    type FnNvmlDeviceGetUtil = unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> i32;
    type FnNvmlDeviceGetTemp = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;

    type FnPdhOpenQueryW = unsafe extern "system" fn(PCWSTR, usize, *mut isize) -> u32;
    type FnPdhAddEnglishCounterW =
        unsafe extern "system" fn(isize, PCWSTR, usize, *mut isize) -> u32;
    type FnPdhCollectQueryData = unsafe extern "system" fn(isize) -> u32;
    type FnPdhGetFormattedCounterArrayW =
        unsafe extern "system" fn(isize, u32, *mut u32, *mut u32, *mut PdhFmtCounterValueItemW) -> u32;
    type FnPdhCloseQuery = unsafe extern "system" fn(isize) -> u32;

    type FnPawnIoOpen = unsafe extern "system" fn(*mut isize) -> i32;
    type FnPawnIoLoad = unsafe extern "system" fn(isize, *const u8, usize) -> i32;
    type FnPawnIoExecute = unsafe extern "system" fn(
        isize,
        PCSTR,
        *const u64,
        usize,
        *mut u64,
        usize,
        *mut usize,
    ) -> i32;
    type FnPawnIoClose = unsafe extern "system" fn(isize) -> i32;

    #[derive(Clone, Copy)]
    enum CpuVendorKind {
        Intel { tj_max: i16, has_pkg_therm: bool },
        Amd,
    }

    struct PawnIoCpuTemp {
        hmod: HMODULE,
        handle: isize,
        execute: FnPawnIoExecute,
        close: FnPawnIoClose,
        kind: CpuVendorKind,
    }

    struct D3dkmtApi {
        open_from_luid: FnOpenAdapterFromLuid,
        close_adapter: FnCloseAdapter,
        query_stats: FnQueryStatistics,
        query_info: FnQueryAdapterInfo,
    }

    struct NvmlApi {
        hmod: HMODULE,
        shutdown: Option<FnNvmlShutdown>,
        get_util: FnNvmlDeviceGetUtil,
        get_temp: FnNvmlDeviceGetTemp,
        device: *mut c_void,
    }

    struct PdhThermal {
        hmod: HMODULE,
        query: isize,
        counter: isize,
        collect: FnPdhCollectQueryData,
        get_array: FnPdhGetFormattedCounterArrayW,
        close_query: FnPdhCloseQuery,
    }

    struct AdapterNodeHistory {
        luid: LUID,
        node_count: u32,
        prev_ticks: Vec<Option<i64>>,
        prev_at: Option<Instant>,
    }

    pub struct TelemetrySampler {
        d3dkmt: Option<D3dkmtApi>,
        d3dkmt_tried: bool,
        adapters: Vec<AdapterNodeHistory>,
        adapters_scanned_at: Option<Instant>,
        nvml: Option<NvmlApi>,
        nvml_tried: bool,
        pawnio: Option<PawnIoCpuTemp>,
        pawnio_tried: bool,
        pdh: Option<PdhThermal>,
        pdh_tried: bool,
        wmi_services: Option<IWbemServices>,
        wmi_cooldown_until: Option<Instant>,
    }

    impl TelemetrySampler {
        pub fn new() -> Self {
            Self {
                d3dkmt: None,
                d3dkmt_tried: false,
                adapters: Vec::new(),
                adapters_scanned_at: None,
                nvml: None,
                nvml_tried: false,
                pawnio: None,
                pawnio_tried: false,
                pdh: None,
                pdh_tried: false,
                wmi_services: None,
                wmi_cooldown_until: None,
            }
        }

        pub fn reset(&mut self) {
            for ad in &mut self.adapters {
                ad.prev_ticks.clear();
                ad.prev_at = None;
            }
        }

        pub fn sample(&mut self, mask: u8) -> ExtraTelemetry {
            let mut out = ExtraTelemetry::default();
            if (mask & BIT_CPU_TEMP) != 0 {
                out.cpu_temp_c = self.sample_cpu_temp();
            }
            if (mask & (BIT_GPU_PCT | BIT_GPU_TEMP)) != 0 {
                let (nv_pct, nv_temp) = self.sample_nvml(mask);
                if (mask & BIT_GPU_PCT) != 0 {
                    out.gpu_percent = nv_pct.or_else(|| self.sample_d3dkmt_usage());
                    if out.gpu_percent.is_some() {
                        super::GPU_NAME.get_or_init(|| {
                            super::pick_gpu_name(&hardware_gpus(), nv_pct.is_some())
                        });
                    }
                }
                if (mask & BIT_GPU_TEMP) != 0 {
                    out.gpu_temp_c = nv_temp.or_else(|| self.sample_d3dkmt_temp());
                }
            }
            out
        }

        fn ensure_d3dkmt(&mut self) -> Option<&D3dkmtApi> {
            if !self.d3dkmt_tried {
                self.d3dkmt_tried = true;
                self.d3dkmt = unsafe { load_d3dkmt_api() };
            }
            self.d3dkmt.as_ref()
        }

        fn ensure_adapters(&mut self) {
            let need = self.adapters.is_empty()
                || self
                    .adapters_scanned_at
                    .map(|t| t.elapsed() >= Duration::from_secs(60))
                    .unwrap_or(true);
            if !need {
                return;
            }
            self.adapters_scanned_at = Some(Instant::now());
            let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
                return;
            };
            let mut found: Vec<(usize, LUID)> = Vec::new();
            let mut idx = 0u32;
            while let Ok(adapter) = unsafe { factory.EnumAdapters1(idx) } {
                idx += 1;
                if let Ok(desc) = unsafe { adapter.GetDesc1() } {
                    if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                        continue;
                    }
                    found.push((desc.DedicatedVideoMemory, desc.AdapterLuid));
                }
            }
            // prefer discrete adapters with larger dedicated VRAM first
            found.sort_by_key(|a| std::cmp::Reverse(a.0));
            let mut next = Vec::with_capacity(found.len());
            for (_, luid) in found {
                if let Some(pos) = self
                    .adapters
                    .iter()
                    .position(|a| a.luid.LowPart == luid.LowPart && a.luid.HighPart == luid.HighPart)
                {
                    next.push(self.adapters.swap_remove(pos));
                } else {
                    next.push(AdapterNodeHistory {
                        luid,
                        node_count: 0,
                        prev_ticks: Vec::new(),
                        prev_at: None,
                    });
                }
            }
            self.adapters = next;
        }

        fn sample_d3dkmt_usage(&mut self) -> Option<u8> {
            self.ensure_adapters();
            if self.adapters.is_empty() {
                return None;
            }
            self.ensure_d3dkmt()?;
            let api_query = self.d3dkmt.as_ref()?.query_stats;
            let now = Instant::now();
            let mut max_pct: Option<u8> = None;

            for ad in &mut self.adapters {
                if ad.node_count == 0 {
                    let mut qs = D3dkmtQueryStatistics {
                        query_type: D3DKMT_QUERYSTATISTICS_ADAPTER,
                        adapter_luid: ad.luid,
                        ..Default::default()
                    };
                    if unsafe { api_query(&mut qs) } == 0 {
                        let nodes = ((qs.query_result[0] >> 32) as u32).min(64);
                        ad.node_count = nodes;
                    }
                }
                if ad.node_count == 0 {
                    continue;
                }
                let mut cur_ticks = Vec::with_capacity(ad.node_count as usize);
                for nid in 0..ad.node_count {
                    let mut qs = D3dkmtQueryStatistics {
                        query_type: D3DKMT_QUERYSTATISTICS_NODE,
                        adapter_luid: ad.luid,
                        query_node: nid,
                        ..Default::default()
                    };
                    let running = if unsafe { api_query(&mut qs) } == 0 {
                        Some(qs.query_result[0] as i64)
                    } else {
                        None
                    };
                    cur_ticks.push(running);
                }

                if let Some(prev_at) = ad.prev_at {
                    let elapsed = now.duration_since(prev_at);
                    let elapsed_100ns = elapsed.as_secs_f64() * 10_000_000.0;
                    if elapsed <= Duration::from_secs(10)
                        && elapsed_100ns > 1_000.0
                        && ad.prev_ticks.len() == cur_ticks.len()
                    {
                        let mut ad_peak = 0u8;
                        let mut any_valid = false;
                        for (&cur, &prev) in cur_ticks.iter().zip(ad.prev_ticks.iter()) {
                            if let (Some(c), Some(p)) = (cur, prev) {
                                any_valid = true;
                                let delta = c.saturating_sub(p).max(0) as f64;
                                let pct = ((delta / elapsed_100ns) * 100.0)
                                    .round()
                                    .clamp(0.0, 100.0) as u8;
                                if pct > ad_peak {
                                    ad_peak = pct;
                                }
                            }
                        }
                        if any_valid {
                            max_pct = Some(max_pct.map_or(ad_peak, |p| p.max(ad_peak)));
                        }
                    }
                }
                ad.prev_ticks = cur_ticks;
                ad.prev_at = Some(now);
            }
            max_pct
        }

        fn sample_d3dkmt_temp(&mut self) -> Option<i16> {
            self.ensure_adapters();
            if self.adapters.is_empty() {
                return None;
            }
            let api = self.ensure_d3dkmt()?;
            let open_fn = api.open_from_luid;
            let close_fn = api.close_adapter;
            let query_fn = api.query_info;

            for ad in &self.adapters {
                let mut open = D3dkmtOpenAdapterFromLuid {
                    adapter_luid: ad.luid,
                    h_adapter: 0,
                };
                if unsafe { open_fn(&mut open) } != 0 || open.h_adapter == 0 {
                    continue;
                }
                let mut perf = D3dkmtAdapterPerfData::default();
                let qai = D3dkmtQueryAdapterInfo {
                    h_adapter: open.h_adapter,
                    info_type: KMTQAITYPE_ADAPTERPERFDATA,
                    p_private_driver_data: (&mut perf as *mut D3dkmtAdapterPerfData) as usize as u64,
                    private_driver_data_size: std::mem::size_of::<D3dkmtAdapterPerfData>() as u32,
                };
                let status = unsafe { query_fn(&qai) };
                let close = D3dkmtCloseAdapter {
                    h_adapter: open.h_adapter,
                };
                unsafe {
                    let _ = close_fn(&close);
                }
                if status == 0 {
                    if let Some(temp_c) = parse_gpu_temp_deci_celsius(perf.temperature) {
                        return Some(temp_c);
                    }
                }
            }
            None
        }

        fn sample_nvml(&mut self, mask: u8) -> (Option<u8>, Option<i16>) {
            if !self.nvml_tried {
                self.nvml_tried = true;
                self.nvml = unsafe { load_nvml_api() };
            }
            let Some(ref nv) = self.nvml else {
                return (None, None);
            };
            let pct = if (mask & BIT_GPU_PCT) != 0 {
                let mut util = NvmlUtilization::default();
                if unsafe { (nv.get_util)(nv.device, &mut util) } == 0 {
                    Some(util.gpu.min(100) as u8)
                } else {
                    None
                }
            } else {
                None
            };
            let temp = if (mask & BIT_GPU_TEMP) != 0 {
                let mut deg = 0u32;
                if unsafe { (nv.get_temp)(nv.device, 0, &mut deg) } == 0
                    && (10..=125).contains(&deg)
                {
                    Some(deg as i16)
                } else {
                    None
                }
            } else {
                None
            };
            (pct, temp)
        }

        fn sample_cpu_temp(&mut self) -> Option<i16> {
            if let Some(t) = self.sample_pawnio_temp() {
                return Some(t);
            }
            if let Some(t) = self.sample_pdh_temp() {
                return Some(t);
            }
            self.sample_wmi_temp()
        }

        fn sample_pawnio_temp(&mut self) -> Option<i16> {
            if !self.pawnio_tried {
                self.pawnio_tried = true;
                self.pawnio = unsafe { init_pawnio_cpu_temp() };
            }
            let p = self.pawnio.as_ref()?;
            unsafe {
                match p.kind {
                    CpuVendorKind::Intel {
                        tj_max,
                        has_pkg_therm,
                    } => {
                        let fn_name = PCSTR(c"ioctl_read_msr".as_ptr().cast());
                        if has_pkg_therm {
                            let msr = MSR_IA32_PACKAGE_THERM_STATUS;
                            let mut out = 0u64;
                            let mut ret = 0usize;
                            // bit 31 is reserved on package thermal status (0x1B1)
                            if (p.execute)(p.handle, fn_name, &msr, 1, &mut out, 1, &mut ret) >= 0
                                && ret >= 1
                            {
                                if let Some(t) = decode_intel_msr_temp(tj_max, out, false) {
                                    return Some(t);
                                }
                            }
                        }
                        let msr = MSR_IA32_THERM_STATUS;
                        let mut out = 0u64;
                        let mut ret = 0usize;
                        if (p.execute)(p.handle, fn_name, &msr, 1, &mut out, 1, &mut ret) >= 0
                            && ret >= 1
                        {
                            return decode_intel_msr_temp(tj_max, out, true);
                        }
                        None
                    }
                    CpuVendorKind::Amd => {
                        let fn_name = PCSTR(c"ioctl_read_smn".as_ptr().cast());
                        let addr = AMD_SMN_THM_TCON_CUR_TMP;
                        let mut out = 0u64;
                        let mut ret = 0usize;
                        if (p.execute)(p.handle, fn_name, &addr, 1, &mut out, 1, &mut ret) >= 0
                            && ret >= 1
                        {
                            return decode_amd_smn_temp(out as u32);
                        }
                        None
                    }
                }
            }
        }

        fn sample_pdh_temp(&mut self) -> Option<i16> {
            if !self.pdh_tried {
                self.pdh_tried = true;
                self.pdh = unsafe { init_pdh_thermal() };
            }
            let pdh = self.pdh.as_ref()?;
            unsafe {
                if (pdh.collect)(pdh.query) != 0 {
                    return None;
                }
                let mut buf_sz = 0u32;
                let mut item_count = 0u32;
                let status = (pdh.get_array)(
                    pdh.counter,
                    PDH_FMT_DOUBLE,
                    &mut buf_sz,
                    &mut item_count,
                    std::ptr::null_mut(),
                );
                if status != PDH_MORE_DATA || buf_sz == 0 || item_count == 0 {
                    return None;
                }
                let stride = std::mem::size_of::<PdhFmtCounterValueItemW>();
                let alloc_elems = (buf_sz as usize).div_ceil(stride).max(item_count as usize);
                let mut buf: Vec<std::mem::MaybeUninit<PdhFmtCounterValueItemW>> =
                    Vec::with_capacity(alloc_elems);
                buf.resize_with(alloc_elems, std::mem::MaybeUninit::uninit);
                if (pdh.get_array)(
                    pdh.counter,
                    PDH_FMT_DOUBLE,
                    &mut buf_sz,
                    &mut item_count,
                    buf.as_mut_ptr().cast(),
                ) != 0
                {
                    return None;
                }
                let count = item_count as usize;
                if count > alloc_elems {
                    return None;
                }
                let mut max_c: Option<i16> = None;
                for slot in &buf[..count] {
                    let item = slot.assume_init_ref();
                    if item.fmt_value.c_status <= 1 {
                        if let Some(c) =
                            parse_acpi_thermal_celsius(item.fmt_value.value.double_value)
                        {
                            max_c = Some(max_c.map_or(c, |m| m.max(c)));
                        }
                    }
                }
                max_c
            }
        }

        fn sample_wmi_temp(&mut self) -> Option<i16> {
            if let Some(until) = self.wmi_cooldown_until {
                if Instant::now() < until {
                    return None;
                }
            }
            if self.wmi_services.is_none() {
                self.wmi_services = unsafe { connect_wmi() };
                if self.wmi_services.is_none() {
                    self.wmi_cooldown_until = Some(Instant::now() + Duration::from_secs(60));
                    return None;
                }
            }
            let svc = self.wmi_services.as_ref()?;
            unsafe {
                let flags = WBEM_GENERIC_FLAG_TYPE(
                    WBEM_FLAG_FORWARD_ONLY.0 | WBEM_FLAG_RETURN_IMMEDIATELY.0,
                );
                let Ok(enumerator) = svc.ExecQuery(
                    &BSTR::from("WQL"),
                    &BSTR::from("SELECT CurrentTemperature FROM MSAcpi_ThermalZoneTemperature"),
                    flags,
                    None,
                ) else {
                    self.wmi_services = None;
                    self.wmi_cooldown_until = Some(Instant::now() + Duration::from_secs(60));
                    return None;
                };
                let mut max_c: Option<i16> = None;
                let mut query_failed = false;
                loop {
                    let mut objs = [None];
                    let mut returned = 0u32;
                    let hr = enumerator.Next(WMI_NEXT_TIMEOUT_MS, &mut objs, &mut returned);
                    if hr.is_err() {
                        query_failed = true;
                        break;
                    }
                    if returned == 0 {
                        break;
                    }
                    if let Some(ref obj) = objs[0] {
                        let mut val = VARIANT::default();
                        if obj
                            .Get(w!("CurrentTemperature"), 0, &mut val, None, None)
                            .is_ok()
                        {
                            let raw = u32::try_from(&val)
                                .map(|v| v as f64)
                                .or_else(|_| i32::try_from(&val).map(|v| v as f64));
                            if let Ok(r) = raw {
                                if let Some(c) = parse_acpi_thermal_celsius(r) {
                                    max_c = Some(max_c.map_or(c, |m| m.max(c)));
                                }
                            }
                        }
                    }
                }
                if query_failed {
                    self.wmi_services = None;
                }
                if max_c.is_none() {
                    self.wmi_cooldown_until = Some(Instant::now() + Duration::from_secs(60));
                }
                max_c
            }
        }
    }

    impl Drop for TelemetrySampler {
        fn drop(&mut self) {
            if let Some(p) = self.pawnio.take() {
                unsafe {
                    let _ = (p.close)(p.handle);
                    let _ = FreeLibrary(p.hmod);
                }
            }
            if let Some(nv) = self.nvml.take() {
                unsafe {
                    if let Some(sh) = nv.shutdown {
                        let _ = sh();
                    }
                    let _ = FreeLibrary(nv.hmod);
                }
            }
            if let Some(pdh) = self.pdh.take() {
                unsafe {
                    let _ = (pdh.close_query)(pdh.query);
                    let _ = FreeLibrary(pdh.hmod);
                }
            }
        }
    }

    /// `(vendor id, name)` of every hardware display adapter.
    fn hardware_gpus() -> Vec<(u32, String)> {
        let mut out = Vec::new();
        let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
            return out;
        };
        let mut idx = 0u32;
        while let Ok(adapter) = unsafe { factory.EnumAdapters1(idx) } {
            idx += 1;
            if let Ok(desc) = unsafe { adapter.GetDesc1() } {
                if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) == 0 {
                    let len = desc.Description.iter().position(|&c| c == 0);
                    let name = &desc.Description[..len.unwrap_or(desc.Description.len())];
                    out.push((desc.VendorId, String::from_utf16_lossy(name)));
                }
            }
        }
        out
    }

    unsafe fn load_d3dkmt_api() -> Option<D3dkmtApi> {
        let hmod = GetModuleHandleW(w!("gdi32.dll")).ok()?;
        let p_open = GetProcAddress(hmod, PCSTR(c"D3DKMTOpenAdapterFromLuid".as_ptr().cast()))?;
        let p_close = GetProcAddress(hmod, PCSTR(c"D3DKMTCloseAdapter".as_ptr().cast()))?;
        let p_stats = GetProcAddress(hmod, PCSTR(c"D3DKMTQueryStatistics".as_ptr().cast()))?;
        let p_info = GetProcAddress(hmod, PCSTR(c"D3DKMTQueryAdapterInfo".as_ptr().cast()))?;
        Some(D3dkmtApi {
            open_from_luid: std::mem::transmute::<RawFarProc, FnOpenAdapterFromLuid>(p_open),
            close_adapter: std::mem::transmute::<RawFarProc, FnCloseAdapter>(p_close),
            query_stats: std::mem::transmute::<RawFarProc, FnQueryStatistics>(p_stats),
            query_info: std::mem::transmute::<RawFarProc, FnQueryAdapterInfo>(p_info),
        })
    }

    unsafe fn load_nvml_api() -> Option<NvmlApi> {
        let hmod = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
            .ok()
            .or_else(|| {
                let sys = std::env::var_os("SystemRoot")?;
                let path = std::path::PathBuf::from(sys)
                    .join("System32")
                    .join("nvml.dll");
                let wide = HSTRING::from(path.as_os_str());
                LoadLibraryW(&wide).ok()
            })?;

        let init_p = GetProcAddress(hmod, PCSTR(c"nvmlInit_v2".as_ptr().cast()));
        let shut_p = GetProcAddress(hmod, PCSTR(c"nvmlShutdown".as_ptr().cast()));
        let cnt_p = GetProcAddress(hmod, PCSTR(c"nvmlDeviceGetCount_v2".as_ptr().cast()));
        let hnd_p = GetProcAddress(hmod, PCSTR(c"nvmlDeviceGetHandleByIndex_v2".as_ptr().cast()));
        let util_p = GetProcAddress(hmod, PCSTR(c"nvmlDeviceGetUtilizationRates".as_ptr().cast()));
        let temp_p = GetProcAddress(hmod, PCSTR(c"nvmlDeviceGetTemperature".as_ptr().cast()));

        let (Some(init_p), Some(cnt_p), Some(hnd_p), Some(util_p), Some(temp_p)) =
            (init_p, cnt_p, hnd_p, util_p, temp_p)
        else {
            let _ = FreeLibrary(hmod);
            return None;
        };

        let init = std::mem::transmute::<RawFarProc, FnNvmlInit>(init_p);
        if init() != 0 {
            let _ = FreeLibrary(hmod);
            return None;
        }
        let shutdown = shut_p.map(|p| std::mem::transmute::<RawFarProc, FnNvmlShutdown>(p));
        let get_count = std::mem::transmute::<RawFarProc, FnNvmlDeviceGetCount>(cnt_p);
        let get_handle = std::mem::transmute::<RawFarProc, FnNvmlDeviceGetHandleByIndex>(hnd_p);

        let mut count = 0u32;
        if get_count(&mut count) != 0 || count == 0 {
            if let Some(sh) = shutdown {
                let _ = sh();
            }
            let _ = FreeLibrary(hmod);
            return None;
        }
        let mut dev: *mut c_void = std::ptr::null_mut();
        if get_handle(0, &mut dev) != 0 || dev.is_null() {
            if let Some(sh) = shutdown {
                let _ = sh();
            }
            let _ = FreeLibrary(hmod);
            return None;
        }
        Some(NvmlApi {
            hmod,
            shutdown,
            get_util: std::mem::transmute::<RawFarProc, FnNvmlDeviceGetUtil>(util_p),
            get_temp: std::mem::transmute::<RawFarProc, FnNvmlDeviceGetTemp>(temp_p),
            device: dev,
        })
    }

    unsafe fn init_pdh_thermal() -> Option<PdhThermal> {
        let hmod = LoadLibraryExW(w!("pdh.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let p_open = GetProcAddress(hmod, PCSTR(c"PdhOpenQueryW".as_ptr().cast()));
        let p_add = GetProcAddress(hmod, PCSTR(c"PdhAddEnglishCounterW".as_ptr().cast()));
        let p_collect = GetProcAddress(hmod, PCSTR(c"PdhCollectQueryData".as_ptr().cast()));
        let p_arr = GetProcAddress(hmod, PCSTR(c"PdhGetFormattedCounterArrayW".as_ptr().cast()));
        let p_close = GetProcAddress(hmod, PCSTR(c"PdhCloseQuery".as_ptr().cast()));

        let (Some(p_open), Some(p_add), Some(p_collect), Some(p_arr), Some(p_close)) =
            (p_open, p_add, p_collect, p_arr, p_close)
        else {
            let _ = FreeLibrary(hmod);
            return None;
        };

        let open_query = std::mem::transmute::<RawFarProc, FnPdhOpenQueryW>(p_open);
        let add_counter = std::mem::transmute::<RawFarProc, FnPdhAddEnglishCounterW>(p_add);
        let collect = std::mem::transmute::<RawFarProc, FnPdhCollectQueryData>(p_collect);
        let get_array = std::mem::transmute::<RawFarProc, FnPdhGetFormattedCounterArrayW>(p_arr);
        let close_query = std::mem::transmute::<RawFarProc, FnPdhCloseQuery>(p_close);

        let mut query = 0isize;
        if open_query(PCWSTR::null(), 0, &mut query) != 0 {
            let _ = FreeLibrary(hmod);
            return None;
        }
        let mut counter = 0isize;
        let hp_ok = add_counter(
            query,
            w!("\\Thermal Zone Information(*)\\High Precision Temperature"),
            0,
            &mut counter,
        ) == 0;
        if !hp_ok
            && add_counter(
                query,
                w!("\\Thermal Zone Information(*)\\Temperature"),
                0,
                &mut counter,
            ) != 0
        {
            let _ = close_query(query);
            let _ = FreeLibrary(hmod);
            return None;
        }
        Some(PdhThermal {
            hmod,
            query,
            counter,
            collect,
            get_array,
            close_query,
        })
    }

    #[cfg(not(target_arch = "x86_64"))]
    unsafe fn init_pawnio_cpu_temp() -> Option<PawnIoCpuTemp> {
        None
    }

    #[cfg(target_arch = "x86_64")]
    fn load_pawnio_module_bytes(file_name: &str) -> Option<Vec<u8>> {
        let mut dirs: Vec<std::path::PathBuf> = Vec::new();
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            let base = std::path::PathBuf::from(pf).join("PawnIO");
            dirs.push(base.join("modules"));
            dirs.push(base);
        }
        if let Some(pf64) = std::env::var_os("ProgramW6432") {
            let base = std::path::PathBuf::from(pf64).join("PawnIO");
            dirs.push(base.join("modules"));
            dirs.push(base);
        }
        let fallback = std::path::PathBuf::from(r"C:\Program Files\PawnIO");
        dirs.push(fallback.join("modules"));
        dirs.push(fallback);

        for dir in dirs {
            let path = dir.join(file_name);
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_PAWNIO_MODULE_BYTES as u64 {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&path) {
                return Some(bytes);
            }
        }
        None
    }

    #[cfg(target_arch = "x86_64")]
    unsafe fn init_pawnio_cpu_temp() -> Option<PawnIoCpuTemp> {
        let leaf0 = std::arch::x86_64::__cpuid(0);
        let is_intel =
            leaf0.ebx == 0x756e_6547 && leaf0.edx == 0x4965_6e69 && leaf0.ecx == 0x6c65_746e;
        let is_amd =
            leaf0.ebx == 0x6874_7541 && leaf0.edx == 0x6974_6e65 && leaf0.ecx == 0x444d_4163;
        if !is_intel && !is_amd {
            return None;
        }
        if is_amd {
            if leaf0.eax < 1 {
                return None;
            }
            let eax = std::arch::x86_64::__cpuid(1).eax;
            let base_family = (eax >> 8) & 0xF;
            let ext_family = (eax >> 20) & 0xFF;
            let family = if base_family == 0xF {
                base_family + ext_family
            } else {
                base_family
            };
            if !matches!(family, 0x17 | 0x19 | 0x1A) {
                return None;
            }
        }

        let module_name = if is_intel {
            "IntelMSR.bin"
        } else {
            "AMDFamily17.bin"
        };
        let blob = load_pawnio_module_bytes(module_name)?;

        let hmod = std::env::var_os("ProgramFiles")
            .and_then(|pf| {
                let path = std::path::PathBuf::from(pf)
                    .join("PawnIO")
                    .join("PawnIOLib.dll");
                let wide = HSTRING::from(path.as_os_str());
                LoadLibraryW(&wide).ok()
            })
            .or_else(|| {
                let pf64 = std::env::var_os("ProgramW6432")?;
                let path = std::path::PathBuf::from(pf64)
                    .join("PawnIO")
                    .join("PawnIOLib.dll");
                let wide = HSTRING::from(path.as_os_str());
                LoadLibraryW(&wide).ok()
            })
            .or_else(|| LoadLibraryW(w!(r"C:\Program Files\PawnIO\PawnIOLib.dll")).ok())?;

        let p_open = GetProcAddress(hmod, PCSTR(c"pawnio_open".as_ptr().cast()));
        let p_load = GetProcAddress(hmod, PCSTR(c"pawnio_load".as_ptr().cast()));
        let p_exec = GetProcAddress(hmod, PCSTR(c"pawnio_execute".as_ptr().cast()));
        let p_close = GetProcAddress(hmod, PCSTR(c"pawnio_close".as_ptr().cast()));

        let (Some(p_open), Some(p_load), Some(p_exec), Some(p_close)) =
            (p_open, p_load, p_exec, p_close)
        else {
            let _ = FreeLibrary(hmod);
            return None;
        };

        let open = std::mem::transmute::<RawFarProc, FnPawnIoOpen>(p_open);
        let load = std::mem::transmute::<RawFarProc, FnPawnIoLoad>(p_load);
        let execute = std::mem::transmute::<RawFarProc, FnPawnIoExecute>(p_exec);
        let close = std::mem::transmute::<RawFarProc, FnPawnIoClose>(p_close);

        let mut handle = 0isize;
        if open(&mut handle) < 0 || handle == 0 {
            let _ = FreeLibrary(hmod);
            return None;
        }

        if load(handle, blob.as_ptr(), blob.len()) < 0 {
            let _ = close(handle);
            let _ = FreeLibrary(hmod);
            return None;
        }

        let kind = if is_intel {
            let has_pkg_therm =
                leaf0.eax >= 6 && (std::arch::x86_64::__cpuid(6).eax & (1 << 6)) != 0;
            let mut tj_max = 100i16;
            let fn_name = PCSTR(c"ioctl_read_msr".as_ptr().cast());
            let msr = MSR_IA32_TEMPERATURE_TARGET;
            let mut out = 0u64;
            let mut ret = 0usize;
            if execute(handle, fn_name, &msr, 1, &mut out, 1, &mut ret) >= 0 && ret >= 1 {
                let candidate = ((out >> 16) & 0xFF) as i16;
                if (50..=125).contains(&candidate) {
                    tj_max = candidate;
                }
            }
            CpuVendorKind::Intel {
                tj_max,
                has_pkg_therm,
            }
        } else {
            CpuVendorKind::Amd
        };

        Some(PawnIoCpuTemp {
            hmod,
            handle,
            execute,
            close,
            kind,
        })
    }

    unsafe fn connect_wmi() -> Option<IWbemServices> {
        let locator: windows::Win32::System::Wmi::IWbemLocator =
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
        Some(svc)
    }

    #[cfg(test)]
    pub(super) fn d3dkmt_struct_size() -> usize {
        std::mem::size_of::<D3dkmtQueryStatistics>()
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::{ExtraTelemetry, BIT_CPU_TEMP, BIT_GPU_PCT, BIT_GPU_TEMP};
    use std::fs;
    use std::path::PathBuf;

    pub struct TelemetrySampler {
        cpu_temp_path: Option<PathBuf>,
        gpu_busy_path: Option<PathBuf>,
        gpu_temp_path: Option<PathBuf>,
        scanned: bool,
    }

    impl TelemetrySampler {
        pub fn new() -> Self {
            Self {
                cpu_temp_path: None,
                gpu_busy_path: None,
                gpu_temp_path: None,
                scanned: false,
            }
        }

        pub fn reset(&mut self) {}

        pub fn sample(&mut self, mask: u8) -> ExtraTelemetry {
            if !self.scanned {
                self.scanned = true;
                self.discover();
            }
            let mut out = ExtraTelemetry::default();
            if (mask & BIT_CPU_TEMP) != 0 {
                out.cpu_temp_c = self.cpu_temp_path.as_ref().and_then(|p| read_sysfs_temp(p));
            }
            if (mask & BIT_GPU_PCT) != 0 {
                out.gpu_percent = self.gpu_busy_path.as_ref().and_then(|p| {
                    fs::read_to_string(p)
                        .ok()
                        .and_then(|s| s.trim().parse::<u8>().ok())
                        .map(|v| v.min(100))
                });
            }
            if (mask & BIT_GPU_TEMP) != 0 {
                out.gpu_temp_c = self.gpu_temp_path.as_ref().and_then(|p| read_sysfs_temp(p));
            }
            out
        }

        fn discover(&mut self) {
            if let Ok(hwmons) = fs::read_dir("/sys/class/hwmon") {
                for entry in hwmons.flatten() {
                    let p = entry.path();
                    let name = fs::read_to_string(p.join("name"))
                        .unwrap_or_default()
                        .trim()
                        .to_ascii_lowercase();
                    if matches!(
                        name.as_str(),
                        "coretemp" | "k10temp" | "zenpower" | "cpu_thermal"
                    ) {
                        let cand = p.join("temp1_input");
                        if cand.exists() {
                            self.cpu_temp_path = Some(cand);
                            break;
                        }
                    }
                }
            }
            if self.cpu_temp_path.is_none() {
                if let Ok(zones) = fs::read_dir("/sys/class/thermal") {
                    let mut fallback: Option<PathBuf> = None;
                    for entry in zones.flatten() {
                        let p = entry.path();
                        let cand = p.join("temp");
                        if !cand.exists() {
                            continue;
                        }
                        let kind = fs::read_to_string(p.join("type"))
                            .unwrap_or_default()
                            .trim()
                            .to_ascii_lowercase();
                        if kind == "x86_pkg_temp" || kind.contains("cpu") || kind.contains("tctl") {
                            self.cpu_temp_path = Some(cand);
                            break;
                        }
                        if fallback.is_none() {
                            fallback = Some(cand);
                        }
                    }
                    if self.cpu_temp_path.is_none() {
                        self.cpu_temp_path = fallback;
                    }
                }
            }
            if let Ok(cards) = fs::read_dir("/sys/class/drm") {
                for entry in cards.flatten() {
                    let dev = entry.path().join("device");
                    if self.gpu_busy_path.is_none() {
                        let busy = dev.join("gpu_busy_percent");
                        if busy.exists() {
                            self.gpu_busy_path = Some(busy);
                        }
                    }
                    if self.gpu_temp_path.is_none() {
                        if let Ok(hwmons) = fs::read_dir(dev.join("hwmon")) {
                            for hw in hwmons.flatten() {
                                let t1 = hw.path().join("temp1_input");
                                if t1.exists() {
                                    self.gpu_temp_path = Some(t1);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn read_sysfs_temp(path: &std::path::Path) -> Option<i16> {
        let raw: f64 = fs::read_to_string(path).ok()?.trim().parse().ok()?;
        if !raw.is_finite() {
            return None;
        }
        let c = (raw / 1000.0).round();
        if (15.0..=120.0).contains(&c) {
            Some(c as i16)
        } else {
            None
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::ExtraTelemetry;

    pub struct TelemetrySampler;

    impl TelemetrySampler {
        pub fn new() -> Self {
            Self
        }

        pub fn reset(&mut self) {}

        pub fn sample(&mut self, _mask: u8) -> ExtraTelemetry {
            ExtraTelemetry::default()
        }
    }
}

pub use platform::TelemetrySampler;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_names_are_shortened_to_the_model() {
        for (raw, want) in [
            ("Intel(R) Core(TM) i5-6300HQ CPU @ 2.30GHz", "Core i5-6300HQ"),
            ("12th Gen Intel(R) Core(TM) i7-12700H", "Core i7-12700H"),
            ("Intel(R) Core(TM) Ultra 7 155H", "Core Ultra 7 155H"),
            ("Intel(R) Xeon(R) CPU E5-2680 v4 @ 2.40GHz", "Xeon E5-2680 v4"),
            ("AMD Ryzen 7 5800X 8-Core Processor             ", "Ryzen 7 5800X"),
            ("AMD Ryzen 9 5900HS with Radeon Graphics", "Ryzen 9 5900HS"),
        ] {
            assert_eq!(tidy_cpu_name(raw).as_deref(), Some(want));
        }
        assert_eq!(tidy_cpu_name("   "), None);
    }

    #[test]
    fn gpu_name_is_only_given_for_one_unambiguous_card() {
        let intel = (0x8086, "Intel(R) UHD Graphics 620".to_string());
        let nv = (0x10DE, "NVIDIA GeForce RTX 3060".to_string());
        let one = [intel.clone()];
        let two = [intel, nv];
        assert_eq!(pick_gpu_name(&one, false).as_deref(), Some("Intel UHD Graphics 620"));
        assert_eq!(pick_gpu_name(&two, true).as_deref(), Some("GeForce RTX 3060"));
        assert_eq!(pick_gpu_name(&two, false), None);
        assert_eq!(pick_gpu_name(&[], false), None);
    }

    #[test]
    fn thermal_parsers_convert_kelvin_and_reject_bogus_values() {
        assert_eq!(parse_thermal_celsius(3312.0), Some(58));
        assert_eq!(parse_thermal_celsius(331.15), Some(58));
        assert_eq!(parse_thermal_celsius(64.6), Some(65));
        assert_eq!(parse_thermal_celsius(0.0), None);
        assert_eq!(parse_thermal_celsius(273.15), None);
        assert_eq!(parse_thermal_celsius(2550.0), None);
        assert_eq!(parse_gpu_temp_deci_celsius(524), Some(52));
        assert_eq!(parse_gpu_temp_deci_celsius(0), None);
        assert_eq!(parse_gpu_temp_deci_celsius(2500), None);
        assert_eq!(parse_acpi_thermal_celsius(2982.0), None);
        assert_eq!(parse_acpi_thermal_celsius(3010.0), None);
        assert_eq!(parse_acpi_thermal_celsius(298.0), None);
        assert_eq!(parse_acpi_thermal_celsius(2732.0), None);
        assert_eq!(parse_acpi_thermal_celsius(3312.0), Some(58));
    }

    #[test]
    fn msr_and_smn_decoders_compute_cpu_temperatures() {
        // 0x1B1 package status keeps bit 31 clear while 0x19C core status requires it
        let pkg_val = 42u64 << 16;
        assert_eq!(decode_intel_msr_temp(100, pkg_val, false), Some(58));
        assert_eq!(decode_intel_msr_temp(100, pkg_val, true), None);
        assert_eq!(
            decode_intel_msr_temp(100, pkg_val | (1u64 << 31), true),
            Some(58)
        );
        // amd tctl encoding uses 0.125 C steps in bits [31:21] and optional -49 C offset at bit 19
        let smn_no_offset = 480u32 << 21;
        assert_eq!(decode_amd_smn_temp(smn_no_offset), Some(60));
        let smn_with_offset = (840u32 << 21) | (1u32 << 19);
        assert_eq!(decode_amd_smn_temp(smn_with_offset), Some(56));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_telemetry_sampler_and_d3dkmt_abi_smoke() {
        assert_eq!(platform::d3dkmt_struct_size(), 760);
        let mut sampler = TelemetrySampler::new();
        let snap = sampler.sample(MASK_ALL);
        if let Some(t) = snap.cpu_temp_c {
            assert!((15..=120).contains(&t));
        }
        if let Some(g) = snap.gpu_percent {
            assert!(g <= 100);
        }
        if let Some(gt) = snap.gpu_temp_c {
            assert!((10..=125).contains(&gt));
        }
    }
}
