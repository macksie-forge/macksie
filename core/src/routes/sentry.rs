//! Sentry roads (Phase 7, lane 2): the camera bench, owner-only.
//!
//! Every road resolves the member from their session and acts
//! only on that member's own cameras — another member's camera
//! is a 404 here, never a peek, and the invite circle is never
//! consulted: Sentry is not a circle surface, by law. These
//! roads stand on the local router only (no LAN router), like
//! the plan orders; away-from-home viewing rides the door to
//! this same loopback stack, session checks and all.

use crate::camera::CameraError;
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::Response,
    routing::{delete, get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/sentry/discover", post(discover))
        .route("/api/v1/sentry/cameras/test", post(test_camera))
        .route("/api/v1/sentry/cameras", get(list_cameras).post(add_camera))
        .route("/api/v1/sentry/cameras/{id}/watch", post(set_watch))
        .route("/api/v1/sentry/cameras/{id}/audio", post(set_audio))
        .route("/api/v1/sentry/cameras/{id}/motion", post(set_motion))
        .route("/api/v1/sentry/cameras/{id}", delete(remove_camera))
        .route("/api/v1/sentry/cameras/{id}/snapshot.jpg", get(snapshot))
        .route("/api/v1/sentry/cameras/{id}/live.m3u8", get(live_playlist))
        .route("/api/v1/sentry/cameras/{id}/live/{name}", get(live_segment))
        .route("/api/v1/sentry/cameras/{id}/clips", get(list_clips))
        .route(
            "/api/v1/sentry/cameras/{id}/clips/save-last",
            post(save_last),
        )
        .route(
            "/api/v1/sentry/cameras/{id}/clips/{event}",
            get(get_clip).patch(patch_clip).delete(delete_clip),
        )
        .route(
            "/api/v1/sentry/cameras/{id}/clips/{event}/poster.jpg",
            get(get_poster),
        )
        .route("/api/v1/sentry/cameras/{id}/retention", post(set_retention))
        .route("/api/v1/sentry/archives", get(list_archives))
        .route("/api/v1/sentry/archives/{id}", delete(delete_archive))
        .route("/api/v1/sentry/status", get(status))
        .with_state(state)
}

fn session_member(state: &AppState, headers: &HeaderMap, now: u64) -> Result<String, ApiError> {
    let token = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    let (account_name, _family_id) = state
        .accounts
        .authenticate_access(token, now)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    Ok(account_name)
}

/// Parse a request body only AFTER the session has been checked,
/// so an anonymous caller always meets the one vague 401 — never a
/// body-shape complaint that would tell them a road exists.
fn parse_body<T: serde::de::DeserializeOwned>(
    bytes: &axum::body::Bytes,
    allow_empty: bool,
) -> Result<T, ApiError> {
    let slice: &[u8] = if bytes.is_empty() && allow_empty {
        b"{}"
    } else {
        bytes
    };
    serde_json::from_slice(slice)
        .map_err(|_| api_error(StatusCode::BAD_REQUEST, "That request was not understood."))
}

/// A camera view plus its ingest standing in words: off,
/// connecting, live, or unreachable (with a plain reason).
fn camera_json(state: &AppState, view: &crate::camera::CameraView) -> Value {
    let (ingest, problem) = state.sentry.state_of(&view.id);
    let mut value = serde_json::to_value(view).unwrap_or(Value::Null);
    if let Value::Object(map) = &mut value {
        map.insert("state".into(), json!(ingest));
        map.insert("problem".into(), json!(problem));
        map.insert(
            "recording".into(),
            json!(state.sentry.clips.is_recording(&view.id)),
        );
        map.insert(
            "cpu_percent".into(),
            json!(state.sentry.cpu_percent(&view.id)),
        );
    }
    value
}

fn camera_fail(error: CameraError) -> ApiError {
    match error {
        CameraError::NotWatching => api_error(StatusCode::FORBIDDEN, error.to_string()),
        CameraError::NotFound => api_error(StatusCode::NOT_FOUND, error.to_string()),
        CameraError::Words(words) => api_error(StatusCode::BAD_REQUEST, words),
    }
}

