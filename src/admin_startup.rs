//! Starts Rustamic as administrator at sign-in, through a Task Scheduler task. Creating or
//! deleting the task needs elevation once (`HELPER_ARG`); after that Windows asks nothing.

use windows::core::{w, BSTR, HSTRING, PCWSTR, PWSTR, VARIANT};
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL, HWND, LPARAM, WPARAM};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{
    GetTokenInformation, TokenElevation, TokenUser, TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::TaskScheduler::{
    ITaskFolder, ITaskService, TaskScheduler, TASK_CREATE_OR_UPDATE,
    TASK_LOGON_INTERACTIVE_TOKEN,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, OpenProcessToken, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

const TASK_NAME: &str = "DynamicRust (admin)";
/// `<exe> --admin-startup on|off <user sid>`: change the task and exit.
const HELPER_ARG: &str = "--admin-startup";

/// Handles the elevated helper run. Returns the exit code, or `None` for a normal start.
pub fn run_helper() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [flag, state, sid] = args.as_slice() else {
        return None;
    };
    if flag != HELPER_ARG {
        return None;
    }
    init_com();
    Some(if apply(state == "on", sid).is_ok() { 0 } else { 1 })
}

/// Looks up the state on a worker thread and posts it as `msg_id` with 0 or 1 in `wparam`.
pub fn query(hwnd_raw: isize, msg_id: u32) {
    spawn(hwnd_raw, msg_id, || {});
}

/// Turns the task on or off on a worker thread, asking for elevation when needed, then posts the
/// resulting state. `start_normally` keeps the ordinary startup entry once the task is gone.
pub fn change(hwnd_raw: isize, msg_id: u32, on: bool, start_normally: bool) {
    spawn(hwnd_raw, msg_id, move || {
        let Some(sid) = user_sid() else { return };
        if is_elevated() {
            let _ = apply(on, &sid);
        } else {
            run_elevated(on, &sid);
        }
        if is_on() == on {
            // Never both, or the ordinary one could win the race at sign-in.
            crate::system::set_start_with_windows(!on && start_normally);
        }
    });
}

fn spawn(hwnd_raw: isize, msg_id: u32, work: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new()
        .name("admin-startup".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            init_com();
            work();
            let on = usize::from(is_on());
            unsafe {
                let _ = PostMessageW(HWND(hwnd_raw as *mut _), msg_id, WPARAM(on), LPARAM(0));
            }
        });
}

fn init_com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

fn exe_path() -> Option<String> {
    let exe = std::env::current_exe().ok()?.to_string_lossy().into_owned();
    (!exe.is_empty() && !exe.contains('"')).then_some(exe)
}

fn root_folder() -> windows::core::Result<ITaskFolder> {
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let none = VARIANT::default();
        service.Connect(&none, &none, &none, &none)?;
        service.GetFolder(&BSTR::from("\\"))
    }
}

/// Whether the task exists, is enabled and starts this very program.
fn is_on() -> bool {
    let read = || unsafe {
        let task = root_folder()?.GetTask(&BSTR::from(TASK_NAME))?;
        Ok::<_, windows::core::Error>((task.Enabled()?.as_bool(), task.Xml()?.to_string()))
    };
    match (read(), exe_path()) {
        (Ok((true, xml)), Some(exe)) => {
            xml.to_lowercase().contains(&xml_escape(&exe).to_lowercase())
        }
        _ => false,
    }
}

