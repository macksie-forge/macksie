#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{
    Emitter, Manager, State,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
};

/// Kept alive for the app's lifetime so the embedded Core can be stopped
/// cleanly on quit — the same `macksie-core` library the desktop binary,
/// Android app (via `core-ffi`), and this app all share.
static CORE_HANDLE: Mutex<Option<macksie_core::CoreHandle>> = Mutex::new(None);

const CORE_URL: &str = "http://127.0.0.1:7331";
const CORE_ADDR: &str = "127.0.0.1:7331";

mod arena;
mod device_key;
mod kart;
mod launcher;
mod opened_pass;
mod syncthing;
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
    let (route, query) = path.split_once('?').unwrap_or((path, ""));
    if !route.starts_with("/api/v1/")
        || route.contains("..")
        || !route
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/-_.%".contains(&b))
        || !query
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"%-_.~=&+".contains(&b))
    {
        return Err("Desktop Core requests must use a versioned API path".to_string());
    }
    Ok(())
}

#[derive(serde::Serialize)]
struct CoreResponse {
    content_type: String,
    bytes: Vec<u8>,
}

async fn core_json_request(
    api: &CoreApi,
    method: &str,
    path: &str,
    body: Option<&serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let response = core_bytes_request(api, method, path, body).await?;
    serde_json::from_slice(&response.bytes)
        .map_err(|error| format!("Core returned invalid JSON: {error}"))
}