async fn list_cameras(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    Ok(Json(json!({
        "cameras": state
            .cameras
            .list(&member)
            .iter()
            .map(|view| camera_json(&state, view))
            .collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
struct AddCameraRequest {
    name: String,
    /// The main stream address; when absent, `address` (an IP or
    /// host) is asked what the camera streams (ONVIF, else the
    /// Cinnado-class guess).
    #[serde(default)]
    rtsp_url: Option<String>,
    #[serde(default)]
    address: Option<String>,
    sub_url: Option<String>,
    username: Option<String>,
    password: Option<String>,
}

/// Resolve the stream addresses for an add or a test: explicit
/// addresses win; otherwise the camera is asked. Every address must
/// be on the local network.
async fn resolve_streams(
    rtsp_url: Option<String>,
    sub_url: Option<String>,
    address: Option<String>,
    username: &Option<String>,
    password: &Option<String>,
) -> Result<(String, Option<String>, Option<crate::camera_onvif::Found>), ApiError> {
    use crate::camera_onvif as onvif;
    let words = |m: String| api_error(StatusCode::UNPROCESSABLE_ENTITY, m);
    if let Some(url) = rtsp_url.filter(|u| !u.trim().is_empty()) {
        onvif::require_local_host(&onvif::host_of(&url))
            .await
            .map_err(words)?;
        if let Some(sub) = sub_url.as_deref().filter(|u| !u.trim().is_empty()) {
            onvif::require_local_host(&onvif::host_of(sub))
                .await
                .map_err(words)?;
        }
        return Ok((url, sub_url, None));
    }
    let Some(address) = address.filter(|a| !a.trim().is_empty()) else {
        return Err(words(
            "Give the camera's address (for example 192.168.1.60).".to_string(),
        ));
    };
    let creds = match (username, password) {
        (Some(user), Some(pass)) if !user.is_empty() => Some(onvif::Credentials {
            user: user.clone(),
            password: pass.clone(),
        }),
        _ => None,
    };
    let found = onvif::describe_camera(address.trim(), creds.as_ref())
        .await
        .map_err(words)?;
    Ok((found.main_url.clone(), found.sub_url.clone(), Some(found)))
}

#[derive(Deserialize, Default)]
struct DiscoverRequest {
    #[serde(default)]
    listen_ms: Option<u64>,
}

/// Look for ONVIF cameras on this network (WS-Discovery). The owner
/// only. Finding a camera does not add it, and does not start
/// anything.
async fn discover(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    session_member(&state, &headers, now)?;
    let request: DiscoverRequest = parse_body(&body, true)?;
    let listen =
        std::time::Duration::from_millis(request.listen_ms.unwrap_or(3000).clamp(200, 6000));
    let found = crate::camera_onvif::discover(listen)
        .await
        .map_err(|m| api_error(StatusCode::SERVICE_UNAVAILABLE, m))?;
    Ok(Json(json!({
        "found": found,
        "note": "If your camera is not listed, add it by its address — some networks hide cameras from searching.",
    })))
}

#[derive(Deserialize)]
struct TestRequest {
    #[serde(default)]
    rtsp_url: Option<String>,
    #[serde(default)]
    address: Option<String>,
    sub_url: Option<String>,
    username: Option<String>,
    password: Option<String>,
}

/// The add flow's "Test": find the streams, grab ONE picture and show
/// it. Nothing is saved and nothing starts; the picture is handed back
/// and forgotten. The password is never echoed.
async fn test_camera(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    session_member(&state, &headers, now)?;
    let request: TestRequest = parse_body(&body, false)?;
    let (main_raw, sub_raw, found) = resolve_streams(
        request.rtsp_url,
        request.sub_url,
        request.address,
        &request.username,
        &request.password,
    )
    .await?;
    // Credentials typed into an address become credentials, as on add.
    let (main_url, main_creds) = crate::camera::split_url_credentials(&main_raw);
    let username = request
        .username
        .or(main_creds.as_ref().map(|c| c.0.clone()));
    let password = request.password.or(main_creds.map(|c| c.1));
    let frame =
        crate::camera_onvif::grab_one_frame(&main_url, username.as_deref(), password.as_deref())
            .await
            .map_err(|m| api_error(StatusCode::UNPROCESSABLE_ENTITY, m))?;
    use base64::Engine as _;
    Ok(Json(json!({
        "ok": true,
        "via": found.as_ref().map(|f| f.via).unwrap_or("address"),
        "rtsp_url": main_url,
        "sub_url": sub_raw.map(|s| crate::camera::split_url_credentials(&s).0),
        "ptz": found.as_ref().map(|f| f.ptz).unwrap_or(false),
        "profiles": found.map(|f| f.profiles).unwrap_or_default(),
        "snapshot_jpeg_base64": base64::engine::general_purpose::STANDARD.encode(frame),
    })))
}

async fn add_camera(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    let request: AddCameraRequest = parse_body(&body, false)?;
    let (rtsp_url, sub_url, _) = resolve_streams(
        request.rtsp_url,
        request.sub_url,
        request.address,
        &request.username,
        &request.password,
    )
    .await?;
    // The add starts the camera OFF; nothing is watched until the
    // owner's own switch says so.
    let view = state
        .cameras
        .add(
            &member,
            &request.name,
            &rtsp_url,
            sub_url,
            request.username,
            request.password,
            now,
        )
        .map_err(camera_fail)?;
    Ok(Json(json!({ "camera": camera_json(&state, &view) })))
}

#[derive(Deserialize)]
struct WatchRequest {
    on: bool,
}

async fn set_watch(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: axum::body::Bytes,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    let request: WatchRequest = parse_body(&body, false)?;
    // The owner's own hand, and no other: this road is the only
    // caller of the switch. ON opens the store's gate first, then
    // starts ingest; OFF closes the gate first (every data road
    // refuses at once), then does not answer until the ffmpeg
    // process is confirmed gone and the ring + snapshot are wiped.
    let view = state
        .cameras
        .set_watching(&member, &id, request.on)
        .map_err(camera_fail)?;
    if request.on {
        let started = {
            let state = state.clone();
            let (member, id) = (member.clone(), id.clone());
            tokio::task::spawn_blocking(move || {
                state.sentry.start_camera(&state.cameras, &member, &id, now)
            })
            .await
            .map_err(|_| {
                api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not start watching.",
                )
            })?
        };
        if let Err(error) = started {
            // Could not start (ffmpeg missing...): leave the switch OFF.
            let _ = state.cameras.set_watching(&member, &id, false);
            return Err(match error {
                CameraError::Words(words) => api_error(StatusCode::SERVICE_UNAVAILABLE, words),
                other => camera_fail(other),
            });
        }
    } else {
        let state2 = state.clone();
        let id2 = id.clone();
        tokio::task::spawn_blocking(move || state2.sentry.stop_camera(&id2))
            .await
            .map_err(|_| {
                api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not stop watching.",
                )
            })?;
    }
    let view = state.cameras.view(&member, &id).unwrap_or(view);
    Ok(Json(json!({ "camera": camera_json(&state, &view) })))
}

#[derive(Deserialize)]
struct AudioRequest {
    on: bool,
}

/// Listening is its own consent, per camera, default off. A change
/// restarts a running ingest so it takes effect at once.
async fn set_audio(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: axum::body::Bytes,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    let request: AudioRequest = parse_body(&body, false)?;
    let view = state
        .cameras
        .set_audio(&member, &id, request.on)
        .map_err(camera_fail)?;
    if view.watching && state.sentry.supervisor.is_supervised(&id) {
        let state2 = state.clone();
        let (member2, id2) = (member.clone(), id.clone());
        tokio::task::spawn_blocking(move || {
            state2.sentry.stop_camera(&id2);
            let _ = state2
                .sentry
                .start_camera(&state2.cameras, &member2, &id2, now);
        })
        .await
        .map_err(|_| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not restart watching.",
            )
        })?;
    }
    Ok(Json(json!({ "camera": camera_json(&state, &view) })))
}

#[derive(Deserialize)]
struct MotionRequest {
    sensitivity: u8,
    #[serde(default)]
    mask: Vec<crate::camera_motion::MaskRect>,
}

/// Motion tuning: sensitivity (1-10) and areas to ignore. Applies live.
async fn set_motion(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: axum::body::Bytes,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    let request: MotionRequest = parse_body(&body, false)?;
    let view = state
        .cameras
        .set_motion(&member, &id, request.sensitivity, request.mask)
        .map_err(camera_fail)?;
    if let Ok(camera) = state.cameras.record_for_ingest(&member, &id) {
        state
            .sentry
            .clips
            .update_config(&id, crate::camera_ingest::motion_config_for(&camera));
    }
    Ok(Json(json!({ "camera": camera_json(&state, &view) })))
}

#[derive(Deserialize)]
struct RemoveRequest {
    #[serde(default = "default_keep_clips")]
    keep_clips: bool,
}

fn default_keep_clips() -> bool {
    true
}

async fn remove_camera(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: axum::body::Bytes,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    let request: RemoveRequest = parse_body(&body, true)?;
    // Ingest stops (confirmed) before the camera is forgotten.
    state.cameras.view(&member, &id).map_err(camera_fail)?;
    let state2 = state.clone();
    let id2 = id.clone();
    tokio::task::spawn_blocking(move || state2.sentry.stop_camera(&id2))
        .await
        .map_err(|_| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not stop watching.",
            )
        })?;
    let view = state.cameras.remove(&member, &id).map_err(camera_fail)?;
    // The member's spoken choice about the clips, honoured here and
    // never defaulted silently to deletion: KEEP (the default) parks
    // them as an archive only this member can open; DELETE unlinks
    // every byte, poster and index entry.
    let clips = state.sentry.clips.store.clone();
    let (id2, name, keep) = (id.clone(), view.name.clone(), request.keep_clips);
    let member2 = member.clone();
    tokio::task::spawn_blocking(move || {
        if keep {
            let _ = clips.archive(&crate::camera_clips::Archive {
                camera_id: id2,
                owner: member2,
                name,
                removed_at: now,
            });
        } else {
            let _ = clips.delete_camera(&id2);
        }
    })
    .await
    .map_err(|_| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not settle the clips.",
        )
    })?;
    // The clips choice is recorded in the answer; the clips
    // themselves are honoured by the clips lane (none can exist
    // before ingest lands).
    Ok(Json(json!({
        "removed": view,
        "keep_clips": request.keep_clips,
    })))
}

