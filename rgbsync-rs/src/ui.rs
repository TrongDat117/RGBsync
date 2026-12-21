//! Giao dien GPUI kieu GLACIS: topbar bo tron, trang chu co anh san pham that, LED, cam bien, cai dat.

use crate::config::{Config, Rgb, hex2rgb, hsv, rgb2hex, scale};
use crate::i18n::{tf, tr};
use crate::engine::{Engine, direct_colors, temp_color, temp_value, zone_colors};
use gpui::{
    AnyElement, Context, Div, FontWeight, PathBuilder, canvas, point, Hsla, Image, ImageFormat, InteractiveElement, IntoElement,
    ObjectFit, ParentElement, Render, SharedString, Stateful, StatefulInteractiveElement, Styled, Svg, Window, svg,
    StyledImage, WindowControlArea, div, img, linear_color_stop, linear_gradient, prelude::FluentBuilder, px, rgba,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod lcd_page;
mod lcd_text;
mod help;

// ------------------------------------------------------------------ theme --
#[derive(Clone, Copy)]
struct Theme {
    bg: Hsla,
    panel: Hsla,
    panel2: Hsla,
    line: Hsla,
    text: Hsla,
    text2: Hsla,
    muted: Hsla,
    accent: Hsla,
    accent2: Hsla,
    ok: Hsla,
    bad: Hsla,
    seg_bg: Hsla,
    seg_on: Hsla,
    seg_on_text: Hsla,
    art_bg: Hsla,
    /// vach goc kieu HUD tren tam giap
    tick: Hsla,
    /// muc nhiet 'am' (giua ok va bad)
    warm: Hsla,
}

fn c(v: u32) -> Hsla {
    rgba(v).into()
}

/// Chu goc canh cho tieu de, dieu huong, so lieu lon
const DISPLAY: &str = "Chakra Petch";

/// Giap AORUS: dark = thep xam (gunmetal), light = giap gom trang. Cam AORUS la tin hieu duy nhat
/// (dang chon, dang bat, nut chinh); mau GPU (cyan) chi la vai tro du lieu.
fn theme(dark: bool) -> Theme {
    if dark {
        Theme {
            bg: c(0x0B0C0FFF),
            panel: c(0x15171CF2),
            panel2: c(0x1E2128FF),
            line: c(0x2B2F38FF),
            text: c(0xECEEF2FF),
            text2: c(0xB3B9C5FF),
            muted: c(0x7E8593FF),
            accent: c(0xFF7A1AFF),
            accent2: c(0x35C4E6FF),
            ok: c(0x3DD68CFF),
            bad: c(0xFF4D5EFF),
            seg_bg: c(0x0B0C0FFF),
            seg_on: c(0xFF7A1AFF),
            seg_on_text: c(0x140A02FF),
            art_bg: c(0x101216FF),
            tick: c(0x4A505CFF),
            warm: c(0xF2B33DFF),
        }
    } else {
        Theme {
            bg: c(0xD9DCE1FF),
            panel: c(0xF5F6F8F5),
            panel2: c(0xFFFFFFFF),
            line: c(0xBEC3CBFF),
            text: c(0x14171CFF),
            text2: c(0x3A404BFF),
            muted: c(0x6B7280FF),
            accent: c(0xE8600AFF),
            accent2: c(0x0E8FB3FF),
            ok: c(0x138A57FF),
            bad: c(0xD22F45FF),
            seg_bg: c(0xE2E5E9FF),
            seg_on: c(0xE8600AFF),
            seg_on_text: c(0x140A02FF),
            art_bg: c(0xE9EBEEFF),
            tick: c(0x9AA1ACFF),
            warm: c(0xB07A10FF),
        }
    }
}

/// Ve tam giap: vat goc tren-trai va duoi-phai, vien seam 1px, vach goc HUD.
/// `accent`: them vach cam ngan sau goc vat (tam dieu khien chinh).
fn plate(fill: Hsla, line: Hsla, tick: Hsla, accent: Option<Hsla>, cut: f32, glow: Option<gpui::Background>) -> gpui::Canvas<()> {
    canvas(
        |_, _, _| (),
        move |b, _, win, _| {
            let (x0, y0) = (b.origin.x, b.origin.y);
            let (x1, y1) = (x0 + b.size.width, y0 + b.size.height);
            let k = px(cut);
            let poly = [point(x0 + k, y0), point(x1, y0), point(x1, y1 - k), point(x1 - k, y1), point(x0, y1), point(x0, y0 + k)];
            let mut f = PathBuilder::fill();
            f.add_polygon(&poly, true);
            if let Ok(p) = f.build() {
                win.paint_path(p, fill);
            }
            // anh sang LED that do vao trong khoang (cat theo goc vat)
            if let Some(g) = glow {
                let mut f2 = PathBuilder::fill();
                f2.add_polygon(&poly, true);
                if let Ok(p) = f2.build() {
                    win.paint_path(p, g);
                }
            }
            let mut s = PathBuilder::stroke(px(1.));
            s.add_polygon(&poly, true);
            if let Ok(p) = s.build() {
                win.paint_path(p, line);
            }
            // vach goc: tren-phai va duoi-trai (2 goc khong vat)
            let l = px(9.);
            let i = px(4.);
            let mut t = PathBuilder::stroke(px(1.));
            t.move_to(point(x1 - i - l, y0 + i));
            t.line_to(point(x1 - i, y0 + i));
            t.line_to(point(x1 - i, y0 + i + l));
            t.move_to(point(x0 + i, y1 - i - l));
            t.line_to(point(x0 + i, y1 - i));
            t.line_to(point(x0 + i + l, y1 - i));
            if let Ok(p) = t.build() {
                win.paint_path(p, tick);
            }
            if let Some(a) = accent {
                let mut h = PathBuilder::stroke(px(2.));
                h.move_to(point(x0 + k + px(4.), y0 + px(1.)));
                h.line_to(point(x0 + k + px(34.), y0 + px(1.)));
                if let Ok(p) = h.build() {
                    win.paint_path(p, a);
                }
            }
        },
    )
}

fn col(c: Rgb) -> Hsla {
    rgba(((c[0] as u32) << 24) | ((c[1] as u32) << 16) | ((c[2] as u32) << 8) | 0xFF).into()
}
fn col_a(c: Rgb, a: u8) -> Hsla {
    rgba(((c[0] as u32) << 24) | ((c[1] as u32) << 16) | ((c[2] as u32) << 8) | a as u32).into()
}

// --------------------------------------------------------------- tai san --
// anh san pham: build.rs chep vao OUT_DIR (anh that neu co, khong thi anh trong)
static BOARD_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/board_top.png"));
static RAM_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ram_d41.png"));
static CARD_FRONT_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/card_front.png"));
/// Hinh dong muc "RGB HALO" tren gigabyte.com (GV-N5060AORUS E-8GD): card + quat quay (APNG)
/// + vong halo (GIF) + quang mo, ghep san thanh WebP dong 480x200, 60 khung x 100 ms. GPUI tu phat.
static GPU_HALO_WEBP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/gpu_halo.webp"));

const SWATCHES: [u32; 12] = [
    0xFF0000, 0xFF5A00, 0xFFB000, 0xFFF200, 0x5CFF00, 0x00FF7A, 0x00E5FF, 0x00A2FF, 0x2E4BFF, 0x8A2EFF,
    0xFF2EC8, 0xFFFFFF,
];

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Led,
    Sensors,
    Lcd,
    Settings,
}

pub struct RgbApp {
    eng: Arc<Engine>,
    page: Page,
    t0: Instant,
    board_img: Arc<Image>,
    card_img: Arc<Image>,
    ram_img: Arc<Image>,
    gpu_halo: Arc<Image>,
    toast: Option<(String, Instant)>,
    autostart: bool,
    /// trang LED: false = che do chung, true = tung vung
    led_zones: bool,
    zone_sel: &'static str,
    /// o chon mau dang mo dai mau tu do (theo id)
    picker: Option<&'static str>,
    /// bieu do trang Cam bien: 0 nhiet, 1 tai, 2 o dia
    chart_kind: u8,
    /// trang man hinh tan: thanh phan dang chon, dang keo, anh xem truoc
    lcd_sel: Option<usize>,
    lcd_drag: Option<lcd_page::LcdDrag>,
    lcd_img: Option<Arc<gpui::RenderImage>>,
    lcd_thumbs: Option<(String, Vec<Arc<gpui::RenderImage>>)>,
    lcd_msg: String,
    lcd_text: Option<lcd_text::TextEdit>,
    lcd_hist: Vec<lcd_page::LcdSnap>,
    lcd_fut: Vec<lcd_page::LcdSnap>,
    lcd_focus: gpui::FocusHandle,
    /// tab ben phai trang man tan: 0 thanh phan, 1 mau, 2 cai dat
    lcd_tab: u8,
    lcd_scrub: Option<lcd_page::LcdScrub>,
    /// tro giup dang mo: muc nao
    help: Option<u8>,
    app_focus: gpui::FocusHandle,
}

/// (khoa vung, id cong tac, ten, nhom 0 = cong ARGB main, 1 = 12V main, 2 = card)
const ZONE_LIST: [(&str, &str, &str, u8); 10] = [
    ("d1", "zon-d1", "D_LED1", 0),
    ("d2", "zon-d2", "D_LED2", 0),
    ("d3", "zon-d3", "D_LED3", 0),
    ("d4", "zon-d4", "D_LED4", 0),
    // ten dich luc hien (tr)
    ("12v", "zon-12v", "LED 12V (4 chân)", 1),
    ("gpu0", "zon-g0", "Quạt trái", 2),
    ("gpu1", "zon-g1", "Quạt giữa", 2),
    ("gpu2", "zon-g2", "Quạt phải", 2),
    ("gpu3", "zon-g3", "LED cạnh / logo", 2),
    ("gpu4", "zon-g4", "Backplate", 2),
];

