//! Man hinh LCD tren block tan nuoc Thermalright (Frozen Warframe SE), USB HID 0416:5302, 320x240.
//! Giao thuc theo rejeb/linux-thermalright-lcd-control (Apache-2.0):
//! header 22 byte + RGB565 LE theo cot (trai->phai, duoi->tren), ghi HID tung goi 512 byte (+ report id 0).

use anyhow::{Context, Result, bail};
use hidapi::{HidApi, HidDevice};

pub const VID: u16 = 0x0416;
pub const PID: u16 = 0x5302;
pub const W: usize = 320;
pub const H: usize = 240;
const CHUNK: usize = 512;

pub struct Lcd {
    dev: HidDevice,
    /// true: header ghi (320, 240) nhu ma nguon; false: (240, 320) nhu ban bat goi tin
    pub wh_order: bool,
}

impl Lcd {
    pub fn open() -> Result<Self> {
        let api = HidApi::new().context("hidapi")?;
        let Some(info) = api.device_list().find(|d| d.vendor_id() == VID && d.product_id() == PID) else {
            bail!("{}", crate::i18n::tr("Không thấy màn hình tản nhiệt (USB 0416:5302)"));
        };
        let dev = info.open_device(&api).context("open LCD")?;
        Ok(Self { dev, wh_order: true })
    }

    fn header(&self, payload: u32) -> [u8; 22] {
        let (a, b) = if self.wh_order { (W as u16, H as u16) } else { (H as u16, W as u16) };
        let mut h = [0u8; 22];
        h[..4].copy_from_slice(&[0xDA, 0xDB, 0xDC, 0xDD]);
        for (i, v) in [2u16, 1, a, b, 2, 0].iter().enumerate() {
            h[4 + i * 2..6 + i * 2].copy_from_slice(&v.to_le_bytes());
        }
        h[16..20].copy_from_slice(&payload.to_le_bytes());
        h
    }

    /// `rgb`: W*H*3 byte, theo hang tu tren xuong.
    pub fn send_rgb(&self, rgb: &[u8]) -> Result<()> {
        if rgb.len() < W * H * 3 {
            bail!("frame size");
        }
        let mut frame = Vec::with_capacity(22 + W * H * 2);
        frame.extend_from_slice(&self.header((W * H * 2) as u32));
        for x in 0..W {
            for yy in 0..H {
                let v: u16 = if yy == H - 1 {
                    0
                } else {
                    let y = H - 1 - yy;
                    let p = &rgb[(y * W + x) * 3..];
                    ((p[0] as u16 & 0xF8) << 8) | ((p[1] as u16 & 0xFC) << 3) | (p[2] as u16 >> 3)
                };
                frame.extend_from_slice(&v.to_le_bytes());
            }
        }
        let mut buf = [0u8; CHUNK + 1];
        for c in frame.chunks(CHUNK) {
            buf[1..].fill(0);
            buf[1..1 + c.len()].copy_from_slice(c);
            self.dev.write(&buf).context("LCD write")?;
        }
        Ok(())
    }
}

// ------------------------------------------------------------ anh/GIF --
/// Anh / GIF nen: giai ma 1 lan, cache ban da co theo tung kich thuoc khung.
#[derive(Default)]
pub struct Media {
    path: String,
    frames: Vec<(image::RgbImage, u32)>,
    total_ms: u32,
    sized: std::collections::HashMap<(i32, i32, bool), Vec<Vec<u8>>>,
    pub err: String,
}

const MAX_FRAMES: usize = 240;

impl Media {
    fn load(&mut self, path: &str) {
        if self.path == path {
            return;
        }
        *self = Media { path: path.to_string(), ..Default::default() };
        if path.is_empty() {
            return;
        }
        match decode(path) {
            Ok(f) if !f.is_empty() => {
                self.total_ms = f.iter().map(|x| x.1).sum::<u32>().max(1);
                self.frames = f;
            }
            Ok(_) => self.err = crate::i18n::tr("Ảnh không có khung hình nào").into(),
            Err(e) => self.err = crate::i18n::tf("Không mở được ảnh: {}", &[&e]),
        }
    }

    pub fn animated(&self) -> bool {
        self.frames.len() > 1
    }