async fn core_bytes_request(
    api: &CoreApi,
    method: &str,
    path: &str,
    body: Option<&serde_json::Value>,
) -> Result<CoreResponse, String> {
    validate_api_path(path)?;
    if !matches!(method, "GET" | "POST" | "PUT" | "DELETE") {
        return Err("Desktop Core requests allow only GET, POST, PUT and DELETE".to_string());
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
        let (status, content_type, bytes) = match &route {
            transport::Transport::Socket(socket) => {
                transport::socket_request(socket, method, path, &token, body).await?
            }
            transport::Transport::Tcp => {
                let mut request = match method {
                    "GET" => api.client.get(&url),
                    "POST" => api.client.post(&url),
                    "PUT" => api.client.put(&url),
                    "DELETE" => api.client.delete(&url),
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
                let content_type = response
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("application/octet-stream")
                    .to_string();
                let bytes = response
                    .bytes()
                    .await
                    .map_err(|error| format!("Could not read Core response: {error}"))?;
                (status, content_type, bytes.to_vec())
            }
        };

        if status == 401 {
            unauthorized = true;
            continue;
        }
        if !(200..300).contains(&status) {
            return Err(format!(
                "Core returned HTTP {status}: {}",
                String::from_utf8_lossy(&bytes)
            ));
        }
        return Ok(CoreResponse {
            content_type,
            bytes,
        });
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

/// One request to the Core carrying a MEMBER session token instead of
/// the node's dashboard token — or no token at all, for the login door
/// itself. The two credentials are never mixed: the dashboard token
/// proves this machine to its own Core; a session token proves the
/// member. Member routes (the accounts door and everything behind it)
/// resolve the member from the session token and nothing else.
async fn session_bytes_request(
    api: &CoreApi,
    method: &str,
    path: &str,
    body: Option<&serde_json::Value>,
    token: Option<&str>,
) -> Result<CoreResponse, String> {
    validate_api_path(path)?;
    if !matches!(method, "GET" | "POST" | "PUT" | "DELETE") {
        return Err("Desktop Core requests allow only GET, POST, PUT and DELETE".to_string());
    }
    let forced_tcp = std::env::var(transport::FORCE_TCP_ENV).is_ok_and(|value| value == "1");
    let route = transport::choose(&api.socket_paths, forced_tcp, transport::current_uid()?)?;
    let (status, content_type, bytes) = match &route {
        transport::Transport::Socket(socket) => {
            transport::socket_request_opt(socket, method, path, token, body).await?
        }
        transport::Transport::Tcp => {
            let url = format!("{CORE_URL}{path}");
            let mut request = match method {
                "GET" => api.client.get(&url),
                "POST" => api.client.post(&url),
                "PUT" => api.client.put(&url),
                "DELETE" => api.client.delete(&url),
                _ => unreachable!("method checked above"),
            };
            if let Some(token) = token {
                request = request.bearer_auth(token);
            }
            if let Some(body) = body {
                request = request.json(body);
            }
            let response = request
                .send()
                .await
                .map_err(|error| format!("Core request failed: {error}"))?;
            let status = response.status().as_u16();
            let content_type = response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("application/octet-stream")
                .to_string();
            let bytes = response
                .bytes()
                .await
                .map_err(|error| format!("Could not read Core response: {error}"))?;
            (status, content_type, bytes.to_vec())
        }
    };
    if !(200..300).contains(&status) {
        return Err(format!(
            "Core returned HTTP {status}: {}",
            String::from_utf8_lossy(&bytes)
        ));
    }
    Ok(CoreResponse {
        content_type,
        bytes,
    })
}

#[tauri::command]
async fn session_request(
    method: String,
    path: String,
    body: Option<serde_json::Value>,
    token: Option<String>,
    api: State<'_, CoreApi>,
) -> Result<serde_json::Value, String> {
    let response =
        session_bytes_request(api.inner(), &method, &path, body.as_ref(), token.as_deref()).await?;
    serde_json::from_slice(&response.bytes)
        .map_err(|error| format!("Core returned invalid JSON: {error}"))
}

/// The session request's raw twin (Stage 2): the Library upload
/// road's body IS the file being uploaded, and the Play upload
/// road names its chunks in `x-upload-*` headers — neither can
/// ride the JSON bridge. The body crosses as base64 (Tauri's own
/// argument encoding for binary), is decoded here, and goes to
/// the Core as the file's real bytes under the member's token,
/// over the same verified socket. Header names are restricted to
/// the `x-upload-*` family the Play road speaks, so this bridge
/// cannot be pointed at arbitrary headers.
fn validate_upload_headers(
    headers: &serde_json::Map<String, serde_json::Value>,
) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for (name, value) in headers {
        let lower = name.to_ascii_lowercase();
        // A voice note (Talk, space 1) must name its shape: the
        // Core's media road reads Content-Type and accepts only
        // m4a (audio/mp4) or ogg (audio/ogg). That one header,
        // with one of those two values, is allowed through —
        // nothing else but the x-upload-* family is.
        if lower == "content-type" {
            let value = value
                .as_str()
                .unwrap_or("")
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            if value != "audio/mp4" && value != "audio/ogg" {
                return Err(format!(
                    "Desktop upload requests may set Content-Type only to audio/mp4 or audio/ogg, not {value}"
                ));
            }
            out.push((lower, value));
            continue;
        }
        if !lower.starts_with("x-upload-")
            || !lower
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(format!(
                "Desktop upload requests may only set x-upload-* headers, not {name}"
            ));
        }
        let value = value
            .as_str()
            .ok_or_else(|| format!("Upload header {name} must be a string"))?;
        if value.bytes().any(|b| b == b'\r' || b == b'\n') {
            return Err(format!("Upload header {name} carries a line break"));
        }
        out.push((lower, value.to_string()));
    }
    Ok(out)
}

async fn session_raw_bytes_request(
    api: &CoreApi,
    method: &str,
    path: &str,
    token: Option<&str>,
    bytes: Vec<u8>,
    headers: &[(String, String)],
) -> Result<CoreResponse, String> {
    validate_api_path(path)?;
    if !matches!(method, "POST") {
        return Err("Desktop raw session requests allow only POST".to_string());
    }
    let forced_tcp = std::env::var(transport::FORCE_TCP_ENV).is_ok_and(|value| value == "1");
    let route = transport::choose(&api.socket_paths, forced_tcp, transport::current_uid()?)?;
    let (status, content_type, response_bytes) = match &route {
        transport::Transport::Socket(socket) => {
            transport::socket_request_raw(
                socket,
                method,
                path,
                token,
                bytes::Bytes::from(bytes),
                headers,
                Some("application/octet-stream"),
            )
            .await?
        }
        transport::Transport::Tcp => {
            let url = format!("{CORE_URL}{path}");
            let mut request = api
                .client
                .post(&url)
                .header(reqwest::header::CONTENT_TYPE, "application/octet-stream");
            if let Some(token) = token {
                request = request.bearer_auth(token);
            }
            for (name, value) in headers {
                request = request.header(name.as_str(), value.as_str());
            }
            let response = request
                .body(bytes)
                .send()
                .await
                .map_err(|error| format!("Core request failed: {error}"))?;
            let status = response.status().as_u16();
            let content_type = response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("application/octet-stream")
                .to_string();
            let bytes = response
                .bytes()
                .await
                .map_err(|error| format!("Could not read Core response: {error}"))?;
            (status, content_type, bytes.to_vec())
        }
    };
    if !(200..300).contains(&status) {
        return Err(format!(
            "Core returned HTTP {status}: {}",
            String::from_utf8_lossy(&response_bytes)
        ));
    }
    Ok(CoreResponse {
        content_type,
        bytes: response_bytes,
    })
}

#[tauri::command]
async fn session_raw_request(
    method: String,
    path: String,
    body_base64: String,
    token: Option<String>,
    upload_headers: Option<serde_json::Value>,
    api: State<'_, CoreApi>,
) -> Result<serde_json::Value, String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(body_base64.as_bytes())
        .map_err(|error| format!("Upload body is not base64: {error}"))?;
    let headers = match upload_headers.as_ref().and_then(|value| value.as_object()) {
        Some(map) => validate_upload_headers(map)?,
        None => Vec::new(),
    };
    let response = session_raw_bytes_request(
        api.inner(),
        &method,
        &path,
        token.as_deref(),
        bytes,
        &headers,
    )
    .await?;
    serde_json::from_slice(&response.bytes)
        .map_err(|error| format!("Core returned invalid JSON: {error}"))
}

