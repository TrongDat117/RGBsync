//! Tro giup (F1): lop phu co danh muc ben trai, noi dung ben phai.
//! Noi dung viet san 2 ngon ngu; dong co dau "|" la hang phim tat: "phim|tac dung".

use super::*;
use gpui::{MouseButton, relative};

type Lines = &'static [(&'static str, &'static str)];

/// (tieu de VI, tieu de EN, cac dong (VI, EN))
const TOPICS: [(&str, &str, Lines); 8] = [
    (
        "Bắt đầu",
        "Getting started",
        &[
            (
                "RGBsync điều khiển đèn mainboard, RAM, card đồ hoạ, đọc cảm biến và vẽ màn hình của tản nước — trong một app nhẹ.",
                "RGBsync drives the motherboard, RAM and graphics card lighting, reads sensors and draws the AIO cooler screen — in one light app.",
            ),
            (
                "App cần quyền Admin để nói chuyện với chip đèn và cảm biến. Bản cài sẵn tự chạy nền với quyền Admin khi đăng nhập.",
                "The app needs Admin rights to talk to the lighting and sensor chips. The installed copy starts in the background with Admin rights at sign-in.",
            ),
            (
                "Chấm xanh ở thanh trên = đã kết nối bo mạch. Chấm đỏ = chưa kết nối (xem mục Sự cố thường gặp).",
                "Green dot in the top bar = board connected. Red = not connected (see Troubleshooting).",
            ),
            ("Mọi thay đổi được lưu ngay, không cần bấm Lưu.", "Every change is saved immediately; there is no Save button."),
            ("Bấm F1 ở bất kỳ trang nào để mở trợ giúp của trang đó.", "Press F1 on any page to open its help."),
        ],
    ),
    (
        "Trang chủ",
        "Home",
        &[
            (
                "Điều khiển nhanh: đổi chế độ (Hiệu ứng, Trực tiếp, Nhiệt độ, Tắt), màu và độ sáng cho cả máy.",
                "Quick controls: switch mode (Effect, Direct, Temperature, Off), colour and brightness for the whole PC.",
            ),
            (
                "Hình main, RAM, card hiện màu đèn đang chạy. Bấm \"Chỉnh đèn …\" để sang trang Đèn LED đúng vùng đó.",
                "The board, RAM and card pictures show the live colours. Click \"Edit … lighting\" to jump to that zone on the LED page.",
            ),
            ("Khung Hệ thống của bạn: nhiệt độ, tải và bộ nhớ tóm tắt.", "Your system panel: temperatures, load and memory at a glance."),
        ],
    ),
    (
        "Đèn LED",
        "LED",
        &[
            (
                "Hiệu ứng chip: chip trên main tự chạy (Tĩnh, Thở, Nhấp nháy, Đổi màu, Cầu vồng…) — nhẹ nhất, chạy cả khi tắt app.",
                "Chip effects: the board chip runs them itself (Static, Breathe, Flash, Colour cycle, Rainbow…) — lightest, keeps running with the app closed.",
            ),
            (
                "Hoạt ảnh: app vẽ từng LED (Sóng, Chuyển sắc, Phổ màu…). Đẹp hơn nhưng cần app chạy nền.",
                "Animations: the app draws every LED (Wave, Gradient, Spectrum…). Richer, but the app must keep running.",
            ),
            (
                "Theo nhiệt độ: màu đi từ Màu lạnh sang Màu nóng theo nhiệt CPU / GPU (chọn ở Nguồn nhiệt).",
                "Temperature: colour moves from Cool to Hot colour with CPU / GPU temperature (pick the Heat source).",
            ),
            (
                "Từng vùng: chỉnh riêng từng cổng trên main, RAM và quạt card. Bấm vào vùng trên hình để chọn.",
                "Per zone: set each board header, the RAM and the card fans separately. Click a zone on the picture to pick it.",
            ),
            (
                "Lưu vào bo mạch: ghi hiệu ứng chip vào main để giữ đèn khi tắt app / khởi động lại (không áp dụng cho Sóng và khi đang chỉnh riêng cổng).",
                "Save to board: writes the chip effect into the board so lighting survives closing the app / reboot (not for Wave, nor while a header has its own setting).",
            ),
        ],
    ),
    (
        "Cảm biến",
        "Sensors",
        &[
            (
                "Nhiệt độ, tải, xung và công suất của CPU, GPU; nhiệt từng thanh RAM; nhiệt và dung lượng ổ đĩa.",
                "Temperature, load, clocks and power for CPU and GPU; per-stick RAM temperature; drive temperature and space.",
            ),
            ("Đồ thị 10 phút gần đây và giá trị cao nhất trong 10 phút.", "Graphs of the last 10 minutes and the 10-minute peak."),
            (
                "Quạt · Bơm: vòng quay đọc thẳng từ chip trên main. CPU_FAN thường là bơm của tản nước. \"Đứng / không cắm\" = 0 vòng/phút.",
                "Fans · Pump: speeds read straight from the board chip. CPU_FAN is usually the AIO pump. \"Stopped / not connected\" = 0 RPM.",
            ),
            ("Ăn RAM nhiều nhất: các chương trình dùng nhiều bộ nhớ, gộp theo tên.", "Top RAM users: programs using the most memory, grouped by name."),
            (
                "App chỉ đọc quạt, không bao giờ đổi tốc độ quạt — chỉnh đường quạt trong BIOS (Smart Fan).",
                "The app only reads fans and never changes fan speed — set fan curves in the BIOS (Smart Fan).",
            ),
        ],
    ),
    (
        "Màn hình tản",
        "Cooler screen",
        &[
            (
                "Bên trái là màn xem trước 320×240: bấm để chọn, kéo để di chuyển, kéo ô cam ở góc để đổi cỡ, thả ảnh / GIF vào để làm nền.",
                "The left side is the 320×240 preview: click to select, drag to move, drag the orange corner to resize, drop an image / GIF to set the background.",
            ),
            (
                "Tab Thành phần: vị trí, kích thước, kiểu, số liệu, nhãn, phông chữ (kể cả phông cài thêm), đậm / nghiêng, cỡ số, cỡ nhãn, màu, ẩn nhãn / đơn vị. Chữ to quá thì tự nằm gọn trong khung: muốn to nữa thì kéo khung rộng ra.",
                "Widget tab: position, size, style, data source, label, font (including fonts you install), weight / italic, number size, label size, colours, hide label / unit. Oversized text stays inside its box: enlarge the box to go bigger.",
            ),
            (
                "Ô số (X, Y, Rộng, Cao, Cỡ…): bấm giữ rồi kéo ngang, hoặc lăn chuột lên ô, để đổi nhanh. Shift = bước lớn.",
                "Number fields (X, Y, Width, Height, Size…): press and drag sideways, or scroll over the field. Shift = bigger steps.",
            ),
            (
                "Ô gõ chữ: bấm để đặt con trỏ, kéo hoặc Shift + mũi tên để bôi đen, bấm đúp chọn hết, Ctrl+C / X / V sao chép / cắt / dán. Enter lưu, Esc huỷ.",
                "Text fields: click to place the caret, drag or Shift + arrows to select, double-click to select all, Ctrl+C / X / V to copy / cut / paste. Enter saves, Esc cancels.",
            ),
            (
                "Tab Mẫu & bố cục: 26 mẫu có sẵn, lưu bố cục riêng, xuất / mở file .json.",
                "Presets & layouts tab: 26 ready-made screens, save your own layouts, export / open .json files.",
            ),
            (
                "Tab Cài đặt màn: bộ màu, độ sáng, xoay 180°, xoay vòng các màn, cảnh báo quá nóng, tự tắt khi khoá máy / không dùng / ban đêm.",
                "Screen settings tab: palette, brightness, rotate 180°, cycle screens, overheat alert, auto-off when locked / idle / at night.",
            ),
            ("Mũi tên|Dịch 1 điểm (Shift: 10)", "Arrows|Nudge 1 px (Shift: 10)"),
            ("Ctrl + mũi tên|Đổi cỡ (Shift: 10)", "Ctrl + arrows|Resize (Shift: 10)"),
            ("Shift + kéo góc|Đổi cỡ giữ tỉ lệ", "Shift + drag corner|Resize keeping the ratio"),
            ("R / Shift+R|Xoay 15°", "R / Shift+R|Rotate 15°"),
            ("C / V|Căn giữa ngang / dọc", "C / V|Centre horizontally / vertically"),
            ("[  ]|Xuống lớp / lên lớp", "[  ]|Layer down / up"),
            ("Ctrl + bấm|Chọn thêm / bỏ bớt thành phần, rồi kéo hoặc chỉnh cùng lúc", "Ctrl + click|Add or remove a widget, then move or edit them together"),
            ("Ctrl+A|Chọn hết", "Ctrl+A|Select all"),
            ("Tab / Shift+Tab|Chọn thành phần kế / trước", "Tab / Shift+Tab|Select next / previous widget"),
            ("Ctrl+D|Nhân đôi", "Ctrl+D|Duplicate"),
            ("Delete|Xoá thành phần", "Delete|Remove widget"),
            ("Ctrl+Z / Ctrl+Y|Hoàn tác / làm lại", "Ctrl+Z / Ctrl+Y|Undo / redo"),
            ("Esc|Bỏ chọn", "Esc|Deselect"),
        ],
    ),
    (
        "Cài đặt",
        "Settings",
        &[
            (
                "Khởi động cùng Windows: chạy nền với quyền Admin khi đăng nhập để đèn và màn tản lên ngay.",
                "Start with Windows: runs in the background with Admin rights at sign-in so lighting and the cooler screen come up right away.",
            ),
            (
                "Đóng vào khay hệ thống: nút Đóng chỉ ẩn cửa sổ, đèn vẫn chạy. Mở lại bằng biểu tượng ở khay.",
                "Close to tray: the Close button only hides the window; lighting keeps running. Reopen from the tray icon.",
            ),
            (
                "Tự nhường đèn cho GCC: khi Gigabyte Control Center mở, app ngừng ghi đèn (thanh trên hiện chấm vàng); GCC tắt thì app tự áp lại.",
                "Yield lighting to GCC: while Gigabyte Control Center is open the app stops writing the lights (amber dot in the top bar); when GCC quits the app re-applies them.",
            ),
            (
                "Ngôn ngữ giao diện: Tiếng Việt / English. Nút mặt trời / mặt trăng ở thanh trên đổi giao diện sáng / tối.",
                "Interface language: Tiếng Việt / English. The sun / moon button in the top bar switches light / dark.",
            ),
            ("Thiết bị: bật / tắt điều khiển đèn RAM và đèn card đồ hoạ.", "Devices: turn RAM and graphics-card lighting control on or off."),
        ],
    ),
    (
        "Phím tắt",
        "Shortcuts",
        &[
            ("F1|Mở / đóng trợ giúp", "F1|Open / close help"),
            ("Esc|Đóng trợ giúp", "Esc|Close help"),
            ("Ctrl+Z / Ctrl+Y|Hoàn tác / làm lại (trang Màn hình tản)", "Ctrl+Z / Ctrl+Y|Undo / redo (Cooler screen page)"),
            ("Mũi tên, Ctrl + mũi tên|Dịch / đổi cỡ thành phần màn tản", "Arrows, Ctrl + arrows|Move / resize a cooler-screen widget"),
            (
                "C / V, [ ], Tab, Ctrl+D, Delete|Căn giữa, đổi lớp, chọn kế, nhân đôi, xoá",
                "C / V, [ ], Tab, Ctrl+D, Delete|Centre, layer, next, duplicate, remove",
            ),
        ],
    ),
    (
        "Sự cố thường gặp",
        "Troubleshooting",
        &[
            (
                "\"Chưa kết nối\": app không chạy quyền Admin, hoặc driver PawnIO chưa cài. Mở lại app bằng quyền Admin.",
                "\"Not connected\": the app isn't running as Admin, or the PawnIO driver isn't installed. Reopen the app as Admin.",
            ),
            (
                "\"Nhường đèn cho GCC\": Gigabyte Control Center đang mở nên app tạm ngừng ghi đèn để hai bên không giành nhau. Thoát hẳn GCC (cả biểu tượng ở khay) là app tự áp lại đèn sau vài giây. Tắt tính năng này ở Cài đặt nếu muốn.",
                "\"Yielding lighting to GCC\": Gigabyte Control Center is open, so the app stops writing the lights so the two don't fight. Quit GCC completely (tray icon too) and the app re-applies its lighting within a few seconds. You can turn this off in Settings.",
            ),
            (
                "Mẹo: chỉnh quạt trong BIOS (Smart Fan 6) không đụng tới đèn. Nếu dùng GCC chỉ để chỉnh quạt, gỡ module RGB Fusion trong GCC.",
                "Tip: setting fans in the BIOS (Smart Fan 6) never touches the lights. If you only use GCC for fans, uninstall its RGB Fusion module.",
            ),
            (
                "Đèn nhấp nháy loạn / không theo app: tắt app RGB khác — hai app cùng ghi vào chip sẽ giành nhau.",
                "Lights flicker / ignore the app: close other RGB apps — two apps writing the same chip fight each other.",
            ),
            (
                "RAM không đổi màu: như trên, tắt app RGB khác rồi đổi chế độ một lần để app gửi lại màu.",
                "RAM doesn't change colour: as above, close other RGB apps, then switch mode once so the app resends the colours.",
            ),
            (
                "Đèn tắt khi đóng app: dùng Hiệu ứng chip rồi bấm Lưu vào bo mạch.",
                "Lights go off when the app closes: use a chip effect and press Save to board.",
            ),
            (
                "Màn tản bị sọc / lệch: bật Chế độ tương thích ở tab Cài đặt màn. Tắt app màn LCD khác (Thermalright, AORUS LCD) nếu đang chạy.",
                "Cooler screen shows stripes / skew: turn on Compatibility mode in the Screen settings tab. Close other LCD apps (Thermalright, AORUS LCD) if running.",
            ),
            (
                "Cảm biến hiện \"—\": cần quyền Admin, hoặc linh kiện không báo số đó.",
                "Sensor shows \"—\": needs Admin rights, or the part doesn't report that value.",
            ),
        ],
    ),
];