    /// Thoi gian khung hien tai (ms) - de canh nhip gui
    pub fn frame_delay(&self) -> u32 {
        self.frames.iter().map(|f| f.1).min().unwrap_or(100)
    }

    /// Khung hinh tai thoi diem `ms`, co ve w x h: `fit` = vua khung (khong cat, vien den), con lai phu kin (cat bot).
    pub fn frame(&mut self, ms: u64, w: i32, h: i32, fit: bool) -> Option<&[u8]> {
        if self.frames.is_empty() || w <= 0 || h <= 0 {
            return None;
        }
        let mut t = (ms % self.total_ms as u64) as u32;
        let mut idx = 0;
        for (i, f) in self.frames.iter().enumerate() {
            if t < f.1 {
                idx = i;
                break;
            }
            t -= f.1;
        }
        if !self.sized.contains_key(&(w, h, fit)) {
            if self.sized.len() > 3 {
                self.sized.clear();
            }
            let v = self.frames.iter().map(|(img, _)| if fit { contain(img, w as u32, h as u32) } else { cover(img, w as u32, h as u32) }).collect();
            self.sized.insert((w, h, fit), v);
        }
        self.sized.get(&(w, h, fit)).and_then(|v| v.get(idx)).map(|v| v.as_slice())
    }
}

fn cover(img: &image::RgbImage, w: u32, h: u32) -> Vec<u8> {
    let (iw, ih) = img.dimensions();
    let s = (w as f32 / iw as f32).max(h as f32 / ih as f32);
    let (cw, ch) = (((w as f32 / s) as u32).clamp(1, iw), ((h as f32 / s) as u32).clamp(1, ih));
    let crop = image::imageops::crop_imm(img, (iw - cw) / 2, (ih - ch) / 2, cw, ch).to_image();
    image::imageops::resize(&crop, w, h, image::imageops::FilterType::Triangle).into_raw()
}

/// Thu nho cho lot vua w x h, giu ti le, phan thua de den (den = trong suot khi ve)
fn contain(img: &image::RgbImage, w: u32, h: u32) -> Vec<u8> {
    let (iw, ih) = img.dimensions();
    let s = (w as f32 / iw as f32).min(h as f32 / ih as f32);
    let (rw, rh) = (((iw as f32 * s) as u32).clamp(1, w), ((ih as f32 * s) as u32).clamp(1, h));
    let small = image::imageops::resize(img, rw, rh, image::imageops::FilterType::Triangle);
    let mut out = image::RgbImage::new(w, h);
    image::imageops::overlay(&mut out, &small, ((w - rw) / 2) as i64, ((h - rh) / 2) as i64);
    out.into_raw()
}

fn decode(path: &str) -> Result<Vec<(image::RgbImage, u32)>> {
    use image::AnimationDecoder;
    let fit = |i: image::RgbaImage| {
        let i = image::DynamicImage::ImageRgba8(i);
        let i = if i.width() > 640 || i.height() > 480 { i.thumbnail(640, 480) } else { i };
        let mut o = image::RgbImage::new(i.width(), i.height());
        for (d, s) in o.pixels_mut().zip(i.to_rgba8().pixels()) {
            let a = s[3] as u32;
            *d = image::Rgb([(s[0] as u32 * a / 255) as u8, (s[1] as u32 * a / 255) as u8, (s[2] as u32 * a / 255) as u8]);
        }
        o
    };
    let delay = |d: image::Delay| {
        let (n, dn) = d.numer_denom_ms();
        (n / dn.max(1)).clamp(20, 5000)
    };
    let lower = path.to_lowercase();
    let file = || -> Result<std::io::BufReader<std::fs::File>> { Ok(std::io::BufReader::new(std::fs::File::open(path)?)) };
    if !std::path::Path::new(path).exists() {
        bail!("{}", crate::i18n::tr("không thấy tệp"));
    }
    if lower.ends_with(".gif") {
        let dec = image::codecs::gif::GifDecoder::new(file()?)?;
        return Ok(dec.into_frames().take(MAX_FRAMES).filter_map(|f| f.ok()).map(|f| (delay(f.delay()), f.into_buffer())).map(|(d, b)| (fit(b), d)).collect());
    }
    if lower.ends_with(".webp") {
        let dec = image::codecs::webp::WebPDecoder::new(file()?)?;
        if dec.has_animation() {
            return Ok(dec
                .into_frames()
                .take(MAX_FRAMES)
                .filter_map(|f| f.ok())
                .map(|f| (delay(f.delay()), f.into_buffer()))
                .map(|(d, b)| (fit(b), d))
                .collect());
        }
    }
    let img = image::ImageReader::open(path)?.with_guessed_format()?.decode()?;
    Ok(vec![(fit(img.to_rgba8()), 1000)])
}

