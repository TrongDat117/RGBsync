//! Giao dien GPUI kieu GLACIS: topbar bo tron, trang chu co anh san pham that, LED, cam bien, cai dat.

use crate::config::{Config, Rgb, hex2rgb, hsv, rgb2hex, scale};
use crate::engine::{Engine, direct_colors, temp_color, temp_value, zone_colors};
use crate::i18n::{tf, tr};
use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, Image, ImageFormat, InteractiveElement, IntoElement, ObjectFit, ParentElement, PathBuilder, Render,
    SharedString, Stateful, StatefulInteractiveElement, Styled, StyledImage, Svg, Window, WindowControlArea, canvas, div, img, linear_color_stop,
    linear_gradient, point, prelude::FluentBuilder, px, rgba, svg,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod help;
mod home;
mod lcd_page;
mod lcd_text;
mod led;
mod sensors_page;
mod settings;
mod widgets;

use widgets::*;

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

const SWATCHES: [u32; 12] = [0xFF0000, 0xFF5A00, 0xFFB000, 0xFFF200, 0x5CFF00, 0x00FF7A, 0x00E5FF, 0x00A2FF, 0x2E4BFF, 0x8A2EFF, 0xFF2EC8, 0xFFFFFF];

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
    /// cac thanh phan chon them bang Ctrl+bam (khong gom lcd_sel)
    lcd_multi: Vec<usize>,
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
    /// thao tac lap (mui ten, lan chuot...) gan nhat: gop vao 1 buoc Hoan tac
    lcd_last: Option<(String, Instant)>,
    /// lan cuoi cuon bang ben phai (de o so khong an nham con lan)
    lcd_scrolled: Option<Instant>,
    /// bo cuc da luu dang cho bam lan 2 de xoa
    lcd_del_ask: Option<(usize, Instant)>,
    /// danh sach phong da cai dang mo
    lcd_fonts_open: bool,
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
                let fast = this.update(cx, |v, _| v.animating()).unwrap_or(false);
                cx.background_executor().timer(if fast { Duration::from_millis(66) } else { Duration::from_millis(1000) }).await;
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
            lcd_multi: Vec::new(),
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
            lcd_last: None,
            lcd_scrolled: None,
            lcd_del_ask: None,
            lcd_fonts_open: false,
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
        if (dev == "ram" && !cfg.ram.on) || (dev.starts_with("gpu") && !cfg.gpu.on) {
            return vec![[0, 0, 0]; n];
        }
        // vung chinh rieng (cong main / vung card): khong phu thuoc che do chung, ke ca Tat
        if let Some(z) = cfg.zone(dev) {
            if !z.on {
                return vec![[0, 0, 0]; n];
            }
            if !z.sync {
                return zone_colors(cfg, z, n, t, k);
            }
        }
        if cfg.mode == "off" {
            return vec![[0, 0, 0]; n];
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

impl RgbApp {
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
}

// --------------------------------------------------------------- render --
impl Render for RgbApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg = self.eng.cfg();
        let t = theme(cfg.ui_theme != "light");
        if let Some((_, at)) = &self.toast
            && at.elapsed() > Duration::from_secs(3)
        {
            self.toast = None;
        }
        self.eng.sensors.want_detail.store(self.page == Page::Sensors, std::sync::atomic::Ordering::Relaxed);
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
            .child(div().absolute().top_0().left_0().right_0().h(px(420.)).bg(linear_gradient(
                180.,
                linear_color_stop(col_a(amb, amb_a), 0.0),
                linear_color_stop(c(0x00000000), 1.0),
            )))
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
                    div()
                        .absolute()
                        .bottom(px(24.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(div().px(px(16.)).py(px(10.)).rounded(px(2.)).bg(t.seg_on).text_color(t.seg_on_text).child(msg)),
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
                    .when(!st.gcc, |d| {
                        d.child(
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
                    })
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
                                .child(tr("Nhường đèn cho GCC"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.help = Some(help::TOPIC_TROUBLE);
                                    cx.notify();
                                })),
                        )
                    }),
            )
            // vung keo cua so
            .child(div().flex_1().min_w(px(8.)).h_full().window_control_area(WindowControlArea::Drag))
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
                    .px(px(9.))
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
                        this.lcd_leave();
                        this.page = p;
                        cx.notify();
                    }))
            })))
            .child(div().flex_1().min_w(px(8.)).h_full().window_control_area(WindowControlArea::Drag))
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
            .child(icon_btn(t, "theme", if dark { "sun" } else { "moon" }).on_click(cx.listener(move |this, _, _, cx| {
                this.set(move |c| c.ui_theme = if dark { "light".into() } else { "dark".into() });
                cx.notify();
            })))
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
                    .child(if cfg.close_to_tray { tr("Ẩn") } else { tr("Thoát") })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.lcd_leave();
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
        self.lcd_leave();
        self.page = page;
        if page == Page::Led {
            self.led_zones = zone.is_some();
            if let Some(z) = zone {
                self.zone_sel = z;
            }
        }
        cx.notify();
    }
}
