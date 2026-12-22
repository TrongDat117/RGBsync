//! Ve khung hinh 320x240 cho man hinh tan: nen, khung vat goc, dong ho do, thanh, do thi, dong ho,
//! nen chay (ma tran, sao bay, lua, plasma), anh/GIF.
//! Bo cuc = danh sach Widget (config), ve theo thu tu (dau danh sach nam duoi). Tat ca tu ve, khong dung
//! tai nguyen cua hang khac.

use crate::config::{Widget, hex2rgb};
use crate::lcd::{H, W};
use crate::sensors::Sample;
use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont, VariableFont};
use std::cell::Cell;
use std::f32::consts::PI;
use std::sync::OnceLock;

const FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/ChakraPetch-Bold.ttf");
const FONT_SEMI: &[u8] = include_bytes!("../assets/fonts/ChakraPetch-SemiBold.ttf");
const FONT_REG: &[u8] = include_bytes!("../assets/fonts/ChakraPetch-Regular.ttf");
const FONT_LIGHT: &[u8] = include_bytes!("../assets/fonts/ChakraPetch-Light.ttf");

/// Phong chon duoc: (khoa, ten, tep dam, tep vua) trong C:\Windows\Fonts. Tep "@wght" = phong bien thien,
/// lay do dam 700 / 600 tu cung 1 tep. Khong co tren may thi quay ve Chakra Petch.
pub const FONTS: [(&str, &str, &str, &str); 13] = [
    ("", "Chakra Petch", "", ""),
    ("bahn", "Bahnschrift", "bahnschrift.ttf@wght", "bahnschrift.ttf@wght"),
    ("segoe", "Segoe UI", "segoeuib.ttf", "seguisb.ttf"),
    ("segoebl", "Segoe UI Black", "seguibl.ttf", "segoeuib.ttf"),
    ("arialblk", "Arial Black", "ariblk.ttf", "arialbd.ttf"),
    ("impact", "Impact", "impact.ttf", "impact.ttf"),
    ("verdana", "Verdana", "verdanab.ttf", "verdana.ttf"),
    ("tahoma", "Tahoma", "tahomabd.ttf", "tahoma.ttf"),
    ("trebuc", "Trebuchet", "trebucbd.ttf", "trebuc.ttf"),
    ("georgia", "Georgia", "georgiab.ttf", "georgia.ttf"),
    ("consolas", "Consolas", "consolab.ttf", "consola.ttf"),
    ("cascadia", "Cascadia Code", "CascadiaCode.ttf@wght", "CascadiaCode.ttf@wght"),
    ("comic", "Comic Sans", "comicbd.ttf", "comic.ttf"),
];

type FontPair = (FontRef<'static>, FontRef<'static>);

thread_local! {
    /// phong cua thanh phan dang ve (None = Chakra Petch)
    static CUR_FONT: Cell<Option<&'static FontPair>> = const { Cell::new(None) };
    /// phong 7 doan (chi ve dep so): chu cai lay tu phong nay (DSEG14), None = Chakra Petch
    static CUR_LETTERS: Cell<Option<Option<&'static FontPair>>> = const { Cell::new(None) };
    /// kieu chu cua thanh phan dang ve: (0 mac dinh / 1 dam het / 2 thuong het, nghieng)
    static CUR_STYLE: Cell<(u8, bool)> = const { Cell::new((0, false)) };
    /// do dac cua chu dang ve (quang sang)
    static TEXT_A: Cell<f32> = const { Cell::new(1.0) };
    /// vung cat [x0, y0, x1, y1) khi ve (chu chay)
    static CLIP: Cell<Option<[i32; 4]>> = const { Cell::new(None) };
    /// Some = chi do vung chu [x0, y0, x1, y1], khong ve
    static INK: Cell<Option<[f32; 4]>> = const { Cell::new(None) };
    /// doi chu vao trong khung (dx, dy)
    static TEXT_OFF: Cell<(f32, f32)> = const { Cell::new((0.0, 0.0)) };
}

fn win_fonts_dir() -> std::path::PathBuf {
    std::env::var("WINDIR").map(|w| std::path::PathBuf::from(w).join("Fonts")).unwrap_or_else(|_| "C:\\Windows\\Fonts".into())
}

/// Nap 1 tep phong; "@wght" o cuoi = phong bien thien, dat do dam `wght` (phong thuong thi bo qua)
fn load_font(spec: &str, wght: f32) -> Option<FontRef<'static>> {
    let (file, var) = match spec.strip_suffix("@wght") {
        Some(f) => (f, true),
        None => (spec, false),
    };
    let path = std::path::Path::new(file);
    let path = if path.is_absolute() { path.to_path_buf() } else { win_fonts_dir().join(file) };
    let data: &'static [u8] = Box::leak(std::fs::read(path).ok()?.into_boxed_slice());
    let mut f = FontRef::try_from_slice(data).ok()?;
    if var {
        f.set_variation(b"wght", wght);
    }
    Some(f)
}

/// Cap phong (dam, vua) theo khoa: khoa trong FONTS hoac "sys:<ho phong da cai>". Nap 1 lan, giu mai.
fn font_pair(key: &str) -> Option<&'static FontPair> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static CACHE: OnceLock<Mutex<HashMap<String, Option<&'static FontPair>>>> = OnceLock::new();
    if key.is_empty() {
        return None;
    }
    let mut m = CACHE.get_or_init(Default::default).lock().ok()?;
    if let Some(v) = m.get(key) {
        return *v;
    }
    let pair = if let Some(fam) = key.strip_prefix("sys:") {
        installed_fonts().iter().find(|f| f.0 == fam).and_then(|(_, b, r)| {
            // chi 1 tep cho ca ho: thu xem co phai phong bien thien
            let (b, r) = if b == r { (format!("{b}@wght"), format!("{r}@wght")) } else { (b.clone(), r.clone()) };
            Some((load_font(&b, 700.0)?, load_font(&r, 600.0)?))
        })
    } else {
        FONTS.iter().find(|f| f.0 == key).and_then(|(_, _, b, s)| Some((load_font(b, 700.0)?, load_font(s, 600.0)?)))
    };
    let v = pair.map(|p| &*Box::leak(Box::new(p)));
    m.insert(key.to_string(), v);
    v
}

/// Phong dang dung khi ve chu
fn face(b: bool) -> &'static FontRef<'static> {
    match CUR_FONT.with(|c| c.get()) {
        Some((fb, fs)) => {
            if b {
                fb
            } else {
                fs
            }
        }
        None => default_face(b),
    }
}

/// Chakra Petch theo kieu chu dang chon: Thuong / Manh dung ban Regular / Light
fn default_face(b: bool) -> &'static FontRef<'static> {
    match CUR_STYLE.with(|c| c.get().0) {
        2 => regular(),
        3 => light(),
        _ if b => bold(),
        _ => semi(),
    }
}

/// Phong da cai tren may (Windows + rieng tai khoan), doc tu registry: (ho, tep dam, tep vua).
/// Bo phong nghieng, bo .ttc va phong bieu tuong. Nap 1 lan (phong moi cai: khoi dong lai app).
pub fn installed_fonts() -> &'static Vec<(String, String, String)> {
    static F: OnceLock<Vec<(String, String, String)>> = OnceLock::new();
    F.get_or_init(|| {
        use std::collections::BTreeMap;
        // ho -> [(do dam, duong dan)]
        let mut fam: BTreeMap<String, Vec<(i32, String)>> = BTreeMap::new();
        for (name, file) in crate::sys::registry_fonts() {
            let lower = file.to_lowercase();
            if !(lower.ends_with(".ttf") || lower.ends_with(".otf")) || name.contains('&') {
                continue;
            }
            let base = name.trim_end_matches(" (TrueType)").trim_end_matches(" (OpenType)");
            let mut words: Vec<&str> = base.split_whitespace().collect();
            let mut weight = 400;
            let mut italic = false;
            while let Some(last) = words.last() {
                match last.to_lowercase().as_str() {
                    "italic" | "oblique" => italic = true,
                    "bold" => weight = weight.max(700),
                    "black" | "heavy" | "extrabold" | "ultrabold" => weight = 900,
                    "semibold" | "demibold" | "demi" => weight = 600,
                    "medium" => weight = 500,
                    "light" | "semilight" => weight = 300,
                    "thin" | "extralight" | "ultralight" => weight = 200,
                    "regular" | "normal" | "book" => {}
                    _ => break,
                }
                words.pop();
            }
            if italic || words.is_empty() {
                continue;
            }
            let family = words.join(" ");
            const SKIP: [&str; 12] = [
                "Bookshelf Symbol",
                "MT Extra",
                "MS Reference Specialty",
                "Webdings",
                "Wingdings",
                "Marlett",
                "Symbol",
                "Segoe MDL2 Assets",
                "Segoe Fluent Icons",
                "HoloLens MDL2 Assets",
                "Segoe UI Emoji",
                "Segoe UI Symbol",
            ];
            if SKIP.iter().any(|s| family.starts_with(s)) {
                continue;
            }
            let path = if file.contains('\\') { file.clone() } else { win_fonts_dir().join(&file).to_string_lossy().into_owned() };
            fam.entry(family).or_default().push((weight, path));
        }
        fam.into_iter()
            .filter_map(|(f, v)| {
                let pick = |target: i32| v.iter().min_by_key(|(w, _)| (w - target).abs()).map(|x| x.1.clone());
                Some((f, pick(700)?, pick(450)?))
            })
            .collect()
    })
}

/// Chinh co chu de chu so cua moi phong cao bang Chakra Petch (bo cuc tinh san theo phong nay)
/// va dat chu so len dung duong chan chu. Tra ve (he so co chu, do dich dong chu / co chu).
fn norm(f: &FontRef<'static>) -> (f32, f32) {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static C: OnceLock<Mutex<HashMap<usize, (f32, f32)>>> = OnceLock::new();
    let key = f as *const FontRef<'static> as usize;
    let mut m = C.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    *m.entry(key).or_insert_with(|| {
        let (bh, bb) = digit_box(semi());
        let (h, b) = digit_box(f);
        let k = (bh / h).clamp(0.4, 2.5);
        // chu so phong nay nam lech duong chan chu bao nhieu so voi Chakra (theo co chu da chinh)
        (k, b * k - bb)
    })
}

/// (chieu cao chu so, day chu so so voi duong chan chu) / chieu cao dong; truc y huong len
fn digit_box(f: &FontRef<'static>) -> (f32, f32) {
    let hh = f.height_unscaled().max(1.0);
    ['0', 'H']
        .iter()
        .filter_map(|c| {
            let id = f.glyph_id(*c);
            (id.0 != 0).then(|| f.outline(id)).flatten()
        })
        .map(|o| (((o.bounds.max.y - o.bounds.min.y).abs() / hh).max(0.2), o.bounds.min.y / hh))
        .next()
        .unwrap_or((0.54, 0.0))
}

/// Phong nay dung duoc khong (co tren may, doc duoc)
pub fn font_ok(key: &str) -> bool {
    key.is_empty() || font_pair(key).is_some()
}

/// Chon phong cho 1 ky tu: phong dang dung, thieu chu (vd dau tieng Viet) thi muon Chakra Petch.
/// Tra ve (phong, glyph, co phai phong muon khong)
fn glyph_for(ch: char, b: bool) -> (&'static FontRef<'static>, GlyphId, bool) {
    let b = match CUR_STYLE.with(|c| c.get().0) {
        1 => true,
        2 | 3 => false,
        _ => b,
    };
    if ch.is_alphabetic()
        && let Some(l) = CUR_LETTERS.with(|c| c.get())
    {
        let f = match l {
            Some((fb, fs)) => {
                if b {
                    fb
                } else {
                    fs
                }
            }
            None => default_face(b),
        };
        let up = ch.to_uppercase().next().unwrap_or(ch);
        let id = f.glyph_id(up);
        if id.0 != 0 {
            return (f, id, true);
        }
        let fb = default_face(b);
        return (fb, fb.glyph_id(ch), true);
    }
    let f = face(b);
    let id = f.glyph_id(ch);
    if id.0 != 0 || ch.is_whitespace() {
        return (f, id, false);
    }
    let fb = default_face(b);
    (fb, fb.glyph_id(ch), true)
}

fn regular() -> &'static FontRef<'static> {
    static F: OnceLock<FontRef<'static>> = OnceLock::new();
    F.get_or_init(|| FontRef::try_from_slice(FONT_REG).expect("font"))
}
fn light() -> &'static FontRef<'static> {
    static F: OnceLock<FontRef<'static>> = OnceLock::new();
    F.get_or_init(|| FontRef::try_from_slice(FONT_LIGHT).expect("font"))
}
fn bold() -> &'static FontRef<'static> {
    static F: OnceLock<FontRef<'static>> = OnceLock::new();
    F.get_or_init(|| FontRef::try_from_slice(FONT_BOLD).expect("font"))
}
fn semi() -> &'static FontRef<'static> {
    static F: OnceLock<FontRef<'static>> = OnceLock::new();
    F.get_or_init(|| FontRef::try_from_slice(FONT_SEMI).expect("font"))
}

pub type C3 = [u8; 3];

const fn hx(v: u32) -> C3 {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

// ------------------------------------------------------------ bo mau --
#[derive(Clone, Copy)]
pub struct Palette {
    /// nhan, vach goc, chi tiet nhan manh
    pub accent: C3,
    /// so lieu o muc binh thuong
    pub cool: C3,
    pub warm: C3,
    pub hot: C3,
    pub text: C3,
    pub muted: C3,
    pub track: C3,
    pub bg: C3,
    pub panel: C3,
    pub seam: C3,
}

/// (khoa, ten hien thi)
pub const PALETTES: [(&str, &str); 6] =
    [("aorus", "AORUS cam"), ("ice", "Băng"), ("crimson", "Đỏ thẫm"), ("toxic", "Xanh độc"), ("violet", "Tím"), ("mono", "Đen trắng")];

pub fn palette(name: &str) -> Palette {
    let p = |a, c, w, h, t, m, tr, bg, pn, s| Palette {
        accent: hx(a),
        cool: hx(c),
        warm: hx(w),
        hot: hx(h),
        text: hx(t),
        muted: hx(m),
        track: hx(tr),
        bg: hx(bg),
        panel: hx(pn),
        seam: hx(s),
    };
    match name {
        "ice" => p(0x35C4E6, 0x9BE7FF, 0xF2B33D, 0xFF4D6D, 0xF2FBFF, 0x7F98A6, 0x1B2A33, 0x03070A, 0x0B141A, 0x2A4150),
        "crimson" => p(0xFF2E3B, 0xE8E8E8, 0xFFB020, 0xFF2E3B, 0xF5F0F0, 0x9C8A8A, 0x2E2224, 0x080405, 0x170C0E, 0x4A2A2E),
        "toxic" => p(0x7CFF3B, 0x3DDC84, 0xF2E23D, 0xFF3B30, 0xE9FFE0, 0x86A07A, 0x1E2A1C, 0x040704, 0x0B130A, 0x2E4A2A),
        "violet" => p(0x9B5CFF, 0x5CC8FF, 0xFFB347, 0xFF3B6B, 0xF0ECFF, 0x948CB0, 0x251F35, 0x07050C, 0x120E1C, 0x3A3050),
        "mono" => p(0xECEEF2, 0xB8BEC8, 0xF2B33D, 0xFF3B30, 0xFFFFFF, 0x7A7F88, 0x24262A, 0x000000, 0x0E0F11, 0x3A3D42),
        _ => p(0xFF7A1A, 0x35C4E6, 0xF2B33D, 0xFF3B30, 0xECEEF2, 0x8A909C, 0x262A32, 0x050608, 0x101217, 0x3A3F4A),
    }
}

// ------------------------------------------------------------ so lieu --
#[derive(Clone, Debug, Default)]
pub struct Data {
    pub cpu_t: Option<f32>,
    pub gpu_t: Option<f32>,
    pub ram_t: Option<f32>,
    pub disk_t: Option<f32>,
    pub cpu_l: Option<f32>,
    pub gpu_l: Option<f32>,
    pub ram_l: Option<f32>,
    pub cpu_clk: Option<f32>,
    pub gpu_w: Option<f32>,
    pub gpu_fan: Option<f32>,
    pub gpu_clk: Option<f32>,
    pub vram: Option<f32>,
    pub ram_gb: Option<f32>,
    pub net_dn: Option<f32>,
    pub net_up: Option<f32>,
    pub pump: Option<f32>,
    pub fan_sys: Option<f32>,
    /// gio, phut, giay, ngay, thang, thu (0 = CN)
    pub time: (u16, u16, u16, u16, u16, u16),
    /// lich su 1 mau / giay, cu nhat truoc
    pub hist: Vec<Sample>,
    /// thoi gian chay (giay) cho hieu ung nen
    pub t: f32,
    /// ten gon: "Core i5-14600K", "RTX 5060"
    pub cpu_name: String,
    pub gpu_name: String,
}

pub struct Src {
    pub label: &'static str,
    pub unit: &'static str,
    pub max: f32,
    pub warn: f32,
    pub hot: f32,
    pub dec: usize,
}

/// Cac nguon so lieu chon duoc: (khoa, ten hien thi tieng Viet)
pub const SOURCES: [(&str, &str); 17] = [
    ("cpu_t", "Nhiệt CPU"),
    ("gpu_t", "Nhiệt GPU"),
    ("ram_t", "Nhiệt RAM"),
    ("disk_t", "Nhiệt ổ (nóng nhất)"),
    ("cpu_l", "Tải CPU"),
    ("gpu_l", "Tải GPU"),
    ("ram_l", "RAM đang dùng"),
    ("cpu_clk", "Xung CPU"),
    ("gpu_w", "Công suất GPU"),
    ("gpu_fan", "Quạt GPU"),
    ("gpu_clk", "Xung GPU"),
    ("vram", "VRAM đang dùng"),
    ("ram_gb", "RAM (GB)"),
    ("net_dn", "Mạng tải xuống"),
    ("net_up", "Mạng tải lên"),
    ("pump", "Bơm (CPU_FAN)"),
    ("fan_sys", "Quạt hệ thống"),
];

/// Nguon co lich su (dung cho do thi)
pub fn has_hist(key: &str) -> bool {
    matches!(key, "cpu_t" | "gpu_t" | "ram_t" | "disk_t" | "cpu_l" | "gpu_l" | "ram_l")
}

pub fn src(key: &str) -> Src {
    let s = |label, unit, max, warn, hot, dec| Src { label, unit, max, warn, hot, dec };
    match key {
        "gpu_t" => s("GPU", "°C", 100., 70., 83., 0),
        "ram_t" => s("RAM", "°C", 80., 50., 60., 0),
        "disk_t" => s("SSD", "°C", 80., 55., 70., 0),
        "cpu_l" => s("CPU", "%", 100., 75., 92., 0),
        "gpu_l" => s("GPU", "%", 100., 75., 92., 0),
        "ram_l" => s("RAM", "%", 100., 75., 90., 0),
        "cpu_clk" => s("CPU", "GHz", 6.0, 99., 99., 1),
        "gpu_w" => s("GPU", "W", 150., 120., 140., 0),
        "gpu_fan" => s("FAN", "%", 100., 70., 90., 0),
        "gpu_clk" => s("GPU", "GHz", 3.2, 99., 99., 2),
        "vram" => s("VRAM", "%", 100., 80., 95., 0),
        "ram_gb" => s("RAM", "GB", 64., 99., 99., 1),
        "net_dn" => s("DOWN", "MB/s", 100., 999., 999., 1),
        "net_up" => s("UP", "MB/s", 100., 999., 999., 1),
        "pump" => s("PUMP", "RPM", 4000., 9999., 9999., 0),
        "fan_sys" => s("FAN", "RPM", 2500., 9999., 9999., 0),
        _ => s("CPU", "°C", 100., 70., 85., 0),
    }
}

impl Data {
    pub fn get(&self, key: &str) -> Option<f32> {
        match key {
            "gpu_t" => self.gpu_t,
            "ram_t" => self.ram_t,
            "disk_t" => self.disk_t,
            "cpu_l" => self.cpu_l,
            "gpu_l" => self.gpu_l,
            "ram_l" => self.ram_l,
            "cpu_clk" => self.cpu_clk.map(|m| m / 1000.),
            "gpu_w" => self.gpu_w,
            "gpu_fan" => self.gpu_fan,
            "gpu_clk" => self.gpu_clk,
            "vram" => self.vram,
            "ram_gb" => self.ram_gb,
            "net_dn" => self.net_dn,
            "net_up" => self.net_up,
            "pump" => self.pump,
            "fan_sys" => self.fan_sys,
            _ => self.cpu_t,
        }
    }

    /// Lich su `span` giay gan nhat cua 1 nguon (NaN = khong co)
    pub fn series(&self, key: &str, span: usize) -> Vec<f32> {
        let n = self.hist.len();
        self.hist[n.saturating_sub(span)..]
            .iter()
            .map(|s| match key {
                "gpu_t" => s.gpu_t,
                "ram_t" => s.ram_t,
                "disk_t" => s.disk_t.iter().copied().filter(|v| v.is_finite()).fold(f32::NAN, f32::max),
                "cpu_l" => s.cpu_l,
                "gpu_l" => s.gpu_l,
                "ram_l" => s.ram_l,
                _ => s.cpu_t,
            })
            .collect()
    }
}

fn level_color(p: &Palette, s: &Src, v: Option<f32>) -> C3 {
    match v {
        Some(x) if x >= s.hot => p.hot,
        Some(x) if x >= s.warn => p.warm,
        _ => p.cool,
    }
}

fn fmt(v: Option<f32>, dec: usize) -> String {
    match v {
        Some(x) => format!("{x:.dec$}"),
        None => "--".into(),
    }
}

fn mix(a: C3, b: C3, k: f32) -> C3 {
    let k = k.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * k) as u8)
}