async fn status(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    let mut live = Vec::new();
    let mut viewers = 0;
    for view in state.cameras.list(&member) {
        if let Ok(Some(state_live)) = state.cameras.live_state(&member, &view.id) {
            viewers += state.sentry.viewer_count(&view.id);
            let (ingest, problem) = state.sentry.state_of(&view.id);
            live.push(json!({
                "camera_id": view.id,
                "name": view.name,
                "since": state_live.since_unix,
                "state": ingest,
                "problem": problem,
            }));
        }
    }
    Ok(Json(json!({
        "live": live,
        "viewers": viewers,
    })))
}

// ------------------------------------------------------------ clips

/// May this member open this camera's clips? Only the owner: a live
/// camera of theirs, or an archive (a removed camera whose clips they
/// chose to keep) that is theirs. Everyone else — circle or not — gets
/// the same 404 an absent camera gets. Returns whether the camera is
/// still on the bench.
fn clip_access(state: &AppState, member: &str, id: &str) -> Result<bool, ApiError> {
    let not_there = || api_error(StatusCode::NOT_FOUND, CameraError::NotFound.to_string());
    if !crate::camera_clips::safe_id(id) {
        return Err(not_there());
    }
    if state.cameras.view(member, id).is_ok() {
        return Ok(true);
    }
    match state.sentry.clips.store.archive_of(id) {
        Some(archive) if archive.owner == member => Ok(false),
        _ => Err(not_there()),
    }
}

