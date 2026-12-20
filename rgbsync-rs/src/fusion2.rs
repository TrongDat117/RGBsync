//! LED main Gigabyte RGB Fusion 2 qua USB (ITE IT5711, VID 048D) - theo OpenRGB.
//! Goi HID feature report 64 byte, report id 0xCC, collection usage page 0xFF89 / usage 0xCC.

use anyhow::{Context as _, Result, anyhow};
use hidapi::{HidApi, HidDevice};

const VID: u16 = 0x048D;
const PIDS: [u16; 3] = [0x5711, 0x5702, 0x8297];
const REPORT_ID: u8 = 0xCC;
const PKT: usize = 64;

pub const EFFECT_STATIC: u8 = 1;
pub const EFFECT_PULSE: u8 = 2;
pub const EFFECT_BLINK: u8 = 3;
pub const EFFECT_CYCLE: u8 = 4;
pub const EFFECT_WAVE: u8 = 6;

/// (id, ten, header goi mau tung LED, chi so dled)
pub const ARGB_HEADERS: [(&str, &str, u8, usize); 4] = [
    ("d1", "D_LED1", 0x58, 0),
    ("d2", "D_LED2", 0x59, 1),
    ("d3", "D_LED3", 0x62, 2),
    ("d4", "D_LED4", 0x63, 3),
];
const STRIP_MASK_ALL: u8 = 0x01 | 0x02 | 0x08 | 0x10 | 0x20 | 0x40;

pub type Rgb = [u8; 3];

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct DeviceInfo {
    pub pid: String,
    pub product: String,
    pub fw: String,
    pub chip_id: String,
    pub headers: Vec<(String, String, bool)>,
}

pub struct Fusion2 {
    dev: Option<HidDevice>,
    pid: u16,
    dled: [Option<[usize; 3]>; 6],
    strip_mask: Option<u8>,
    led_counts: Option<[u8; 6]>,
    pub info: DeviceInfo,
}

fn byteorder(cal: u32) -> Option<[usize; 3]> {
    let (r, g, b) = (((cal >> 16) & 0xFF) as usize, ((cal >> 8) & 0xFF) as usize, (cal & 0xFF) as usize);
    let mut s = [r, g, b];
    s.sort();
    (s == [0, 1, 2]).then_some([r, g, b])
}

