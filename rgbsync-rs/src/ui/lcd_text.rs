//! O go chu cho trang Man hinh tan: chu tren thanh phan va ten bo cuc da luu.
//! Noi vao bo go cua Windows (EntityInputHandler) nen go duoc tieng Viet qua Unikey / IME.
//! Con tro dat duoc o moi cho, boi den bang chuot / Shift, Ctrl+A/C/X/V; Enter luu, Esc huy.

use super::*;
use gpui::{Bounds, CursorStyle, ElementInputHandler, EntityInputHandler, MouseButton, MouseMoveEvent, Pixels, Point, UTF16Selection};
use std::ops::Range;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum TextTarget {
    /// chu cua thanh phan thu i (nhan / noi dung)
    Widget(usize),
    /// ten bo cuc da luu thu i
    Saved(usize),
}

pub(super) struct TextEdit {
    pub(super) target: TextTarget,
    pub(super) buf: String,
    /// gia tri luc bat dau (Esc tra ve)
    orig: String,
    /// doan dang soan cua IME (byte)
    marked: Option<Range<usize>>,
    /// con tro (byte) va dau kia cua doan boi den; bang nhau = khong boi
    head: usize,
    anchor: usize,
}

impl TextEdit {
    fn sel(&self) -> Range<usize> {
        self.head.min(self.anchor)..self.head.max(self.anchor)
    }

    fn put(&mut self, at: usize, extend: bool) {
        self.head = at;
        if !extend {
            self.anchor = at;
        }
    }

    fn prev(&self) -> usize {
        self.buf[..self.head].char_indices().next_back().map_or(0, |(b, _)| b)
    }

    fn next(&self) -> usize {
        self.buf[self.head..].chars().next().map_or(self.head, |c| self.head + c.len_utf8())
    }

    /// Thay doan `r` bang `text` (cat bot cho vua MAX_LEN), con tro ve sau chu moi
    fn splice(&mut self, r: Range<usize>, text: &str) -> usize {
        let room = MAX_LEN.saturating_sub(self.buf.chars().count() - self.buf[r.clone()].chars().count());
        let text: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(room).collect();
        self.buf.replace_range(r.clone(), &text);
        self.marked = None;
        self.put(r.start + text.len(), false);
        text.len()
    }
}

const MAX_LEN: usize = 40;

fn to_byte(s: &str, u16i: usize) -> usize {
    let mut n = 0;
    for (b, ch) in s.char_indices() {
        if n >= u16i {
            return b;
        }
        n += ch.len_utf16();
    }
    s.len()
}

fn to_u16(s: &str, b: usize) -> usize {
    s[..b.min(s.len())].encode_utf16().count()
}

fn range_byte(s: &str, r: &Range<usize>) -> Range<usize> {
    to_byte(s, r.start)..to_byte(s, r.end)
}

impl RgbApp {
    pub(super) fn lcd_text_begin(&mut self, target: TextTarget) {
        self.lcd_text_commit();
        let cfg = self.eng.cfg();
        let cur = match target {
            TextTarget::Widget(i) => cfg.lcd.widgets.get(i).map(|w| w.text.clone()),
            TextTarget::Saved(i) => cfg.lcd.saved.get(i).map(|s| s.name.clone()),
        };
        let Some(cur) = cur else { return };
        let end = cur.len();
        self.lcd_text = Some(TextEdit { target, buf: cur.clone(), orig: cur, marked: None, head: end, anchor: end });
    }

    /// Ghi chuoi dang go vao cau hinh
    fn lcd_text_apply(&mut self, final_: bool) {
        let Some(te) = &self.lcd_text else { return };
        let (target, s, orig) = (te.target, te.buf.trim().to_string(), te.orig.clone());
        match target {
            TextTarget::Widget(i) => self.set(move |c| {
                if let Some(w) = c.lcd.widgets.get_mut(i) {
                    w.text = s;
                }
            }),
            TextTarget::Saved(i) if final_ => self.set(move |c| {
                if s.is_empty() || s == orig || c.lcd.saved.iter().any(|x| x.name == s) {
                    return;
                }
                if let Some(sv) = c.lcd.saved.get_mut(i) {
                    sv.name = s.clone();
                    for k in c.lcd.rotate.iter_mut() {
                        if *k == format!("s:{orig}") {
                            *k = format!("s:{s}");
                        }
                    }
                }
            }),
            _ => {}
        }
    }

