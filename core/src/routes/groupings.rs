//! The groupings roads (Modules Plan Wave 2): a member reads
//! and writes their own named groupings — the Play
//! collections, Photos albums, and All-Apps groups that stand
//! as stack cards inside spaces 3, 7, and 30.
//!
//! Session-bound, members only, like the planner roads: every
//! handler resolves the member from the accounts access token
//! and acts only as that member, on that member's own
//! groupings. The paths are registered auth-exempt in the
//! local router's fail-closed set, like the planner roads:
//! the member token is the credential, checked in every
//! handler. Local listener only. Family members hold their
//! own groupings like their own lists (the planner precedent);
//! what stacks on a child's butterfly is the arrangement's
//! business, written by the parent through the family road.

use crate::groupings::{Grouping, grouping_json};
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
        .route("/api/v1/groupings", get(read_groupings))
        .route("/api/v1/groupings/save", post(save_grouping))
        .route("/api/v1/groupings/remove", post(remove_grouping))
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

fn member(state: &AppState, headers: &HeaderMap) -> Result<String, ApiError> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    session_member(state, headers, now)
}

fn answer(groupings: &[Grouping]) -> Value {
    json!({ "groupings": groupings.iter().map(grouping_json).collect::<Vec<_>>() })
}

/// The member's own groupings, in the order they made them.
async fn read_groupings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    Ok(Json(answer(&state.groupings.for_member(&member))))
}

#[derive(Deserialize)]
struct GroupingRequest {
    grouping: Grouping,
}

/// Save one grouping — new, or a standing one replaced whole.
async fn save_grouping(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<GroupingRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let saved = state
        .groupings
        .save_grouping(&member, request.grouping)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(answer(&saved)))
}

#[derive(Deserialize)]
struct RemoveRequest {
    id: String,
}

/// Take one grouping away. Stacks that named it skip its card
/// in words; nothing else moves.
async fn remove_grouping(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<RemoveRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let saved = state
        .groupings
        .remove_grouping(&member, &request.id)
        .map_err(|error| {
            // A grouping that was never made is a 404; every
            // other plain refusal is a 400 (Lane A 500-sweep, 2026-12-03).
            if error == "No grouping by that name stands here." {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })?;
    Ok(Json(answer(&saved)))
}
