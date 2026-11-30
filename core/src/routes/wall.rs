//! The Kit Wall roads (KIT-WALL.md §8, slice W1): the shelf
//! as it stands on this node, and the member's own taking and
//! setting-down of kits.
//!
//! Session-bound, members only, like the planner roads: every
//! handler resolves the member from the accounts access token
//! (the `session_member` pattern) and acts only as that
//! member. The paths are registered auth-exempt in the local
//! router's fail-closed set, like the planner roads: the
//! member token is the credential, checked in every handler.
//! Local listener only.
//!
//! Family accounts are refused at ALL THREE roads, the GET
//! included: the Wall does not stand in the family version —
//! the family version keeps every kit, and there is no shelf
//! to browse or take from (KIT-WALL.md §7's shape, in the
//! Fair's one-check idiom).

use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use crate::wall::kit_json;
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
        .route("/api/v1/wall", get(read_wall))
        .route("/api/v1/wall/install", post(install_kit))
        .route("/api/v1/wall/remove", post(remove_kit))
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
    let member = session_member(state, headers, now()?)?;
    family_gate(state, &member)?;
    Ok(member)
}

/// The family gate, checked before any read or write on every
/// Wall road: a family member has no Wall.
fn family_gate(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_family(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "A family member cannot use the Wall. The family version keeps every kit.",
        ));
    }
    Ok(())
}

fn server_error(error: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

/// A store error shaped for the roads: the unknown-kit
/// sentence is a 404, and every other plain refusal is a 400.
fn store_error(error: String) -> ApiError {
    if error == crate::wall::no_such_kit() {
        api_error(StatusCode::NOT_FOUND, error)
    } else {
        api_error(StatusCode::BAD_REQUEST, error)
    }
}

/// The shelf: every kit in publish order, this member's
/// standing set, and the publish chain's head hash.
async fn read_wall(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let kits = state.wall.kits().map_err(server_error)?;
    let kits: Vec<Value> = kits.iter().map(kit_json).collect();
    let installed = state.wall.installed_for(&member).map_err(server_error)?;
    let index_hash = state.wall.index_hash().map_err(server_error)?;
    Ok(Json(json!({
        "kits": kits,
        "installed": installed,
        "index_hash": index_hash,
    })))
}

#[derive(Deserialize)]
struct KitRequest {
    kit: String,
}

/// Take a kit: the answer is the member's standing set.
async fn install_kit(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<KitRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let installed = state
        .wall
        .install(&member, &request.kit)
        .map_err(store_error)?;
    Ok(Json(json!({ "installed": installed })))
}

/// Set a kit down: the answer is the member's standing set.
async fn remove_kit(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<KitRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let installed = state
        .wall
        .remove(&member, &request.kit)
        .map_err(store_error)?;
    Ok(Json(json!({ "installed": installed })))
}
