//! - Nhung icon app (resource id 1): GPUI dung cho cua so/taskbar, khay cung lay tu day.
//! - Anh san pham (Gigabyte, TechPowerUp) khong nam trong repo vi ban quyen. Co anh trong
//!   assets/ thi dung, khong co thi dung anh trong suot trong assets/placeholder/ de van build duoc.

const PHOTOS: [&str; 4] = ["board_top.png", "ram_d41.png", "card_front.png", "gpu_halo.webp"];

fn main() {
    // theo doi ca thu muc: them/bot anh (ke ca anh chep vao giu ngay cu) cung build lai
    println!("cargo:rerun-if-changed=assets");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    for name in PHOTOS {
        let real = std::path::Path::new("assets").join(name);
        let src = if real.exists() { real } else { std::path::Path::new("assets/placeholder").join(name) };
        if src.to_string_lossy().contains("placeholder") {
            println!("cargo:warning=Thiếu assets/{name}: dùng ảnh trống (xem README, mục Ảnh sản phẩm)");
        }
        std::fs::copy(&src, out.join(name)).expect("copy photo");
    }

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("assets/app.ico", "1");
        res.set("FileDescription", "RGBsync");
        res.set("ProductName", "RGBsync");
        res.compile().expect("embed icon");
    }
}
