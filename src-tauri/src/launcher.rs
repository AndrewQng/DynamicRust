use crate::dock;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub name: String,
    pub target: String,
    pub category: String,
    pub icon: Option<String>,
}

#[cfg(windows)]
pub fn launch_target(target: &str) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("Empty target".to_string());
    }

    let wide: Vec<u16> = OsStr::new(trimmed)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let result = ShellExecuteW(
            HWND::default(),
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (result.0 as isize) <= 32 {
            return Err(format!("Failed to open target: {trimmed}"));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn launch_target(_target: &str) -> Result<(), String> {
    Ok(())
}

fn collect_shortcuts(dir: &Path, depth: u8, out: &mut Vec<InstalledApp>, seen: &mut HashSet<String>) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_shortcuts(&path, depth + 1, out, seen);
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        // Skip .url spam links; index real installed .lnk applications only
        if ext != "lnk" {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let lower = stem.to_lowercase();
        if lower.contains("uninstall")
            || lower.contains("readme")
            || lower.contains("help")
            || lower.contains("manual")
            || lower.contains("release notes")
            || lower.contains("documentation")
            || lower.contains("documents")
            || lower.contains("website")
            || lower.contains("license")
            || lower.starts_with("==")
        {
            continue;
        }
        if seen.insert(lower) {
            let category = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .filter(|&n| !n.eq_ignore_ascii_case("Programs"))
                .unwrap_or("Application")
                .to_string();
            let target_str = path.to_string_lossy().to_string();
            let icon = dock::extract_file_icon(&target_str, 48);
            out.push(InstalledApp {
                name: stem.to_string(),
                target: target_str,
                category,
                icon,
            });
        }
    }
}

pub fn scan_installed_apps() -> Vec<InstalledApp> {
    let mut apps = Vec::with_capacity(80);
    let mut seen = HashSet::new();

    let builtins = [
        ("File Explorer", "C:\\Windows\\explorer.exe", "System"),
        ("Task Manager", "C:\\Windows\\System32\\Taskmgr.exe", "System"),
        ("Notepad", "C:\\Windows\\System32\\notepad.exe", "System"),
        ("Control Panel", "C:\\Windows\\System32\\control.exe", "System"),
        ("Terminal", "wt.exe", "System"),
        ("Settings", "ms-settings:", "System"),
        ("Snipping Tool", "ms-screenclip:", "System"),
    ];
    for (name, target, cat) in builtins {
        seen.insert(name.to_lowercase());
        let icon = if target.contains('\\') {
            dock::extract_file_icon(target, 48)
        } else {
            None
        };
        apps.push(InstalledApp {
            name: name.to_string(),
            target: target.to_string(),
            category: cat.to_string(),
            icon,
        });
    }

    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(pd) = std::env::var("ProgramData") {
        roots.push(PathBuf::from(pd).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Ok(ad) = std::env::var("APPDATA") {
        roots.push(PathBuf::from(ad).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }

    for root in roots {
        collect_shortcuts(&root, 0, &mut apps, &mut seen);
    }

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

#[cfg(windows)]
pub fn run_power_action(action: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use windows::Win32::System::Shutdown::LockWorkStation;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    match action {
        "lock" => unsafe {
            LockWorkStation().map_err(|e| e.to_string())?;
        },
        "sleep" => {
            Command::new("rundll32.exe")
                .args(["powrprof.dll,SetSuspendState", "0,1,0"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        "restart" => {
            Command::new("shutdown")
                .args(["/r", "/t", "0"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        "shutdown" => {
            Command::new("shutdown")
                .args(["/s", "/t", "0"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn run_power_action(_action: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn get_brightness() -> Option<u32> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction SilentlyContinue | Select-Object -First 1).CurrentBrightness",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
    txt.parse::<u32>().ok().map(|v| v.min(100))
}

#[cfg(not(windows))]
pub fn get_brightness() -> Option<u32> {
    Some(80)
}

#[cfg(windows)]
pub fn set_brightness(level: u32) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let clamped = level.clamp(5, 100);

    std::thread::spawn(move || {
        let cmd = format!(
            "$m = Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods -ErrorAction SilentlyContinue | Select-Object -First 1; if ($m) {{ Invoke-CimMethod -InputObject $m -MethodName WmiSetBrightness -Arguments @{{ Timeout = 0; Brightness = {clamped} }} | Out-Null }}"
        );
        let _ = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &cmd,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    });
    Ok(())
}

#[cfg(not(windows))]
pub fn set_brightness(_level: u32) -> Result<(), String> {
    Ok(())
}
