//! Local API authentication routes. The middleware itself lives in
//! `server.rs` (it needs `AppState`); this module owns the one route that
//! lets an already-authenticated local client rotate the bearer token.

use crate::server::{AppState, util::ApiResult, util::api_error};
use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use serde_json::json;
use std::sync::Arc;

/// Local-only. Registering this on the LAN router would hand any LAN peer
/// the power to rotate the token and lock the owner out of their own Core.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/auth/rotate", post(rotate_token))
        .with_state(state)
}

/// Swaps the local API token for a fresh one and persists it at 0600. The
/// caller must already present the current token (the auth middleware runs
/// before this handler), so only someone with dashboard access can rotate.
/// The old token stops working immediately; the dashboard page picks up the
/// new one on its next reload.
async fn rotate_token(State(state): State<Arc<AppState>>) -> ApiResult<serde_json::Value> {
    let rotated = state
        .auth
        .rotate()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    Ok(Json(json!({
        "rotated": true,
        "token": rotated.as_str(),
        "note": "Old tokens are invalid immediately. Reload the dashboard to pick up the new token."
    })))
}
