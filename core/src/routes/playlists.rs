//! Harp's playlist roads (playlists.rs): each member's own lists.

use crate::playlists::Item;
use crate::server::AppState;
use crate::server::routes::notes::member_or_owner;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, put},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/harp/lists", get(list).post(create))
        .route("/api/v1/harp/lists/{id}", put(update).delete(remove))
        .with_state(state)
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))
}

fn bad(e: String) -> ApiError {
    api_error(
        if e.contains("not here") {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::BAD_REQUEST
        },
        e,
    )
}

#[derive(Deserialize)]
struct Body {
    name: String,
    #[serde(default)]
    items: Vec<Item>,
}

async fn list(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let who = member_or_owner(&state, &headers)?;
    Ok(Json(json!({ "lists": state.playlists.list(&who) })))
}

async fn create(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<Body>,
) -> ApiResult<Value> {
    let who = member_or_owner(&state, &headers)?;
    let p = state
        .playlists
        .create(&who, &b.name, &b.items, now()?)
        .map_err(bad)?;
    Ok(Json(json!({ "list": p })))
}

async fn update(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<Body>,
) -> ApiResult<Value> {
    let who = member_or_owner(&state, &headers)?;
    let p = state
        .playlists
        .update(&who, &id, &b.name, &b.items, now()?)
        .map_err(bad)?;
    Ok(Json(json!({ "list": p })))
}

async fn remove(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let who = member_or_owner(&state, &headers)?;
    state.playlists.remove(&who, &id).map_err(bad)?;
    Ok(Json(json!({ "removed": id })))
}
