#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{
    Emitter, Manager, State,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

/// Kept alive for the app's lifetime so the embedded Core can be stopped
/// cleanly on quit — the same `macksie-core` library the desktop binary,
/// Android app (via `core-ffi`), and this app all share.
static CORE_HANDLE: Mutex<Option<macksie_core::CoreHandle>> = Mutex::new(None);

const CORE_URL: &str = "http://127.0.0.1:7331";
const CORE_ADDR: &str = "127.0.0.1:7331";

mod games;
mod transport;

#[derive(Clone)]
struct CoreApi {
    client: reqwest::Client,
    token_paths: Vec<PathBuf>,
    /// Candidate Unix sockets, in the same order as `token_paths`: the
    /// preferred way to reach Core, because an impostor cannot create one.
    socket_paths: Vec<PathBuf>,
}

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

fn validate_api_path(path: &str) -> Result<(), String> {
    if !path.starts_with("/api/v1/")
        || path.contains("..")
        || path.contains(['?', '#'])
        || !path
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/-_.".contains(&byte))
    {
        return Err("Desktop Core requests must use a literal /api/v1/* path".to_string());
    }
    Ok(())
}

async fn core_json_request(
    api: &CoreApi,
    method: &str,
    path: &str,
    body: Option<&serde_json::Value>,
) -> Result<serde_json::Value, String> {
    validate_api_path(path)?;
    if !matches!(method, "GET" | "POST") {
        return Err("Desktop Core requests allow only GET and POST".to_string());
    }

    let mut tokens = Vec::new();
    for path in &api.token_paths {
        if let Ok(token) = std::fs::read_to_string(path) {
            let token = token.trim();
            if !token.is_empty() && !tokens.iter().any(|known| known == token) {
                tokens.push(token.to_string());
            }
        }
    }
    if tokens.is_empty() {
        return Err("Core auth token is not ready; retrying automatically".to_string());
    }

    // Where to send it. The socket is authenticated by construction; TCP is
    // only ever reached by an explicit opt-in, because anything on this host
    // can bind the port and collect the token.
    let forced_tcp = std::env::var(transport::FORCE_TCP_ENV).is_ok_and(|value| value == "1");
    let route = transport::choose(&api.socket_paths, forced_tcp, transport::current_uid()?)?;

    let url = format!("{CORE_URL}{path}");
    let mut unauthorized = false;
    for token in tokens {
        let (status, text) = match &route {
            transport::Transport::Socket(socket) => {
                transport::socket_request(socket, method, path, &token, body).await?
            }
            transport::Transport::Tcp => {
                let mut request = match method {
                    "GET" => api.client.get(&url),
                    "POST" => api.client.post(&url),
                    _ => unreachable!("method checked above"),
                }
                .bearer_auth(&token);
                if let Some(body) = body {
                    request = request.json(body);
                }
                let response = request
                    .send()
                    .await
                    .map_err(|error| format!("Core request failed: {error}"))?;
                let status = response.status().as_u16();
                let text = response
                    .text()
                    .await
                    .map_err(|error| format!("Could not read Core response: {error}"))?;
                (status, text)
            }
        };

        if status == 401 {
            unauthorized = true;
            continue;
        }
        if !(200..300).contains(&status) {
            return Err(format!("Core returned HTTP {status}: {text}"));
        }
        return serde_json::from_str(&text)
            .map_err(|error| format!("Core returned invalid JSON: {error}"));
    }
    if unauthorized {
        Err("Core rejected every local desktop credential".to_string())
    } else {
        Err("Core request could not be authenticated".to_string())
    }
}

#[tauri::command]
async fn core_request(
    method: String,
    path: String,
    body: Option<serde_json::Value>,
    api: State<'_, CoreApi>,
) -> Result<serde_json::Value, String> {
    core_json_request(api.inner(), &method, &path, body.as_ref()).await
}

/// The shell is frameless, so there is no window button to close it — the UI
/// asks for the exit itself (Ctrl+Q or the power glyph in the system bar).
#[tauri::command]
async fn quit_app(app: tauri::AppHandle) {
    let core = {
        CORE_HANDLE
            .lock()
            .expect("Core handle lock poisoned")
            .take()
    };
    if let Some(core) = core {
        let _ = core.stop().await;
    }
    app.exit(0);
}

/// Escape hatch out of fullscreen — Macksie fills the screen, but it is still
/// a desktop app and the window has to be able to give the screen back.
#[tauri::command]
fn toggle_fullscreen(window: tauri::WebviewWindow) -> Result<bool, String> {
    let fullscreen = window.is_fullscreen().map_err(|error| error.to_string())?;
    window
        .set_fullscreen(!fullscreen)
        .map_err(|error| error.to_string())?;
    Ok(!fullscreen)
}

