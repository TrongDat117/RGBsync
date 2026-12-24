# RGBsync

[English](README.md) · **Tiếng Việt**

App Windows đồng bộ đèn LED **main + RAM + card đồ hoạ** và theo dõi cảm biến (CPU, GPU, RAM, ổ đĩa) cho một bộ máy cụ thể. Viết bằng **Rust + [GPUI](https://www.gpui.rs/)** (bộ giao diện của Zed), giao diện phong cách "mecha" AORUS: tông đen–cam, khung cắt góc, ảnh sản phẩm thật.

Thay cho phần đèn của GIGABYTE Control Center: nhẹ (~70 MB RAM, gần 0% CPU khi đèn đứng yên), một file exe, chạy ẩn ở khay hệ thống.

> Bản đầu tiên viết bằng Python (pywebview), khung app học theo [GLACIS](https://github.com/hieu101193-eng/GLACIS). Bản Rust trong `rgbsync-rs/` là bản chính; mã Python ở thư mục gốc chỉ để tham khảo.

## Phần cứng hỗ trợ

App được viết và kiểm tra cho đúng bộ máy này:

| Thiết bị | Chip / giao tiếp | Ghi chú |
|---|---|---|
| Main **Gigabyte B760M AORUS ELITE WIFI6E D4 GEN5** | RGB Fusion 2, ITE IT5711, USB HID `048D:5711` | Cổng ARGB D_LED1–4 (tự dò cổng có thật) + cổng 12V RGB |
| RAM **4× ADATA XPG SPECTRIX D41 DDR4** | ENE `AUDA0-E6K5-0101` qua SMBus (Intel i801) | 8 LED/thanh, cần PawnIO + quyền Admin |
| Card **AORUS RTX 5060 ELITE 8G** | I2C nội bộ GPU qua NVAPI, địa chỉ `0x75` | 6 vùng phần cứng (3 quạt, LED cạnh, backplate) |
| CPU **Intel i5-14600K** | MSR qua PawnIO | Nhiệt độ package |
| Cổng quạt trên main | SuperIO ITE IT8689E qua PawnIO LpcIO (chỉ đọc) | Vòng quay từng cổng (máy này CPU_FAN là bơm tản nước) |
| Ổ đĩa NVMe / SATA | `IOCTL_STORAGE_QUERY_PROPERTY` | Nhiệt độ, sức khoẻ NVMe (SMART) |
| Màn hình tản nước **Thermalright Frozen Warframe SE** | USB HID `0416:5302`, 320×240 | Tự thiết kế màn hình, ảnh / GIF |

Main/RAM/card khác có thể chạy nếu dùng cùng chip (IT5711/IT8297, ENE, card Gigabyte RTX 50), nhưng chưa thử.

## Tính năng

### Đèn LED
| Chế độ | Cách chạy |
|---|---|
| **Hiệu ứng chip** | Chip tự chạy (tĩnh, thở, nhấp nháy, đổi màu, sóng). Không tốn CPU. Nút *Lưu vào bo mạch* để giữ hiệu ứng cả khi tắt app |
| **Hiệu ứng động** | App vẽ từng LED trên các dải ARGB: cầu vồng, phổ màu, thở, nhấp nháy, chuyển 2 màu; ~20 khung/giây |
| **Theo nhiệt độ** | Màu chuyển từ lạnh → nóng theo nhiệt GPU, CPU hoặc cái nào cao hơn |
| **Tắt đèn** | Tắt hết (RAM dùng màu đen, không dùng mode OFF của chip) |

- **Chỉnh riêng từng vùng**: mỗi cổng ARGB trên main, cổng 12V, từng quạt / LED cạnh / backplate của card có thể theo chế độ chung hoặc chạy màu, hiệu ứng, tốc độ riêng.
- **Nháy thử**: bấm một vùng để nó nháy trắng ~2,6 giây, biết vùng đó nằm ở đâu trên máy.
- Xem trước trực tiếp trên ảnh main, card và 4 thanh RAM (ảnh thật, phần tản quang đổi màu theo đèn).

### Cảm biến
- CPU: tải, xung, nhiệt package (thanh đo đổi màu xanh / vàng / đỏ theo ngưỡng 70 / 85 °C).
- GPU (NVML): nhiệt, tải, quạt, công suất, xung, VRAM.
- RAM: dung lượng dùng, 5 chương trình ăn RAM nhất, nhiệt từng thanh (nếu thanh có cảm biến TSOD).
- Ổ đĩa: nhiệt, sức khoẻ NVMe (% tuổi thọ, dự phòng, giờ chạy, TB đã ghi, lỗi), dung lượng từng phân vùng.
- Quạt mainboard: vòng quay từng cổng có cắm (chỉ đọc chip IT8689E, không đụng vào điều khiển quạt); mạng tải xuống / lên.
- Biểu đồ nhiệt 10 phút gần nhất.

### Màn hình tản nước (Thermalright Frozen Warframe SE)
- Trình sửa kéo thả, xem trước trực tiếp phóng 1,5×: kéo, đổi cỡ (ô ở góc), đường gióng hút vào mép màn và thành phần khác, hoàn tác / làm lại.
- Bảng bên phải chia 3 tab: **Thành phần** (vị trí, kích thước, góc xoay, kiểu, số liệu, nhãn, chữ, phông), **Mẫu & bố cục**, **Cài đặt màn**.
- Chỉnh chi tiết từng thành phần: ô X / Y / rộng / cao kéo ngang hoặc lăn chuột để đổi, cỡ số và cỡ nhãn (30–300%), màu số / nhãn / vòng (bảng màu hoặc dải màu tự chọn), phông chữ (có sẵn, của Windows hoặc tự cài), đậm / nghiêng, ẩn hiện nhãn và đơn vị, chọn số liệu cho vòng trong của vòng đôi.
- Ctrl + bấm (hoặc Ctrl+A) chọn nhiều thành phần để kéo, đổi cỡ, chỉnh cùng lúc; giữ Shift khi đổi cỡ để giữ tỉ lệ; R / Shift+R xoay.
- Phím tắt: mũi tên dịch (Shift ×10), Ctrl + mũi tên đổi cỡ, C / V căn giữa, `[` `]` đổi lớp, Tab chọn ô kế, Ctrl+D nhân đôi, Delete xoá, Ctrl+Z / Ctrl+Y hoàn tác / làm lại.
- 26 màn dựng sẵn làm cho cỡ màn 3,5" (số to, mỗi màn tối đa ~5 ô), chọn bằng ảnh thu nhỏ: neon đôi, số lớn, lưới 6 ô, nửa vòng lớn, đồng hồ tốc độ, vòng đôi, HUD chiến đấu, cực quang, đồng hồ kim, radar, tàn lửa, ma trận, ảnh / GIF ...; 6 bộ màu.
- 12 loại thành phần, mỗi loại nhiều kiểu: vòng đo (cung, vòng kín, nửa vòng, khối LED, neon, đồng hồ kim, vòng đôi), số liệu (nhãn trên, số lớn, khung HUD, ô màu), thanh, đồ thị (10 phút), đồng hồ, ngày, tên linh kiện, chữ, khung nền, nền chạy (cực quang, dải màu, radar, tàn lửa, ma trận, sao bay, lửa, plasma, tinh vân, thiên hà), trang trí (góc HUD, lưới kỹ thuật, tổ ong, vạch quét, vòng xoay, đường kẻ), ảnh / GIF.
- Số liệu: nhiệt / tải CPU, GPU, RAM, ổ đĩa, xung, công suất / quạt GPU, VRAM, RAM theo GB, mạng tải xuống / lên.
- Ô gõ chữ dùng bộ gõ của Windows (gõ tiếng Việt qua Unikey / IME được).
- Lưu bố cục trong app, xuất / mở file `.json`, tự xoay vòng các màn 10–60 giây.
- Cảnh báo quá nóng: viền đỏ nhấp nháy và dải báo khi CPU / GPU vượt ngưỡng.
- Tự tắt màn khi khoá máy, sau N phút không dùng, hoặc ban đêm.
- Tất cả do app tự vẽ (không dùng tài nguyên của hãng); ~0,05% CPU khi rảnh, nền chạy ~10 khung/giây.

### App
- Khay hệ thống, đóng cửa sổ thì ẩn xuống khay, chỉ chạy một bản.
- Tự nhường Gigabyte Control Center: khi GCC (hoặc RGB Fusion) đang chạy, app ngừng ghi đèn main, RAM, card để hai bên không giành nhau, hiện nhãn vàng "Nhường đèn cho GCC", và tự áp lại đèn vài giây sau khi GCC tắt. Tắt được trong Cài đặt.
- Khởi động cùng Windows qua Task Scheduler (quyền cao nhất, không hỏi UAC lúc bật máy).
- Tiếng Việt / tiếng Anh (đổi trong Cài đặt; lần đầu lấy theo ngôn ngữ Windows).
- Giao diện sáng / tối, chữ Chakra Petch đủ dấu tiếng Việt.
- Trang chủ bấm thẳng vào ảnh main / card / RAM để sang chỉnh đèn, bấm dòng cảm biến để sang trang Cảm biến.
- Trợ giúp có sẵn: bấm **F1** (hoặc nút **?** trên thanh trên) ở bất kỳ trang nào. Trợ giúp mở đúng mục của trang đang xem, có thêm bảng phím tắt và các sự cố thường gặp (chưa kết nối bo mạch, đèn giành nhau với GCC, RAM không đổi màu, màn tản bị sọc ...). Esc để đóng.

## Cài đặt

### Yêu cầu
- Windows 10/11 x64.
- [PawnIO](https://pawnio.eu/) (driver đã ký, dùng cho SMBus và MSR): `winget install namazso.PawnIO`. Không có PawnIO thì vẫn chạy được đèn main và card, nhưng mất đèn RAM, nhiệt CPU và nhiệt RAM.
- Driver NVIDIA (cho đèn card và cảm biến GPU).
- **Tắt phần đèn của GIGABYTE Control Center** (hoặc gỡ hẳn). Hai app cùng ghi một chip sẽ giành nhau.

### Build từ mã nguồn
Cần [Rust](https://rustup.rs/) (bản stable, edition 2024) và MSVC Build Tools.

```powershell
cd rgbsync-rs
cargo build --release
```

File chạy: `rgbsync-rs\target\release\rgbsync.exe` (icon, font, ảnh, module PawnIO đều nhúng sẵn trong exe).

### Ảnh sản phẩm
Repo **không kèm ảnh sản phẩm** (ảnh thuộc Gigabyte và TechPowerUp). Thiếu ảnh thì app vẫn build và chạy bình thường, chỉ là ô ảnh để trống (lúc build có cảnh báo `Thiếu assets/...`). Muốn có ảnh, đặt các file sau vào `rgbsync-rs/assets/` rồi build lại:

| File | Nội dung | Kích thước gợi ý |
|---|---|---|
| `board_top.png` | Ảnh main nhìn từ trên xuống, nền trong suốt | ngang ~1000 px |
| `card_front.png` | Ảnh card mặt trước (3 quạt), nền trong suốt | ngang ~900 px |
| `gpu_halo.webp` | Ảnh động card + vòng sáng quạt (WebP động) | 480×200 |
| `ram_d41.png` | Một thanh RAM chính diện 440×148, nền trong suốt; dải tản quang phía trên và 2 tam giác góc để bán trong suốt (~22%) để màu LED lộ ra | 440×148 |

`tools/ram_photo.py` nắn phẳng một ảnh RAM chụp nghiêng thành `ram_d41.png` đúng định dạng trên (chỉnh toạ độ 4 góc trong script cho ảnh của mình).

### Chạy
App tự xin quyền Admin khi mở (cần cho PawnIO). Bật *Khởi động cùng Windows* trong trang Cài đặt để tạo task `RGBsync-rs` chạy ẩn khi đăng nhập.

| Tham số | Tác dụng |
|---|---|
| `--tray` | Mở ẩn dưới khay |
| `--quit` | Tắt bản đang chạy |
| `--no-admin` | Chạy không Admin (mất đèn RAM, nhiệt CPU / RAM) |
| `--page home\|led\|sensors\|settings` | Mở thẳng một trang (dùng khi chụp ảnh / thử giao diện) |

Cấu hình và log ở `%APPDATA%\RGBsync\` (`config.json`, `rgbsync-rs.log`; log tự xoay vòng khi quá 1 MB).

## Lưu ý phần cứng (đã thử và rút ra)

- **Main (IT5711)**: chip không chạy hiệu ứng Sóng (đèn tắt) → chọn Sóng thì app tự vẽ cầu vồng ở chế độ direct. Đang chỉnh riêng từng cổng thì cũng phải để app vẽ, nên không lưu vào chip được.
- **RAM (ENE qua SMBus)**:
  - Lúc bật máy cả 4 thanh cùng nằm ở địa chỉ `0x77`; app chuyển từng thanh sang `0x70–0x73` (giống OpenRGB, mất khi tắt nguồn).
  - Bus i801 qua PawnIO từ chối ghi khối → ghi từng byte. SMBus chậm nên RAM dùng hiệu ứng có sẵn của chip.
  - **Không bao giờ dùng mode 0 (OFF)**: nó ghi `FF` vào `0x8023–0x8027` và khoá đèn tối tới khi rút điện. "Tắt" = màu đen; nếu gặp vùng đó bị `FF`, app ghi lại `00 00 05 00 00`.
  - Mọi truy cập bus đi qua mutex `Global\Access_SMBUS.HTP.Method` dùng chung với HWiNFO, LibreHardwareMonitor…; bus đang bị app khác giữ thì app bỏ qua lượt đó chứ không chen vào.
- **Card (NVAPI I2C `0x75`)**: gói 64 byte `12 01 mode speed bright R G B 0 zone`, chỉ ghi, không đọc `0x75`, không lưu vào card. Thứ tự vùng giao diện → phần cứng: quạt trái 1, quạt giữa 2, quạt phải 0, LED cạnh 3, backplate 5.
- **Nhiệt RAM**: đọc cảm biến TSOD (JEDEC TSE2004, `0x18–0x1F`, thanh ghi `0x05`), chỉ đọc. Thanh không có TSOD thì hiện "—".

## Cấu trúc mã nguồn

```
rgbsync-rs/
  build.rs            nhúng icon (resource id 1) cho cửa sổ, taskbar, khay
  src/main.rs         điểm vào: quyền Admin, 1 instance (TCP 127.0.0.1:47418), khay, cửa sổ GPUI
  src/engine.rs       3 luồng LED (main / RAM / card), chế độ, nhiệt độ, nháy thử
  src/config.rs       cấu hình JSON, log, hàm màu
  src/fusion2.rs      driver RGB Fusion 2 (HID feature report 0xCC)
  src/ene_ram.rs      driver LED RAM ENE qua SMBus
  src/gpu_led.rs      LED card Gigabyte RTX 50 qua NVAPI I2C
  src/pawnio.rs       PawnIOLib: module IntelMSR + SmbusI801, LpcIO
  src/superio.rs      vòng quay quạt trên main từ chip ITE IT8689E (chỉ đọc)
  src/sensors.rs      CPU/RAM (sysinfo), GPU (NVML), nhiệt CPU (MSR), nhiệt RAM (TSOD)
  src/disks.rs        ổ đĩa: nhiệt, SMART NVMe, phân vùng
  src/lcd.rs          màn hình tản: giao thức USB, giải mã ảnh / GIF, luồng gửi, xoay vòng, lịch tắt
  src/lcd_draw.rs     vẽ khung 320×240: thành phần, kiểu, bộ màu, màn dựng sẵn
  src/ui.rs           khung GPUI: theme, tấm giáp mecha, trạng thái app, thanh trên, render
  src/ui/widgets.rs   khối dùng chung: tấm, dòng cảm biến, biểu đồ, ảnh RAM, bộ chọn
  src/ui/home.rs      trang chủ: điều khiển nhanh, ảnh main / card / RAM theo màu thật
  src/ui/led.rs       trang Đèn LED: hiệu ứng chip, hoạt ảnh, theo nhiệt, từng vùng
  src/ui/sensors_page.rs  trang Cảm biến: CPU, GPU, RAM, ổ đĩa, quạt, mạng
  src/ui/settings.rs  trang Cài đặt
  src/ui/lcd_page.rs  trình sửa màn hình tản
  src/ui/lcd_text.rs  ô gõ chữ (bộ gõ Windows)
  src/ui/help.rs      trợ giúp F1 (mục theo từng trang, phím tắt, sự cố thường gặp)
  src/icons.rs        icon SVG
  src/i18n.rs         bảng dịch Việt → Anh
  assets/             font Chakra Petch (OFL), icon app, ảnh trống thay ảnh sản phẩm (placeholder/)
  pawnio/             module PawnIO đã ký (IntelMSR, SmbusI801, LpcIO), LGPL-2.1
tools/
  make_icon.py        vẽ icon app (assets/app.ico)
  ram_photo.py        nắn phẳng ảnh RAM thành ảnh chính diện, khoét phần tản quang
  ram_dump.py         đọc thanh ghi RAM để chẩn đoán (chỉ đọc, cần Admin)
  compose.py, fit*.py dựng ảnh card và căn vòng sáng quạt
*.py, web/            bản Python cũ (pywebview) — chỉ để tham khảo
PRODUCT.md            định hướng thiết kế giao diện
```

## Ghi công

- Giao thức LED tham khảo từ [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB) (RGB Fusion 2, ENE SMBus, Gigabyte RTX 50) và [GLACIS](https://github.com/hieu101193-eng/GLACIS).
- [PawnIO](https://github.com/namazso/PawnIO) và [các module](https://github.com/namazso/PawnIO.Modules) của namazso (module: LGPL-2.1). Cách đọc thanh ghi quạt theo [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor).
- Giao thức màn hình tản lấy từ [linux-thermalright-lcd-control](https://github.com/rejeb/linux-thermalright-lcd-control) (Apache-2.0).
- Font [Chakra Petch](https://fonts.google.com/specimen/Chakra+Petch) — SIL Open Font License (`assets/fonts/OFL.txt`).
- Tên và hình ảnh sản phẩm thuộc Gigabyte / AORUS và ADATA / XPG. Dự án cá nhân, không liên quan tới các hãng.

## Giấy phép

[MIT](LICENSE). App ghi trực tiếp vào chip điều khiển đèn. Dùng trên phần cứng khác có thể gây lỗi đèn; tự chịu rủi ro.
