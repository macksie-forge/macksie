#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;
use tauri::{
    Manager,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

/// Kept alive for the app's lifetime so the embedded Core can be stopped
/// cleanly on quit — the same `macksie-core` library the desktop binary,
/// Android app (via `core-ffi`), and this app all share.
static CORE_HANDLE: Mutex<Option<macksie_core::CoreHandle>> = Mutex::new(None);

const CORE_URL: &str = "http://127.0.0.1:7331";

#[tokio::main]
async fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let app_handle = app.handle().clone();

            let base_dir = app
                .path()
                .app_data_dir()
                .expect("resolve app data directory");

            tauri::async_runtime::spawn(async move {
                match macksie_core::start(Some(base_dir), "linux-desktop").await {
                    Ok(handle) => {
                        *CORE_HANDLE.lock().expect("Core handle lock poisoned") = Some(handle);

                        if let Some(window) = app_handle.get_webview_window("main") {
                            if let Ok(url) = CORE_URL.parse() {
                                let _ = window.navigate(url);
                            }
                        }
                    }
                    Err(error) => {
                        eprintln!("Failed to start embedded Macksie Core: {error}");
                    }
                }
            });

            let quit_item = MenuItem::with_id(app, "quit", "Quit Macksie", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&quit_item])?;

            TrayIconBuilder::new()
                .icon(app.default_window_icon().cloned().expect("app icon"))
                .menu(&menu)
                .tooltip("Macksie")
                .on_menu_event(|app, event| {
                    if event.id() == "quit" {
                        stop_core_and_exit(app);
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Closing the window hides it to the tray instead of quitting —
                // Core keeps running in the background, matching the
                // "always-on node" model rather than a one-shot desktop app.
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Macksie");
}

fn stop_core_and_exit(app: &tauri::AppHandle) {
    if let Some(handle) = CORE_HANDLE.lock().expect("Core handle lock poisoned").take() {
        tauri::async_runtime::block_on(async move {
            let _ = handle.stop().await;
        });
    }

    app.exit(0);
}
