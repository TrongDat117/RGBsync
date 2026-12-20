//! LED RAM chip ENE qua SMBus (ADATA XPG DDR4 AUDA0-E6K5-0101) - theo OpenRGB ENESMBusController.
//!  doc : write_word(0x00, reg byte-swap) -> read_byte_data(0x81)
//!  ghi : write_word(0x00, reg byte-swap) -> write_byte_data(0x01, v)   (KHONG dung block write)
//!  Mau tren day: R, B, G. KHONG BAO GIO ghi mode 0 (OFF): den bi khoa tat toi khi tat nguon.

use crate::pawnio::Smbus;
use anyhow::{Result, bail};

const REG_DEVICE_NAME: u16 = 0x1000;
const REG_MICRON_CHECK: u16 = 0x1030;
const REG_CONFIG_TABLE: u16 = 0x1C00;
const REG_DIRECT: u16 = 0x8020;
const REG_MODE: u16 = 0x8021;
const REG_SPEED: u16 = 0x8022;
const REG_DIRECTION: u16 = 0x8023;
const REG_APPLY: u16 = 0x80A0;
const REG_SLOT_INDEX: u16 = 0x80F8;
const REG_I2C_ADDRESS: u16 = 0x80F9;
const APPLY_VAL: u8 = 0x01;

pub const MODE_STATIC: u8 = 1;
pub const MODE_BREATHING: u8 = 2;
pub const MODE_FLASHING: u8 = 3;
pub const MODE_SPECTRUM: u8 = 4;

const RAM_ADDRESSES: [u8; 16] =
    [0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x4F, 0x66, 0x67, 0x39, 0x3A, 0x3B, 0x3C, 0x3D];

/// ten chip -> (thanh ghi direct, thanh ghi effect, o dem LED)
fn version(name: &str) -> Option<(u16, u16, u16)> {
    const V1: (u16, u16) = (0x8000, 0x8010);
    const V2: (u16, u16) = (0x8100, 0x8160);
    let (r, c) = match name {
        "LED-0116" | "DIMM_LED-0102" | "DIMM_LED-0103" | "AUMA0-E8K4-0101" => (V1, 2),
        "AUDA0-E6K5-0101" | "AUMA0-E6K5-0104" | "AUMA0-E6K5-0105" | "AUMA0-E6K5-0106" => (V2, 2),
        "AUMA0-E6K5-0008" | "AUMA0-E6K5-0107" | "AUMA0-E6K5-1107" | "AUMA0-E6K5-1110" | "AUMA0-E6K5-1111"
        | "AUMA0-E6K5-1113" | "AUMA0-E6K5-1114" => (V2, 3),
        _ => return None,
    };
    Some((r.0, r.1, c))
}

/// 0x8023..0x8027 luc den sang. Sau mode 0 vung nay thanh FF.
const LIT_8023: [u8; 5] = [0x00, 0x00, 0x05, 0x00, 0x00];

pub struct EneDevice {
    pub addr: u8,
    pub name: String,
    pub led_count: usize,
    effect_reg: u16,
    direct: Option<bool>,
    last: Option<Vec<[u8; 3]>>,
}

fn sel(bus: &Smbus, addr: u8, reg: u16) -> Result<()> {
    bus.write_word_data(addr, 0x00, reg.swap_bytes())
}
fn rd(bus: &Smbus, addr: u8, reg: u16) -> Result<u8> {
    sel(bus, addr, reg)?;
    bus.read_byte_data(addr, 0x81)
}
fn wr(bus: &Smbus, addr: u8, reg: u16, v: u8) -> Result<()> {
    sel(bus, addr, reg)?;
    bus.write_byte_data(addr, 0x01, v)
}

impl EneDevice {
    fn colors(&self, bus: &Smbus, reg: u16, colors: &[[u8; 3]]) -> Result<()> {
        let mut i = 0u16;
        for c in colors.iter().take(self.led_count) {
            for v in [c[0], c[2], c[1]] {
                wr(bus, self.addr, reg + i, v)?;
                i += 1;
            }
        }
        Ok(())
    }

