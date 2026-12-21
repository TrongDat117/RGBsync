//! Windows: quyen Admin, tu khoi dong (Task Scheduler), mot phien ban duy nhat.

use std::os::windows::process::CommandExt;
use std::process::Command;

const TASK: &str = "RGBsync-rs";
const NO_WINDOW: u32 = 0x0800_0000;
pub const PORT: u16 = 47418;

/// Ten tien trinh cua app den Gigabyte (GCC co RGB Fusion ben trong; RGB Fusion ban rieng cu)
const GCC_PROCS: [&str; 3] = ["GCC.exe", "RGBFusion.exe", "RGBFusion2.exe"];

/// Gigabyte Control Center / RGB Fusion co dang chay khong
pub fn gcc_running() -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = false;
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..len]);
            if GCC_PROCS.iter().any(|p| name.eq_ignore_ascii_case(p)) {
                found = true;
                break;
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
        found
    }
}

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
        let ok = GetTokenInformation(tok, TokenElevation, Some(&mut e as *mut _ as *mut _), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut len).is_ok();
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
    let r = unsafe { ShellExecuteW(None, w!("runas"), &HSTRING::from(exe.as_os_str()), &HSTRING::from(args.join(" ")), None, SW_SHOWNORMAL) };
    r.0 as isize > 32
}

pub fn autostart_enabled() -> bool {
    Command::new("schtasks").args(["/Query", "/TN", TASK]).creation_flags(NO_WINDOW).output().map(|o| o.status.success()).unwrap_or(false)
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let out = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let tr = format!("\"{}\" --tray", exe.display());
        Command::new("schtasks").args(["/Create", "/TN", TASK, "/TR", &tr, "/SC", "ONLOGON", "/RL", "HIGHEST", "/F"]).creation_flags(NO_WINDOW).output()
    } else {
        Command::new("schtasks").args(["/Delete", "/TN", TASK, "/F"]).creation_flags(NO_WINDOW).output()
    }
    .map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(crate::i18n::tf("schtasks lỗi: {}", &[&String::from_utf8_lossy(&out.stderr).trim()])) }
}

/// Phien ban dau tien: giu cong TCP. Phien sau: bao phien dau hien cua so roi thoat.
pub enum Instance {
    First(std::net::TcpListener),
    Other,
}

/// Gui lenh cho ban dang chay (neu co). true = da co ban khac nhan lenh.
pub fn signal_existing(msg: &str) -> bool {
    use std::io::Write;
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], PORT));
    match std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(300)) {
        Ok(mut s) => s.write_all(msg.as_bytes()).is_ok(),
        Err(_) => false,
    }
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

/// Phong da cai doc tu registry (may + rieng tai khoan): (ten hien thi, tep hoac duong dan day du)
pub fn registry_fonts() -> Vec<(String, String)> {
    use windows::Win32::System::Registry::*;
    use windows::core::w;
    let mut out = Vec::new();
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let mut key = HKEY::default();
        // SAFETY: khoa chi doc, dong lai o cuoi
        unsafe {
            if RegOpenKeyExW(root, w!("Software\\Microsoft\\Windows NT\\CurrentVersion\\Fonts"), None, KEY_READ, &mut key).is_err() {
                continue;
            }
            let mut i = 0u32;
            loop {
                let mut name = [0u16; 512];
                let mut nlen = name.len() as u32;
                let mut data = [0u8; 2048];
                let mut dlen = data.len() as u32;
                let mut ty = 0u32;
                let r = RegEnumValueW(
                    key,
                    i,
                    Some(windows::core::PWSTR(name.as_mut_ptr())),
                    &mut nlen,
                    None,
                    Some(&mut ty as *mut u32),
                    Some(data.as_mut_ptr()),
                    Some(&mut dlen),
                );
                if r.is_err() {
                    break;
                }
                i += 1;
                if ty != REG_SZ.0 && ty != REG_EXPAND_SZ.0 {
                    continue;
                }
                let n = String::from_utf16_lossy(&name[..nlen as usize]);
                let wide: Vec<u16> = data[..dlen as usize].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|c| *c != 0).collect();
                let mut v = String::from_utf16_lossy(&wide);
                if v.contains('%') {
                    for (k, val) in std::env::vars() {
                        v = v.replace(&format!("%{k}%"), &val);
                    }
                }
                out.push((n, v));
            }
            let _ = RegCloseKey(key);
        }
    }
    out
}
