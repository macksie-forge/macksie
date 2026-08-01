#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{
    Emitter, Manager,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

/// Kept alive for the app's lifetime so the embedded Core can be stopped
/// cleanly on quit — the same `macksie-core` library the desktop binary,
/// Android app (via `core-ffi`), and this app all share.
static CORE_HANDLE: Mutex<Option<macksie_core::CoreHandle>> = Mutex::new(None);

const CORE_URL: &str = "http://127.0.0.1:7331";
const CORE_ADDR: &str = "127.0.0.1:7331";

/// True if something is already listening on Core's port — most likely
/// macksie-core.service, the always-on background instance.
async fn core_already_running() -> bool {
    tokio::time::timeout(
        std::time::Duration::from_millis(300),
        tokio::net::TcpStream::connect(CORE_ADDR),
    )
    .await
    .map(|result| result.is_ok())
    .unwrap_or(false)
}

/// Minimal HTTP GET against the local Core, returning the response body.
/// Small enough to live in-process — no HTTP client dependency for one poll.
async fn http_get(path: &str) -> Result<String, String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let mut stream = tokio::net::TcpStream::connect(CORE_ADDR)
        .await
        .map_err(|error| error.to_string())?;
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:7331\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(request.as_bytes())
        .await
        .map_err(|error| error.to_string())?;
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .await
        .map_err(|error| error.to_string())?;
    Ok(response
        .split("\r\n\r\n")
        .nth(1)
        .unwrap_or_default()
        .to_string())
}

/// Shows a desktop notification when the platform supports it. The build
/// without the optional plugin still compiles and the window + tray remain
/// the notification surface (the UI also polls the same endpoint).
fn show_notification(app: &tauri::AppHandle, title: &str, body: &str) {
    #[cfg(feature = "notifications")]
    {
        use tauri_plugin_notification::NotificationExt;
        let _ = app.notification().builder().title(title).body(body).show();
    }
    #[cfg(not(feature = "notifications"))]
    {
        let _ = (title, body);
    }
}

/// Background poller: watches Core's notifications endpoint for unread Kin
/// alerts (incoming relationship requests, revocations) and raises a desktop
/// notification + a webview event so the bundled UI can react even when the
/// window is hidden to the tray.
async fn poll_notifications(app: tauri::AppHandle, seen: Arc<Mutex<HashSet<String>>>) {
    loop {
        tokio::time::sleep(Duration::from_secs(8)).await;

        let body = match http_get("/api/v1/notifications").await {
            Ok(body) => body,
            Err(_) => continue,
        };
        let notifications: Result<Vec<serde_json::Value>, _> = serde_json::from_str(&body);
        let Ok(notifications) = notifications else {
            continue;
        };

        for notification in notifications {
            let id = notification["id"].as_str().unwrap_or("");
            let read = notification["read"].as_bool().unwrap_or(false);
            if read || id.is_empty() {
                continue;
            }
            let mut guard = seen.lock().expect("notification seen-set lock poisoned");
            if guard.contains(id) {
                continue;
            }
            guard.insert(id.to_string());
            if guard.len() > 500 {
                guard.clear();
            }
            drop(guard);

            let kind = notification["kind"].as_str().unwrap_or("notification");
            let summary = notification["summary"]
                .as_str()
                .unwrap_or("New Macksie notification");
            let is_kin = kind.to_ascii_lowercase().contains("kin")
                || kind.to_ascii_lowercase().contains("relationship")
                || kind.to_ascii_lowercase().contains("revocation");

            let title = if is_kin { "Macksie — Kin alert" } else { "Macksie" };
            show_notification(&app, title, summary);
            let _ = app.emit(
                "macksie-alert",
                serde_json::json!({ "id": id, "kind": kind, "summary": summary }),
            );
        }
    }
}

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
                // Core may already be running as a standalone background
                // service (e.g. macksie-core.service) — in that case don't
                // start a second instance (it would just fail to bind the
                // port), reuse the one that's already up.
                if core_already_running().await {
                    println!("Reusing already-running Macksie Core at {CORE_URL}");
                } else {
                    match macksie_core::start(Some(base_dir), "linux-desktop").await {
                        Ok(handle) => {
                            *CORE_HANDLE.lock().expect("Core handle lock poisoned") = Some(handle);
                        }
                        Err(error) => {
                            eprintln!("Failed to start embedded Macksie Core: {error}");
                            return;
                        }
                    }
                }
            });

            // Background alerts even when the window is hidden to the tray.
            let seen = Arc::new(Mutex::new(HashSet::<String>::new()));
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                poll_notifications(handle, seen).await;
            });

            #[cfg(feature = "notifications")]
            app.use_tauri_plugin(tauri_plugin_notification::init());

            let open_item =
                MenuItem::with_id(app, "open", "Open Macksie", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Macksie", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &quit_item])?;

            TrayIconBuilder::new()
                .icon(app.default_window_icon().cloned().expect("app icon"))
                .menu(&menu)
                .tooltip("Macksie")
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => stop_core_and_exit(app),
                    _ => {}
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