fn event_json(event: &crate::camera_clips::Event) -> Value {
    // Never a file path: a request names ids, the index names files.
    json!({
        "id": event.id,
        "started_at": event.started_at,
        "ended_at": event.ended_at,
        "trigger": event.trigger,
        "kept": event.kept,
        "pinned": event.pinned,
        "size_bytes": event.size_bytes,
        "partial": event.partial,
        "linked_to": event.linked_to,
        "has_poster": event.poster.is_some(),
    })
}

async fn list_clips(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    let on_bench = clip_access(&state, &member, &id)?;
    let clips = state.sentry.clips.store.clone();
    let id2 = id.clone();
    let (events, disk) = tokio::task::spawn_blocking(move || {
        (
            clips.list(&id2),
            crate::camera_clips::disk_note(&clips.root),
        )
    })
    .await
    .map_err(|_| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not read the clips.",
        )
    })?;
    Ok(Json(json!({
        "clips": events.iter().map(event_json).collect::<Vec<_>>(),
        "removed_camera": !on_bench,
        "disk": disk,
    })))
}

fn no_store(response: &mut Response) {
    let headers = response.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        "no-store, private".parse().expect("cache"),
    );
    headers.insert(
        "x-content-type-options",
        "nosniff".parse().expect("nosniff"),
    );
}

