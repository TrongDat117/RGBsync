//! Trang "Màn hình tản": xem truoc 320x240 (phong 2x), bam chon / keo / doi co tung thanh phan,
//! them, xoa, doi lop, chon nguon so lieu, mau, anh/GIF nen.

use super::*;
use crate::config::Widget;
use crate::lcd::{H as LH, W as LW};
use crate::lcd_draw::{PALETTES, PRESETS, SOURCES, has_hist, styles};
use gpui::{ElementId, ExternalPaths, MouseButton, MouseDownEvent, MouseMoveEvent, PathPromptOptions, Pixels, Point, RenderImage};

/// Ti le phong xem truoc
const SC: f32 = 1.5;
const SNAP: i32 = 2;
const MIN_WH: i32 = 16;
/// So buoc hoan tac toi da
const HIST_MAX: usize = 100;
/// thoi gian cho bam lan 2 de xoa bo cuc da luu
const ASK: Duration = Duration::from_secs(4);
/// khoang hut duong giong (diem anh LCD)
const GUIDE_PX: i32 = 4;
/// Ban chup bo cuc cho Hoan tac: (thanh phan, anh nen, bo mau)
pub(super) type LcdSnap = (Vec<Widget>, String, String);

#[derive(Clone, Copy)]
pub(super) struct LcdDrag {
    idx: usize,
    resize: bool,
    /// dang giu Shift khi doi co (giu ti le)
    ratio: bool,
    /// chuot da di chuyen tu luc bam
    moved: bool,
    m0: Point<Pixels>,
    r0: [i32; 4],
    pub(super) cur: [i32; 4],
    /// duong giong dang hien: (doc x, ngang y)
    pub(super) guide: [Option<i32>; 2],
}

/// Keo chuot tren o so (kieu Figma): gia tri xem truoc, tha chuot moi ghi
#[derive(Clone, Copy)]
pub(super) struct LcdScrub {
    i: usize,
    x0: f32,
    v0: i32,
    pub(super) cur: i32,
    lo: i32,
    hi: i32,
    /// don vi tren moi diem anh chuot
    per_px: f32,
    get: fn(&Widget) -> i32,
    put: fn(&mut Widget, i32),
}

/// Ap dung keo / doi co cua `d` cho moi thanh phan trong `ids`
fn apply_drag(ws: &mut [Widget], ids: &[usize], d: &LcdDrag) {
    let (dx, dy) = (d.cur[0] - d.r0[0], d.cur[1] - d.r0[1]);
    let (dw, dh) = (d.cur[2] - d.r0[2], d.cur[3] - d.r0[3]);
    let k = d.cur[2] as f32 / d.r0[2].max(1) as f32;
    for &j in ids {
        let Some(w) = ws.get_mut(j) else { continue };
        if j == d.idx {
            [w.x, w.y, w.w, w.h] = d.cur;
        } else if !d.resize {
            w.x += dx;
            w.y += dy;
        } else if d.ratio {
            w.w = ((w.w as f32 * k).round() as i32).clamp(MIN_WH, LW as i32 * 2);
            w.h = ((w.h as f32 * k).round() as i32).clamp(MIN_WH, LH as i32 * 2);
        } else {
            w.w = (w.w + dw).clamp(MIN_WH, LW as i32 * 2);
            w.h = (w.h + dh).clamp(MIN_WH, LH as i32 * 2);
        }
    }
}

/// Ap dung keo tren o so: moi thanh phan doi cung mot luong
fn apply_scrub(ws: &mut [Widget], ids: &[usize], sc: &LcdScrub) {
    for &j in ids {
        if let Some(w) = ws.get_mut(j) {
            let v = ((sc.get)(w) + sc.cur - sc.v0).clamp(sc.lo, sc.hi);
            (sc.put)(w, v);
        }
    }
}

/// (loai, ten) cho nut "Thêm"
const KINDS: [(&str, &str); 12] = [
    ("gauge", "Vòng đo"),
    ("value", "Số liệu"),
    ("bar", "Thanh"),
    ("graph", "Đồ thị"),
    ("clock", "Đồng hồ"),
    ("date", "Ngày"),
    ("info", "Tên linh kiện"),
    ("text", "Chữ"),
    ("panel", "Khung nền"),
    ("fx", "Nền chạy"),
    ("deco", "Trang trí"),
    ("media", "Ảnh / GIF"),
];

fn kind_name(k: &str) -> &'static str {
    KINDS.iter().find(|x| x.0 == k).map(|x| tr(x.1)).unwrap_or("?")
}

fn src_name(k: &str) -> &'static str {
    SOURCES.iter().find(|x| x.0 == k).map(|x| tr(x.1)).unwrap_or("")
}

fn has_src(kind: &str) -> bool {
    matches!(kind, "gauge" | "value" | "bar" | "graph")
}

fn default_widget(kind: &str) -> Widget {
    let (w, h, src) = match kind {
        "gauge" => (130, 130, "cpu_t"),
        "bar" => (150, 40, "cpu_l"),
        "graph" => (288, 100, "cpu_t"),
        "fx" => (320, 240, ""),
        "clock" => (140, 50, ""),
        "date" => (140, 24, ""),
        "info" => (160, 20, ""),
        "text" => (160, 40, ""),
        "deco" => (200, 140, ""),
        "panel" => (160, 110, ""),
        "media" => (320, 240, ""),
        _ => (110, 56, "cpu_t"),
    };
    Widget { kind: kind.into(), x: (LW as i32 - w) / 2, y: (LH as i32 - h) / 2, w, h, src: src.into(), ..Default::default() }
}

fn snap(v: i32) -> i32 {
    (v as f32 / SNAP as f32).round() as i32 * SNAP
}

impl RgbApp {
    pub(super) fn lcd_animating(&self) -> bool {
        let cfg = self.eng.cfg();
        crate::lcd_draw::wants_fast(&cfg.lcd.widgets) || (cfg.lcd.widgets.iter().any(|w| w.kind == "media") && crate::lcd::media().lock().animated())
    }

    /// Ve lai anh xem truoc (goi trong render khi dang o trang nay)
    pub(super) fn refresh_lcd_preview(&mut self, cfg: &Config, window: &mut Window, cx: &mut Context<Self>) {
        let mut lc = cfg.lcd.clone();
        self.lcd_live(&mut lc.widgets);
        let data = {
            let s = self.eng.sensors();
            let e = self.eng.sensors.extra.read();
            crate::lcd::data(&s, &e)
        };
        self.ensure_lcd_thumbs(&lc.palette, window, cx);
        let cv = crate::lcd::compose(&lc, &data, self.t0.elapsed().as_millis() as u64);
        let mut buf = Vec::with_capacity(LW * LH * 4);
        for p in cv.px.as_chunks::<3>().0 {
            buf.extend_from_slice(&[p[2], p[1], p[0], 255]);
        }
        let Some(img) = image::RgbaImage::from_raw(LW as u32, LH as u32, buf) else { return };
        let ri = Arc::new(RenderImage::new(vec![image::Frame::new(img)]));
        if let Some(old) = self.lcd_img.replace(ri) {
            cx.drop_image(old, Some(window));
        }
    }