fn apply(on: bool, sid: &str) -> windows::core::Result<()> {
    let bad = || windows::core::Error::from(windows::Win32::Foundation::E_INVALIDARG);
    let folder = root_folder()?;
    if !on {
        return unsafe { folder.DeleteTask(&BSTR::from(TASK_NAME), 0) };
    }
    // It ends up in XML and in an access list, so take nothing but a plain SID.
    if !sid.starts_with("S-1-") || !sid[4..].chars().all(|c| c.is_ascii_digit() || c == '-') {
        return Err(bad());
    }
    let xml = task_xml(&exe_path().ok_or_else(bad)?, sid);
    // Administrators own it; the user may look at it but not change it.
    let access = format!("D:(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{sid})");
    let none = VARIANT::default();
    unsafe {
        folder.RegisterTask(
            &BSTR::from(TASK_NAME),
            &BSTR::from(xml),
            TASK_CREATE_OR_UPDATE.0,
            &none,
            &none,
            TASK_LOGON_INTERACTIVE_TOKEN,
            &VARIANT::from(access.as_str()),
        )?;
    }
    Ok(())
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The defaults would skip the start on battery, stop it after three days and run it at low
/// priority, so all of that is spelled out.
fn task_xml(exe: &str, sid: &str) -> String {
    let exe = xml_escape(exe);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts Rustamic (Dynamic Rust) as administrator at sign-in</Description></RegistrationInfo>
  <Triggers><LogonTrigger><UserId>{sid}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>"{exe}"</Command></Exec></Actions>
</Task>"#
    )
}

/// Runs this program elevated to change the task. Waits for the answer to the Windows prompt.
fn run_elevated(on: bool, sid: &str) -> bool {
    let Some(exe) = exe_path() else { return false };
    let file = HSTRING::from(exe);
    let args = HSTRING::from(format!("{HELPER_ARG} {} {sid}", if on { "on" } else { "off" }));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info).is_err() || info.hProcess.is_invalid() {
            return false;
        }
        let _ = WaitForSingleObject(info.hProcess, 30_000);
        let mut code = 1u32;
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        code == 0
    }
}

fn with_token<T>(read: impl FnOnce(HANDLE) -> Option<T>) -> Option<T> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        let out = read(token);
        let _ = CloseHandle(token);
        out
    }
}

fn is_elevated() -> bool {
    with_token(|token| unsafe {
        let mut e = TOKEN_ELEVATION::default();
        let mut len = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
        GetTokenInformation(token, TokenElevation, Some(&mut e as *mut _ as *mut _), len, &mut len)
            .ok()?;
        Some(e.TokenIsElevated != 0)
    })
    .unwrap_or(false)
}

fn user_sid() -> Option<String> {
    with_token(|token| unsafe {
        // u64 keeps the buffer aligned for TOKEN_USER.
        let mut buf = [0u64; 32];
        let mut len = std::mem::size_of_val(&buf) as u32;
        GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr() as *mut _), len, &mut len)
            .ok()?;
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text).ok()?;
        let sid = text.to_string().ok();
        let _ = LocalFree(HLOCAL(text.0 as *mut _));
        sid
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_quotes_and_escapes_the_program_path() {
        let xml = task_xml(r"C:\Tom & Jerry\a.exe", "S-1-5-21-1");
        assert!(xml.contains(r#"<Command>"C:\Tom &amp; Jerry\a.exe"</Command>"#));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
    }

    #[test]
    fn a_made_up_sid_is_refused() {
        init_com();
        for sid in ["", "S-1-5<x>", "Everyone", "S-1-1-0)(A;;FA;;;WD"] {
            assert!(apply(true, sid).is_err());
        }
    }

    #[test]
    fn the_current_user_has_a_sid() {
        assert!(user_sid().unwrap().starts_with("S-1-"));
    }

    /// `cargo test -- --ignored`: asks the real Task Scheduler to check the task, not to add it.
    #[test]
    #[ignore = "needs the Task Scheduler service"]
    fn task_scheduler_accepts_the_task() {
        use windows::Win32::System::TaskScheduler::TASK_VALIDATE_ONLY;
        init_com();
        let xml = task_xml(&exe_path().unwrap(), &user_sid().unwrap());
        let none = VARIANT::default();
        let (name, xml) = (BSTR::from("Rustamic test"), BSTR::from(xml));
        let how = TASK_LOGON_INTERACTIVE_TOKEN;
        let res = unsafe {
            root_folder().unwrap().RegisterTask(
                &name, &xml, TASK_VALIDATE_ONLY.0, &none, &none, how, &none,
            )
        };
        // Validation creates nothing, so success comes back without a task object.
        if let Err(e) = res {
            assert!(e.code().is_ok(), "{e}");
        }
    }
}