/// Muc "Su co thuong gap"
pub(super) const TOPIC_TROUBLE: u8 = 7;

/// Muc tro giup mac dinh cho trang dang mo
pub(super) fn topic_for(p: Page) -> u8 {
    match p {
        Page::Home => 1,
        Page::Led => 2,
        Page::Sensors => 3,
        Page::Lcd => 4,
        Page::Settings => 5,
    }
}

impl RgbApp {
    pub(super) fn help_overlay(&self, t: &Theme, topic: u8, cx: &mut Context<Self>) -> impl IntoElement {
        let en = crate::i18n::is_en();
        let pick = |v: &'static str, e: &'static str| if en { e } else { v };
        let (tv, te, lines) = TOPICS[(topic as usize).min(TOPICS.len() - 1)];

        let nav = div().w(px(190.)).flex_none().flex().flex_col().gap(px(2.)).children(TOPICS.iter().enumerate().map(|(i, (v, e, _))| {
            let on = i == topic as usize;
            div()
                .id(("hlp-t", i))
                .px(px(12.))
                .py(px(7.))
                .rounded(px(2.))
                .cursor_pointer()
                .text_size(px(13.))
                .when(on, |d| d.bg(t.panel2).border_l_2().border_color(t.accent).text_color(t.text).font_weight(FontWeight::SEMIBOLD))
                .when(!on, |d| d.text_color(t.text2).hover(|s| s.bg(t.panel2)))
                .child(pick(v, e))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.help = Some(i as u8);
                    cx.notify();
                }))
        }));

        let body = div().flex_1().min_w_0().flex().flex_col().gap(px(10.)).children(lines.iter().map(|(v, e)| {
            let s = pick(v, e);
            match s.split_once('|') {
                // hang phim tat
                Some((k, d)) => div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div().w(px(170.)).flex_none().flex().child(
                            div()
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(2.))
                                .bg(t.seg_bg)
                                .border_1()
                                .border_color(t.line)
                                .font_family(DISPLAY)
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(k.to_string()),
                        ),
                    )
                    .child(div().flex_1().min_w_0().text_size(px(13.)).text_color(t.text2).child(d.to_string())),
                None => div()
                    .flex()
                    .gap(px(10.))
                    .child(div().mt(px(7.)).size(px(5.)).flex_none().bg(t.accent))
                    .child(div().flex_1().min_w_0().text_size(px(13.5)).line_height(px(20.)).child(s.to_string())),
            }
        }));

        // lop phu toi; bam ra ngoai bang de dong
        div()
            .id("help-scrim")
            .absolute()
            .inset_0()
            .bg(rgba(0x000000B0))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.help = None;
                cx.notify();
            }))
            .child(
                panel_hot(t)
                    .id("help-panel")
                    .w(px(860.))
                    .max_w(relative(0.94))
                    .h(px(560.))
                    .max_h(relative(0.9))
                    .p(px(22.))
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    // khong dong khi bam ben trong bang
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(div().font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(px(17.)).child(if en { "HELP" } else { "TRỢ GIÚP" }))
                            .child(div().text_size(px(12.)).text_color(t.muted).child(if en {
                                "F1 to open · Esc to close"
                            } else {
                                "F1 để mở · Esc để đóng"
                            }))
                            .child(div().flex_1())
                            .child(icon_btn(t, "help-x", "x").on_click(cx.listener(|this, _, _, cx| {
                                this.help = None;
                                cx.notify();
                            }))),
                    )
                    .child(
                        div().flex_1().min_h_0().flex().gap(px(20.)).child(nav).child(div().w(px(1.)).bg(t.line)).child(
                            div()
                                .id("help-body")
                                .flex_1()
                                .min_w_0()
                                .overflow_y_scroll()
                                .flex()
                                .flex_col()
                                .gap(px(14.))
                                .child(
                                    div()
                                        .font_family(DISPLAY)
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(px(15.))
                                        .text_color(t.accent)
                                        .child(pick(tv, te).to_uppercase()),
                                )
                                .child(body),
                        ),
                    ),
            )
    }
}
