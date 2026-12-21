//! Bo dieu khien trung tam: cau hinh, 3 luong LED (main / RAM / card), cam bien.
//! Giu nguyen cac luu y phan cung tu ban Python:
//!  - IT5711 khong chay hieu ung Song (6) -> app tu ve cau vong o che do direct.
//!  - RAM ENE: khong mode 0, ghi tung byte.  - Card: khong doc 0x75, khong luu.

use crate::config::{Config, Rgb, hex2rgb, hsv, lerp, log, scale};
use crate::ene_ram::{self as E, EneRam};
use crate::fusion2::{self as F, Fusion2};
use crate::gpu_led::{self as G, GpuLed};
use crate::sensors::{Sensors, Snapshot};
use parking_lot::{Condvar, Mutex, RwLock};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Signal {
    m: Mutex<bool>,
    cv: Condvar,
}
impl Signal {
    pub fn set(&self) {
        *self.m.lock() = true;
        self.cv.notify_all();
    }
    /// cho toi khi co tin hieu hoac het thoi gian, roi xoa co
    pub fn wait(&self, d: Duration) {
        let mut g = self.m.lock();
        if !*g {
            self.cv.wait_for(&mut g, d);
        }
        *g = false;
    }
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub board: String,
    pub board_ok: bool,
    pub board_err: String,
    pub board_product: String,
    /// cac cong ARGB co that tren main (d2, d3 ...)
    pub board_headers: Vec<String>,
    pub ram: String,
    pub ram_devices: Vec<(u8, String, usize)>,
    pub gpu: String,
    /// man hinh tan nhiet
    pub lcd: String,
    pub fps: f32,
    pub temp_now: Option<f32>,
    /// dang nhuong den cho Gigabyte Control Center
    pub gcc: bool,
}

pub struct Shared {
    pub cfg: RwLock<Config>,
    pub status: RwLock<Status>,
    pub stop: AtomicBool,
    /// GCC dang mo -> cac luong den ngung ghi
    yielding: AtomicBool,
    led_sig: Signal,
    ram_sig: Signal,
    gpu_sig: Signal,
    temp_val: Mutex<Option<f32>>,
    save_req: AtomicBool,
    /// "Nhay thu" 1 vung: (khoa vung, luc bat dau)
    ident: Mutex<Option<(String, Instant)>>,
}

/// Thoi gian nhay thu 1 vung
const IDENT_DUR: Duration = Duration::from_millis(2600);

impl Shared {
    pub fn set_lcd_status(&self, s: &str) {
        if self.status.read().lcd != s {
            self.status.write().lcd = s.to_string();
        }
    }
    fn ident_key(&self) -> Option<String> {
        let mut g = self.ident.lock();
        match &*g {
            Some((k, t)) if t.elapsed() < IDENT_DUR => Some(k.clone()),
            Some(_) => {
                *g = None;
                None
            }
            None => None,
        }
    }
}

pub struct Engine {
    pub sh: Arc<Shared>,
    pub sensors: Arc<Sensors>,
    threads: Mutex<Vec<std::thread::JoinHandle<()>>>,
}

impl Engine {
    pub fn start() -> Self {
        let sh = Arc::new(Shared {
            cfg: RwLock::new(Config::load()),
            status: RwLock::new(Status {
                board: "Chưa kết nối".into(),
                ram: "Đang dò…".into(),
                gpu: "Đang tắt".into(),
                lcd: "Đang dò…".into(),
                ..Default::default()
            }),
            stop: AtomicBool::new(false),
            yielding: AtomicBool::new(false),
            led_sig: Signal::default(),
            ram_sig: Signal::default(),
            gpu_sig: Signal::default(),
            temp_val: Mutex::new(None),
            save_req: AtomicBool::new(false),
            ident: Mutex::new(None),
        });
        let sensors = Arc::new(Sensors::start());
        let mut threads = vec![];
        let spawn = |name: &str, f: Box<dyn FnOnce() + Send>| std::thread::Builder::new().name(name.into()).spawn(f).unwrap();
        {
            let (s, se) = (sh.clone(), sensors.clone());
            threads.push(spawn("led", Box::new(move || led_loop(s, se))));
        }
        {
            let s = sh.clone();
            threads.push(spawn("ram", Box::new(move || ram_loop(s))));
        }
        {
            let s = sh.clone();
            threads.push(spawn("gpu", Box::new(move || gpu_loop(s))));
        }
        {
            let s = sh.clone();
            threads.push(spawn("gcc", Box::new(move || gcc_watch(s))));
        }
        {
            let (s, se) = (sh.clone(), sensors.clone());
            threads.push(spawn("lcd", Box::new(move || crate::lcd::run(s, se))));
        }
        Self { sh, sensors, threads: Mutex::new(threads) }
    }

