//! Ivy — video sharing routes (short, medium, long).

use crate::server::AppState;
use crate::ivy::{MAX_VIDEO_BYTES, SignedVideo, VideoAudience};
use crate::server::util::{ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/ivy/public/videos", get(list_public_ivy_videos))
        .route("/api/v1/ivy/public/videos/{video_id}", get(get_public_ivy_video))
        .route("/api/v1/ivy/public/videos/{video_id}/stream", get(stream_public_ivy_video))
        .route("/api/v1/ivy/videos", get(list_ivy_videos).post(create_ivy_video))
        .route("/api/v1/ivy/videos/{video_id}", get(get_ivy_video).delete(delete_ivy_video))
        .route("/api/v1/ivy/videos/{video_id}/stream", get(stream_ivy_video))
        .layer(DefaultBodyLimit::max(MAX_VIDEO_BYTES * 4 / 3 + 1024 * 1024))
        .with_state(state)
}

/// LAN visitors may list and stream public videos, but not upload or delete.
pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/ivy/videos", get(list_public_ivy_videos))
        .route("/api/v1/ivy/videos/{video_id}", get(get_public_ivy_video))
        .route("/api/v1/ivy/videos/{video_id}/stream", get(stream_public_ivy_video))
        .with_state(state)
}

#[derive(Deserialize)]
struct ListQuery {
    format: Option<String>,
}

#[derive(Deserialize)]
struct CreateVideoRequest {
    title: String,
    description: String,
    format: String,
    duration_seconds: u64,
    #[serde(default)]
    audience: VideoAudience,
    #[serde(default)]
    rights_attested: bool,
    #[serde(default)]
    adult_content: bool,
    file_name: String,
    file_base64: String,
}

async fn list_ivy_videos(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListQuery>,
) -> ApiResult<Vec<SignedVideo>> {
    state
        .ivy
        .list_videos(query.format.as_deref())
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn list_public_ivy_videos(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListQuery>,
) -> ApiResult<Vec<SignedVideo>> {
    state.ivy.list_public_videos(query.format.as_deref())
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn get_ivy_video(
    State(state): State<Arc<AppState>>,
    Path(video_id): Path<String>,
) -> ApiResult<SignedVideo> {
    state
        .ivy
        .get_video(&video_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn get_public_ivy_video(
    State(state): State<Arc<AppState>>,
    Path(video_id): Path<String>,
) -> ApiResult<SignedVideo> {
    state.ivy.get_public_video(&video_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn create_ivy_video(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateVideoRequest>,
) -> ApiResult<SignedVideo> {
    if request.file_base64.len() > MAX_VIDEO_BYTES * 4 / 3 + 8 {
        return Err(api_error(StatusCode::PAYLOAD_TOO_LARGE, "Video exceeds the 64 MiB upload limit"));
    }
    let file_bytes = STANDARD
        .decode(&request.file_base64)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, format!("Invalid base64: {error}")))?;

    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .ivy
        .create_video(
            request.title,
            request.description,
            request.format,
            request.duration_seconds,
            request.audience,
            request.rights_attested,
            request.adult_content,
            file_bytes,
            &request.file_name,
            &state.identity.identity,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn stream_ivy_video(
    State(state): State<Arc<AppState>>,
    Path(video_id): Path<String>,
) -> Response {
    stream_video_bytes(&state, &video_id)
}

fn stream_video_bytes(state: &AppState, video_id: &str) -> Response {
    let video = match state.ivy.get_video(video_id) {
        Ok(v) => v,
        Err(error) => return api_error(StatusCode::NOT_FOUND, error).into_response(),
    };
    let file_path = match state.ivy.video_file_path(&video_id) {
        Ok(p) => p,
        Err(error) => return api_error(StatusCode::NOT_FOUND, error).into_response(),
    };
    let bytes = match std::fs::read(&file_path) {
        Ok(b) => b,
        Err(error) => {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Could not read video file: {error}"),
            )
            .into_response()
        }
    };

    let content_type = guess_content_type(&video.file_name);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_LENGTH, bytes.len())
        .body(Body::from(bytes))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn stream_public_ivy_video(
    State(state): State<Arc<AppState>>,
    Path(video_id): Path<String>,
) -> Response {
    match state.ivy.get_public_video(&video_id) {
        Ok(_) => stream_video_bytes(&state, &video_id),
        Err(error) => api_error(StatusCode::NOT_FOUND, error).into_response(),
    }
}

async fn delete_ivy_video(
    State(state): State<Arc<AppState>>,
    Path(video_id): Path<String>,
) -> ApiResult<SignedVideo> {
    state
        .ivy
        .delete_video(&video_id, &state.device_keys)
        .map(Json)
        .map_err(|error| {
            // A video that does not stand is a 404 — the same
            // answer the read and stream roads give for it;
            // every other plain refusal is a 400 (Lane A 500-sweep, 2026-12-03).
            if error == "Unknown video" {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })
}

fn guess_content_type(file_name: &str) -> &'static str {
    let lower = file_name.to_lowercase();
    if lower.ends_with(".mp4") {
        "video/mp4"
    } else if lower.ends_with(".webm") {
        "video/webm"
    } else if lower.ends_with(".ogv") || lower.ends_with(".ogg") {
        "video/ogg"
    } else if lower.ends_with(".mov") {
        "video/quicktime"
    } else if lower.ends_with(".avi") {
        "video/x-msvideo"
    } else {
        "video/mp4"
    }
}