impl RgbApp {
    pub fn new(eng: Arc<Engine>, cx: &mut Context<Self>) -> Self {
        // lam tuoi giao dien: 15 khung/giay khi co hoat anh, con lai 1 lan/giay
        cx.spawn(async move |this, cx| {
            loop {
                let fast = this
                    .update(cx, |v, _| v.animating())
                    .unwrap_or(false);
                cx.background_executor()
                    .timer(if fast { Duration::from_millis(66) } else { Duration::from_millis(1000) })
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        let page = match std::env::args().skip_while(|a| a != "--page").nth(1).as_deref() {
            Some("led") => Page::Led,
            Some("sensors") => Page::Sensors,
            Some("settings") => Page::Settings,
            Some("lcd") => Page::Lcd,
            _ => Page::Home,
        };
        Self {
            eng,
            page,
            t0: Instant::now(),
            board_img: Arc::new(Image::from_bytes(ImageFormat::Png, BOARD_PNG.to_vec())),
            card_img: Arc::new(Image::from_bytes(ImageFormat::Png, CARD_FRONT_PNG.to_vec())),
            ram_img: Arc::new(Image::from_bytes(ImageFormat::Png, RAM_PNG.to_vec())),
            gpu_halo: Arc::new(Image::from_bytes(ImageFormat::Webp, GPU_HALO_WEBP.to_vec())),
            toast: None,
            autostart: crate::sys::autostart_enabled(),
            led_zones: std::env::args().any(|a| a == "--zones"),
            zone_sel: "d2",
            picker: std::env::args().any(|a| a == "--picker").then_some("ecol"),
            chart_kind: if std::env::args().any(|a| a == "--chart-disk") { 2 } else { 0 },
            lcd_sel: None,
            lcd_drag: None,
            lcd_img: None,
            lcd_thumbs: None,
            lcd_msg: String::new(),
            lcd_text: None,
            lcd_hist: Vec::new(),
            lcd_fut: Vec::new(),
            lcd_focus: cx.focus_handle(),
            lcd_tab: 0,
            lcd_scrub: None,
            help: None,
            app_focus: cx.focus_handle(),
        }
    }

    fn animating(&self) -> bool {
        if self.page == Page::Lcd {
            return self.lcd_drag.is_some() || self.lcd_scrub.is_some() || self.lcd_animating();
        }
        if !matches!(self.page, Page::Home | Page::Led) {
            return false;
        }
        let cfg = self.eng.cfg();
        match cfg.mode.as_str() {
            "effect" => cfg.effect.kind != "static",
            "direct" => cfg.direct.anim != "solid",
            _ => false,
        }
    }

    fn set<F: FnOnce(&mut Config) + 'static>(&self, f: F) {
        self.eng.update(f);
    }

    // ---------------------------------------------------- mau preview --
    /// Mau LED gia lap cho thiet bi (n LED) theo cau hinh hien tai
    fn preview(&self, cfg: &Config, dev: &str, n: usize) -> Vec<Rgb> {
        let t = self.t0.elapsed().as_secs_f32();
        let k = (cfg.brightness as f32 / 100.0).max(0.15);
        let off = cfg.mode == "off" || (dev == "ram" && !cfg.ram.on) || (dev.starts_with("gpu") && !cfg.gpu.on);
        if off {
            return vec![[0, 0, 0]; n];
        }
        // vung chinh rieng (cong main / vung card)
        if let Some(z) = cfg.zone(dev) {
            if !z.on {
                return vec![[0, 0, 0]; n];
            }
            if !z.sync {
                return zone_colors(cfg, z, n, t, k);
            }
        }
        match cfg.mode.as_str() {
            "effect" => {
                let e = &cfg.effect;
                let base = hex2rgb(&e.color);
                let sp = 0.3 + e.speed.clamp(0, 9) as f32 * 0.25;
                match e.kind.as_str() {
                    "pulse" => vec![scale(base, k * (0.1 + 0.9 * (0.5 - 0.5 * (t * sp * 2.0).cos()))); n],
                    "blink" => vec![if (t * sp * 1.5).fract() < 0.5 { scale(base, k) } else { [0, 0, 0] }; n],
                    "cycle" => vec![scale(hsv(t * sp * 0.1, 1.0, 1.0), k); n],
                    "wave" => (0..n).map(|i| scale(hsv(i as f32 / n as f32 + t * sp * 0.15, 1.0, 1.0), k)).collect(),
                    _ => vec![scale(base, k); n],
                }
            }
            "temp" => {
                let v = temp_value(cfg, &self.eng.sensors());
                vec![scale(temp_color(cfg, v), k); n]
            }
            _ => {
                let ph = t * cfg.direct.speed.clamp(1, 10) as f32 / 10.0;
                direct_colors(cfg, &cfg.direct.anim, n, ph, k)
            }
        }
    }

    fn mode_summary(cfg: &Config) -> String {
        let eff = |k: &str| match k {
            "static" => tr("Tĩnh"),
            "pulse" => tr("Thở"),
            "blink" => tr("Nhấp nháy"),
            "cycle" => tr("Đổi màu"),
            "wave" => tr("Sóng"),
            _ => "?",
        };
        let anim = |k: &str| match k {
            "solid" => tr("Một màu"),
            "rainbow" => tr("Cầu vồng"),
            "spectrum" => tr("Phổ màu"),
            "breathe" => tr("Thở"),
            "gradient" => tr("Chuyển sắc"),
            _ => "?",
        };
        match cfg.mode.as_str() {
            "effect" => tf("Hiệu ứng chip · {}", &[&eff(&cfg.effect.kind)]),
            "direct" => tf("Trực tiếp · {}", &[&anim(&cfg.direct.anim)]),
            "temp" => tf("Theo nhiệt độ {}", &[&cfg.temp.source.to_uppercase()]),
            _ => tr("Tắt đèn").into(),
        }
    }
}

// -------------------------------------------------------------- widget --
/// Tam giap (thay the hop bo tron)
fn panel(t: &Theme) -> Div {
    div().relative().child(plate(t.panel, t.line, t.tick, None, 14., None).absolute().inset_0())
}

/// Tam giap dang dieu khien chinh: co vach cam
fn panel_hot(t: &Theme) -> Div {
    div().relative().child(plate(t.panel, t.line, t.tick, Some(t.accent), 14., None).absolute().inset_0())
}

/// Khoang chua anh san pham (vat goc nho hon, nen toi hon)
fn bay(t: &Theme) -> Div {
    bay_glow(t, None)
}

/// Khoang anh co anh sang LED (gradient) to ben trong tam vat goc
fn bay_glow(t: &Theme, glow: Option<gpui::Background>) -> Div {
    div().relative().child(plate(t.art_bg, t.line, t.tick, None, 10., glow).absolute().inset_0())
}

fn label(t: &Theme, s: impl Into<SharedString>) -> Div {
    div().text_size(px(12.5)).text_color(t.text2).font_weight(FontWeight::MEDIUM).child(s.into())
}

/// Tieu de tam giap: chu goc canh
fn title(t: &Theme, s: impl Into<SharedString>) -> Div {
    div().font_family(DISPLAY).text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(t.text).child(s.into())
}

fn icon(name: &str, size: f32, color: Hsla) -> Svg {
    svg().path(format!("icons/{name}.svg")).size(px(size)).flex_none().text_color(color)
}

fn icon_btn(t: &Theme, id: &'static str, ic: &str) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(2.))
        .cursor_pointer()
        .hover(|s| s.bg(t.panel2))
        .child(icon(ic, 16., t.text2))
}

/// Dong cam bien: icon, ten + phu, so lon co don vi nho, thanh do mong.
/// `lvl`: nguong (am, nong) -> thanh va so doi mau 3 muc.
#[allow(clippy::too_many_arguments)]
fn sensor_row(t: &Theme, ic: &str, name: &str, sub: String, v: Option<f32>, unit: &str, max: f32, color: Hsla, lvl: Option<(f32, f32)>) -> Div {
    let f = (v.unwrap_or(0.0) / max).clamp(0.0, 1.0);
    let bar = lvl.map(|(w, h)| temp_col(t, v, w, h)).unwrap_or(color);
    let num = lvl.map(|(w, h)| temp_text(t, v, w, h)).unwrap_or(t.text);
    div()
        .py(px(12.))
        .flex()
        .flex_col()
        .gap(px(9.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .size(px(34.))
                        .rounded(px(2.))
                        .bg(t.seg_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(ic, 17., t.text2)),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(name.to_string()))
                        .child(div().text_size(px(11.5)).text_color(t.muted).child(sub)),
                )
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(2.))
                        .child(div().font_family(DISPLAY).text_size(px(28.)).font_weight(FontWeight::BOLD).text_color(num).child(fmt(v, 0, "")))
                        .child(div().text_size(px(13.)).text_color(t.muted).child(unit.to_string())),
                ),
        )
        .child(div().h(px(4.)).rounded(px(2.)).bg(t.seg_bg).child(div().h_full().rounded(px(2.)).bg(bar).w(gpui::relative(f))))
}

/// Nhan "Chinh den ›" hien khi re chuot vao khoang anh
fn go_hint(t: &Theme, group: &'static str, text: &'static str) -> Div {
    div()
        .absolute()
        .top(px(10.))
        .right(px(12.))
        .flex()
        .items_center()
        .gap(px(2.))
        .px(px(8.))
        .py(px(3.))
        .bg(t.panel2)
        .border_1()
        .border_color(t.line)
        .text_size(px(11.5))
        .text_color(t.text)
        .opacity(0.)
        .group_hover(group, |s| s.opacity(1.))
        .child(text)
        .child(icon("chev", 13., t.accent))
}

/// Dong cam bien bam duoc -> sang trang Cam bien
fn nav_row(id: &'static str, cx: &mut Context<RgbApp>) -> Stateful<Div> {
    div().id(id).cursor_pointer().on_click(cx.listener(|this, _, _, cx| this.go(Page::Sensors, None, cx)))
}

/// Nguong nhiet (am, nong) theo linh kien
const T_CPU: (f32, f32) = (70., 85.);
const T_GPU: (f32, f32) = (70., 83.);
const T_RAM: (f32, f32) = (50., 60.);

/// Mau 3 muc cho thanh do nhiet: binh thuong xanh, am vang, nong do
fn temp_col(t: &Theme, v: Option<f32>, warm: f32, hot: f32) -> Hsla {
    match v {
        Some(x) if x >= hot => t.bad,
        Some(x) if x >= warm => t.warm,
        _ => t.ok,
    }
}

/// Mau chu so nhiet: binh thuong giu mau chu, am/nong to mau
fn temp_text(t: &Theme, v: Option<f32>, warm: f32, hot: f32) -> Hsla {
    match v {
        Some(x) if x >= hot => t.bad,
        Some(x) if x >= warm => t.warm,
        _ => t.text,
    }
}

