use serde_json::Value;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use crate::i18n::Lang;
use crate::lyrics::{url_encode_component, WinHttpClient};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    /// 0 = Monday .. 6 = Sunday
    pub weekday: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LunarDate {
    pub day: u32,
    pub month: u32,
    pub year: i32,
    pub is_leap: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeatherIcon {
    Clear,
    PartlyCloudy,
    Cloudy,
    Fog,
    Drizzle,
    Rain,
    Snow,
    Storm,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WeatherInfo {
    pub temp_c: f32,
    pub feels_like_c: f32,
    pub temp_max_c: f32,
    pub temp_min_c: f32,
    pub humidity: u8,
    pub wind_kmh: f32,
    pub wmo_code: u16,
    pub is_day: bool,
    pub city: String,
    pub loaded: bool,
    pub loading: bool,
    pub failed: bool,
}

pub struct WeatherController {
    pub latest: Arc<Mutex<WeatherInfo>>,
    tx: mpsc::Sender<String>,
    last_req: Option<(String, Instant)>,
}

const WEATHER_TTL: Duration = Duration::from_secs(30 * 60);

impl WeatherController {
    pub fn request_refresh(&mut self, city: &str, force: bool) {
        let key = city.trim().to_string();
        if !force {
            if let Some((ref prev, at)) = self.last_req {
                if prev == &key && at.elapsed() < WEATHER_TTL {
                    return;
                }
            }
        }
        self.last_req = Some((key.clone(), Instant::now()));
        let _ = self.tx.send(key);
    }
}

pub fn today_local() -> LocalDate {
    #[cfg(target_os = "windows")]
    unsafe {
        let st = windows::Win32::System::SystemInformation::GetLocalTime();
        let weekday = if st.wDayOfWeek == 0 {
            6
        } else {
            (st.wDayOfWeek as u32).saturating_sub(1)
        };
        LocalDate {
            year: st.wYear as i32,
            month: (st.wMonth as u32).clamp(1, 12),
            day: (st.wDay as u32).clamp(1, 31),
            weekday,
        }
    }
    #[cfg(not(target_os = "windows"))]
    unsafe {
        let mut t: libc::time_t = 0;
        libc::time(&mut t);
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        let weekday = if tm.tm_wday == 0 {
            6
        } else {
            (tm.tm_wday as u32).saturating_sub(1)
        };
        LocalDate {
            year: tm.tm_year + 1900,
            month: (tm.tm_mon + 1).clamp(1, 12) as u32,
            day: tm.tm_mday.clamp(1, 31) as u32,
            weekday,
        }
    }
}

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Returns 0 = Monday .. 6 = Sunday for the 1st of `(year, month)`.
pub fn first_weekday_of_month(year: i32, month: u32) -> u32 {
    let jd = jd_from_date(1, month as i32, year);
    ((jd % 7 + 7) % 7) as u32
}

pub fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) + delta;
    let ny = total.div_euclid(12);
    let nm = total.rem_euclid(12) as u32 + 1;
    (ny, nm)
}

// ------------------------------------------------------------------- Vietnamese / East Asian Lunar Calendar
// Ho Ngoc Duc astronomical algorithm (UTC+7 Vietnam standard time, exact 1900..2100).

fn jd_from_date(dd: i32, mm: i32, yy: i32) -> i32 {
    let a = (14 - mm) / 12;
    let y = yy + 4800 - a;
    let m = mm + 12 * a - 3;
    let mut jd = dd + (153 * m + 2) / 5 + 365 * y + y / 4 - y / 100 + y / 400 - 32045;
    if jd < 2299161 {
        jd = dd + (153 * m + 2) / 5 + 365 * y + y / 4 - 32083;
    }
    jd
}