/// Kho anh dung chung cho luong gui va giao dien xem truoc
pub fn media() -> &'static parking_lot::Mutex<Media> {
    static M: std::sync::OnceLock<parking_lot::Mutex<Media>> = std::sync::OnceLock::new();
    M.get_or_init(|| parking_lot::Mutex::new(Media::default()))
}

// ------------------------------------------------------------ khung --
pub fn local_time() -> (u16, u16, u16, u16, u16, u16) {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    (t.wHour, t.wMinute, t.wSecond, t.wDay, t.wMonth, t.wDayOfWeek)
}

/// Ten gon cho man hinh nho: bo (R), (TM), "Intel", "NVIDIA GeForce", "14th Gen" ...
pub fn short_name(s: &str) -> String {
    let mut n = s.replace("(R)", "").replace("(TM)", "").replace("CPU", "");
    for w in ["NVIDIA ", "GeForce ", "Intel ", "AMD ", "Radeon ", "Processor", "14th Gen ", "13th Gen ", "12th Gen "] {
        n = n.replace(w, "");
    }
    if let Some(i) = n.find(" @") {
        n.truncate(i);
    }
    n.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn data(s: &crate::sensors::Snapshot, e: &crate::sensors::Extra) -> crate::lcd_draw::Data {
    let mx = |it: &mut dyn Iterator<Item = f32>| it.fold(None, |a: Option<f32>, b| Some(a.map_or(b, |a| a.max(b))));
    crate::lcd_draw::Data {
        cpu_t: s.cpu_temp,
        gpu_t: s.gpu_temp,
        ram_t: mx(&mut s.ram_temps.iter().copied()),
        disk_t: mx(&mut e.disks.iter().filter_map(|d| d.temp)),
        cpu_l: s.cpu_load,
        gpu_l: s.gpu_load,
        ram_l: s.ram_load,
        cpu_clk: s.cpu_clock.map(|c| c as f32),
        gpu_w: s.gpu_power,
        gpu_fan: s.gpu_fan,
        gpu_clk: s.gpu_clock.map(|m| m as f32 / 1000.0),
        vram: match (s.gpu_mem_used, s.gpu_mem_total) {
            (Some(u), Some(t)) if t > 0.0 => Some(u * 100.0 / t),
            _ => None,
        },
        ram_gb: s.ram_used_gb,
        net_dn: s.net_down,
        net_up: s.net_up,
        pump: s.fans[0],
        fan_sys: [1, 2, 3, 5].iter().filter_map(|&i| s.fans[i]).reduce(f32::max),
        time: local_time(),
        hist: e.hist.iter().copied().collect(),
        t: 0.0,
        cpu_name: short_name(&s.cpu_name),
        gpu_name: short_name(&s.gpu_name),
    }
}

/// Ve khung hinh theo cau hinh (dung cho ca gui that lan xem truoc)
pub fn compose(cfg: &crate::config::LcdCfg, d: &crate::lcd_draw::Data, ms: u64) -> crate::lcd_draw::Canvas {
    let mut m = media().lock();
    m.load(&cfg.media);
    // giai ma truoc cac khung cho tung widget media
    let frames: Vec<Option<Vec<u8>>> =
        cfg.widgets.iter().map(|w| if w.kind == "media" { m.frame(ms, w.w, w.h, w.style == "fit").map(|f| f.to_vec()) } else { None }).collect();
    drop(m);
    let mut d = d.clone();
    d.t = ms as f32 / 1000.0;
    let mut cv = crate::lcd_draw::render(&cfg.widgets, &cfg.palette, &d, cfg.brightness, |i| frames.get(i).and_then(|f| f.as_deref()));
    if cfg.alert {
        let hot = crate::lcd_draw::alerts(&d, cfg.alert_cpu as f32, cfg.alert_gpu as f32);
        crate::lcd_draw::draw_alert(&mut cv, &crate::lcd_draw::palette(&cfg.palette), &hot, d.t);
    }
    cv
}

/// Xoay 180 do
pub fn flip(px: &mut [u8]) {
    let n = px.len() / 3;
    for i in 0..n / 2 {
        let j = n - 1 - i;
        for k in 0..3 {
            px.swap(i * 3 + k, j * 3 + k);
        }
    }
}

/// Luong gui khung hinh. Tra ve khi `stop`.
pub fn run(sh: std::sync::Arc<crate::engine::Shared>, sensors: std::sync::Arc<crate::sensors::Sensors>) {
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};
    let t0 = Instant::now();
    let mut dev: Option<Lcd> = None;
    let mut last_try: Option<Instant> = None;
    let mut was_on = false;
    let mut fails = 0;
    let mut off: Option<&str> = None;
    let mut blanked = false;
    let mut last_sched: Option<Instant> = None;
    while !sh.stop.load(Ordering::Relaxed) {
        let cfg = sh.cfg.read().lcd.clone();
        if !cfg.on {
            if was_on {
                if let Some(d) = &dev {
                    let _ = d.send_rgb(&vec![0u8; W * H * 3]);
                }
                dev = None;
                was_on = false;
                sh.set_lcd_status("Đang tắt");
            }
            std::thread::sleep(Duration::from_millis(400));
            continue;
        }
        was_on = true;
        if dev.is_none() {
            if last_try.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
                std::thread::sleep(Duration::from_millis(300));
                continue;
            }
            last_try = Some(Instant::now());
            match Lcd::open() {
                Ok(d) => {
                    dev = Some(d);
                    fails = 0;
                    sh.set_lcd_status("Đang chạy");
                }
                Err(e) => {
                    sh.set_lcd_status(&e.to_string());
                    continue;
                }
            }
        }
        // lich tat man: kiem 1 lan / giay
        if last_sched.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
            last_sched = Some(Instant::now());
            off = sched_off(&cfg);
        }
        if let Some(why) = off {
            if !blanked {
                if let Some(d) = &dev {
                    let _ = d.send_rgb(&vec![0u8; W * H * 3]);
                }
                sh.set_lcd_status(why);
                blanked = true;
            }
            std::thread::sleep(Duration::from_millis(400));
            continue;
        }
        if blanked {
            blanked = false;
            sh.set_lcd_status("Đang chạy");
        }
        let tick = Instant::now();
        let d = {
            let s = sensors.get();
            let e = sensors.extra.read();
            data(&s, &e)
        };
        let ms = t0.elapsed().as_millis() as u64;
        let (ws, pal) = active_layout(&cfg, t0.elapsed().as_secs());
        let view = crate::config::LcdCfg { widgets: ws, palette: pal, ..cfg.clone() };
        let mut cv = compose(&view, &d, ms);
        let hot = cfg.alert && !crate::lcd_draw::alerts(&d, cfg.alert_cpu as f32, cfg.alert_gpu as f32).is_empty();
        if cfg.flip {
            flip(&mut cv.px);
        }
        if let Some(l) = dev.as_mut() {
            l.wh_order = !cfg.swap_wh;
            if let Err(e) = l.send_rgb(&cv.px) {
                fails += 1;
                if fails >= 3 {
                    crate::config::log(&format!("LCD: {e:#}"));
                    sh.set_lcd_status(&crate::i18n::tf("Lỗi gửi: {}", &[&e]));
                    dev = None;
                }
            } else {
                fails = 0;
            }
        }
        // GIF: theo nhip khung (toi da ~15 hinh/giay); con lai 2 lan/giay
        let (anim, delay) = {
            let m = media().lock();
            let has = view.widgets.iter().any(|w| w.kind == "media");
            (has && m.animated(), m.frame_delay())
        };
        let period = if crate::lcd_draw::wants_fast(&view.widgets) {
            Duration::from_millis(100)
        } else if anim {
            Duration::from_millis(delay.max(100) as u64)
        } else if hot || crate::lcd_draw::wants_seconds(&view.widgets) {
            Duration::from_millis(250)
        } else {
            Duration::from_millis(500)
        };
        if let Some(rest) = period.checked_sub(tick.elapsed()) {
            std::thread::sleep(rest);
        }
    }
    if let Some(d) = &dev {
        let _ = d.send_rgb(&vec![0u8; W * H * 3]);
    }
}

