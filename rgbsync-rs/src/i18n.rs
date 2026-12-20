//! Da ngon ngu: chuoi goc trong code la tieng Viet, bang duoi dich sang tieng Anh.
//! tr("...") tra ve ban dich theo ngon ngu dang chon (khong co trong bang thi giu nguyen).
//! tf("... {} ...", &[&a, &b]) dich mau roi thay lan luot tung "{}".

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

static EN: AtomicBool = AtomicBool::new(false);

pub fn set_lang(lang: &str) {
    EN.store(lang == "en", Ordering::Relaxed);
}

pub fn is_en() -> bool {
    EN.load(Ordering::Relaxed)
}

/// Ngon ngu mac dinh lan dau: tieng Viet neu Windows dang dung tieng Viet, con lai tieng Anh.
pub fn system_lang() -> &'static str {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // LANG_VIETNAMESE = 0x2A (10 bit thap)
    if unsafe { GetUserDefaultUILanguage() } & 0x3FF == 0x2A { "vi" } else { "en" }
}

pub fn tr(vi: &str) -> &str {
    if !is_en() {
        return vi;
    }
    map().get(vi).copied().unwrap_or(vi)
}

pub fn tf(vi: &str, args: &[&dyn Display]) -> String {
    let tpl = tr(vi);
    let mut out = String::with_capacity(tpl.len() + 16);
    let mut it = args.iter();
    let mut rest = tpl;
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        if let Some(a) = it.next() {
            out.push_str(&a.to_string());
        }
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

fn map() -> &'static HashMap<&'static str, &'static str> {
    static M: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    M.get_or_init(|| VI_EN.iter().copied().collect())
}

