//! PawnIO (namazso) qua PawnIOLib.dll: nap module da ky (IntelMSR, SmbusI801) va goi ioctl.
//! Can quyen Admin + driver PawnIO da cai.

use anyhow::{Result, anyhow, bail};
use libloading::Library;
use std::ffi::{CString, c_void};

type FnOpen = unsafe extern "system" fn(*mut *mut c_void) -> i32;
type FnLoad = unsafe extern "system" fn(*mut c_void, *const u8, usize) -> i32;
type FnExec = unsafe extern "system" fn(*mut c_void, *const i8, *const u64, usize, *mut u64, usize, *mut usize) -> i32;
type FnClose = unsafe extern "system" fn(*mut c_void) -> i32;

pub struct PawnIo {
    _lib: Library,
    exec: FnExec,
    close: FnClose,
    h: *mut c_void,
}

unsafe impl Send for PawnIo {}

/// Chi nap tu thu muc cai dat PawnIO (app chay quyen Admin: khong tim DLL theo duong dan tuong doi)
fn lib_paths() -> Vec<std::path::PathBuf> {
    let pf = std::env::var_os("ProgramW6432")
        .or_else(|| std::env::var_os("ProgramFiles"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| r"C:\Program Files".into());
    vec![pf.join(r"PawnIO\PawnIOLib.dll"), r"C:\Program Files\PawnIO\PawnIOLib.dll".into()]
}

impl PawnIo {
    pub fn load_module(blob: &[u8]) -> Result<Self> {
        unsafe {
            let lib = lib_paths()
                .iter()
                .find_map(|p| Library::new(p).ok())
                .ok_or_else(|| anyhow!("{}", crate::i18n::tr("Không thấy PawnIOLib.dll (chưa cài PawnIO?)")))?;
            let open: FnOpen = *lib.get(b"pawnio_open\0")?;
            let load: FnLoad = *lib.get(b"pawnio_load\0")?;
            let exec: FnExec = *lib.get(b"pawnio_execute\0")?;
            let close: FnClose = *lib.get(b"pawnio_close\0")?;
            let mut h = std::ptr::null_mut();
            let hr = open(&mut h);
            if hr < 0 || h.is_null() {
                bail!("{}", crate::i18n::tf("pawnio_open lỗi 0x{} (cần quyền Admin)", &[&format!("{:08X}", hr as u32)]));
            }
            let hr = load(h, blob.as_ptr(), blob.len());
            if hr < 0 {
                close(h);
                bail!("{}", crate::i18n::tf("pawnio_load lỗi 0x{}", &[&format!("{:08X}", hr as u32)]));
            }
            Ok(Self { _lib: lib, exec, close, h })
        }
    }

    pub fn execute(&self, name: &str, input: &[u64], out_len: usize) -> Result<Vec<u64>> {
        let cname = CString::new(name)?;
        let mut out = vec![0u64; out_len];
        let mut ret = 0usize;
        let hr = unsafe {
            (self.exec)(self.h, cname.as_ptr(), input.as_ptr(), input.len(), out.as_mut_ptr(), out_len, &mut ret)
        };
        if hr < 0 {
            bail!("{}", crate::i18n::tf("{} lỗi 0x{}", &[&name, &format!("{:08X}", hr as u32)]));
        }
        out.truncate(ret);
        Ok(out)
    }
}

impl Drop for PawnIo {
    fn drop(&mut self) {
        unsafe {
            (self.close)(self.h);
        }
    }
}

// ---------------------------------------------------------------- MSR / nhiet CPU --
pub struct IntelMsr {
    io: PawnIo,
    tjmax: f32,
}

static INTEL_MSR_BIN: &[u8] = include_bytes!("../pawnio/IntelMSR.bin");
static SMBUS_I801_BIN: &[u8] = include_bytes!("../pawnio/SmbusI801.bin");

impl IntelMsr {
    pub fn open() -> Result<Self> {
        let io = PawnIo::load_module(INTEL_MSR_BIN)?;
        let mut s = Self { io, tjmax: 100.0 };
        if let Ok(v) = s.read(0x1A2) {
            let t = ((v >> 16) & 0xFF) as f32;
            if t > 50.0 {
                s.tjmax = t;
            }
        }
        Ok(s)
    }

    fn read(&self, msr: u64) -> Result<u64> {
        let o = self.io.execute("ioctl_read_msr", &[msr], 1)?;
        o.first().copied().ok_or_else(|| anyhow!("{}", crate::i18n::tr("MSR trống")))
    }

    /// Nhiet do goi CPU (IA32_PACKAGE_THERM_STATUS 0x1B1)
    pub fn package_temp(&self) -> Option<f32> {
        let v = self.read(0x1B1).ok()?;
        if v & 0x8000_0000 == 0 {
            return None;
        }
        Some(self.tjmax - ((v >> 16) & 0x7F) as f32)
    }
}

// -------------------------------------------------------------- SMBus i801 --
const SMBUS_BYTE_DATA: u64 = 2;
const SMBUS_WORD_DATA: u64 = 3;
const READ: u64 = 1;
const WRITE: u64 = 0;

/// Mutex dung chung voi cac app khac (HWiNFO, LHM...) khi dung bus SMBus / ISA.
pub(crate) struct SmbusMutex(windows::Win32::Foundation::HANDLE);

impl SmbusMutex {
    fn acquire() -> Option<Self> {
        Self::named(windows::core::w!("Global\\Access_SMBUS.HTP.Method"))
    }

    pub(crate) fn named(name: windows::core::PCWSTR) -> Option<Self> {
        use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
        use windows::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
        unsafe {
            let h = CreateMutexW(None, false, name).ok()?;
            let r = WaitForSingleObject(h, 1000);
            if r == WAIT_OBJECT_0 || r == WAIT_ABANDONED {
                Some(Self(h))
            } else {
                // app khac dang giu bus: khong chen vao giua giao dich cua no
                let _ = CloseHandle(h);
                None
            }
        }
    }
}

impl Drop for SmbusMutex {
    fn drop(&mut self) {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::ReleaseMutex;
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

pub struct Smbus {
    io: PawnIo,
}

impl Smbus {
    pub fn open() -> Result<Self> {
        let io = PawnIo::load_module(SMBUS_I801_BIN)?;
        let id = io.execute("ioctl_identity", &[], 3)?;
        if id.get(1).copied().unwrap_or(0) == 0 {
            bail!("{}", crate::i18n::tr("Không thấy SMBus i801"));
        }
        Ok(Self { io })
    }

    fn xfer(&self, addr: u8, rw: u64, cmd: u8, proto: u64, data: Option<u64>, out_len: usize) -> Result<Vec<u64>> {
        let mut input = vec![addr as u64, rw, cmd as u64, proto];
        if let Some(d) = data {
            input.push(d);
        }
        let _g = SmbusMutex::acquire().ok_or_else(|| anyhow!("{}", crate::i18n::tr("SMBus đang bận (app khác giữ bus)")))?;
        self.io.execute("ioctl_smbus_xfer", &input, out_len)
    }

    pub fn read_byte_data(&self, addr: u8, cmd: u8) -> Result<u8> {
        let o = self.xfer(addr, READ, cmd, SMBUS_BYTE_DATA, Some(0), 1)?;
        Ok(o.first().copied().unwrap_or(0) as u8)
    }

    /// Doc word (SMBus: byte thap truoc)
    pub fn read_word_data(&self, addr: u8, cmd: u8) -> Result<u16> {
        let o = self.xfer(addr, READ, cmd, SMBUS_WORD_DATA, Some(0), 1)?;
        Ok(o.first().copied().unwrap_or(0) as u16)
    }

    pub fn write_byte_data(&self, addr: u8, cmd: u8, v: u8) -> Result<()> {
        self.xfer(addr, WRITE, cmd, SMBUS_BYTE_DATA, Some(v as u64), 0).map(|_| ())
    }

    pub fn write_word_data(&self, addr: u8, cmd: u8, v: u16) -> Result<()> {
        self.xfer(addr, WRITE, cmd, SMBUS_WORD_DATA, Some(v as u64), 0).map(|_| ())
    }
}