// ------------------------------------------------------- soat kieu (dev) --
/// `--lcd-png <mau | qa:gauge | qa:bar | qa:graph | qa:clock | qa:fx:<kieu>> <tep.png> [--pal x] [--media f] [--t giay]`
pub fn dev_png(a: &[String]) {
    use crate::config::Widget;
    let name = a.first().cloned().unwrap_or_default();
    let out = a.get(1).cloned().unwrap_or_else(|| "lcd.png".into());
    let opt = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let w = |kind: &str, x, y, ww, hh, src: &str, st: &str| Widget {
        kind: kind.into(),
        x,
        y,
        w: ww,
        h: hh,
        src: src.into(),
        style: st.into(),
        ..Default::default()
    };
    let widgets = match name.as_str() {
        "qa:gauge" => vec![
            w("gauge", 6, 4, 150, 112, "cpu_t", "arc"),
            w("gauge", 164, 4, 150, 112, "gpu_t", "ring"),
            w("gauge", 6, 124, 150, 112, "cpu_l", "half"),
            w("gauge", 164, 124, 150, 112, "gpu_l", "seg"),
        ],
        "qa:bar" => vec![
            w("bar", 12, 14, 220, 44, "cpu_l", "seg"),
            w("bar", 12, 76, 220, 44, "gpu_l", "solid"),
            w("bar", 12, 138, 220, 44, "ram_l", "solid"),
            w("bar", 248, 10, 60, 220, "gpu_t", "vert"),
        ],
        "qa:graph" => {
            vec![w("graph", 10, 6, 300, 72, "cpu_t", "area"), w("graph", 10, 84, 300, 72, "gpu_l", "line"), w("graph", 10, 162, 300, 72, "cpu_l", "cols")]
        }
        "qa:clock" => vec![
            w("clock", 8, 8, 150, 50, "", "hm"),
            w("clock", 8, 66, 150, 50, "", "hms"),
            w("clock", 8, 124, 150, 50, "", "12h"),
            w("clock", 172, 30, 140, 140, "", "analog"),
            w("date", 8, 190, 150, 28, "", ""),
        ],
        n if n.starts_with("qa:fx:") => vec![
            w("fx", 0, 0, 320, 240, "", &n[6..]),
            w("panel", 60, 70, 200, 100, "", ""),
            w("value", 76, 84, 80, 72, "cpu_t", ""),
            w("value", 170, 84, 80, 72, "gpu_t", ""),
        ],
        // moi phong chu: 1 dong so + chu Viet
        // phong da cai: chi cac ho co ten bat dau bang --font <tien to>
        "qa:sysfonts" => crate::lcd_draw::installed_fonts()
            .iter()
            .filter(|f| opt("--font").is_none_or(|p| f.0.starts_with(&p)))
            .take(14)
            .enumerate()
            .map(|(i, f)| Widget {
                font: format!("sys:{}", f.0),
                text: format!("{} 12:45 58°C", f.0),
                ..w("text", 4 + (i as i32 % 2) * 160, 2 + (i as i32 / 2) * 34, 156, 32, "", "")
            })
            .collect(),
        // dam / thuong / nghieng
        "qa:style" => [("", false), ("bold", false), ("regular", false), ("light", false), ("", true), ("light", true)]
            .iter()
            .enumerate()
            .map(|(i, (wt, it))| Widget {
                weight: wt.to_string(),
                italic: *it,
                ..w("value", 4 + (i as i32 % 3) * 106, 4 + (i as i32 / 3) * 118, 102, 112, "cpu_t", "label")
            })
            .collect(),
        "qa:dseg" => vec![
            w("panel", 0, 0, 320, 240, "", ""),
            Widget { font: "sys:DSEG7 Classic".into(), ..w("clock", 8, 6, 304, 96, "", "hm") },
            Widget { font: "sys:DSEG7 Classic".into(), ..w("value", 6, 110, 150, 126, "cpu_t", "big") },
            Widget { font: "sys:DSEG7 Classic".into(), ..w("value", 164, 110, 150, 126, "gpu_t", "big") },
        ],
        "qa:fonts" => crate::lcd_draw::FONTS
            .iter()
            .enumerate()
            .map(|(i, f)| Widget {
                font: f.0.into(),
                text: format!("{} 58°C Đạt", f.1),
                ..w("text", 4 + (i as i32 % 2) * 160, 2 + (i as i32 / 2) * 34, 156, 32, "", "")
            })
            .collect(),
        // xoay: anh, vong do, so, thanh
        "qa:rot" => vec![
            w("panel", 0, 0, 320, 240, "", ""),
            Widget { rot: 20, ..w("media", 10, 10, 150, 110, "", "cover") },
            Widget { rot: -30, ..w("gauge", 170, 6, 140, 130, "cpu_t", "arc") },
            Widget { rot: 90, ..w("value", 30, 130, 110, 100, "gpu_t", "hud") },
            Widget { rot: -12, ..w("bar", 150, 168, 160, 50, "cpu_l", "seg") },
        ],
        // chu phong het co: phai nam trong khung (nen to = khung). --font <phong>, --st <kieu so lieu>
        "qa:big" => {
            let (f, st) = (opt("--font").unwrap_or_default(), opt("--st").unwrap_or_default());
            [
                w("value", 6, 6, 98, 76, "cpu_t", &st),
                w("value", 110, 6, 98, 76, "gpu_t", "big"),
                w("gauge", 214, 6, 100, 76, "cpu_t", "arc"),
                w("clock", 6, 92, 98, 50, "", "hm"),
                w("clock", 110, 92, 98, 60, "", "full"),
                w("date", 214, 92, 100, 40, "", "short"),
                w("bar", 6, 160, 150, 34, "cpu_l", "seg"),
                w("bar", 164, 160, 150, 34, "cpu_l", "battery"),
                w("graph", 6, 200, 150, 36, "cpu_t", "area"),
                w("text", 164, 200, 150, 36, "", "plain"),
            ]
            .into_iter()
            .flat_map(|v| {
                [Widget { color: "#303848".into(), ..w("panel", v.x, v.y, v.w, v.h, "", "solid") }, Widget { nsz: 300, lsz: 150, font: f.clone(), ..v }]
            })
            .collect()
        }
        "qa:gauge2" => vec![
            w("gauge", 6, 4, 150, 112, "cpu_t", "bars"),
            w("gauge", 164, 4, 150, 112, "gpu_l", "donut"),
            w("gauge", 6, 124, 150, 112, "cpu_l", "thin"),
            w("gauge", 164, 124, 150, 112, "gpu_t", "speedo"),
        ],
        "qa:value2" => vec![
            w("value", 6, 6, 150, 110, "cpu_t", "glow"),
            w("value", 164, 6, 150, 110, "gpu_t", "badge"),
            w("value", 6, 130, 308, 34, "cpu_l", "row"),
            w("value", 6, 172, 150, 62, "gpu_l", "minimal"),
            w("bar", 164, 176, 150, 54, "ram_l", "battery"),
        ],
        "qa:bar2" => vec![
            w("bar", 12, 12, 296, 44, "cpu_l", "pill"),
            w("bar", 12, 70, 296, 44, "gpu_l", "dots"),
            w("bar", 12, 128, 296, 44, "ram_l", "thin"),
            w("bar", 12, 186, 296, 46, "gpu_t", "battery"),
        ],
        "qa:graph2" => {
            vec![w("graph", 10, 6, 300, 72, "cpu_t", "step"), w("graph", 10, 84, 300, 72, "gpu_l", "dots"), w("graph", 10, 162, 300, 72, "cpu_l", "glow")]
        }
        "qa:clock2" => vec![
            w("clock", 6, 6, 90, 120, "", "stack"),
            w("clock", 100, 6, 120, 120, "", "ring"),
            w("clock", 224, 20, 92, 90, "", "full"),
            w("date", 6, 134, 140, 24, "", "long"),
            w("date", 6, 164, 140, 30, "", "num"),
            w("date", 6, 200, 140, 26, "", "short"),
            w("date", 236, 130, 78, 104, "", "cal"),
            w("clock", 154, 140, 76, 50, "", "hm"),
        ],
        "qa:text2" => vec![
            w("panel", 4, 4, 152, 70, "", "round"),
            w("panel", 164, 4, 152, 70, "", "glass"),
            w("panel", 4, 80, 152, 70, "", "outline"),
            w("panel", 164, 80, 152, 70, "", "solid"),
            Widget { text: "AORUS".into(), ..w("text", 4, 158, 152, 36, "", "box") },
            Widget { text: "AORUS".into(), ..w("text", 164, 158, 152, 36, "", "glow") },
            Widget { text: "RTX 5060".into(), ..w("text", 4, 202, 110, 32, "", "tag") },
            Widget { text: "Chữ chạy ngang màn hình".into(), ..w("text", 122, 202, 194, 32, "", "ticker") },
        ],
        n if n.starts_with("qa:deco:") => {
            vec![w("deco", 0, 0, 320, 240, "", &n[8..]), w("deco", 60, 20, 200, 200, "", "spin"), w("deco", 20, 200, 280, 10, "", "line")]
        }
        n => crate::lcd_draw::preset(n),
    };
    let mut cfg = crate::config::LcdCfg { widgets, ..Default::default() };
    if let Some(p) = opt("--pal") {
        cfg.palette = p;
    }
    if let Some(m) = opt("--media") {
        cfg.media = m;
    }
    let t: f32 = opt("--t").and_then(|s| s.parse().ok()).unwrap_or(3.0);
    // lich su gia: 10 phut dao dong
    let hist = (0..600)
        .map(|i| {
            let k = i as f32 / 600.0;
            let wv = |a: f32, b: f32, c: f32| a + b * (k * c).sin() + 4.0 * (k * c * 7.3).sin();
            crate::sensors::Sample {
                cpu_t: wv(55.0, 12.0, 9.0),
                gpu_t: wv(66.0, 10.0, 6.0),
                cpu_l: wv(40.0, 30.0, 11.0).clamp(0.0, 100.0),
                gpu_l: wv(60.0, 35.0, 5.0).clamp(0.0, 100.0),
                ram_l: wv(52.0, 6.0, 3.0),
                ram_t: wv(42.0, 3.0, 4.0),
                disk_t: [wv(45.0, 4.0, 2.0), f32::NAN, f32::NAN, f32::NAN, f32::NAN, f32::NAN, f32::NAN, f32::NAN],
            }
        })
        .collect();
    let d = crate::lcd_draw::Data {
        cpu_t: Some(58.),
        gpu_t: Some(74.),
        ram_t: Some(41.),
        disk_t: Some(47.),
        cpu_l: Some(23.),
        gpu_l: Some(88.),
        ram_l: Some(52.),
        cpu_clk: Some(5300.),
        gpu_w: Some(121.),
        gpu_fan: Some(46.),
        gpu_clk: Some(2.85),
        vram: Some(41.),
        ram_gb: Some(33.4),
        net_dn: Some(12.6),
        net_up: Some(1.3),
        pump: Some(3068.),
        fan_sys: Some(1023.),
        time: (10, 8, 37, 21, 12, 1),
        hist,
        t: 0.0,
        cpu_name: "Core i5-14600K".into(),
        gpu_name: "RTX 5060".into(),
    };
    if name == "sched" {
        let _ = std::fs::write(&out, format!("locked={} idle={}s", session_locked(), idle_secs()));
        return;
    }
    if name == "bench" {
        // thoi gian ve 1 khung cua tung mau (ms), ghi ra file out
        let mut rep = String::new();
        for (k, _) in crate::lcd_draw::PRESETS.iter() {
            let c2 = crate::config::LcdCfg { widgets: crate::lcd_draw::preset(k), ..cfg.clone() };
            let t0 = std::time::Instant::now();
            for f in 0..30 {
                let _ = compose(&c2, &d, f * 66);
            }
            rep += &format!("{k:10} {:6.2} ms\n", t0.elapsed().as_secs_f32() * 1000.0 / 30.0);
        }
        let _ = std::fs::write(&out, rep);
        return;
    }
    let mut d = d;
    if a.iter().any(|x| x == "--hot") {
        d.cpu_t = Some(96.);
        d.gpu_t = Some(88.);
    }
    let cv = compose(&cfg, &d, (t * 1000.0) as u64);
    let r = image::RgbImage::from_raw(W as u32, H as u32, cv.px).map(|i| i.save(&out));
    crate::config::log(&format!("lcd-png {name}: {r:?}"));
}