/// Mot thanh XPG SPECTRIX D41: anh that chup chinh dien (assets/ram_d41.png, nan phang bang
/// tools/ram_photo.py), dai tan quang + 2 o tam giac goc tren de trong suot mot phan;
/// mau LED that ve phia sau dung cac vung do. `shade`: do toi phu len (thanh phia sau).
fn ram_stick(photo: Arc<Image>, colors: &[Rgb], w: f32, shade: u8) -> Div {
    // vung tan quang theo ti le anh (do trong ram_photo.py)
    const BAR_X: (f32, f32) = (0.016, 0.966);
    const BAR_Y: f32 = 0.145;
    const TRI_L: [(f32, f32); 3] = [(0.024, 0.175), (0.093, 0.175), (0.019, 0.355)];
    const TRI_R: [(f32, f32); 3] = [(0.891, 0.165), (0.960, 0.165), (0.977, 0.358)];
    let h = w * RAM_ASPECT;
    let cols: Vec<Rgb> = if colors.is_empty() { vec![[0, 0, 0]] } else { colors.to_vec() };
    let led = move |c: Rgb| -> Hsla {
        if c == [0, 0, 0] {
            rgba(0x5A5F68FF).into() // tan quang tat: xam duc
        } else {
            col(c)
        }
    };
    div()
        .w(px(w))
        .h(px(h))
        .relative()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, win, _| {
                    let p = |fx: f32, fy: f32| point(b.origin.x + px(fx * w), b.origin.y + px(fy * h));
                    let n = cols.len();
                    let seg = (BAR_X.1 - BAR_X.0) / n as f32;
                    for i in 0..n {
                        let a = led(cols[i]);
                        let z = led(cols[(i + 1).min(n - 1)]);
                        let r = gpui::Bounds::new(p(BAR_X.0 + seg * i as f32, 0.), gpui::size(px(seg * w + 0.5), px(BAR_Y * h)));
                        win.paint_quad(gpui::fill(r, linear_gradient(90., linear_color_stop(a, 0.), linear_color_stop(z, 1.))));
                    }
                    for (tri, c) in [(TRI_L, led(cols[0])), (TRI_R, led(cols[n - 1]))] {
                        let mut f = PathBuilder::fill();
                        f.add_polygon(&tri.map(|(x, y)| p(x, y)), true);
                        if let Ok(path) = f.build() {
                            win.paint_path(path, c);
                        }
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .child(img(photo).absolute().inset_0().size_full().object_fit(ObjectFit::Fill))
        .when(shade > 0, |d| d.child(div().absolute().top(px(1.)).bottom_0().left(px(2.)).right(px(2.)).bg(rgba(shade as u32))))
}

/// Ti le cao/rong cua anh ram_d41.png
const RAM_ASPECT: f32 = 148.0 / 440.0;

/// 4 thanh xep chong lech nhau nhu anh san pham: thanh truoc ro, thanh sau toi dan
fn ram_stack(photo: &Arc<Image>, colors: &[Rgb]) -> Div {
    let (w, dx, dy) = (226., 12., 11.);
    let mut d = div().relative().w(px(w + 3. * dx)).h(px(w * RAM_ASPECT + 3. * dy)).mx_auto();
    for k in 0..4 {
        let back = 3 - k; // ve thanh sau truoc
        let shade = [0u8, 0x38, 0x60, 0x80][back];
        d = d.child(
            div()
                .absolute()
                .left(px(back as f32 * dx))
                .top(px((3 - back) as f32 * dy))
                .child(ram_stick(photo.clone(), colors, w, shade)),
        );
    }
    d
}

/// Che do hien tai co dung mau nguoi chon khong
fn uses_color(cfg: &Config) -> bool {
    match cfg.mode.as_str() {
        "effect" => !matches!(cfg.effect.kind.as_str(), "cycle" | "wave"),
        "direct" => !matches!(cfg.direct.anim.as_str(), "rainbow" | "spectrum"),
        _ => false,
    }
}

const DISK_COLORS: [Hsla; 5] = [
    Hsla { h: 0.47, s: 0.75, l: 0.52, a: 1.0 },
    Hsla { h: 0.75, s: 0.80, l: 0.68, a: 1.0 },
    Hsla { h: 0.13, s: 0.90, l: 0.55, a: 1.0 },
    Hsla { h: 0.58, s: 0.85, l: 0.60, a: 1.0 },
    Hsla { h: 0.92, s: 0.75, l: 0.65, a: 1.0 },
];

fn hist_max(h: &[crate::sensors::Sample], f: impl Fn(&crate::sensors::Sample) -> f32) -> Option<f32> {
    h.iter().map(f).filter(|v| !v.is_nan()).reduce(f32::max)
}

fn short_model(m: &str) -> String {
    let m = m.trim_start_matches("Samsung SSD ").trim_start_matches("WDC ").replace(" with Heatsink", "");
    if m.len() > 18 { format!("{}…", &m[..m.char_indices().nth(16).map(|x| x.0).unwrap_or(m.len())]) } else { m }
}

fn group_num(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

/// Bieu do duong (lich su 10 phut, can phai), NaN = dut net
fn line_chart(t: &Theme, series: Vec<(Hsla, Vec<f32>)>, lo: f32, hi: f32, warn: Option<f32>) -> Div {
    const LEFT: f32 = 34.0;
    let h = 160.0;
    let steps: Vec<f32> = (0..=4).map(|i| lo + (hi - lo) * i as f32 / 4.0).collect();
    let grid_c = t.line;
    let warn_c = t.bad.opacity(0.7);
    let n_max = crate::sensors::HIST_LEN;
    let mut d = div().relative().w_full().h(px(h));
    for v in &steps {
        let y = h * (1.0 - (v - lo) / (hi - lo));
        d = d.child(
            div()
                .absolute()
                .left_0()
                .top(px(y - 7.))
                .w(px(LEFT - 6.))
                .text_right()
                .text_size(px(10.5))
                .text_color(t.muted)
                .child(format!("{v:.0}")),
        );
    }
    d.child(
        canvas(
            |_, _, _| (),
            move |b, _, win, _| {
                let x0 = b.origin.x + px(LEFT);
                let w = b.size.width - px(LEFT);
                let yv = |v: f32| b.origin.y + b.size.height * (1.0 - ((v - lo) / (hi - lo)).clamp(0.0, 1.0));
                for v in &steps {
                    let mut p = PathBuilder::stroke(px(1.));
                    p.move_to(point(x0, yv(*v)));
                    p.line_to(point(x0 + w, yv(*v)));
                    if let Ok(p) = p.build() {
                        win.paint_path(p, grid_c);
                    }
                }
                if let Some(wv) = warn {
                    let mut p = PathBuilder::stroke(px(1.5)).dash_array(&[px(5.), px(4.)]);
                    p.move_to(point(x0, yv(wv)));
                    p.line_to(point(x0 + w, yv(wv)));
                    if let Ok(p) = p.build() {
                        win.paint_path(p, warn_c);
                    }
                }
                for (cc, vals) in &series {
                    let n = vals.len();
                    let off = n_max.saturating_sub(n);
                    let mut p = PathBuilder::stroke(px(2.));
                    let mut pen = false;
                    let mut any = false;
                    for (i, v) in vals.iter().enumerate() {
                        if v.is_nan() {
                            pen = false;
                            continue;
                        }
                        let x = x0 + w * ((i + off) as f32 / (n_max - 1) as f32);
                        let pt = point(x, yv(*v));
                        if pen {
                            p.line_to(pt);
                        } else {
                            p.move_to(pt);
                            pen = true;
                        }
                        any = true;
                    }
                    if any {
                        if let Ok(p) = p.build() {
                            win.paint_path(p, *cc);
                        }
                    }
                }
            },
        )
        .absolute()
        .inset_0(),
    )
}

/// RGB -> (hue 0..1, saturation 0..1)
fn rgb_hs(c: Rgb) -> (f32, f32) {
    let [r, g, b] = c.map(|x| x as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    if d < 1e-4 || mx <= 0.0 {
        return (0.0, 0.0);
    }
    let h = if mx == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, d / mx)
}

fn fmt(v: Option<f32>, d: usize, unit: &str) -> String {
    v.map(|v| format!("{v:.d$}{unit}")).unwrap_or_else(|| "—".into())
}

impl RgbApp {
    fn seg<T: Clone + PartialEq + 'static>(
        &self,
        t: &Theme,
        id: &'static str,
        items: &[(T, &'static str)],
        cur: T,
        on: impl Fn(&mut Config, T) + Clone + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .p(px(3.))
            .gap(px(2.))
            .rounded(px(2.))
            .bg(t.seg_bg)
            .children(items.iter().enumerate().map(|(i, (v, name))| {
                let sel = *v == cur;
                let v = v.clone();
                let on = on.clone();
                div()
                    .id((id, i))
                    .flex_1()
                    .px(px(12.))
                    .py(px(7.))
                    .rounded(px(2.))
                    .text_size(px(12.5))
                    .text_center()
                    .cursor_pointer()
                    .when(sel, |d| d.bg(t.seg_on).text_color(t.seg_on_text).font_weight(FontWeight::SEMIBOLD))
                    .when(!sel, |d| d.text_color(t.text2).hover(|s| s.bg(t.panel2)))
                    .child(*name)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let v = v.clone();
                        let on = on.clone();
                        this.set(move |c| on(c, v));
                        cx.notify();
                    }))
            }))
    }

    /// thanh 10 nac (toc do / do sang)
    fn steps(
        &self,
        t: &Theme,
        id: &'static str,
        n: i32,
        cur: i32,
        on: impl Fn(&mut Config, i32) + Clone + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        // vung bam cao 24px, vach hien thi chi 8px (khong to dam ca khoi)
        div().flex().gap(px(3.)).children((1..=n).map(|i| {
            let on = on.clone();
            let filled = i <= cur;
            div()
                .id((id, i as usize))
                .flex_1()
                .h(px(24.))
                .flex()
                .items_center()
                .cursor_pointer()
                .child(
                    div()
                        .w_full()
                        .h(px(8.))
                        .rounded(px(4.))
                        .bg(if filled { t.accent } else { t.seg_bg })
                        .when(!filled, |d| d.hover(|s| s.bg(t.line))),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let on = on.clone();
                    this.set(move |c| on(c, i));
                    cx.notify();
                }))
        }))
    }

    fn swatches(
        &self,
        t: &Theme,
        id: &'static str,
        cur: &str,
        on: impl Fn(&mut Config, String) + Clone + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        let cur = cur.to_uppercase();
        let open = self.picker == Some(id);
        let custom = !SWATCHES.iter().any(|v| format!("#{v:06X}") == cur);
        let row = div().flex().flex_wrap().gap(px(6.)).items_center().children(SWATCHES.iter().enumerate().map(|(i, v)| {
            let hex = format!("#{v:06X}");
            let sel = hex == cur;
            let on = on.clone();
            let h2 = hex.clone();
            div()
                .id((id, i))
                .size(px(24.))
                .rounded(px(2.))
                .cursor_pointer()
                .bg(c((v << 8) | 0xFF))
                .border_2()
                .border_color(if sel { t.text } else { t.line })
                .on_click(cx.listener(move |this, _, _, cx| {
                    let on = on.clone();
                    let h = h2.clone();
                    this.set(move |c| on(c, h));
                    cx.notify();
                }))
        }))
        // o "tu chon": hien mau dang dung neu khong nam trong bang, bam de mo dai mau
        .child(
            div()
                .id((id, 99usize))
                .ml(px(6.))
                .h(px(24.))
                .pl(px(4.))
                .pr(px(10.))
                .rounded(px(2.))
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .border_1()
                .border_color(if open || custom { t.text } else { t.line })
                .bg(t.seg_bg)
                .hover(|s| s.bg(t.panel2))
                .child(div().size(px(16.)).rounded(px(5.)).bg(col(hex2rgb(&cur))))
                .child(div().text_size(px(12.)).text_color(t.text2).child(cur.clone()))
                .child(icon(if open { "up" } else { "chev" }, 12., t.muted))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.picker = if this.picker == Some(id) { None } else { Some(id) };
                    cx.notify();
                })),
        );
        if !open {
            return row;
        }
        // dai mau (hue) + do dam (saturation); do sang de cho thanh Do sang chung
        let (h, s) = rgb_hs(hex2rgb(&cur));
        const NH: usize = 60;
        const NS: usize = 12;
        let hsel = ((h * NH as f32).round() as usize) % NH;
        let ssel = (s * (NS - 1) as f32).round() as usize;
        let cell = |key: usize, color: Rgb, sel: bool, hex: String, first: bool, last: bool| {
            let on = on.clone();
            div()
                .id((id, key))
                .flex_1()
                .h(px(22.))
                .cursor_pointer()
                .bg(col(color))
                .when(first, |d| d.rounded_l(px(2.)))
                .when(last, |d| d.rounded_r(px(2.)))
                .when(sel, |d| d.border_2().border_color(c(0xFFFFFFFF)).rounded(px(4.)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let on = on.clone();
                    let h = hex.clone();
                    this.set(move |c| on(c, h));
                    cx.notify();
                }))
        };
        let s_use = if s < 0.05 { 1.0 } else { s };
        let hue_row = div().flex().children((0..NH).map(|i| {
            let cc = hsv(i as f32 / NH as f32, 1.0, 1.0);
            cell(100 + i, cc, i == hsel && s >= 0.05, rgb2hex(hsv(i as f32 / NH as f32, s_use, 1.0)), i == 0, i == NH - 1)
        }));
        let sat_row = div().flex().gap(px(3.)).children((0..NS).map(|j| {
            let cc = hsv(h, j as f32 / (NS - 1) as f32, 1.0);
            cell(200 + j, cc, j == ssel, rgb2hex(cc), true, true)
        }));
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(row)
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(2.))
                    .bg(t.seg_bg)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(div().text_size(px(11.5)).text_color(t.muted).child(tr("Dải màu")))
                    .child(hue_row)
                    .child(div().text_size(px(11.5)).text_color(t.muted).child(tr("Độ đậm (trái = trắng)")))
                    .child(sat_row),
            )
    }

    fn toggle(&self, t: &Theme, id: &'static str, on: bool, f: impl Fn(&mut Config) + Clone + 'static, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id(id)
            .w(px(40.))
            .h(px(22.))
            .rounded(px(2.))
            .p(px(3.))
            .cursor_pointer()
            .flex()
            .when(on, |d| d.bg(t.accent).justify_end())
            .when(!on, |d| d.bg(t.seg_bg))
            .child(div().size(px(16.)).rounded(px(2.)).bg(c(0xFFFFFFFF)))
            .on_click(cx.listener(move |this, _, _, cx| {
                let f = f.clone();
                this.set(move |c| f(c));
                cx.notify();
            }))
    }

    /// Trang chu: doi che do, mau, do sang ngay tai cho
    fn quick_controls(&self, t: &Theme, cfg: &Config, board_c: &[Rgb], cx: &mut Context<Self>) -> Div {
        let modes = [("effect".to_string(), tr("Hiệu ứng")), ("direct".into(), tr("Trực tiếp")), ("temp".into(), tr("Nhiệt độ")), ("off".into(), tr("Tắt"))];
        let mut p = panel_hot(t)
            .flex_1()
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(title(t, tr("Điều khiển nhanh")))
                    .child(
                        div()
                            .id("more")
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .text_size(px(12.))
                            .text_color(t.text2)
                            .cursor_pointer()
                            .hover(|s| s.text_color(t.text))
                            .child(tr("Chi tiết"))
                            .child(icon("chev", 14., t.muted))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.page = Page::Led;
                                cx.notify();
                            })),
                    ),
            )
            .child(self.seg(t, "qmode", &modes, cfg.mode.clone(), |c, v| c.mode = v, cx));
        match cfg.mode.as_str() {
            "effect" if uses_color(cfg) => p = p.child(self.swatches(t, "qcol", &cfg.effect.color, |c, v| c.effect.color = v, cx)),
            "direct" if uses_color(cfg) => p = p.child(self.swatches(t, "qcol", &cfg.direct.color, |c, v| c.direct.color = v, cx)),
            "effect" | "direct" => p = p.child(div().text_size(px(12.)).text_color(t.muted).child(tr("Hiệu ứng này tự chạy hết dải màu."))),
            _ => {}
        }
        if cfg.mode != "off" {
            let b = (cfg.brightness / 10).clamp(1, 10);
            p = p.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(12.))
                            .child(div().text_color(t.text2).child(tr("Độ sáng")))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("{}%", cfg.brightness))),
                    )
                    .child(self.steps(t, "qbr", 10, b, |c, v| c.brightness = v * 10, cx)),
            );
        }
        p.child(div().flex_1()).child(Self::led_bar(board_c, 6.))
    }

    /// Logo = vong 8 LED dang chay theo mau that
    fn brand_mark(&self, cfg: &Config) -> Div {
        let cs = self.preview(cfg, "d2", 8);
        let mut d = div().size(px(26.)).relative();
        for (i, cc) in cs.iter().enumerate() {
            let a = i as f32 / 8.0 * std::f32::consts::TAU;
            let (x, y) = (13.0 + 9.5 * a.cos() - 3.0, 13.0 + 9.5 * a.sin() - 3.0);
            let lit = if *cc == [0, 0, 0] { c(0xFFFFFF22) } else { col(*cc) };
            d = d.child(div().absolute().left(px(x)).top(px(y)).size(px(6.)).rounded(px(3.)).bg(lit));
        }
        d
    }

    fn led_bar(colors: &[Rgb], h: f32) -> Div {
        div().flex().gap(px(2.)).h(px(h)).children(colors.iter().map(|c| {
            div().flex_1().h_full().rounded(px(2.)).bg(col(*c))
        }))
    }

    /// Tab trang LED: che do chung / tung vung (trang thai giao dien, khong luu cau hinh)
    fn led_tabs(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let tab = |i: usize, name: &'static str, sel: bool| {
            div()
                .id(("ledtab", i))
                .pb(px(8.))
                .border_b_2()
                .border_color(if sel { t.accent } else { c(0x00000000) })
                .text_size(px(14.))
                .cursor_pointer()
                .when(sel, |d| d.font_weight(FontWeight::SEMIBOLD))
                .when(!sel, |d| d.text_color(t.muted).hover(|s| s.text_color(t.text)))
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.led_zones = i == 1;
                    cx.notify();
                }))
        };
        div()
            .flex()
            .gap(px(22.))
            .border_b_1()
            .border_color(t.line)
            .child(tab(0, tr("Chế độ chung"), !self.led_zones))
            .child(tab(1, tr("Từng vùng"), self.led_zones))
    }

    /// Danh sach vung (cong tren main, vung tren card) + bang chinh vung dang chon
    fn zones_view(&self, t: &Theme, cfg: &Config, st: &crate::engine::Status, cx: &mut Context<Self>) -> Div {
        let present = |k: &str| !k.starts_with('d') || st.board_headers.is_empty() || st.board_headers.iter().any(|x| x == k);
        let zones: Vec<_> = ZONE_LIST.iter().filter(|z| present(z.0)).collect();
        let sel = zones.iter().find(|z| z.0 == self.zone_sel).copied().unwrap_or(zones[0]);

        // ---- cot trai: danh sach
        let mut list = div().w(px(300.)).flex().flex_col().gap(px(6.));
        let mut last_group = 9u8;
        for (i, &&(key, tid, name, group)) in zones.iter().enumerate() {
            let name = tr(name);
            if group / 2 != last_group / 2 || last_group == 9 {
                list = list.child(
                    div()
                        .mt(px(if last_group == 9 { 0. } else { 8. }))
                        .text_size(px(12.))
                        .text_color(t.muted)
                        .child(if group < 2 { tr("Bo mạch chủ") } else { "Card AORUS 5060" }),
                );
            }
            last_group = group;
            let z = cfg.zone(key).cloned().unwrap_or_default();
            let dot = self.preview(cfg, key, 1)[0];
            let state = if !z.on {
                tr("Tắt")
            } else if z.sync {
                tr("Theo chung")
            } else {
                tr("Riêng")
            };
            let is_sel = key == sel.0;
            list = list.child(
                div()
                    .id(("zrow", i))
                    .h(px(42.))
                    .px(px(12.))
                    .rounded(px(2.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .cursor_pointer()
                    .border_1()
                    .border_color(if is_sel { t.accent } else { t.line })
                    .when(is_sel, |d| d.bg(t.panel2))
                    .when(!is_sel, |d| d.hover(|s| s.bg(t.panel2)))
                    .child(
                        div()
                            .size(px(14.))
                            .rounded(px(2.))
                            .bg(if dot == [0, 0, 0] { t.seg_bg } else { col(dot) })
                            .border_1()
                            .border_color(t.line),
                    )
                    .child(div().flex_1().text_size(px(13.)).font_weight(FontWeight::MEDIUM).child(name))
                    .child(div().text_size(px(11.5)).text_color(if z.sync || !z.on { t.muted } else { t.accent }).child(state))
                    .child(self.toggle(t, tid, z.on, move |c| {
                        if let Some(z) = c.zone_mut(key) {
                            z.on = !z.on;
                        }
                    }, cx))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.zone_sel = key;
                        cx.notify();
                    })),
            );
        }

        // ---- cot phai: chinh vung dang chon
        let (key, _, name, group) = *sel;
        let z = cfg.zone(key).cloned().unwrap_or_default();
        let gname = match group {
            0 => tr("Cổng ARGB 5V (3 chân) trên main"),
            1 => tr("Cổng RGB 12V (4 chân) trên main, cả dải 1 màu"),
            _ => tr("Vùng LED trên card đồ họa"),
        };
        let mut ed = div()
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().font_family(DISPLAY).text_size(px(19.)).font_weight(FontWeight::SEMIBOLD).child(name))
                            .child(div().text_size(px(12.)).text_color(t.muted).child(gname)),
                    )
                    .child(
                        div()
                            .id("ident")
                            .px(px(14.))
                            .py(px(8.))
                            .rounded(px(2.))
                            .border_1()
                            .border_color(t.line)
                            .text_size(px(12.5))
                            .cursor_pointer()
                            .hover(|s| s.bg(t.panel2))
                            .child(tr("Nháy thử vùng này"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.eng.identify(key);
                                this.toast = Some((tf("{}: nháy trắng ~3 giây, các vùng khác tắt tạm.", &[&name]), Instant::now()));
                                cx.notify();
                            })),
                    ),
            );
        if !z.on {
            return div()
                .flex()
                .gap(px(22.))
                .child(list)
                .child(ed.child(div().text_color(t.muted).child(tr("Vùng này đang tắt. Bật công tắc bên trái để chỉnh."))));
        }
        let global_color = if cfg.mode == "effect" { cfg.effect.color.clone() } else { cfg.direct.color.clone() };
        ed = ed.child(label(t, tr("Điều khiển"))).child(self.seg(
            t,
            "zsync",
            &[(true, tr("Theo chế độ chung")), (false, tr("Chỉnh riêng"))],
            z.sync,
            move |c, v| {
                let gc = global_color.clone();
                if let Some(z) = c.zone_mut(key) {
                    z.sync = v;
                    if !v && z.color.is_empty() {
                        z.color = gc;
                    }
                }
            },
            cx,
        ));
        if z.sync {
            ed = ed.child(
                div()
                    .text_size(px(12.5))
                    .text_color(t.text2)
                    .child(tf("Đang chạy theo: {}.", &[&Self::mode_summary(cfg)])),
            );
        } else {
            let mut anims: Vec<(String, &'static str)> = vec![
                ("solid".into(), tr("Một màu")),
                ("breathe".into(), tr("Thở")),
                ("flash".into(), tr("Nhấp nháy")),
                ("spectrum".into(), tr("Đổi màu")),
            ];
            if group != 1 {
                anims.push(("rainbow".into(), if group == 2 { tr("Sóng") } else { tr("Cầu vồng") }));
            }
            ed = ed.child(label(t, tr("Hiệu ứng"))).child(self.seg(t, "zanim", &anims, z.anim.clone(), move |c, v| {
                if let Some(z) = c.zone_mut(key) {
                    z.anim = v;
                }
            }, cx));
            if matches!(z.anim.as_str(), "solid" | "breathe" | "flash") {
                ed = ed.child(label(t, tr("Màu"))).child(self.swatches(t, "zcol", &z.color, move |c, v| {
                    if let Some(z) = c.zone_mut(key) {
                        z.color = v;
                    }
                }, cx));
            }
            if z.anim != "solid" {
                ed = ed.child(label(t, tf("Tốc độ · {}", &[&z.speed]))).child(self.steps(t, "zsp", 10, z.speed, move |c, v| {
                    if let Some(z) = c.zone_mut(key) {
                        z.speed = v;
                    }
                }, cx));
            }
            if group == 2 {
                ed = ed.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(t.muted)
                        .child(tr("Card tự chạy hiệu ứng; độ sáng lấy theo độ sáng chung.")),
                );
            }
        }
        ed = ed.child(div().flex_1()).child(Self::led_bar(&self.preview(cfg, key, 30), 10.));
        div().flex().gap(px(22.)).child(list).child(ed)
    }
}

