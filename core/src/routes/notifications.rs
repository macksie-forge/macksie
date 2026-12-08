//! Member notification roads + the node's local notification roads.
//! Both live here so the shared paths are registered exactly once:
//! - Member roads: session token (planner pattern); caller's own only,
//!   newest first; cross-owner ids answer the no-oracle 404.
//! - Local roads: node token (verified in-handler now that these paths
//!   are auth-exempt for the member session); scoped to the node's own
//!   identity plus legacy ownerless entries, same response shapes as
//!   before (a JSON array for the list, the notification for read).

use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/notifications", get(list_notifications))
        .route("/api/v1/notifications/{id}/read", post(mark_read))
        .route("/api/v1/notifications/{id}/dismiss", post(dismiss))
        .with_state(state)
}

enum Caller {
    Member(String),
    Local,
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|s| s.to_string())
}

fn resolve(state: &AppState, headers: &HeaderMap) -> Result<Caller, ApiError> {
    let token = bearer(headers)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    // Node token first: it is the node's own credential and never a member session.
    if state.auth.verify_header(Some(&format!("Bearer {token}"))) {
        return Ok(Caller::Local);
    }
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    if let Some((name, _family)) = state.accounts.authenticate_access(&token, now) {
        return Ok(Caller::Member(name));
    }
    Err(api_error(
        StatusCode::UNAUTHORIZED,
        "Name or word not accepted.",
    ))
}

fn server_error(e: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, e)
}
fn not_found(e: String) -> ApiError {
    api_error(StatusCode::NOT_FOUND, e)
}

async fn list_notifications(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    match resolve(&state, &headers)? {
        Caller::Member(member) => {
            let items = state
                .notifications
                .list_for_owner(&member)
                .map_err(server_error)?;
            Ok(Json(json!(items)))
        }
        Caller::Local => {
            let items = state
                .notifications
                .list_local(&state.identity.identity)
                .map_err(server_error)?;
            Ok(Json(json!(items)))
        }
    }
}

async fn mark_read(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    match resolve(&state, &headers)? {
        Caller::Member(member) => {
            let n = state
                .notifications
                .mark_read_for_owner(&id, &member)
                .map_err(not_found)?;
            Ok(Json(json!(n)))
        }
        Caller::Local => {
            let n = state
                .notifications
                .mark_read_local(&id, &state.identity.identity)
                .map_err(not_found)?;
            Ok(Json(json!(n)))
        }
    }
}

async fn dismiss(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    // Dismiss is a member road; the local caller may also dismiss its scoped entries.
    match resolve(&state, &headers)? {
        Caller::Member(member) => {
            state
                .notifications
                .dismiss_for_owner(&id, &member)
                .map_err(not_found)?;
            Ok(Json(json!({ "dismissed": true, "removed": true })))
        }
        Caller::Local => {
            state
                .notifications
                .dismiss_local(&id, &state.identity.identity)
                .map_err(not_found)?;
            Ok(Json(json!({ "dismissed": true, "removed": true })))
        }
    }
}