/// Anh thu: 4 goc 4 mau (tren-trai do, tren-phai xanh la, duoi-trai xanh duong, duoi-phai trang)
/// va 1 o vang nho o goc tren-trai de nhan huong.
pub fn test_pattern() -> Vec<u8> {
    let mut v = vec![0u8; W * H * 3];
    for y in 0..H {
        for x in 0..W {
            let c = match (x < W / 2, y < H / 2) {
                _ if x < 40 && y < 30 => [255, 220, 0],
                (true, true) => [220, 0, 0],
                (false, true) => [0, 200, 0],
                (true, false) => [0, 60, 255],
                (false, false) => [255, 255, 255],
            };
            v[(y * W + x) * 3..(y * W + x) * 3 + 3].copy_from_slice(&c);
        }
    }
    v
}

// --------------------------------------------------------- lich tat man --
/// May dang khoa: man hinh dang nhap (Winlogon) dang la ban lam viec nhan phim
pub fn session_locked() -> bool {
    use windows::Win32::System::StationsAndDesktops::{
        CloseDesktop, DESKTOP_ACCESS_FLAGS, DESKTOP_CONTROL_FLAGS, GetUserObjectInformationW, OpenInputDesktop, UOI_NAME,
    };
    unsafe {
        let Ok(h) = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_ACCESS_FLAGS(0x0100)) else {
            return true;
        };
        let mut buf = [0u16; 64];
        let mut n = 0u32;
        let ok =
            GetUserObjectInformationW(windows::Win32::Foundation::HANDLE(h.0), UOI_NAME, Some(buf.as_mut_ptr().cast()), (buf.len() * 2) as u32, Some(&mut n))
                .is_ok();
        let _ = CloseDesktop(h);
        ok && !String::from_utf16_lossy(&buf[..(n as usize / 2).saturating_sub(1)]).eq_ignore_ascii_case("Default")
    }
}