    /// Anh thu nho cac mau (160x120, ve lai khi doi bo mau)
    fn ensure_lcd_thumbs(&mut self, pal: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.lcd_thumbs.as_ref().is_some_and(|(p, _)| p == pal) {
            return;
        }
        let data = {
            let s = self.eng.sensors();
            let e = self.eng.sensors.extra.read();
            crate::lcd::data(&s, &e)
        };
        let mut d = data;
        d.t = 4.0;
        let (tw, th) = (LW / 2, LH / 2);
        let v: Vec<Arc<RenderImage>> = PRESETS
            .iter()
            .filter_map(|(k, _)| {
                let cv = crate::lcd_draw::render(&crate::lcd_draw::preset(k), pal, &d, 100, |_| None);
                // thu nho 2x bang trung binh 4 diem anh
                let mut buf = Vec::with_capacity(tw * th * 4);
                for y in 0..th {
                    for x in 0..tw {
                        let mut a = [0u32; 3];
                        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                            let o = ((y * 2 + dy) * LW + x * 2 + dx) * 3;
                            for c in 0..3 {
                                a[c] += cv.px[o + c] as u32;
                            }
                        }
                        buf.extend_from_slice(&[(a[2] / 4) as u8, (a[1] / 4) as u8, (a[0] / 4) as u8, 255]);
                    }
                }
                image::RgbaImage::from_raw(tw as u32, th as u32, buf).map(|i| Arc::new(RenderImage::new(vec![image::Frame::new(i)])))
            })
            .collect();
        if let Some((_, old)) = self.lcd_thumbs.replace((pal.to_string(), v)) {
            for o in old {
                cx.drop_image(o, Some(window));
            }
        }
    }

    /// Sua bo cuc co ghi lich su (Hoan tac / Lam lai)
    pub(super) fn lcd_edit<F: FnOnce(&mut Config) + 'static>(&mut self, f: F) {
        let cur = self.eng.cfg().lcd;
        self.lcd_push_hist((cur.widgets, cur.media, cur.palette));
        self.set(f);
    }

    pub(super) fn lcd_push_hist(&mut self, snap: LcdSnap) {
        self.lcd_hist.push(snap);
        if self.lcd_hist.len() > HIST_MAX {
            self.lcd_hist.remove(0);
        }
        self.lcd_fut.clear();
        self.lcd_last = None;
    }

    /// Roi trang / dong cua so: ghi not nhung gi dang lam do
    pub(super) fn lcd_leave(&mut self) {
        self.lcd_text_commit();
        self.lcd_commit_drag();
        self.lcd_scrub_end();
    }

    /// `redo`: false = hoan tac, true = lam lai
    pub(super) fn lcd_step(&mut self, redo: bool) {
        self.lcd_text = None;
        self.lcd_last = None;
        let (from, to) = if redo { (&mut self.lcd_fut, &mut self.lcd_hist) } else { (&mut self.lcd_hist, &mut self.lcd_fut) };
        let Some((ws, media, pal)) = from.pop() else { return };
        let cur = self.eng.cfg().lcd;
        let cur_n = cur.widgets.len();
        to.push((cur.widgets, cur.media, cur.palette));
        self.lcd_drag = None;
        self.lcd_sel = self.lcd_sel.filter(|&i| i < ws.len());
        if ws.len() != cur_n {
            self.lcd_multi.clear();
        }
        self.set(move |c| {
            c.lcd.widgets = ws;
            c.lcd.media = media;
            c.lcd.palette = pal;
        });
    }

    // ------------------------------------------------- thu vien cua toi --
    pub(super) fn lcd_save_current(&mut self) {
        self.set(|c| {
            let mut n = c.lcd.saved.len() + 1;
            let name = loop {
                let s = tf("Bố cục {}", &[&n]);
                if !c.lcd.saved.iter().any(|x| x.name == s) {
                    break s;
                }
                n += 1;
            };
            c.lcd.saved.push(crate::config::SavedLayout { name, palette: c.lcd.palette.clone(), widgets: c.lcd.widgets.clone() });
        });
    }

    fn lcd_load_saved(&mut self, i: usize) {
        let Some(s) = self.eng.cfg().lcd.saved.get(i).cloned() else { return };
        self.lcd_select(None);
        self.lcd_edit(move |c| {
            c.lcd.widgets = s.widgets;
            if !s.palette.is_empty() {
                c.lcd.palette = s.palette;
            }
        });
    }

    fn lcd_del_saved(&mut self, i: usize) {
        self.set(move |c| {
            if i < c.lcd.saved.len() {
                let n = c.lcd.saved.remove(i).name;
                c.lcd.rotate.retain(|k| *k != format!("s:{n}"));
            }
        });
    }

    fn lcd_export(&mut self, cx: &mut Context<Self>) {
        let lc = self.eng.cfg().lcd;
        let data = crate::config::SavedLayout { name: String::new(), palette: lc.palette, widgets: lc.widgets };
        let dir = dirs::document_dir().unwrap_or_else(|| ".".into());
        let rx = cx.prompt_for_new_path(&dir, Some("rgbsync-lcd.json"));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(p))) = rx.await {
                let r = serde_json::to_string_pretty(&data).map_err(anyhow::Error::from).and_then(|s| std::fs::write(&p, s).map_err(Into::into));
                let _ = this.update(cx, |v, cx| {
                    v.lcd_msg = match r {
                        Ok(()) => tf("Đã lưu {}", &[&p.display()]),
                        Err(e) => tf("Lỗi: {}", &[&e]),
                    };
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn lcd_import(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr("Mở bố cục").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(p) = paths.first().cloned()
            {
                let r = std::fs::read_to_string(&p)
                    .map_err(anyhow::Error::from)
                    .and_then(|s| serde_json::from_str::<crate::config::SavedLayout>(&s).map_err(Into::into));
                let _ = this.update(cx, |v, cx| {
                    match r {
                        Ok(mut s) if !s.widgets.is_empty() => {
                            s.name = p.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| "import".into());
                            v.set(move |c| {
                                c.lcd.saved.retain(|x| x.name != s.name);
                                c.lcd.saved.push(s);
                            });
                            let i = v.eng.cfg().lcd.saved.len() - 1;
                            v.lcd_load_saved(i);
                            v.lcd_msg = String::new();
                        }
                        Ok(_) => v.lcd_msg = tr("File không có thành phần nào").into(),
                        Err(e) => v.lcd_msg = tf("Lỗi: {}", &[&e]),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Hang chip chon 1 gia tri so
    fn lcd_chips(&self, t: &Theme, id: &str, opts: &[(i32, String)], cur: i32, set: fn(&mut Config, i32), cx: &mut Context<Self>) -> Div {
        div().flex().flex_wrap().gap(px(6.)).children(opts.iter().map(|(v, name)| {
            let v = *v;
            self.small_btn(t, SharedString::from(format!("{id}-{v}")), name, cur == v).on_click(cx.listener(move |this, _, _, cx| {
                this.set(move |c| set(c, v));
                cx.notify();
            }))
        }))
    }

    // ------------------------------------------------- chon nhieu --
    /// Chon dung 1 thanh phan (hoac bo chon)
    fn lcd_select(&mut self, i: Option<usize>) {
        self.lcd_sel = i;
        self.lcd_multi.clear();
    }

    /// Moi thanh phan dang chon, thanh phan chinh dung dau
    fn lcd_sels(&self) -> Vec<usize> {
        let n = self.eng.cfg().lcd.widgets.len();
        self.lcd_sel.iter().chain(self.lcd_multi.iter()).copied().filter(|&i| i < n).collect()
    }

    /// Ctrl+bam: them vao / bo khoi nhom dang chon
    fn lcd_toggle_sel(&mut self, i: usize) {
        if self.lcd_sel == Some(i) {
            self.lcd_sel = self.lcd_multi.pop();
        } else if let Some(p) = self.lcd_multi.iter().position(|&j| j == i) {
            self.lcd_multi.remove(p);
        } else {
            self.lcd_multi.extend(self.lcd_sel.replace(i));
        }
        self.lcd_tab = 0;
    }

    fn lcd_select_all(&mut self) {
        let n = self.eng.cfg().lcd.widgets.len();
        self.lcd_sel = n.checked_sub(1);
        self.lcd_multi = (0..n.saturating_sub(1)).collect();
        self.lcd_tab = 0;
    }

    /// Bam vao 1 thanh phan trong nhom: giu ca nhom (de keo), chi doi thanh phan chinh
    fn lcd_focus_sel(&mut self, i: usize) {
        match self.lcd_multi.iter().position(|&j| j == i) {
            Some(p) => {
                self.lcd_multi.remove(p);
                self.lcd_multi.extend(self.lcd_sel.replace(i));
            }
            None if self.lcd_sel == Some(i) => {}
            None => self.lcd_select(Some(i)),
        }
    }

    /// Thay doi dang keo do (chua ghi)
    fn lcd_live(&self, ws: &mut [Widget]) {
        if let Some(d) = &self.lcd_drag {
            apply_drag(ws, &self.lcd_group(d.idx), d);
        }
        if let Some(sc) = &self.lcd_scrub {
            apply_scrub(ws, &self.lcd_group(sc.i), sc);
        }
    }

    /// Nhom chua `i`: ca nhom dang chon neu `i` thuoc nhom, khong thi rieng `i`
    fn lcd_group(&self, i: usize) -> Vec<usize> {
        let v = self.lcd_sels();
        if v.contains(&i) { v } else { vec![i] }
    }

    /// Sua thanh phan `i` va moi thanh phan dang chon cung no (1 buoc Hoan tac)
    fn lcd_each<F: Fn(&mut Widget) + 'static>(&mut self, i: usize, f: F) {
        let ids = self.lcd_group(i);
        self.lcd_edit(move |c| {
            for j in ids {
                if let Some(w) = c.lcd.widgets.get_mut(j) {
                    f(w);
                }
            }
        });
    }

    /// Nhu lcd_each, nhung cac lan lien tiep cung `tag` (giu phim, lan chuot) gop thanh 1 buoc Hoan tac
    fn lcd_each_merge<F: Fn(&mut Widget) + 'static>(&mut self, tag: &str, i: usize, f: F) {
        let ids = self.lcd_group(i);
        let tag = format!("{tag}{ids:?}");
        let same = self.lcd_last.as_ref().is_some_and(|(k, at)| *k == tag && at.elapsed() < Duration::from_millis(800));
        let run = move |c: &mut Config| {
            for j in ids {
                if let Some(w) = c.lcd.widgets.get_mut(j) {
                    f(w);
                }
            }
        };
        if same {
            self.set(run)
        } else {
            self.lcd_edit(run)
        }
        self.lcd_last = Some((tag, Instant::now()));
    }

    /// Doi co thanh phan dang chon (Ctrl + mui ten)
    fn lcd_resize(&mut self, dw: i32, dh: i32) {
        let Some(i) = self.lcd_sel else { return };
        self.lcd_each_merge("size", i, move |w| {
            w.w = (w.w + dw).clamp(MIN_WH, LW as i32 * 2);
            w.h = (w.h + dh).clamp(MIN_WH, LH as i32 * 2);
        });
    }

    /// Doi lop: `up` = len tren. Ca nhom di cung, giu thu tu trong nhom
    fn lcd_layer(&mut self, up: bool) {
        let n = self.eng.cfg().lcd.widgets.len();
        let mut ids = self.lcd_sels();
        let mut order: Vec<usize> = (0..ids.len()).collect();
        order.sort_by_key(|&k| if up { n - ids[k] } else { ids[k] });
        let mut swaps = Vec::new();
        for k in order {
            let i = ids[k];
            let j = if up { i + 1 } else { i.wrapping_sub(1) };
            if j < n && !ids.contains(&j) {
                swaps.push((i, j));
                ids[k] = j;
            }
        }
        if swaps.is_empty() {
            return;
        }
        self.lcd_edit(move |c| {
            for (i, j) in swaps {
                c.lcd.widgets.swap(i, j);
            }
        });
        self.lcd_sel = ids.first().copied();
        self.lcd_multi = ids.split_off(1);
    }

    fn lcd_dup(&mut self) {
        let mut ids = self.lcd_sels();
        ids.sort_unstable();
        let Some(&top) = ids.last() else { return };
        let k = ids.len();
        self.lcd_edit(move |c| {
            let copies: Vec<Widget> = ids
                .iter()
                .filter_map(|&i| c.lcd.widgets.get(i).cloned())
                .map(|mut w| {
                    w.x += 10;
                    w.y += 10;
                    w
                })
                .collect();
            c.lcd.widgets.splice(top + 1..top + 1, copies);
        });
        self.lcd_sel = Some(top + k);
        self.lcd_multi = (top + 1..top + k).collect();
    }

    /// Xoay thanh phan dang chon them `deg` do (giu trong -180..180)
    fn lcd_rotate(&mut self, deg: i32) {
        let Some(i) = self.lcd_sel else { return };
        self.lcd_each_merge("rot", i, move |w| w.rot = (w.rot + deg + 180).rem_euclid(360) - 180);
    }

    /// Can giua man hinh: 0 ngang, 1 doc. Nhieu thanh phan: can ca nhom, giu vi tri tuong doi
    fn lcd_center(&mut self, axis: u8) {
        let Some(i) = self.lcd_sel else { return };
        let ws = self.eng.cfg().lcd.widgets;
        let ids = self.lcd_sels();
        let span = |f: fn(&Widget) -> (i32, i32)| {
            let v: Vec<(i32, i32)> = ids.iter().filter_map(|&j| ws.get(j)).map(f).collect();
            (v.iter().map(|p| p.0).min().unwrap_or(0), v.iter().map(|p| p.0 + p.1).max().unwrap_or(0))
        };
        if axis == 0 {
            let (a, b) = span(|w| (w.x, w.w));
            let d = (LW as i32 - (b - a)) / 2 - a;
            self.lcd_each(i, move |w| w.x += d);
        } else {
            let (a, b) = span(|w| (w.y, w.h));
            let d = (LH as i32 - (b - a)) / 2 - a;
            self.lcd_each(i, move |w| w.y += d);
        }
    }

    /// Chon thanh phan ke tiep (Tab) / truoc do (Shift+Tab), theo thu tu lop tu tren xuong
    fn lcd_cycle(&mut self, back: bool) {
        let n = self.eng.cfg().lcd.widgets.len();
        if n == 0 {
            return;
        }
        self.lcd_select(Some(match self.lcd_sel {
            None => n - 1,
            Some(i) if back => (i + 1) % n,
            Some(i) => (i + n - 1) % n,
        }));
        self.lcd_tab = 0;
    }

    fn lcd_scrub_end(&mut self) {
        if let Some(sc) = self.lcd_scrub.take()
            && sc.cur != sc.v0
        {
            let ids = self.lcd_group(sc.i);
            self.lcd_edit(move |c| apply_scrub(&mut c.lcd.widgets, &ids, &sc));
        }
    }

    fn lcd_delete(&mut self, i: usize) {
        self.lcd_text = None;
        self.lcd_edit(move |c| {
            if i < c.lcd.widgets.len() {
                c.lcd.widgets.remove(i);
            }
        });
        self.lcd_select(None);
        self.lcd_drag = None;
    }

    /// Xoa moi thanh phan dang chon
    fn lcd_delete_sel(&mut self) {
        let mut ids = self.lcd_sels();
        if ids.is_empty() {
            return;
        }
        ids.sort_unstable();
        self.lcd_text = None;
        self.lcd_edit(move |c| {
            for i in ids.into_iter().rev() {
                c.lcd.widgets.remove(i);
            }
        });
        self.lcd_select(None);
        self.lcd_drag = None;
    }

    /// Dich thanh phan dang chon bang phim mui ten
    fn lcd_nudge(&mut self, dx: i32, dy: i32) {
        let Some(i) = self.lcd_sel else { return };
        self.lcd_each_merge("move", i, move |w| {
            w.x = (w.x + dx).clamp(-w.w / 2, LW as i32 - w.w / 2);
            w.y = (w.y + dy).clamp(-w.h / 2, LH as i32 - w.h / 2);
        });
    }

    fn lcd_commit_drag(&mut self) {
        let Some(d) = self.lcd_drag.take() else { return };
        if d.cur != d.r0 {
            let ids = self.lcd_group(d.idx);
            self.lcd_edit(move |c| apply_drag(&mut c.lcd.widgets, &ids, &d));
        } else if !d.resize && !d.moved {
            // bam (khong keo) vao 1 thanh phan trong nhom = chon rieng no
            self.lcd_select(Some(d.idx));
        }
    }

    fn lcd_drag_to(&mut self, pos: Point<Pixels>, keep_ratio: bool) {
        let ws = self.eng.cfg().lcd.widgets;
        let ids = self.lcd_drag.map(|d| self.lcd_group(d.idx)).unwrap_or_default();
        let Some(d) = self.lcd_drag.as_mut() else { return };
        d.ratio = keep_ratio;
        let dx = ((f32::from(pos.x) - f32::from(d.m0.x)) / SC).round() as i32;
        let dy = ((f32::from(pos.y) - f32::from(d.m0.y)) / SC).round() as i32;
        d.moved |= dx != 0 || dy != 0;
        let [x, y, w, h] = d.r0;
        let (sw, sh) = (LW as i32, LH as i32);
        // keo ca nhom: khong thanh phan nao bi day khuat qua nua khoi man hinh
        let lim = |v: i32, f: fn(&Widget) -> (i32, i32), s: i32| {
            let it = || ids.iter().filter_map(|&j| ws.get(j)).map(f);
            let lo = it().map(|(p, z)| -z / 2 - p).max().unwrap_or(0).min(0);
            let hi = it().map(|(p, z)| s - z / 2 - p).min().unwrap_or(0).max(0);
            v.clamp(lo, hi)
        };
        d.cur = if d.resize && keep_ratio {
            // Shift: giu ti le goc, lay theo chieu keo nhieu hon; khong hut luoi
            let k = ((w + dx) as f32 / w.max(1) as f32).max((h + dy) as f32 / h.max(1) as f32);
            let kmin = (MIN_WH as f32 / w.min(h).max(1) as f32).max(0.01);
            let kmax = ((sw - x.max(0)) as f32 / w.max(1) as f32).min((sh - y.max(0)) as f32 / h.max(1) as f32).max(kmin);
            let k = k.clamp(kmin, kmax);
            [x, y, (w as f32 * k).round() as i32, (h as f32 * k).round() as i32]
        } else if d.resize {
            let nw = snap(w + dx).clamp(MIN_WH, sw - x.max(0));
            let nh = snap(h + dy).clamp(MIN_WH, sh - y.max(0));
            [x, y, nw, nh]
        } else {
            [x + lim(snap(x + dx) - x, |w| (w.x, w.w), sw), y + lim(snap(y + dy) - y, |w| (w.y, w.h), sh), w, h]
        };
        // hut vao mep / giua man hinh va cac thanh phan khac
        let (mut tx, mut ty) = (vec![0, sw / 2, sw], vec![0, sh / 2, sh]);
        for (j, o) in ws.iter().enumerate() {
            if !ids.contains(&j) && !(o.w >= sw && o.h >= sh) {
                tx.extend([o.x, o.x + o.w / 2, o.x + o.w]);
                ty.extend([o.y, o.y + o.h / 2, o.y + o.h]);
            }
        }
        let best = |edges: &[i32], targets: &[i32]| -> Option<(i32, i32)> {
            let mut b: Option<(i32, i32)> = None;
            for &e in edges {
                for &t in targets {
                    let dlt = t - e;
                    if dlt.abs() <= GUIDE_PX && b.is_none_or(|(bd, _)| dlt.abs() < bd.abs()) {
                        b = Some((dlt, t));
                    }
                }
            }
            b
        };
        let [cx_, cy_, cw, ch] = d.cur;
        d.guide = [None, None];
        if d.resize && keep_ratio {
            return;
        }
        if d.resize {
            if let Some((dl, t)) = best(&[cx_ + cw], &tx) {
                d.cur[2] = (cw + dl).max(MIN_WH);
                d.guide[0] = Some(t);
            }
            if let Some((dl, t)) = best(&[cy_ + ch], &ty) {
                d.cur[3] = (ch + dl).max(MIN_WH);
                d.guide[1] = Some(t);
            }
        } else {
            if let Some((dl, t)) = best(&[cx_, cx_ + cw / 2, cx_ + cw], &tx) {
                d.cur[0] += dl;
                d.guide[0] = Some(t);
            }
            if let Some((dl, t)) = best(&[cy_, cy_ + ch / 2, cy_ + ch], &ty) {
                d.cur[1] += dl;
                d.guide[1] = Some(t);
            }
        }
    }

    fn lcd_pick_media(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr("Chọn ảnh / GIF").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(p) = paths.first()
            {
                let p = p.display().to_string();
                let _ = this.update(cx, |v, cx| {
                    v.lcd_set_media(p);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn lcd_set_media(&mut self, path: String) {
        self.lcd_edit(move |c| {
            c.lcd.media = path;
            // chua co khung anh nao -> them 1 khung phu ca man hinh, nam duoi cung
            if !c.lcd.widgets.iter().any(|w| w.kind == "media") {
                c.lcd.widgets.insert(0, default_widget("media"));
            }
        });
        self.lcd_select(None);
    }

    pub(super) fn small_btn(&self, t: &Theme, id: impl Into<ElementId>, label: &str, on: bool) -> Stateful<Div> {
        div()
            .id(id)
            .px(px(10.))
            .py(px(6.))
            .rounded(px(2.))
            .cursor_pointer()
            .text_size(px(12.))
            .when(on, |d| d.bg(t.seg_on).text_color(t.seg_on_text).font_weight(FontWeight::SEMIBOLD))
            .when(!on, |d| d.bg(t.seg_bg).text_color(t.text2).hover(|s| s.bg(t.panel2)))
            .child(label.to_string())
    }

    pub(super) fn page_lcd(&self, t: &Theme, cfg: &Config, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.eng.status();
        let lc = &cfg.lcd;
        let mut ws = lc.widgets.clone();
        self.lcd_live(&mut ws);
        let sel = self.lcd_sel.filter(|&i| i < ws.len());
        let sels = self.lcd_sels();
        let media_err = crate::lcd::media().lock().err.clone();

        // ------------------------------------------------ xem truoc --
        // thanh phan dang chon nam tren cung de keo duoc; rieng nen phu kin man thi giu dung lop,
        // khong thi no che het cac thanh phan khac (khong Ctrl+bam them duoc)
        let raised = |i: usize| sels.contains(&i) && !(ws[i].w >= LW as i32 && ws[i].h >= LH as i32);
        let order = (0..ws.len()).filter(|&i| !raised(i)).chain((0..ws.len()).filter(|&i| raised(i)));
        let overlays = order.map(|i| {
            let w = &ws[i];
            let is_sel = sels.contains(&i);
            div()
                .id(("lw", i))
                .absolute()
                .left(px(w.x as f32 * SC))
                .top(px(w.y as f32 * SC))
                .w(px(w.w as f32 * SC))
                .h(px(w.h as f32 * SC))
                .cursor_move()
                .border_1()
                .when(is_sel, |d| d.border_2().border_color(t.accent))
                .when(!is_sel, |d| d.border_color(c(0x00000000)).hover(|s| s.border_color(c(0xFFFFFF55))))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        let Some(w) = this.eng.cfg().lcd.widgets.get(i).cloned() else { return };
                        let r = [w.x, w.y, w.w, w.h];
                        if e.modifiers.control {
                            this.lcd_toggle_sel(i);
                            cx.stop_propagation();
                            cx.notify();
                            return;
                        }
                        this.lcd_focus_sel(i);
                        this.lcd_drag = Some(LcdDrag { idx: i, resize: false, ratio: false, moved: false, m0: e.position, r0: r, cur: r, guide: [None, None] });
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
        });
        // o doi co cua thanh phan chinh: luon nam tren cung
        let handle = sel.map(|i| {
            let w = &ws[i];
            div()
                .id(("lrs", i))
                .absolute()
                .left(px((w.x + w.w) as f32 * SC - 6.))
                .top(px((w.y + w.h) as f32 * SC - 6.))
                .size(px(12.))
                .bg(t.accent)
                .cursor_nwse_resize()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        let Some(w) = this.eng.cfg().lcd.widgets.get(i).cloned() else { return };
                        let r = [w.x, w.y, w.w, w.h];
                        this.lcd_drag = Some(LcdDrag { idx: i, resize: true, ratio: false, moved: false, m0: e.position, r0: r, cur: r, guide: [None, None] });
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
        });

        let preview = div()
            .id("lcd-prev")
            .relative()
            .flex_none()
            .w(px(LW as f32 * SC))
            .h(px(LH as f32 * SC))
            .bg(c(0x000000FF))
            .border_1()
            .border_color(t.line)
            .when_some(self.lcd_img.clone(), |d, ri| d.child(img(ri).absolute().inset_0().size_full()))
            .children(overlays)
            .children(handle)
            // duong giong khi keo
            .when_some(self.lcd_drag.and_then(|d| d.guide[0]), |d, gx| {
                d.child(div().absolute().top_0().bottom_0().left(px(gx as f32 * SC)).w(px(1.)).bg(rgba(0xFF2BD6FF)))
            })
            .when_some(self.lcd_drag.and_then(|d| d.guide[1]), |d, gy| {
                d.child(div().absolute().left_0().right_0().top(px(gy as f32 * SC)).h(px(1.)).bg(rgba(0xFF2BD6FF)))
            })
            // bam vao vung trong = bo chon
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, _, cx| {
                    if !e.modifiers.control {
                        this.lcd_select(None);
                    }
                    cx.notify();
                }),
            )
            // keo tha anh / GIF tu Explorer vao
            .on_drop(cx.listener(|this, p: &ExternalPaths, _, cx| {
                if let Some(f) = p.paths().first() {
                    this.lcd_set_media(f.display().to_string());
                    cx.notify();
                }
            }));

        let status_ok = st.lcd == "Đang chạy";
        let has_sel = sel.is_some();
        let n = ws.len();

        // thanh cong cu: hoan tac + thao tac voi thanh phan dang chon
        let tool = |this: &Self, id: &'static str, s: String, ok: bool| this.small_btn(t, id, &s, false).when(!ok, |d| d.opacity(0.4));
        let toolbar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(tool(self, "l-undo", format!("↶ {}", tr("Hoàn tác")), !self.lcd_hist.is_empty()).on_click(cx.listener(|this, _, _, cx| {
                this.lcd_step(false);
                cx.notify();
            })))
            .child(tool(self, "l-redo", format!("↷ {}", tr("Làm lại")), !self.lcd_fut.is_empty()).on_click(cx.listener(|this, _, _, cx| {
                this.lcd_step(true);
                cx.notify();
            })))
            .child(div().w(px(1.)).h(px(18.)).mx(px(4.)).bg(t.line))
            .child(tool(self, "l-up", format!("▲ {}", tr("Lên lớp")), has_sel).on_click(cx.listener(|this, _, _, cx| {
                this.lcd_layer(true);
                cx.notify();
            })))
            .child(tool(self, "l-down", format!("▼ {}", tr("Xuống lớp")), has_sel).on_click(cx.listener(|this, _, _, cx| {
                this.lcd_layer(false);
                cx.notify();
            })))
            .child(tool(self, "l-dup", tr("Nhân đôi").to_string(), has_sel).on_click(cx.listener(|this, _, _, cx| {
                this.lcd_dup();
                cx.notify();
            })))
            .child(tool(self, "l-del", format!("✕ {}", tr("Xoá")), has_sel).text_color(t.bad).on_click(cx.listener(|this, _, _, cx| {
                this.lcd_delete_sel();
                cx.notify();
            })));

        let add = div().flex().flex_wrap().gap(px(6.)).children(KINDS.iter().map(|(k, name)| {
            let k = *k;
            self.small_btn(t, SharedString::from(format!("la-{k}")), &format!("+ {}", tr(name)), false).on_click(cx.listener(move |this, _, _, cx| {
                if k == "media" && this.eng.cfg().lcd.media.is_empty() {
                    this.lcd_pick_media(cx);
                    return;
                }
                let n = this.eng.cfg().lcd.widgets.len();
                // nen (nen chay) nam duoi cung, con lai nam tren cung
                let bottom = k == "fx";
                this.lcd_edit(move |c| if bottom { c.lcd.widgets.insert(0, default_widget(k)) } else { c.lcd.widgets.push(default_widget(k)) });
                this.lcd_select(Some(if bottom { 0 } else { n }));
                this.lcd_tab = 0;
                cx.notify();
            }))
        }));

        // danh sach lop: tren cung = nam tren cung man hinh
        let layers = div().flex().flex_col().gap(px(2.)).children((0..n).rev().map(|i| {
            let w = &ws[i];
            let is_sel = sels.contains(&i);
            let sub = if has_src(&w.kind) {
                src_name(&w.src).to_string()
            } else {
                styles(&w.kind).iter().find(|s| s.0 == w.style).map(|s| tr(s.1).to_string()).unwrap_or_default()
            };
            div()
                .id(("ll", i))
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .py(px(4.))
                .rounded(px(2.))
                .cursor_pointer()
                .when(is_sel, |d| d.bg(t.panel2).border_l_2().border_color(t.accent))
                .when(!is_sel, |d| d.hover(|s| s.bg(t.panel2)))
                .child(div().w(px(18.)).text_size(px(10.5)).text_color(t.muted).child(format!("{}", n - i)))
                .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(kind_name(&w.kind)))
                .child(div().flex_1().text_size(px(11.5)).text_color(t.muted).child(sub))
                .child(div().text_size(px(10.5)).text_color(t.muted).child(format!("{}×{}", w.w, w.h)))
                .child(
                    div()
                        .id(("lx", i))
                        .px(px(6.))
                        .rounded(px(2.))
                        .text_size(px(12.))
                        .text_color(t.muted)
                        .hover(|s| s.bg(t.seg_bg).text_color(t.bad))
                        .child("✕")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.lcd_delete(i);
                            cx.stop_propagation();
                            cx.notify();
                        })),
                )
                .on_click(cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                    if e.modifiers().control {
                        this.lcd_toggle_sel(i);
                    } else {
                        this.lcd_select(Some(i));
                    }
                    this.lcd_tab = 0;
                    cx.notify();
                }))
        }));

        let left = div()
            .id("lcd-left")
            .flex_1()
            .min_h_0()
            .p(px(18.))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            // khoi trong flex_none: cot chi cuon, khong bop preview khi cua so thap
            .child(div().flex_none().flex().flex_col().gap(px(10.)).child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(div().font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(px(15.)).child(tr("MÀN HÌNH TẢN NHIỆT")))
                    .child(div().text_size(px(11.5)).text_color(t.muted).child("320 × 240"))
                    .child(div().flex_1())
                    .child(div().size(px(7.)).rounded(px(4.)).bg(if status_ok { t.ok } else if lc.on && !st.lcd.starts_with("Tạm tắt") { t.bad } else { t.muted }))
                    .child(div().text_size(px(12.)).text_color(t.text2).child(tr(&st.lcd).to_string()))
                    .child(self.toggle(t, "lcd-on", lc.on, |c| c.lcd.on = !c.lcd.on, cx)),
            )
            .child(toolbar)
            .child(preview)
            .child(div().text_size(px(11.)).text_color(t.muted).child(tr(
                "Kéo để di chuyển · Ctrl+bấm: chọn nhiều · Ctrl+A: chọn hết · kéo ô cam ở góc để đổi cỡ (giữ Shift: giữ tỉ lệ) · R / Shift+R: xoay ±15° · mũi tên: dịch (Shift ×10) · Ctrl + mũi tên: đổi cỡ · C / V: giữa ngang / dọc · [ ]: đổi lớp · Tab: chọn ô kế · Ctrl+D: nhân đôi · Delete: xoá · kéo hoặc lăn chuột trên ô số để chỉnh · thả ảnh/GIF vào khung để làm nền",
            )))
            .child(sec(t, tr("Thêm thành phần")))
            .child(add)
            .child(sec(t, tr("Các lớp (trên cùng nằm trên)")))
            .child(layers));

        // ------------------------------------------------ bang ben phai --
        let tab = self.lcd_tab;
        let tabs = div().flex().gap(px(4.)).p(px(3.)).rounded(px(2.)).bg(t.seg_bg).children(
            [(0u8, tr("Thành phần")), (1, tr("Mẫu & bố cục")), (2, tr("Cài đặt màn"))].into_iter().map(|(k, name)| {
                div()
                    .id(("ltab", k as usize))
                    .flex_1()
                    .py(px(7.))
                    .flex()
                    .justify_center()
                    .rounded(px(2.))
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .when(tab == k, |d| d.bg(t.seg_on).text_color(t.seg_on_text).font_weight(FontWeight::SEMIBOLD))
                    .when(tab != k, |d| d.text_color(t.text2).hover(|s| s.bg(t.panel2)))
                    .child(name)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.lcd_tab = k;
                        cx.notify();
                    }))
            }),
        );

        let mut right = div()
            .id(("lcd-side", tab as usize))
            .flex_1()
            .min_h_0()
            .px(px(18.))
            .pb(px(18.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .overflow_y_scroll()
            .on_scroll(cx.listener(|this, _: &gpui::ScrollEvent, _, _| this.lcd_scrolled = Some(Instant::now())));

        match tab {
            // ---- thanh phan dang chon
            0 => {
                right = match sel {
                    Some(i) => right.child(self.lcd_props(t, &ws[i], i, &lc.media, &media_err, cx)),
                    None => right.child(
                        div()
                            .py(px(30.))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(6.))
                            .child(div().text_size(px(13.)).text_color(t.text2).child(tr("Chưa chọn thành phần nào")))
                            .child(
                                div().text_size(px(11.5)).text_color(t.muted).child(tr("Bấm vào một ô trên màn xem trước hoặc trong danh sách lớp để chỉnh")),
                            ),
                    ),
                };
            }
            // ---- mau + bo cuc cua toi
            1 => {
                let thumbs = self.lcd_thumbs.as_ref().map(|(_, v)| v.clone()).unwrap_or_default();
                let presets = div().flex().flex_wrap().gap(px(8.)).children(PRESETS.iter().enumerate().map(|(i, (k, name))| {
                    let k = *k;
                    div()
                        .id(SharedString::from(format!("lp-{k}")))
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .p(px(3.))
                        .rounded(px(2.))
                        .border_1()
                        .border_color(t.line)
                        .cursor_pointer()
                        .hover(|s| s.border_color(t.accent).bg(t.panel2))
                        .child(div().w(px(128.)).h(px(96.)).bg(rgba(0x000000ff)).when_some(thumbs.get(i).cloned(), |d, ri| d.child(img(ri).size_full())))
                        .child(div().w(px(128.)).text_size(px(11.)).text_color(t.muted).overflow_hidden().child(tr(name)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.lcd_select(None);
                            this.lcd_edit(move |c| c.lcd.widgets = crate::lcd_draw::preset(k));
                            this.toast = Some((tr("Đã thay bố cục. Ctrl+Z để quay lại.").into(), Instant::now()));
                            cx.notify();
                        }))
                }));
                let asking = |i: usize| self.lcd_del_ask.is_some_and(|(j, at)| j == i && at.elapsed() < ASK);
                let mylib = div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .child(self.small_btn(t, "lsv-save", &format!("+ {}", tr("Lưu bố cục hiện tại")), false).on_click(cx.listener(|this, _, _, cx| {
                                this.lcd_save_current();
                                cx.notify();
                            })))
                            .child(self.small_btn(t, "lsv-exp", tr("Xuất file…"), false).on_click(cx.listener(|this, _, _, cx| this.lcd_export(cx))))
                            .child(self.small_btn(t, "lsv-imp", tr("Mở file…"), false).on_click(cx.listener(|this, _, _, cx| this.lcd_import(cx)))),
                    )
                    .when(!self.lcd_msg.is_empty(), |d| d.child(div().text_size(px(11.)).text_color(t.muted).child(self.lcd_msg.clone())))
                    .children(lc.saved.iter().enumerate().map(|(i, s)| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(self.lcd_text_field(t, &format!("lsn-{i}"), lcd_text::TextTarget::Saved(i), &s.name, "", cx).flex_1())
                            .child(self.small_btn(t, SharedString::from(format!("lsv-o{i}")), tr("Mở"), false).on_click(cx.listener(move |this, _, _, cx| {
                                this.lcd_text_commit();
                                this.lcd_load_saved(i);
                                cx.notify();
                            })))
                            .child(
                                self.small_btn(t, SharedString::from(format!("lsv-d{i}")), if asking(i) { tr("Xoá?") } else { "✕" }, false)
                                    .text_color(t.bad)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        // khong hoan tac duoc nen phai bam 2 lan
                                        if !this.lcd_del_ask.take().is_some_and(|(j, at)| j == i && at.elapsed() < ASK) {
                                            this.lcd_del_ask = Some((i, Instant::now()));
                                            cx.notify();
                                            return;
                                        }
                                        this.lcd_text = None;
                                        this.lcd_del_saved(i);
                                        cx.notify();
                                    })),
                            )
                    }));
                right = right.child(sec(t, tr("Bố cục của tôi"))).child(mylib).child(sec(t, tr("Mẫu khởi đầu (thay bố cục hiện tại)"))).child(presets);
            }
            // ---- cai dat man
            _ => {
                right = right
                    .child(sec(t, tr("Bộ màu")))
                    .child(div().flex().flex_wrap().gap(px(6.)).children(PALETTES.iter().map(|(k, name)| {
                        let k = *k;
                        let pal = crate::lcd_draw::palette(k);
                        let sw = |c3: [u8; 3]| div().size(px(10.)).bg(c(((c3[0] as u32) << 24) | ((c3[1] as u32) << 16) | ((c3[2] as u32) << 8) | 0xFF));
                        self.small_btn(t, SharedString::from(format!("lpal-{k}")), "", lc.palette == k)
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .child(sw(pal.accent))
                            .child(sw(pal.cool))
                            .child(div().ml(px(3.)).child(tr(name)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.lcd_edit(move |c| c.lcd.palette = k.into());
                                cx.notify();
                            }))
                    })))
                    .child(label(t, tr("Độ sáng màn hình")))
                    .child(self.steps(t, "lcd-br", 10, (lc.brightness / 10).clamp(1, 10), |c, v| c.lcd.brightness = v * 10, cx))
                    .child(div().flex().items_center().gap(px(10.)).child(div().flex_1().child(tr("Xoay 180° (lắp block ngược)"))).child(self.toggle(
                        t,
                        "lcd-flip",
                        lc.flip,
                        |c| c.lcd.flip = !c.lcd.flip,
                        cx,
                    )))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .child(tr("Chế độ tương thích"))
                                    .child(div().text_size(px(11.)).text_color(t.muted).child(tr("Bật nếu hình trên màn bị sọc hoặc lệch"))),
                            )
                            .child(self.toggle(t, "lcd-swap", lc.swap_wh, |c| c.lcd.swap_wh = !c.lcd.swap_wh, cx)),
                    );

                // ---- tu xoay vong
                let mut rot_items: Vec<(String, String)> = vec![("my".into(), tr("Bố cục đang sửa").to_string())];
                rot_items.extend(lc.saved.iter().map(|s| (format!("s:{}", s.name), s.name.clone())));
                rot_items.extend(PRESETS.iter().map(|(k, n)| (format!("p:{k}"), tr(n).to_string())));
                right = right
                    .child(sec(t, tr("Tự xoay vòng các màn")))
                    .child(self.lcd_chips(
                        t,
                        "lrs",
                        &[(0, tr("Tắt").into()), (10, "10 s".into()), (20, "20 s".into()), (30, "30 s".into()), (60, "60 s".into())],
                        lc.rotate_secs,
                        |c, v| c.lcd.rotate_secs = v,
                        cx,
                    ))
                    .when(lc.rotate_secs > 0, |d| {
                        d.child(div().text_size(px(11.)).text_color(t.muted).child(tr("Chọn từ 2 màn trở lên để xoay vòng:"))).child(
                            div().flex().flex_wrap().gap(px(6.)).children(rot_items.into_iter().enumerate().map(|(i, (key, name))| {
                                let on = lc.rotate.contains(&key);
                                self.small_btn(t, SharedString::from(format!("lro-{i}")), &name, on).on_click(cx.listener(move |this, _, _, cx| {
                                    let key = key.clone();
                                    this.set(move |c| {
                                        if let Some(p) = c.lcd.rotate.iter().position(|k| *k == key) {
                                            c.lcd.rotate.remove(p);
                                        } else {
                                            c.lcd.rotate.push(key);
                                        }
                                    });
                                    cx.notify();
                                }))
                            })),
                        )
                    });

                // ---- canh bao nong
                right = right
                    .child(sec(t, tr("Cảnh báo quá nóng")))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(div().flex_1().text_size(px(12.)).text_color(t.muted).child(tr("Viền đỏ nhấp nháy và hiện nhiệt độ khi vượt ngưỡng")))
                            .child(self.toggle(t, "lcd-alert", lc.alert, |c| c.lcd.alert = !c.lcd.alert, cx)),
                    )
                    .when(lc.alert, |d| {
                        d.child(div().text_size(px(11.5)).text_color(t.muted).child(tr("Ngưỡng CPU")))
                            .child(self.lcd_chips(
                                t,
                                "lac",
                                &[(80, "80°C".into()), (85, "85°C".into()), (90, "90°C".into()), (95, "95°C".into())],
                                lc.alert_cpu,
                                |c, v| c.lcd.alert_cpu = v,
                                cx,
                            ))
                            .child(div().text_size(px(11.5)).text_color(t.muted).child(tr("Ngưỡng GPU")))
                            .child(self.lcd_chips(
                                t,
                                "lag",
                                &[(75, "75°C".into()), (80, "80°C".into()), (85, "85°C".into()), (90, "90°C".into())],
                                lc.alert_gpu,
                                |c, v| c.lcd.alert_gpu = v,
                                cx,
                            ))
                    });

                // ---- lich tat man
                right = right
                    .child(sec(t, tr("Tự tắt màn hình")))
                    .child(div().flex().items_center().gap(px(10.)).child(div().flex_1().child(tr("Khi khoá máy"))).child(self.toggle(
                        t,
                        "lcd-lock",
                        lc.lock_off,
                        |c| c.lcd.lock_off = !c.lcd.lock_off,
                        cx,
                    )))
                    .child(div().text_size(px(11.5)).text_color(t.muted).child(tr("Khi không dùng máy")))
                    .child(self.lcd_chips(
                        t,
                        "lid",
                        &[(0, tr("Không").into()), (5, tf("{} phút", &[&5])), (10, tf("{} phút", &[&10])), (30, tf("{} phút", &[&30]))],
                        lc.idle_off,
                        |c, v| c.lcd.idle_off = v,
                        cx,
                    ))
                    .child(div().flex().items_center().gap(px(10.)).child(div().flex_1().child(tr("Ban đêm"))).child(self.toggle(
                        t,
                        "lcd-night",
                        lc.night,
                        |c| c.lcd.night = !c.lcd.night,
                        cx,
                    )))
                    .when(lc.night, |d| {
                        d.child(div().text_size(px(11.5)).text_color(t.muted).child(tr("Tắt từ")))
                            .child(self.lcd_chips(
                                t,
                                "lnf",
                                &[(21, "21:00".into()), (22, "22:00".into()), (23, "23:00".into()), (0, "0:00".into()), (1, "1:00".into())],
                                lc.night_from,
                                |c, v| c.lcd.night_from = v,
                                cx,
                            ))
                            .child(div().text_size(px(11.5)).text_color(t.muted).child(tr("Bật lại lúc")))
                            .child(self.lcd_chips(
                                t,
                                "lnt",
                                &[(5, "5:00".into()), (6, "6:00".into()), (7, "7:00".into()), (8, "8:00".into()), (9, "9:00".into())],
                                lc.night_to,
                                |c, v| c.lcd.night_to = v,
                                cx,
                            ))
                    });
            }
        }

        div()
            .id("lcd-page")
            .track_focus(&self.lcd_focus)
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, _, cx| {
                let m = &e.keystroke.modifiers;
                let key = e.keystroke.key.as_str();
                // dang mo tro giup: de phim cho lop ngoai (F1 / Esc)
                if this.help.is_some() {
                    return;
                }
                if this.lcd_text_key(key, m, cx) {
                    cx.notify();
                    return;
                }
                let step = if m.shift { 10 } else { 1 };
                if m.control {
                    match (key, m.shift) {
                        ("z", false) => this.lcd_step(false),
                        ("y", _) | ("z", true) => this.lcd_step(true),
                        ("d", _) => this.lcd_dup(),
                        ("a", _) => this.lcd_select_all(),
                        ("left", _) => this.lcd_resize(-step, 0),
                        ("right", _) => this.lcd_resize(step, 0),
                        ("up", _) => this.lcd_resize(0, -step),
                        ("down", _) => this.lcd_resize(0, step),
                        ("]", _) => this.lcd_layer(true),
                        ("[", _) => this.lcd_layer(false),
                        _ => return,
                    }
                    cx.notify();
                    return;
                }
                match key {
                    "tab" => this.lcd_cycle(m.shift),
                    "]" => this.lcd_layer(true),
                    "[" => this.lcd_layer(false),
                    "r" => this.lcd_rotate(if m.shift { -15 } else { 15 }),
                    "c" => this.lcd_center(0),
                    "v" => this.lcd_center(1),
                    "delete" | "backspace" => this.lcd_delete_sel(),
                    "escape" => this.lcd_select(None),
                    "left" => this.lcd_nudge(-step, 0),
                    "right" => this.lcd_nudge(step, 0),
                    "up" => this.lcd_nudge(0, -step),
                    "down" => this.lcd_nudge(0, step),
                    _ => return,
                }
                cx.notify();
            }))
            .size_full()
            .flex()
            .gap(px(14.))
            // bam ra ngoai o go chu = luu
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.lcd_text.is_some() {
                        this.lcd_text_commit();
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if let Some(sc) = this.lcd_scrub.as_mut() {
                    if e.pressed_button == Some(MouseButton::Left) {
                        let dv = ((f32::from(e.position.x) - sc.x0) * sc.per_px).round() as i32;
                        sc.cur = (sc.v0 + dv).clamp(sc.lo, sc.hi);
                    } else {
                        this.lcd_scrub_end();
                    }
                    cx.notify();
                    return;
                }
                if this.lcd_drag.is_some() {
                    if e.pressed_button == Some(MouseButton::Left) {
                        this.lcd_drag_to(e.position, e.modifiers.shift);
                    } else {
                        this.lcd_commit_drag();
                    }
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.lcd_commit_drag();
                    this.lcd_scrub_end();
                    cx.notify();
                }),
            )
            // tam nen dung yen, chi khoi ben trong cuon
            .child(panel_hot(t).flex_none().w(px(LW as f32 * SC + 38.)).flex().flex_col().child(left))
            .child(panel(t).flex_1().min_w_0().flex().flex_col().child(tabs.flex_none().mx(px(18.)).mt(px(18.)).mb(px(10.))).child(right))
    }
}

