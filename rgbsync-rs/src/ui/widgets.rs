//! Khoi giao dien dung chung: tam giap, nhan, icon, dong cam bien, bieu do,
//! anh RAM, va cac nut chon (seg, nac, mau, cong tac).

use super::*;

// -------------------------------------------------------------- widget --
/// Tam giap (thay the hop bo tron)
pub(super) fn panel(t: &Theme) -> Div {
    div().relative().child(plate(t.panel, t.line, t.tick, None, 14., None).absolute().inset_0())
}

/// Tam giap dang dieu khien chinh: co vach cam
pub(super) fn panel_hot(t: &Theme) -> Div {
    div().relative().child(plate(t.panel, t.line, t.tick, Some(t.accent), 14., None).absolute().inset_0())
}

/// Khoang chua anh san pham (vat goc nho hon, nen toi hon)
pub(super) fn bay(t: &Theme) -> Div {
    bay_glow(t, None)
}

/// Khoang anh co anh sang LED (gradient) to ben trong tam vat goc
pub(super) fn bay_glow(t: &Theme, glow: Option<gpui::Background>) -> Div {
    div().relative().child(plate(t.art_bg, t.line, t.tick, None, 10., glow).absolute().inset_0())
}

pub(super) fn label(t: &Theme, s: impl Into<SharedString>) -> Div {
    div().text_size(px(12.5)).text_color(t.text2).font_weight(FontWeight::MEDIUM).child(s.into())
}

/// Tieu de tam giap: chu goc canh
pub(super) fn title(t: &Theme, s: impl Into<SharedString>) -> Div {
    div().font_family(DISPLAY).text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(t.text).child(s.into())
}

pub(super) fn icon(name: &str, size: f32, color: Hsla) -> Svg {
    svg().path(format!("icons/{name}.svg")).size(px(size)).flex_none().text_color(color)
}

pub(super) fn icon_btn(t: &Theme, id: &'static str, ic: &str) -> Stateful<Div> {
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
pub(super) fn sensor_row(t: &Theme, ic: &str, name: &str, sub: String, v: Option<f32>, unit: &str, max: f32, color: Hsla, lvl: Option<(f32, f32)>) -> Div {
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
pub(super) fn go_hint(t: &Theme, group: &'static str, text: &'static str) -> Div {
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
pub(super) fn nav_row(id: &'static str, cx: &mut Context<RgbApp>) -> Stateful<Div> {
    div().id(id).cursor_pointer().on_click(cx.listener(|this, _, _, cx| this.go(Page::Sensors, None, cx)))
}

/// Nguong nhiet (am, nong) theo linh kien
pub(super) const T_CPU: (f32, f32) = (70., 85.);
pub(super) const T_GPU: (f32, f32) = (70., 83.);
pub(super) const T_RAM: (f32, f32) = (50., 60.);

/// Mau 3 muc cho thanh do nhiet: binh thuong xanh, am vang, nong do
pub(super) fn temp_col(t: &Theme, v: Option<f32>, warm: f32, hot: f32) -> Hsla {
    match v {
        Some(x) if x >= hot => t.bad,
        Some(x) if x >= warm => t.warm,
        _ => t.ok,
    }
}

/// Mau chu so nhiet: binh thuong giu mau chu, am/nong to mau
pub(super) fn temp_text(t: &Theme, v: Option<f32>, warm: f32, hot: f32) -> Hsla {
    match v {
        Some(x) if x >= hot => t.bad,
        Some(x) if x >= warm => t.warm,
        _ => t.text,
    }
}

/// Mot thanh XPG SPECTRIX D41: anh that chup chinh dien (assets/ram_d41.png, nan phang bang
/// tools/ram_photo.py), dai tan quang + 2 o tam giac goc tren de trong suot mot phan;
/// mau LED that ve phia sau dung cac vung do. `shade`: do toi phu len (thanh phia sau).
pub(super) fn ram_stick(photo: Arc<Image>, colors: &[Rgb], w: f32, shade: u8) -> Div {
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
pub(super) const RAM_ASPECT: f32 = 148.0 / 440.0;

/// 4 thanh xep chong lech nhau nhu anh san pham: thanh truoc ro, thanh sau toi dan
pub(super) fn ram_stack(photo: &Arc<Image>, colors: &[Rgb]) -> Div {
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
pub(super) fn uses_color(cfg: &Config) -> bool {
    match cfg.mode.as_str() {
        "effect" => !matches!(cfg.effect.kind.as_str(), "cycle" | "wave"),
        "direct" => !matches!(cfg.direct.anim.as_str(), "rainbow" | "spectrum"),
        _ => false,
    }
}

pub(super) const DISK_COLORS: [Hsla; 5] = [
    Hsla { h: 0.47, s: 0.75, l: 0.52, a: 1.0 },
    Hsla { h: 0.75, s: 0.80, l: 0.68, a: 1.0 },
    Hsla { h: 0.13, s: 0.90, l: 0.55, a: 1.0 },
    Hsla { h: 0.58, s: 0.85, l: 0.60, a: 1.0 },
    Hsla { h: 0.92, s: 0.75, l: 0.65, a: 1.0 },
];

pub(super) fn hist_max(h: &[crate::sensors::Sample], f: impl Fn(&crate::sensors::Sample) -> f32) -> Option<f32> {
    h.iter().map(f).filter(|v| !v.is_nan()).reduce(f32::max)
}

pub(super) fn short_model(m: &str) -> String {
    let m = m.trim_start_matches("Samsung SSD ").trim_start_matches("WDC ").replace(" with Heatsink", "");
    if m.len() > 18 { format!("{}…", &m[..m.char_indices().nth(16).map(|x| x.0).unwrap_or(m.len())]) } else { m }
}

pub(super) fn group_num(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

/// Bieu do duong (lich su 10 phut, can phai), NaN = dut net
pub(super) fn line_chart(t: &Theme, series: Vec<(Hsla, Vec<f32>)>, lo: f32, hi: f32, warn: Option<f32>) -> Div {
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
                    if any
                        && let Ok(p) = p.build() {
                            win.paint_path(p, *cc);
                        }
                }
            },
        )
        .absolute()
        .inset_0(),
    )
}

/// RGB -> (hue 0..1, saturation 0..1)
pub(super) fn rgb_hs(c: Rgb) -> (f32, f32) {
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

pub(super) fn fmt(v: Option<f32>, d: usize, unit: &str) -> String {
    v.map(|v| format!("{v:.d$}{unit}")).unwrap_or_else(|| "—".into())
}

impl RgbApp {
    pub(super) fn seg<T: Clone + PartialEq + 'static>(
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
    pub(super) fn steps(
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

    pub(super) fn swatches(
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

    pub(super) fn toggle(&self, t: &Theme, id: &'static str, on: bool, f: impl Fn(&mut Config) + Clone + 'static, cx: &mut Context<Self>) -> Stateful<Div> {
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

    /// Doan chon chi doi trang thai giao dien (khong luu cau hinh)
    pub(super) fn ui_seg<T: Copy + PartialEq + 'static>(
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
}
