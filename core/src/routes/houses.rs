//! The Houses roads (MEETINGS-AND-WORK.md §4.5, slice W3): a
//! member founds a named house, names its hands, and opens its
//! morning room. The house's other furniture stands in its own
//! rooms — the Board section on the work roads, the Papers
//! drawer on the papers roads, the money face on the ledger
//! roads — all carrying the house's name from this store.
//!
//! Every handler resolves the member from the accounts access
//! token (the work roads' `session_member` pattern) and acts
//! only as that member. The paths are registered auth-exempt in
//! the local router's fail-closed set, like the work roads:
//! the member token is the credential, checked in every handler.
//! Local listener only.
//!
//! The family gate (§5): business rooms are absent in the
//! family version, so a family account is refused on every road
//! here, in one plain sentence, before anything is read or
//! written.

use crate::houses::house_json;
use crate::meetings::door_json;
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/houses", get(list_houses).post(create_house))
        .route("/api/v1/houses/{id}", get(house_detail))
        .route("/api/v1/houses/{id}/hands", post(set_hand))
        .route("/api/v1/houses/{id}/room", post(house_room))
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

fn bad_request(error: String) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, error)
}

fn server_error(error: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

fn no_such_house() -> ApiError {
    api_error(StatusCode::NOT_FOUND, "No such house.")
}

/// A store error shaped for the roads: the no-oracle sentence
/// is a 404, the family sentence is a 403 (the gate below
/// answers it first; this keeps the two in step), and every
/// other plain refusal is a 400.
fn store_error(error: String) -> ApiError {
    if error == "No such house." {
        no_such_house()
    } else if error == crate::houses::FAMILY_WORDS {
        api_error(StatusCode::FORBIDDEN, error)
    } else {
        bad_request(error)
    }
}

/// The family gate, checked before any read or write: a family
/// account holds no house (§5).
fn family_gate(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_family(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            crate::houses::FAMILY_WORDS,
        ));
    }
    Ok(())
}

fn member(state: &AppState, headers: &HeaderMap) -> Result<(String, u64), ApiError> {
    let now = now()?;
    let member = session_member(state, headers, now)?;
    family_gate(state, &member)?;
    Ok((member, now))
}

#[derive(Deserialize)]
struct CreateRequest {
    name: String,
}

async fn create_house(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let house = state
        .houses
        .create_house(&state.accounts, &member, &request.name, now)
        .map_err(store_error)?;
    Ok(Json(house_json(&house)))
}

/// The houses the caller owns or is a hand in.
async fn list_houses(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let houses = state.houses.houses_for(&member).map_err(server_error)?;
    let houses: Vec<Value> = houses.iter().map(house_json).collect();
    Ok(Json(json!({ "houses": houses })))
}

/// One house, for its owner and hands only. Everyone else gets
/// the no-oracle answer.
async fn house_detail(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let house = state
        .houses
        .house_for_member(&id, &member)
        .map_err(server_error)?
        .ok_or_else(no_such_house)?;
    Ok(Json(house_json(&house)))
}

#[derive(Deserialize)]
struct HandRequest {
    member: String,
    action: String,
}

/// Name a hand, or let one go: the owner only.
async fn set_hand(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<HandRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let house = state
        .houses
        .set_hand(
            &state.accounts,
            &id,
            &member,
            &request.member,
            &request.action,
            now,
        )
        .map_err(store_error)?;
    Ok(Json(house_json(&house)))
}

/// The house's morning room (§4.5): the owner or a hand calls,
/// and the house's ONE persistent meeting room stands up if
/// none stands — the owner as its host, the owner and hands as
/// its members. Later calls answer the standing room. The
/// answer is the room's door, as the meetings roads show it;
/// who is present is the SFU's count when a pipe is lit, and
/// null when none is — never a faked figure.
async fn house_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let house = state
        .houses
        .house_for_member(&id, &member)
        .map_err(server_error)?
        .ok_or_else(no_such_house)?;
    let room = state
        .meetings
        .create_house_room(
            &state.accounts,
            &house.owner,
            &house.hands,
            &house.id,
            &house.name,
            now,
        )
        .map_err(bad_request)?;
    let present = match state.livekit.as_ref() {
        Some(pipe) => pipe
            .list_participants(&room.id, now)
            .await
            .ok()
            .map(|list| list.len()),
        None => None,
    };
    Ok(Json(door_json(&room, present)))
}
