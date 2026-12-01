//! The arrangement roads (Modules Plan Wave 1): a member
//! reads and writes their own butterfly layout — the whole
//! file in one write, validated whole by the store, refused
//! whole in plain sentences when any part of it breaks the
//! frame. The parent road for a child's quiet/pins lives with
//! the family roads (`routes::family`), beside the child's
//! pins, because a child's arrangement is the parent's hand.
//!
//! Session-bound, members only, like the planner roads: every
//! handler resolves the member from the accounts access token
//! and acts only as that member. The paths are registered
//! auth-exempt in the local router's fail-closed set, like the
//! planner roads: the member token is the credential, checked
//! in every handler. Local listener only.
//!
//! A family member's own WRITE is refused whole: the family
//! version keeps every kit, and a child's quiet spaces are
//! chosen by the parent (see `crate::arrangement`).

use crate::arrangement::{Arrangement, HangContext, arrangement_json};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/arrangement", get(read_arrangement).post(write_arrangement))
        .route("/api/v1/arrangement/reset", post(reset_arrangement))
        .with_state(state)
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

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn member(state: &AppState, headers: &HeaderMap) -> Result<String, ApiError> {
    session_member(state, headers, now()?)
}

fn bad_request(error: String) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, error)
}

fn server_error(error: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

/// The hang context for a write: the Wall's standing kits,
/// the member's own shelf, and the member's family standing.
pub fn hang_context(state: &AppState, member: &str) -> Result<HangContext, ApiError> {
    let kits = state.wall.kits().map_err(server_error)?;
    let held = state.wall.installed_for(member).map_err(server_error)?;
    Ok(HangContext::from_wall(
        &kits,
        held,
        state.accounts.is_family(member),
    ))
}

/// The member's own arrangement: theirs, or the house set
/// when they have never arranged. A family member may READ
/// their butterfly's arrangement (their parent wrote it).
async fn read_arrangement(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let arrangement = state.arrangement.for_member(&member);
    Ok(Json(json!({ "arrangement": arrangement_json(&arrangement) })))
}

#[derive(Deserialize)]
struct ArrangementRequest {
    arrangement: Arrangement,
}

/// Write the member's whole arrangement in one act. The store
/// validates it whole against the frame and the Wall before
/// anything is saved; a family member's own write is refused
/// before that, in the family sentence.
async fn write_arrangement(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ArrangementRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    if state.accounts.is_family(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            crate::arrangement::FAMILY_WRITE_WORDS,
        ));
    }
    let ctx = hang_context(&state, &member)?;
    let saved = state
        .arrangement
        .set(&member, request.arrangement, &ctx)
        .map_err(bad_request)?;
    Ok(Json(json!({ "arrangement": arrangement_json(&saved) })))
}

/// Reset to the house set: the member's arrangement is put
/// down whole, and the canonical 33 stand again.
async fn reset_arrangement(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    if state.accounts.is_family(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            crate::arrangement::FAMILY_WRITE_WORDS,
        ));
    }
    let reset = state.arrangement.reset(&member).map_err(server_error)?;
    Ok(Json(json!({ "arrangement": arrangement_json(&reset) })))
}