/// So ngau nhien co dinh theo (a, b) -> 0..1
fn hash(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65535.0
}

/// Nhieu gia tri 2D (muot)
fn vnoise(x: f32, y: f32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (sx, sy) = (fx * fx * (3. - 2. * fx), fy * fy * (3. - 2. * fy));
    let a = hash(xi, yi);
    let b = hash(xi + 1, yi);
    let c = hash(xi, yi + 1);
    let d = hash(xi + 1, yi + 1);
    let top = a + (b - a) * sx;
    let bot = c + (d - c) * sx;
    top + (bot - top) * sy
}

/// Nhieu nhieu tang (4 bac) cho may khi tinh van
fn fbm(x: f32, y: f32) -> f32 {
    let (mut v, mut a, mut f) = (0.0, 0.5, 1.0);
    for _ in 0..4 {
        v += a * vnoise(x * f, y * f);
        f *= 2.03;
        a *= 0.5;
    }
    v / 0.9375
}

/// Sao nen lap lanh (dung chung cho tinh van / thien ha)
fn star_field(cv: &mut Canvas, w: &Widget, t: f32, n: i32) {
    for i in 0..n {
        let sx = w.x + (hash(i, 21) * w.w as f32) as i32;
        let sy = w.y + (hash(i, 22) * w.h as f32) as i32;
        let tw = 0.55 + 0.45 * (t * (0.8 + hash(i, 23) * 2.5) + hash(i, 24) * 6.3).sin();
        let big = hash(i, 25) > 0.93;
        let c = if hash(i, 26) > 0.8 { [190, 215, 255] } else { [255, 246, 232] };
        cv.blend(sx, sy, c, tw * if big { 1.0 } else { 0.7 });
        if big {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                cv.blend(sx + dx, sy + dy, c, tw * 0.35);
            }
        }
    }
}

// ------------------------------------------------------------- canvas --
pub struct Canvas {
    pub px: Vec<u8>,
}

impl Canvas {
    pub fn new(bg: C3) -> Self {
        let mut c = Self { px: vec![0; W * H * 3] };
        c.fill(bg);
        c
    }

    pub fn fill(&mut self, c: C3) {
        for p in self.px.as_chunks_mut::<3>().0 {
            p.copy_from_slice(&c);
        }
    }

    #[inline]
    fn blend(&mut self, x: i32, y: i32, c: C3, a: f32) {
        if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 || a <= 0.0 {
            return;
        }
        if let Some([x0, y0, x1, y1]) = CLIP.with(|c| c.get())
            && (x < x0 || y < y0 || x >= x1 || y >= y1)
        {
            return;
        }
        let i = (y as usize * W + x as usize) * 3;
        let a = a.min(1.0);
        for k in 0..3 {
            let d = self.px[i + k] as f32;
            self.px[i + k] = (d + (c[k] as f32 - d) * a).round() as u8;
        }
    }

    #[inline]
    fn put(&mut self, x: i32, y: i32, c: C3) {
        if x >= 0 && y >= 0 && x < W as i32 && y < H as i32 {
            let i = (y as usize * W + x as usize) * 3;
            self.px[i..i + 3].copy_from_slice(&c);
        }
    }

    pub fn rect(&mut self, x0: i32, y0: i32, w: i32, h: i32, c: C3, a: f32) {
        for y in y0.max(0)..(y0 + h).min(H as i32) {
            for x in x0.max(0)..(x0 + w).min(W as i32) {
                self.blend(x, y, c, a);
            }
        }
    }