// ------------------------------------------------- bang thuoc tinh --
/// Bang mau cho chu / thanh phan (rong = tu dong)
const LCD_COLORS: [u32; 14] =
    [0xFF7A1A, 0xFFB020, 0xFFE14D, 0x3DDC84, 0x2EE6C9, 0x35C4E6, 0x3D7BFF, 0x9B5CFF, 0xFF2BD6, 0xFF3B30, 0xECEEF2, 0x8A93A6, 0x3A4150, 0x000000];

/// Tieu de nhom: chu nho in hoa + vach ke
fn sec(t: &Theme, s: &str) -> Div {
    div()
        .pt(px(6.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(div().font_family(DISPLAY).text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(t.accent).child(s.to_uppercase()))
        .child(div().flex_1().h(px(1.)).bg(t.line))
}

fn row_name(t: &Theme, s: &str) -> Div {
    div().w(px(86.)).flex_none().text_size(px(12.)).text_color(t.text2).child(s.to_string())
}

impl RgbApp {
    /// O so co nut tang / giam (gia tri doc lai tu cau hinh luc bam)
    #[allow(clippy::too_many_arguments)]
    fn lcd_num(
        &self,
        t: &Theme,
        id: &str,
        name: &str,
        val: i32,
        suffix: &str,
        deltas: &[i32],
        lo: i32,
        hi: i32,
        i: usize,
        get: fn(&Widget) -> i32,
        put: fn(&mut Widget, i32),
        cx: &mut Context<Self>,
    ) -> Div {
        let suffix_pct = suffix == "%";
        let btn = |this: &Self, dl: i32, cx: &mut Context<Self>| {
            let txt = if dl.abs() == 1 {
                if dl < 0 { "‹".to_string() } else { "›".to_string() }
            } else if dl < 0 {
                format!("−{}", -dl)
            } else {
                format!("+{dl}")
            };
            this.small_btn(t, SharedString::from(format!("{id}{dl}")), &txt, false).px(px(7.)).on_click(cx.listener(move |this, _, _, cx| {
                this.lcd_each_merge("num", i, move |w| {
                    let v = (get(w) + dl).clamp(lo, hi);
                    put(w, v);
                });
                cx.notify();
            }))
        };
        let mut r = div().flex().items_center().gap(px(4.)).child(row_name(t, name));
        for &dl in deltas.iter().filter(|d| **d < 0) {
            r = r.child(btn(self, dl, cx));
        }
        let per_px = if suffix == "%" { 1.0 } else { 0.5 };
        r = r.child(
            div()
                .id(SharedString::from(format!("{id}-v")))
                .min_w(px(58.))
                .py(px(4.))
                .rounded(px(2.))
                .flex()
                .justify_center()
                .cursor_ew_resize()
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .border_1()
                .border_color(t.line)
                .hover(|s| s.border_color(t.accent).bg(t.panel2))
                .child(format!("{val}{suffix}"))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        let Some(w) = this.eng.cfg().lcd.widgets.get(i).cloned() else { return };
                        let v0 = get(&w);
                        this.lcd_scrub = Some(LcdScrub { i, x0: f32::from(e.position.x), v0, cur: v0, lo, hi, per_px, get, put });
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .on_scroll(cx.listener(move |this, e: &gpui::ScrollEvent, _, cx| {
                    let dy = f32::from(e.delta.pixel_delta(px(20.)).y);
                    if dy.abs() < 0.5 {
                        return;
                    }
                    // dang cuon bang ma con tro luot qua o so: cuon tiep, khong doi so
                    if this.lcd_scrolled.is_some_and(|at| at.elapsed() < Duration::from_millis(600)) {
                        return;
                    }
                    // lan len = tang; Shift = buoc lon
                    let mag = if e.modifiers.shift {
                        10
                    } else if suffix_pct {
                        5
                    } else {
                        1
                    };
                    let k = if dy > 0.0 { mag } else { -mag };
                    this.lcd_each_merge("num", i, move |w| {
                        let v = (get(w) + k).clamp(lo, hi);
                        put(w, v);
                    });
                    cx.stop_propagation();
                    cx.notify();
                })),
        );
        for &dl in deltas.iter().filter(|d| **d > 0) {
            r = r.child(btn(self, dl, cx));
        }
        r
    }

    /// Cong tac bat / tat cho 1 thuoc tinh cua thanh phan (co ghi lich su)
    #[allow(clippy::too_many_arguments)]
    fn lcd_flag(&self, t: &Theme, id: &'static str, name: &str, on: bool, i: usize, put: fn(&mut Widget, bool), cx: &mut Context<Self>) -> Div {
        div().flex().items_center().gap(px(4.)).child(row_name(t, name)).child(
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
                    this.lcd_each(i, move |w| {
                        put(w, !on);
                    });
                    cx.notify();
                })),
        )
    }

    /// Hang chon mau: "Tu dong" + bang mau
    #[allow(clippy::too_many_arguments)]
    fn lcd_colors(
        &self,
        t: &Theme,
        id: &'static str,
        name: &str,
        auto: &str,
        cur: &str,
        i: usize,
        put: fn(&mut Widget, String),
        cx: &mut Context<Self>,
    ) -> Div {
        let mut row = div().flex().flex_wrap().items_center().gap(px(5.));
        row = row.child(self.lcd_color_cell(t, id, "auto", String::new(), auto, cur, i, put, cx));
        for v in LCD_COLORS {
            let hex = format!("#{v:06X}");
            row = row.child(self.lcd_color_cell(t, id, &hex.clone(), hex, auto, cur, i, put, cx));
        }
        // mau tu chon: mo dai mau; dang dung mau ngoai bang thi hien ngay mau do
        let open = self.picker == Some(id);
        let custom = !cur.is_empty() && !LCD_COLORS.iter().any(|v| cur.eq_ignore_ascii_case(&format!("#{v:06X}")));
        row = row.child(
            self.small_btn(t, (id, 99usize), &if custom { cur.to_uppercase() } else { tr("Khác").to_string() }, false)
                .py(px(3.))
                .flex()
                .items_center()
                .gap(px(5.))
                .border_1()
                .border_color(if open || custom { t.text } else { t.line })
                .when(custom, |d| d.child(div().size(px(12.)).bg(col(hex2rgb(cur)))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.picker = if this.picker == Some(id) { None } else { Some(id) };
                    cx.notify();
                })),
        );
        if open {
            let (h, sat) = if cur.is_empty() { (0.07, 1.0) } else { rgb_hs(hex2rgb(cur)) };
            let cell = |key: usize, rgb: Rgb, cx: &mut Context<Self>| {
                let hex = rgb2hex(rgb);
                div()
                    .id((id, key))
                    .flex_1()
                    .h(px(20.))
                    .cursor_pointer()
                    .bg(col(rgb))
                    .when(hex.eq_ignore_ascii_case(cur), |d| d.border_2().border_color(c(0xFFFFFFFF)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let hex = hex.clone();
                        this.lcd_each(i, move |w| put(w, hex.clone()));
                        cx.notify();
                    }))
            };
            let mut hues = div().w_full().flex();
            for k in 0..36 {
                hues = hues.child(cell(100 + k, hsv(k as f32 / 36.0, 1.0, 1.0), cx));
            }
            // cung sac: nhat dan ve trang, dam dan ve den
            let mut tones = div().w_full().flex().gap(px(2.));
            for k in 0..12 {
                let rgb = if k < 6 {
                    hsv(h, if sat < 0.05 { 0.0 } else { k as f32 / 6.0 }, 1.0)
                } else {
                    hsv(h, if sat < 0.05 { 0.0 } else { 1.0 }, 1.0 - (k - 6) as f32 * 0.16)
                };
                tones = tones.child(cell(200 + k, rgb, cx));
            }
            row = row.child(hues).child(tones);
        }
        div().flex().items_start().gap(px(4.)).child(row_name(t, name).pt(px(3.))).child(row.flex_1())
    }

    #[allow(clippy::too_many_arguments)]
    fn lcd_color_cell(
        &self,
        t: &Theme,
        id: &str,
        key: &str,
        hex: String,
        auto: &str,
        cur: &str,
        i: usize,
        put: fn(&mut Widget, String),
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let on = cur.eq_ignore_ascii_case(&hex);
        div()
            .id(SharedString::from(format!("{id}-{key}")))
            .h(px(22.))
            .min_w(px(22.))
            .rounded(px(2.))
            .cursor_pointer()
            .border_2()
            .border_color(if on { t.text } else { t.line })
            .when(hex.is_empty(), |d| d.px(px(8.)).flex().items_center().text_size(px(11.)).bg(t.seg_bg).text_color(t.text2).child(auto.to_string()))
            .when(!hex.is_empty(), |d| d.bg(col(hex2rgb(&hex))))
            .on_click(cx.listener(move |this, _, _, cx| {
                let h = hex.clone();
                this.lcd_each(i, move |w| {
                    put(w, h.clone());
                });
                cx.notify();
            }))
    }

    /// Toan bo thuoc tinh cua thanh phan dang chon, chia nhom
    pub(super) fn lcd_props(&self, t: &Theme, w: &Widget, i: usize, media: &str, media_err: &str, cx: &mut Context<Self>) -> Div {
        let kind = w.kind.as_str();
        let num_kind = has_src(kind);
        let text_kind = matches!(kind, "clock" | "date" | "info" | "text");
        let mut p = div().flex().flex_col().gap(px(8.)).child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(div().font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(px(15.)).child(kind_name(kind).to_uppercase()))
                .when(num_kind, |d| d.child(div().text_size(px(12.)).text_color(t.muted).child(src_name(&w.src)))),
        );

        let many = self.lcd_sels().len();
        if many > 1 {
            p = p.child(div().text_size(px(12.)).text_color(t.accent).child(tf("Đang chọn {} thành phần: chỉnh ở đây áp dụng cho tất cả", &[&many])));
        }

        // ---- vi tri & kich thuoc
        let pos = [-10, -1, 1, 10];
        p = p
            .child(sec(t, tr("Vị trí & kích thước")))
            .child(self.lcd_num(t, "lnx", "X", w.x, "", &pos, -(LW as i32), LW as i32, i, |w| w.x, |w, v| w.x = v, cx))
            .child(self.lcd_num(t, "lny", "Y", w.y, "", &pos, -(LH as i32), LH as i32, i, |w| w.y, |w, v| w.y = v, cx))
            .child(self.lcd_num(t, "lnw", tr("Rộng"), w.w, "", &pos, MIN_WH, LW as i32 * 2, i, |w| w.w, |w, v| w.w = v, cx))
            .child(self.lcd_num(t, "lnh", tr("Cao"), w.h, "", &pos, MIN_WH, LH as i32 * 2, i, |w| w.h, |w, v| w.h = v, cx))
            .child(self.lcd_num(t, "lnr", tr("Xoay"), w.rot, "°", &[-15, -1, 1, 15], -180, 180, i, |w| w.rot, |w, v| w.rot = v, cx).child(
                self.small_btn(t, "lnr-0", "0°", false).ml(px(6.)).on_click(cx.listener(move |this, _, _, cx| {
                    this.lcd_each(i, move |w| {
                        w.rot = 0;
                    });
                    cx.notify();
                })),
            ))
            .child(div().flex().flex_wrap().gap(px(6.)).pl(px(90.)).children(
                [("l-cx", "Giữa ngang", 0), ("l-cy", "Giữa dọc", 1), ("l-sq", "Vuông", 3), ("l-full", "Toàn màn hình", 2)].into_iter().map(|(id, name, k)| {
                    self.small_btn(t, id, tr(name), false).on_click(cx.listener(move |this, _, _, cx| {
                        if k < 2 {
                            this.lcd_center(k);
                            cx.notify();
                            return;
                        }
                        this.lcd_each(i, move |w| match k {
                            3 => {
                                let s = w.w.min(w.h);
                                [w.w, w.h] = [s, s];
                            }
                            _ => [w.x, w.y, w.w, w.h] = [0, 0, LW as i32, LH as i32],
                        });
                        cx.notify();
                    }))
                }),
            ));

        // ---- noi dung: kieu, nguon so lieu, nhan
        let sts = styles(kind);
        let content = !sts.is_empty() || num_kind || kind == "text" || kind == "media";
        if content {
            p = p.child(sec(t, if crate::i18n::is_en() { "Content" } else { "Nội dung" }));
        }
        if !sts.is_empty() {
            let cur = if w.style.is_empty() { sts[0].0 } else { w.style.as_str() };
            p = p.child(div().flex().items_start().gap(px(4.)).child(row_name(t, tr("Kiểu")).pt(px(5.))).child(
                div().flex_1().flex().flex_wrap().gap(px(6.)).children(sts.iter().map(|(k, name)| {
                    let k = *k;
                    let kd = kind.to_string();
                    self.small_btn(t, SharedString::from(format!("lst-{k}")), tr(name), cur == k).on_click(cx.listener(move |this, _, _, cx| {
                        let kd = kd.clone();
                        this.lcd_each(i, move |w| {
                            if w.kind == kd {
                                w.style = k.into();
                            }
                        });
                        cx.notify();
                    }))
                })),
            ));
        }
        if num_kind {
            let graph = kind == "graph";
            let src_row = |this: &Self, id: &str, name: &str, cur: &str, with_auto: bool, put: fn(&mut Widget, String), cx: &mut Context<Self>| {
                let mut items: Vec<(&'static str, &'static str)> = Vec::new();
                if with_auto {
                    items.push(("", "Tự động"));
                }
                items.extend(SOURCES.iter().filter(|(k, _)| !graph || has_hist(k)).copied());
                div().flex().items_start().gap(px(4.)).child(row_name(t, name).pt(px(5.))).child(div().flex_1().flex().flex_wrap().gap(px(6.)).children(
                    items.into_iter().map(|(k, nm)| {
                        this.small_btn(t, SharedString::from(format!("{id}-{k}")), tr(nm), cur == k).on_click(cx.listener(move |this, _, _, cx| {
                            this.lcd_each(i, move |w| {
                                if has_src(&w.kind) && (w.kind != "graph" || k.is_empty() || has_hist(k)) {
                                    put(w, k.to_string());
                                }
                            });
                            cx.notify();
                        }))
                    }),
                ))
            };
            p = p.child(src_row(self, "ls", tr("Số liệu"), &w.src, false, |w, v| w.src = v, cx));
            if kind == "gauge" && w.style == "dual" {
                p = p.child(src_row(self, "ls2", tr("Vòng trong"), &w.src2, true, |w, v| w.src2 = v, cx));
            }
        }
        if kind == "graph" {
            p = p.child(div().flex().items_center().gap(px(4.)).child(row_name(t, tr("Khoảng thời gian"))).child(div().flex().gap(px(6.)).children(
                [60, 120, 300, 600].into_iter().map(|s| {
                    self.small_btn(t, SharedString::from(format!("lspan-{s}")), &tf("{} phút", &[&(s / 60)]), w.span == s).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.lcd_each(i, move |w| {
                                w.span = s;
                            });
                            cx.notify();
                        },
                    ))
                }),
            )));
        }
        if (num_kind || kind == "text") && many <= 1 {
            let ph = if kind == "text" { "RGBsync".to_string() } else { format!("{} ({})", tr("Mặc định"), crate::lcd_draw::src(&w.src).label) };
            p = p.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(row_name(t, if kind == "text" { tr("Nội dung") } else { tr("Nhãn") }))
                    .child(self.lcd_text_field(t, &format!("ltx-{i}"), lcd_text::TextTarget::Widget(i), &w.text, &ph, cx).flex_1()),
            );
        }
        if kind == "media" {
            p = p.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(self.small_btn(t, "l-media", tr("Chọn ảnh / GIF…"), false).on_click(cx.listener(|this, _, _, cx| this.lcd_pick_media(cx))))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(11.5))
                            .text_color(if media_err.is_empty() { t.muted } else { t.bad })
                            .child(if media_err.is_empty() { media.rsplit(['\\', '/']).next().unwrap_or("").to_string() } else { media_err.to_string() }),
                    ),
            );
        }

        // ---- chu: co, hien / an nhan, don vi
        if num_kind || text_kind {
            let sz = [-10, 10];
            let cur_font = w.font.clone();
            let (cur_weight, cur_italic) = (w.weight.clone(), w.italic);
            p = p
                .child(sec(t, tr("Chữ")))
                .child(div().flex().items_start().gap(px(4.)).child(row_name(t, tr("Phông chữ")).pt(px(5.))).child(
                    div().flex_1().flex().flex_wrap().gap(px(6.)).children(crate::lcd_draw::FONTS.iter().filter(|f| crate::lcd_draw::font_ok(f.0)).map(
                        |(k, name, _, _)| {
                            let k = *k;
                            let label = if k.is_empty() { format!("{name} ({})", tr("mặc định")) } else { name.to_string() };
                            self.small_btn(t, SharedString::from(format!("lfn-{k}")), &label, cur_font == k).on_click(cx.listener(move |this, _, _, cx| {
                                this.lcd_each(i, move |w| {
                                    w.font = k.into();
                                });
                                cx.notify();
                            }))
                        },
                    )),
                ))
                // phong da cai tren may (tru cac phong da co o tren): danh sach dai nen gap lai
                .child(div().flex().items_start().gap(px(4.)).child(row_name(t, tr("Đã cài trên máy")).pt(px(5.))).child({
                    let open = self.lcd_fonts_open;
                    let list: Vec<&str> = crate::lcd_draw::installed_fonts()
                        .iter()
                        .map(|f| f.0.as_str())
                        .filter(|fam| !crate::lcd_draw::FONTS.iter().any(|f| f.1 == *fam))
                        .collect();
                    let using = cur_font.strip_prefix("sys:").map(|f| f.to_string());
                    let head = format!("{} {}", using.clone().unwrap_or_else(|| tf("{} phông khác", &[&list.len()])), if open { "▲" } else { "▼" });
                    div()
                        .flex_1()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .child(self.small_btn(t, "lfn-open", &head, using.is_some()).on_click(cx.listener(|this, _, _, cx| {
                            this.lcd_fonts_open = !this.lcd_fonts_open;
                            cx.notify();
                        })))
                        .when(open, |d| {
                            d.children(list.into_iter().filter(|fam| using.as_deref() != Some(*fam)).map(|fam| {
                                let key = format!("sys:{fam}");
                                self.small_btn(t, SharedString::from(format!("lfn-{key}")), fam, false).on_click(cx.listener(move |this, _, _, cx| {
                                    let key = key.clone();
                                    this.lcd_each(i, move |w| w.font = key.clone());
                                    cx.notify();
                                }))
                            }))
                        })
                }))
                // dam / thuong / nghieng
                .child(
                    div().flex().items_start().gap(px(4.)).child(row_name(t, tr("Kiểu chữ")).pt(px(5.))).child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .children([("", "Mặc định"), ("bold", "Đậm"), ("regular", "Thường"), ("light", "Mảnh")].into_iter().map(|(k, name)| {
                                self.small_btn(t, SharedString::from(format!("lfw-{k}")), tr(name), cur_weight == k).on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.lcd_each(i, move |w| {
                                            w.weight = k.into();
                                        });
                                        cx.notify();
                                    },
                                ))
                            }))
                            .child(self.small_btn(t, "lfw-it", tr("Nghiêng"), cur_italic).ml(px(8.)).on_click(cx.listener(move |this, _, _, cx| {
                                this.lcd_each(i, move |w| {
                                    w.italic = !cur_italic;
                                });
                                cx.notify();
                            }))),
                    ),
                )
                .child(div().flex().pl(px(90.)).child(self.small_btn(t, "lfn-all", tr("Dùng phông và kiểu chữ này cho mọi thành phần"), false).on_click(
                    cx.listener(move |this, _, _, cx| {
                        let (f, wt, it) = (cur_font.clone(), cur_weight.clone(), cur_italic);
                        this.lcd_edit(move |c| {
                            for w in c.lcd.widgets.iter_mut() {
                                w.font = f.clone();
                                w.weight = wt.clone();
                                w.italic = it;
                            }
                        });
                        cx.notify();
                    }),
                )));
            p = p.child(
                self.lcd_num(
                    t,
                    "lns",
                    if num_kind { tr("Cỡ số") } else { tr("Cỡ chữ") },
                    if w.nsz <= 0 { 100 } else { w.nsz },
                    "%",
                    &sz,
                    30,
                    300,
                    i,
                    |w| if w.nsz <= 0 { 100 } else { w.nsz },
                    |w, v| w.nsz = v,
                    cx,
                )
                .child(self.small_btn(t, "lns-r", "100%", false).ml(px(6.)).on_click(cx.listener(move |this, _, _, cx| {
                    this.lcd_each(i, move |w| {
                        w.nsz = 100;
                    });
                    cx.notify();
                }))),
            );
            if num_kind {
                p = p
                    .child(
                        self.lcd_num(
                            t,
                            "lls",
                            tr("Cỡ nhãn"),
                            if w.lsz <= 0 { 100 } else { w.lsz },
                            "%",
                            &sz,
                            30,
                            300,
                            i,
                            |w| if w.lsz <= 0 { 100 } else { w.lsz },
                            |w, v| w.lsz = v,
                            cx,
                        )
                        .child(self.small_btn(t, "lls-r", "100%", false).ml(px(6.)).on_click(cx.listener(move |this, _, _, cx| {
                            this.lcd_each(i, move |w| {
                                w.lsz = 100;
                            });
                            cx.notify();
                        }))),
                    )
                    .child(self.lcd_flag(t, "lfl", tr("Hiện nhãn"), !w.nolabel, i, |w, on| w.nolabel = !on, cx))
                    .child(self.lcd_flag(t, "lfu", tr("Hiện đơn vị"), !w.nounit, i, |w, on| w.nounit = !on, cx));
            }
        }

        // ---- mau
        if kind != "media" {
            p = p.child(sec(t, tr("Màu")));
            let main_name = if num_kind { tr("Màu vòng / thanh") } else { tr("Màu chính") };
            let main_auto = if num_kind { tr("Theo nhiệt") } else { tr("Tự động") };
            if !text_kind {
                p = p.child(self.lcd_colors(t, "lcm", main_name, main_auto, &w.color, i, |w, v| w.color = v, cx));
            }
            if num_kind || text_kind {
                p = p.child(self.lcd_colors(
                    t,
                    "lcn",
                    if num_kind { tr("Màu số") } else { tr("Màu chữ") },
                    tr("Tự động"),
                    &w.ncolor,
                    i,
                    |w, v| w.ncolor = v,
                    cx,
                ));
            }
            if num_kind {
                p = p.child(self.lcd_colors(t, "lcl", tr("Màu nhãn"), tr("Tự động"), &w.lcolor, i, |w, v| w.lcolor = v, cx));
            }
        }
        p
    }
}