/// Secret Service storage for the member session's refresh token, via
/// the platform's own `secret-tool` (libsecret). The token never lands
/// in a file this app writes, in localStorage, or in a log.
fn validate_secret_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("Secret names use letters, digits, '-' and '_' only".to_string());
    }
    Ok(())
}

/// The session request's binary twin (DP1): Play's media road answers
/// art bytes, not JSON, so the shell needs the raw response — still
/// member-token only, still over the verified socket, never the
/// dashboard token.
#[tauri::command]
async fn session_binary_request(
    method: String,
    path: String,
    body: Option<serde_json::Value>,
    token: Option<String>,
    api: State<'_, CoreApi>,
) -> Result<CoreResponse, String> {
    session_bytes_request(api.inner(), &method, &path, body.as_ref(), token.as_deref()).await
}

/// The synchronous heart of the secret_store command, shared
/// with the device-key commands, which keep their own secret
/// the same way.
fn secret_store_sync(name: &str, value: &str) -> Result<(), String> {
    validate_secret_name(name)?;
    use std::io::Write;
    let mut child = std::process::Command::new("secret-tool")
        .args([
            "store",
            "--label",
            "Macksie member session",
            "service",
            "macksie-desktop",
            "account",
            name,
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|error| format!("Secret Service is not available: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(value.as_bytes())
            .map_err(|error| format!("Could not hand the secret to the Secret Service: {error}"))?;
    }
    let status = child
        .wait()
        .map_err(|error| format!("Secret Service call failed: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("The Secret Service refused to store the session token".to_string())
    }
}

/// The synchronous heart of the secret_lookup command,
/// shared with the device-key commands.
fn secret_lookup_sync(name: &str) -> Result<Option<String>, String> {
    validate_secret_name(name)?;
    let output = std::process::Command::new("secret-tool")
        .args(["lookup", "service", "macksie-desktop", "account", name])
        .output()
        .map_err(|error| format!("Secret Service is not available: {error}"))?;
    if !output.status.success() {
        return Ok(None);
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(if value.is_empty() { None } else { Some(value) })
}

#[tauri::command]
async fn secret_store(name: String, value: String) -> Result<(), String> {
    secret_store_sync(&name, &value)
}

#[tauri::command]
async fn secret_lookup(name: String) -> Result<Option<String>, String> {
    secret_lookup_sync(&name)
}

#[tauri::command]
async fn secret_clear(name: String) -> Result<(), String> {
    validate_secret_name(&name)?;
    let _ = std::process::Command::new("secret-tool")
        .args(["clear", "service", "macksie-desktop", "account", &name])
        .output()
        .map_err(|error| format!("Secret Service is not available: {error}"))?;
    Ok(())
}

#[tauri::command]
async fn core_binary_request(
    path: String,
    api: State<'_, CoreApi>,
) -> Result<CoreResponse, String> {
    core_bytes_request(api.inner(), "GET", &path, None).await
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
///
/// UI v2 (founder 2026-12-16: out of fullscreen "it doesn't move around and is
/// klunky"): fullscreen is frameless, a window is an ordinary window with the
/// desktop's own title bar, so it can be dragged, snapped and resized like
/// every other app. Leaving fullscreen also gives it a sensible size, centred.
fn set_window_mode(window: &tauri::WebviewWindow, fullscreen: bool) -> Result<(), String> {
    if fullscreen {
        window.set_decorations(false).map_err(|e| e.to_string())?;
        window.set_fullscreen(true).map_err(|e| e.to_string())?;
    } else {
        window.set_fullscreen(false).map_err(|e| e.to_string())?;
        window.set_decorations(true).map_err(|e| e.to_string())?;
        if let Ok(Some(monitor)) = window.current_monitor() {
            let scale = monitor.scale_factor();
            let size = monitor.size().to_logical::<f64>(scale);
            let w = (size.width * 0.78).clamp(900.0, 1600.0);
            let h = (size.height * 0.82).clamp(680.0, 1000.0);
            let _ = window.set_size(tauri::LogicalSize::new(w, h));
        }
        let _ = window.center();
    }
    Ok(())
}

#[tauri::command]
fn toggle_fullscreen(window: tauri::WebviewWindow) -> Result<bool, String> {
    let fullscreen = window.is_fullscreen().map_err(|error| error.to_string())?;
    set_window_mode(&window, !fullscreen)?;
    Ok(!fullscreen)
}

/// The Crown's MINIMIZE word. The window starts as an ordinary windowed
/// window now (tauri.conf.json), so getting out of the way is a plain
/// minimize — the frameless shell asks for it itself, in words.
#[tauri::command]
fn minimize_window(window: tauri::WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|error| error.to_string())
}

/// The Crown's CLOSE word. Closing the window hides it to the tray —
/// exactly what the CloseRequested handler below already does — so Core
/// keeps running and the tray's Open brings the window back. EXIT
/// (quit_app) remains the full stop, Core and all.
#[tauri::command]
fn close_window(window: tauri::WebviewWindow) -> Result<(), String> {
    window.hide().map_err(|error| error.to_string())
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

/// The desktop is a family of apps too (docs/APPS-PLAN.md): the hub is
/// the butterfly, and `macksie --app ivy` opens one space as its own
/// app, with its own window, taskbar entry and launcher icon. Same
/// program, same sign-in, same Core. (name, title, route, width, height)
const DESKTOP_APPS: &[(&str, &str, &str, f64, f64)] = &[
    ("ivy", "Ivy", "#/ward/ivy", 480.0, 860.0),
    ("talk", "Talk", "#/talk", 1100.0, 780.0),
    ("plaza", "Plaza", "#/ward/plaza", 900.0, 900.0),
    ("harp", "Harp", "#/ward/harp", 1100.0, 820.0),
    ("herald", "Herald", "#/ward/herald", 1240.0, 880.0),
    ("library", "Library", "#/library", 1100.0, 880.0),
    ("vault", "Vault", "#/photos", 1240.0, 840.0),
    ("melee", "Melee", "#/games", 1280.0, 820.0),
    ("mail", "Mail", "#/mail", 1160.0, 820.0),
];

/// `--app <name>` (or `--app=<name>`) from the command line, if it names one of ours.
fn desktop_app_from_args() -> Option<&'static (&'static str, &'static str, &'static str, f64, f64)>
{
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut wanted = None;
    for (i, arg) in args.iter().enumerate() {
        if let Some(name) = arg.strip_prefix("--app=") {
            wanted = Some(name.to_string());
        } else if arg == "--app" {
            wanted = args.get(i + 1).cloned();
        }
    }
    let wanted = wanted?.to_ascii_lowercase();
    DESKTOP_APPS.iter().find(|(name, ..)| *name == wanted)
}

/// The sandboxed arcade frame gets runtime-only CDN/WASM permissions;
/// the desktop shell keeps its stricter policy.
/// Lives on Ivy and Harp need the camera and microphone. WebKitGTK keeps
/// both off and refuses every request unless the app answers. Only media
/// requests (camera, microphone, screen) are granted, and only to Macksie's
/// own pages; every other permission keeps WebKit's default refusal.
fn allow_media(window: &tauri::WebviewWindow) {
    #[cfg(target_os = "linux")]
    {
        let _ = window.with_webview(|webview| {
            use webkit2gtk::glib::object::ObjectExt;
            use webkit2gtk::{PermissionRequestExt, SettingsExt, WebViewExt};
            let view = webview.inner();
            if let Some(settings) = WebViewExt::settings(&view) {
                settings.set_enable_media_stream(true);
                settings.set_enable_webrtc(true);
                settings.set_enable_mediasource(true);
            }
            view.connect_permission_request(|view, request| {
                let ours = view
                    .uri()
                    .map(|uri| {
                        uri.starts_with("tauri://localhost")
                            || uri.starts_with("http://tauri.localhost")
                    })
                    .unwrap_or(false);
                let media = request.is::<webkit2gtk::UserMediaPermissionRequest>()
                    || request.is::<webkit2gtk::DeviceInfoPermissionRequest>();
                if ours && media {
                    request.allow();
                    true
                } else {
                    false
                }
            });
        });
    }
    #[cfg(not(target_os = "linux"))]
    let _ = window;
}

fn arcade_csp(
    request: tauri::http::Request<Vec<u8>>,
    response: &mut tauri::http::Response<std::borrow::Cow<'static, [u8]>>,
) {
    if request.uri().path() == "/ui/melee-runtime.html" {
        response.headers_mut().insert("Content-Security-Policy", "default-src 'self' blob: data: https://cdn.emulatorjs.org; script-src 'self' 'unsafe-inline' 'unsafe-eval' https://cdn.emulatorjs.org; style-src 'self' 'unsafe-inline' https://cdn.emulatorjs.org; connect-src 'self' blob: https://cdn.emulatorjs.org; worker-src blob:; media-src blob: data:; frame-src 'none'; object-src 'none'; base-uri 'none'".parse().expect("static arcade CSP"));
    }
}

#[tokio::main]
async fn main() {
    let desktop_app = desktop_app_from_args();
    // Each app is its own program to the desktop (its own Wayland app_id
    // / X11 class), so the taskbar shows Ivy as Ivy, not as Macksie.
    #[cfg(target_os = "linux")]
    if let Some((name, ..)) = desktop_app {
        glib::set_prgname(Some(format!("macksie-{name}").as_str()));
    }
    // UI v2 (2026-12-16): WebKitGTK's DMA-BUF renderer flickers on KDE
    // Wayland with AMD (megadesk's RX 580). Turn it off unless the person
    // set it themselves.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: set once at startup, before any thread is spawned.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }
    let builder = tauri::Builder::default().invoke_handler(tauri::generate_handler![
        core_request,
        core_binary_request,
        session_request,
        session_binary_request,
        session_raw_request,
        syncthing::syncthing_status,
        launcher::launcher_apps,
        launcher::launcher_launch,
        secret_store,
        secret_lookup,
        secret_clear,
        device_key::device_key_public,
        device_key::device_sign_nonce,
        device_key::device_sign_join,
        device_key::device_name,
        quit_app,
        opened_pass::opened_pass,
        toggle_fullscreen,
        minimize_window,
        close_window,
        launch_kingdom,
        kart::kart_session,
        kart::kart_host,
        kart::kart_join,
        kart::kart_close,
        arena::arena_session,
        arena::arena_act
    ]);
    #[cfg(feature = "notifications")]
    let builder = builder.plugin(tauri_plugin_notification::init());

    builder
        .setup(move |app| {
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

            if let Some((name, title, route, width, height)) = desktop_app {
                // One space as its own app: an ordinary window, no tray and no
                // second alert poller (the hub does those).
                let mut config = app.config().app.windows[0].clone();
                config.title = (*title).to_string();
                config.fullscreen = false;
                config.decorations = true;
                config.width = *width;
                config.height = *height;
                tauri::WebviewWindowBuilder::from_config(app, &config)?
                    .initialization_script(format!(
                        "window.MACKSIE_APP = {{ name: {name:?}, title: {title:?}, route: {route:?} }};"
                    ))
                    .on_web_resource_request(arcade_csp)
                    .build()?;
                if let Some(window) = app.get_webview_window("main") {
                    allow_media(&window);
                }
                return Ok(());
            }

            // Background alerts even when the window is hidden to the tray.
            let seen = Arc::new(Mutex::new(HashSet::<String>::new()));
            let handle = app.handle().clone();
            let poll_api = core_api.clone();
            tauri::async_runtime::spawn(async move {
                poll_notifications(handle, seen, poll_api).await;
            });

            let main_window =
                tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?
                    .on_web_resource_request(arcade_csp)
                    .build()?;
            allow_media(&main_window);

            // UI v2 tray (founder 2026-12-16: "give it more options").
            let open_item = MenuItem::with_id(app, "open", "Open Macksie", true, None::<&str>)?;
            let home_item = MenuItem::with_id(app, "go:#/", "Home", true, None::<&str>)?;
            let talk_item = MenuItem::with_id(app, "go:#/talk", "Talk", true, None::<&str>)?;
            let tidings_item = MenuItem::with_id(app, "go:#/inbox", "Tidings", true, None::<&str>)?;
            let files_item = MenuItem::with_id(app, "go:#/files", "Files", true, None::<&str>)?;
            let fullscreen_item = MenuItem::with_id(app, "fullscreen", "Fullscreen or window", true, None::<&str>)?;
            let computer_item = MenuItem::with_id(app, "go:#/house", "This computer", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Macksie", true, None::<&str>)?;
            let sep_a = PredefinedMenuItem::separator(app)?;
            let sep_b = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[
                &open_item, &sep_a,
                &home_item, &talk_item, &tidings_item, &files_item,
                &sep_b, &fullscreen_item, &computer_item, &quit_item,
            ])?;

            TrayIconBuilder::new()
                .icon(app.default_window_icon().cloned().expect("app icon"))
                .menu(&menu)
                .tooltip("Macksie")
                .on_menu_event(|app, event| {
                    let id = event.id().as_ref().to_string();
                    let window = app.get_webview_window("main");
                    let show = |w: &tauri::WebviewWindow| { let _ = w.show(); let _ = w.unminimize(); let _ = w.set_focus(); };
                    match id.as_str() {
                        "open" => { if let Some(w) = window.as_ref() { show(w); } }
                        "fullscreen" => {
                            if let Some(w) = window.as_ref() {
                                show(w);
                                let full = w.is_fullscreen().unwrap_or(false);
                                let _ = set_window_mode(w, !full);
                            }
                        }
                        "quit" => stop_core_and_exit(app),
                        other => {
                            if let (Some(route), Some(w)) = (other.strip_prefix("go:"), window.as_ref()) {
                                show(w);
                                // routes are fixed strings above; never user input
                                let _ = w.eval(&format!("location.hash = {:?};", route));
                            }
                        }
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(move |window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // A single-space app closes like any app; only the hub
                // hides to the tray.
                if desktop_app.is_some() {
                    return;
                }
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
    fn upload_headers_are_only_the_play_roads_family() {
        let mut map = serde_json::Map::new();
        map.insert("x-upload-name".to_string(), serde_json::json!("Game.gb"));
        map.insert("x-upload-offset".to_string(), serde_json::json!("0"));
        assert!(super::validate_upload_headers(&map).is_ok());
        map.insert("authorization".to_string(), serde_json::json!("Bearer x"));
        assert!(super::validate_upload_headers(&map).is_err());
        map.insert("x-upload-name".to_string(), serde_json::json!("a\r\nb"));
        assert!(super::validate_upload_headers(&map).is_err());
    }

    #[test]
    fn upload_headers_carry_a_voice_notes_shape_and_nothing_wilder() {
        let mut map = serde_json::Map::new();
        map.insert("Content-Type".to_string(), serde_json::json!("audio/mp4"));
        assert!(super::validate_upload_headers(&map).is_ok());
        map.insert(
            "Content-Type".to_string(),
            serde_json::json!("audio/ogg;codecs=opus"),
        );
        assert!(super::validate_upload_headers(&map).is_ok());
        map.insert("Content-Type".to_string(), serde_json::json!("audio/webm"));
        assert!(super::validate_upload_headers(&map).is_err());
        map.insert("Content-Type".to_string(), serde_json::json!("text/html"));
        assert!(super::validate_upload_headers(&map).is_err());
    }

    #[test]
    fn desktop_bridge_accepts_only_literal_versioned_api_paths() {
        assert!(validate_api_path("/api/v1/identity").is_ok());
        assert!(validate_api_path("/api/v1/pic/albums/test").is_ok());
        assert!(validate_api_path("/").is_err());
        assert!(validate_api_path("/api/v1/../auth-token").is_err());
        assert!(validate_api_path("/api/v1/harp/discover?q=hello%20world").is_ok());
        assert!(validate_api_path("/api/v1/files?x=bad\r\nHost").is_err());
        assert!(validate_api_path("https://example.com/api/v1/identity").is_err());
    }
}
