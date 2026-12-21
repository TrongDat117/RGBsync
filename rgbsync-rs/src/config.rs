//! Cau hinh - cung dinh dang voi ban Python (%APPDATA%\RGBsync\config.json).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Effect {
    #[serde(rename = "type")]
    pub kind: String,
    pub color: String,
    pub speed: i32,
}
impl Default for Effect {
    fn default() -> Self {
        Self { kind: "static".into(), color: "#00A2FF".into(), speed: 5 }
    }
}

/// 1 vung LED chinh rieng duoc (cong tren main, vung tren card).
/// sync = theo che do chung; khong sync = dung anim/mau/toc do rieng.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Zone {
    pub sync: bool,
    pub on: bool,
    /// solid | breathe | flash | spectrum | rainbow
    pub anim: String,
    /// rong = lay mau chung
    pub color: String,
    /// 1..10
    pub speed: i32,
}
impl Default for Zone {
    fn default() -> Self {
        Self { sync: true, on: true, anim: "solid".into(), color: String::new(), speed: 5 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Header {
    pub name: String,
    pub count: u32,
    #[serde(flatten)]
    pub z: Zone,
}
impl Default for Header {
    fn default() -> Self {
        Self { name: String::new(), count: 30, z: Zone::default() }
    }
}

/// So vung card hien tren giao dien (quat trai, giua, phai, LED canh, backplate)
pub const GPU_UI_ZONES: usize = 5;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Direct {
    pub anim: String,
    pub color: String,
    pub color2: String,
    pub speed: i32,
    pub rgb12v: String,
    pub headers: BTreeMap<String, Header>,
}
impl Default for Direct {
    fn default() -> Self {
        let headers = (1..=4).map(|i| (format!("d{i}"), Header { name: format!("D_LED{i}"), ..Default::default() })).collect();
        Self { anim: "rainbow".into(), color: "#00A2FF".into(), color2: "#FF2E63".into(), speed: 5, rgb12v: "#00A2FF".into(), headers }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OnOff {
    pub on: bool,
}
impl Default for OnOff {
    fn default() -> Self {
        Self { on: true }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Temp {
    pub source: String,
    pub low: f32,
    pub high: f32,
    pub cold: String,
    pub hot: String,
}
impl Default for Temp {
    fn default() -> Self {
        Self { source: "gpu".into(), low: 40.0, high: 80.0, cold: "#00A2FF".into(), hot: "#FF2000".into() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub mode: String,
    pub brightness: i32,
    pub effect: Effect,
    pub direct: Direct,
    pub ram: OnOff,
    pub gpu: OnOff,
    pub temp: Temp,
    pub close_to_tray: bool,
    /// tam ngung ghi den khi Gigabyte Control Center dang mo
    pub yield_gcc: bool,
    pub ui_theme: String,
    /// "vi" | "en"; rong = theo ngon ngu Windows
    pub lang: String,
    /// cong 12V RGB tren main
    pub rgb12v: Zone,
    /// vung LED card (thu tu giao dien)
    pub gpu_zones: Vec<Zone>,
    /// man hinh LCD tren block tan nuoc
    pub lcd: LcdCfg,
}

/// 1 thanh phan tren man hinh tan (toa do theo pixel man hinh 320x240)
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Widget {
    /// "media" | "panel" | "gauge" | "value" | "bar" | "clock" | "date" | "text"
    pub kind: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// nguon so lieu: cpu_t gpu_t ram_t disk_t cpu_l gpu_l ram_l cpu_clk gpu_w gpu_fan
    pub src: String,
    /// mau chinh; rong = tu doi theo nhiet / mau nhan
    pub color: String,
    /// chu tu nhap (kind = text) hoac nhan thay the
    pub text: String,
    /// kieu ve; rong = kieu mac dinh cua loai do
    pub style: String,
    /// do thi: so giay lich su
    pub span: i32,
    /// nguon phu (vong doi: vong trong)
    pub src2: String,
    /// co chu so (%; 100 = mac dinh cua kieu)
    pub nsz: i32,
    /// co chu nhan (%)
    pub lsz: i32,
    /// mau chu so / mau nhan; rong = theo bo mau
    pub ncolor: String,
    pub lcolor: String,
    pub nolabel: bool,
    pub nounit: bool,
    /// goc xoay (do, theo chieu kim dong ho, quanh tam o)
    pub rot: i32,
    /// phong chu (khoa trong lcd_draw::FONTS); rong = Chakra Petch
    pub font: String,
    /// do dam chu: "" = mac dinh (so dam, nhan vua), "bold" = dam het, "regular" = thuong het, "light" = manh het
    pub weight: String,
    /// chu nghieng
    pub italic: bool,
}
impl Default for Widget {
    fn default() -> Self {
        Self {
            kind: "value".into(),
            x: 20,
            y: 20,
            w: 120,
            h: 70,
            src: "cpu_t".into(),
            color: String::new(),
            text: String::new(),
            style: String::new(),
            span: 120,
            src2: String::new(),
            nsz: 100,
            lsz: 100,
            ncolor: String::new(),
            lcolor: String::new(),
            nolabel: false,
            nounit: false,
            rot: 0,
            font: String::new(),
            weight: String::new(),
            italic: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LcdCfg {
    pub on: bool,
    /// xoay 180 do khi lap block nguoc
    pub flip: bool,
    /// do sang 10..100
    pub brightness: i32,
    /// anh / GIF nen (duong dan tren may)
    pub media: String,
    /// thu tu ve: dau danh sach ve truoc (nam duoi)
    pub widgets: Vec<Widget>,
    /// bo mau: aorus ice crimson toxic violet mono
    pub palette: String,
    /// header ghi (240, 320) thay vi (320, 240) - chot khi thu tren may
    pub swap_wh: bool,
    /// bo cuc da luu
    pub saved: Vec<SavedLayout>,
    /// tu xoay vong: "my" = bo cuc dang sua, "p:<mau>", "s:<ten da luu>"
    pub rotate: Vec<String>,
    /// giay moi trang; 0 = khong xoay
    pub rotate_secs: i32,
    /// canh bao nong: vien do nhap nhay + bang so
    pub alert: bool,
    pub alert_cpu: i32,
    pub alert_gpu: i32,
    /// tat man khi may khoa
    pub lock_off: bool,
    /// tat man sau n phut khong dung chuot / phim; 0 = khong
    pub idle_off: i32,
    /// tat man ban dem tu gio .. toi gio
    pub night: bool,
    pub night_from: i32,
    pub night_to: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct SavedLayout {
    pub name: String,
    pub palette: String,
    pub widgets: Vec<Widget>,
}
impl Default for LcdCfg {
    fn default() -> Self {
        Self {
            on: true,
            flip: false,
            brightness: 100,
            media: String::new(),
            widgets: crate::lcd_draw::preset("dual"),
            swap_wh: false,
            palette: "aorus".into(),
            saved: Vec::new(),
            rotate: Vec::new(),
            rotate_secs: 0,
            alert: true,
            alert_cpu: 90,
            alert_gpu: 85,
            lock_off: true,
            idle_off: 0,
            night: false,
            night_from: 23,
            night_to: 7,
        }
    }
}
impl Default for Config {
    fn default() -> Self {
        Self {
            mode: "effect".into(),
            brightness: 100,
            effect: Effect::default(),
            direct: Direct::default(),
            ram: OnOff::default(),
            gpu: OnOff::default(),
            temp: Temp::default(),
            close_to_tray: true,
            yield_gcc: true,
            ui_theme: "dark".into(),
            lang: String::new(),
            rgb12v: Zone::default(),
            gpu_zones: vec![Zone::default(); GPU_UI_ZONES],
            lcd: LcdCfg::default(),
        }
    }
}

impl Config {
    /// Vung theo khoa: "d1".."d4" (cong ARGB), "12v", "gpu0".."gpu4"
    pub fn zone(&self, key: &str) -> Option<&Zone> {
        match key {
            "12v" => Some(&self.rgb12v),
            k if k.starts_with("gpu") => k[3..].parse::<usize>().ok().and_then(|i| self.gpu_zones.get(i)),
            k => self.direct.headers.get(k).map(|h| &h.z),
        }
    }
    pub fn zone_mut(&mut self, key: &str) -> Option<&mut Zone> {
        match key {
            "12v" => Some(&mut self.rgb12v),
            k if k.starts_with("gpu") => k[3..].parse::<usize>().ok().and_then(|i| self.gpu_zones.get_mut(i)),
            k => self.direct.headers.get_mut(k).map(|h| &mut h.z),
        }
    }
    /// Co cong nao tren main chinh rieng khong (khi do chip khong tu chay duoc, app phai ve)
    pub fn board_custom(&self) -> bool {
        self.direct.headers.values().any(|h| !h.z.sync) || !self.rgb12v.sync
    }
}

pub fn dir() -> PathBuf {
    let d = dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("RGBsync");
    let _ = std::fs::create_dir_all(&d);
    d
}

impl Config {
    pub fn load() -> Self {
        std::fs::read_to_string(dir().join("config.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Config>(&s).ok())
            .map(|mut c| {
                c.gpu_zones.resize(GPU_UI_ZONES, Zone::default());
                c
            })
            .unwrap_or_default()
            .with_lang()
    }

    /// Lan dau (chua chon): lay theo ngon ngu Windows
    fn with_lang(mut self) -> Self {
        if self.lang != "vi" && self.lang != "en" {
            self.lang = crate::i18n::system_lang().into();
        }
        crate::i18n::set_lang(&self.lang);
        self
    }

    pub fn save(&self) {
        let p = dir().join("config.json");
        let tmp = p.with_extension("json.tmp");
        if let Ok(s) = serde_json::to_string_pretty(self)
            && std::fs::write(&tmp, s).is_ok()
        {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

pub fn log(msg: &str) {
    use std::io::Write;
    let p = dir().join("rgbsync-rs.log");
    // giu log nho: qua 1 MB thi doi sang .old
    if std::fs::metadata(&p).map(|m| m.len() > 1 << 20).unwrap_or(false) {
        let _ = std::fs::rename(&p, p.with_extension("log.old"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{t} {msg}");
    }
}

// ------------------------------------------------------------------ mau --
pub type Rgb = [u8; 3];

pub fn hex2rgb(h: &str) -> Rgb {
    let h = h.trim().trim_start_matches('#');
    if h.len() < 6 || !h.is_ascii() {
        return [255, 255, 255];
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(255);
    [p(0), p(2), p(4)]
}

pub fn rgb2hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

pub fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

pub fn scale(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (v as f32 * k).clamp(0.0, 255.0) as u8)
}

pub fn hsv(h: f32, s: f32, v: f32) -> Rgb {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor() as i32;
    let f = h - i as f32;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]
}