    /// Tam vat 2 goc (tren-trai, duoi-phai) kieu mecha: nen + vien + vach o goc vat.
    #[allow(clippy::too_many_arguments)]
    pub fn plate(&mut self, x0: i32, y0: i32, w: i32, h: i32, fill: C3, fill_a: f32, edge: C3, seam: C3) {
        let cut = (w.min(h) as f32 * 0.16).clamp(4.0, 16.0);
        let (fx0, fy0, fx1, fy1) = (x0 as f32, y0 as f32, (x0 + w) as f32, (y0 + h) as f32);
        for y in y0.max(0)..(y0 + h).min(H as i32) {
            for x in x0.max(0)..(x0 + w).min(W as i32) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let d = [
                    px - fx0,
                    py - fy0,
                    fx1 - px,
                    fy1 - py,
                    ((px - fx0) + (py - fy0) - cut) / std::f32::consts::SQRT_2,
                    ((fx1 - px) + (fy1 - py) - cut) / std::f32::consts::SQRT_2,
                ];
                let m = d.iter().cloned().fold(f32::MAX, f32::min);
                if m <= 0.0 {
                    continue;
                }
                let cov = m.min(1.0);
                self.blend(x, y, fill, fill_a * cov);
                if m < 1.6 {
                    let on_cut = d[4] < 1.6 || d[5] < 1.6;
                    self.blend(x, y, if on_cut { edge } else { seam }, cov * if on_cut { 1.0 } else { 0.9 });
                }
            }
        }
        self.rect(x0 + cut as i32 + 3, y0, (w as f32 * 0.22) as i32, 2, edge, 1.0);
    }

    /// Cung tron tu goc a0 toi a1 (radian, 0 = ben phai, tang theo chieu kim dong ho)
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, thick: f32, a0: f32, a1: f32, c: C3, a: f32) {
        let (ri, ro) = (r - thick / 2.0, r + thick / 2.0);
        let x0 = (cx - ro - 1.0).floor() as i32;
        let y0 = (cy - ro - 1.0).floor() as i32;
        let n = (ro * 2.0 + 3.0) as i32;
        for y in y0..y0 + n {
            for x in x0..x0 + n {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let d = (dx * dx + dy * dy).sqrt();
                let cov = (d - ri + 0.5).clamp(0.0, 1.0) * (ro - d + 0.5).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let mut ang = dy.atan2(dx);
                while ang < a0 {
                    ang += 2.0 * PI;
                }
                if ang - a0 > a1 - a0 {
                    continue;
                }
                self.blend(x, y, c, cov * a);
            }
        }
    }

    /// Doan thang day `th`, khu rang cua
    #[allow(clippy::too_many_arguments)]
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, th: f32, c: C3, a: f32) {
        let (minx, maxx) = (x0.min(x1) - th, x0.max(x1) + th);
        let (miny, maxy) = (y0.min(y1) - th, y0.max(y1) + th);
        let (dx, dy) = (x1 - x0, y1 - y0);
        let l2 = (dx * dx + dy * dy).max(1e-6);
        for y in miny.floor() as i32..=maxy.ceil() as i32 {
            for x in minx.floor() as i32..=maxx.ceil() as i32 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let t = (((px - x0) * dx + (py - y0) * dy) / l2).clamp(0.0, 1.0);
                let (qx, qy) = (x0 + dx * t - px, y0 + dy * t - py);
                let d = (qx * qx + qy * qy).sqrt();
                let cov = (th / 2.0 - d + 0.5).clamp(0.0, 1.0);
                self.blend(x, y, c, cov * a);
            }
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, c: C3, a: f32) {
        for y in (cy - r - 1.0) as i32..=(cy + r + 1.0) as i32 {
            for x in (cx - r - 1.0) as i32..=(cx + r + 1.0) as i32 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                self.blend(x, y, c, (r - d + 0.5).clamp(0.0, 1.0) * a);
            }
        }
    }

    pub fn text_w(&self, s: &str, size: f32, b: bool) -> f32 {
        let mut w = 0.0;
        let mut prev: Option<(GlyphId, bool)> = None;
        for ch in s.chars() {
            let (f, id, alt) = glyph_for(ch, b);
            let sf = f.as_scaled(PxScale::from(size * norm(f).0));
            if let Some((p, pa)) = prev
                && pa == alt
            {
                w += sf.kern(p, id);
            }
            w += sf.h_advance(id);
            prev = Some((id, alt));
        }
        w
    }

    /// Ve chu: (x, y) = dinh chu hoa. Tra ve do rong.
    pub fn text(&mut self, s: &str, size: f32, x: f32, y: f32, c: C3, b: bool) -> f32 {
        if let Some(k) = INK.with(|i| i.get()) {
            let w = self.text_w(s, size, b);
            if w > 0.0 {
                INK.with(|i| {
                    i.set(Some([
                        k[0].min(x),
                        k[1].min(y + size * 0.18),
                        k[2].max(x + w),
                        k[3].max(y + size * if s.contains(['g', 'j', 'p', 'q', 'y', 'Q', ',']) { 0.9 } else { 0.72 }),
                    ]))
                });
            }
            return w;
        }
        let (ox, oy) = TEXT_OFF.with(|o| o.get());
        let (x, y) = (x + ox, y + oy);
        let base = y + size * 0.72;
        let italic = CUR_STYLE.with(|c| c.get().1);
        let ta = TEXT_A.with(|c| c.get());
        let mut cx = x;
        let mut prev: Option<(GlyphId, bool)> = None;
        for ch in s.chars() {
            let (f, id, alt) = glyph_for(ch, b);
            let (k, dy) = norm(f);
            let fs = size * k;
            let sf = f.as_scaled(PxScale::from(fs));
            if let Some((p, pa)) = prev
                && pa == alt
            {
                cx += sf.kern(p, id);
            }
            let by = base + dy * size;
            let g = id.with_scale_and_position(PxScale::from(fs), ab_glyph::point(cx, by));
            if let Some(o) = f.outline_glyph(g) {
                let bb = o.px_bounds();
                if italic {
                    // nghieng gia ~12 do: day tung hang sang phai theo do cao; cong do phu vao bo dem roi to 1 lan
                    const SH: f32 = 0.21;
                    let (gw, gh) = (bb.width().ceil() as i32 + 1, bb.height().ceil() as i32 + 1);
                    let ox0 = ((by - bb.max.y - 0.5) * SH).floor() as i32 - 1;
                    let ox1 = ((by - bb.min.y - 0.5) * SH).ceil() as i32 + 1;
                    let bw = gw + ox1 - ox0 + 1;
                    let mut acc = vec![0f32; (bw * gh) as usize];
                    o.draw(|gx, gy, cov| {
                        let py = bb.min.y + gy as f32;
                        let xf = gx as f32 + (by - py - 0.5) * SH - ox0 as f32;
                        let x0 = xf.floor();
                        let fr = xf - x0;
                        let i = gy as i32 * bw + x0 as i32;
                        if x0 >= 0.0 && (x0 as i32) + 1 < bw {
                            acc[i as usize] += cov * (1.0 - fr);
                            acc[i as usize + 1] += cov * fr;
                        }
                    });
                    for gy in 0..gh {
                        for gx in 0..bw {
                            let a = acc[(gy * bw + gx) as usize];
                            if a > 0.0 {
                                self.blend(bb.min.x as i32 + ox0 + gx, bb.min.y as i32 + gy, c, a.min(1.0) * ta);
                            }
                        }
                    }
                } else {
                    o.draw(|gx, gy, cov| self.blend(bb.min.x as i32 + gx as i32, bb.min.y as i32 + gy as i32, c, cov * ta));
                }
            }
            cx += sf.h_advance(id);
            prev = Some((id, alt));
        }
        cx - x
    }

    /// Chu vua khung: co chu = h, thu nho neu tran ngang. align: 0 trai, 1 giua, 2 phai
    #[allow(clippy::too_many_arguments)]
    pub fn text_fit(&mut self, s: &str, x: f32, y: f32, w: f32, h: f32, c: C3, b: bool, align: u8) -> f32 {
        let mut size = h;
        let tw = self.text_w(s, size, b);
        if tw > w && tw > 0.0 {
            size *= w / tw;
        }
        let tw = self.text_w(s, size, b);
        let ox = match align {
            1 => (w - tw) / 2.0,
            2 => w - tw,
            _ => 0.0,
        };
        let oy = (h - size) / 2.0;
        self.text(s, size, x + ox, y + oy, c, b);
        size
    }

    /// To da giac (khu rang cua 4x4 mau/diem); mau theo tung diem qua `col(x, y)`
    pub fn poly_with(&mut self, pts: &[(f32, f32)], col: impl Fn(f32, f32) -> C3, a: f32) {
        if pts.len() < 3 {
            return;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in pts {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        let inside = |px: f32, py: f32| {
            let mut c = false;
            let mut j = pts.len() - 1;
            for i in 0..pts.len() {
                let ((xi, yi), (xj, yj)) = (pts[i], pts[j]);
                if (yi > py) != (yj > py) && px < (xj - xi) * (py - yi) / (yj - yi) + xi {
                    c = !c;
                }
                j = i;
            }
            c
        };
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(H as i32) {
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(W as i32) {
                let mut n = 0;
                for sy in 0..4 {
                    for sx in 0..4 {
                        if inside(x as f32 + (sx as f32 + 0.5) / 4.0, y as f32 + (sy as f32 + 0.5) / 4.0) {
                            n += 1;
                        }
                    }
                }
                if n > 0 {
                    self.blend(x, y, col(x as f32, y as f32), a * n as f32 / 16.0);
                }
            }
        }
    }

    /// Dan anh RGB (da dung kich thuoc w x h) vao (x, y); `key_black`: diem den coi la trong suot
    pub fn blit(&mut self, src: &[u8], x0: i32, y0: i32, w: i32, h: i32, key_black: bool) {
        for y in 0..h {
            let ty = y0 + y;
            if ty < 0 || ty >= H as i32 {
                continue;
            }
            for x in 0..w {
                let tx = x0 + x;
                if tx < 0 || tx >= W as i32 {
                    continue;
                }
                let s = ((y * w + x) * 3) as usize;
                if key_black && src[s] < 8 && src[s + 1] < 8 && src[s + 2] < 8 {
                    continue;
                }
                let d = (ty as usize * W + tx as usize) * 3;
                self.px[d..d + 3].copy_from_slice(&src[s..s + 3]);
            }
        }
    }

    pub fn finish(&mut self, brightness: i32) {
        if brightness < 100 {
            let k = brightness.clamp(5, 100) as u32;
            for p in self.px.iter_mut() {
                *p = (*p as u32 * k / 100) as u8;
            }
        }
    }
}

// ------------------------------------------------------------- kieu --
/// Kieu cua tung loai: (khoa, ten). Phan tu dau la mac dinh.
pub fn styles(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind {
        "gauge" => &[
            ("arc", "Cung 270°"),
            ("ring", "Vòng kín"),
            ("half", "Nửa vòng"),
            ("seg", "Khối LED"),
            ("neon", "Neon chuyển sắc"),
            ("dial", "Đồng hồ kim"),
            ("dual", "Vòng đôi"),
            ("bars", "Vạch tia"),
            ("donut", "Bánh donut"),
            ("thin", "Cung mảnh"),
            ("speedo", "Đồng hồ tốc độ"),
        ],
        "info" => &[("cpu", "CPU"), ("gpu", "GPU")],
        "media" => &[("cover", "Phủ kín"), ("fit", "Vừa khung (logo)")],
        "value" => &[
            ("label", "Nhãn trên"),
            ("big", "Số lớn giữa"),
            ("hud", "Khung HUD"),
            ("tile", "Ô màu"),
            ("glow", "Số phát sáng"),
            ("row", "Một dòng"),
            ("badge", "Khung vát"),
            ("minimal", "Chỉ số"),
        ],
        "bar" => &[
            ("seg", "Chia đoạn"),
            ("solid", "Liền"),
            ("grad", "Chuyển sắc"),
            ("vert", "Đứng"),
            ("pill", "Bo tròn"),
            ("dots", "Chấm tròn"),
            ("thin", "Vạch mảnh"),
            ("battery", "Viên pin"),
        ],
        "graph" => &[("area", "Vùng tô"), ("line", "Đường"), ("cols", "Cột"), ("step", "Bậc thang"), ("dots", "Chấm"), ("glow", "Phát sáng")],
        "clock" => &[
            ("hm", "Giờ:phút"),
            ("hms", "Có giây"),
            ("12h", "12 giờ"),
            ("analog", "Kim"),
            ("stack", "Giờ trên phút"),
            ("ring", "Vòng giây"),
            ("full", "Kèm ngày"),
        ],
        "date" => &[("short", "Thứ + ngày"), ("long", "Đầy đủ"), ("num", "Chỉ số"), ("cal", "Tờ lịch")],
        "text" => &[("plain", "Chữ trơn"), ("box", "Khung vát"), ("glow", "Phát sáng"), ("tag", "Nhãn màu"), ("ticker", "Chữ chạy")],
        "panel" => &[("chamfer", "Vát góc"), ("round", "Bo tròn"), ("glass", "Kính mờ"), ("outline", "Chỉ viền"), ("solid", "Khối đặc")],
        "fx" => &[
            ("aurora", "Cực quang"),
            ("gradient", "Dải màu chạy"),
            ("radar", "Radar"),
            ("embers", "Tàn lửa"),
            ("matrix", "Mưa ma trận"),
            ("stars", "Sao bay"),
            ("nebula", "Tinh vân"),
            ("galaxy", "Thiên hà"),
            ("fire", "Lửa"),
            ("plasma", "Plasma"),
        ],
        "deco" => &[
            ("brand", "Logo AORUS"),
            ("corners", "Góc HUD"),
            ("grid", "Lưới kỹ thuật"),
            ("hex", "Tổ ong"),
            ("scan", "Vạch quét"),
            ("spin", "Vòng xoay"),
            ("line", "Đường kẻ"),
            ("brackets", "Ngoặc khung"),
            ("dots", "Lưới chấm"),
            ("circuit", "Mạch điện"),
        ],
        _ => &[],
    }
}

fn style_of(w: &Widget) -> &str {
    if w.style.is_empty() { styles(&w.kind).first().map(|s| s.0).unwrap_or("") } else { w.style.as_str() }
}

/// Thanh phan can ve lai nhanh (hieu ung chay / dong ho co giay)
pub fn wants_fast(ws: &[Widget]) -> bool {
    ws.iter().any(|w| w.kind == "fx" || (w.kind == "deco" && matches!(style_of(w), "scan" | "spin" | "brand")) || (w.kind == "text" && style_of(w) == "ticker"))
}
pub fn wants_seconds(ws: &[Widget]) -> bool {
    ws.iter().any(|w| w.kind == "clock" && matches!(style_of(w), "hms" | "analog" | "ring"))
}

// ------------------------------------------------------------ widget --
fn wcolor(w: &Widget, def: C3) -> C3 {
    if w.color.len() >= 6 { hex2rgb(&w.color) } else { def }
}
/// mau chu so / mau nhan do nguoi dung chon
fn ncol(w: &Widget, def: C3) -> C3 {
    if w.ncolor.len() >= 6 { hex2rgb(&w.ncolor) } else { def }
}
fn lcol(w: &Widget, def: C3) -> C3 {
    if w.lcolor.len() >= 6 { hex2rgb(&w.lcolor) } else { def }
}
/// he so co chu so / nhan (100% = mac dinh)
fn nk(w: &Widget) -> f32 {
    if w.nsz <= 0 { 1.0 } else { w.nsz.clamp(30, 300) as f32 / 100.0 }
}
fn lk(w: &Widget) -> f32 {
    if w.lsz <= 0 { 1.0 } else { w.lsz.clamp(30, 300) as f32 / 100.0 }
}
fn wsrc(w: &Widget) -> Src {
    let mut s = src(&w.src);
    if w.nounit {
        s.unit = "";
    }
    s
}
fn wlabel<'a>(w: &'a Widget, def: &'static str) -> &'a str {
    if w.nolabel {
        ""
    } else if w.text.is_empty() {
        def
    } else {
        w.text.as_str()
    }
}
/// Thu nho / phong to o chu theo he so k, giu tam doc
fn kbox(y: f32, hh: f32, k: f32) -> (f32, f32) {
    (y + hh * (1.0 - k) / 2.0, hh * k)
}

/// Chu phong to (co > 100% hoac phong rieng) phai nam trong khung cua thanh phan:
/// con cho thi doi vao, het cho thi thu nho lai. Tra ve (ban da thu nho neu can, do doi chu).
fn fit_text(p: &Palette, w: &Widget, d: &Data) -> (Option<Widget>, (f32, f32)) {
    let texty = matches!(w.kind.as_str(), "gauge" | "value" | "bar" | "graph" | "clock" | "date" | "info" | "text");
    if !texty || style_of(w) == "ticker" || (w.nsz <= 100 && w.lsz <= 100 && w.font.is_empty()) {
        return (None, (0.0, 0.0));
    }
    let (x0, y0, x1, y1) = (w.x as f32, w.y as f32, (w.x + w.w) as f32, (w.y + w.h) as f32);
    let mut cv = Canvas::new([0, 0, 0]);
    let one_line = matches!(
        (w.kind.as_str(), style_of(w)),
        ("text" | "info", _) | ("date", "short" | "long" | "num") | ("clock", "hm" | "hms" | "12h") | ("bar", "battery") | ("value", "minimal" | "row")
    );
    // None = khong vua; Some = do doi de nam gon trong khung
    let mut probe = |t: &Widget| -> Option<(f32, f32)> {
        INK.with(|i| i.set(Some([f32::MAX, f32::MAX, f32::MIN, f32::MIN])));
        let old = CLIP.with(|c| c.replace(Some([0; 4])));
        draw_widget_inner(&mut cv, p, t, d, None);
        CLIP.with(|c| c.set(old));
        let [a0, b0, a1, b1] = INK.with(|i| i.take())?;
        if a1 < a0 {
            return Some((0.0, 0.0));
        }
        if a1 - a0 > x1 - x0 + 1.0 || b1 - b0 > y1 - y0 + 1.0 {
            return None;
        }
        let shift = |lo: f32, hi: f32, e0: f32, e1: f32| if lo < e0 { e0 - lo } else { (e1 - hi).min(0.0) };
        let dy = shift(b0, b1, y0, y1);
        // 1 dong chu bi tran: dat giua khung theo chieu doc
        let dy = if one_line && (dy != 0.0 || t.nsz < w.nsz) { (y0 + y1 - b0 - b1) / 2.0 } else { dy };
        Some((shift(a0, a1, x0, x1), dy))
    };
    let scaled = |k: f32| {
        let mut t = w.clone();
        // thanh ngang: chua cho cho than thanh ben duoi hang chu
        let cap = if w.kind == "bar" && !matches!(style_of(w), "vert" | "battery") { 190.0 } else { 300.0 };
        t.nsz = ((nk(w) * 100.0).min(cap) * k).max(30.0) as i32;
        // thu so truoc; chi khi so da nho han moi thu ca nhan
        t.lsz = ((lk(w) * 100.0).min(cap) * (t.nsz as f32 / 60.0).min(1.0)).max(30.0) as i32;
        t
    };
    let full = scaled(1.0);
    if let Some(off) = probe(&full) {
        return (Some(full), off);
    }
    let (mut lo, mut hi) = (0.2f32, 1.0f32);
    let mut best = (scaled(lo), (0.0, 0.0));
    for _ in 0..6 {
        let k = (lo + hi) / 2.0;
        let t = scaled(k);
        match probe(&t) {
            Some(off) => {
                lo = k;
                best = (t, off);
            }
            None => hi = k,
        }
    }
    (Some(best.0), best.1)
}

/// Ve 1 widget. `media`: khung hinh anh/GIF hien tai da co dung kich thuoc w x h.
pub fn draw_widget(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, media: Option<&[u8]>) {
    let fp = font_pair(&w.font);
    // DSEG7 chi ghep duoc vai chu cai (c, u lun): chu cai sang DSEG14 cung kieu, khong co thi phong mac dinh
    let letters = w.font.strip_prefix("sys:DSEG7").map(|rest| {
        font_pair(&format!("sys:DSEG14{}", rest.trim_start_matches(" Classic Mini").trim_start_matches(" Modern Mini")))
            .or_else(|| font_pair("sys:DSEG14 Classic"))
    });
    let old = CUR_FONT.with(|c| c.replace(fp));
    let old_l = CUR_LETTERS.with(|c| c.replace(letters));
    let wm = match w.weight.as_str() {
        "bold" => 1,
        "regular" => 2,
        "light" => 3,
        _ => 0,
    };
    let old_s = CUR_STYLE.with(|c| c.replace((wm, w.italic)));
    let (fitted, off) = fit_text(p, w, d);
    let old_o = TEXT_OFF.with(|o| o.replace(off));
    draw_widget_inner(cv, p, fitted.as_ref().unwrap_or(w), d, media);
    TEXT_OFF.with(|o| o.set(old_o));
    CUR_FONT.with(|c| c.set(old));
    CUR_LETTERS.with(|c| c.set(old_l));
    CUR_STYLE.with(|c| c.set(old_s));
}

fn draw_widget_inner(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, media: Option<&[u8]>) {
    let (x, y, ww, hh) = (w.x as f32, w.y as f32, w.w.max(4) as f32, w.h.max(4) as f32);
    let st = style_of(w);
    if extra(cv, p, w, d, st, x, y, ww, hh) {
        return;
    }
    match w.kind.as_str() {
        "media" => match media {
            Some(m) => cv.blit(m, w.x, w.y, w.w, w.h, st == "fit"),
            None => {
                cv.rect(w.x, w.y, w.w, w.h, p.panel, 1.0);
                cv.text_fit(crate::i18n::tr("Chọn ảnh / GIF"), x + 8., y + hh / 2. - 9., ww - 16., 18., p.muted, false, 1);
            }
        },
        "panel" => cv.plate(w.x, w.y, w.w, w.h, wcolor(w, p.panel), 0.82, p.accent, p.seam),
        "gauge" if matches!(st, "neon" | "dial" | "dual") => gauge2(cv, p, w, d, st, x, y, ww, hh),
        "gauge" => gauge(cv, p, w, d, st, x, y, ww, hh),
        "value" => value(cv, p, w, d, st, x, y, ww, hh),
        "info" => {
            let name = if st == "gpu" { &d.gpu_name } else { &d.cpu_name };
            let s = if name.is_empty() { "--" } else { name.as_str() };
            let (yy, hk) = kbox(y, hh, nk(w));
            cv.text_fit(s, x, yy, ww, hk, ncol(w, wcolor(w, p.text)), true, 0);
        }
        "deco" => deco(cv, p, w, d, st),
        "bar" => bar(cv, p, w, d, st, x, y, ww, hh),
        "graph" => graph(cv, p, w, d, st, x, y, ww, hh),
        "clock" => clock(cv, p, w, d, st, x, y, ww, hh),
        "date" => {
            let (_, _, _, day, mon, wd) = d.time;
            let names = if crate::i18n::is_en() { ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"] } else { ["CN", "T2", "T3", "T4", "T5", "T6", "T7"] };
            let s = format!("{}  {day:02}/{mon:02}", names[wd as usize % 7]);
            let (yy, hk) = kbox(y, hh, nk(w));
            cv.text_fit(&s, x, yy, ww, hk, ncol(w, wcolor(w, p.muted)), false, 1);
        }
        "fx" => fx(cv, p, w, d, st),
        _ => {
            let s = if w.text.is_empty() { "RGBsync" } else { w.text.as_str() };
            let (yy, hk) = kbox(y, hh, nk(w));
            cv.text_fit(s, x, yy, ww, hk, ncol(w, wcolor(w, p.text)), true, 0);
        }
    }
}

// ------------------------------------------------------ kieu bo sung --
impl Canvas {
    /// Hinh chu nhat bo goc (khu rang); `stroke` > 0: chi ve vien day `stroke`
    #[allow(clippy::too_many_arguments)]
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, stroke: f32, c: C3, a: f32) {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        for py in (y.floor() as i32).max(0)..((y + h).ceil() as i32).min(H as i32) {
            for px in (x.floor() as i32).max(0)..((x + w).ceil() as i32).min(W as i32) {
                let (qx, qy) = (px as f32 + 0.5, py as f32 + 0.5);
                let dx = (x + r - qx).max(qx - (x + w - r)).max(0.0);
                let dy = (y + r - qy).max(qy - (y + h - r)).max(0.0);
                // khoang cach co dau toi mep (am = ben trong)
                let edge = if dx > 0.0 && dy > 0.0 { (dx * dx + dy * dy).sqrt() - r } else { -((qx - x).min(x + w - qx).min(qy - y).min(y + h - qy)) };
                let mut cov = (0.5 - edge).clamp(0.0, 1.0);
                if stroke > 0.0 {
                    cov *= (edge + stroke + 0.5).clamp(0.0, 1.0);
                }
                self.blend(px, py, c, cov * a);
            }
        }
    }

    /// Chu phat sang: quang mo quanh chu (mau `glow`) roi chu chinh
    #[allow(clippy::too_many_arguments)]
    pub fn text_glow(&mut self, s: &str, size: f32, x: f32, y: f32, c: C3, glow: C3, b: bool) -> f32 {
        let old = TEXT_A.with(|t| t.replace(0.07));
        let rad = (size * 0.06).clamp(1.5, 5.0);
        for k in 0..12 {
            let a = k as f32 / 12.0 * 2.0 * PI;
            for rr in [rad, rad * 0.5] {
                self.text(s, size, x + a.cos() * rr, y + a.sin() * rr, glow, b);
            }
        }
        TEXT_A.with(|t| t.set(old));
        self.text(s, size, x, y, c, b)
    }
}

/// Mau theo vi tri tren thang do (mat -> am -> nong), dung cho kieu chuyen sac
fn scale_at(p: &Palette, s: &Src, k: f32) -> C3 {
    let (kw, kh) = (s.warn / s.max, s.hot / s.max);
    if k < kw { mix(p.cool, p.warm, (k / kw.max(0.01)).powi(3)) } else { mix(p.warm, p.hot, ((k - kw) / (kh - kw).max(0.01)).min(1.0)) }
}

/// Nhan + so + don vi o giua vong tron (dung chung cho cac kieu vong do moi)
#[allow(clippy::too_many_arguments)]
fn ring_center(cv: &mut Canvas, p: &Palette, w: &Widget, s: &Src, label: &str, num: &str, col: C3, cx: f32, cy: f32, r: f32, big: f32) {
    cv.text_fit(label, cx - r * 0.5, cy - r * 0.6, r, r * 0.22 * lk(w), lcol(w, p.accent), true, 1);
    let ns = r * big * nk(w);
    let us = r * 0.22 * nk(w);
    let uw = cv.text_w(s.unit, us, false);
    let nw = cv.text_w(num, ns, true);
    let nx = cx - (nw + 2.0 + uw) / 2.0;
    cv.text(num, ns, nx, cy - ns * 0.42, ncol(w, p.text), true);
    cv.text(s.unit, us, nx + nw + 2.0, cy - ns * 0.42, col, false);
}

/// Cac kieu moi cua tung loai. Tra ve true neu da ve.
#[allow(clippy::too_many_arguments)]
fn extra(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str, x: f32, y: f32, ww: f32, hh: f32) -> bool {
    match (w.kind.as_str(), st) {
        ("gauge", "bars" | "donut" | "thin" | "speedo") => gauge3(cv, p, w, d, st, x, y, ww, hh),
        ("value", "glow" | "row" | "badge" | "minimal") => value2(cv, p, w, d, st, x, y, ww, hh),
        ("bar", "pill" | "dots" | "thin" | "battery") => bar2(cv, p, w, d, st, x, y, ww, hh),
        ("clock", "stack" | "ring" | "full") => clock2(cv, p, w, d, st, x, y, ww, hh),
        ("date", _) => date2(cv, p, w, d, st, x, y, ww, hh),
        ("text", _) => text2(cv, p, w, d, st, x, y, ww, hh),
        ("panel", "round" | "glass" | "outline" | "solid") => {
            let r = (ww.min(hh) * 0.12).clamp(4.0, 16.0);
            match st {
                "round" => {
                    cv.rrect(x, y, ww, hh, r, 0.0, wcolor(w, p.panel), 0.82);
                    cv.rrect(x, y, ww, hh, r, 1.2, p.seam, 1.0);
                }
                "glass" => {
                    cv.rrect(x, y, ww, hh, r, 0.0, wcolor(w, p.text), 0.06);
                    cv.rrect(x + 2.0, y + 2.0, ww - 4.0, (hh * 0.35).min(30.0), r * 0.8, 0.0, [255, 255, 255], 0.04);
                    cv.rrect(x, y, ww, hh, r, 1.2, p.text, 0.22);
                }
                "outline" => cv.plate(w.x, w.y, w.w, w.h, wcolor(w, p.panel), 0.0, p.accent, p.seam),
                _ => cv.rect(w.x, w.y, w.w, w.h, wcolor(w, p.panel), 1.0),
            }
        }
        ("deco", "brackets" | "dots" | "circuit") => deco2(cv, p, w, st),
        _ => return false,
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn gauge3(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str, x: f32, y: f32, ww: f32, hh: f32) {
    let s = wsrc(w);
    let v = d.get(&w.src);
    let col = wcolor(w, level_color(p, &s, v));
    let f = v.map(|v| (v / s.max).clamp(0.0, 1.0)).unwrap_or(0.0);
    let label = wlabel(w, s.label);
    let num = fmt(v, s.dec);
    let r = ww.min(hh) / 2.0 - 1.0;
    let (cx, cy) = (x + ww / 2.0, y + hh / 2.0);
    match st {
        "bars" => {
            // vach tia quanh 270 do, sang dan theo gia tri, mau theo thang do
            let (a0, sweep, n) = (0.75 * PI, 1.5 * PI, 54);
            let lit = (f * n as f32).round() as i32;
            for i in 0..n {
                let a = a0 + sweep * (i as f32 + 0.5) / n as f32;
                let on = i < lit;
                let c = if on { if w.color.is_empty() { scale_at(p, &s, i as f32 / n as f32) } else { col } } else { p.track };
                let (r0, r1) = (r * if on && i == lit - 1 { 0.66 } else { 0.72 }, r * 0.97);
                cv.line(cx + a.cos() * r0, cy + a.sin() * r0, cx + a.cos() * r1, cy + a.sin() * r1, (r * 0.045).max(1.6), c, 1.0);
            }
            ring_center(cv, p, w, &s, label, &num, col, cx, cy, r * 0.9, 0.62);
        }
        "donut" => {
            // vanh day kin, phan da dat to mau
            let th = r * 0.34;
            let rr = r - th / 2.0;
            cv.arc(cx, cy, rr, th, 0.0, 2.0 * PI, p.track, 0.9);
            if f > 0.0 {
                cv.arc(cx, cy, rr, th, -0.5 * PI, -0.5 * PI + 2.0 * PI * f, col, 1.0);
                cv.arc(cx, cy, rr + th * 0.32, th * 0.18, -0.5 * PI, -0.5 * PI + 2.0 * PI * f, [255, 255, 255], 0.18);
            }
            ring_center(cv, p, w, &s, label, &num, col, cx, cy, r * 0.62, 0.72);
        }
        "thin" => {
            let (a0, sweep) = (0.75 * PI, 1.5 * PI);
            let th = (r * 0.045).max(2.0);
            let rr = r - th * 2.5;
            cv.arc(cx, cy, rr, th, a0, a0 + sweep, p.track, 1.0);
            if f > 0.0 {
                let ae = a0 + sweep * f;
                cv.arc(cx, cy, rr, th, a0, ae, col, 1.0);
                cv.circle(cx + ae.cos() * rr, cy + ae.sin() * rr, th * 2.4, col, 0.35);
                cv.circle(cx + ae.cos() * rr, cy + ae.sin() * rr, th * 1.3, p.text, 1.0);
            }
            ring_center(cv, p, w, &s, label, &num, col, cx, cy + r * 0.04, r, 0.8);
        }
        _ => {
            // dong ho toc do: cung 240 do, so tren vach chinh, kim
            let (a0, sweep) = (5.0 * PI / 6.0, 4.0 * PI / 3.0);
            let cy = cy + r * 0.12;
            let th = (r * 0.07).max(2.5);
            let rr = r - th / 2.0;
            cv.arc(cx, cy, rr, th, a0, a0 + sweep, p.track, 1.0);
            let hot0 = (s.hot / s.max).min(1.0);
            cv.arc(cx, cy, rr, th, a0 + sweep * hot0, a0 + sweep, p.hot, 0.55);
            for i in 0..=5 {
                let k = i as f32 / 5.0;
                let a = a0 + sweep * k;
                let (r0, r1) = (rr - th, rr - th - r * 0.1);
                cv.line(cx + a.cos() * r0, cy + a.sin() * r0, cx + a.cos() * r1, cy + a.sin() * r1, 1.8, p.text, 0.9);
                let lbl = format!("{}", (s.max * k).round() as i32);
                let ts = r * 0.13;
                let tw = cv.text_w(&lbl, ts, false);
                let lr = rr - th - r * 0.24;
                cv.text(&lbl, ts, cx + a.cos() * lr - tw / 2.0, cy + a.sin() * lr - ts * 0.36, p.muted, false);
            }
            let a = a0 + sweep * f;
            cv.line(cx - a.cos() * r * 0.12, cy - a.sin() * r * 0.12, cx + a.cos() * (rr - th), cy + a.sin() * (rr - th), (r * 0.035).max(2.0), col, 1.0);
            cv.circle(cx, cy, (r * 0.08).max(3.0), p.text, 1.0);
            let ns = r * 0.3 * nk(w);
            let txt = format!("{num}{}", s.unit);
            let tw = cv.text_w(&txt, ns, true);
            cv.text(&txt, ns, cx - tw / 2.0, cy + r * 0.32, ncol(w, p.text), true);
            cv.text_fit(label, cx - r * 0.5, cy + r * 0.32 + ns * 1.1, r, r * 0.14 * lk(w), lcol(w, p.accent), true, 1);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn value2(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str, x: f32, y: f32, ww: f32, hh: f32) {
    let s = wsrc(w);
    let v = d.get(&w.src);
    let col = wcolor(w, level_color(p, &s, v));
    let label = wlabel(w, s.label);
    let num = fmt(v, s.dec);
    // so + don vi canh giua trong khung
    let centered = |cv: &mut Canvas, x: f32, y: f32, ww: f32, hh: f32, glow: bool| {
        let us = hh * 0.3;
        let uw = cv.text_w(s.unit, us, false);
        let mut size = hh;
        let nw0 = cv.text_w(&num, size, true);
        if nw0 + uw + 4.0 > ww {
            size *= (ww - uw - 4.0) / nw0.max(1.0);
        }
        let nw = cv.text_w(&num, size, true);
        let nx = x + (ww - nw - uw - 4.0) / 2.0;
        let ny = y + (hh - size) / 2.0;
        if glow {
            cv.text_glow(&num, size, nx, ny, ncol(w, p.text), col, true);
        } else {
            cv.text(&num, size, nx, ny, ncol(w, p.text), true);
        }
        cv.text(s.unit, us, nx + nw + 4.0, ny, col, false);
    };
    match st {
        "glow" => {
            let ls = (hh * 0.17).max(8.0) * lk(w);
            cv.text_fit(label, x, y, ww, ls, lcol(w, p.accent), true, 1);
            let ns = (hh - ls * 1.6) * nk(w);
            centered(cv, x + 4.0, y + ls * 1.4, ww - 8.0, ns, true);
        }
        "row" => {
            let ls = hh * 0.5 * lk(w);
            let lw = cv.text_w(label, ls, true);
            cv.text(label, ls, x, y + (hh - ls) / 2.0, lcol(w, p.accent), true);
            let ns = hh * 0.62 * nk(w);
            let us = ns * 0.5;
            let uw = cv.text_w(s.unit, us, false);
            let nw = cv.text_w(&num, ns, true);
            let nx = x + ww - nw - uw - 3.0;
            cv.text(&num, ns, nx, y + (hh - ns) / 2.0, ncol(w, p.text), true);
            cv.text(s.unit, us, nx + nw + 3.0, y + (hh - ns) / 2.0, col, false);
            // duong cham dan giua nhan va so
            let by = (y + (hh - ns) / 2.0 + ns * 0.66) as i32;
            let mut dx = x + lw + 6.0;
            while dx < nx - 6.0 {
                cv.rect(dx as i32, by, 2, 2, p.muted, 0.8);
                dx += 6.0;
            }
        }
        "badge" => {
            cv.plate(w.x, w.y, w.w, w.h, mix(p.bg, col, 0.14), 0.95, col, mix(col, p.bg, 0.4));
            let pad = (ww.min(hh) * 0.1).max(5.0);
            let ls = (hh * 0.18).max(8.0) * lk(w);
            cv.text(label, ls, x + pad, y + pad, lcol(w, col), true);
            let top = y + pad + ls * 1.25;
            centered(cv, x + pad, top, ww - pad * 2.0, (y + hh - pad - top) * nk(w), false);
        }
        _ => {
            let (yy, hk) = kbox(y, hh, nk(w));
            centered(cv, x, yy, ww, hk, false);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn bar2(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str, x: f32, y: f32, ww: f32, hh: f32) {
    let s = wsrc(w);
    let v = d.get(&w.src);
    let col = wcolor(w, level_color(p, &s, v));
    let label = wlabel(w, s.label);
    let f = v.map(|v| (v / s.max).clamp(0.0, 1.0)).unwrap_or(0.0);
    let val = format!("{}{}", fmt(v, s.dec), s.unit);
    if st == "battery" {
        // vien pin: than + num ben phai, ruot to theo gia tri, chu o giua
        let nub = (ww * 0.05).clamp(3.0, 8.0);
        let (bx, bw) = (x, ww - nub - 1.0);
        let r = (hh * 0.18).clamp(2.0, 10.0);
        cv.rrect(bx, y, bw, hh, r, 2.0, p.muted, 1.0);
        cv.rrect(bx + bw + 1.0, y + hh * 0.3, nub, hh * 0.4, 2.0, 0.0, p.muted, 1.0);
        let pad = 4.0;
        let fw = (bw - pad * 2.0) * f;
        if fw > 0.5 {
            cv.rrect(bx + pad, y + pad, fw, hh - pad * 2.0, (r - 2.0).max(1.0), 0.0, col, 0.9);
        }
        let txt = if label.is_empty() { val } else { format!("{label} {val}") };
        let (yy, hk) = kbox(y + pad, hh - pad * 2.0, 0.62 * nk(w));
        cv.text_fit(&txt, bx + pad * 2.0, yy, bw - pad * 4.0, hk, ncol(w, p.text), true, 1);
        return;
    }
    let ts = (hh * 0.42).max(8.0);
    let (tl, tv) = (ts * lk(w), ts * nk(w));
    let row = tl.max(tv);
    cv.text(label, tl, x, y + row - tl, lcol(w, p.accent), true);
    let vw = cv.text_w(&val, tv, true);
    cv.text(&val, tv, x + ww - vw, y + row - tv, ncol(w, p.text), true);
    let by = y + row * 1.15;
    let bh = (hh - row * 1.15).max(3.0);
    match st {
        "pill" => {
            cv.rrect(x, by, ww, bh, bh / 2.0, 0.0, p.track, 1.0);
            if f > 0.0 {
                let fw = (ww * f).max(bh);
                cv.rrect(x, by, fw, bh, bh / 2.0, 0.0, col, 1.0);
                cv.rrect(x + 2.0, by + 1.0, (fw - 4.0).max(1.0), bh * 0.35, bh * 0.2, 0.0, [255, 255, 255], 0.16);
            }
        }
        "dots" => {
            let dd = bh.min(16.0);
            let n = ((ww + 3.0) / (dd + 3.0)).max(1.0) as i32;
            let gap = if n > 1 { (ww - dd * n as f32) / (n - 1) as f32 } else { 0.0 };
            let lit = (f * n as f32).round() as i32;
            for i in 0..n {
                let cx = x + dd / 2.0 + i as f32 * (dd + gap);
                cv.circle(cx, by + bh / 2.0, dd / 2.0 - 0.5, if i < lit { col } else { p.track }, 1.0);
            }
        }
        _ => {
            // vach manh: duong 3 px, dau sang
            let ly = by + bh / 2.0 - 1.5;
            cv.rect(x as i32, ly as i32, ww as i32, 3, p.track, 1.0);
            let fw = ww * f;
            cv.rect(x as i32, ly as i32, fw as i32, 3, col, 1.0);
            if fw > 0.0 {
                cv.circle(x + fw, ly + 1.5, (bh * 0.45).clamp(4.0, 9.0), col, 0.3);
                cv.circle(x + fw, ly + 1.5, (bh * 0.22).clamp(2.5, 5.0), p.text, 1.0);
            }
        }
    }
}

fn day_names() -> ([&'static str; 7], [&'static str; 7]) {
    if crate::i18n::is_en() {
        (["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"], ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"])
    } else {
        (["CN", "T2", "T3", "T4", "T5", "T6", "T7"], ["Chủ nhật", "Thứ hai", "Thứ ba", "Thứ tư", "Thứ năm", "Thứ sáu", "Thứ bảy"])
    }
}

#[allow(clippy::too_many_arguments)]
fn clock2(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str, x: f32, y: f32, ww: f32, hh: f32) {
    let (h, m, sec, day, mon, wd) = d.time;
    let col = ncol(w, wcolor(w, p.text));
    let (y, hh) = kbox(y, hh, nk(w));
    match st {
        "stack" => {
            cv.text_fit(&format!("{h:02}"), x, y, ww, hh * 0.48, col, true, 1);
            cv.text_fit(&format!("{m:02}"), x, y + hh * 0.52, ww, hh * 0.48, p.accent, true, 1);
        }
        "ring" => {
            let r = ww.min(hh) / 2.0 - 1.0;
            let (cx, cy) = (x + ww / 2.0, y + hh / 2.0);
            let th = (r * 0.06).max(2.0);
            cv.arc(cx, cy, r - th, th, 0.0, 2.0 * PI, p.track, 1.0);
            let f = sec as f32 / 60.0;
            if f > 0.0 {
                cv.arc(cx, cy, r - th, th, -0.5 * PI, -0.5 * PI + 2.0 * PI * f, p.accent, 1.0);
            }
            for i in 0..12 {
                let a = i as f32 / 12.0 * 2.0 * PI;
                let r0 = r - th * 2.6;
                cv.circle(cx + a.cos() * r0, cy + a.sin() * r0, 1.2, p.muted, 0.9);
            }
            let iw = r * 1.3;
            cv.text_fit(&format!("{h:02}:{m:02}"), cx - iw / 2.0, cy - r * 0.26, iw, r * 0.5, col, true, 1);
            cv.text_fit(&format!("{sec:02}"), cx - iw / 4.0, cy + r * 0.32, iw / 2.0, r * 0.18, p.accent, true, 1);
        }
        _ => {
            cv.text_fit(&format!("{h:02}:{m:02}"), x, y, ww, hh * 0.7, col, true, 1);
            let (short, _) = day_names();
            cv.text_fit(&format!("{}  {day:02}/{mon:02}", short[wd as usize % 7]), x, y + hh * 0.76, ww, hh * 0.24, p.muted, false, 1);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn date2(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str, x: f32, y: f32, ww: f32, hh: f32) {
    let (_, _, _, day, mon, wd) = d.time;
    let (short, long) = day_names();
    let col = ncol(w, wcolor(w, p.muted));
    let (yy, hk) = kbox(y, hh, nk(w));
    match st {
        "long" => {
            let s = if crate::i18n::is_en() {
                const M: [&str; 12] =
                    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
                format!("{}, {day} {}", long[wd as usize % 7], M[(mon as usize).clamp(1, 12) - 1])
            } else {
                format!("{}, {day} tháng {mon}", long[wd as usize % 7])
            };
            cv.text_fit(&s, x, yy, ww, hk, col, false, 1);
        }
        "num" => {
            cv.text_fit(&format!("{day:02}.{mon:02}"), x, yy, ww, hk, ncol(w, wcolor(w, p.text)), true, 1);
        }
        "cal" => {
            // to lich: dai mau tren (thang), ngay to giua, thu ben duoi
            let r = (ww.min(hh) * 0.1).clamp(3.0, 10.0);
            cv.rrect(x, y, ww, hh, r, 0.0, p.panel, 0.95);
            let top = hh * 0.24;
            cv.rrect(x, y, ww, top + r, r, 0.0, wcolor(w, p.accent), 1.0);
            cv.rect(w.x, (y + top) as i32, w.w, r as i32 + 1, p.panel, 1.0);
            let mname = if crate::i18n::is_en() {
                ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"][(mon as usize).clamp(1, 12) - 1].to_string()
            } else {
                format!("THÁNG {mon}")
            };
            cv.text_fit(&mname, x + 4.0, y + top * 0.18, ww - 8.0, top * 0.64, p.bg, true, 1);
            cv.text_fit(&format!("{day}"), x + 4.0, y + top + hh * 0.08, ww - 8.0, hh * 0.44 * nk(w), ncol(w, p.text), true, 1);
            cv.text_fit(long[wd as usize % 7], x + 4.0, y + hh * 0.8, ww - 8.0, hh * 0.13, col, false, 1);
        }
        _ => {
            let s = format!("{}  {day:02}/{mon:02}", short[wd as usize % 7]);
            cv.text_fit(&s, x, yy, ww, hk, col, false, 1);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn text2(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str, x: f32, y: f32, ww: f32, hh: f32) {
    let s = if w.text.is_empty() { "RGBsync" } else { w.text.as_str() };
    let col = ncol(w, wcolor(w, p.text));
    match st {
        "box" => {
            cv.plate(w.x, w.y, w.w, w.h, p.panel, 0.85, p.accent, p.seam);
            let pad = (hh * 0.18).clamp(3.0, 12.0);
            let (yy, hk) = kbox(y + pad, hh - pad * 2.0, nk(w));
            cv.text_fit(s, x + pad * 1.5, yy, ww - pad * 3.0, hk, col, true, 1);
        }
        "glow" => {
            let (yy, hk) = kbox(y, hh, nk(w) * 0.86);
            let mut size = hk;
            let tw = cv.text_w(s, size, true);
            if tw > ww - 8.0 {
                size *= (ww - 8.0) / tw.max(1.0);
            }
            let tw = cv.text_w(s, size, true);
            cv.text_glow(s, size, x + (ww - tw) / 2.0, yy + (hk - size) / 2.0, col, wcolor(w, p.accent), true);
        }
        "tag" => {
            let r = (hh * 0.22).clamp(2.0, 10.0);
            cv.rrect(x, y, ww, hh, r, 0.0, wcolor(w, p.accent), 1.0);
            let pad = (hh * 0.16).clamp(2.0, 10.0);
            let (yy, hk) = kbox(y + pad, hh - pad * 2.0, nk(w));
            cv.text_fit(s, x + pad * 1.5, yy, ww - pad * 3.0, hk, ncol(w, p.bg), true, 1);
        }
        "ticker" => {
            // chu chay ngang lien tuc, cat trong khung
            let (yy, hk) = kbox(y, hh, nk(w));
            let size = hk;
            let gap = size * 1.5;
            let tw = cv.text_w(s, size, true) + gap;
            let off = (d.t * size * 2.2) % tw;
            CLIP.with(|c| c.set(Some([w.x, w.y, w.x + w.w, w.y + w.h])));
            let mut tx = x - off;
            while tx < x + ww {
                cv.text(s, size, tx, yy, col, true);
                tx += tw;
            }
            CLIP.with(|c| c.set(None));
        }
        _ => {
            let (yy, hk) = kbox(y, hh, nk(w));
            cv.text_fit(s, x, yy, ww, hk, col, true, 0);
        }
    }
}

fn deco2(cv: &mut Canvas, p: &Palette, w: &Widget, st: &str) {
    let c = wcolor(w, p.accent);
    let (x0, y0, ww, hh) = (w.x, w.y, w.w, w.h);
    match st {
        "brackets" => {
            // ngoac vuong lon hai ben, vach chia nho
            let l = (ww / 10).clamp(6, 24);
            for (x, dir) in [(x0, 1), (x0 + ww - 3, -1)] {
                cv.rect(x, y0, 3, hh, c, 0.95);
                cv.rect(if dir > 0 { x } else { x - l + 3 }, y0, l, 3, c, 0.95);
                cv.rect(if dir > 0 { x } else { x - l + 3 }, y0 + hh - 3, l, 3, c, 0.95);
                let mut yy = y0 + 10;
                while yy < y0 + hh - 10 {
                    cv.rect(if dir > 0 { x + 5 } else { x - 4 }, yy, 3, 1, p.muted, 0.7);
                    yy += 8;
                }
            }
        }
        "dots" => {
            let mut yy = y0 + 5;
            let mut j = 0;
            while yy < y0 + hh {
                let mut xx = x0 + 5;
                let mut i = 0;
                while xx < x0 + ww {
                    let hot = hash(i, j) > 0.93;
                    cv.circle(xx as f32, yy as f32, if hot { 1.4 } else { 0.9 }, if hot { c } else { p.seam }, if hot { 0.8 } else { 0.9 });
                    xx += 10;
                    i += 1;
                }
                yy += 10;
                j += 1;
            }
        }
        _ => {
            // duong mach: di ngang roi be 45 do, dau co chan han
            for k in 0..14 {
                let sx = x0 as f32 + hash(k, 1) * ww as f32;
                let sy = y0 as f32 + hash(k, 2) * hh as f32;
                let l1 = 16.0 + hash(k, 3) * 60.0;
                let l2 = 8.0 + hash(k, 4) * 30.0;
                let dx = if hash(k, 5) > 0.5 { 1.0 } else { -1.0 };
                let dy = if hash(k, 6) > 0.5 { 1.0 } else { -1.0 };
                let (mx, my) = (sx + l1 * dx, sy);
                let (ex, ey) = (mx + l2 * dx, my + l2 * dy);
                let a = 0.35;
                cv.line(sx, sy, mx, my, 1.4, c, a);
                cv.line(mx, my, ex, ey, 1.4, c, a);
                cv.circle(sx, sy, 2.4, c, a + 0.2);
                cv.circle(ex, ey, 2.0, p.text, a);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn gauge(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str, x: f32, y: f32, ww: f32, hh: f32) {
    let s = wsrc(w);
    let v = d.get(&w.src);
    let col = wcolor(w, level_color(p, &s, v));
    let f = v.map(|v| (v / s.max).clamp(0.0, 1.0)).unwrap_or(0.0);
    let label = wlabel(w, s.label);
    let num = fmt(v, s.dec);
    // (tam, ban kinh, goc dau, quet)
    let (cx, cy, r, a0, sweep) = match st {
        "ring" => {
            let r = ww.min(hh) / 2.0;
            (x + ww / 2.0, y + hh / 2.0, r, -0.5 * PI, 2.0 * PI)
        }
        "half" => {
            let r = (ww / 2.0).min(hh * 0.86);
            (x + ww / 2.0, y + r + (hh - r * 1.16).max(0.0) / 2.0, r, PI, PI)
        }
        _ => {
            let r = ww.min(hh) / 2.0;
            (x + ww / 2.0, y + hh / 2.0 + r * 0.06, r, 0.75 * PI, 1.5 * PI)
        }
    };
    let th = (r * if st == "seg" { 0.17 } else { 0.13 }).max(3.0);
    let rr = r - th / 2.0 - 1.0;
    if st == "seg" {
        let n = 24;
        let gap = 0.045;
        let lit = (f * n as f32).round() as i32;
        for i in 0..n {
            let b0 = a0 + sweep * i as f32 / n as f32 + gap / 2.0;
            let b1 = a0 + sweep * (i + 1) as f32 / n as f32 - gap / 2.0;
            let on = i < lit;
            cv.arc(cx, cy, rr, th, b0, b1, if on { col } else { p.track }, 1.0);
            if on {
                cv.arc(cx, cy, rr - th * 0.95, th * 0.5, b0, b1, col, 0.16);
            }
        }
    } else {
        cv.arc(cx, cy, rr, th, a0, a0 + sweep, p.track, 1.0);
        if f > 0.0 {
            cv.arc(cx, cy, rr, th, a0, a0 + sweep * f, col, 1.0);
            cv.arc(cx, cy, rr - th, th * 0.6, a0, a0 + sweep * f, col, 0.18);
            // dau sang o dau cung
            let ae = a0 + sweep * f;
            cv.circle(cx + ae.cos() * rr, cy + ae.sin() * rr, th * 0.42, p.text, 0.85);
        }
        if st != "ring" {
            for i in 0..=10 {
                let a = a0 + sweep * i as f32 / 10.0;
                let len = if i % 5 == 0 { r * 0.12 } else { r * 0.06 };
                let r1 = rr - th / 2.0 - 3.0;
                cv.line(cx + a.cos() * r1, cy + a.sin() * r1, cx + a.cos() * (r1 - len), cy + a.sin() * (r1 - len), 1.2, p.muted, 0.8);
            }
        }
    }
    let us = r * 0.24 * nk(w);
    let uw = cv.text_w(s.unit, us, false);
    if st == "half" {
        cv.text_fit(label, cx - r * 0.5, cy - r * 0.8, r, r * 0.2 * lk(w), lcol(w, p.accent), true, 1);
        let ns = r * 0.52 * nk(w);
        let nw = cv.text_w(&num, ns, true);
        let nx = cx - (nw + 2.0 + uw) / 2.0;
        cv.text(&num, ns, nx, cy - ns * 1.02, ncol(w, p.text), true);
        cv.text(s.unit, us, nx + nw + 2.0, cy - ns * 1.02, col, false);
    } else {
        cv.text_fit(label, cx - r * 0.5, cy - r * 0.6, r, r * 0.24 * lk(w), lcol(w, p.accent), true, 1);
        let ns = r * 0.7 * nk(w);
        let nw = cv.text_w(&num, ns, true);
        let nx = cx - (nw + 2.0 + uw) / 2.0;
        cv.text(&num, ns, nx, cy - ns * 0.42, ncol(w, p.text), true);
        cv.text(s.unit, us, nx + nw + 2.0, cy - ns * 0.42, col, false);
    }
}

#[allow(clippy::too_many_arguments)]
fn bar(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str, x: f32, y: f32, ww: f32, hh: f32) {
    let s = wsrc(w);
    let v = d.get(&w.src);
    let col = wcolor(w, level_color(p, &s, v));
    let label = wlabel(w, s.label);
    let f = v.map(|v| (v / s.max).clamp(0.0, 1.0)).unwrap_or(0.0);
    let val = format!("{}{}", fmt(v, s.dec), s.unit);
    if st == "vert" {
        let ts = (ww * 0.3).clamp(8.0, 20.0);
        cv.text_fit(label, x, y, ww, ts * lk(w), lcol(w, p.accent), true, 1);
        cv.text_fit(&val, x, y + hh - ts * nk(w), ww, ts * nk(w), ncol(w, p.text), true, 1);
        let (by0, by1) = (y + ts * 1.25, y + hh - ts * 1.25);
        let seg = 5.0;
        let n = (((by1 - by0) + 2.0) / (seg + 2.0)).max(1.0) as i32;
        let lit = (f * n as f32).round() as i32;
        let bw = (ww * 0.5).max(6.0);
        let bx = (x + (ww - bw) / 2.0) as i32;
        for i in 0..n {
            let sy = by1 - (i + 1) as f32 * (seg + 2.0) + 2.0;
            cv.rect(bx, sy as i32, bw as i32, seg as i32, if i < lit { col } else { p.track }, 1.0);
        }
        return;
    }
    let ts = (hh * 0.42).max(8.0);
    let (tl, tv) = (ts * lk(w), ts * nk(w));
    let row = tl.max(tv);
    cv.text(label, tl, x, y + row - tl, lcol(w, p.accent), true);
    let vw = cv.text_w(&val, tv, true);
    cv.text(&val, tv, x + ww - vw, y + row - tv, ncol(w, p.text), true);
    let by = (y + row * 1.15) as i32;
    let bh = ((hh - row * 1.15) as i32).max(3);
    if st == "solid" || st == "grad" {
        cv.rect(w.x, by, w.w, bh, p.track, 1.0);
        let fw = (ww * f) as i32;
        if st == "grad" {
            // mau theo vi tri tren thang do: mat -> am -> nong
            for i in 0..fw {
                let k = i as f32 / ww.max(1.0);
                let c = if k < s.warn / s.max {
                    mix(p.cool, p.warm, (k / (s.warn / s.max)).powi(3))
                } else {
                    mix(p.warm, p.hot, ((k - s.warn / s.max) / ((s.hot - s.warn) / s.max).max(0.01)).min(1.0))
                };
                cv.rect(w.x + i, by, 1, bh, c, 1.0);
            }
        } else {
            cv.rect(w.x, by, fw, bh, col, 1.0);
        }
        cv.rect(w.x, by, fw, (bh / 3).max(1), p.text, 0.18);
        if fw > 1 {
            cv.rect(w.x + fw - 2, by - 1, 2, bh + 2, p.text, 0.9);
        }
        return;
    }
    let seg = 6;
    let n = ((ww as i32 + 2) / (seg + 2)).max(1);
    let lit = (f * n as f32).round() as i32;
    for i in 0..n {
        let sx = w.x + i * (seg + 2);
        cv.rect(sx, by, seg, bh, if i < lit { col } else { p.track }, 1.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn graph(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str, x: f32, y: f32, ww: f32, hh: f32) {
    let s = wsrc(w);
    let v = d.get(&w.src);
    let col = wcolor(w, level_color(p, &s, v));
    let span = w.span.clamp(30, 600) as usize;
    let label = wlabel(w, s.label);
    let ts0 = (hh * 0.17).clamp(12.0, 22.0);
    let (tl, tv) = (ts0 * lk(w), ts0 * nk(w));
    let ts = tl.max(tv);
    cv.text(label, tl, x, y + ts - tl, lcol(w, p.accent), true);
    let val = format!("{}{}", fmt(v, s.dec), s.unit);
    let vw = cv.text_w(&val, tv, true);
    cv.text(&val, tv, x + ww - vw, y + ts - tv, ncol(w, p.text), true);
    let mins = format!("{}m", span / 60);
    let mw = cv.text_w(&mins, ts * 0.8, false);
    cv.text(&mins, ts * 0.8, x + ww - vw - mw - 8.0, y + ts * 0.1, p.muted, false);
    let (gx, gy, gw, gh) = (x, y + ts * 1.5, ww, hh - ts * 1.5);
    if gh < 6.0 {
        return;
    }
    // luoi
    for i in 0..=3 {
        let ly = gy + gh * i as f32 / 3.0;
        cv.rect(gx as i32, ly as i32, gw as i32, 1, p.track, if i == 3 { 1.0 } else { 0.7 });
    }
    let data = d.series(&w.src, span);
    let vals: Vec<f32> = data.iter().copied().filter(|v| v.is_finite()).collect();
    if vals.len() < 2 {
        cv.text_fit("--", gx, gy + gh * 0.3, gw, gh * 0.4, p.muted, true, 1);
        return;
    }
    let (lo, hi) = if s.unit == "%" {
        (0.0, 100.0)
    } else {
        let mn = vals.iter().cloned().fold(f32::MAX, f32::min);
        let mx = vals.iter().cloned().fold(f32::MIN, f32::max);
        let mid = (mn + mx) / 2.0;
        let half = ((mx - mn) / 2.0 + 3.0).max(5.0);
        (mid - half, mid + half)
    };
    let to_y = |v: f32| gy + gh - (v - lo) / (hi - lo) * gh;
    // gia tri theo tung cot pixel (moi nhat o ben phai, du lieu thieu thi de trong ben trai)
    let n = data.len();
    let cols = gw as usize;
    let at = |c: usize| -> f32 {
        // cot c tuong ung vi tri thoi gian trong cua so span
        let pos = c as f32 / (cols - 1).max(1) as f32 * (span - 1) as f32;
        let off = span - n; // so mau bi thieu dau cua so
        let i = pos - off as f32;
        if i < 0.0 {
            return f32::NAN;
        }
        let (i0, k) = (i.floor() as usize, i.fract());
        let a = data[i0.min(n - 1)];
        let b = data[(i0 + 1).min(n - 1)];
        if a.is_finite() && b.is_finite() { a + (b - a) * k } else { f32::NAN }
    };
    if st == "cols" {
        let bw = 4usize;
        let mut c = 0;
        while c + bw <= cols {
            let v = at(c + bw / 2);
            if v.is_finite() {
                let ty = to_y(v).clamp(gy, gy + gh);
                cv.rect((gx as usize + c) as i32, ty as i32, (bw - 1) as i32, (gy + gh - ty) as i32, col, 0.85);
            }
            c += bw;
        }
        return;
    }
    let mut prev: Option<(f32, f32)> = None;
    for c in 0..cols {
        let v = at(c);
        if !v.is_finite() {
            prev = None;
            continue;
        }
        let px = gx + c as f32;
        let py = to_y(v).clamp(gy, gy + gh);
        if st == "area" {
            let h = (gy + gh - py) as i32;
            for k in 0..h {
                let a = 0.42 * (1.0 - k as f32 / h.max(1) as f32 * 0.85);
                cv.blend(px as i32, (gy + gh) as i32 - 1 - (h - 1 - k), col, a);
            }
        }
        match st {
            "dots" => {
                if c % 6 == 0 {
                    cv.circle(px, py, 2.0, col, 1.0);
                }
            }
            "step" => {
                if let Some((qx, qy)) = prev {
                    cv.line(qx, qy, px, qy, 2.0, col, 1.0);
                    if (py - qy).abs() > 0.5 {
                        cv.line(px, qy, px, py, 2.0, col, 1.0);
                    }
                }
            }
            "glow" => {
                if let Some((qx, qy)) = prev {
                    cv.line(qx, qy, px, py, 8.0, col, 0.10);
                    cv.line(qx, qy, px, py, 4.5, col, 0.22);
                    cv.line(qx, qy, px, py, 1.6, mix(col, [255, 255, 255], 0.5), 1.0);
                }
            }
            _ => {
                if let Some((qx, qy)) = prev {
                    cv.line(qx, qy, px, py, 2.0, col, 1.0);
                }
            }
        }
        prev = Some((px, py));
    }
    if let Some((qx, qy)) = prev {
        cv.circle(qx, qy, 3.0, p.text, 1.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn clock(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str, x: f32, y: f32, ww: f32, hh: f32) {
    let (h, m, sec, _, _, _) = d.time;
    let col = ncol(w, wcolor(w, p.text));
    let (y, hh) = if st == "analog" { (y, hh) } else { kbox(y, hh, nk(w)) };
    match st {
        "analog" => {
            let r = ww.min(hh) / 2.0 - 1.0;
            let (cx, cy) = (x + ww / 2.0, y + hh / 2.0);
            cv.circle(cx, cy, r, p.panel, 0.9);
            cv.arc(cx, cy, r - 1.0, 2.0, 0.0, 2.0 * PI, p.seam, 1.0);
            for i in 0..60 {
                let a = i as f32 / 60.0 * 2.0 * PI - PI / 2.0;
                let big = i % 5 == 0;
                let (r0, r1) = (r * if big { 0.8 } else { 0.88 }, r * 0.93);
                cv.line(
                    cx + a.cos() * r0,
                    cy + a.sin() * r0,
                    cx + a.cos() * r1,
                    cy + a.sin() * r1,
                    if big { 2.2 } else { 1.0 },
                    if big { col } else { p.muted },
                    if big { 1.0 } else { 0.7 },
                );
            }
            let hand = |cv: &mut Canvas, frac: f32, len: f32, th: f32, c: C3| {
                let a = frac * 2.0 * PI - PI / 2.0;
                cv.line(cx - a.cos() * r * 0.1, cy - a.sin() * r * 0.1, cx + a.cos() * len, cy + a.sin() * len, th, c, 1.0);
            };
            hand(cv, ((h % 12) as f32 + m as f32 / 60.0) / 12.0, r * 0.5, (r * 0.07).max(2.5), col);
            hand(cv, (m as f32 + sec as f32 / 60.0) / 60.0, r * 0.74, (r * 0.05).max(2.0), col);
            hand(cv, sec as f32 / 60.0, r * 0.82, 1.4, p.accent);
            cv.circle(cx, cy, (r * 0.05).max(2.5), p.accent, 1.0);
        }
        "12h" => {
            let h12 = if h % 12 == 0 { 12 } else { h % 12 };
            let s = format!("{h12}:{m:02}");
            let ap = if h < 12 { "AM" } else { "PM" };
            let aw = cv.text_w(ap, hh * 0.3, true);
            let sz = cv.text_fit(&s, x, y, ww - aw - 6.0, hh, col, true, 1);
            let tw = cv.text_w(&s, sz, true);
            let tx = x + (ww - aw - 6.0 - tw) / 2.0 + tw + 6.0;
            cv.text(ap, hh * 0.3, tx, y + (hh - sz) / 2.0, p.accent, true);
        }
        "hms" => {
            let s = format!("{h:02}:{m:02}");
            let ss = format!("{sec:02}");
            let sw = cv.text_w(&ss, hh * 0.42, true);
            let sz = cv.text_fit(&s, x, y, ww - sw - 6.0, hh, col, true, 1);
            let tw = cv.text_w(&s, sz, true);
            let tx = x + (ww - sw - 6.0 - tw) / 2.0 + tw + 6.0;
            cv.text(&ss, hh * 0.42, tx, y + (hh - sz) / 2.0 + sz * 0.3, p.accent, true);
        }
        _ => {
            let s = format!("{h:02}:{m:02}");
            cv.text_fit(&s, x, y, ww, hh, col, true, 1);
        }
    }
}

/// Nen chay tu ve (khong dung anh), toan bo la ham cua thoi gian -> khong can luu trang thai
fn fx(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str) {
    let t = d.t;
    let (x0, y0) = (w.x.max(0), w.y.max(0));
    let (x1, y1) = ((w.x + w.w).min(W as i32), (w.y + w.h).min(H as i32));
    match st {
        "nebula" => {
            // may khi uon xoan (bop meo mien nhieu), troi cham; 3 tong: tim than -> mau lanh -> mau nhan
            let (cool, hot) = (wcolor(w, p.cool), p.accent);
            let deep = [58, 22, 96];
            for y in (y0..y1).step_by(2) {
                for x in (x0..x1).step_by(2) {
                    let (u, v) = (x as f32 / 90.0, y as f32 / 90.0);
                    let qx = fbm(u + t * 0.02, v);
                    let qy = fbm(u + 5.2, v + 1.3 - t * 0.015);
                    let n = fbm(u + 2.2 * qx + t * 0.03, v + 2.2 * qy);
                    let dens = ((n - 0.40) * 2.0).clamp(0.0, 1.0);
                    let mut c = mix(deep, cool, (qx * 1.6 - 0.4).clamp(0.0, 1.0));
                    c = mix(c, hot, ((qy - 0.5) * 2.6).clamp(0.0, 1.0) * 0.8);
                    // loi sang o noi may day
                    c = mix(c, [255, 240, 230], ((dens - 0.85) * 2.5).clamp(0.0, 0.35));
                    let col = mix(p.bg, c, dens.powf(1.6) * 0.78);
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        if x + dx < x1 && y + dy < y1 {
                            cv.put(x + dx, y + dy, col);
                        }
                    }
                }
            }
            star_field(cv, w, t, 90);
        }
        "galaxy" => {
            // thien ha xoan 2 nhanh nhin nghieng, quay cham; loi vang am, nhanh mau lanh, dam sang mau nhan
            let (cool, hot) = (wcolor(w, p.cool), p.accent);
            let (cx, cy) = (w.x as f32 + w.w as f32 / 2.0, w.y as f32 + w.h as f32 / 2.0);
            let rr = w.w.max(w.h) as f32 * 0.50;
            let (ca, sa) = ((-0.35f32).cos(), (-0.35f32).sin());
            for y in y0..y1 {
                for x in x0..x1 {
                    let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                    // xoay nghieng roi ep doc -> dia nhin xien
                    let (ex, ey) = (dx * ca - dy * sa, (dx * sa + dy * ca) * 2.1);
                    let r = (ex * ex + ey * ey).sqrt() / rr;
                    let th = ey.atan2(ex);
                    let sp = th - 4.6 * (r + 0.05).ln() - t * 0.08;
                    let arm = ((2.0 * sp).cos() * 0.5 + 0.5).powf(5.0);
                    let dust = fbm(ex / 26.0 + t * 0.01, ey / 26.0);
                    let disk = (-r * 2.0).exp();
                    let core = (-(r / 0.17).powi(2)).exp();
                    let arms = arm * disk * (0.35 + 1.1 * dust) * 2.4 + disk * 0.12;
                    let mut c = mix(p.bg, mix(cool, [200, 225, 255], 0.3), (arms * 1.1).min(0.95));
                    c = mix(c, hot, (arms * (dust - 0.55) * 4.0).clamp(0.0, 0.7));
                    c = mix(c, [255, 222, 165], (core * 1.25 + disk * disk * 0.25).min(1.0));
                    c = mix(c, [255, 252, 240], (core - 0.6).max(0.0) * 2.0);
                    cv.put(x, y, c);
                }
            }
            star_field(cv, w, t, 70);
        }
        "aurora" => {
            // 3 dai sang uon luon theo chieu ngang, tron mau cool -> accent
            let (a, b) = (wcolor(w, p.cool), p.accent);
            for y in (y0..y1).step_by(2) {
                for x in (x0..x1).step_by(2) {
                    let fx = x as f32;
                    let ry = (y - w.y) as f32 / w.h.max(1) as f32;
                    let mut acc = [0f32; 3];
                    for k in 0..3 {
                        let kf = k as f32;
                        let yc = 0.30 + kf * 0.17 + (fx * 0.012 + t * (0.35 + kf * 0.1) + kf * 2.0).sin() * 0.09 + (fx * 0.031 - t * 0.6 + kf).sin() * 0.035;
                        let wd = 0.06 + 0.03 * (fx * 0.02 + t * 0.5 + kf).sin().abs();
                        // toa sang phia tren dai (rem cuc quang)
                        let dy = ry - yc;
                        let g = if dy < 0.0 { (-(dy / (wd * 2.4)).powi(2)).exp() } else { (-(dy / wd).powi(2)).exp() };
                        let c = mix(a, b, kf / 2.0 * 0.8 + 0.1 * (fx * 0.01 + t * 0.2).sin());
                        for i in 0..3 {
                            acc[i] += c[i] as f32 * g * 0.75;
                        }
                    }
                    let base = mix(p.bg, p.panel, 1.0 - ry);
                    let c = [0, 1, 2].map(|i| (base[i] as f32 + acc[i]).min(255.0) as u8);
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        if x + dx < x1 && y + dy < y1 {
                            cv.put(x + dx, y + dy, c);
                        }
                    }
                }
            }
        }
        "gradient" => {
            // dai mau cheo troi cham, dam vua phai de lam nen cho so lieu
            let (a, b) = (wcolor(w, p.accent), p.cool);
            for y in y0..y1 {
                for x in x0..x1 {
                    let u = (x as f32 * 0.6 + y as f32) / 400.0;
                    let k = ((u * 2.0 + t * 0.12).sin() * 0.5 + 0.5) * 0.9;
                    let glow = mix(b, a, k);
                    let v = 0.22 + 0.12 * ((x as f32 * 0.01 - t * 0.2).sin() * (y as f32 * 0.013 + t * 0.15).cos());
                    cv.put(x, y, mix(p.bg, glow, v));
                }
            }
        }
        "radar" => {
            let c = wcolor(w, p.cool);
            for y in y0..y1 {
                for x in x0..x1 {
                    cv.put(x, y, p.bg);
                }
            }
            let (cx, cy) = (w.x as f32 + w.w as f32 / 2.0, w.y as f32 + w.h as f32 / 2.0);
            let r = (w.w.min(w.h) as f32 / 2.0) - 4.0;
            let sweep = (t * 1.1) % (2.0 * PI);
            // vet quet mo dan phia sau
            for y in y0..y1 {
                for x in x0..x1 {
                    let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                    let dd = (dx * dx + dy * dy).sqrt();
                    if dd > r {
                        continue;
                    }
                    let mut da = sweep - dy.atan2(dx);
                    while da < 0.0 {
                        da += 2.0 * PI;
                    }
                    if da < 1.4 {
                        cv.blend(x, y, c, (1.0 - da / 1.4).powi(2) * 0.45);
                    }
                }
            }
            for k in 1..=4 {
                cv.arc(cx, cy, r * k as f32 / 4.0, 1.0, 0.0, 2.0 * PI, p.seam, 0.9);
            }
            cv.line(cx - r, cy, cx + r, cy, 1.0, p.seam, 0.8);
            cv.line(cx, cy - r, cx, cy + r, 1.0, p.seam, 0.8);
            cv.line(cx, cy, cx + sweep.cos() * r, cy + sweep.sin() * r, 2.0, c, 1.0);
            // muc tieu: sang len khi vach quet di qua roi tat dan
            for i in 0..9 {
                let (ba, br) = (hash(i, 21) * 2.0 * PI, (0.25 + hash(i, 22) * 0.7) * r);
                let mut da = sweep - ba;
                while da < 0.0 {
                    da += 2.0 * PI;
                }
                let k = (1.0 - da / (2.0 * PI)).powi(3);
                cv.circle(cx + ba.cos() * br, cy + ba.sin() * br, 2.6, if i % 4 == 0 { p.accent } else { c }, 0.15 + k * 0.85);
            }
        }
        "embers" => {
            let (fw, fh) = (w.w.max(1) as f32, w.h.max(1) as f32);
            for y in y0..y1 {
                let ry = (y - w.y) as f32 / fh;
                let glow = mix(p.bg, wcolor(w, p.hot), (ry - 0.55).max(0.0) * 0.55);
                for x in x0..x1 {
                    cv.put(x, y, glow);
                }
            }
            for i in 0..110 {
                let sp = 0.08 + hash(i, 31) * 0.16;
                let ph = (t * sp + hash(i, 32)) % 1.0; // 0 day -> 1 dinh
                let px = w.x as f32 + hash(i, 33) * fw + (t * (0.6 + hash(i, 34)) + i as f32).sin() * 10.0 * ph;
                let py = w.y as f32 + fh * (1.0 - ph);
                let fade = (1.0 - ph).powf(1.3);
                let c = mix(wcolor(w, p.hot), p.warm, hash(i, 35));
                let rr = 0.8 + hash(i, 36) * 1.6;
                cv.circle(px, py, rr * 2.4, c, fade * 0.18);
                cv.circle(px, py, rr, mix(c, [255, 255, 255], 0.3), fade);
            }
        }
        "matrix" => {
            let c = wcolor(w, [0x3D, 0xDC, 0x84]);
            let dark = mix(p.bg, c, 0.04);
            for y in y0..y1 {
                for x in x0..x1 {
                    cv.put(x, y, dark);
                }
            }
            // o chu 8x12, "ky tu" = luoi 3x5 khoi 2x2 doi hinh theo thoi gian
            let (cw, ch) = (8, 12);
            for col in 0..(w.w / cw + 1) {
                let sx = w.x + col * cw;
                // 2 dong roi / cot, lech pha
                for lane in 0..2 {
                    let speed = 45.0 + hash(col, 7 + lane) * 95.0;
                    let trail = 70.0 + hash(col, 3 + lane) * 150.0;
                    let span = w.h as f32 + trail + 60.0;
                    let head = (t * speed + hash(col, 11 + lane) * span) % span;
                    for row in 0..(w.h / ch + 1) {
                        let cy = (row * ch) as f32;
                        let dist = head - cy;
                        if dist < 0.0 || dist > trail {
                            continue;
                        }
                        let k = (1.0 - dist / trail).powf(1.4);
                        let lead = dist < ch as f32;
                        let gc = if lead { mix(c, [255, 255, 255], 0.75) } else { c };
                        let seed = row * 131 + col * 17 + (t * (1.5 + hash(col, row) * 5.0)) as i32;
                        for gy in 0..5 {
                            for gx in 0..3 {
                                if hash(seed, gy * 3 + gx) > 0.42 {
                                    cv.rect(sx + 1 + gx * 2, w.y + row * ch + 1 + gy * 2, 2, 2, gc, if lead { 1.0 } else { 0.12 + 0.7 * k });
                                }
                            }
                        }
                    }
                }
            }
        }
        "stars" => {
            for y in y0..y1 {
                for x in x0..x1 {
                    cv.put(x, y, p.bg);
                }
            }
            let (cx, cy) = (w.x as f32 + w.w as f32 / 2.0, w.y as f32 + w.h as f32 / 2.0);
            let c = wcolor(w, p.text);
            let ext = w.w.max(w.h) as f32 * 0.5;
            for i in 0..320 {
                // vi tri goc ngau nhien trong mat phang, bay ve phia nguoi xem
                let (ux, uy) = (hash(i, 1) * 2.0 - 1.0, hash(i, 4) * 2.0 - 1.0);
                let sp = 0.18 + hash(i, 2) * 0.3;
                let z = 1.0 - ((t * sp + hash(i, 3)) % 1.0); // 1 xa -> 0 gan
                let zz = z.max(0.03);
                let (sx, sy) = (cx + ux / zz * ext * 0.35, cy + uy / zz * ext * 0.35);
                if sx < x0 as f32 || sy < y0 as f32 || sx >= x1 as f32 || sy >= y1 as f32 {
                    continue;
                }
                let k = (1.0 - z).clamp(0.0, 1.0);
                let tint = if i % 11 == 0 {
                    p.accent
                } else if i % 7 == 0 {
                    p.cool
                } else {
                    c
                };
                // vet keo: vi tri cach day 1 chut thoi gian
                let zp = (z + 0.03 * (0.5 + k)).max(0.03);
                let (px0, py0) = (cx + ux / zp * ext * 0.35, cy + uy / zp * ext * 0.35);
                if k < 0.25 {
                    cv.blend(sx as i32, sy as i32, tint, 0.35 + k * 2.0);
                } else {
                    cv.line(px0, py0, sx, sy, 0.8 + k * 1.8, tint, (0.3 + k).min(1.0));
                }
            }
        }
        "fire" => {
            let base = wcolor(w, p.hot);
            let hot = mix(p.warm, [255, 255, 255], 0.2);
            let (fw, fh) = (w.w.max(1) as f32, w.h.max(1) as f32);
            for y in y0..y1 {
                let ry = (y - w.y) as f32 / fh; // 0 tren -> 1 duoi
                for x in x0..x1 {
                    let rx = (x - w.x) as f32 / fw;
                    // nhieu keo dai theo chieu doc + bop meo ngang -> luoi lua boc len
                    let ny = ry * 3.2 + t * 2.4;
                    let warp = (vnoise(rx * 3.0, ry * 2.0 + t * 1.3) - 0.5) * 1.6;
                    let nx = rx * 9.0 + warp;
                    let n = vnoise(nx, ny) * 0.5 + vnoise(nx * 2.0, ny * 2.0) * 0.3 + vnoise(nx * 4.1, ny * 4.1) * 0.2;
                    let up = 1.0 - ry; // 0 day -> 1 dinh
                    let heat = (n * 1.5 - up * 1.25 + 0.12).clamp(0.0, 1.0);
                    let c = if heat < 0.35 {
                        mix(p.bg, base, heat / 0.35)
                    } else if heat < 0.7 {
                        mix(base, p.warm, (heat - 0.35) / 0.35)
                    } else {
                        mix(p.warm, hot, (heat - 0.7) / 0.3)
                    };
                    cv.put(x, y, c);
                }
            }
        }
        _ => {
            // plasma: tron 3 mau cua bo mau
            let (a, b, c) = (p.accent, p.cool, p.bg);
            for y in y0..y1 {
                for x in x0..x1 {
                    let (fx, fy) = (x as f32 / 40.0, y as f32 / 40.0);
                    let v =
                        (fx + t).sin() + (fy * 1.3 - t * 0.7).sin() + ((fx + fy) * 0.7 + t * 0.5).sin() + ((fx * fx + fy * fy).sqrt() * 1.4 - t * 1.2).sin();
                    let k = (v / 4.0 + 1.0) / 2.0; // 0..1
                    let col = if k < 0.5 { mix(c, b, k * 2.0) } else { mix(b, a, (k - 0.5) * 2.0) };
                    cv.put(x, y, mix(c, col, 0.85));
                }
            }
        }
    }
}

// ------------------------------------------------------------ mau san --
// Man tan chi ~3.5" (320x240): moi mau toi da ~5 o, so chinh >= 60px,
// nhan >= 14px, sat vien de tan dung dien tich.
pub const PRESETS: [(&str, &str); 26] = [
    ("neon", "Neon đôi"),
    ("hero", "Số lớn"),
    ("system", "Lưới 6 ô"),
    ("dual", "Nửa vòng lớn"),
    ("dials", "Đồng hồ tốc độ"),
    ("rings", "Vòng đôi"),
    ("hud", "HUD chiến đấu"),
    ("single", "CPU lớn"),
    ("panel", "Bảng 3 dòng"),
    ("graphs", "Đồ thị"),
    ("aurora", "Cực quang"),
    ("analog", "Đồng hồ kim"),
    ("radar", "Radar"),
    ("embers", "Tàn lửa"),
    ("matrix", "Ma trận"),
    ("clock", "Giờ lớn"),
    ("cooling", "Tản nước"),
    ("sidebar", "Vòng + cột"),
    ("twin", "Hai số lớn"),
    ("split", "Chia đôi"),
    ("space", "Không gian"),
    ("nebula", "Tinh vân"),
    ("galaxy", "Thiên hà"),
    ("bars", "Bốn thanh"),
    ("logo", "Logo AORUS"),
    ("media", "Ảnh / GIF"),
];

fn wd(kind: &str, x: i32, y: i32, w: i32, h: i32, src: &str) -> Widget {
    Widget { kind: kind.into(), x, y, w, h, src: src.into(), ..Default::default() }
}

fn ws(mut w: Widget, style: &str) -> Widget {
    w.style = style.into();
    w
}

pub fn preset(name: &str) -> Vec<Widget> {
    let full = |st: &str| ws(wd("fx", 0, 0, 320, 240, ""), st);
    let deco = |st: &str, x, y, w, h| ws(wd("deco", x, y, w, h, ""), st);
    match name {
        "neon" => vec![
            full("gradient"),
            ws(wd("gauge", 2, 2, 156, 156, "cpu_t"), "neon"),
            ws(wd("gauge", 162, 2, 156, 156, "gpu_t"), "neon"),
            ws(wd("bar", 12, 176, 138, 54, "cpu_l"), "grad"),
            ws(wd("bar", 170, 176, 138, 54, "gpu_l"), "grad"),
        ],
        "hero" => vec![
            full("gradient"),
            deco("corners", 2, 2, 316, 236),
            ws(wd("value", 12, 8, 296, 164, "cpu_t"), "big"),
            deco("line", 20, 172, 280, 8),
            ws(wd("value", 22, 180, 128, 54, "gpu_t"), "label"),
            ws(wd("value", 178, 180, 124, 54, "cpu_l"), "label"),
        ],
        // luoi 6 o phang to mau (bo cuc kieu "6 grid" pho bien tren man phu 3.5")
        "system" => {
            let srcs = ["cpu_t", "gpu_t", "disk_t", "cpu_l", "gpu_l", "ram_l"];
            srcs.iter()
                .enumerate()
                .map(|(i, s)| {
                    let (c, r) = (i as i32 % 3, i as i32 / 3);
                    ws(wd("value", 2 + c * 106, 2 + r * 119, 104, 117, s), "tile")
                })
                .collect()
        }
        "dual" => vec![
            deco("grid", 0, 0, 320, 240),
            ws(wd("gauge", 10, 2, 300, 168, "cpu_t"), "half"),
            deco("line", 12, 170, 296, 8),
            ws(wd("value", 14, 180, 140, 56, "gpu_t"), "label"),
            ws(wd("value", 170, 180, 140, 56, "cpu_l"), "label"),
        ],
        "dials" => vec![
            ws(wd("gauge", 2, 2, 156, 156, "cpu_t"), "dial"),
            ws(wd("gauge", 162, 2, 156, 156, "gpu_t"), "dial"),
            ws(wd("bar", 12, 176, 138, 54, "cpu_l"), "solid"),
            ws(wd("bar", 170, 176, 138, 54, "gpu_l"), "solid"),
        ],
        "rings" => vec![
            deco("grid", 0, 0, 320, 240),
            ws(wd("gauge", 2, 2, 156, 156, "cpu_t"), "dual"),
            ws(wd("gauge", 162, 2, 156, 156, "gpu_t"), "dual"),
            ws(wd("bar", 12, 176, 296, 54, "ram_l"), "seg"),
        ],
        "hud" => vec![
            deco("grid", 0, 0, 320, 240),
            ws(wd("value", 4, 4, 154, 124, "cpu_t"), "hud"),
            ws(wd("value", 162, 4, 154, 124, "gpu_t"), "hud"),
            ws(wd("value", 4, 134, 100, 102, "cpu_l"), "hud"),
            ws(wd("value", 110, 134, 100, 102, "gpu_l"), "hud"),
            ws(wd("value", 216, 134, 100, 102, "ram_l"), "hud"),
            deco("scan", 0, 0, 320, 240),
        ],
        "single" => vec![
            wd("panel", 0, 0, 320, 240, ""),
            ws(wd("gauge", 42, 4, 236, 236, "cpu_t"), "seg"),
            wd("value", 8, 176, 80, 58, "cpu_l"),
            wd("value", 236, 176, 80, 58, "cpu_clk"),
        ],
        "panel" => {
            let mut v = vec![wd("panel", 0, 0, 320, 240, "")];
            for (i, (s, b)) in [("cpu_t", "cpu_l"), ("gpu_t", "gpu_l"), ("disk_t", "pump")].iter().enumerate() {
                let y = 8 + i as i32 * 78;
                v.push(wd("value", 12, y, 118, 70, s));
                v.push(wd("bar", 140, y + 10, 168, 54, b));
            }
            v
        }
        "graphs" => vec![wd("panel", 0, 0, 320, 240, ""), wd("graph", 12, 8, 296, 108, "cpu_t"), wd("graph", 12, 124, 296, 108, "gpu_t")],
        "aurora" => vec![
            full("aurora"),
            ws(wd("clock", 8, 8, 304, 104, ""), "hms"),
            wd("date", 8, 112, 304, 30, ""),
            ws(wd("value", 14, 150, 140, 86, "cpu_t"), "big"),
            ws(wd("value", 166, 150, 140, 86, "gpu_t"), "big"),
        ],
        "analog" => vec![
            wd("panel", 0, 0, 320, 240, ""),
            ws(wd("clock", 4, 4, 232, 232, ""), "analog"),
            wd("date", 238, 8, 80, 24, ""),
            ws(wd("value", 238, 38, 80, 96, "cpu_t"), "big"),
            ws(wd("value", 238, 138, 80, 96, "gpu_t"), "big"),
        ],
        "radar" => vec![
            full("radar"),
            ws(wd("value", 2, 2, 118, 92, "cpu_t"), "hud"),
            ws(wd("value", 200, 2, 118, 92, "gpu_t"), "hud"),
            wd("clock", 6, 188, 124, 48, ""),
            wd("date", 194, 198, 120, 30, ""),
        ],
        "embers" => vec![
            full("embers"),
            ws(wd("gauge", 56, 0, 208, 208, "cpu_t"), "neon"),
            ws(wd("value", 8, 182, 100, 54, "gpu_t"), "label"),
            ws(wd("value", 214, 182, 100, 54, "cpu_l"), "label"),
        ],
        "matrix" => vec![
            full("matrix"),
            wd("panel", 4, 34, 312, 172, ""),
            ws(wd("gauge", 12, 42, 146, 156, "cpu_t"), "ring"),
            ws(wd("gauge", 162, 42, 146, 156, "gpu_t"), "ring"),
        ],
        // gio to chiem nua tren, 3 so lieu ben duoi (man cho / luc khong choi game)
        "clock" => vec![
            wd("panel", 0, 0, 320, 240, ""),
            ws(wd("clock", 4, 2, 312, 118, ""), "hm"),
            wd("date", 4, 120, 312, 30, ""),
            deco("line", 16, 154, 288, 8),
            ws(wd("value", 6, 166, 100, 70, "cpu_t"), "label"),
            ws(wd("value", 110, 166, 100, 70, "gpu_t"), "label"),
            ws(wd("value", 214, 166, 100, 70, "ram_l"), "label"),
        ],
        // man cua tan nuoc: nhiet CPU + vong quay bom va quat
        "cooling" => vec![
            deco("hex", 0, 0, 320, 240),
            ws(wd("gauge", 10, 2, 300, 164, "cpu_t"), "half"),
            deco("line", 12, 166, 296, 8),
            ws(wd("value", 8, 176, 148, 60, "pump"), "label"),
            ws(wd("value", 164, 176, 148, 60, "fan_sys"), "label"),
        ],
        // vong lon ben trai, cot 3 so lieu ben phai
        "sidebar" => vec![
            wd("panel", 0, 0, 320, 240, ""),
            ws(wd("gauge", 2, 22, 196, 196, "cpu_t"), "arc"),
            ws(wd("value", 204, 4, 112, 74, "gpu_t"), "label"),
            ws(wd("value", 204, 82, 112, 74, "cpu_l"), "label"),
            ws(wd("value", 204, 160, 112, 76, "ram_l"), "label"),
        ],
        // hai so rat to chong len nhau, khong trang tri
        "twin" => vec![
            Widget { nsz: 122, ..ws(wd("value", 4, 2, 312, 112, "cpu_t"), "big") },
            deco("line", 24, 116, 272, 8),
            Widget { nsz: 122, ..ws(wd("value", 4, 124, 312, 112, "gpu_t"), "big") },
        ],
        // hai o cao: CPU | GPU, moi o co thanh tai ben duoi
        "split" => vec![
            ws(wd("value", 2, 2, 156, 236, "cpu_t"), "tile"),
            ws(wd("value", 162, 2, 156, 236, "gpu_t"), "tile"),
            ws(wd("bar", 12, 184, 136, 46, "cpu_l"), "seg"),
            ws(wd("bar", 172, 184, 136, 46, "gpu_l"), "seg"),
        ],
        "space" => vec![
            full("stars"),
            wd("panel", 2, 2, 154, 154, ""),
            wd("panel", 164, 2, 154, 154, ""),
            wd("panel", 2, 162, 316, 76, ""),
            ws(wd("gauge", 6, 6, 146, 146, "cpu_t"), "ring"),
            ws(wd("gauge", 168, 6, 146, 146, "gpu_t"), "ring"),
            ws(wd("bar", 12, 172, 140, 58, "cpu_l"), "seg"),
            ws(wd("bar", 168, 172, 140, 58, "gpu_l"), "seg"),
        ],
        // so CPU lon giua may tinh van, 2 so phu tren tam mo ben duoi
        "nebula" => vec![
            full("nebula"),
            ws(wd("value", 8, 4, 304, 150, "cpu_t"), "big"),
            wd("panel", 2, 162, 316, 76, ""),
            ws(wd("value", 14, 166, 140, 68, "gpu_t"), "label"),
            ws(wd("value", 170, 166, 140, 68, "ram_l"), "label"),
        ],
        // thien ha o giua de lo, 4 o so lieu o 4 goc
        "galaxy" => vec![
            full("galaxy"),
            ws(wd("value", 2, 2, 112, 92, "cpu_t"), "hud"),
            ws(wd("value", 206, 2, 112, 92, "gpu_t"), "hud"),
            ws(wd("value", 2, 146, 112, 92, "cpu_l"), "hud"),
            ws(wd("value", 206, 146, 112, 92, "gpu_l"), "hud"),
        ],
        // 4 thanh ngang: tai CPU, GPU, RAM, VRAM
        "bars" => {
            let mut v = vec![wd("panel", 0, 0, 320, 240, "")];
            for (i, s) in ["cpu_l", "gpu_l", "ram_l", "vram"].iter().enumerate() {
                v.push(ws(wd("bar", 10, 6 + i as i32 * 58, 300, 52, s), "seg"));
            }
            v
        }
        // logo AORUS cach dieu (tu ve) o tren, 3 so lieu ben duoi
        "logo" => vec![
            deco("grid", 0, 0, 320, 240),
            deco("corners", 2, 2, 316, 236),
            deco("brand", 6, 8, 308, 134),
            deco("line", 16, 144, 288, 8),
            ws(wd("value", 8, 156, 100, 78, "cpu_t"), "label"),
            ws(wd("value", 112, 156, 100, 78, "gpu_t"), "label"),
            ws(wd("value", 216, 156, 96, 78, "cpu_l"), "label"),
        ],
        "media" => vec![
            wd("media", 0, 0, 320, 240, ""),
            wd("panel", 0, 168, 320, 72, ""),
            wd("value", 12, 174, 104, 60, "cpu_t"),
            wd("value", 122, 174, 104, 60, "gpu_t"),
            wd("clock", 230, 184, 82, 44, ""),
        ],
        _ => vec![
            wd("panel", 0, 0, 320, 240, ""),
            wd("gauge", 2, 2, 156, 156, "cpu_t"),
            wd("gauge", 162, 2, 156, 156, "gpu_t"),
            wd("bar", 12, 176, 138, 54, "cpu_l"),
            wd("bar", 170, 176, 138, 54, "gpu_l"),
        ],
    }
}

/// Ve ca khung. `media_for(i)`: khung anh hien tai cho widget thu i (neu la media).
pub fn render<'a>(ws: &[Widget], pal: &str, d: &Data, brightness: i32, media_for: impl Fn(usize) -> Option<&'a [u8]>) -> Canvas {
    let p = palette(pal);
    let mut cv = Canvas::new(p.bg);
    for (i, w) in ws.iter().enumerate() {
        if w.rot.rem_euclid(360) == 0 {
            draw_widget(&mut cv, &p, w, d, media_for(i));
        } else {
            draw_rotated(&mut cv, &p, w, d, media_for(i));
        }
    }
    cv.finish(brightness);
    cv
}

/// Ve 1 thanh phan da xoay: ve tren nen den va nen trang de suy ra do phu tung diem,
/// roi xoay quanh tam o (lay mau song tuyen) va tron vao khung hien tai.
fn draw_rotated(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, media: Option<&[u8]>) {
    let mut kb = Canvas::new([0, 0, 0]);
    let mut kw = Canvas::new([255, 255, 255]);
    draw_widget(&mut kb, p, w, d, media);
    draw_widget(&mut kw, p, w, d, media);
    let (cx, cy) = (w.x as f32 + w.w as f32 / 2.0, w.y as f32 + w.h as f32 / 2.0);
    let a = (w.rot.rem_euclid(360) as f32).to_radians();
    let (ca, sa) = (a.cos(), a.sin());
    let rad = ((w.w * w.w + w.h * w.h) as f32).sqrt() / 2.0 + 2.0;
    // lay mau 1 diem nguon (x, y nguyen): (mau da nhan do phu, do phu)
    let at = |x: i32, y: i32| -> ([f32; 3], f32) {
        if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
            return ([0.0; 3], 0.0);
        }
        let i = (y as usize * W + x as usize) * 3;
        let mut al = 0.0;
        let mut c = [0f32; 3];
        for k in 0..3 {
            c[k] = kb.px[i + k] as f32;
            al += 1.0 - (kw.px[i + k] as f32 - c[k]) / 255.0;
        }
        (c, (al / 3.0).clamp(0.0, 1.0))
    };
    for y in ((cy - rad).floor() as i32).max(0)..((cy + rad).ceil() as i32).min(H as i32) {
        for x in ((cx - rad).floor() as i32).max(0)..((cx + rad).ceil() as i32).min(W as i32) {
            // diem dich -> diem nguon (xoay nguoc)
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let sx = dx * ca + dy * sa + cx - 0.5;
            let sy = -dx * sa + dy * ca + cy - 0.5;
            if sx < w.x as f32 - 1.0 || sy < w.y as f32 - 1.0 || sx > (w.x + w.w) as f32 || sy > (w.y + w.h) as f32 {
                continue;
            }
            let (x0, y0) = (sx.floor() as i32, sy.floor() as i32);
            let (fx, fy) = (sx - x0 as f32, sy - y0 as f32);
            let mut c = [0f32; 3];
            let mut al = 0.0;
            for (ox, oy, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
                let (pc, pa) = at(x0 + ox, y0 + oy);
                for j in 0..3 {
                    c[j] += pc[j] * k;
                }
                al += pa * k;
            }
            if al <= 0.004 {
                continue;
            }
            let i = (y as usize * W + x as usize) * 3;
            for j in 0..3 {
                let dst = cv.px[i + j] as f32;
                cv.px[i + j] = (dst * (1.0 - al) + c[j]).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

// ------------------------------------------------------- kieu nang cao --
impl Canvas {
    /// Cung tron, mau theo vi tri doc cung (`col(k)`, k = 0..1 tu a0 toi a1)
    #[allow(clippy::too_many_arguments)]
    pub fn arc_with(&mut self, cx: f32, cy: f32, r: f32, thick: f32, a0: f32, a1: f32, col: impl Fn(f32) -> C3, a: f32) {
        let (ri, ro) = (r - thick / 2.0, r + thick / 2.0);
        let x0 = (cx - ro - 1.0).floor() as i32;
        let y0 = (cy - ro - 1.0).floor() as i32;
        let n = (ro * 2.0 + 3.0) as i32;
        let span = (a1 - a0).max(1e-4);
        for y in y0..y0 + n {
            for x in x0..x0 + n {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let d = (dx * dx + dy * dy).sqrt();
                let cov = (d - ri + 0.5).clamp(0.0, 1.0) * (ro - d + 0.5).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let mut ang = dy.atan2(dx);
                while ang < a0 {
                    ang += 2.0 * PI;
                }
                let k = (ang - a0) / span;
                if k > 1.0 {
                    continue;
                }
                self.blend(x, y, col(k), cov * a);
            }
        }
    }
}

/// Mau tren thang do cua nguon `s` tai ti le k (0..1): mat -> am -> nong
fn scale_col(p: &Palette, s: &Src, k: f32) -> C3 {
    let (w, h) = ((s.warn / s.max).min(1.0), (s.hot / s.max).min(1.0));
    if k < w {
        mix(p.cool, p.warm, (k / w).powi(4) * 0.6)
    } else if k < h {
        mix(mix(p.cool, p.warm, 0.6), p.warm, (k - w) / (h - w).max(0.01))
    } else {
        mix(p.warm, p.hot, ((k - h) / (1.0 - h).max(0.01) * 2.0).min(1.0))
    }
}

/// Nguon phu mac dinh: nhiet -> tai tuong ung
fn pair_of(src: &str) -> &'static str {
    match src {
        "gpu_t" => "gpu_l",
        "ram_t" => "ram_l",
        "cpu_l" => "cpu_t",
        "gpu_l" => "gpu_t",
        _ => "cpu_l",
    }
}

#[allow(clippy::too_many_arguments)]
fn value(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str, x: f32, y: f32, ww: f32, hh: f32) {
    let s = wsrc(w);
    let v = d.get(&w.src);
    let col = wcolor(w, level_color(p, &s, v));
    let label = wlabel(w, s.label);
    let num = fmt(v, s.dec);
    match st {
        "big" => {
            let ls = (hh * 0.17).max(8.0) * lk(w);
            cv.text_fit(label, x, y, ww, ls, lcol(w, p.accent), true, 1);
            let ns = (hh - ls * 1.6) * nk(w);
            let us = ns * 0.3;
            let uw = cv.text_w(s.unit, us, false);
            let mut size = ns;
            let nw0 = cv.text_w(&num, size, true);
            if nw0 + uw + 4.0 > ww {
                size *= (ww - uw - 4.0) / nw0.max(1.0);
            }
            let nw = cv.text_w(&num, size, true);
            let nx = x + (ww - nw - uw - 4.0) / 2.0;
            let ny = y + ls * 1.4 + (ns - size) / 2.0;
            cv.text(&num, size, nx, ny, ncol(w, p.text), true);
            cv.text(s.unit, us, nx + nw + 4.0, ny, col, false);
            cv.rect((x + ww / 2.0 - ww * 0.12) as i32, (y + hh - 3.0) as i32, (ww * 0.24) as i32, 2, col, 1.0);
        }
        "tile" => {
            // o phang to mau theo muc nhiet / tai, so trang to giua
            cv.rect(w.x, w.y, w.w, w.h, mix(p.bg, col, 0.3), 1.0);
            cv.rect(w.x, w.y, w.w, 3, col, 1.0);
            let pad = (ww.min(hh) * 0.08).max(6.0);
            let ls = (hh * 0.16).clamp(12.0, 22.0) * lk(w);
            cv.text(label, ls, x + pad, y + pad, lcol(w, p.text), true);
            let uw = cv.text_w(s.unit, ls, true);
            cv.text(s.unit, ls, x + ww - pad - uw, y + pad, mix(col, p.text, 0.35), true);
            let top = y + pad + ls * 1.2;
            let (ty, th) = kbox(top, y + hh - pad * 0.6 - top, nk(w));
            cv.text_fit(&num, x + pad, ty, ww - pad * 2.0, th, ncol(w, p.text), true, 1);
        }
        "hud" => {
            let l = (ww.min(hh) * 0.22).clamp(6.0, 18.0) as i32;
            let (x0, y0, x1, y1) = (w.x, w.y, w.x + w.w - 2, w.y + w.h - 2);
            for (cx, cy, sx, sy) in [(x0, y0, 1, 1), (x1, y0, -1, 1), (x0, y1, 1, -1), (x1, y1, -1, -1)] {
                cv.rect(if sx > 0 { cx } else { cx - l + 2 }, cy, l, 2, p.accent, 1.0);
                cv.rect(cx, if sy > 0 { cy } else { cy - l + 2 }, 2, l, p.accent, 1.0);
            }
            let pad = (ww.min(hh) * 0.1).max(5.0);
            let ls = (hh * 0.2).max(8.0) * lk(w);
            cv.text(label, ls, x + pad, y + pad, lcol(w, p.muted), true);
            cv.rect((x + pad) as i32, (y + pad + ls * 1.05) as i32, 3, 3, col, 1.0);
            let top = y + pad + ls * 1.3;
            let ns = ((y + hh - pad) - top) * nk(w);
            let us = ns * 0.32;
            let uw = cv.text_w(s.unit, us, false);
            let sz = cv.text_fit(&num, x + pad, top, ww - pad * 2.0 - uw - 4.0, ns, ncol(w, p.text), true, 0);
            let nw = cv.text_w(&num, sz, true);
            cv.text(s.unit, us, x + pad + nw + 3.0, top + (ns - sz) / 2.0, col, false);
        }
        _ => {
            let ls = (hh * 0.26).max(8.0) * lk(w);
            cv.text(label, ls, x, y, lcol(w, p.accent), true);
            if !label.is_empty() {
                cv.rect(w.x, (y + ls * 1.02) as i32, (ww * 0.18) as i32, 2, col, 1.0);
            }
            let top = y + ls * 1.25;
            let ns = (hh - ls * 1.25) * 0.98 * nk(w);
            let us = ns * 0.36;
            let uw = cv.text_w(s.unit, us, false);
            let sz = cv.text_fit(&num, x, top, ww - uw - 4.0, ns, ncol(w, p.text), true, 0);
            let nw = cv.text_w(&num, sz, true);
            cv.text(s.unit, us, x + nw + 3.0, top + (ns - sz) / 2.0 + sz * 0.02, col, false);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn gauge2(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str, x: f32, y: f32, ww: f32, hh: f32) {
    let s = wsrc(w);
    let v = d.get(&w.src);
    let col = wcolor(w, level_color(p, &s, v));
    let f = v.map(|v| (v / s.max).clamp(0.0, 1.0)).unwrap_or(0.0);
    let label = wlabel(w, s.label);
    let num = fmt(v, s.dec);
    let r = ww.min(hh) / 2.0 - 1.0;
    let (cx, cy) = (x + ww / 2.0, y + hh / 2.0);
    let center_num = |cv: &mut Canvas, ns: f32, ny: f32, ncol: C3, ucol: C3| {
        let us = ns * 0.32;
        let nw = cv.text_w(&num, ns, true);
        let uw = cv.text_w(s.unit, us, false);
        let nx = cx - (nw + 3.0 + uw) / 2.0;
        cv.text(&num, ns, nx, ny, ncol, true);
        cv.text(s.unit, us, nx + nw + 3.0, ny, ucol, false);
    };
    match st {
        "neon" => {
            let (a0, sweep) = (0.75 * PI, 1.5 * PI);
            let th = (r * 0.15).max(4.0);
            let rr = r - th * 1.2;
            let grad = |k: f32| if w.color.len() >= 6 { col } else { scale_col(p, &s, k * f) };
            cv.arc(cx, cy, rr, th, a0, a0 + sweep, p.track, 1.0);
            if f > 0.0 {
                // quang sang 2 lop + loi sang
                cv.arc_with(cx, cy, rr, th * 2.6, a0, a0 + sweep * f, grad, 0.10);
                cv.arc_with(cx, cy, rr, th * 1.6, a0, a0 + sweep * f, grad, 0.22);
                cv.arc_with(cx, cy, rr, th, a0, a0 + sweep * f, grad, 1.0);
                cv.arc_with(cx, cy, rr, th * 0.3, a0, a0 + sweep * f, |_| [255, 255, 255], 0.35);
                let ae = a0 + sweep * f;
                cv.circle(cx + ae.cos() * rr, cy + ae.sin() * rr, th * 0.75, scale_col(p, &s, f), 0.35);
                cv.circle(cx + ae.cos() * rr, cy + ae.sin() * rr, th * 0.45, [255, 255, 255], 0.95);
            }
            cv.arc(cx, cy, rr - th * 1.6, 1.0, a0, a0 + sweep, p.seam, 0.8);
            let ns = r * 0.68 * nk(w);
            center_num(cv, ns, cy - ns * 0.55, ncol(w, p.text), col);
            cv.text_fit(label, cx - r * 0.45, cy + ns * 0.5, r * 0.9, r * 0.22 * lk(w), lcol(w, p.muted), true, 1);
        }
        "dial" => {
            let (a0, sweep) = (0.75 * PI, 1.5 * PI);
            cv.circle(cx, cy, r, p.panel, 0.9);
            cv.arc(cx, cy, r - 1.0, 2.0, 0.0, 2.0 * PI, p.seam, 1.0);
            // dai mau vung am / nong
            let band = (r * 0.06).max(2.0);
            let rb = r * 0.86;
            let (kw, kh) = ((s.warn / s.max).min(1.0), (s.hot / s.max).min(1.0));
            if kw < 1.0 {
                cv.arc(cx, cy, rb, band, a0 + sweep * kw, a0 + sweep * kh, p.warm, 0.9);
                cv.arc(cx, cy, rb, band, a0 + sweep * kh, a0 + sweep, p.hot, 0.9);
            }
            for i in 0..=50 {
                let a = a0 + sweep * i as f32 / 50.0;
                let major = i % 10 == 0;
                let (r0, r1) = (r * if major { 0.72 } else { 0.78 }, r * 0.82);
                cv.line(
                    cx + a.cos() * r0,
                    cy + a.sin() * r0,
                    cx + a.cos() * r1,
                    cy + a.sin() * r1,
                    if major { 2.0 } else { 1.0 },
                    if major { p.text } else { p.muted },
                    0.9,
                );
                if major {
                    let lv = s.max * i as f32 / 50.0;
                    let t = if s.dec > 0 { format!("{lv:.0}") } else { format!("{}", lv as i32) };
                    let ts = (r * 0.15).max(10.0) * lk(w);
                    let tw = cv.text_w(&t, ts, false);
                    let rt = r * 0.58;
                    cv.text(&t, ts, cx + a.cos() * rt - tw / 2.0, cy + a.sin() * rt - ts * 0.36, p.muted, false);
                }
            }
            // kim
            let an = a0 + sweep * f;
            cv.line(
                cx - an.cos() * r * 0.14,
                cy - an.sin() * r * 0.14,
                cx + an.cos() * r * 0.8,
                cy + an.sin() * r * 0.8,
                (r * 0.04).max(2.0),
                wcolor(w, p.accent),
                1.0,
            );
            cv.circle(cx, cy, (r * 0.09).max(3.0), p.seam, 1.0);
            cv.circle(cx, cy, (r * 0.05).max(2.0), wcolor(w, p.accent), 1.0);
            let ns = r * 0.4 * nk(w);
            center_num(cv, ns, cy + r * 0.16, ncol(w, p.text), col);
            cv.text_fit(label, cx - r * 0.3, cy + r * 0.6, r * 0.6, r * 0.18 * lk(w), lcol(w, p.accent), true, 1);
        }
        _ => {
            // vong doi: ngoai = nguon chinh, trong = nguon phu
            let k2 = if w.src2.is_empty() { pair_of(&w.src) } else { w.src2.as_str() };
            let s2 = src(k2);
            let v2 = d.get(k2);
            let f2 = v2.map(|v| (v / s2.max).clamp(0.0, 1.0)).unwrap_or(0.0);
            let c2 = level_color(p, &s2, v2);
            let th = (r * 0.11).max(3.0);
            let (r1, r2) = (r - th / 2.0 - 1.0, r - th * 2.1);
            let a0 = -0.5 * PI;
            cv.arc(cx, cy, r1, th, a0, a0 + 2.0 * PI, p.track, 1.0);
            cv.arc(cx, cy, r2, th * 0.7, a0, a0 + 2.0 * PI, p.track, 0.8);
            if f > 0.0 {
                cv.arc(cx, cy, r1, th * 1.8, a0, a0 + 2.0 * PI * f, col, 0.15);
                cv.arc(cx, cy, r1, th, a0, a0 + 2.0 * PI * f, col, 1.0);
            }
            if f2 > 0.0 {
                cv.arc(cx, cy, r2, th * 0.7, a0, a0 + 2.0 * PI * f2, mix(c2, p.text, 0.25), 0.9);
            }
            cv.text_fit(label, cx - r * 0.4, cy - r * 0.56, r * 0.8, r * 0.2 * lk(w), lcol(w, p.accent), true, 1);
            let ns = r * 0.56 * nk(w);
            center_num(cv, ns, cy - ns * 0.45, ncol(w, p.text), col);
            let sub = format!("{} {}{}", s2.label, fmt(v2, s2.dec), s2.unit);
            if !w.nolabel {
                cv.text_fit(&sub, cx - r * 0.5, cy + r * 0.3, r, r * 0.18 * lk(w), lcol(w, p.muted), true, 1);
            }
        }
    }
}

/// Trang tri: goc HUD, luoi, to ong, vach quet, vong xoay, duong ke
/// Logo that do nguoi dung dat tren may (khong nam trong repo): aorus_logo.svg canh RGBsync.exe
/// hoac trong thu muc cau hinh. Tra ve mat na do phu (0..255) da vua khung w x h, cache theo co.
fn user_logo(w: u32, h: u32) -> Option<Vec<u8>> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static TREE: OnceLock<Option<resvg::usvg::Tree>> = OnceLock::new();
    type Masks = Mutex<HashMap<(u32, u32), Vec<u8>>>;
    static SIZED: OnceLock<Masks> = OnceLock::new();
    let tree = TREE
        .get_or_init(|| {
            let mut cands = vec![crate::config::dir().join("aorus_logo.svg")];
            if let Ok(exe) = std::env::current_exe()
                && let Some(d) = exe.parent()
            {
                cands.insert(0, d.join("aorus_logo.svg"));
            }
            let data = cands.iter().find_map(|p| std::fs::read_to_string(p).ok())?;
            // nhieu file logo tai tren mang co width/height sai (am): bo di, chi giu viewBox
            let (head, rest) = data.split_at(data.find('>').unwrap_or(0));
            let mut head = head.to_string();
            for attr in [" width=\"", " height=\""] {
                if let Some(i) = head.find(attr) {
                    let j = head[i + attr.len()..].find('"').map(|j| i + attr.len() + j + 1).unwrap_or(head.len());
                    head.replace_range(i..j, "");
                }
            }
            let data = head + rest;
            resvg::usvg::Tree::from_str(&data, &resvg::usvg::Options::default()).ok()
        })
        .as_ref()?;
    let mut m = SIZED.get_or_init(Default::default).lock().ok()?;
    if let Some(v) = m.get(&(w, h)) {
        return Some(v.clone());
    }
    // canh theo net ve that (khung cua file logo tai ve thuong le lech), chua 4% le
    let bb = tree.root().abs_stroke_bounding_box();
    let (bw, bh) = (bb.width().max(1.0), bb.height().max(1.0));
    let s = (w as f32 * 0.96 / bw).min(h as f32 * 0.96 / bh);
    let (dx, dy) = ((w as f32 - bw * s) / 2.0 - bb.x() * s, (h as f32 - bh * s) / 2.0 - bb.y() * s);
    let mut pm = resvg::tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    resvg::render(tree, resvg::tiny_skia::Transform::from_row(s, 0.0, 0.0, s, dx, dy), &mut pm.as_mut());
    let mask: Vec<u8> = pm.data().as_chunks::<4>().0.iter().map(|p| p[3]).collect();
    if m.len() > 4 {
        m.clear();
    }
    m.insert((w, h), mask.clone());
    Some(mask)
}

/// Logo AORUS: dung file logo that tren may neu co (to mau nhan), khong thi ve bieu tuong canh xoe tu ve.
/// Ca hai co vet sang cheo luot qua moi ~4 giay.
fn brand(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data) {
    let c = wcolor(w, p.accent);
    if let Some(mask) = user_logo(w.w.max(1) as u32, w.h.max(1) as u32) {
        let ph = (d.t / 4.0).fract() * 3.0 - 1.0;
        let (ww, hh) = (w.w.max(1) as f32, w.h.max(1) as f32);
        for (i, a) in mask.iter().enumerate() {
            if *a == 0 {
                continue;
            }
            let (lx, ly) = ((i as i32 % w.w.max(1)) as f32, (i as i32 / w.w.max(1)) as f32);
            let u = (lx / ww - ly / hh * 0.25 - ph * 0.8 - 0.1).abs();
            let col = if u < 0.08 { mix(c, [255, 255, 255], (1.0 - u / 0.08) * 0.6) } else { c };
            cv.blend(w.x + lx as i32, w.y + ly as i32, col, *a as f32 / 255.0);
        }
        return;
    }
    let (x, y, ww, hh) = (w.x as f32, w.y as f32, w.w.max(20) as f32, w.h.max(20) as f32);
    // bieu tuong chiem ~62% chieu cao; toa do don vi: x -1..1, y -0.32..0.78
    let eh = hh * 0.62;
    let s = (eh / 1.1).min(ww / 2.1);
    let (cx, top) = (x + ww / 2.0, y + 0.32 * s + hh * 0.02);
    // vet sang cheo chay qua moi ~4 giay
    let ph = (d.t / 4.0).fract() * 3.0 - 1.0;
    let shine = |px: f32, py: f32, base: C3| {
        let u = ((px - cx) / s - (py - top) / s * 0.5 - ph * 1.4).abs();
        if u < 0.18 { mix(base, [255, 255, 255], (1.0 - u / 0.18) * 0.55) } else { base }
    };
    let feathers: [[(f32, f32); 4]; 3] = [
        [(0.11, 0.04), (1.00, -0.32), (0.90, -0.12), (0.13, 0.22)],
        [(0.13, 0.29), (0.84, 0.00), (0.75, 0.17), (0.15, 0.45)],
        [(0.15, 0.52), (0.64, 0.31), (0.55, 0.46), (0.17, 0.66)],
    ];
    let dim = mix(c, [0, 0, 0], 0.35);
    for (i, f) in feathers.iter().enumerate() {
        let base = if i == 0 { c } else { mix(c, dim, i as f32 * 0.5) };
        for side in [1.0f32, -1.0] {
            let pts: Vec<(f32, f32)> = f.iter().map(|&(u, v)| (cx + side * u * s, top + v * s)).collect();
            cv.poly_with(&pts, |px, py| shine(px, py, base), 1.0);
        }
    }
    // than giua: hinh thoi dai, vien sang
    let body = [(0.0, -0.20), (0.08, -0.02), (0.08, 0.56), (0.0, 0.78), (-0.08, 0.56), (-0.08, -0.02)];
    let pts: Vec<(f32, f32)> = body.iter().map(|&(u, v)| (cx + u * s, top + v * s)).collect();
    cv.poly_with(&pts, |px, py| shine(px, py, [236, 238, 242]), 1.0);
    let core = [(0.0, 0.10), (0.035, 0.20), (0.0, 0.42), (-0.035, 0.20)];
    let pts: Vec<(f32, f32)> = core.iter().map(|&(u, v)| (cx + u * s, top + v * s)).collect();
    cv.poly_with(&pts, |_, _| c, 1.0);
    // chu AORUS gian rong
    let ty = top + 0.84 * s;
    let th = (y + hh - ty).max(10.0);
    let size = th * 0.78;
    let txt = "AORUS";
    let gap = size * 0.32;
    let tw: f32 = txt.chars().map(|ch| cv.text_w(&ch.to_string(), size, true)).sum::<f32>() + gap * 4.0;
    let (size, gap, tw) = if tw > ww * 0.9 {
        let k = ww * 0.9 / tw;
        (size * k, gap * k, tw * k)
    } else {
        (size, gap, tw)
    };
    let mut tx = cx - tw / 2.0;
    let tyy = ty + (th - size) / 2.0 - size * 0.06;
    for ch in txt.chars() {
        let s = ch.to_string();
        tx += cv.text(&s, size, tx, tyy, p.text, true) + gap;
    }
    // vach vat hai ben chu
    let my = tyy + size * 0.36;
    let bar =
        |x0: f32, dir: f32| [(x0, my), (x0 + dir * size * 0.9, my), (x0 + dir * size * 1.05, my + size * 0.14), (x0 + dir * size * 0.15, my + size * 0.14)];
    let l = bar(cx - tw / 2.0 - size * 0.25, -1.0);
    let r = bar(cx + tw / 2.0 + size * 0.25 - gap * 0.0, 1.0);
    cv.poly_with(&l, |_, _| c, 0.9);
    cv.poly_with(&r, |_, _| c, 0.9);
}

fn deco(cv: &mut Canvas, p: &Palette, w: &Widget, d: &Data, st: &str) {
    let c = wcolor(w, p.accent);
    let (x0, y0, x1, y1) = (w.x, w.y, w.x + w.w, w.y + w.h);
    match st {
        "brand" => brand(cv, p, w, d),
        "grid" => {
            let mut x = x0;
            while x <= x1 {
                let major = (x - x0) % 64 == 0;
                cv.rect(x, y0, 1, w.h, if major { c } else { p.seam }, if major { 0.16 } else { 0.32 });
                x += 16;
            }
            let mut y = y0;
            while y <= y1 {
                let major = (y - y0) % 64 == 0;
                cv.rect(x0, y, w.w, 1, if major { c } else { p.seam }, if major { 0.16 } else { 0.32 });
                y += 16;
            }
            let mut x = x0;
            while x <= x1 {
                let mut y = y0;
                while y <= y1 {
                    cv.rect(x - 2, y, 5, 1, c, 0.55);
                    cv.rect(x, y - 2, 1, 5, c, 0.55);
                    y += 64;
                }
                x += 64;
            }
        }
        "hex" => {
            let r = 12.0f32;
            let (dx, dy) = (r * 3f32.sqrt(), r * 1.5);
            let mut row = 0;
            let mut cy = y0 as f32;
            while cy < y1 as f32 + r {
                let off = if row % 2 == 1 { dx / 2.0 } else { 0.0 };
                let mut cx = x0 as f32 + off;
                while cx < x1 as f32 + r {
                    let lit = hash(row, (cx as i32) / 7) > 0.93;
                    for k in 0..6 {
                        let a = PI / 6.0 + k as f32 * PI / 3.0;
                        let b = a + PI / 3.0;
                        let (ax, ay, bx, by) = (cx + a.cos() * r, cy + a.sin() * r, cx + b.cos() * r, cy + b.sin() * r);
                        if ax.min(bx) >= x0 as f32 && ax.max(bx) <= x1 as f32 && ay.min(by) >= y0 as f32 && ay.max(by) <= y1 as f32 {
                            cv.line(ax, ay, bx, by, 1.0, if lit { c } else { p.seam }, if lit { 0.5 } else { 0.4 });
                        }
                    }
                    cx += dx;
                }
                cy += dy;
                row += 1;
            }
        }
        "scan" => {
            // vach ngang CRT mo + 1 vach sang chay xuong
            let mut y = y0;
            while y < y1 {
                cv.rect(x0, y, w.w, 1, [0, 0, 0], 0.18);
                y += 3;
            }
            let pos = y0 as f32 + ((d.t * 45.0) % (w.h as f32 + 40.0)) - 20.0;
            for k in 0..24 {
                let yy = pos as i32 - k;
                cv.rect(x0, yy, w.w, 1, c, 0.22 * (1.0 - k as f32 / 24.0));
            }
            cv.rect(x0, pos as i32, w.w, 1, c, 0.6);
        }
        "spin" => {
            let r = w.w.min(w.h) as f32 / 2.0 - 2.0;
            let (cx, cy) = (w.x as f32 + w.w as f32 / 2.0, w.y as f32 + w.h as f32 / 2.0);
            let a = d.t * 0.6;
            for i in 0..12 {
                let b0 = a + i as f32 * PI / 6.0;
                cv.arc(cx, cy, r, 2.0, b0, b0 + PI / 10.0, c, if i % 3 == 0 { 0.9 } else { 0.35 });
            }
            let a2 = -d.t * 0.35;
            for i in 0..3 {
                let b0 = a2 + i as f32 * 2.0 * PI / 3.0;
                cv.arc(cx, cy, r - 6.0, 3.0, b0, b0 + PI / 2.2, p.cool, 0.55);
            }
            for i in 0..60 {
                let b = i as f32 / 60.0 * 2.0 * PI;
                let l = if i % 5 == 0 { 4.0 } else { 2.0 };
                let rr = r - 12.0;
                cv.line(cx + b.cos() * rr, cy + b.sin() * rr, cx + b.cos() * (rr - l), cy + b.sin() * (rr - l), 1.0, p.seam, 0.9);
            }
        }
        "line" => {
            let y = w.y + w.h / 2;
            cv.rect(x0, y, w.w, 1, p.seam, 1.0);
            cv.rect(x0, y - 1, (w.w / 5).max(6), 3, c, 1.0);
            cv.rect(x1 - 6, y - 1, 3, 3, c, 0.9);
            cv.rect(x1 - 12, y - 1, 3, 3, c, 0.5);
        }
        _ => {
            let l = (w.w.min(w.h) as f32 * 0.12).clamp(8.0, 26.0) as i32;
            let (a, b) = (x1 - 2, y1 - 2);
            for (cx, cy, sx, sy) in [(x0, y0, 1, 1), (a, y0, -1, 1), (x0, b, 1, -1), (a, b, -1, -1)] {
                cv.rect(if sx > 0 { cx } else { cx - l + 2 }, cy, l, 2, c, 1.0);
                cv.rect(cx, if sy > 0 { cy } else { cy - l + 2 }, 2, l, c, 1.0);
                cv.rect(cx + sx * 5, cy + sy * 5, 2, 2, c, 0.6);
            }
            // vach chia nho giua canh tren / duoi
            let mx = (x0 + x1) / 2;
            for k in -2..=2 {
                cv.rect(mx + k * 6, y0, 2, if k == 0 { 5 } else { 3 }, p.seam, 1.0);
                cv.rect(mx + k * 6, b - if k == 0 { 3 } else { 1 }, 2, if k == 0 { 5 } else { 3 }, p.seam, 1.0);
            }
        }
    }
}

// ------------------------------------------------------------ canh bao --
/// Nguon dang vuot nguong: (nhan, gia tri). Rong = binh thuong.
pub fn alerts(d: &Data, cpu_lim: f32, gpu_lim: f32) -> Vec<(&'static str, f32)> {
    let mut v = Vec::new();
    if let Some(t) = d.cpu_t.filter(|&t| t >= cpu_lim) {
        v.push(("CPU", t));
    }
    if let Some(t) = d.gpu_t.filter(|&t| t >= gpu_lim) {
        v.push(("GPU", t));
    }
    v
}

/// Ve de len khung: vien do tho nhip + dai bao o day man
pub fn draw_alert(cv: &mut Canvas, p: &Palette, hot: &[(&str, f32)], t: f32) {
    if hot.is_empty() {
        return;
    }
    let red = p.hot;
    let k = 0.55 + 0.45 * (t * 5.0).sin();
    for i in 0..8 {
        let a = k * (1.0 - i as f32 / 8.0).powi(2);
        let (x0, y0, x1, y1) = (i, i, W as i32 - 1 - i, H as i32 - 1 - i);
        cv.rect(x0, y0, x1 - x0 + 1, 1, red, a);
        cv.rect(x0, y1, x1 - x0 + 1, 1, red, a);
        cv.rect(x0, y0, 1, y1 - y0 + 1, red, a);
        cv.rect(x1, y0, 1, y1 - y0 + 1, red, a);
    }
    let bh = 34;
    let by = H as i32 - bh - 10;
    cv.plate(14, by, W as i32 - 28, bh, [20, 4, 4], 0.92, red, red);
    // tam giac canh bao
    let (tx, ty) = (34.0, by as f32 + bh as f32 / 2.0);
    for r in 0..14 {
        let y = ty - 9.0 + r as f32 * 1.3;
        let half = r as f32 * 0.62;
        cv.line(tx - half, y, tx + half, y, 1.4, red, k.max(0.6));
    }
    cv.rect(tx as i32 - 1, (ty - 4.0) as i32, 2, 6, [20, 4, 4], 1.0);
    cv.rect(tx as i32 - 1, (ty + 4.0) as i32, 2, 2, [20, 4, 4], 1.0);
    let s = hot.iter().map(|(n, v)| format!("{n} {:.0}°C", v)).collect::<Vec<_>>().join("   ");
    let msg = format!("{}  {s}", crate::i18n::tr("QUÁ NÓNG"));
    cv.text_fit(&msg, 52.0, by as f32 + 7.0, W as f32 - 80.0, bh as f32 - 14.0, [255, 235, 230], true, 1);
}
