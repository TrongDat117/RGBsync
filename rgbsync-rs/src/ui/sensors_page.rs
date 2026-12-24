//! Trang Cam bien: CPU, GPU, RAM, o dia, quat / bom, mang, an RAM nhieu nhat.

use super::*;

impl RgbApp {
    // --------------------------------------------------------- cam bien --
    pub(super) fn page_sensors(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.eng.sensors();
        // nhan giu nguyen, gia tri dai thi cat "…" (khong day the tran ra ngoai)
        let row_c =
            |k: &str, v: String, vc: Hsla| {
                div()
                    .flex()
                    .gap(px(10.))
                    .text_size(px(12.5))
                    .py(px(5.))
                    .border_b_1()
                    .border_color(t.line)
                    .child(div().flex_none().text_color(t.text2).child(k.to_string()))
                    .child(
                        div().flex_1().min_w_0().flex().justify_end().child(
                            div().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().font_weight(FontWeight::SEMIBOLD).text_color(vc).child(v),
                        ),
                    )
            };
        let row = |k: &str, v: String| row_c(k, v, t.text);
        let meter = |v: Option<f32>, max: f32, color: Hsla| {
            let f = (v.unwrap_or(0.0) / max).clamp(0.0, 1.0);
            div().h(px(6.)).rounded(px(3.)).bg(t.seg_bg).child(div().h_full().rounded(px(3.)).bg(color).w(gpui::relative(f)))
        };
        let card = |title: String, sub: String, big: String, big_c: Hsla, m: Div, rows: Vec<Div>| {
            panel(t)
                .flex_1()
                .min_w_0()
                .px(px(18.))
                .py(px(14.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .flex()
                        .items_end()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(label(t, title))
                                .child(div().text_size(px(11.5)).text_color(t.muted).overflow_hidden().text_ellipsis().whitespace_nowrap().child(sub)),
                        )
                        .child(div().flex_none().font_family(DISPLAY).text_size(px(32.)).font_weight(FontWeight::BOLD).text_color(big_c).child(big)),
                )
                .child(m)
                .children(rows)
        };
        let cpu_err = if s.cpu_temp.is_none() && !s.cpu_temp_err.is_empty() { s.cpu_temp_err.clone() } else { String::new() };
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
                    // khong doc duoc nhiet: hien ly do (do) thay cho so cao nhat
                    if cpu_err.is_empty() {
                        row(tr("Cao nhất 10 phút"), fmt(hist_max(&hist, |x| x.cpu_t), 0, " °C"))
                    } else {
                        row_c(tr("Nhiệt độ"), cpu_err.clone(), t.bad)
                    },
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
                    .filter_map(|(i, v)| {
                        v.map(|r| row(crate::superio::FAN_NAMES[i], if r > 0.0 { format!("{r:.0} RPM") } else { tr("Đứng / không cắm").to_string() }))
                    })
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
                    series.push((
                        short_model(&d.model),
                        DISK_COLORS[i % DISK_COLORS.len()],
                        hist.iter().map(|x| x.disk_t.get(ix).copied().unwrap_or(f32::NAN)).collect(),
                        "°",
                    ));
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
            .child(div().flex().items_center().justify_between().child(title(t, tr("10 phút gần đây"))).child(div().w(px(300.)).child(self.ui_seg(
                t,
                "chart",
                &kinds,
                self.chart_kind,
                |this, v| this.chart_kind = v,
                cx,
            ))))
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
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(title(t, tr("Ổ đĩa")))
                .child(div().text_size(px(11.5)).text_color(t.muted).child(tr("cập nhật 10 giây/lần"))),
        );
        if disks.is_empty() {
            disk_panel = disk_panel.child(div().text_color(t.muted).child(tr("Đang đọc ổ đĩa…")));
        }
        for (i, d) in disks.iter().enumerate() {
            disk_panel = disk_panel.child(self.disk_card(t, d, DISK_COLORS[i % DISK_COLORS.len()]));
        }

        // ---- chuong trinh an RAM
        let total_mb = s.ram_total_gb.map(|g| g * 1024.0).unwrap_or(0.0);
        let mut proc_panel = panel(t).w(px(330.)).p(px(18.)).flex().flex_col().gap(px(10.)).child(title(t, tr("Ăn RAM nhiều nhất")));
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
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(if *mb >= 1024.0 {
                                format!("{:.1} GB", mb / 1024.0)
                            } else {
                                format!("{mb:.0} MB")
                            })),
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
            .child(stats.flex_none())
            .child(chart_panel.flex_none())
            .child(div().flex_none().flex().gap(px(14.)).items_start().child(disk_panel).child(proc_panel))
    }

    pub(super) fn disk_card(&self, t: &Theme, d: &crate::disks::Disk, dot: Hsla) -> Div {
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
        if let Some(sp) = d.spare_pct
            && sp < 100
        {
            info.push(tf("Dự phòng {}%", &[&sp]));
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
        let mut card = div().p(px(12.)).rounded(px(2.)).border_1().border_color(if hot || bad { t.bad } else { t.line }).flex().gap(px(14.)).items_center();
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
                    .child(div().px(px(6.)).py(px(1.)).rounded(px(5.)).bg(t.seg_bg).text_size(px(10.5)).text_color(t.text2).child(if d.nvme {
                        "NVMe"
                    } else {
                        "SATA"
                    }))
                    .when(d.health().is_some(), |x| x.child(div().size(px(7.)).rounded(px(4.)).bg(health_c))),
            )
            .child(div().text_size(px(11.5)).text_color(if bad { t.bad } else { t.muted }).child(if bad {
                tf("{} · CÓ CẢNH BÁO TỪ Ổ", &[&info.join(" · ")])
            } else {
                info.join(" · ")
            }));
        for &(l, tot, used) in &d.volumes {
            let f = (used / tot).clamp(0.0, 1.0);
            let bc = if f > 0.9 {
                t.bad
            } else if f > 0.75 {
                t.accent2
            } else {
                t.ok
            };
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
}