/// `bytes=a-b`, `bytes=a-`, `bytes=-n` → (start, length). A single
/// range only; an end past the file is clamped (RFC 9110).
fn parse_range(value: &str, size: u64) -> Option<(u64, u64)> {
    let spec = value.trim().strip_prefix("bytes=")?;
    if spec.contains(',') {
        return None;
    }
    let (a, b) = spec.split_once('-')?;
    if a.is_empty() {
        let n: u64 = b.trim().parse().ok()?;
        if n == 0 || size == 0 {
            return None;
        }
        let len = n.min(size);
        return Some((size - len, len));
    }
    let start: u64 = a.trim().parse().ok()?;
    if start >= size {
        return None;
    }
    let end: u64 = if b.trim().is_empty() {
        size - 1
    } else {
        b.trim().parse::<u64>().ok()?.min(size - 1)
    };
    (end >= start).then_some((start, end - start + 1))
}

async fn serve_file(
    path: std::path::PathBuf,
    headers: &HeaderMap,
    content_type: &str,
    download_as: Option<String>,
) -> Result<Response, ApiError> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};
    let gone = || {
        api_error(
            StatusCode::NOT_FOUND,
            "That clip is no longer on this computer.",
        )
    };
    let size = tokio::fs::metadata(&path).await.map_err(|_| gone())?.len();
    let (start, len, partial) = match headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(|v| parse_range(v, size))
    {
        Some(Some((start, len))) => (start, len, true),
        Some(None) => {
            let mut response = Response::new(Body::empty());
            *response.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
            response.headers_mut().insert(
                header::CONTENT_RANGE,
                format!("bytes */{size}").parse().expect("range"),
            );
            no_store(&mut response);
            return Ok(response);
        }
        None => (0, size, false),
    };
    let mut file = tokio::fs::File::open(&path).await.map_err(|_| gone())?;
    if start > 0 {
        file.seek(std::io::SeekFrom::Start(start))
            .await
            .map_err(|_| gone())?;
    }
    let mut response = Response::new(Body::from_stream(tokio_util::io::ReaderStream::new(
        file.take(len),
    )));
    *response.status_mut() = if partial {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };
    let out = response.headers_mut();
    out.insert(header::CONTENT_TYPE, content_type.parse().expect("type"));
    out.insert(
        header::CONTENT_LENGTH,
        len.to_string().parse().expect("len"),
    );
    out.insert(header::ACCEPT_RANGES, "bytes".parse().expect("ranges"));
    if partial {
        out.insert(
            header::CONTENT_RANGE,
            format!("bytes {start}-{}/{size}", start + len - 1)
                .parse()
                .expect("range"),
        );
    }
    // A download name only when the member explicitly asked to download.
    if let Some(name) = download_as {
        out.insert(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{name}\"")
                .parse()
                .expect("disposition"),
        );
    }
    no_store(&mut response);
    Ok(response)
}

async fn clip_file(
    state: &Arc<AppState>,
    headers: &HeaderMap,
    id: &str,
    event: &str,
    poster: bool,
    download: bool,
) -> Result<Response, ApiError> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(state, headers, now)?;
    clip_access(state, &member, id)?;
    let clips = state.sentry.clips.store.clone();
    let (id2, event2) = (id.to_string(), event.to_string());
    let path = tokio::task::spawn_blocking(move || clips.file_for(&id2, &event2, poster))
        .await
        .map_err(|_| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not find the clip.",
            )
        })?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No such clip."))?;
    let (kind, name) = if poster {
        ("image/jpeg", format!("{event}.jpg"))
    } else {
        ("video/mp4", format!("{event}.mp4"))
    };
    serve_file(path, headers, kind, download.then_some(name)).await
}

#[derive(Deserialize, Default)]
struct DownloadQuery {
    #[serde(default)]
    download: Option<String>,
}

async fn get_clip(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, event)): Path<(String, String)>,
    axum::extract::Query(query): axum::extract::Query<DownloadQuery>,
) -> Result<Response, ApiError> {
    clip_file(
        &state,
        &headers,
        &id,
        &event,
        false,
        query.download.is_some(),
    )
    .await
}