fn new_moon_jd(k: i32) -> f64 {
    let t = k as f64 / 1236.85;
    let t2 = t * t;
    let t3 = t2 * t;
    let dr = std::f64::consts::PI / 180.0;
    let mut jd1 = 2415020.75933 + 29.53058868 * k as f64 + 0.0001178 * t2 - 0.000000155 * t3;
    jd1 += 0.00033 * ((166.56 + 132.87 * t - 0.009173 * t2) * dr).sin();
    let m = 359.2242 + 29.10535608 * k as f64 - 0.0000333 * t2 - 0.00000347 * t3;
    let mpr = 306.0253 + 385.81691806 * k as f64 + 0.0107306 * t2 + 0.00001236 * t3;
    let f = 21.2964 + 390.67050646 * k as f64 - 0.0016528 * t2 - 0.00000239 * t3;
    let c1 = (0.1734 - 0.000393 * t) * (m * dr).sin() + 0.0021 * (2.0 * dr * m).sin()
        - 0.4068 * (mpr * dr).sin()
        + 0.0161 * (dr * 2.0 * mpr).sin()
        - 0.0004 * (dr * 3.0 * mpr).sin()
        + 0.0104 * (dr * 2.0 * f).sin()
        - 0.0051 * (dr * (m + mpr)).sin()
        - 0.0074 * (dr * (m - mpr)).sin()
        + 0.0004 * (dr * (2.0 * f + m)).sin()
        - 0.0004 * (dr * (2.0 * f - m)).sin()
        - 0.0006 * (dr * (2.0 * f + mpr)).sin()
        + 0.0010 * (dr * (2.0 * f - mpr)).sin()
        + 0.0005 * (dr * (2.0 * mpr + m)).sin();
    let delta_t = if t < -11.0 {
        0.001 + 0.000839 * t + 0.0002261 * t2 - 0.00000845 * t3 - 0.000000081 * t * t3
    } else {
        -0.000278 + 0.000265 * t + 0.000262 * t2
    };
    jd1 + c1 - delta_t
}

fn new_moon_day(k: i32, tz: f64) -> i32 {
    (new_moon_jd(k) + 0.5 + tz / 24.0).floor() as i32
}

fn sun_longitude_sector(jdn: i32, tz: f64) -> i32 {
    let t = (jdn as f64 - 2451545.5 - tz / 24.0) / 36525.0;
    let t2 = t * t;
    let dr = std::f64::consts::PI / 180.0;
    let m = 357.52910 + 35999.05030 * t - 0.0001559 * t2 - 0.00000048 * t * t2;
    let l0 = 280.46645 + 36000.76983 * t + 0.0003032 * t2;
    let dl = (1.914600 - 0.004817 * t - 0.000014 * t2) * (dr * m).sin()
        + (0.019993 - 0.000101 * t) * (dr * 2.0 * m).sin()
        + 0.000290 * (dr * 3.0 * m).sin();
    let mut l = (l0 + dl) * dr;
    let tau = std::f64::consts::TAU;
    l -= tau * (l / tau).floor();
    (l / std::f64::consts::PI * 6.0).floor() as i32
}

fn lunar_month11(yy: i32, tz: f64) -> i32 {
    let off = jd_from_date(31, 12, yy) - 2415021;
    let k = (off as f64 / 29.530588853).floor() as i32;
    let mut nm = new_moon_day(k, tz);
    if sun_longitude_sector(nm, tz) >= 9 {
        nm = new_moon_day(k - 1, tz);
    }
    nm
}

fn leap_month_offset(a11: i32, tz: f64) -> i32 {
    let k = ((a11 as f64 - 2415021.076998695) / 29.530588853 + 0.5).floor() as i32;
    let mut last;
    let mut i = 1;
    let mut arc = sun_longitude_sector(new_moon_day(k + i, tz), tz);
    loop {
        last = arc;
        i += 1;
        arc = sun_longitude_sector(new_moon_day(k + i, tz), tz);
        if arc == last || i >= 14 {
            break;
        }
    }
    i - 1
}