fn u32le(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

impl Fusion2 {
    pub fn new() -> Self {
        Self { dev: None, pid: 0, dled: [None; 6], strip_mask: None, led_counts: None, info: DeviceInfo::default() }
    }

    pub fn is_open(&self) -> bool {
        self.dev.is_some()
    }

    pub fn open(&mut self) -> Result<()> {
        let api = HidApi::new().context("hidapi")?;
        let found = api.device_list().find(|d| {
            d.vendor_id() == VID && PIDS.contains(&d.product_id()) && d.usage_page() == 0xFF89 && d.usage() == 0xCC
        });
        let d = found.ok_or_else(|| anyhow!("{}", crate::i18n::tr("Không tìm thấy bộ điều khiển RGB Fusion 2 (ITE 048D:5711).")))?;
        let pid = d.product_id();
        let dev = d.open_device(&api).context("mở HID")?;
        self.dev = Some(dev);
        self.pid = pid;
        self.strip_mask = None;
        self.led_counts = None;
        self.read_info()?;
        self.cmd(0x31, 0, 0)?; // tat nhay theo nhac
        Ok(())
    }

    pub fn close(&mut self) {
        self.dev = None;
    }

    fn send(&self, buf: &[u8]) -> Result<()> {
        let mut b = [0u8; PKT];
        b[..buf.len().min(PKT)].copy_from_slice(&buf[..buf.len().min(PKT)]);
        let dev = self.dev.as_ref().ok_or_else(|| anyhow!("{}", crate::i18n::tr("Chưa kết nối bộ điều khiển.")))?;
        dev.send_feature_report(&b).map_err(|e| anyhow!("{}", crate::i18n::tf("Gửi lệnh LED lỗi: {}", &[&e])))
    }

    fn cmd(&self, a: u8, b: u8, c: u8) -> Result<()> {
        self.send(&[REPORT_ID, a, b, c])
    }

    fn query(&self, c: u8) -> Result<[u8; PKT]> {
        self.cmd(c, 0, 0)?;
        let mut buf = [0u8; PKT];
        buf[0] = REPORT_ID;
        let dev = self.dev.as_ref().ok_or_else(|| anyhow!("{}", crate::i18n::tr("Chưa kết nối")))?;
        dev.get_feature_report(&mut buf).map_err(|e| anyhow!("{}", crate::i18n::tf("Đọc chip lỗi: {}", &[&e])))?;
        Ok(buf)
    }

    fn read_info(&mut self) -> Result<()> {
        // IT8297Report: <BBBBIBBBB28sIIIIII
        let r = self.query(0x60)?;
        let name_raw = &r[12..40];
        let name = String::from_utf8_lossy(name_raw.split(|&c| c == 0).next().unwrap_or(&[])).to_string();
        let fw = u32le(&r, 4);
        let cal0 = u32le(&r, 40);
        let cal1 = u32le(&r, 44);
        let rgb_cali = u32le(&r, 48);
        let chip_id = u32le(&r, 52);
        let mut cal = [cal0, cal1, 0, 0, 0, 0];
        if self.pid == 0x5711 {
            let c = self.query(0x61)?;
            for i in 0..4 {
                cal[2 + i] = u32le(&c, 4 + i * 4);
            }
        }
        for i in 0..6 {
            self.dled[i] = byteorder(cal[i]);
        }
        let _ = rgb_cali;
        self.info = DeviceInfo {
            pid: format!("{:04X}", self.pid),
            product: name,
            fw: format!("{fw:08X}"),
            chip_id: format!("{chip_id:08X}"),
            headers: ARGB_HEADERS
                .iter()
                .map(|(id, nm, _, i)| (id.to_string(), nm.to_string(), self.dled[*i].is_some()))
                .collect(),
        };
        Ok(())
    }

    /// Cac cong ARGB co that: (id, header, dled_idx)
    pub fn argb_headers(&self) -> Vec<(&'static str, u8, usize)> {
        ARGB_HEADERS.iter().filter(|h| self.dled[h.3].is_some()).map(|h| (h.0, h.2, h.3)).collect()
    }

    /// Hieu ung phan cung cho 1 khe (led 0..10). Gui rieng tung khe nhu OpenRGB.
    fn effect_slot(&self, led: u8, effect: u8, color: Rgb, speed: u8, brightness: u8) -> Result<()> {
        let mut b = [0u8; PKT];
        b[0] = REPORT_ID;
        let (header, zone0): (u8, u32) = if led < 8 { (0x20 + led, 1 << led) } else { (0x90 + (led - 8), 1 << led) };
        let speed = speed.min(9) as u32;
        let mut p = [0u16; 4];
        let mut param = [0u8; 4];
        match effect {
            EFFECT_PULSE => {
                p[0] = if speed <= 6 { 400 + speed * 100 } else { 1000 + (speed - 6) * 200 } as u16;
                p[1] = p[0];
                p[2] = 200;
            }
            EFFECT_BLINK => {
                p[0] = 100;
                p[1] = 100;
                p[2] = (speed * 200 + 700) as u16;
            }
            EFFECT_CYCLE => {
                p[0] = (speed * 100 + 300 + if speed > 8 { 1300 * (speed - 8) } else { 0 }) as u16;
                p[1] = p[0] - 200;
                param[0] = 7;
            }
            EFFECT_WAVE => {
                p[0] = (((speed + 1) * (speed + 1) + (speed + 1) + 10) * 5 / 2) as u16;
                param[0] = 7;
                param[1] = 1;
            }
            _ => {}
        }
        // <BIIBBBBIIHHHHBBBB tai offset 1
        b[1] = header;
        b[2..6].copy_from_slice(&zone0.to_le_bytes());
        // zone1 = 0 (6..10), reserved0 (10)
        b[11] = effect;
        b[12] = brightness;
        b[13] = 0;
        let c0 = ((color[0] as u32) << 16) | ((color[1] as u32) << 8) | color[2] as u32;
        b[14..18].copy_from_slice(&c0.to_le_bytes());
        for (i, v) in p.iter().enumerate() {
            b[22 + i * 2..24 + i * 2].copy_from_slice(&v.to_le_bytes());
        }
        b[30..34].copy_from_slice(&param);
        self.send(&b)
    }

    pub fn set_effect(&self, effect: u8, color: Rgb, speed: u8, brightness: u8) -> Result<()> {
        let n = if self.pid == 0x5711 { 11 } else { 8 };
        for led in 0..n {
            self.effect_slot(led, effect, color, speed, brightness)?;
        }
        Ok(())
    }

    pub fn apply(&self) -> Result<()> {
        self.cmd(0x28, 0xFF, if self.pid == 0x5711 { 0x07 } else { 0 })
    }

    pub fn save_to_flash(&self) -> Result<()> {
        self.cmd(0x5E, 0, 0)
    }

    /// true: day ARGB nhan mau tung LED (tat hieu ung co san)
    pub fn set_strip_direct(&mut self, enable: bool) -> Result<()> {
        let mask = if self.pid == 0x5711 { STRIP_MASK_ALL } else { 0x03 };
        let v = if enable { mask } else { 0 };
        if self.strip_mask != Some(v) {
            self.cmd(0x32, v, 0)?;
            self.strip_mask = Some(v);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Ok(())
    }

    pub fn set_led_counts(&mut self, counts: [u32; 6]) -> Result<()> {
        let e = counts.map(|c| match c {
            0..=32 => 0u8,
            33..=64 => 1,
            65..=256 => 2,
            257..=512 => 3,
            _ => 4,
        });
        if self.led_counts == Some(e) {
            return Ok(());
        }
        self.send(&[REPORT_ID, 0x34, (e[1] << 4) | e[0], (e[3] << 4) | e[2], (e[5] << 4) | e[4]])?;
        self.led_counts = Some(e);
        Ok(())
    }

    pub fn send_strip(&self, header: u8, dled_idx: usize, colors: &[Rgb]) -> Result<()> {
        let bo = self.dled[dled_idx].unwrap_or([1, 0, 2]);
        let mut sent: u16 = 0;
        for chunk in colors.chunks(19) {
            let mut b = [0u8; PKT];
            b[0] = REPORT_ID;
            b[1] = header;
            b[2..4].copy_from_slice(&sent.to_le_bytes());
            b[4] = (chunk.len() * 3) as u8;
            for (j, c) in chunk.iter().enumerate() {
                let o = 5 + j * 3;
                b[o + bo[0]] = c[0];
                b[o + bo[1]] = c[1];
                b[o + bo[2]] = c[2];
            }
            self.send(&b)?;
            sent += (chunk.len() * 3) as u16;
        }
        Ok(())
    }
}
