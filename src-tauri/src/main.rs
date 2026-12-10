#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// language: Rust, package: sinfhy — точка входа Tauri

mod commands;
mod coreman;
mod dpapi;
mod links;
mod proxy;
mod store;
mod tray;

use std::sync::Mutex;
use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .manage(Mutex::new(store::load_inner()))
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::add_subscription,
            commands::add_link,
            commands::add_free_server,
            commands::free_search,
            commands::toggle_pin,
            commands::accept_tos,
            commands::check_updates,
            commands::window_ctrl,
            commands::fetch_ads,
            commands::delete_server,
            commands::set_active,
            commands::ping_server,
            commands::ping_all,
            commands::connect,
            commands::disconnect,
            commands::get_traffic,
            commands::save_settings,
        ])
        .setup(|app| {
            tray::create(app.handle())?;
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(6600));
                if let Some(s) = handle.get_webview_window("splash") {
                    let _ = s.close();
                }
                if let Some(m) = handle.get_webview_window("main") {
                    let _ = m.show();
                    let _ = m.set_focus();
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                }
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("не удалось инициализировать приложение")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { .. } = event {
                let _ = commands::do_disconnect(app);
            }
        });
}