pub fn solar_to_lunar(year: i32, month: u32, day: u32) -> LunarDate {
    const TZ: f64 = 7.0;
    let day_num = jd_from_date(day as i32, month as i32, year);
    let k = ((day_num as f64 - 2415021.076998695) / 29.530588853).floor() as i32;
    let mut month_start = new_moon_day(k + 1, TZ);
    if month_start > day_num {
        month_start = new_moon_day(k, TZ);
    }
    let mut a11 = lunar_month11(year, TZ);
    let mut b11 = a11;
    let mut lunar_year;
    if a11 >= month_start {
        lunar_year = year;
        a11 = lunar_month11(year - 1, TZ);
    } else {
        lunar_year = year + 1;
        b11 = lunar_month11(year + 1, TZ);
    }
    let lunar_day = (day_num - month_start + 1) as u32;
    let diff = ((month_start - a11) as f64 / 29.0).floor() as i32;
    let mut is_leap = false;
    let mut lunar_month = diff + 11;
    if b11 - a11 > 365 {
        let leap_off = leap_month_offset(a11, TZ);
        if diff >= leap_off {
            lunar_month = diff + 10;
            if diff == leap_off {
                is_leap = true;
            }
        }
    }
    if lunar_month > 12 {
        lunar_month -= 12;
    }
    if lunar_month >= 11 && diff < 4 {
        lunar_year -= 1;
    }
    LunarDate {
        day: lunar_day,
        month: lunar_month as u32,
        year: lunar_year,
        is_leap,
    }
}

pub fn can_chi_year(lunar_year: i32, lang: Lang) -> String {
    const CAN_VI: [&str; 10] = [
        "Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ", "Canh", "Tân", "Nhâm", "Quý",
    ];
    const CHI_VI: [&str; 12] = [
        "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi",
    ];
    const CAN_ZH: [&str; 10] = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸"];
    const CHI_ZH: [&str; 12] = [
        "子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥",
    ];
    let can_idx = (lunar_year + 6).rem_euclid(10) as usize;
    let chi_idx = (lunar_year + 8).rem_euclid(12) as usize;
    match lang {
        Lang::Zh => format!("{}{}年", CAN_ZH[can_idx], CHI_ZH[chi_idx]),
        _ => format!("{} {}", CAN_VI[can_idx], CHI_VI[chi_idx]),
    }
}

// ------------------------------------------------------------------- Live Weather (Open-Meteo + ipwho.is)

pub fn weather_icon_for_wmo(code: u16) -> WeatherIcon {
    match code {
        0 => WeatherIcon::Clear,
        1 | 2 => WeatherIcon::PartlyCloudy,
        3 => WeatherIcon::Cloudy,
        45 | 48 => WeatherIcon::Fog,
        51..=57 => WeatherIcon::Drizzle,
        61..=67 | 80..=82 => WeatherIcon::Rain,
        71..=77 | 85 | 86 => WeatherIcon::Snow,
        95..=99 => WeatherIcon::Storm,
        _ => WeatherIcon::PartlyCloudy,
    }
}

pub fn weather_label_for_wmo(code: u16, lang: Lang) -> &'static str {
    match (weather_icon_for_wmo(code), lang) {
        (WeatherIcon::Clear, Lang::En) => "Clear",
        (WeatherIcon::Clear, Lang::Vi) => "Quang đãng",
        (WeatherIcon::Clear, Lang::Zh) => "晴朗",
        (WeatherIcon::PartlyCloudy, Lang::En) => "Partly Cloudy",
        (WeatherIcon::PartlyCloudy, Lang::Vi) => "Ít mây",
        (WeatherIcon::PartlyCloudy, Lang::Zh) => "多云",
        (WeatherIcon::Cloudy, Lang::En) => "Cloudy",
        (WeatherIcon::Cloudy, Lang::Vi) => "Nhiều mây",
        (WeatherIcon::Cloudy, Lang::Zh) => "阴天",
        (WeatherIcon::Fog, Lang::En) => "Foggy",
        (WeatherIcon::Fog, Lang::Vi) => "Sương mù",
        (WeatherIcon::Fog, Lang::Zh) => "有雾",
        (WeatherIcon::Drizzle, Lang::En) => "Drizzle",
        (WeatherIcon::Drizzle, Lang::Vi) => "Mưa phùn",
        (WeatherIcon::Drizzle, Lang::Zh) => "毛毛雨",
        (WeatherIcon::Rain, Lang::En) => "Rain",
        (WeatherIcon::Rain, Lang::Vi) => "Có mưa",
        (WeatherIcon::Rain, Lang::Zh) => "下雨",
        (WeatherIcon::Snow, Lang::En) => "Snow",
        (WeatherIcon::Snow, Lang::Vi) => "Có tuyết",
        (WeatherIcon::Snow, Lang::Zh) => "下雪",
        (WeatherIcon::Storm, Lang::En) => "Thunderstorm",
        (WeatherIcon::Storm, Lang::Vi) => "Dông bão",
        (WeatherIcon::Storm, Lang::Zh) => "雷阵雨",
    }
}