    pub fn cfg(&self) -> Config {
        self.sh.cfg.read().clone()
    }

    pub fn status(&self) -> Status {
        self.sh.status.read().clone()
    }

    pub fn sensors(&self) -> Snapshot {
        self.sensors.get()
    }

    /// Sua cau hinh -> luu + ap dung
    pub fn update(&self, f: impl FnOnce(&mut Config)) {
        {
            let mut c = self.sh.cfg.write();
            f(&mut c);
            c.save();
        }
        self.sh.led_sig.set();
        self.sh.ram_sig.set();
        self.sh.gpu_sig.set();
    }

    /// Nhay trang 1 vung trong ~2.6 s de biet no nam o dau, roi tra lai nhu cu
    pub fn identify(&self, key: &str) {
        *self.sh.ident.lock() = Some((key.to_string(), Instant::now()));
        self.sh.led_sig.set();
        self.sh.gpu_sig.set();
    }

    pub fn save_to_board(&self) -> Result<(), String> {
        let (m, custom) = {
            let c = self.sh.cfg.read();
            (c.mode.clone(), c.board_custom())
        };
        if m != "effect" && m != "off" {
            return Err("Chỉ lưu được ở chế độ Hiệu ứng (chip tự chạy).".into());
        }
        if custom {
            return Err("Đang chỉnh riêng từng cổng nên app phải tự vẽ, không lưu vào chip được.".into());
        }
        self.sh.save_req.store(true, Ordering::Relaxed);
        self.sh.led_sig.set();
        Ok(())
    }

    pub fn shutdown(&self) {
        self.sh.stop.store(true, Ordering::Relaxed);
        self.sh.led_sig.set();
        self.sh.ram_sig.set();
        self.sh.gpu_sig.set();
        for t in self.threads.lock().drain(..) {
            let _ = t.join();
        }
    }
}

// ------------------------------------------------------------- nhiet do --
pub fn temp_value(cfg: &Config, s: &Snapshot) -> Option<f32> {
    match cfg.temp.source.as_str() {
        "max" => match (s.cpu_temp, s.gpu_temp) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        },
        "cpu" => s.cpu_temp,
        _ => s.gpu_temp,
    }
}

pub fn temp_color(cfg: &Config, v: Option<f32>) -> Rgb {
    let (lo, hi) = (cfg.temp.low, cfg.temp.high);
    let t = v.map(|v| ((v - lo) / (hi - lo).max(1.0)).clamp(0.0, 1.0)).unwrap_or(0.0);
    lerp(hex2rgb(&cfg.temp.cold), hex2rgb(&cfg.temp.hot), t)
}

/// 1 khung hoat anh cho n LED (dung chung cho main, vung rieng va preview giao dien)
pub fn anim_colors(anim: &str, c1: Rgb, c2: Rgb, n: usize, ph: f32, k: f32) -> Vec<Rgb> {
    match anim {
        "rainbow" => (0..n).map(|i| scale(hsv(i as f32 / n as f32 + ph * 0.5, 1.0, 1.0), k)).collect(),
        "spectrum" => vec![scale(hsv(ph * 0.15, 1.0, 1.0), k); n],
        "breathe" => {
            let b = 0.08 + 0.92 * (0.5 - 0.5 * (ph * 2.0).cos());
            vec![scale(c1, k * b); n]
        }
        "flash" => vec![if (ph * 1.5).fract() < 0.5 { scale(c1, k) } else { [0, 0, 0] }; n],
        "gradient" => (0..n)
            .map(|i| {
                let t = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32 + ph * 2.0).cos();
                scale(lerp(c1, c2, t), k)
            })
            .collect(),
        _ => vec![scale(c1, k); n],
    }
}

