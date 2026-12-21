//! O go chu cho trang Man hinh tan: chu tren thanh phan va ten bo cuc da luu.
//! Noi vao bo go cua Windows (EntityInputHandler) nen go duoc tieng Viet qua Unikey / IME.
//! Con tro luon o cuoi chuoi; Backspace xoa, Enter luu, Esc huy.

use super::*;
use gpui::{Bounds, CursorStyle, ElementInputHandler, EntityInputHandler, Pixels, Point, UTF16Selection};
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
        if let TextTarget::Widget(_) = target {
            // 1 moc hoan tac cho ca lan go
            self.lcd_edit(|_| {});
        }
        self.lcd_text = Some(TextEdit { target, buf: cur.clone(), orig: cur, marked: None });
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
    pub(super) fn lcd_text_key(&mut self, key: &str) -> bool {
        let Some(te) = self.lcd_text.as_mut() else { return false };
        match key {
            "enter" => self.lcd_text_commit(),
            "escape" => self.lcd_text_cancel(),
            "backspace" if te.marked.is_none() => {
                te.buf.pop();
                self.lcd_text_apply(false);
            }
            _ => {}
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
            .child(div().text_color(if empty { t.muted } else { t.text }).child(if empty && editing.is_none() { placeholder.to_string() } else { shown }))
            .when(editing.is_some(), |d| {
                d.child(div().ml(px(1.)).w(px(2.)).h(px(15.)).bg(t.accent)).child(
                    canvas(
                        |_, _, _| {},
                        move |b, _, window, cx| {
                            window.handle_input(&focus, ElementInputHandler::new(b, entity.clone()), cx);
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.lcd_text.as_ref().is_none_or(|te| te.target != target) {
                    this.lcd_text_begin(target);
                }
                window.focus(&this.lcd_focus, cx);
                cx.stop_propagation();
                cx.notify();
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
        let n = to_u16(&te.buf, te.buf.len());
        Some(UTF16Selection { range: n..n, reversed: false })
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
        let r = range.map(|r| range_byte(&te.buf, &r)).or(te.marked.clone()).unwrap_or(te.buf.len()..te.buf.len());
        te.buf.replace_range(r, text);
        te.marked = None;
        if te.buf.chars().count() > MAX_LEN {
            te.buf = te.buf.chars().take(MAX_LEN).collect();
        }
        self.lcd_text_apply(false);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(&mut self, range: Option<Range<usize>>, new_text: &str, _: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        let Some(te) = self.lcd_text.as_mut() else { return };
        let r = range.map(|r| range_byte(&te.buf, &r)).or(te.marked.clone()).unwrap_or(te.buf.len()..te.buf.len());
        let start = r.start;
        te.buf.replace_range(r, new_text);
        te.marked = (!new_text.is_empty()).then(|| start..start + new_text.len());
        cx.notify();
    }

    fn bounds_for_range(&mut self, _: Range<usize>, element_bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        Some(element_bounds)
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}