fn is_auto_weather_city(city: &str) -> bool {
    let trimmed = city.trim();
    trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto")
}

fn resolve_location(http: &mut WinHttpClient, city: &str) -> Option<(f64, f64, String)> {
    let trimmed = city.trim();
    if !is_auto_weather_city(trimmed) {
        let q = format!(
            "/v1/search?name={}&count=1&language=en&format=json",
            url_encode_component(trimmed)
        );
        if let Ok((200, body)) =
            http.get("geocoding-api.open-meteo.com", &q, "Accept: application/json\r\n")
        {
            if let Ok(val) = serde_json::from_str::<Value>(&body) {
                if let Some(first) = val["results"].as_array().and_then(|a| a.first()) {
                    let lat = first["latitude"].as_f64()?;
                    let lon = first["longitude"].as_f64()?;
                    let name = first["name"].as_str().unwrap_or(trimmed).to_string();
                    return Some((lat, lon, name));
                }
            }
        }
        return None;
    }

    if let Ok((200, body)) = http.get("ipwho.is", "/", "Accept: application/json\r\n") {
        if let Ok(val) = serde_json::from_str::<Value>(&body) {
            if val["success"].as_bool().unwrap_or(true) {
                if let (Some(lat), Some(lon)) =
                    (val["latitude"].as_f64(), val["longitude"].as_f64())
                {
                    let name = val["city"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .or_else(|| val["region"].as_str().filter(|s| !s.is_empty()))
                        .unwrap_or("Local")
                        .to_string();
                    return Some((lat, lon, name));
                }
            }
        }
    }
    None
}

fn fetch_weather(http: &mut WinHttpClient, city: &str) -> Option<WeatherInfo> {
    let (lat, lon, resolved_city) = resolve_location(http, city)?;
    let path = format!(
        "/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,apparent_temperature,relative_humidity_2m,is_day,weather_code,wind_speed_10m&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1"
    );
    let (200, body) = http.get("api.open-meteo.com", &path, "Accept: application/json\r\n").ok()? else {
        return None;
    };
    let val = serde_json::from_str::<Value>(&body).ok()?;
    let cur = &val["current"];
    let temp_c = cur["temperature_2m"].as_f64()? as f32;
    let feels_like_c = cur["apparent_temperature"].as_f64().unwrap_or(temp_c as f64) as f32;
    let humidity = cur["relative_humidity_2m"]
        .as_f64()
        .unwrap_or(0.0)
        .clamp(0.0, 100.0)
        .round() as u8;
    let wind_kmh = cur["wind_speed_10m"].as_f64().unwrap_or(0.0) as f32;
    let wmo_code = cur["weather_code"].as_u64().unwrap_or(0) as u16;
    let is_day = cur["is_day"].as_u64().unwrap_or(1) != 0;
    let temp_max_c = val["daily"]["temperature_2m_max"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|v| v.as_f64())
        .unwrap_or(temp_c as f64) as f32;
    let temp_min_c = val["daily"]["temperature_2m_min"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|v| v.as_f64())
        .unwrap_or(temp_c as f64) as f32;
    Some(WeatherInfo {
        temp_c,
        feels_like_c,
        temp_max_c,
        temp_min_c,
        humidity,
        wind_kmh,
        wmo_code,
        is_day,
        city: resolved_city,
        loaded: true,
        loading: false,
        failed: false,
    })
}

#[cfg(target_os = "windows")]
pub fn start_weather_service(hwnd_raw: isize, msg_id: u32) -> WeatherController {
    start_weather_service_inner(Arc::new(move || unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            windows::Win32::Foundation::HWND(hwnd_raw as *mut std::ffi::c_void),
            msg_id,
            windows::Win32::Foundation::WPARAM(0),
            windows::Win32::Foundation::LPARAM(0),
        );
    }))
}