/// So giay tu lan cuoi dung chuot / phim
pub fn idle_secs() -> u32 {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if !GetLastInputInfo(&mut li).as_bool() {
            return 0;
        }
        windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(li.dwTime) / 1000
    }
}

/// Ly do tat man theo lich (None = dang bat)
pub fn sched_off(cfg: &crate::config::LcdCfg) -> Option<&'static str> {
    if cfg.night {
        let h = local_time().0 as i32;
        let (a, b) = (cfg.night_from.rem_euclid(24), cfg.night_to.rem_euclid(24));
        let inside = if a <= b { h >= a && h < b } else { h >= a || h < b };
        if a != b && inside {
            return Some("Tạm tắt (ban đêm)");
        }
    }
    if cfg.lock_off && session_locked() {
        return Some("Tạm tắt (máy đang khoá)");
    }
    if cfg.idle_off > 0 && idle_secs() >= cfg.idle_off as u32 * 60 {
        return Some("Tạm tắt (không dùng máy)");
    }
    None
}

/// Bo cuc dang hien theo vong xoay: (widgets, bo mau)
pub fn active_layout(cfg: &crate::config::LcdCfg, secs: u64) -> (Vec<crate::config::Widget>, String) {
    let list: Vec<&String> = cfg.rotate.iter().filter(|k| resolve(cfg, k).is_some()).collect();
    if cfg.rotate_secs > 0 && list.len() > 1 {
        let i = (secs / cfg.rotate_secs.max(3) as u64) as usize % list.len();
        if let Some(r) = resolve(cfg, list[i]) {
            return r;
        }
    }
    (cfg.widgets.clone(), cfg.palette.clone())
}

fn resolve(cfg: &crate::config::LcdCfg, key: &str) -> Option<(Vec<crate::config::Widget>, String)> {
    if key == "my" {
        Some((cfg.widgets.clone(), cfg.palette.clone()))
    } else if let Some(p) = key.strip_prefix("p:") {
        crate::lcd_draw::PRESETS.iter().any(|x| x.0 == p).then(|| (crate::lcd_draw::preset(p), cfg.palette.clone()))
    } else {
        let n = key.strip_prefix("s:")?;
        cfg.saved.iter().find(|s| s.name == n).map(|s| (s.widgets.clone(), if s.palette.is_empty() { cfg.palette.clone() } else { s.palette.clone() }))
    }
}
