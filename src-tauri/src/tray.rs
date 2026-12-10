// language: Rust, package: sinfhy — системный трей
use crate::commands;
use crate::store::Inner;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Открыть SINFHY", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Старт / Стоп", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &toggle, &quit])?;

    TrayIconBuilder::with_id("sinfhy-tray")
        .icon(app.default_window_icon().expect("иконка не задана").clone())
        .tooltip("SINFHY")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "toggle" => {
                let running = app.state::<Mutex<Inner>>().lock().unwrap().running;
                let res = if running {
                    commands::do_disconnect(app)
                } else {
                    commands::do_connect(app)
                };
                let _ = res;
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

pub fn set_status(app: &AppHandle, running: bool) {
    if let Some(tray) = app.tray_by_id("sinfhy-tray") {
        let _ = tray.set_tooltip(if running {
            Some("SINFHY — Подключено".to_string())
        } else {
            Some("SINFHY — Отключено".to_string())
        });
    }
}

fn show_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}