#[cfg(not(target_os = "windows"))]
pub fn start_weather_service(wake: Arc<dyn Fn() + Send + Sync>) -> WeatherController {
    start_weather_service_inner(wake)
}

fn start_weather_service_inner(wake_ui: Arc<dyn Fn() + Send + Sync>) -> WeatherController {
    let latest = Arc::new(Mutex::new(WeatherInfo::default()));
    let (tx, rx) = mpsc::channel::<String>();
    let latest_bg = latest.clone();

    let _ = std::thread::Builder::new()
        .name("weather-service".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            let mut http = WinHttpClient::new();
            while let Ok(mut city) = rx.recv() {
                while let Ok(newer) = rx.try_recv() {
                    city = newer;
                }
                if let Ok(mut g) = latest_bg.lock() {
                    g.loading = true;
                    g.failed = false;
                }
                wake_ui();
                match fetch_weather(&mut http, &city) {
                    Some(info) => {
                        if let Ok(mut g) = latest_bg.lock() {
                            *g = info;
                        }
                    }
                    None => {
                        if let Ok(mut g) = latest_bg.lock() {
                            g.loaded = false;
                            g.loading = false;
                            g.failed = true;
                        }
                    }
                }
                wake_ui();
            }
        });

    WeatherController {
        latest,
        tx,
        last_req: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vietnamese_lunar_calendar_matches_official_tet_and_leap_months() {
        assert_eq!(
            solar_to_lunar(2024, 2, 10),
            LunarDate {
                day: 1,
                month: 1,
                year: 2024,
                is_leap: false,
            }
        );
        assert_eq!(can_chi_year(2024, Lang::Vi), "Giáp Thìn");

        assert_eq!(
            solar_to_lunar(2025, 1, 29),
            LunarDate {
                day: 1,
                month: 1,
                year: 2025,
                is_leap: false,
            }
        );
        assert_eq!(can_chi_year(2025, Lang::Vi), "Ất Tỵ");

        assert_eq!(
            solar_to_lunar(2026, 2, 17),
            LunarDate {
                day: 1,
                month: 1,
                year: 2026,
                is_leap: false,
            }
        );
        assert_eq!(can_chi_year(2026, Lang::Vi), "Bính Ngọ");
        assert_eq!(can_chi_year(2026, Lang::Zh), "丙午年");

        // 2025 has leap 6th lunar month starting 2025-07-25
        assert_eq!(
            solar_to_lunar(2025, 7, 25),
            LunarDate {
                day: 1,
                month: 6,
                year: 2025,
                is_leap: true,
            }
        );
    }

    #[test]
    fn calendar_month_math_handles_leap_years_and_rollover() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(shift_month(2026, 1, -1), (2025, 12));
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
    }

    #[test]
    fn weather_city_empty_or_auto_uses_ip_location() {
        assert!(is_auto_weather_city(""));
        assert!(is_auto_weather_city("   "));
        assert!(is_auto_weather_city("auto"));
        assert!(is_auto_weather_city("AUTO"));
        assert!(!is_auto_weather_city("Hanoi"));
    }
}