async fn get_poster(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, event)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    clip_file(&state, &headers, &id, &event, true, false).await
}

#[derive(Deserialize)]
struct ClipPatch {
    #[serde(default)]
    kept: Option<bool>,
    #[serde(default)]
    pinned: Option<bool>,
}

/// Keep / Pin: the member's own marks. Pinned clips are never aged away.
async fn patch_clip(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, event)): Path<(String, String)>,
    body: axum::body::Bytes,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    clip_access(&state, &member, &id)?;
    let patch: ClipPatch = parse_body(&body, false)?;
    let clips = state.sentry.clips.store.clone();
    let updated = tokio::task::spawn_blocking(move || {
        if !crate::camera_clips::safe_id(&event) {
            return Ok(None);
        }
        clips.update(&id, &event, |e| {
            if let Some(kept) = patch.kept {
                e.kept = kept;
            }
            if let Some(pinned) = patch.pinned {
                e.pinned = pinned;
            }
        })
    })
    .await
    .map_err(|_| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not mark the clip.",
        )
    })?
    .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?
    .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No such clip."))?;
    Ok(Json(json!({ "clip": event_json(&updated) })))
}

/// Delete is real: the bytes, the poster and the index entry.
async fn delete_clip(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, event)): Path<(String, String)>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    clip_access(&state, &member, &id)?;
    let clips = state.sentry.clips.store.clone();
    let gone = tokio::task::spawn_blocking(move || {
        crate::camera_clips::safe_id(&event) && clips.delete_event(&id, &event).unwrap_or(false)
    })
    .await
    .map_err(|_| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not delete the clip.",
        )
    })?;
    if !gone {
        return Err(api_error(StatusCode::NOT_FOUND, "No such clip."));
    }
    Ok(Json(json!({ "deleted": true })))
}

/// "Save the last 30 seconds" — the member's own hand pulling from the
/// ring. A camera that is not being watched has no ring: 403.
async fn save_last(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    state
        .cameras
        .require_watching(&member, &id)
        .map_err(camera_fail)?;
    let state2 = state.clone();
    let event = tokio::task::spawn_blocking(move || state2.sentry.clips.save_last(&id))
        .await
        .map_err(|_| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not save the clip.",
            )
        })?
        .map_err(|words| api_error(StatusCode::CONFLICT, words))?;
    Ok(Json(json!({ "clip": event_json(&event) })))
}

#[derive(Deserialize)]
struct RetentionRequest {
    #[serde(default)]
    age_days: Option<u32>,
    #[serde(default)]
    max_gb: Option<u32>,
}

/// The auto-age rule. OFF unless the owner sets one; pinned clips are
/// never touched. Applies at once, and again every hour.
async fn set_retention(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: axum::body::Bytes,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    let request: RetentionRequest = parse_body(&body, true)?;
    let policy = crate::camera::Retention {
        age_days: request.age_days,
        max_gb: request.max_gb,
    };
    let view = state
        .cameras
        .set_retention(&member, &id, policy.clone())
        .map_err(camera_fail)?;
    let clips = state.sentry.clips.store.clone();
    let id2 = id.clone();
    let deleted = tokio::task::spawn_blocking(move || clips.apply_retention(&id2, &policy, now))
        .await
        .map_err(|_| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not apply the rule.",
            )
        })?;
    Ok(Json(
        json!({ "camera": camera_json(&state, &view), "deleted": deleted }),
    ))
}

/// Removed cameras whose clips the member chose to keep.
async fn list_archives(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    let clips = state.sentry.clips.store.clone();
    let archives = tokio::task::spawn_blocking(move || {
        clips
            .archives_of(&member)
            .into_iter()
            .map(|a| {
                let count = clips.list(&a.camera_id).len();
                json!({"camera_id": a.camera_id, "name": a.name, "removed_at": a.removed_at, "clips": count})
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|_| api_error(StatusCode::INTERNAL_SERVER_ERROR, "Could not read the archives."))?;
    Ok(Json(json!({ "archives": archives })))
}

/// Delete a kept-clips archive for good.
async fn delete_archive(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    if clip_access(&state, &member, &id)? {
        // A camera still on the bench is removed through its own road.
        return Err(api_error(
            StatusCode::NOT_FOUND,
            CameraError::NotFound.to_string(),
        ));
    }
    let clips = state.sentry.clips.store.clone();
    tokio::task::spawn_blocking(move || clips.delete_camera(&id))
        .await
        .map_err(|_| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not delete the archive.",
            )
        })?
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "deleted": true })))
}

