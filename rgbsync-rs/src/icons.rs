//! Bo icon net mau (24x24, net 2) ve tay, phat qua AssetSource cua GPUI.

use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

const HEAD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"##;

fn body(name: &str) -> Option<&'static str> {
    Some(match name {
        "home" => r#"<path d="M3 10.5 12 3l9 7.5"/><path d="M5 9.5V20h5v-6h4v6h5V9.5"/>"#,
        "bulb" => r#"<path d="M9 18h6"/><path d="M10 21h4"/><path d="M12 3a6 6 0 0 0-3.6 10.8c.7.6 1.1 1.3 1.1 2.2h5c0-.9.4-1.6 1.1-2.2A6 6 0 0 0 12 3z"/>"#,
        "thermo" => r#"<path d="M14 14.8V5a2 2 0 0 0-4 0v9.8a4 4 0 1 0 4 0z"/><path d="M12 9v7"/>"#,
        "sliders" => {
            r#"<path d="M4 6h9"/><path d="M17 6h3"/><circle cx="15" cy="6" r="2"/><path d="M4 12h3"/><path d="M11 12h9"/><circle cx="9" cy="12" r="2"/><path d="M4 18h11"/><path d="M19 18h1"/><circle cx="17" cy="18" r="2"/>"#
        }
        "sun" => {
            r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>"#
        }
        "moon" => r#"<path d="M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5z"/>"#,
        "minus" => r#"<path d="M6 12h12"/>"#,
        "x" => r#"<path d="M6 6l12 12M18 6 6 18"/>"#,
        "chev" => r#"<path d="m9 6 6 6-6 6"/>"#,
        "up" => r#"<path d="m6 15 6-6 6 6"/>"#,
        "save" => r#"<path d="M12 4v11"/><path d="m7 10 5 5 5-5"/><path d="M5 20h14"/>"#,
        "cpu" => r#"<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>"#,
        "gpu" => r#"<rect x="2" y="7" width="20" height="10" rx="2"/><circle cx="9" cy="12" r="2.5"/><circle cx="16" cy="12" r="2.5"/><path d="M6 17v3"/>"#,
        "ram" => r#"<rect x="3" y="6" width="18" height="10" rx="1.5"/><path d="M7 16v3M11 16v3M15 16v3M7 10h2M11 10h2M15 10h2"/>"#,
        "zap" => r#"<path d="M13 2 4 14h7l-1 8 9-12h-7z"/>"#,
        "screen" => r#"<rect x="3" y="4" width="18" height="13" rx="1.5"/><path d="M8 21h8M12 17v4"/><path d="M7 13l3-3 2 2 4-4"/>"#,
        _ => return None,
    })
}

pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let name = path.trim_start_matches("icons/").trim_end_matches(".svg");
        Ok(body(name).map(|b| Cow::Owned(format!("{HEAD}{b}</svg>").into_bytes())))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}
