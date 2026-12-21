//! Trang chu: dieu khien nhanh, anh main / card / RAM voi mau dang chay, tom tat he thong.

use super::*;

impl RgbApp {
    /// Trang chu: doi che do, mau, do sang ngay tai cho
    pub(super) fn quick_controls(&self, t: &Theme, cfg: &Config, board_c: &[Rgb], cx: &mut Context<Self>) -> Div {
        let modes = [("effect".to_string(), tr("Hiệu ứng")), ("direct".into(), tr("Trực tiếp")), ("temp".into(), tr("Nhiệt độ")), ("off".into(), tr("Tắt"))];
        let mut p = panel_hot(t)
            .flex_1()
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div().flex().items_center().justify_between().child(title(t, tr("Điều khiển nhanh"))).child(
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

    // ------------------------------------------------------------ home --
    pub(super) fn page_home(&self, t: &Theme, cfg: &Config, cx: &mut Context<Self>) -> impl IntoElement {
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
                                bay_glow(
                                    t,
                                    Some(linear_gradient(180., linear_color_stop(col_a(glow(&board_c), 0x50), 0.), linear_color_stop(c(0x00000000), 0.7))),
                                )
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
                                        .child(
                                            div().font_family(DISPLAY).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child("B760M AORUS ELITE WIFI6E"),
                                        )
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
                                        bay_glow(
                                            t,
                                            Some(linear_gradient(0., linear_color_stop(col_a(glow(&gpu_c), 0x60), 0.), linear_color_stop(c(0x00000000), 0.75))),
                                        )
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
                                                .child(
                                                    div()
                                                        .font_family(DISPLAY)
                                                        .text_size(px(15.))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .child("AORUS RTX 5060 ELITE"),
                                                )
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
                                                    .child(
                                                        div()
                                                            .min_w_0()
                                                            .text_size(px(11.))
                                                            .text_color(t.muted)
                                                            .overflow_hidden()
                                                            .text_ellipsis()
                                                            .whitespace_nowrap()
                                                            .child(tr(&st.ram).to_string()),
                                                    ),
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
                            .child(nav_row("go_cpu", cx).child(sensor_row(
                                t,
                                "cpu",
                                "CPU",
                                tf("Tải {}", &[&fmt(s.cpu_load, 0, "%")]),
                                s.cpu_temp,
                                "°C",
                                100.,
                                t.accent,
                                Some(T_CPU),
                            )))
                            .child(nav_row("go_gpu", cx).child(sensor_row(
                                t,
                                "gpu",
                                "GPU",
                                tf("Tải {} · {}", &[&fmt(s.gpu_load, 0, "%"), &fmt(s.gpu_power, 0, " W")]),
                                s.gpu_temp,
                                "°C",
                                100.,
                                t.accent2,
                                Some(T_GPU),
                            )))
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
}