    pub(super) fn lcd_text_commit(&mut self) {
        // ca lan go = 1 buoc hoan tac (chi khi chu co doi)
        if let Some(te) = &self.lcd_text
            && let TextTarget::Widget(i) = te.target
            && te.buf.trim() != te.orig
        {
            let mut cur = self.eng.cfg().lcd;
            if let Some(w) = cur.widgets.get_mut(i) {
                w.text = te.orig.clone();
            }
            self.lcd_push_hist((cur.widgets, cur.media, cur.palette));
        }
        self.lcd_text_apply(true);
        self.lcd_text = None;
    }

    pub(super) fn lcd_text_cancel(&mut self) {
        if let Some(te) = self.lcd_text.as_mut() {
            te.buf = te.orig.clone();
        }
        self.lcd_text_apply(false);
        self.lcd_text = None;
    }

    /// Phim dac biet khi dang go. Tra ve true neu da xu ly (khong cho phim tat khac chay).
    pub(super) fn lcd_text_key(&mut self, key: &str, m: &gpui::Modifiers, cx: &mut Context<Self>) -> bool {
        let Some(te) = self.lcd_text.as_mut() else { return false };
        match key {
            "enter" => {
                self.lcd_text_commit();
                return true;
            }
            "escape" => {
                self.lcd_text_cancel();
                return true;
            }
            _ => {}
        }
        // bo go dang soan do: de no tu xu ly
        if te.marked.is_some() {
            return true;
        }
        let sel = te.sel();
        let mut changed = false;
        // Ctrl+Alt = AltGr tren mot so ban phim: la go chu, khong phai phim tat
        if m.control && !m.alt {
            match key {
                "a" => (te.anchor, te.head) = (0, te.buf.len()),
                "c" | "x" if !sel.is_empty() => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(te.buf[sel.clone()].to_string()));
                    if key == "x" {
                        te.splice(sel, "");
                        changed = true;
                    }
                }
                "v" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                        te.splice(sel, text.trim_end_matches(['\r', '\n']));
                        changed = true;
                    }
                }
                _ => {}
            }
        } else {
            match key {
                "left" => te.put(if sel.is_empty() || m.shift { te.prev() } else { sel.start }, m.shift),
                "right" => te.put(if sel.is_empty() || m.shift { te.next() } else { sel.end }, m.shift),
                "home" | "up" => te.put(0, m.shift),
                "end" | "down" => te.put(te.buf.len(), m.shift),
                "backspace" | "delete" => {
                    let r = if !sel.is_empty() {
                        sel
                    } else if key == "backspace" {
                        te.prev()..te.head
                    } else {
                        te.head..te.next()
                    };
                    changed = !r.is_empty();
                    te.splice(r, "");
                }
                _ => {}
            }
        }
        if changed {
            self.lcd_text_apply(false);
        }
        true
    }

    /// O nhap: hien chu + con tro, va dang ky voi bo go khi dang sua dung muc nay
    pub(super) fn lcd_text_field(&self, t: &Theme, id: &str, target: TextTarget, value: &str, placeholder: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let editing = self.lcd_text.as_ref().filter(|te| te.target == target);
        let shown = editing.map(|te| te.buf.clone()).unwrap_or_else(|| value.to_string());
        let empty = shown.is_empty();
        let focus = self.lcd_focus.clone();
        let entity = cx.entity();
        let caret = editing.map(|te| (te.sel(), te.head));
        let text = gpui::StyledText::new(if empty && editing.is_none() { placeholder.to_string() } else { shown });
        let layout = text.layout().clone();
        // vi tri chu duoi con chuot (keo ra tren / duoi dong van tinh theo chieu ngang)
        let hit = {
            let layout = layout.clone();
            move |p: Point<Pixels>| {
                let b = layout.bounds();
                let (Ok(i) | Err(i)) = layout.index_for_position(gpui::point(p.x.max(b.left()), b.center().y));
                // qua nua chu thi con tro dung sau chu do
                let next = i + layout.text().get(i..).and_then(|r| r.chars().next()).map_or(0, |c| c.len_utf8());
                match (layout.position_for_index(i), layout.position_for_index(next)) {
                    (Some(l), Some(r)) if p.x > l.x + (r.x - l.x) / 2. => next,
                    _ => i,
                }
            }
        };
        let hit_drag = hit.clone();
        let (accent, sel_bg) = (t.accent, t.accent.opacity(0.35));
        div()
            .id(SharedString::from(id.to_string()))
            .relative()
            .flex()
            .items_center()
            .min_w(px(120.))
            .h(px(28.))
            .px(px(8.))
            .rounded(px(2.))
            .bg(t.seg_bg)
            .border_1()
            .border_color(if editing.is_some() { t.accent } else { t.line })
            .cursor(CursorStyle::IBeam)
            .text_size(px(12.5))
            .child(div().whitespace_nowrap().min_h(px(18.)).text_color(if empty { t.muted } else { t.text }).child(text))
            .when_some(caret, |d, (sel, head)| {
                d.child(
                    canvas(
                        |_, _, _| {},
                        move |b, _, window, cx| {
                            let x = |i: usize| layout.position_for_index(i).map_or(b.left() + px(8.), |p| p.x);
                            let quad = |x0: Pixels, w: Pixels| Bounds::new(gpui::point(x0, b.center().y - px(8.)), gpui::size(w, px(16.)));
                            if !sel.is_empty() {
                                window.paint_quad(gpui::fill(quad(x(sel.start), x(sel.end) - x(sel.start)), sel_bg));
                            }
                            window.paint_quad(gpui::fill(quad(x(head), px(1.5)), accent));
                            window.handle_input(&focus, ElementInputHandler::new(b, entity.clone()), cx);
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                    if this.lcd_text.as_ref().is_none_or(|te| te.target != target) {
                        this.lcd_text_begin(target);
                    }
                    if let Some(te) = this.lcd_text.as_mut() {
                        // dang hien chu goi y thi chuoi that rong -> ve 0
                        let at = te.buf.floor_char_boundary(hit(e.position));
                        te.marked = None;
                        te.put(at, e.modifiers.shift);
                        if e.click_count >= 2 {
                            (te.anchor, te.head) = (0, te.buf.len());
                        }
                    }
                    window.focus(&this.lcd_focus, cx);
                    window.prevent_default();
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                // giu chuot keo trong o = boi den
                if e.pressed_button == Some(MouseButton::Left)
                    && this.lcd_drag.is_none()
                    && this.lcd_scrub.is_none()
                    && let Some(te) = this.lcd_text.as_mut()
                    && te.target == target
                {
                    let at = te.buf.floor_char_boundary(hit_drag(e.position));
                    if at != te.head {
                        te.put(at, true);
                        cx.notify();
                    }
                }
            }))
    }
}

impl EntityInputHandler for RgbApp {
    fn text_for_range(&mut self, range: Range<usize>, adjusted: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let te = self.lcd_text.as_ref()?;
        let r = range_byte(&te.buf, &range);
        adjusted.replace(to_u16(&te.buf, r.start)..to_u16(&te.buf, r.end));
        Some(te.buf[r].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let te = self.lcd_text.as_ref()?;
        let r = te.sel();
        Some(UTF16Selection { range: to_u16(&te.buf, r.start)..to_u16(&te.buf, r.end), reversed: te.head < te.anchor })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let te = self.lcd_text.as_ref()?;
        te.marked.as_ref().map(|r| to_u16(&te.buf, r.start)..to_u16(&te.buf, r.end))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        if let Some(te) = self.lcd_text.as_mut() {
            te.marked = None;
        }
    }

    fn replace_text_in_range(&mut self, range: Option<Range<usize>>, text: &str, _: &mut Window, cx: &mut Context<Self>) {
        let Some(te) = self.lcd_text.as_mut() else { return };
        let r = range.map(|r| range_byte(&te.buf, &r)).or(te.marked.clone()).unwrap_or(te.sel());
        te.splice(r, text);
        self.lcd_text_apply(false);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(&mut self, range: Option<Range<usize>>, new_text: &str, _: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        let Some(te) = self.lcd_text.as_mut() else { return };
        let r = range.map(|r| range_byte(&te.buf, &r)).or(te.marked.clone()).unwrap_or(te.sel());
        let start = r.start;
        let n = te.splice(r, new_text);
        te.marked = (n > 0).then(|| start..start + n);
        cx.notify();
    }

    fn bounds_for_range(&mut self, _: Range<usize>, element_bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        Some(element_bounds)
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}
