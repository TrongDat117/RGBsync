//! Trang Den LED: hieu ung chip, hoat anh, theo nhiet do, tung vung.

use super::*;

impl RgbApp {
    pub(super) fn led_bar(colors: &[Rgb], h: f32) -> Div {
        div().flex().gap(px(2.)).h(px(h)).children(colors.iter().map(|c| div().flex_1().h_full().rounded(px(2.)).bg(col(*c))))
    }

    /// Tab trang LED: che do chung / tung vung (trang thai giao dien, khong luu cau hinh)
    pub(super) fn led_tabs(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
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
        div().flex().gap(px(22.)).border_b_1().border_color(t.line).child(tab(0, tr("Chế độ chung"), !self.led_zones)).child(tab(
            1,
            tr("Từng vùng"),
            self.led_zones,
        ))
    }

    /// Danh sach vung (cong tren main, vung tren card) + bang chinh vung dang chon
    pub(super) fn zones_view(&self, t: &Theme, cfg: &Config, st: &crate::engine::Status, cx: &mut Context<Self>) -> Div {
        let present = |k: &str| !k.starts_with('d') || st.board_headers.is_empty() || st.board_headers.iter().any(|x| x == k);
        let zones: Vec<_> = ZONE_LIST.iter().filter(|z| present(z.0)).collect();
        let sel = zones.iter().find(|z| z.0 == self.zone_sel).copied().unwrap_or(zones[0]);

        // ---- cot trai: danh sach
        let mut list = div().w(px(300.)).flex().flex_col().gap(px(6.));
        let mut last_group = 9u8;
        for (i, &&(key, tid, name, group)) in zones.iter().enumerate() {
            let name = tr(name);
            if group / 2 != last_group / 2 || last_group == 9 {
                list = list.child(div().mt(px(if last_group == 9 { 0. } else { 8. })).text_size(px(12.)).text_color(t.muted).child(if group < 2 {
                    tr("Bo mạch chủ")
                } else {
                    "Card AORUS 5060"
                }));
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
                    .child(div().size(px(14.)).rounded(px(2.)).bg(if dot == [0, 0, 0] { t.seg_bg } else { col(dot) }).border_1().border_color(t.line))
                    .child(div().flex_1().text_size(px(13.)).font_weight(FontWeight::MEDIUM).child(name))
                    .child(div().text_size(px(11.5)).text_color(if z.sync || !z.on { t.muted } else { t.accent }).child(state))
                    .child(self.toggle(
                        t,
                        tid,
                        z.on,
                        move |c| {
                            if let Some(z) = c.zone_mut(key) {
                                z.on = !z.on;
                            }
                        },
                        cx,
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.zone_sel = key;
                        cx.notify();
                    })),
            );
        }

        // ---- cot phai: chinh vung dang chon
        let (key, _, name, group) = *sel;
        let name = tr(name);
        let z = cfg.zone(key).cloned().unwrap_or_default();
        let gname = match group {
            0 => tr("Cổng ARGB 5V (3 chân) trên main"),
            1 => tr("Cổng RGB 12V (4 chân) trên main, cả dải 1 màu"),
            _ => tr("Vùng LED trên card đồ họa"),
        };
        let mut ed = div().flex_1().flex().flex_col().gap(px(16.)).child(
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
            ed = ed.child(div().text_size(px(12.5)).text_color(t.text2).child(tf("Đang chạy theo: {}.", &[&Self::mode_summary(cfg)])));
        } else {
            let mut anims: Vec<(String, &'static str)> =
                vec![("solid".into(), tr("Một màu")), ("breathe".into(), tr("Thở")), ("flash".into(), tr("Nhấp nháy")), ("spectrum".into(), tr("Đổi màu"))];
            if group != 1 {
                anims.push(("rainbow".into(), if group == 2 { tr("Sóng") } else { tr("Cầu vồng") }));
            }
            ed = ed.child(label(t, tr("Hiệu ứng"))).child(self.seg(
                t,
                "zanim",
                &anims,
                z.anim.clone(),
                move |c, v| {
                    if let Some(z) = c.zone_mut(key) {
                        z.anim = v;
                    }
                },
                cx,
            ));
            if matches!(z.anim.as_str(), "solid" | "breathe" | "flash") {
                ed = ed.child(label(t, tr("Màu"))).child(self.swatches(
                    t,
                    "zcol",
                    &z.color,
                    move |c, v| {
                        if let Some(z) = c.zone_mut(key) {
                            z.color = v;
                        }
                    },
                    cx,
                ));
            }
            if z.anim != "solid" {
                ed = ed.child(label(t, tf("Tốc độ · {}", &[&z.speed]))).child(self.steps(
                    t,
                    "zsp",
                    10,
                    z.speed,
                    move |c, v| {
                        if let Some(z) = c.zone_mut(key) {
                            z.speed = v;
                        }
                    },
                    cx,
                ));
            }
            if group == 2 {
                ed = ed.child(div().text_size(px(11.5)).text_color(t.muted).child(tr("Card tự chạy hiệu ứng; độ sáng lấy theo độ sáng chung.")));
            }
        }
        ed = ed.child(div().flex_1()).child(Self::led_bar(&self.preview(cfg, key, 30), 10.));
        div().flex().gap(px(22.)).child(list).child(ed)
    }