/// Launch Kingdom — spawns mock-bridge-client as a child process with the
/// Keep URL. Returns the child PID immediately without blocking.
#[tauri::command]
async fn launch_kingdom() -> Result<u32, String> {
    use std::process::Command;

    // Look for mock-bridge-client in the same directory as the Tauri binary,
    // then fall back to PATH.
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()));

    let binary_path = exe_dir
        .as_ref()
        .map(|dir| dir.join("mock-bridge-client"))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("mock-bridge-client"));

    let child = Command::new(&binary_path)
        .arg("--keep-url")
        .arg(CORE_URL)
        .spawn()
        .map_err(|error| format!("Failed to launch Kingdom: {error}"))?;

    let pid = child.id();

    // Don't wait on the child — it runs independently and the OS cleans
    // up when the parent exits. The UI tracks the process by PID.
    drop(child);

    Ok(pid)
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
async fn poll_notifications(
    app: tauri::AppHandle,
    seen: Arc<Mutex<HashSet<String>>>,
    api: CoreApi,
) {
    loop {
        tokio::time::sleep(Duration::from_secs(8)).await;

        let notifications =
            match core_json_request(&api, "GET", "/api/v1/notifications", None).await {
                Ok(value) => serde_json::from_value::<Vec<serde_json::Value>>(value),
                Err(_) => continue,
            };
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

            let title = if is_kin {
                "Macksie — Kin alert"
            } else {
                "Macksie"
            };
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
    let builder = tauri::Builder::default().invoke_handler(tauri::generate_handler![
        core_request,
        quit_app,
        toggle_fullscreen,
        launch_kingdom,
        games::list_games,
        games::launch_game
    ]);
    #[cfg(feature = "notifications")]
    let builder = builder.plugin(tauri_plugin_notification::init());

    builder
        .setup(|app| {
            let base_dir = app
                .path()
                .app_data_dir()
                .expect("resolve app data directory");

            let mut token_paths = vec![base_dir.join("auth-token")];
            if let Some(home) = std::env::var_os("HOME") {
                token_paths.insert(
                    0,
                    PathBuf::from(home)
                        .join(".config")
                        .join("macksie")
                        .join("auth-token"),
                );
            }
            let socket_paths = token_paths
                .iter()
                .filter_map(|token_path| token_path.parent())
                .map(|directory| directory.join("macksie-core.sock"))
                .collect();

            let core_api = CoreApi {
                client: reqwest::Client::builder()
                    .timeout(Duration::from_secs(10))
                    .build()
                    .expect("build localhost Core client"),
                token_paths,
                socket_paths,
            };
            app.manage(core_api.clone());

            tauri::async_runtime::spawn(async move {
                // Core may already be running as a standalone background
                // service (e.g. macksie-core.service) — in that case don't
                // start a second instance (it would just fail to bind the
                // port), reuse the one that's already up.
                if core_already_running().await {
                    println!("Reusing already-running Macksie Core at {CORE_URL}");
                } else {
                    // Use ~/.config/macksie/ as the state directory so the
                    // embedded Core shares identity, keys, and auth token
                    // with the profile server and any CLI tools.
                    let state_dir = std::env::var_os("HOME")
                        .map(|home| {
                            PathBuf::from(home)
                                .join(".config")
                                .join("macksie")
                        })
                        .unwrap_or(base_dir.clone());

                    if let Err(error) =
                        macksie_core::crypto::protect_device_keys_with_platform_store(Some(
                            &state_dir,
                        ))
                    {
                        eprintln!(
                            "Refusing to create an unprotected desktop identity key: {error}"
                        );
                        return;
                    }
                    match macksie_core::start(Some(state_dir), "linux-desktop").await {
                        Ok(handle) => {
                            *CORE_HANDLE.lock().expect("Core handle lock poisoned") = Some(handle);
                        }
                        Err(error) => {
                            eprintln!("Failed to start embedded Macksie Core: {error}");
                        }
                    }
                }
            });

            // Background alerts even when the window is hidden to the tray.
            let seen = Arc::new(Mutex::new(HashSet::<String>::new()));
            let handle = app.handle().clone();
            let poll_api = core_api.clone();
            tauri::async_runtime::spawn(async move {
                poll_notifications(handle, seen, poll_api).await;
            });

            let open_item = MenuItem::with_id(app, "open", "Open Macksie", true, None::<&str>)?;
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
    if let Some(handle) = CORE_HANDLE
        .lock()
        .expect("Core handle lock poisoned")
        .take()
    {
        tauri::async_runtime::block_on(async move {
            let _ = handle.stop().await;
        });
    }

    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::validate_api_path;

    #[test]
    fn desktop_bridge_accepts_only_literal_versioned_api_paths() {
        assert!(validate_api_path("/api/v1/identity").is_ok());
        assert!(validate_api_path("/api/v1/pic/albums/test").is_ok());
        assert!(validate_api_path("/").is_err());
        assert!(validate_api_path("/api/v1/../auth-token").is_err());
        assert!(validate_api_path("/api/v1/files?path=/etc/passwd").is_err());
        assert!(validate_api_path("https://example.com/api/v1/identity").is_err());
    }
}
