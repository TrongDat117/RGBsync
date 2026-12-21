#![windows_subsystem = "windows"]
//! RGBsync (Rust + GPUI) - dong bo LED main Gigabyte, RAM ADATA, card AORUS + cam bien.

mod config;
mod disks;
mod ene_ram;
mod engine;
mod fusion2;
mod gpu_led;
mod i18n;
mod icons;
mod lcd;
mod lcd_draw;
mod pawnio;
mod sensors;
mod superio;
mod sys;
mod ui;

use engine::Engine;
use gpui::{App, AppContext, AsyncApp, Bounds, QuitMode, TaskExt, TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;
use std::io::Read;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, TrayIconBuilder, TrayIconEvent};

fn open_main_window(eng: Arc<Engine>, cx: &mut App) {
    if let Some(w) = cx.windows().first().copied() {
        let _ = w.update(cx, |_, window, _| window.activate_window());
        return;
    }
    let bounds = Bounds::centered(None, size(px(1180.), px(780.)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some("RGBsync".into()), appears_transparent: true, ..Default::default() }),
            window_min_size: Some(size(px(1100.), px(720.))),
            window_background: WindowBackgroundAppearance::Opaque,
            app_id: Some("RGBsync".into()),
            ..Default::default()
        },
        move |_, cx| cx.new(|cx| ui::RgbApp::new(eng, cx)),
    )
    .detach_and_log_err(cx);
    cx.activate(true);
}

fn tray_icon_rgba() -> tray_icon::Icon {
    // App icon embedded by build.rs (resource id 1); fall back to a drawn ring.
    if let Ok(i) = tray_icon::Icon::from_resource(1, Some((32, 32))) {
        return i;
    }
    let n = 32u32;
    let mut px_ = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            let r = (dx * dx + dy * dy).sqrt();
            let c = config::hsv((dy.atan2(dx) / std::f32::consts::TAU) + 0.5, 0.85, 1.0);
            let a = if (9.0..15.5).contains(&r) { 255 } else { 0 };
            px_.extend_from_slice(&[c[0], c[1], c[2], a]);
        }
    }
    tray_icon::Icon::from_rgba(px_, n, n).expect("icon")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let tray_only = args.iter().any(|a| a == "--tray");
    if let Some(i) = args.iter().position(|a| a == "--lcd-test") {
        let swap = args.get(i + 1).is_some_and(|a| a == "swap");
        let r = lcd::Lcd::open().and_then(|mut l| {
            l.wh_order = !swap;
            l.send_rgb(&lcd::test_pattern())
        });
        config::log(&format!("lcd-test swap={swap}: {r:?}"));
        return;
    }
    // ve thu man hinh tan ra PNG (soat kieu): --lcd-png <mau|qa:...> <tep.png> [--pal x] [--media f] [--t giay]
    if let Some(i) = args.iter().position(|a| a == "--lcd-png") {
        lcd::dev_png(&args[i + 1..]);
        return;
    }
    if args.iter().any(|a| a == "--quit") {
        let _ = sys::single_instance("quit");
        return;
    }
    // da co ban dang chay (thuong la ban nen o khay): bao no hien cua so, khong hoi UAC
    if !tray_only && sys::signal_existing("show") {
        return;
    }
    // can Admin cho PawnIO (RAM, nhiet CPU)
    if !sys::is_elevated() && !args.iter().any(|a| a == "--no-admin") && sys::relaunch_elevated() {
        return;
    }
    let listener = match sys::single_instance("show") {
        sys::Instance::First(l) => l,
        sys::Instance::Other => return,
    };
    // lenh tu phien khac: show / quit
    let (tx, rx) = channel::<String>();
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let mut s = s;
            let mut buf = String::new();
            let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
            let _ = s.read_to_string(&mut buf);
            if tx.send(buf).is_err() {
                break;
            }
        }
    });

    let eng = Arc::new(Engine::start());
    application().with_assets(icons::Icons).with_quit_mode(QuitMode::Explicit).run(move |cx: &mut App| {
        // chu goc canh (tieu de, so lieu) - Chakra Petch, du dau tieng Viet (OFL)
        let _ = cx.text_system().add_fonts(vec![
            std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/ChakraPetch-Medium.ttf").as_slice()),
            std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/ChakraPetch-SemiBold.ttf").as_slice()),
            std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/ChakraPetch-Bold.ttf").as_slice()),
        ]);
        // khay he thong
        let menu = Menu::new();
        let item_open = MenuItem::new(i18n::tr("Mở RGBsync"), true, None);
        let item_quit = MenuItem::new(i18n::tr("Thoát"), true, None);
        let _ = menu.append_items(&[&item_open, &PredefinedMenuItem::separator(), &item_quit]);
        let tray =
            TrayIconBuilder::new().with_tooltip("RGBsync").with_icon(tray_icon_rgba()).with_menu(Box::new(menu)).with_menu_on_left_click(false).build().ok();
        let (open_id, quit_id) = (item_open.id().clone(), item_quit.id().clone());

        if !tray_only {
            open_main_window(eng.clone(), cx);
        }
        let eng2 = eng.clone();
        cx.spawn(async move |cx: &mut AsyncApp| {
            let _tray = tray;
            let rx: Receiver<String> = rx;
            let mut en = i18n::is_en();
            loop {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                // doi ngon ngu trong Cai dat -> doi chu menu khay
                if i18n::is_en() != en {
                    en = i18n::is_en();
                    item_open.set_text(i18n::tr("Mở RGBsync"));
                    item_quit.set_text(i18n::tr("Thoát"));
                }
                let mut show = false;
                let mut quit = false;
                while let Ok(m) = rx.try_recv() {
                    match m.trim() {
                        "quit" => quit = true,
                        _ => show = true,
                    }
                }
                while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
                    if let TrayIconEvent::Click { button: MouseButton::Left, .. } | TrayIconEvent::DoubleClick { .. } = ev {
                        show = true;
                    }
                }
                while let Ok(ev) = MenuEvent::receiver().try_recv() {
                    if ev.id == open_id {
                        show = true;
                    } else if ev.id == quit_id {
                        quit = true;
                    }
                }
                if quit {
                    eng2.shutdown();
                    cx.update(|cx| cx.quit());
                    break;
                }
                if show {
                    let e = eng2.clone();
                    cx.update(|cx| open_main_window(e, cx));
                }
            }
        })
        .detach();
    });
}
