//! Aerial roads (Phase 8): the member's own live TV, fetched
//! and played through their own node.
//!
//! Session roads: channels, guide, and the play-token mint —
//! every one resolves the member from their session and reads
//! only that member's own TV keeping. The stream road carries
//! no session: the opaque token is its credential (a video
//! element can present nothing else), it names one upstream
//! address on this node, and it lives an hour.

use crate::aerial::{
    AerialHouse, TvSource, refused_upstream, rewrite_playlist, source_from_keeping,
};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::Response,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/aerial/channels", get(channels))
        .route("/api/v1/aerial/guide/{ref_id}", get(guide))
        .route("/api/v1/aerial/play", post(play))
        .route("/api/v1/aerial/stream/{token}", get(stream))
        .with_state(state)
}

fn now_unix() -> Result<u64, ApiError> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))
}

fn session_member(state: &AppState, headers: &HeaderMap, now: u64) -> Result<String, ApiError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    let (account_name, _family_id) = state
        .accounts
        .authenticate_access(token, now)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    Ok(account_name)
}

fn member_source(state: &AppState, member: &str) -> Option<TvSource> {
    let keeping = state.accounts.iptv(member)?;
    source_from_keeping(&serde_json::to_value(keeping).ok()?)
}

async fn channels(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix()?;
    let member = session_member(&state, &headers, now)?;
    let Some(source) = member_source(&state, &member) else {
        return Ok(Json(json!({
            "configured": false,
            "words": "Aerial has no TV login yet. Add your own TV login and your channels stand here.",
            "channels": [],
        })));
    };
    match state.aerial.channels(&member, &source, now).await {
        Ok(channels) => Ok(Json(json!({
            "configured": true,
            "channels": channels,
        }))),
        Err(words) => Ok(Json(json!({
            "configured": true,
            "failed": true,
            "words": words,
            "channels": [],
        }))),
    }
}

async fn guide(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(ref_id): Path<String>,
) -> ApiResult<Value> {
    let now = now_unix()?;
    let member = session_member(&state, &headers, now)?;
    let Some(source) = member_source(&state, &member) else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Aerial has no TV login yet.",
        ));
    };
    // The channel list must stand before a guide can be read.
    let _ = state.aerial.channels(&member, &source, now).await;
    let Some(upstream) = state.aerial.upstream_for(&member, &ref_id) else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "That channel is not on your list.",
        ));
    };
    match state.aerial.guide(&source, &upstream).await {
        Ok(listings) => Ok(Json(json!({
            "listings": listings
                .iter()
                .map(|(title, start, end)| json!({ "title": title, "start": start, "end": end }))
                .collect::<Vec<_>>(),
        }))),
        Err(words) => Err(api_error(StatusCode::BAD_GATEWAY, words)),
    }
}

#[derive(Deserialize)]
struct PlayRequest {
    ref_id: String,
}

async fn play(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PlayRequest>,
) -> ApiResult<Value> {
    let now = now_unix()?;
    let member = session_member(&state, &headers, now)?;
    let Some(source) = member_source(&state, &member) else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Aerial has no TV login yet.",
        ));
    };
    let _ = state.aerial.channels(&member, &source, now).await;
    let Some(upstream) = state.aerial.upstream_for(&member, &request.ref_id) else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "That channel is not on your list.",
        ));
    };
    if refused_upstream(&upstream) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "That channel's address is not one Aerial can play.",
        ));
    }
    let token = state.aerial.mint_token(&upstream, now);
    Ok(Json(json!({
        "url": format!("/api/v1/aerial/stream/{token}"),
    })))
}

/// The playback proxy. No session: the token is the credential.
/// Playlists are rewritten so their segments ride tokens too;
/// media bytes stream through untouched. Link-local and
/// metadata addresses are refused always.
async fn stream(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
) -> Result<Response, StatusCode> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let Some(upstream) = state.aerial.token_upstream(&token, now) else {
        return Err(StatusCode::NOT_FOUND);
    };
    if refused_upstream(&upstream) {
        return Err(StatusCode::FORBIDDEN);
    }
    let response = reqwest::Client::new()
        .get(&upstream)
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    if !response.status().is_success() {
        return Err(StatusCode::BAD_GATEWAY);
    }
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    let is_playlist = upstream.split('?').next().unwrap_or("").ends_with(".m3u8")
        || content_type.contains("mpegurl");
    if is_playlist {
        let text = response.text().await.map_err(|_| StatusCode::BAD_GATEWAY)?;
        if text.len() > crate::aerial::PLAYLIST_MAX {
            return Err(StatusCode::BAD_GATEWAY);
        }
        let house: &AerialHouse = &state.aerial;
        let rewritten = rewrite_playlist(&text, &upstream, &mut |url| {
            let segment_token = house.mint_token(url, now);
            format!("/api/v1/aerial/stream/{segment_token}")
        });
        return Ok(Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "application/vnd.apple.mpegurl")
            .header(header::CACHE_CONTROL, "no-store")
            .body(Body::from(rewritten))
            .expect("playlist response"));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            if content_type.is_empty() {
                "application/octet-stream".to_string()
            } else {
                content_type
            },
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(bytes))
        .expect("segment response"))
}
