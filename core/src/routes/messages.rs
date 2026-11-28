//! Talk routes — direct messages between the world's two members
//! (design: `crate::messages`). Local listener only, deliberately,
//! like the accounts door and the antechamber: there is no
//! `lan_router` here.
//!
//! IDENTITY: every route takes the member from the accounts
//! session — the `Authorization: Bearer` access token, resolved by
//! `crate::accounts` — and the sender is always that member, never
//! a name in the body. A request names only the *recipient*, and
//! the recipient must be a real account (the same check planting
//! makes of the invitee): in the two-member world that leaves
//! exactly one possible recipient, the other member. Listing shows
//! the session member's own conversation and no one else's — there
//! is no way to ask about anyone else.
//!
//! These paths are exempt from the node bearer token (see
//! `is_auth_exempt` in `server.rs`) for the same reason the seeds
//! paths are: the member's own access token is the credential, and
//! it is checked in every handler below. That exemption is also
//! the whole of what the door needed: the relay replays requests
//! against this loopback stack and adds no surface of its own, so
//! Talk rides the door exactly as the antechamber does.
//!
//! The path is `/api/v1/talk`, not `/api/v1/messages`: the bare
//! messages path already belongs to `routes::com` (the trusted-
//! device transport), an older subsystem with its own store.

use crate::messages::DirectMessage;
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/talk", post(send_message))
        .route("/api/v1/talk", get(list_messages))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution `/api/v1/accounts/me` performs. One vague 401 for
/// every failure, matching the accounts door: these routes must
/// not become an oracle for which tokens or names are real.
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

#[derive(Deserialize)]
struct SendRequest {
    to: String,
    body: String,
}

#[derive(Deserialize)]
struct ListParams {
    /// The last message id the reader has seen; the answer is
    /// everything newer. Absent means the whole conversation.
    since: Option<u64>,
}

async fn send_message(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<SendRequest>,
) -> ApiResult<DirectMessage> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let from = session_member(&state, &headers, now)?;
    let to = request.to.trim().to_lowercase();
    // Messages go to members, not to names in the wind: the
    // recipient's account must exist, exactly as planting checks
    // the invitee. With two accounts in the world, the only
    // recipient left standing is the other member.
    let known = state
        .accounts
        .list_accounts()
        .iter()
        .any(|(name, _, _)| name == &to);
    if !known {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!("No account named '{to}' — messages go to members, not to names in the wind"),
        ));
    }
    state
        .talk_messages
        .send(&from, &to, &request.body, now)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn list_messages(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<ListParams>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let messages = state
        .talk_messages
        .list_for(&member, params.since.unwrap_or(0))
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let latest = state
        .talk_messages
        .latest_id()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({
        "member": member,
        "messages": messages,
        "latest": latest,
    })))
}