// -------------------------------------------------------------- live

/// The door's frame limit is why a live view is many short requests,
/// never one endless body (plan section 4). Everything here is private,
/// never cached, refused while the camera is off, and viewing never
/// wakes a camera.
fn private_bytes(body: Vec<u8>, content_type: &str) -> Response {
    let mut response = Response::new(Body::from(body));
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, content_type.parse().expect("type"));
    no_store(&mut response);
    response
}

fn too_many(words: &str) -> ApiError {
    api_error(StatusCode::TOO_MANY_REQUESTS, words)
}

/// A live-view caller: the member, and a key for THIS device's session.
fn live_caller(
    state: &AppState,
    headers: &HeaderMap,
    id: &str,
    kind: &str,
    limit: usize,
) -> Result<(String, String), ApiError> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(state, headers, now)?;
    if !crate::camera_clips::safe_id(id) {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            CameraError::NotFound.to_string(),
        ));
    }
    // The store's gate: not the owner's / not watched -> 404 / 403.
    state
        .cameras
        .require_watching(&member, id)
        .map_err(camera_fail)?;
    if !state
        .sentry
        .rate_ok(&member, kind, limit, std::time::Duration::from_secs(10))
    {
        return Err(too_many("That is a lot of requests; wait a moment."));
    }
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let viewer = blake3::hash(token.as_bytes()).to_hex()[..16].to_string();
    Ok((member, viewer))
}

async fn snapshot(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    live_caller(&state, &headers, &id, "snapshot", 200)?;
    match tokio::fs::read(state.sentry.snapshot_path(&id)).await {
        Ok(bytes) if !bytes.is_empty() => Ok(private_bytes(bytes, "image/jpeg")),
        _ => Err(api_error(
            StatusCode::CONFLICT,
            "The camera has not shown a picture yet.",
        )),
    }
}

async fn live_playlist(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let (_, viewer) = live_caller(&state, &headers, &id, "playlist", 40)?;
    if !state.sentry.viewer_lease(&id, &viewer) {
        return Err(too_many("Two devices are already watching this camera."));
    }
    let ring = state.sentry.ring_dir(&id);
    let playlist =
        tokio::task::spawn_blocking(move || crate::camera_ingest::build_playlist(&ring, 5))
            .await
            .map_err(|_| {
                api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not read the live view.",
                )
            })?
            .ok_or_else(|| {
                api_error(
                    StatusCode::CONFLICT,
                    "The camera has not shown a picture yet.",
                )
            })?;
    Ok(private_bytes(
        playlist.into_bytes(),
        "application/vnd.apple.mpegurl",
    ))
}

async fn live_segment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, name)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    let (_, viewer) = live_caller(&state, &headers, &id, "segment", 60)?;
    if !state.sentry.viewer_lease(&id, &viewer) {
        return Err(too_many("Two devices are already watching this camera."));
    }
    // `seg-<number>.ts` and nothing else: no path ever comes from the request.
    let number = name
        .strip_prefix("seg-")
        .and_then(|n| n.strip_suffix(".ts"))
        .filter(|n| !n.is_empty() && n.len() <= 12 && n.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|n| n.parse::<u64>().ok())
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No such piece of the live view."))?;
    let ring = state.sentry.ring_dir(&id);
    let found = tokio::task::spawn_blocking(move || {
        crate::camera_ingest::finished_segments(&ring)
            .into_iter()
            .find(|(seq, _)| *seq == number)
            .map(|(_, path)| path)
    })
    .await
    .map_err(|_| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not read the live view.",
        )
    })?
    .ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "That piece of the live view has gone by.",
        )
    })?;
    let size = tokio::fs::metadata(&found)
        .await
        .map(|m| m.len())
        .unwrap_or(0);
    if size > crate::camera_ingest::DOOR_SAFE_BYTES {
        return Err(api_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "This camera's main picture is too heavy to watch away from home; use its smaller stream.",
        ));
    }
    let bytes = tokio::fs::read(&found).await.map_err(|_| {
        api_error(
            StatusCode::NOT_FOUND,
            "That piece of the live view has gone by.",
        )
    })?;
    Ok(private_bytes(bytes, "video/mp2t"))
}