// --------------------------------------------------------------- render --
impl Render for RgbApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg = self.eng.cfg();
        let t = theme(cfg.ui_theme != "light");
        if let Some((_, at)) = &self.toast {
            if at.elapsed() > Duration::from_secs(3) {
                self.toast = None;
            }
        }
        self.eng
            .sensors
            .want_detail
            .store(self.page == Page::Sensors, std::sync::atomic::Ordering::Relaxed);
        if self.page == Page::Lcd {
            self.refresh_lcd_preview(&cfg, window, cx);
            // nhan Ctrl+Z / Ctrl+Y (app khong co o nhap chu nao)
            if !self.lcd_focus.is_focused(window) {
                window.focus(&self.lcd_focus, cx);
            }
        } else if window.focused(cx).is_none() {
            // de F1 / Esc toi duoc o moi trang
            window.focus(&self.app_focus, cx);
        }
        let body: AnyElement = match self.page {
            Page::Home => self.page_home(&t, &cfg, cx).into_any_element(),
            Page::Led => self.page_led(&t, &cfg, cx).into_any_element(),
            Page::Sensors => self.page_sensors(&t, cx).into_any_element(),
            Page::Lcd => self.page_lcd(&t, &cfg, cx).into_any_element(),
            Page::Settings => self.page_settings(&t, &cfg, cx).into_any_element(),
        };
        let _ = window;
        // anh sang nen = mau LED dang chay (khong phai trang tri co dinh)
        let amb = self.preview(&cfg, "d2", 1)[0];
        let amb_a = if cfg.ui_theme == "light" { 0x22 } else { 0x2A };
        let help = self.help.map(|k| self.help_overlay(&t, k, cx).into_any_element());
        div()
            .id("app-root")
            .track_focus(&self.app_focus)
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, _, cx| match e.keystroke.key.as_str() {
                "f1" => {
                    this.help = if this.help.is_some() { None } else { Some(help::topic_for(this.page)) };
                    cx.notify();
                }
                "escape" if this.help.is_some() => {
                    this.help = None;
                    cx.notify();
                }
                _ => {}
            }))
            .size_full()
            .relative()
            .bg(t.bg)
            .text_color(t.text)
            .font_family("Segoe UI")
            .text_size(px(13.5))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(420.))
                    .bg(linear_gradient(180., linear_color_stop(col_a(amb, amb_a), 0.0), linear_color_stop(c(0x00000000), 1.0))),
            )
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .p(px(14.))
                    .gap(px(14.))
                    .child(self.topbar(&t, &cfg, cx))
                    .child(div().flex_1().min_h_0().child(body)),
            )
            .when_some(self.toast.clone(), |d, (msg, _)| {
                d.child(
                    div().absolute().bottom(px(24.)).left_0().right_0().flex().justify_center().child(
                        div()
                            .px(px(16.))
                            .py(px(10.))
                            .rounded(px(2.))
                            .bg(t.seg_on)
                            .text_color(t.seg_on_text)
                            .child(msg),
                    ),
                )
            })
            .children(help)
    }
}

