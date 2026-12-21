//! Toc do quat tren mainboard: chip ITE IT8689E (SuperIO cua Gigabyte), qua module PawnIO LpcIO.
//! CHI DOC: vao che do cau hinh o cong 0x2E de lay dia chi bo cam bien (LDN 4), roi doc
//! cac thanh ghi dem vong quay 16-bit. Khong ghi gi vao dieu khien quat.
//! Cach doc theo LibreHardwareMonitor (IT87XX.cs, LpcIO.cs).

use crate::pawnio::{PawnIo, SmbusMutex};
use anyhow::{Result, anyhow, bail};

static LPC_IO_BIN: &[u8] = include_bytes!("../pawnio/LpcIO.bin");

/// Ten cong quat tren main Gigabyte Intel dung IT8689E (thu tu thanh ghi 0..5)
pub const FAN_NAMES: [&str; 6] = ["CPU_FAN", "SYS_FAN1", "SYS_FAN2", "SYS_FAN3", "CPU_OPT", "SYS_FAN4"];

const TACH_LO: [u8; 6] = [0x0d, 0x0e, 0x0f, 0x80, 0x82, 0x4c];
const TACH_HI: [u8; 6] = [0x18, 0x19, 0x1a, 0x81, 0x83, 0x4d];

fn isa_lock() -> Option<SmbusMutex> {
    SmbusMutex::named(windows::core::w!("Global\\Access_ISABUS.HTP.Method"))
}

pub struct IteFans {
    io: PawnIo,
    base: u16,
    pub chip: u16,
    enabled: [bool; 6],
}

impl IteFans {
    pub fn open() -> Result<Self> {
        let io = PawnIo::load_module(LPC_IO_BIN)?;
        let _g = isa_lock().ok_or_else(|| anyhow!("ISA bus busy"))?;
        io.execute("ioctl_select_slot", &[0], 0)?;
        let outb = |p: u64, v: u64| io.execute("ioctl_pio_outb", &[p, v], 0).map(|_| ());
        let sio_inw = |r: u64| io.execute("ioctl_superio_inw", &[r], 1).map(|o| o.first().copied().unwrap_or(0) as u16);
        let sio_outb = |r: u64, v: u64| io.execute("ioctl_superio_outb", &[r, v], 0).map(|_| ());
        // vao che do cau hinh ITE
        for b in [0x87, 0x01, 0x55, 0x55] {
            outb(0x2E, b)?;
        }
        let chip = sio_inw(0x20)?;
        let res = (|| -> Result<u16> {
            if chip >> 8 != 0x86 {
                bail!("SuperIO 0x{chip:04X} (không phải ITE IT86xx)");
            }
            io.execute("ioctl_find_bars", &[], 0)?;
            sio_outb(0x07, 0x04)?;
            let a = sio_inw(0x60)?;
            std::thread::sleep(std::time::Duration::from_millis(1));
            let b = sio_inw(0x60)?;
            if a != b || a < 0x100 || a & 0xF007 != 0 {
                bail!("SuperIO base 0x{a:04X} không hợp lệ");
            }
            Ok(a)
        })();
        // thoat che do cau hinh
        let _ = sio_outb(0x02, 0x02);
        let base = res?;
        let mut s = Self { io, base, chip, enabled: [true; 6] };
        // ma nha san xuat ITE = 0x90
        if s.read(0x58) != Some(0x90) {
            bail!("SuperIO vendor id sai");
        }
        // quat 4..6 chi dem khi bat che do 16-bit
        let modes = s.read(0x0C).unwrap_or(0xFF);
        s.enabled[3] = modes & (1 << 4) != 0;
        s.enabled[4] = modes & (1 << 5) != 0;
        s.enabled[5] = modes & (1 << 2) != 0;
        Ok(s)
    }

    /// Doc 1 thanh ghi bo cam bien (index = base+5, data = base+6), kiem lai index
    fn read(&self, reg: u8) -> Option<u8> {
        let p = self.base as u64;
        self.io.execute("ioctl_pio_outb", &[p + 5, reg as u64], 0).ok()?;
        let v = self.io.execute("ioctl_pio_inb", &[p + 6], 1).ok()?.first().copied()? as u8;
        let chk = self.io.execute("ioctl_pio_inb", &[p + 5], 1).ok()?.first().copied()? as u8;
        (chk == reg).then_some(v)
    }

    /// Vong/phut tung cong; None = cong tat / khong doc duoc, Some(0) = quat dung
    pub fn rpm(&self) -> [Option<f32>; 6] {
        let mut out = [None; 6];
        let Some(_g) = isa_lock() else { return out };
        for i in 0..6 {
            if !self.enabled[i] {
                continue;
            }
            let (Some(lo), Some(hi)) = (self.read(TACH_LO[i]), self.read(TACH_HI[i])) else { continue };
            let v = lo as u32 | (hi as u32) << 8;
            out[i] = match v {
                0..=0x3f => None,
                0xffff => Some(0.0),
                _ => Some(1.35e6 / (v as f32 * 2.0)),
            };
        }
        out
    }
}
