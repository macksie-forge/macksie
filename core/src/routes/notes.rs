//! Notes' roads (notes.rs): the Chancery's first room. Every road needs
//! the member: a member session, or the desktop's own house key standing
//! for the house's owner. Nobody reaches another member's notes.

use crate::notes::Draft;
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, put},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/notes", get(list).post(create))
        .route("/api/v1/notes/labels", get(labels))
        .route("/api/v1/notes/{id}", put(update).delete(remove))
        .with_state(state)
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))
}

/// The member asking: a member session, or the house key as the owner.
pub(crate) fn member_or_owner(state: &AppState, headers: &HeaderMap) -> Result<String, ApiError> {
    let presented = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Sign in to do that."))?;
    if state.auth.verify_header(Some(presented)) {
        return state
            .library
            .plaza_publisher()
            .map(str::to_string)
            .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Sign in to do that."));
    }
    let token = presented
        .strip_prefix("Bearer ")
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Sign in again to go on."))?;
    state
        .accounts
        .authenticate_access(token, now()?)
        .map(|(name, _)| name)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Sign in again to go on."))
}

fn bad(e: String) -> ApiError {
    if e.contains("not here") {
        api_error(StatusCode::NOT_FOUND, e)
    } else {
        api_error(StatusCode::BAD_REQUEST, e)
    }
}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    archived: bool,
}

async fn list(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<ListQuery>,
) -> ApiResult<Value> {
    let me = member_or_owner(&state, &headers)?;
    Ok(Json(
        json!({ "notes": state.notes.list(&me, &q.q, q.archived) }),
    ))
}

async fn labels(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let me = member_or_owner(&state, &headers)?;
    Ok(Json(json!({ "labels": state.notes.labels(&me) })))
}

async fn create(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(d): Json<Draft>,
) -> ApiResult<Value> {
    let me = member_or_owner(&state, &headers)?;
    let note = state.notes.create(&me, &d, now()?).map_err(bad)?;
    Ok(Json(json!({ "note": note })))
}

async fn update(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(d): Json<Draft>,
) -> ApiResult<Value> {
    let me = member_or_owner(&state, &headers)?;
    let note = state.notes.update(&me, &id, &d, now()?).map_err(bad)?;
    Ok(Json(json!({ "note": note })))
}

async fn remove(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let me = member_or_owner(&state, &headers)?;
    state.notes.remove(&me, &id).map_err(bad)?;
    Ok(Json(json!({ "removed": id })))
}