/// Mau 1 khung cua che do direct chung
pub fn direct_colors(cfg: &Config, anim: &str, n: usize, ph: f32, k: f32) -> Vec<Rgb> {
    anim_colors(anim, hex2rgb(&cfg.direct.color), hex2rgb(&cfg.direct.color2), n, ph, k)
}

/// Mau 1 vung chinh rieng (t = giay tu luc chay)
pub fn zone_colors(cfg: &Config, z: &crate::config::Zone, n: usize, t: f32, k: f32) -> Vec<Rgb> {
    let base = if z.color.is_empty() { &cfg.direct.color } else { &z.color };
    anim_colors(&z.anim, hex2rgb(base), hex2rgb(&cfg.direct.color2), n, t * z.speed.clamp(1, 10) as f32 / 10.0, k)
}

/// Doi che do cho main: Song (chip khong chay), dang chinh rieng 1 cong, hoac dang nhay thu
/// -> app tu ve o direct, hieu ung chip duoc ve lai bang phan mem.
fn effective(cfg: &Config, ident_board: bool) -> (Config, String) {
    let mut c = cfg.clone();
    let mut mode = c.mode.clone();
    if mode == "effect" && (c.effect.kind == "wave" || c.board_custom() || ident_board) {
        c.direct.anim = match c.effect.kind.as_str() {
            "wave" => "rainbow",
            "cycle" => "spectrum",
            "pulse" => "breathe",
            "blink" => "flash",
            _ => "solid",
        }
        .into();
        c.direct.color = c.effect.color.clone();
        c.direct.rgb12v = String::new();
        c.direct.speed = (c.effect.speed + 1).clamp(1, 10);
        mode = "direct".into();
    } else if mode == "off" && (ident_board || c.board_custom()) {
        // tat cac cong theo chung; chi vung dang nhay thu / vung chinh rieng sang
        c.direct.anim = "solid".into();
        c.direct.color = "#000000".into();
        c.direct.rgb12v = "#000000".into();
        mode = "direct".into();
    }
    (c, mode)
}