const VI_EN: &[(&str, &str)] = &[
    // ---- trang thai, loi phan cung
    ("Không thấy RAM ENE trên SMBus", "No ENE RAM found on SMBus"),
    ("Chưa kết nối", "Not connected"),
    ("Đang dò…", "Detecting…"),
    ("Đang tắt", "Off"),
    ("{} thanh", "{} sticks"),
    ("Chỉ lưu được ở chế độ Hiệu ứng (chip tự chạy).", "Can only save in Effect mode (runs on the chip)."),
    (
        "Đang chỉnh riêng từng cổng nên app phải tự vẽ, không lưu vào chip được.",
        "Some headers have custom settings, so the app drives them; this can't be saved to the chip.",
    ),
    ("Đã kết nối", "Connected"),
    ("Lỗi gửi lệnh LED: {}", "LED command failed: {}"),
    ("Lỗi: {}", "Error: {}"),
    ("Lỗi ghi: {}", "Write error: {}"),
    ("Không tìm thấy bộ điều khiển RGB Fusion 2 (ITE 048D:5711).", "RGB Fusion 2 controller not found (ITE 048D:5711)."),
    ("mở HID", "open HID"),
    ("Chưa kết nối bộ điều khiển.", "Controller not connected."),
    ("Gửi lệnh LED lỗi: {}", "Sending LED command failed: {}"),
    ("Đọc chip lỗi: {}", "Reading the chip failed: {}"),
    ("Không load được nvapi64.dll: {}", "Could not load nvapi64.dll: {}"),
    ("NvAPI_Initialize lỗi", "NvAPI_Initialize failed"),
    ("Không thấy GPU NVIDIA", "No NVIDIA GPU found"),
    ("Ghi LED card (0x75) lỗi, status {}", "GPU LED write (0x75) failed, status {}"),
    ("Không thấy PawnIOLib.dll (chưa cài PawnIO?)", "PawnIOLib.dll not found (is PawnIO installed?)"),
    ("pawnio_open lỗi 0x{} (cần quyền Admin)", "pawnio_open failed 0x{} (needs Admin)"),
    ("pawnio_load lỗi 0x{}", "pawnio_load failed 0x{}"),
    ("{} lỗi 0x{}", "{} failed 0x{}"),
    ("MSR trống", "MSR empty"),
    ("Không thấy SMBus i801", "SMBus i801 not found"),
    ("SMBus đang bận (app khác giữ bus)", "SMBus busy (held by another app)"),
    ("schtasks lỗi: {}", "schtasks failed: {}"),
    // ---- khay
    ("Mở RGBsync", "Open RGBsync"),
    ("Thoát", "Quit"),
    // ---- vung LED
    ("LED 12V (4 chân)", "12V LED (4-pin)"),
    ("Quạt trái", "Left fan"),
    ("Quạt giữa", "Middle fan"),
    ("Quạt phải", "Right fan"),
    ("LED cạnh / logo", "Side LED / logo"),
    // ---- hieu ung
    ("Tĩnh", "Static"),
    ("Thở", "Breathing"),
    ("Nhấp nháy", "Flash"),
    ("Đổi màu", "Color cycle"),
    ("Sóng", "Wave"),
    ("Một màu", "Solid"),
    ("Cầu vồng", "Rainbow"),
    ("Phổ màu", "Spectrum"),
    ("Chuyển sắc", "Gradient"),
    ("Hiệu ứng chip · {}", "Chip effect · {}"),
    ("Trực tiếp · {}", "Direct · {}"),
    ("Theo nhiệt độ {}", "Temperature {}"),
    ("Tắt đèn", "Lights off"),
    ("Dải màu", "Hue"),
    ("Độ đậm (trái = trắng)", "Saturation (left = white)"),
    ("Hiệu ứng", "Effect"),
    ("Trực tiếp", "Direct"),
    ("Nhiệt độ", "Temperature"),
    ("Tắt", "Off"),
    ("Điều khiển nhanh", "Quick controls"),
    ("Chi tiết", "Details"),
    ("Hiệu ứng này tự chạy hết dải màu.", "This effect cycles through every color."),
    ("Độ sáng", "Brightness"),
    ("Chế độ chung", "Global"),
    ("Từng vùng", "Per zone"),
    ("Bo mạch chủ", "Motherboard"),
    ("Theo chung", "Synced"),
    ("Riêng", "Custom"),
    ("Cổng ARGB 5V (3 chân) trên main", "5V ARGB header (3-pin) on the motherboard"),
    ("Cổng RGB 12V (4 chân) trên main, cả dải 1 màu", "12V RGB header (4-pin) on the motherboard, one color for the whole strip"),
    ("Vùng LED trên card đồ họa", "LED zone on the graphics card"),
    ("Nháy thử vùng này", "Identify this zone"),
    ("{}: nháy trắng ~3 giây, các vùng khác tắt tạm.", "{}: flashes white for ~3 s, other zones go dark meanwhile."),
    ("Vùng này đang tắt. Bật công tắc bên trái để chỉnh.", "This zone is off. Turn on the switch on the left to edit it."),
    ("Điều khiển", "Control"),
    ("Theo chế độ chung", "Follow global"),
    ("Chỉnh riêng", "Custom"),
    ("Đang chạy theo: {}.", "Following: {}."),
    ("Màu", "Color"),
    ("Tốc độ · {}", "Speed · {}"),
    ("Card tự chạy hiệu ứng; độ sáng lấy theo độ sáng chung.", "The card runs the effect itself; brightness follows the global brightness."),
    // ---- khung app
    ("Trang chủ", "Home"),
    ("Đèn LED", "Lighting"),
    ("Cảm biến", "Sensors"),
    ("Cài đặt", "Settings"),
    ("Bo mạch đã kết nối", "Board connected"),
    ("Ẩn xuống khay", "Hide to tray"),
    // ---- trang chu
    ("Hệ thống của bạn", "Your system"),
    ("Chỉnh đèn main", "Board lighting"),
    ("Chỉnh đèn card", "GPU lighting"),
    ("Chỉnh đèn RAM", "RAM lighting"),
    ("Tải {}", "Load {}"),
    ("Tải {} · {}", "Load {} · {}"),
    ("Bộ nhớ", "Memory"),
    // ---- trang LED
    ("Hiệu ứng chip", "Chip effect"),
    ("Theo nhiệt độ", "Temperature"),
    ("Chế độ", "Mode"),
    ("Hoạt ảnh (app vẽ từng LED)", "Animation (app drives each LED)"),
    ("Màu chính", "Primary color"),
    ("Màu thứ hai", "Secondary color"),
    ("Cao nhất", "Highest"),
    ("Nguồn nhiệt", "Temperature source"),
    ("lạnh ≤ {}°  ·  nóng ≥ {}°", "cold ≤ {}°  ·  hot ≥ {}°"),
    ("Màu lạnh", "Cold color"),
    ("Màu nóng", "Hot color"),
    ("Tất cả đèn đang tắt (main, RAM, card).", "All lights are off (board, RAM, GPU)."),
    ("Độ sáng · {}%", "Brightness · {}%"),
    ("Xem trước", "Preview"),
    ("{} khung/giây · {}", "{} fps · {}"),
    ("Lưu vào chip để giữ đèn khi tắt app / khởi động lại.", "Save to the chip to keep the lighting after closing the app or rebooting."),
    (
        "Chỉ lưu được hiệu ứng chip (trừ Sóng, và khi không chỉnh riêng cổng nào).",
        "Only chip effects can be saved (not Wave, and only when no header is customized).",
    ),
    ("Lưu vào bo mạch", "Save to board"),
    ("Đã lưu hiệu ứng vào bo mạch.", "Effect saved to the board."),
    // ---- cam bien
    ("Tải", "Load"),
    ("Xung cao nhất", "Peak clock"),
    ("Cao nhất 10 phút", "10-min peak"),
    ("Tải · Công suất", "Load · Power"),
    ("Xung · Quạt", "Clock · Fan"),
    ("BỘ NHỚ", "MEMORY"),
    ("Đang dùng", "In use"),
    ("Nhiệt độ từng thanh", "Per-stick temperature"),
    ("— (cần quyền Admin)", "— (needs Admin)"),
    ("Ổ đĩa", "Drives"),
    ("10 phút gần đây", "Last 10 minutes"),
    ("−10 phút", "−10 min"),
    ("−5 phút", "−5 min"),
    ("bây giờ", "now"),
    ("cập nhật 10 giây/lần", "updates every 10 s"),
    ("Đang đọc ổ đĩa…", "Reading drives…"),
    ("Ăn RAM nhiều nhất", "Top memory users"),
    ("Đang đọc…", "Reading…"),
    ("Gộp theo tên chương trình (×n = số tiến trình).", "Grouped by program name (×n = number of processes)."),
    ("Sức khỏe {}%", "Health {}%"),
    ("Đã ghi {} TB", "{} TB written"),
    ("{} giờ chạy", "{} power-on hours"),
    ("Dự phòng {}%", "Spare {}%"),
    ("HDD: chỉ đọc được nhiệt độ", "HDD: temperature only"),
    ("NÓNG", "HOT"),
    ("nhiệt độ", "temperature"),
    ("{} · CÓ CẢNH BÁO TỪ Ổ", "{} · DRIVE WARNING"),
    // ---- cai dat
    ("Ứng dụng", "App"),
    ("Khởi động cùng Windows", "Start with Windows"),
    ("Chạy nền với quyền Admin khi đăng nhập", "Runs in the background as Admin at sign-in"),
    ("Đóng vào khay hệ thống", "Close to tray"),
    ("Nút ĐÓNG chỉ ẩn cửa sổ, đèn vẫn chạy", "CLOSE only hides the window; the lighting keeps running"),
    ("Đèn RAM", "RAM lighting"),
    ("Đèn card đồ họa", "GPU lighting"),
    ("Thiết bị", "Devices"),
    ("Bo mạch: {}", "Board: {}"),
    ("chưa kết nối", "not connected"),
    ("RGBsync (Rust + GPUI) · cấu hình: {}", "RGBsync (Rust + GPUI) · config: {}"),
    ("Màu hiện tại: {}", "Current color: {}"),
    ("Ngôn ngữ", "Language"),
    ("Ngôn ngữ giao diện", "Interface language"),
];
