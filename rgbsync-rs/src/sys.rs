//! Windows: quyen Admin, tu khoi dong (Task Scheduler), mot phien ban duy nhat.

use std::os::windows::process::CommandExt;
use std::process::Command;

const TASK: &str = "RGBsync-rs";
const NO_WINDOW: u32 = 0x0800_0000;
pub const PORT: u16 = 47418;

pub fn is_elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut tok = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok).is_err() {
            return false;
        }
        let mut e = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = GetTokenInformation(
            tok,
            TokenElevation,
            Some(&mut e as *mut _ as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(tok);
        ok && e.TokenIsElevated != 0
    }
}

/// Mo lai chinh minh voi quyen Admin (hop thoai UAC). true neu da mo.
pub fn relaunch_elevated() -> bool {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, w};
    let exe = std::env::current_exe().unwrap_or_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = unsafe {
        ShellExecuteW(None, w!("runas"), &HSTRING::from(exe.as_os_str()), &HSTRING::from(args.join(" ")), None, SW_SHOWNORMAL)
    };
    r.0 as isize > 32
}

pub fn autostart_enabled() -> bool {
    Command::new("schtasks")
        .args(["/Query", "/TN", TASK])
        .creation_flags(NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let out = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let tr = format!("\"{}\" --tray", exe.display());
        Command::new("schtasks")
            .args(["/Create", "/TN", TASK, "/TR", &tr, "/SC", "ONLOGON", "/RL", "HIGHEST", "/F"])
            .creation_flags(NO_WINDOW)
            .output()
    } else {
        Command::new("schtasks").args(["/Delete", "/TN", TASK, "/F"]).creation_flags(NO_WINDOW).output()
    }
    .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(crate::i18n::tf("schtasks lỗi: {}", &[&String::from_utf8_lossy(&out.stderr).trim()]))
    }
}

/// Phien ban dau tien: giu cong TCP. Phien sau: bao phien dau hien cua so roi thoat.
pub enum Instance {
    First(std::net::TcpListener),
    Other,
}

pub fn single_instance(msg: &str) -> Instance {
    use std::io::Write;
    match std::net::TcpListener::bind(("127.0.0.1", PORT)) {
        Ok(l) => Instance::First(l),
        Err(_) => {
            if let Ok(mut s) = std::net::TcpStream::connect(("127.0.0.1", PORT)) {
                let _ = s.write_all(msg.as_bytes());
            }
            Instance::Other
        }
    }
}
