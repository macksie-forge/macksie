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
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/sentry/cameras", get(list_cameras).post(add_camera))
        .route("/api/v1/sentry/cameras/{id}/watch", post(set_watch))
        .route("/api/v1/sentry/cameras/{id}", delete(remove_camera))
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
        "cameras": state.cameras.list(&member),
    })))
}

#[derive(Deserialize)]
struct AddCameraRequest {
    name: String,
    rtsp_url: String,
    sub_url: Option<String>,
    username: Option<String>,
    password: Option<String>,
}

async fn add_camera(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AddCameraRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    let view = state
        .cameras
        .add(
            &member,
            &request.name,
            &request.rtsp_url,
            request.sub_url,
            request.username,
            request.password,
            now,
        )
        .map_err(camera_fail)?;
    Ok(Json(json!({ "camera": view })))
}

#[derive(Deserialize)]
struct WatchRequest {
    on: bool,
}

async fn set_watch(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<WatchRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    let view = state
        .cameras
        .set_watching(&member, &id, request.on)
        .map_err(camera_fail)?;
    Ok(Json(json!({ "camera": view })))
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
    Json(request): Json<RemoveRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let member = session_member(&state, &headers, now)?;
    let view = state.cameras.remove(&member, &id).map_err(camera_fail)?;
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
            viewers += state_live.viewers;
            live.push(json!({
                "camera_id": view.id,
                "name": view.name,
                "since": state_live.since_unix,
            }));
        }
    }
    Ok(Json(json!({
        "live": live,
        "viewers": viewers,
    })))
}