// -------------------------------------------------------------- LED main --
fn led_loop(sh: Arc<Shared>, sensors: Arc<Sensors>) {
    let mut dev = Fusion2::new();
    let mut applied: Option<String> = None;
    let mut last_12v: Option<Rgb> = None;
    let mut last_12v_t = Instant::now();
    let mut frames: Vec<Instant> = vec![];
    let t0 = Instant::now();
    while !sh.stop.load(Ordering::Relaxed) {
        // GCC dang mo: nha thiet bi, khong ghi gi; GCC tat thi mo lai va ap lai tu dau
        if sh.yielding.load(Ordering::Relaxed) {
            if dev.is_open() {
                dev.close();
            }
            applied = None;
            last_12v = None;
            sh.status.write().fps = 0.0;
            sh.led_sig.wait(Duration::from_secs(1));
            continue;
        }
        if !dev.is_open() {
            match dev.open() {
                Ok(()) => {
                    let mut st = sh.status.write();
                    st.board = "Đã kết nối".into();
                    st.board_ok = true;
                    st.board_err.clear();
                    st.board_product = dev.info.product.clone();
                    st.board_headers = dev.argb_headers().iter().map(|h| h.0.to_string()).collect();
                    log(&format!("Kết nối {:?}", dev.info));
                    applied = None;
                    last_12v = None;
                }
                Err(e) => {
                    let mut st = sh.status.write();
                    st.board = "Chưa kết nối".into();
                    st.board_ok = false;
                    st.board_err = e.to_string();
                    drop(st);
                    sh.led_sig.wait(Duration::from_secs(3));
                    continue;
                }
            }
        }
        let ident = sh.ident_key().filter(|k| !k.starts_with("gpu"));
        let (cfg, mode) = effective(&sh.cfg.read(), ident.is_some());
        let res: anyhow::Result<f32> = (|| {
            if sh.save_req.swap(false, Ordering::Relaxed) {
                dev.save_to_flash()?;
                log("Lưu hiệu ứng vào bo mạch.");
            }
            if mode == "effect" || mode == "off" {
                let sig = format!("{mode}{:?}{}", cfg.effect, cfg.brightness);
                if applied.as_deref() != Some(&sig) {
                    dev.set_strip_direct(false)?;
                    if mode == "off" {
                        dev.set_effect(F::EFFECT_STATIC, [0, 0, 0], 0, 0)?;
                    } else {
                        let e = &cfg.effect;
                        let kind = match e.kind.as_str() {
                            "pulse" => F::EFFECT_PULSE,
                            "blink" => F::EFFECT_BLINK,
                            "cycle" => F::EFFECT_CYCLE,
                            _ => F::EFFECT_STATIC,
                        };
                        let br = (cfg.brightness.clamp(0, 100) * 255 / 100) as u8;
                        dev.set_effect(kind, hex2rgb(&e.color), (9 - e.speed.clamp(0, 9)) as u8, br)?;
                    }
                    dev.apply()?;
                    applied = Some(sig);
                    last_12v = None;
                }
                return Ok(-1.0);
            }
            applied = None;
            // chuan bi direct
            dev.set_strip_direct(true)?;
            let hdrs = dev.argb_headers();
            let mut counts = [30u32; 6];
            for (id, _, idx) in &hdrs {
                counts[*idx] = cfg.direct.headers.get(*id).map(|h| h.count.clamp(1, 300)).unwrap_or(30);
            }
            dev.set_led_counts(counts)?;
            let k = cfg.brightness as f32 / 100.0;
            let tt = t0.elapsed().as_secs_f32();
            let dc = &cfg.direct;
            let ph = tt * dc.speed.clamp(1, 10) as f32 / 10.0;
            // mau chung cho cac cong "theo chung"
            let temp_c = if mode == "temp" {
                let v = temp_value(&cfg, &sensors.get());
                let mut tv = sh.temp_val.lock();
                if let Some(v) = v {
                    *tv = Some(tv.map(|o| o + (v - o) * 0.25).unwrap_or(v));
                }
                sh.status.write().temp_now = *tv;
                Some(scale(temp_color(&cfg, *tv), k))
            } else {
                None
            };
            let flash_white = |n: usize| anim_colors("flash", [255, 255, 255], [0, 0, 0], n, tt * 2.0, 1.0);
            for (id, hdr, idx) in &hdrs {
                let h = dc.headers.get(*id).cloned().unwrap_or_default();
                let n = h.count.clamp(1, 300) as usize;
                let cols = match &ident {
                    Some(key) if key == id => flash_white(n),
                    Some(_) => vec![[0, 0, 0]; n],
                    None if !h.z.on => vec![[0, 0, 0]; n],
                    None if !h.z.sync => zone_colors(&cfg, &h.z, n, tt, k),
                    None => match temp_c {
                        Some(c) => vec![c; n],
                        None => direct_colors(&cfg, &dc.anim, n, ph, k),
                    },
                };
                dev.send_strip(*hdr, *idx, &cols)?;
            }
            // cong 12V RGB (1 mau cho ca day)
            let z12 = &cfg.rgb12v;
            let common: Rgb = match &ident {
                Some(key) if key == "12v" => flash_white(1)[0],
                Some(_) => [0, 0, 0],
                None if !z12.on => [0, 0, 0],
                None if !z12.sync => {
                    let mut z = z12.clone();
                    if z.anim == "rainbow" {
                        z.anim = "spectrum".into();
                    }
                    zone_colors(&cfg, &z, 1, tt, k)[0]
                }
                None => match temp_c {
                    Some(c) => c,
                    None => {
                        let c = match dc.anim.as_str() {
                            "rainbow" | "spectrum" => hsv(ph * 0.15, 1.0, 1.0),
                            "breathe" | "flash" => anim_colors(&dc.anim, hex2rgb(&dc.color), [0, 0, 0], 1, ph, 1.0)[0],
                            _ => hex2rgb(if dc.rgb12v.is_empty() { &dc.color } else { &dc.rgb12v }),
                        };
                        scale(c, k)
                    }
                },
            };
            // toi da 5 lan/giay
            if Some(common) != last_12v && last_12v_t.elapsed() > Duration::from_millis(200) {
                last_12v = Some(common);
                last_12v_t = Instant::now();
                dev.set_effect(F::EFFECT_STATIC, common, 0, 255)?;
                dev.apply()?;
            }
            let moving = ident.is_some()
                || (mode != "temp" && dc.anim != "solid")
                || dc.headers.values().any(|h| h.z.on && !h.z.sync && h.z.anim != "solid")
                || (z12.on && !z12.sync && z12.anim != "solid");
            Ok(if moving {
                0.05
            } else if mode == "temp" {
                0.25
            } else {
                0.5
            })
        })();
        match res {
            Ok(wait) if wait < 0.0 => {
                sh.status.write().fps = 0.0;
                sh.led_sig.wait(Duration::from_secs(2));
            }
            Ok(wait) => {
                let now = Instant::now();
                frames.push(now);
                frames.retain(|t| now.duration_since(*t) < Duration::from_secs(2));
                sh.status.write().fps = frames.len() as f32 / 2.0;
                let spent = now.elapsed().as_secs_f32();
                sh.led_sig.wait(Duration::from_secs_f32((wait - spent).max(0.0)));
            }
            Err(e) => {
                let msg = crate::i18n::tf("Lỗi gửi lệnh LED: {}", &[&e]);
                log(&msg);
                sh.status.write().board_err = msg;
                dev.close();
                applied = None;
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    }
    dev.close();
}

// ------------------------------------------------------- nhuong GCC --
/// Cu 2 giay xem Gigabyte Control Center co mo khong. Co -> cac luong den ngung ghi
/// (tranh hai app cung ghi vao chip gay nhap nhay); tat -> danh thuc de ap lai ngay.
fn gcc_watch(sh: Arc<Shared>) {
    let mut was = false;
    while !sh.stop.load(Ordering::Relaxed) {
        let on = sh.cfg.read().yield_gcc && crate::sys::gcc_running();
        if on != was {
            was = on;
            sh.yielding.store(on, Ordering::Relaxed);
            sh.status.write().gcc = on;
            log(if on { "Gigabyte Control Center đang mở: tạm nhường đèn." } else { "Gigabyte Control Center đã tắt: áp lại đèn." });
            if !on {
                sh.led_sig.set();
                sh.ram_sig.set();
                sh.gpu_sig.set();
            }
        }
        for _ in 0..8 {
            if sh.stop.load(Ordering::Relaxed) {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

// --------------------------------------------------------------- LED RAM --
fn ram_target(cfg: &Config, tv: Option<f32>) -> (u8, Rgb, u8) {
    if !cfg.ram.on || cfg.mode == "off" {
        return (E::MODE_STATIC, [0, 0, 0], 2); // KHONG dung mode 0
    }
    let k = cfg.brightness as f32 / 100.0;
    match cfg.mode.as_str() {
        "effect" => {
            let e = &cfg.effect;
            let m = match e.kind.as_str() {
                "pulse" => E::MODE_BREATHING,
                "blink" => E::MODE_FLASHING,
                "cycle" => E::MODE_SPECTRUM,
                "wave" => 5,
                _ => E::MODE_STATIC,
            };
            let sp = 4 - (e.speed.clamp(0, 9) as f32 * 4.0 / 9.0).round() as u8;
            (m, scale(hex2rgb(&e.color), k), sp)
        }
        "temp" => {
            let c = scale(temp_color(cfg, tv), k);
            (E::MODE_STATIC, c.map(|v| v / 8 * 8), 2)
        }
        _ => {
            let d = &cfg.direct;
            let m = match d.anim.as_str() {
                "rainbow" => 5,
                "spectrum" => E::MODE_SPECTRUM,
                "breathe" => E::MODE_BREATHING,
                _ => E::MODE_STATIC,
            };
            let sp = 4 - ((d.speed.clamp(1, 10) - 1) as f32 * 4.0 / 9.0).round() as u8;
            (m, scale(hex2rgb(&d.color), k), sp)
        }
    }
}

fn ram_loop(sh: Arc<Shared>) {
    sh.status.write().ram = "Đang tắt".into();
    while !sh.stop.load(Ordering::Relaxed) && !sh.cfg.read().ram.on {
        sh.ram_sig.wait(Duration::from_secs(1));
    }
    if sh.stop.load(Ordering::Relaxed) {
        return;
    }
    sh.status.write().ram = "Đang dò…".into();
    // luc dang nhap driver/bus co the chua san sang: thu lai vai lan (~1 phut) roi moi bo
    let mut tries = 0;
    let mut ram = loop {
        match EneRam::detect() {
            Ok(r) => break r,
            Err(e) => {
                let msg = format!("{e}");
                if tries == 0 {
                    log(&format!("RAM: {msg}"));
                }
                sh.status.write().ram = msg;
                tries += 1;
                if tries >= 6 {
                    return;
                }
                sh.ram_sig.wait(Duration::from_secs(10));
                if sh.stop.load(Ordering::Relaxed) {
                    return;
                }
            }
        }
    };
    {
        let mut st = sh.status.write();
        st.ram_devices = ram.devices.iter().map(|d| (d.addr, d.name.clone(), d.led_count)).collect();
        st.ram = crate::i18n::tf("{} thanh", &[&ram.devices.len()]);
        log(&format!("RAM ENE: {:?}", st.ram_devices));
    }
    let mut applied = None;
    let mut last_t = Instant::now() - Duration::from_secs(10);
    while !sh.stop.load(Ordering::Relaxed) {
        if sh.yielding.load(Ordering::Relaxed) {
            applied = None;
            sh.ram_sig.wait(Duration::from_secs(1));
            continue;
        }
        let cfg = sh.cfg.read().clone();
        let tgt = ram_target(&cfg, *sh.temp_val.lock());
        if Some(tgt) != applied && (cfg.mode != "temp" || last_t.elapsed() > Duration::from_secs(2)) {
            let EneRam { bus, devices } = &mut ram;
            let r: anyhow::Result<()> = devices.iter_mut().try_for_each(|d| d.set_effect(bus, tgt.0, tgt.1, tgt.2));
            match r {
                Ok(()) => {
                    applied = Some(tgt);
                    last_t = Instant::now();
                }
                Err(e) => log(&format!("Lỗi ghi LED RAM: {e}")),
            }
        }
        sh.ram_sig.wait(Duration::from_secs(1));
    }
}

// -------------------------------------------------------------- LED card --
fn gpu_target(cfg: &Config, tv: Option<f32>) -> (u8, Rgb, u8, u8) {
    if !cfg.gpu.on || cfg.mode == "off" {
        return (G::MODE_STATIC, [0, 0, 0], 3, 10);
    }
    let br = ((cfg.brightness as f32 / 10.0).round() as u8).max(1);
    match cfg.mode.as_str() {
        "effect" => {
            let e = &cfg.effect;
            let m = match e.kind.as_str() {
                "pulse" => G::MODE_BREATHING,
                "blink" => G::MODE_FLASHING,
                "cycle" | "wave" => G::MODE_CYCLE,
                _ => G::MODE_STATIC,
            };
            let sp = 1 + (e.speed.clamp(0, 9) as f32 * 5.0 / 9.0).round() as u8;
            (m, hex2rgb(&e.color), sp, br)
        }
        "temp" => (G::MODE_STATIC, temp_color(cfg, tv).map(|v| v / 8 * 8), 3, br),
        _ => {
            let d = &cfg.direct;
            let m = match d.anim.as_str() {
                "rainbow" | "spectrum" => G::MODE_CYCLE,
                "breathe" => G::MODE_BREATHING,
                _ => G::MODE_STATIC,
            };
            let sp = 1 + ((d.speed.clamp(1, 10) - 1) as f32 * 5.0 / 9.0).round() as u8;
            (m, hex2rgb(&d.color), sp, br)
        }
    }
}

type GpuTgt = (u8, Rgb, u8, u8);

/// Muc tieu cho 6 vung phan cung cua card
fn gpu_targets(cfg: &Config, tv: Option<f32>, ident: Option<usize>) -> [GpuTgt; 6] {
    const BLACK: GpuTgt = (G::MODE_STATIC, [0, 0, 0], 3, 1);
    if let Some(ui) = ident {
        let mut out = [BLACK; 6];
        if let Some(hw) = G::UI_TO_HW.get(ui) {
            out[*hw as usize] = (G::MODE_FLASHING, [255, 255, 255], 5, 10);
        }
        return out;
    }
    let base = gpu_target(cfg, tv);
    let mut out = [base; 6];
    // Tat chung: base = den, nhung vung chinh rieng van sang theo cai dat rieng
    if !cfg.gpu.on {
        return out;
    }
    let br = ((cfg.brightness as f32 / 10.0).round() as u8).max(1);
    for (ui, z) in cfg.gpu_zones.iter().enumerate() {
        let Some(hw) = G::UI_TO_HW.get(ui) else { continue };
        out[*hw as usize] = if !z.on {
            BLACK
        } else if !z.sync {
            let m = match z.anim.as_str() {
                "breathe" => G::MODE_BREATHING,
                "flash" => G::MODE_FLASHING,
                "spectrum" => G::MODE_CYCLE,
                "rainbow" => G::MODE_WAVE,
                _ => G::MODE_STATIC,
            };
            let col = hex2rgb(if z.color.is_empty() { &cfg.direct.color } else { &z.color });
            let sp = 1 + ((z.speed.clamp(1, 10) - 1) as f32 * 5.0 / 9.0).round() as u8;
            (m, col, sp, br)
        } else {
            base
        };
    }
    out
}

fn gpu_loop(sh: Arc<Shared>) {
    while !sh.stop.load(Ordering::Relaxed) && !sh.cfg.read().gpu.on {
        sh.gpu_sig.wait(Duration::from_secs(1));
    }
    if sh.stop.load(Ordering::Relaxed) {
        return;
    }
    let mut tries = 0;
    let gpu = loop {
        match GpuLed::open() {
            Ok(g) => break g,
            Err(e) => {
                sh.status.write().gpu = crate::i18n::tf("Lỗi: {}", &[&e]);
                if tries == 0 {
                    log(&format!("LED card lỗi: {e}"));
                }
                tries += 1;
                if tries >= 6 {
                    return;
                }
                sh.gpu_sig.wait(Duration::from_secs(10));
                if sh.stop.load(Ordering::Relaxed) {
                    return;
                }
            }
        }
    };
    sh.status.write().gpu = gpu.name.clone();
    let mut applied: Option<[GpuTgt; 6]> = None;
    let mut last_t = Instant::now() - Duration::from_secs(10);
    while !sh.stop.load(Ordering::Relaxed) {
        if sh.yielding.load(Ordering::Relaxed) {
            applied = None;
            sh.gpu_sig.wait(Duration::from_secs(1));
            continue;
        }
        let cfg = sh.cfg.read().clone();
        let ident = sh.ident_key().and_then(|k| k.strip_prefix("gpu").and_then(|i| i.parse::<usize>().ok()));
        let tgt = gpu_targets(&cfg, *sh.temp_val.lock(), ident);
        if Some(tgt) != applied && (cfg.mode != "temp" || ident.is_some() || last_t.elapsed() > Duration::from_secs(1)) {
            // chi gui vung nao doi
            let r: anyhow::Result<()> = (0..6).try_for_each(|z| {
                if applied.map(|a| a[z]) == Some(tgt[z]) {
                    return Ok(());
                }
                let (m, c, sp, br) = tgt[z];
                gpu.set_zone(z as u8, m, c, sp, br)
            });
            match r {
                Ok(()) => {
                    applied = Some(tgt);
                    last_t = Instant::now();
                    sh.status.write().gpu = gpu.name.clone();
                }
                Err(e) => {
                    applied = None;
                    sh.status.write().gpu = crate::i18n::tf("Lỗi ghi: {}", &[&e]);
                    log(&format!("Lỗi ghi LED card: {e}"));
                }
            }
        }
        // dang nhay thu -> thuc day dung luc het de tra lai mau cu
        sh.gpu_sig.wait(if ident.is_some() { Duration::from_millis(300) } else { Duration::from_secs(1) });
    }
}
