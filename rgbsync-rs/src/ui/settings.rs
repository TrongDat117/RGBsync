//! Trang Cai dat: khoi dong cung Windows, khay, ngon ngu, nhuong GCC, thiet bi.

use super::*;

impl RgbApp {
    // ---------------------------------------------------------- cai dat --
    pub(super) fn page_settings(&self, t: &Theme, cfg: &Config, cx: &mut Context<Self>) -> impl IntoElement {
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
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
                        .child(div().text_size(px(11.5)).text_color(t.muted).child(sub)),
                )
                .child(div().flex_none().child(ctl))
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
        let ram_devs = st.ram_devices.iter().map(|(a, n, l)| format!("0x{a:02X} {n} ({l} LED)")).collect::<Vec<_>>().join(" · ");
        div()
            .size_full()
            .flex()
            .gap(px(14.))
            .child(
                panel(t)
                    .flex_1()
                    .min_w_0()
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
                    .child(item(tr("Đèn RAM"), tr(&st.ram).to_string(), self.toggle(t, "s-ram", cfg.ram.on, |c| c.ram.on = !c.ram.on, cx).into_any_element()))
                    .child(item(
                        tr("Đèn card đồ họa"),
                        tr(&st.gpu).to_string(),
                        self.toggle(t, "s-gpu", cfg.gpu.on, |c| c.gpu.on = !c.gpu.on, cx).into_any_element(),
                    )),
            )
            .child(
                panel(t)
                    .w(px(400.))
                    .flex_none()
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
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(t.muted)
                            .child(tf("RGBsync (Rust + GPUI) · cấu hình: {}", &[&crate::config::dir().join("config.json").display()])),
                    )
                    .child(div().text_size(px(11.)).text_color(t.muted).child(tf("Màu hiện tại: {}", &[&rgb2hex(hex2rgb(&cfg.effect.color))]))),
            )
    }
}