impl RgbApp {
    fn topbar(&self, t: &Theme, cfg: &Config, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.eng.status();
        let nav = [
            (Page::Home, tr("Trang chủ"), "home"),
            (Page::Led, tr("Đèn LED"), "bulb"),
            (Page::Sensors, tr("Cảm biến"), "thermo"),
            (Page::Lcd, tr("Màn hình tản"), "screen"),
            (Page::Settings, tr("Cài đặt"), "sliders"),
        ];
        let dark = cfg.ui_theme != "light";
        panel(t)
            .h(px(56.))
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(self.brand_mark(cfg))
                    .child(div().font_family(DISPLAY).text_size(px(17.)).font_weight(FontWeight::BOLD).child("RGBSYNC"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(10.))
                            .py(px(4.))
                            .rounded(px(2.))
                            .bg(t.seg_bg)
                            .text_size(px(11.5))
                            .text_color(t.text2)
                            .child(div().size(px(7.)).rounded(px(4.)).bg(if st.board_ok { t.ok } else { t.bad }))
                            .child(if st.board_ok { tr("Bo mạch đã kết nối") } else { tr("Chưa kết nối") }),
                    )
                    // GCC dang mo: app tam ngung ghi den; bam de xem giai thich
                    .when(st.gcc, |d| {
                        d.child(
                            div()
                                .id("gcc-chip")
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .px(px(10.))
                                .py(px(4.))
                                .rounded(px(2.))
                                .cursor_pointer()
                                .bg(t.seg_bg)
                                .border_1()
                                .border_color(t.warm)
                                .text_size(px(11.5))
                                .text_color(t.text)
                                .child(div().size(px(7.)).rounded(px(4.)).bg(t.warm))
                                .child(tr("Đang nhường đèn cho GCC"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.help = Some(help::TOPIC_TROUBLE);
                                    cx.notify();
                                })),
                        )
                    }),
            )
            // vung keo cua so
            .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
            .child(div().flex().gap(px(4.)).children(nav.iter().map(|(p, name, ic)| {
                let sel = *p == self.page;
                let p = *p;
                let fg = if sel { t.text } else { t.text2 };
                div()
                    .id(*name)
                    .relative()
                    .h(px(40.))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .px(px(14.))
                    .cursor_pointer()
                    .font_family(DISPLAY)
                    .text_size(px(13.5))
                    .font_weight(if sel { FontWeight::BOLD } else { FontWeight::MEDIUM })
                    .when(sel, |d| d.bg(t.panel2))
                    .when(!sel, |d| d.hover(|s| s.bg(t.panel2)))
                    .text_color(fg)
                    .child(icon(ic, 15., if sel { t.accent } else { t.muted }))
                    .child(name.to_uppercase())
                    // vach cam duoi muc dang mo
                    .child(div().absolute().left(px(8.)).right(px(8.)).bottom_0().h(px(2.)).when(sel, |d| d.bg(t.accent)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.page = p;
                        cx.notify();
                    }))
            })))
            .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
            .child(
                div()
                    .id("help-btn")
                    .size(px(32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(2.))
                    .cursor_pointer()
                    .font_family(DISPLAY)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(15.))
                    .text_color(if self.help.is_some() { t.accent } else { t.text2 })
                    .hover(|s| s.bg(t.panel2))
                    .child("?")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.help = if this.help.is_some() { None } else { Some(help::topic_for(this.page)) };
                        cx.notify();
                    })),
            )
            .child(
                icon_btn(t, "theme", if dark { "sun" } else { "moon" })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set(move |c| c.ui_theme = if dark { "light".into() } else { "dark".into() });
                        cx.notify();
                    })),
            )
            .child(icon_btn(t, "min", "minus").on_click(|_, window, _| window.minimize_window()))
            .child(
                div()
                    .id("close")
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .pl(px(10.))
                    .pr(px(12.))
                    .h(px(32.))
                    .rounded(px(2.))
                    .cursor_pointer()
                    .bg(t.seg_bg)
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.text2)
                    .hover(|s| s.bg(t.accent).text_color(t.seg_on_text))
                    .child(icon("x", 14., t.text2))
                    .child(if cfg.close_to_tray { tr("Ẩn xuống khay") } else { tr("Thoát") })
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.eng.cfg().close_to_tray {
                            window.remove_window();
                        } else {
                            this.eng.shutdown();
                            cx.quit();
                        }
                    })),
            )
    }

    /// Chuyen trang tu trang chu; `zone`: mo tab Tung vung va chon san vung do
    fn go(&mut self, page: Page, zone: Option<&'static str>, cx: &mut Context<Self>) {
        self.page = page;
        if page == Page::Led {
            self.led_zones = zone.is_some();
            if let Some(z) = zone {
                self.zone_sel = z;
            }
        }
        cx.notify();
    }

    // ------------------------------------------------------------ home --
    fn page_home(&self, t: &Theme, cfg: &Config, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.eng.sensors();
        let st = self.eng.status();
        let board_c = self.preview(cfg, "d1", 24);
        let ram_c = self.preview(cfg, "ram", 8);
        let gpu_c = self.preview(cfg, "gpu", 12);
        let glow = |cs: &[Rgb]| cs.get(cs.len() / 2).copied().unwrap_or([0, 0, 0]);
        div()
            .size_full()
            .flex()
            .gap(px(14.))
            // ---- trai: hinh san pham that
            .child(
                panel(t)
                    .flex_1()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(title(t, tr("Hệ thống của bạn")))
                            .child(div().text_size(px(12.)).text_color(t.text2).child(Self::mode_summary(cfg))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .gap(px(14.))
                            // main
                            .child(
                                bay_glow(t, Some(linear_gradient(180., linear_color_stop(col_a(glow(&board_c), 0x50), 0.), linear_color_stop(c(0x00000000), 0.7))))
                                    .id("bay_board")
                                    .group("bay_board")
                                    .cursor_pointer()
                                    .flex_1()
                                    .overflow_hidden()
                                    .child(go_hint(t, "bay_board", tr("Chỉnh đèn main")))
                                    .on_click(cx.listener(|this, _, _, cx| this.go(Page::Led, Some("d2"), cx)))
                                    .child(
                                        div()
                                            .absolute()
                                            .top(px(16.))
                                            .left(px(16.))
                                            .right(px(16.))
                                            .bottom(px(58.))
                                            .child(img(self.board_img.clone()).size_full().object_fit(ObjectFit::Contain)),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left(px(14.))
                                            .bottom(px(12.))
                                            .flex()
                                            .flex_col()
                                            .child(div().font_family(DISPLAY).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child("B760M AORUS ELITE WIFI6E"))
                                            .child(div().text_size(px(11.)).text_color(t.muted).child(if st.board_product.is_empty() {
                                                "RGB Fusion 2".to_string()
                                            } else {
                                                format!("RGB Fusion 2 · {}", st.board_product)
                                            })),
                                    ),
                            )
                            // card + RAM
                            .child(
                                div()
                                    .w(px(300.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(14.))
                                    .child(
                                        bay_glow(t, Some(linear_gradient(0., linear_color_stop(col_a(glow(&gpu_c), 0x60), 0.), linear_color_stop(c(0x00000000), 0.75))))
                                            .id("bay_gpu")
                                            .group("bay_gpu")
                                            .cursor_pointer()
                                            .flex_1()
                                            .overflow_hidden()
                                            .child(go_hint(t, "bay_gpu", tr("Chỉnh đèn card")))
                                            .on_click(cx.listener(|this, _, _, cx| this.go(Page::Led, Some("gpu0"), cx)))
                                            .child(
                                                div()
                                                    .absolute()
                                                    .top(px(12.))
                                                    .left(px(12.))
                                                    .right(px(12.))
                                                    .bottom(px(54.))
                                                    .child(img(self.gpu_halo.clone()).id("gpu_halo").size_full().object_fit(ObjectFit::Contain)),
                                            )
                                            .child(
                                                div()
                                                    .absolute()
                                                    .left(px(12.))
                                                    .bottom(px(10.))
                                                    .child(div().font_family(DISPLAY).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child("AORUS RTX 5060 ELITE"))
                                                    .child(div().text_size(px(11.)).text_color(t.muted).child(tr(&st.gpu).to_string())),
                                            ),
                                    )
                                    .child(
                                        bay(t)
                                            .id("bay_ram")
                                            .group("bay_ram")
                                            .cursor_pointer()
                                            .child(go_hint(t, "bay_ram", tr("Chỉnh đèn RAM")))
                                            .on_click(cx.listener(|this, _, _, cx| this.go(Page::Led, None, cx)))
                                            .h(px(170.))
                                            .p(px(12.))
                                            .flex()
                                            .flex_col()
                                            .gap(px(8.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_baseline()
                                                    .gap(px(8.))
                                                    .child(div().flex_none().font_family(DISPLAY).font_weight(FontWeight::SEMIBOLD).child("XPG SPECTRIX D41"))
                                                    .child(div().min_w_0().text_size(px(11.)).text_color(t.muted).overflow_hidden().text_ellipsis().whitespace_nowrap().child(tr(&st.ram).to_string())),
                                            )
                                            .child(ram_stack(&self.ram_img, &ram_c)),
                                    ),
                            ),
                    ),
            )
            // ---- phai: so lon + muc
            .child(
                div()
                    .w(px(400.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    // cam bien: 4 dong gon, so lien voi thanh do
                    .child(
                        panel(t)
                            .px(px(18.))
                            .py(px(8.))
                            .flex()
                            .flex_col()
                            .child(nav_row("go_cpu", cx).child(sensor_row(t, "cpu", "CPU", tf("Tải {}", &[&fmt(s.cpu_load, 0, "%")]), s.cpu_temp, "°C", 100., t.accent, Some(T_CPU))))
                            .child(nav_row("go_gpu", cx).child(sensor_row(t, "gpu", "GPU", tf("Tải {} · {}", &[&fmt(s.gpu_load, 0, "%"), &fmt(s.gpu_power, 0, " W")]), s.gpu_temp, "°C", 100., t.accent2, Some(T_GPU))))
                            .child(nav_row("go_ram", cx).child(sensor_row(
                                t,
                                "ram",
                                tr("Bộ nhớ"),
                                {
                                    let used = format!("{} / {}", fmt(s.ram_used_gb, 1, ""), fmt(s.ram_total_gb, 0, " GB"));
                                    match s.ram_temps.iter().copied().reduce(f32::max) {
                                        Some(rt) => format!("{used} · {rt:.0} °C"),
                                        None => used,
                                    }
                                },
                                s.ram_load,
                                "%",
                                100.,
                                c(0x5B8CFFFF),
                                None,
                            ))),
                    )
                    // dieu khien nhanh: viec hay lam nhat ngay tren trang chu
                    .child(self.quick_controls(t, cfg, &board_c, cx)),
            )
    }

    // ------------------------------------------------------------- LED --
    fn page_led(&self, t: &Theme, cfg: &Config, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.eng.status();
        let mode = cfg.mode.clone();
        let modes = [("effect".to_string(), tr("Hiệu ứng chip")), ("direct".into(), tr("Trực tiếp")), ("temp".into(), tr("Theo nhiệt độ")), ("off".into(), tr("Tắt"))];
        let mut main = div()
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(label(t, tr("Chế độ")))
            .child(self.seg(t, "mode", &modes, mode.clone(), |c, v| c.mode = v, cx));

        match mode.as_str() {
            "effect" => {
                let kinds = [
                    ("static".to_string(), tr("Tĩnh")),
                    ("pulse".into(), tr("Thở")),
                    ("blink".into(), tr("Nhấp nháy")),
                    ("cycle".into(), tr("Đổi màu")),
                    ("wave".into(), tr("Sóng")),
                ];
                main = main
                    .child(label(t, tr("Hiệu ứng")))
                    .child(self.seg(t, "ekind", &kinds, cfg.effect.kind.clone(), |c, v| c.effect.kind = v, cx));
                // Doi mau / Song tu chay het dai mau: o chon mau khong co tac dung -> an
                if uses_color(cfg) {
                    main = main.child(label(t, tr("Màu"))).child(self.swatches(t, "ecol", &cfg.effect.color, |c, v| c.effect.color = v, cx));
                }
                main = main
                    .child(label(t, tf("Tốc độ · {}", &[&(cfg.effect.speed + 1)])))
                    .child(self.steps(t, "esp", 10, cfg.effect.speed + 1, |c, v| c.effect.speed = v - 1, cx));
            }
            "direct" => {
                let anims = [
                    ("solid".to_string(), tr("Một màu")),
                    ("rainbow".into(), tr("Cầu vồng")),
                    ("spectrum".into(), tr("Phổ màu")),
                    ("breathe".into(), tr("Thở")),
                    ("gradient".into(), tr("Chuyển sắc")),
                ];
                main = main
                    .child(label(t, tr("Hoạt ảnh (app vẽ từng LED)")))
                    .child(self.seg(t, "anim", &anims, cfg.direct.anim.clone(), |c, v| c.direct.anim = v, cx));
                if uses_color(cfg) {
                    main = main.child(label(t, tr("Màu chính"))).child(self.swatches(t, "dcol", &cfg.direct.color, |c, v| c.direct.color = v, cx));
                }
                if cfg.direct.anim == "gradient" {
                    main = main
                        .child(label(t, tr("Màu thứ hai")))
                        .child(self.swatches(t, "dcol2", &cfg.direct.color2, |c, v| c.direct.color2 = v, cx));
                }
                main = main
                    .child(label(t, tf("Tốc độ · {}", &[&cfg.direct.speed])))
                    .child(self.steps(t, "dsp", 10, cfg.direct.speed, |c, v| c.direct.speed = v, cx));
            }
            "temp" => {
                let srcs = [("cpu".to_string(), "CPU"), ("gpu".into(), "GPU"), ("max".into(), tr("Cao nhất"))];
                let v = temp_value(cfg, &self.eng.sensors());
                main = main
                    .child(label(t, tr("Nguồn nhiệt")))
                    .child(self.seg(t, "tsrc", &srcs, cfg.temp.source.clone(), |c, v| c.temp.source = v, cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(div().size(px(36.)).rounded(px(2.)).bg(col(temp_color(cfg, v))))
                            .child(div().font_family(DISPLAY).text_size(px(26.)).font_weight(FontWeight::BOLD).child(fmt(v, 0, "°C")))
                            .child(
                                div()
                                    .text_color(t.muted)
                                    .text_size(px(12.))
                                    .child(tf("lạnh ≤ {}°  ·  nóng ≥ {}°", &[&cfg.temp.low, &cfg.temp.high])),
                            ),
                    )
                    .child(label(t, tr("Màu lạnh")))
                    .child(self.swatches(t, "tcold", &cfg.temp.cold, |c, v| c.temp.cold = v, cx))
                    .child(label(t, tr("Màu nóng")))
                    .child(self.swatches(t, "thot", &cfg.temp.hot, |c, v| c.temp.hot = v, cx));
            }
            _ => {
                main = main.child(div().text_color(t.muted).child(tr("Tất cả đèn đang tắt (main, RAM, card).")));
            }
        }
        if mode != "off" {
            let b = (cfg.brightness / 10).clamp(1, 10);
            main = main
                .child(label(t, tf("Độ sáng · {}%", &[&cfg.brightness])))
                .child(self.steps(t, "br", 10, b, |c, v| c.brightness = v * 10, cx));
        }

        // ---- cot trai: xem truoc + thiet bi
        let mut prev = panel(t).w(px(340.)).p(px(16.)).flex().flex_col().gap(px(10.)).child(label(t, tr("Xem trước")));
        // chi hien cong ARGB ma main bao la co (D_LED1/D_LED4 khong co tren main nay)
        for (id, name, _, _) in crate::fusion2::ARGB_HEADERS
            .into_iter()
            .filter(|h| st.board_headers.is_empty() || st.board_headers.iter().any(|x| x == h.0))
        {
            let on = cfg.direct.headers.get(id).map(|h| h.z.on).unwrap_or(true);
            prev = prev.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(12.))
                            .child(name)
                            .when(mode == "direct", |d| {
                                d.child(self.toggle(t, id, on, move |c| {
                                    if let Some(h) = c.direct.headers.get_mut(id) {
                                        h.z.on = !h.z.on;
                                    }
                                }, cx))
                            }),
                    )
                    .child(Self::led_bar(&self.preview(cfg, id, 30), 10.)),
            );
        }
        prev = prev
            .child(div().h(px(1.)).bg(t.line))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().flex().flex_col().child("RAM ADATA").child(div().text_size(px(11.)).text_color(t.muted).child(tr(&st.ram).to_string())))
                    .child(self.toggle(t, "led-ram", cfg.ram.on, |c| c.ram.on = !c.ram.on, cx)),
            )
            .child(Self::led_bar(&self.preview(cfg, "ram", 8), 10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().flex().flex_col().child("Card AORUS 5060").child(div().text_size(px(11.)).text_color(t.muted).child(tr(&st.gpu).to_string())))
                    .child(self.toggle(t, "led-gpu", cfg.gpu.on, |c| c.gpu.on = !c.gpu.on, cx)),
            )
            .child(
                bay_glow(t, Some(linear_gradient(0., linear_color_stop(col_a(self.preview(cfg, "gpu", 1)[0], 0x60), 0.), linear_color_stop(c(0x00000000), 0.8))))
                    .h(px(176.))
                    .child(
                        div()
                            .absolute()
                            .top(px(10.))
                            .left(px(10.))
                            .right(px(10.))
                            .bottom(px(10.))
                            .child(img(self.card_img.clone()).size_full().object_fit(ObjectFit::Contain)),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(t.muted)
                    .child(if st.fps > 0.0 { tf("{} khung/giây · {}", &[&format!("{:.0}", st.fps), &tr(&st.board)]) } else { tr(&st.board).to_string() }),
            )
            .when(!st.board_err.is_empty(), |d| d.child(div().text_size(px(11.)).text_color(t.bad).child(st.board_err.clone())));

        let can_save = mode == "effect" && cfg.effect.kind != "wave" && !cfg.board_custom();
        div()
            .size_full()
            .flex()
            .gap(px(14.))
            .child(prev)
            .child(
                panel_hot(t)
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("ledmain")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p(px(22.))
                            .flex()
                            .flex_col()
                            .gap(px(18.))
                            .child(self.led_tabs(t, cx))
                            .child(if self.led_zones { self.zones_view(t, cfg, &st, cx).into_any_element() } else { main.into_any_element() }),
                    )
                    .child(
                        div()
                            .border_t_1()
                            .border_color(t.line)
                            .px(px(22.))
                            .py(px(14.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(12.)).text_color(t.muted).child(if can_save {
                                tr("Lưu vào chip để giữ đèn khi tắt app / khởi động lại.")
                            } else {
                                tr("Chỉ lưu được hiệu ứng chip (trừ Sóng, và khi không chỉnh riêng cổng nào).")
                            }))
                            .child(
                                div()
                                    .id("save")
                                    .px(px(16.))
                                    .py(px(9.))
                                    .rounded(px(2.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(13.))
                                    .when(can_save, |d| d.cursor_pointer().bg(t.accent).text_color(t.seg_on_text).font_family(DISPLAY))
                                    .when(!can_save, |d| d.bg(t.seg_bg).text_color(t.muted))
                                    .child(tr("Lưu vào bo mạch"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if can_save {
                                            let msg = match this.eng.save_to_board() {
                                                Ok(()) => tr("Đã lưu hiệu ứng vào bo mạch.").to_string(),
                                                Err(e) => tr(&e).to_string(),
                                            };
                                            this.toast = Some((msg, Instant::now()));
                                            cx.notify();
                                        }
                                    })),
                            ),
                    ),
            )
    }

    // --------------------------------------------------------- cam bien --
    fn page_sensors(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.eng.sensors();
        let row = |k: &str, v: String| {
            div()
                .flex()
                .justify_between()
                .text_size(px(12.5))
                .py(px(5.))
                .border_b_1()
                .border_color(t.line)
                .child(div().text_color(t.text2).child(k.to_string()))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(v))
        };
        let row_c = |k: &str, v: String, vc: Hsla| row(k, String::new()).child(div().font_weight(FontWeight::SEMIBOLD).text_color(vc).child(v));
        let meter = |v: Option<f32>, max: f32, color: Hsla| {
            let f = (v.unwrap_or(0.0) / max).clamp(0.0, 1.0);
            div().h(px(6.)).rounded(px(3.)).bg(t.seg_bg).child(div().h_full().rounded(px(3.)).bg(color).w(gpui::relative(f)))
        };
        let card = |title: String, sub: String, big: String, big_c: Hsla, m: Div, rows: Vec<Div>| {
            panel(t)
                .flex_1()
                .px(px(18.))
                .py(px(14.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .flex()
                        .items_end()
                        .justify_between()
                        .child(div().flex().flex_col().child(label(t, title)).child(div().text_size(px(11.5)).text_color(t.muted).child(sub)))
                        .child(div().font_family(DISPLAY).text_size(px(32.)).font_weight(FontWeight::BOLD).text_color(big_c).child(big)),
                )
                .child(m)
                .children(rows)
        };
        let cpu_err = if s.cpu_temp.is_none() && !s.cpu_temp_err.is_empty() { format!(" ({})", s.cpu_temp_err) } else { String::new() };
        let (hist, disks, procs) = {
            let e = self.eng.sensors.extra.read();
            (e.hist.iter().copied().collect::<Vec<_>>(), e.disks.clone(), e.procs.clone())
        };
        let ram_c = c(0x5B8CFFFF);
        let stats = div()
            .flex()
            .gap(px(14.))
            .child(card(
                "CPU".into(),
                s.cpu_name.clone(),
                fmt(s.cpu_temp, 0, "°C"),
                temp_text(t, s.cpu_temp, T_CPU.0, T_CPU.1),
                meter(s.cpu_temp, 100., temp_col(t, s.cpu_temp, T_CPU.0, T_CPU.1)),
                vec![
                    row(tr("Tải"), fmt(s.cpu_load, 1, " %")),
                    row(tr("Xung cao nhất"), s.cpu_clock.map(|v| format!("{v} MHz")).unwrap_or("—".into())),
                    row(tr("Cao nhất 10 phút"), fmt(hist_max(&hist, |x| x.cpu_t), 0, " °C")).when(!cpu_err.is_empty(), |d| {
                        d.child(div().text_size(px(11.)).text_color(t.bad).child(cpu_err.clone()))
                    }),
                ],
            ))
            .child(card(
                "GPU".into(),
                s.gpu_name.clone(),
                fmt(s.gpu_temp, 0, "°C"),
                temp_text(t, s.gpu_temp, T_GPU.0, T_GPU.1),
                meter(s.gpu_temp, 100., temp_col(t, s.gpu_temp, T_GPU.0, T_GPU.1)),
                vec![
                    row(tr("Tải · Công suất"), format!("{} · {}", fmt(s.gpu_load, 0, " %"), fmt(s.gpu_power, 0, " W"))),
                    row(tr("Xung · Quạt"), format!("{} · {}", s.gpu_clock.map(|v| format!("{v} MHz")).unwrap_or("—".into()), fmt(s.gpu_fan, 0, " %"))),
                    row("VRAM", format!("{} / {}", fmt(s.gpu_mem_used, 1, ""), fmt(s.gpu_mem_total, 0, " GB"))),
                ],
            ))
            .child(card(
                tr("BỘ NHỚ").into(),
                "4 × XPG SPECTRIX D41 DDR4".into(),
                fmt(s.ram_load, 0, "%"),
                t.text,
                meter(s.ram_load, 100., ram_c),
                vec![
                    row(tr("Đang dùng"), format!("{} / {}", fmt(s.ram_used_gb, 1, ""), fmt(s.ram_total_gb, 0, " GB"))),
                    row_c(
                        tr("Nhiệt độ từng thanh"),
                        if s.ram_temps.is_empty() {
                            tr("— (cần quyền Admin)").to_string()
                        } else {
                            s.ram_temps.iter().map(|v| format!("{v:.0}")).collect::<Vec<_>>().join(" · ") + " °C"
                        },
                        temp_text(t, s.ram_temps.iter().copied().reduce(f32::max), T_RAM.0, T_RAM.1),
                    ),
                    row(tr("Cao nhất 10 phút"), fmt(hist_max(&hist, |x| x.ram_l), 0, " %")),
                ],
            ))
            .child({
                // quat tren main: chi hien cong co so doc
                let mut rows: Vec<Div> = s
                    .fans
                    .iter()
                    .enumerate()
                    .filter_map(|(i, v)| v.map(|r| row(crate::superio::FAN_NAMES[i], if r > 0.0 { format!("{r:.0} RPM") } else { tr("Đứng / không cắm").to_string() })))
                    .collect();
                if rows.is_empty() {
                    rows.push(row(tr("Quạt"), if s.fan_err.is_empty() { "—".into() } else { s.fan_err.clone() }));
                }
                rows.push(row(tr("Mạng xuống · lên"), format!("{} · {}", fmt(s.net_down, 1, ""), fmt(s.net_up, 1, " MB/s"))));
                card(
                    tr("QUẠT · BƠM").into(),
                    tr("Mainboard (CPU_FAN thường là bơm)").into(),
                    s.fans[0].map(|v| format!("{v:.0}")).unwrap_or("—".into()),
                    t.text,
                    meter(s.fans[0], 4000., t.accent),
                    rows,
                )
            });

        // ---- bieu do 10 phut
        let kinds = [(0u8, tr("Nhiệt độ")), (1, tr("Tải")), (2, tr("Ổ đĩa"))];
        let mut series: Vec<(String, Hsla, Vec<f32>, &'static str)> = vec![];
        let (lo, hi, warn) = match self.chart_kind {
            1 => {
                series.push(("CPU".into(), t.accent, hist.iter().map(|x| x.cpu_l).collect(), "%"));
                series.push(("GPU".into(), t.accent2, hist.iter().map(|x| x.gpu_l).collect(), "%"));
                series.push(("RAM".into(), ram_c, hist.iter().map(|x| x.ram_l).collect(), "%"));
                (0., 100., None)
            }
            2 => {
                for (i, d) in disks.iter().enumerate() {
                    let ix = d.index as usize;
                    series.push((short_model(&d.model), DISK_COLORS[i % DISK_COLORS.len()], hist.iter().map(|x| x.disk_t.get(ix).copied().unwrap_or(f32::NAN)).collect(), "°"));
                }
                (20., 80., Some(70.))
            }
            _ => {
                series.push(("CPU".into(), t.accent, hist.iter().map(|x| x.cpu_t).collect(), "°"));
                series.push(("GPU".into(), t.accent2, hist.iter().map(|x| x.gpu_t).collect(), "°"));
                if hist.iter().any(|x| !x.ram_t.is_nan()) {
                    series.push(("RAM".into(), ram_c, hist.iter().map(|x| x.ram_t).collect(), "°"));
                }
                (20., 100., Some(85.))
            }
        };
        let legend = div().flex().flex_wrap().gap(px(14.)).children(series.iter().map(|(name, cc, v, u)| {
            let now = v.iter().rev().find(|x| !x.is_nan()).copied();
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .child(div().w(px(12.)).h(px(3.)).rounded(px(2.)).bg(*cc))
                .child(div().text_color(t.text2).child(name.clone()))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(fmt(now, 0, u)))
        }));
        let chart_panel = panel(t)
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(title(t, tr("10 phút gần đây")))
                    .child(div().w(px(300.)).child(self.ui_seg(t, "chart", &kinds, self.chart_kind, |this, v| this.chart_kind = v, cx))),
            )
            .child(legend)
            .child(line_chart(t, series.iter().map(|(_, cc, v, _)| (*cc, v.clone())).collect(), lo, hi, warn))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .pl(px(34.))
                    .text_size(px(10.5))
                    .text_color(t.muted)
                    .child(tr("−10 phút"))
                    .child(tr("−5 phút"))
                    .child(tr("bây giờ")),
            );

        // ---- o dia
        let mut disk_panel = panel(t).flex_1().p(px(18.)).flex().flex_col().gap(px(10.)).child(
            div().flex().justify_between().items_center().child(title(t, tr("Ổ đĩa"))).child(
                div().text_size(px(11.5)).text_color(t.muted).child(tr("cập nhật 10 giây/lần")),
            ),
        );
        if disks.is_empty() {
            disk_panel = disk_panel.child(div().text_color(t.muted).child(tr("Đang đọc ổ đĩa…")));
        }
        for (i, d) in disks.iter().enumerate() {
            disk_panel = disk_panel.child(self.disk_card(t, d, DISK_COLORS[i % DISK_COLORS.len()]));
        }

        // ---- chuong trinh an RAM
        let total_mb = s.ram_total_gb.map(|g| g * 1024.0).unwrap_or(0.0);
        let mut proc_panel = panel(t)
            .w(px(330.))
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(title(t, tr("Ăn RAM nhiều nhất")));
        if procs.is_empty() {
            proc_panel = proc_panel.child(div().text_color(t.muted).text_size(px(12.)).child(tr("Đang đọc…")));
        }
        for (name, mb, n) in &procs {
            let f = if total_mb > 0.0 { (mb / total_mb).clamp(0.0, 1.0) } else { 0.0 };
            proc_panel = proc_panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(12.5))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.))
                                    .child(div().font_weight(FontWeight::MEDIUM).child(name.clone()))
                                    .when(*n > 1, |d| d.child(div().text_color(t.muted).child(format!("×{n}")))),
                            )
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(if *mb >= 1024.0 { format!("{:.1} GB", mb / 1024.0) } else { format!("{mb:.0} MB") })),
                    )
                    .child(div().h(px(5.)).rounded(px(3.)).bg(t.seg_bg).child(div().h_full().rounded(px(3.)).bg(ram_c).w(gpui::relative(f)))),
            );
        }
        proc_panel = proc_panel.child(div().text_size(px(11.)).text_color(t.muted).child(tr("Gộp theo tên chương trình (×n = số tiến trình).")));

        div()
            .id("sensors_page")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(stats)
            .child(chart_panel)
            .child(div().flex().gap(px(14.)).items_start().child(disk_panel).child(proc_panel))
    }

    /// Doan chon chi doi trang thai giao dien (khong luu cau hinh)
    fn ui_seg<T: Copy + PartialEq + 'static>(
        &self,
        t: &Theme,
        id: &'static str,
        items: &[(T, &'static str)],
        cur: T,
        on: impl Fn(&mut Self, T) + Clone + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        div().flex().p(px(3.)).gap(px(2.)).rounded(px(2.)).bg(t.seg_bg).children(items.iter().enumerate().map(|(i, &(v, name))| {
            let sel = v == cur;
            let on = on.clone();
            div()
                .id((id, i))
                .flex_1()
                .px(px(10.))
                .py(px(6.))
                .rounded(px(2.))
                .text_size(px(12.))
                .text_center()
                .cursor_pointer()
                .when(sel, |d| d.bg(t.seg_on).text_color(t.seg_on_text).font_weight(FontWeight::SEMIBOLD))
                .when(!sel, |d| d.text_color(t.text2).hover(|s| s.bg(t.panel2)))
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    on(this, v);
                    cx.notify();
                }))
        }))
    }

    fn disk_card(&self, t: &Theme, d: &crate::disks::Disk, dot: Hsla) -> Div {
        let warn_at = d.warn_temp.unwrap_or(if d.nvme { 70. } else { 50. }).min(if d.nvme { 75. } else { 55. });
        let hot = d.temp.is_some_and(|v| v >= warn_at);
        let tcol = if hot { t.bad } else { temp_text(t, d.temp, warn_at - 10., warn_at) };
        let mut info: Vec<String> = vec![];
        if let Some(h) = d.health() {
            info.push(tf("Sức khỏe {}%", &[&h]));
        }
        if let Some(w) = d.written_tb {
            info.push(tf("Đã ghi {} TB", &[&format!("{w:.1}")]));
        }
        if let Some(h) = d.hours {
            info.push(tf("{} giờ chạy", &[&group_num(h)]));
        }
        if let Some(sp) = d.spare_pct {
            if sp < 100 {
                info.push(tf("Dự phòng {}%", &[&sp]));
            }
        }
        if !d.nvme && info.is_empty() {
            info.push(tr("HDD: chỉ đọc được nhiệt độ").into());
        }
        let bad = d.critical != 0 || d.media_errors.unwrap_or(0) > 0;
        let health_c = match d.health() {
            Some(h) if h < 50 || bad => t.bad,
            Some(h) if h < 80 => t.accent2,
            Some(_) => t.ok,
            None => t.muted,
        };
        let mut card = div()
            .p(px(12.))
            .rounded(px(2.))
            .border_1()
            .border_color(if hot || bad { t.bad } else { t.line })
            .flex()
            .gap(px(14.))
            .items_center();
        // nhiet do
        card = card.child(
            div()
                .w(px(64.))
                .flex()
                .flex_col()
                .items_center()
                .child(div().font_family(DISPLAY).text_size(px(26.)).font_weight(FontWeight::BOLD).text_color(tcol).child(fmt(d.temp, 0, "°")))
                .child(div().text_size(px(10.5)).text_color(t.muted).child(if hot { tr("NÓNG") } else { tr("nhiệt độ") })),
        );
        let mut mid = div()
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().size(px(8.)).rounded(px(4.)).bg(dot))
                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(d.model.clone()))
                    .child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(5.))
                            .bg(t.seg_bg)
                            .text_size(px(10.5))
                            .text_color(t.text2)
                            .child(if d.nvme { "NVMe" } else { "SATA" }),
                    )
                    .when(d.health().is_some(), |x| {
                        x.child(div().size(px(7.)).rounded(px(4.)).bg(health_c))
                    }),
            )
            .child(div().text_size(px(11.5)).text_color(if bad { t.bad } else { t.muted }).child(if bad {
                tf("{} · CÓ CẢNH BÁO TỪ Ổ", &[&info.join(" · ")])
            } else {
                info.join(" · ")
            }));
        for &(l, tot, used) in &d.volumes {
            let f = (used / tot).clamp(0.0, 1.0);
            let bc = if f > 0.9 { t.bad } else if f > 0.75 { t.accent2 } else { t.ok };
            mid = mid.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(11.5))
                    .child(div().w(px(22.)).font_weight(FontWeight::SEMIBOLD).child(format!("{l}:")))
                    .child(div().flex_1().h(px(6.)).rounded(px(3.)).bg(t.seg_bg).child(div().h_full().rounded(px(3.)).bg(bc).w(gpui::relative(f))))
                    .child(div().w(px(130.)).text_color(t.text2).child(format!("{:.0} / {:.0} GB ({:.0}%)", used, tot, f * 100.0))),
            );
        }
        card.child(mid)
    }

    // ---------------------------------------------------------- cai dat --
    fn page_settings(&self, t: &Theme, cfg: &Config, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.eng.status();
        let item = |title: &str, sub: String, ctl: AnyElement| {
            div()
                .flex()
                .items_center()
                .gap(px(14.))
                .py(px(12.))
                .border_b_1()
                .border_color(t.line)
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
                        .child(div().text_size(px(11.5)).text_color(t.muted).child(sub)),
                )
                .child(ctl)
        };
        let autostart = self.autostart;
        let auto_btn = div()
            .id("autostart")
            .w(px(40.))
            .h(px(22.))
            .rounded(px(2.))
            .p(px(3.))
            .cursor_pointer()
            .flex()
            .when(autostart, |d| d.bg(t.accent).justify_end())
            .when(!autostart, |d| d.bg(t.seg_bg))
            .child(div().size(px(16.)).rounded(px(2.)).bg(c(0xFFFFFFFF)))
            .on_click(cx.listener(move |this, _, _, cx| {
                let r = crate::sys::set_autostart(!autostart);
                this.autostart = crate::sys::autostart_enabled();
                if let Err(e) = r {
                    this.toast = Some((e, Instant::now()));
                }
                cx.notify();
            }));
        let ram_devs = st
            .ram_devices
            .iter()
            .map(|(a, n, l)| format!("0x{a:02X} {n} ({l} LED)"))
            .collect::<Vec<_>>()
            .join(" · ");
        div()
            .size_full()
            .flex()
            .gap(px(14.))
            .child(
                panel(t)
                    .flex_1()
                    .p(px(22.))
                    .flex()
                    .flex_col()
                    .child(label(t, tr("Ứng dụng")))
                    .child(item(tr("Khởi động cùng Windows"), tr("Chạy nền với quyền Admin khi đăng nhập").into(), auto_btn.into_any_element()))
                    .child(item(
                        tr("Đóng vào khay hệ thống"),
                        tr("Nút ĐÓNG chỉ ẩn cửa sổ, đèn vẫn chạy").into(),
                        self.toggle(t, "tray", cfg.close_to_tray, |c| c.close_to_tray = !c.close_to_tray, cx).into_any_element(),
                    ))
                    .child(item(
                        tr("Tự nhường đèn cho GCC"),
                        tr("Khi Gigabyte Control Center đang mở, app ngừng ghi đèn để không giành nhau; tắt GCC thì tự áp lại").into(),
                        self.toggle(t, "ygcc", cfg.yield_gcc, |c| c.yield_gcc = !c.yield_gcc, cx).into_any_element(),
                    ))
                    .child(item(
                        "Ngôn ngữ · Language",
                        tr("Ngôn ngữ giao diện").into(),
                        self.seg(
                            t,
                            "lang",
                            &[("vi".to_string(), "Tiếng Việt"), ("en".to_string(), "English")],
                            cfg.lang.clone(),
                            |c, v| {
                                crate::i18n::set_lang(&v);
                                c.lang = v;
                            },
                            cx,
                        )
                        .w(px(220.))
                        .into_any_element(),
                    ))
                    .child(item(
                        tr("Đèn RAM"),
                        tr(&st.ram).to_string(),
                        self.toggle(t, "s-ram", cfg.ram.on, |c| c.ram.on = !c.ram.on, cx).into_any_element(),
                    ))
                    .child(item(
                        tr("Đèn card đồ họa"),
                        tr(&st.gpu).to_string(),
                        self.toggle(t, "s-gpu", cfg.gpu.on, |c| c.gpu.on = !c.gpu.on, cx).into_any_element(),
                    )),
            )
            .child(
                panel(t)
                    .w(px(420.))
                    .p(px(22.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(label(t, tr("Thiết bị")))
                    .child(div().child(tf("Bo mạch: {}", &[&if st.board_ok { "RGB Fusion 2 (ITE 048D:5711)" } else { tr("chưa kết nối") }])))
                    .child(div().text_size(px(12.)).text_color(t.muted).child(st.board_product.clone()))
                    .child(div().child(format!("RAM: {}", tr(&st.ram))))
                    .child(div().text_size(px(12.)).text_color(t.muted).child(ram_devs))
                    .child(div().child(format!("Card: {}", tr(&st.gpu))))
                    .child(div().flex_1())
                    .child(div().text_size(px(11.)).text_color(t.muted).child(tf(
                        "RGBsync (Rust + GPUI) · cấu hình: {}",
                        &[&crate::config::dir().join("config.json").display()],
                    )))
                    .child(div().text_size(px(11.)).text_color(t.muted).child(tf("Màu hiện tại: {}", &[&rgb2hex(hex2rgb(&cfg.effect.color))]))),
            )
    }
}