    fn repair(&self, bus: &Smbus) -> Result<()> {
        if rd(bus, self.addr, 0x8025)? == 0xFF {
            for (i, v) in LIT_8023.iter().enumerate() {
                wr(bus, self.addr, 0x8023 + i as u16, *v)?;
            }
            wr(bus, self.addr, REG_APPLY, APPLY_VAL)?;
        }
        Ok(())
    }

    fn set_direct(&mut self, bus: &Smbus, on: bool) -> Result<()> {
        if self.direct != Some(on) {
            wr(bus, self.addr, REG_DIRECT, on as u8)?;
            wr(bus, self.addr, REG_APPLY, APPLY_VAL)?;
            self.direct = Some(on);
            self.last = None;
        }
        Ok(())
    }

    /// mode: 1..5 (khong bao gio 0). speed: 0 nhanh .. 4 cham.
    pub fn set_effect(&mut self, bus: &Smbus, mode: u8, color: [u8; 3], speed: u8) -> Result<()> {
        let (mode, color) = if mode == 0 { (MODE_STATIC, [0, 0, 0]) } else { (mode, color) };
        self.repair(bus)?;
        self.set_direct(bus, false)?;
        self.colors(bus, self.effect_reg, &vec![color; self.led_count])?;
        wr(bus, self.addr, REG_MODE, mode)?;
        wr(bus, self.addr, REG_SPEED, speed.min(4))?;
        wr(bus, self.addr, REG_DIRECTION, 0)?;
        wr(bus, self.addr, REG_APPLY, APPLY_VAL)?;
        self.last = None;
        Ok(())
    }
}

pub struct EneRam {
    pub bus: Smbus,
    pub devices: Vec<EneDevice>,
}

impl EneRam {
    pub fn detect() -> Result<Self> {
        let bus = Smbus::open()?;
        let mut s = Self { bus, devices: vec![] };
        s.remap();
        for a in RAM_ADDRESSES {
            if !s.test(a) {
                continue;
            }
            let read16 = |base: u16| -> Vec<u8> { (0..16).map(|i| rd(&s.bus, a, base + i).unwrap_or(0)).collect() };
            if read16(REG_MICRON_CHECK).starts_with(b"Micron") {
                continue;
            }
            let raw = read16(REG_DEVICE_NAME);
            let name = String::from_utf8_lossy(raw.split(|&c| c == 0).next().unwrap_or(&[])).to_string();
            let Some((_direct, e, cnt_off)) = version(&name) else { continue };
            let cnt = rd(&s.bus, a, REG_CONFIG_TABLE + cnt_off).unwrap_or(0) as usize;
            if cnt == 0 || cnt > 16 {
                continue;
            }
            s.devices.push(EneDevice {
                addr: a,
                name,
                led_count: cnt,
                effect_reg: e,
                direct: None,
                last: None,
            });
        }
        if s.devices.is_empty() {
            bail!("{}", crate::i18n::tr("Không thấy RAM ENE trên SMBus"));
        }
        Ok(s)
    }

    fn ack(&self, a: u8) -> bool {
        self.bus.read_byte_data(a, 0x00).is_ok()
    }

    fn test(&self, a: u8) -> bool {
        if !self.ack(a) {
            return false;
        }
        (0xA0u8..0xB0).all(|i| self.bus.read_byte_data(a, i).map(|v| v == i - 0xA0).unwrap_or(false))
    }

    /// Chuyen tung khe RAM dang o 0x77 sang dia chi rieng.
    fn remap(&self) {
        let mut idx: usize = 0;
        for slot in 0..8u8 {
            if !self.ack(0x77) {
                break;
            }
            while idx < RAM_ADDRESSES.len() && self.ack(RAM_ADDRESSES[idx]) {
                idx += 1;
            }
            if idx >= RAM_ADDRESSES.len() {
                break;
            }
            let _ = wr(&self.bus, 0x77, REG_SLOT_INDEX, slot);
            let _ = wr(&self.bus, 0x77, REG_I2C_ADDRESS, RAM_ADDRESSES[idx] << 1);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}
