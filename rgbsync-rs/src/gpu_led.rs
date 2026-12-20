//! LED card Gigabyte RTX 50 (Blackwell) qua I2C noi bo GPU (NVAPI), dia chi 0x75, CHI GHI.
//! Goi 64 byte: 12 01 mode speed(1-6) bright(1-10) R G B 0 zone ... ; 13 01 = luu (khong dung).

use anyhow::{Result, anyhow, bail};
use libloading::Library;
use std::ffi::c_void;

const ADDR: u8 = 0x75;
const PORT: u8 = 1;

pub const MODE_STATIC: u8 = 0x01;
pub const MODE_BREATHING: u8 = 0x02;
pub const MODE_FLASHING: u8 = 0x03;
pub const MODE_CYCLE: u8 = 0x05;
pub const MODE_WAVE: u8 = 0x06;

/// Vung giao dien -> vung phan cung (theo GLACIS, kiem tra tren 5090 MASTER ICE):
/// quat trai = 1, quat giua = 2, quat phai = 0, LED canh = 3, backplate = 5 (4 khong co)
pub const UI_TO_HW: [u8; 5] = [1, 2, 0, 3, 5];

#[repr(C)]
struct NvI2cInfoV3 {
    version: u32,
    display_mask: u32,
    is_ddc_port: u8,
    i2c_dev_address: u8,
    pb_i2c_reg_address: *mut u8,
    reg_addr_size: u32,
    pb_data: *mut u8,
    cb_size: u32,
    i2c_speed: u32,
    i2c_speed_khz: u32,
    port_id: u8,
    is_port_id_set: u32,
}

type QueryIface = unsafe extern "C" fn(u32) -> *mut c_void;
type FnInit = unsafe extern "C" fn() -> i32;
type FnEnum = unsafe extern "C" fn(*mut *mut c_void, *mut i32) -> i32;
type FnName = unsafe extern "C" fn(*mut c_void, *mut u8) -> i32;
type FnWrite = unsafe extern "C" fn(*mut c_void, *mut NvI2cInfoV3, *mut u32) -> i32;

pub struct GpuLed {
    _lib: Library,
    write: FnWrite,
    gpu: *mut c_void,
    pub name: String,
}

unsafe impl Send for GpuLed {}

impl GpuLed {
    pub fn open() -> Result<Self> {
        unsafe {
            // duong dan tuyet doi trong System32 (app chay quyen Admin)
            let sys32 = std::env::var_os("SystemRoot")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| r"C:\Windows".into())
                .join(r"System32\nvapi64.dll");
            let lib = Library::new(&sys32).map_err(|e| anyhow!("{}", crate::i18n::tf("Không load được nvapi64.dll: {}", &[&e])))?;
            let qi: QueryIface = *lib.get::<QueryIface>(b"nvapi_QueryInterface\0")?;
            let get = |id: u32| -> Result<*mut c_void> {
                let p = qi(id);
                if p.is_null() {
                    bail!("nvapi_QueryInterface(0x{id:08X}) lỗi")
                }
                Ok(p)
            };
            let init: FnInit = std::mem::transmute(get(0x0150E828)?);
            let enm: FnEnum = std::mem::transmute(get(0xE5AC921F)?);
            let nm: FnName = std::mem::transmute(get(0xCEEE8E9F)?);
            let write: FnWrite = std::mem::transmute(get(0x283AC65A)?);
            if init() != 0 {
                bail!("{}", crate::i18n::tr("NvAPI_Initialize lỗi"));
            }
            let mut arr = [std::ptr::null_mut::<c_void>(); 64];
            let mut cnt = 0i32;
            if enm(arr.as_mut_ptr(), &mut cnt) != 0 || cnt < 1 {
                bail!("{}", crate::i18n::tr("Không thấy GPU NVIDIA"));
            }
            let gpu = arr[0];
            let mut buf = [0u8; 64];
            let name = if nm(gpu, buf.as_mut_ptr()) == 0 {
                String::from_utf8_lossy(buf.split(|&c| c == 0).next().unwrap_or(&[])).to_string()
            } else {
                "?".into()
            };
            Ok(Self { _lib: lib, write, gpu, name })
        }
    }

    fn send(&self, pkt: &mut [u8; 64]) -> Result<()> {
        let mut last = -1;
        for _ in 0..3 {
            let mut info = NvI2cInfoV3 {
                version: (3 << 16) | std::mem::size_of::<NvI2cInfoV3>() as u32,
                display_mask: 0,
                is_ddc_port: 0,
                i2c_dev_address: ADDR << 1,
                pb_i2c_reg_address: std::ptr::null_mut(),
                reg_addr_size: 0,
                pb_data: pkt.as_mut_ptr(),
                cb_size: 64,
                i2c_speed: 0xFFFF,
                i2c_speed_khz: 6, // 400 kHz
                port_id: PORT,
                is_port_id_set: 1,
            };
            let mut unk = 0u32;
            last = unsafe { (self.write)(self.gpu, &mut info, &mut unk) };
            if last == 0 {
                std::thread::sleep(std::time::Duration::from_millis(20));
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        bail!("{}", crate::i18n::tf("Ghi LED card (0x75) lỗi, status {}", &[&last]))
    }

    pub fn set_zone(&self, zone: u8, mode: u8, color: [u8; 3], speed: u8, brightness: u8) -> Result<()> {
        let mut p = [0u8; 64];
        p[0] = 0x12;
        p[1] = 0x01;
        p[2] = mode;
        p[3] = speed.clamp(1, 6);
        p[4] = if mode == MODE_BREATHING { 10 } else { brightness.clamp(1, 10) };
        p[5..8].copy_from_slice(&color);
        p[9] = zone;
        self.send(&mut p)
    }
}