    /// O chinh nguong nhiet (buoc 5 do; nguong nong luon cao hon nguong lanh it nhat 10 do)
    fn temp_limit(&self, t: &Theme, name: &str, hot: bool, cur: i32, cx: &mut Context<Self>) -> Div {
        let btn = |d: i32, cx: &mut Context<Self>| {
            self.small_btn(t, (if hot { "tl-h" } else { "tl-c" }, (d + 5) as usize), if d < 0 { "−5" } else { "+5" }, false).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.set(move |c| {
                        let (lo, hi) = (c.temp.low as i32, c.temp.high as i32);
                        if hot {
                            c.temp.high = (hi + d).clamp(lo + 10, 100) as _;
                        } else {
                            c.temp.low = (lo + d).clamp(20, hi - 10) as _;
                        }
                    });
                    cx.notify();
                },
            ))
        };
        let (less, more) = (btn(-5, cx), btn(5, cx));
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().text_size(px(12.5)).text_color(t.text2).child(name.to_string()))
            .child(less)
            .child(div().min_w(px(44.)).text_center().font_weight(FontWeight::SEMIBOLD).child(format!("{cur}°C")))
            .child(more)
    }

    // ------------------------------------------------------------- LED --
    pub(super) fn page_led(&self, t: &Theme, cfg: &Config, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.eng.status();
        let mode = cfg.mode.clone();
        let modes =
            [("effect".to_string(), tr("Hiệu ứng chip")), ("direct".into(), tr("Trực tiếp")), ("temp".into(), tr("Theo nhiệt độ")), ("off".into(), tr("Tắt"))];
        let mut main =
            div().flex().flex_col().gap(px(18.)).child(label(t, tr("Chế độ"))).child(self.seg(t, "mode", &modes, mode.clone(), |c, v| c.mode = v, cx));

        match mode.as_str() {
            "effect" => {
                let kinds = [
                    ("static".to_string(), tr("Tĩnh")),
                    ("pulse".into(), tr("Thở")),
                    ("blink".into(), tr("Nhấp nháy")),
                    ("cycle".into(), tr("Đổi màu")),
                    ("wave".into(), tr("Sóng")),
                ];
                main = main.child(label(t, tr("Hiệu ứng"))).child(self.seg(t, "ekind", &kinds, cfg.effect.kind.clone(), |c, v| c.effect.kind = v, cx));
                // Doi mau / Song tu chay het dai mau: o chon mau khong co tac dung -> an
                if uses_color(cfg) {
                    main = main.child(label(t, tr("Màu"))).child(self.swatches(t, "ecol", &cfg.effect.color, |c, v| c.effect.color = v, cx));
                }
                main = main.child(label(t, tf("Tốc độ · {}", &[&(cfg.effect.speed + 1)]))).child(self.steps(
                    t,
                    "esp",
                    10,
                    cfg.effect.speed + 1,
                    |c, v| c.effect.speed = v - 1,
                    cx,
                ));
            }
            "direct" => {
                let anims = [
                    ("solid".to_string(), tr("Một màu")),
                    ("rainbow".into(), tr("Cầu vồng")),
                    ("spectrum".into(), tr("Phổ màu")),
                    ("breathe".into(), tr("Thở")),
                    ("gradient".into(), tr("Chuyển sắc")),
                ];
                main = main.child(label(t, tr("Hoạt ảnh (app vẽ từng LED)"))).child(self.seg(
                    t,
                    "anim",
                    &anims,
                    cfg.direct.anim.clone(),
                    |c, v| c.direct.anim = v,
                    cx,
                ));
                if uses_color(cfg) {
                    main = main.child(label(t, tr("Màu chính"))).child(self.swatches(t, "dcol", &cfg.direct.color, |c, v| c.direct.color = v, cx));
                }
                if cfg.direct.anim == "gradient" {
                    main = main.child(label(t, tr("Màu thứ hai"))).child(self.swatches(t, "dcol2", &cfg.direct.color2, |c, v| c.direct.color2 = v, cx));
                }
                main = main.child(label(t, tf("Tốc độ · {}", &[&cfg.direct.speed]))).child(self.steps(
                    t,
                    "dsp",
                    10,
                    cfg.direct.speed,
                    |c, v| c.direct.speed = v,
                    cx,
                ));
            }
            "temp" => {
                let srcs = [("cpu".to_string(), "CPU"), ("gpu".into(), "GPU"), ("max".into(), tr("Cao nhất"))];
                let v = temp_value(cfg, &self.eng.sensors());
                main =
                    main.child(label(t, tr("Nguồn nhiệt")))
                        .child(self.seg(t, "tsrc", &srcs, cfg.temp.source.clone(), |c, v| c.temp.source = v, cx))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(div().size(px(36.)).rounded(px(2.)).bg(col(temp_color(cfg, v))))
                                .child(div().font_family(DISPLAY).text_size(px(26.)).font_weight(FontWeight::BOLD).child(fmt(v, 0, "°C")))
                                .child(div().text_color(t.muted).text_size(px(12.)).child(tf("lạnh ≤ {}°  ·  nóng ≥ {}°", &[&cfg.temp.low, &cfg.temp.high]))),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(26.))
                                .child(self.temp_limit(t, tr("Lạnh từ"), false, cfg.temp.low as i32, cx))
                                .child(self.temp_limit(t, tr("Nóng từ"), true, cfg.temp.high as i32, cx)),
                        )
                        .child(label(t, tr("Màu lạnh")))
                        .child(self.swatches(t, "tcold", &cfg.temp.cold, |c, v| c.temp.cold = v, cx))
                        .child(label(t, tr("Màu nóng")))
                        .child(self.swatches(t, "thot", &cfg.temp.hot, |c, v| c.temp.hot = v, cx));
            }
            _ => {
                main = main.child(div().text_color(t.muted).child(tr("Đèn đang tắt (main, RAM, card), trừ các vùng đang chỉnh riêng ở tab Từng vùng.")));
            }
        }
        if mode != "off" {
            let b = (cfg.brightness / 10).clamp(1, 10);
            main = main.child(label(t, tf("Độ sáng · {}%", &[&cfg.brightness]))).child(self.steps(t, "br", 10, b, |c, v| c.brightness = v * 10, cx));
        }

        // ---- cot trai: xem truoc + thiet bi
        let mut prev = panel(t).w(px(340.)).p(px(16.)).flex().flex_col().gap(px(10.)).child(label(t, tr("Xem trước")));
        // chi hien cong ARGB ma main bao la co (D_LED1/D_LED4 khong co tren main nay)
        for (id, name, _, _) in crate::fusion2::ARGB_HEADERS.into_iter().filter(|h| st.board_headers.is_empty() || st.board_headers.iter().any(|x| x == h.0)) {
            let on = cfg.direct.headers.get(id).map(|h| h.z.on).unwrap_or(true);
            prev = prev.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(div().flex().justify_between().text_size(px(12.)).child(name).when(mode == "direct", |d| {
                        d.child(self.toggle(
                            t,
                            id,
                            on,
                            move |c| {
                                if let Some(h) = c.direct.headers.get_mut(id) {
                                    h.z.on = !h.z.on;
                                }
                            },
                            cx,
                        ))
                    }))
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
                bay_glow(
                    t,
                    Some(linear_gradient(0., linear_color_stop(col_a(self.preview(cfg, "gpu", 1)[0], 0x60), 0.), linear_color_stop(c(0x00000000), 0.8))),
                )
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
            .child(div().text_size(px(11.)).text_color(t.muted).child(if st.fps > 0.0 {
                tf("{} khung/giây · {}", &[&format!("{:.0}", st.fps), &tr(&st.board)])
            } else {
                tr(&st.board).to_string()
            }))
            .when(!st.board_err.is_empty(), |d| d.child(div().text_size(px(11.)).text_color(t.bad).child(st.board_err.clone())));

        let can_save = mode == "effect" && cfg.effect.kind != "wave" && !cfg.board_custom();
        div().size_full().flex().gap(px(14.)).child(prev).child(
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
                        .child(self.led_tabs(t, cx).flex_none())
                        .child(div().flex_none().child(if self.led_zones {
                            self.zones_view(t, cfg, &st, cx).into_any_element()
                        } else {
                            main.into_any_element()
                        })),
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
                        .gap(px(16.))
                        .child(div().flex_1().min_w_0().text_size(px(12.)).text_color(t.muted).child(if can_save {
                            tr("Lưu vào chip để giữ đèn khi tắt app / khởi động lại.")
                        } else {
                            tr("Chỉ lưu được hiệu ứng chip (trừ Sóng, và khi không chỉnh riêng cổng nào).")
                        }))
                        .child(
                            div()
                                .id("save")
                                .flex_none()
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
}
