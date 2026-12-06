//! Call routes — invitations, answers, and signaling envelopes
//! between the world's two members (design: `crate::calls`).
//! Local listener only, like Talk: there is no `lan_router` here.
//!
//! IDENTITY: every route takes the member from the accounts
//! session — the `Authorization: Bearer` access token, resolved
//! by `crate::accounts` — and the caller/sender is always that
//! member, never a name in the body. A request names only the
//! *other* member (as the invitation's recipient) or the call it
//! acts on, and the store enforces that only a call's two parties
//! can touch it.
//!
//! These paths are exempt from the node bearer <redacted> (see
//! `is_auth_exempt` in `server.rs`) for the same reason Talk's
//! are: the member's own access token is the credential, checked
//! in every handler below, and the door relay adds no surface of
//! its own.
//!
//! The paths live under `/api/v1/talk/call…` on purpose: a call
//! is a Talk act, and the bare `/api/v1/talk` path stays the
//! messages'. Each call path is its own exact allowlist entry —
//! `/api/v1/talk/call` (invite + list), `/respond`, `/signal`
//! (send + list), `/ice` (fresh relay credentials).
//!
//! WAKES: an invitation knocks on the callee's wake topic with
//! the payload `call:<id>` (see `crate::wake`), and an answer or
//! an ending knocks back — content-free, as every wake is: the
//! call itself waits in the Core, and the phone comes to fetch
//! it with its session. A wake failure never fails a call act.

use crate::calls::{CallKind, IceServer, SignalEvent};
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
        .route("/api/v1/talk/call", post(invite))
        .route("/api/v1/talk/call", get(list_calls))
        .route("/api/v1/talk/call/respond", post(respond))
        .route("/api/v1/talk/call/signal", post(send_signal))
        .route("/api/v1/talk/call/signal", get(list_signal))
        .route("/api/v1/talk/call/ice", get(fresh_ice))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution Talk performs. One vague 401 for every failure:
/// these routes must not become an oracle for which tokens or
/// names are real.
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

/// Knock on a member's wake topic about a call. Spawned and
/// forgotten, exactly like Talk's wake: a dead wake server slows
/// nothing and fails nothing — the call waits in the Core.
fn knock(state: &AppState, member: &str, call_id: u64) {
    if !state.wake.enabled() {
        return;
    }
    let Some(secret) = state.accounts.wake_secret(member) else {
        return;
    };
    let wake = state.wake.clone();
    let http = state.http.clone();
    let topic = crate::wake::topic_for_secret(&secret);
    tokio::spawn(async move {
        wake.publish_payload(&http, &topic, &crate::wake::call_payload(call_id))
            .await;
    });
}

fn ice_for(state: &AppState, member: &str, now: u64) -> Option<IceServer> {
    state.turn.as_ref().map(|turn| turn.issue(member, now))
}

#[derive(Deserialize)]
struct InviteRequest {
    to: String,
    /// "voice" or "video".
    kind: String,
}

async fn invite(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<InviteRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let from = session_member(&state, &headers, now)?;
    let to = request.to.trim().to_lowercase();
    // Calls go to members, not to names in the wind: the
    // recipient's account must exist, exactly as Talk checks.
    let known = state
        .accounts
        .list_accounts()
        .iter()
        .any(|(name, _, _)| name == &to);
    if !known {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "That name is not a member of this house.",
        ));
    }
    let kind = match request.kind.trim().to_lowercase().as_str() {
        "voice" => CallKind::Voice,
        "video" => CallKind::Video,
        _ => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "A call is voice or video.",
            ));
        }
    };
    let call = state
        .calls
        .invite(&from, &to, kind, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    knock(&state, &to, call.id);
    let ice = ice_for(&state, &from, now);
    Ok(Json(json!({ "call": call, "ice": ice })))
}

#[derive(Deserialize)]
struct ListParams {
    /// The last id the reader has seen; the answer is everything
    /// newer — plus, for calls, any invitation ringing for the
    /// reader right now, whatever the cursor says.
    since: Option<u64>,
}

async fn list_calls(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<ListParams>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let calls = state
        .calls
        .list_for(&member, params.since.unwrap_or(0), now)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({
        "member": member,
        "calls": calls,
        // The member's own phone standing (Run #14): state and
        // last four only — never the full number.
        "phone": crate::phone::talk_phone_json(&state.accounts, &member, state.phone_provider.switched_on()),
    })))
}

#[derive(Deserialize)]
struct RespondRequest {
    call_id: u64,
    /// "accept", "decline", or "hangup".
    action: String,
}

async fn respond(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<RespondRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let action = request.action.trim().to_lowercase();
    let call = state
        .calls
        .transition(&member, request.call_id, &action, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    // The other side hears about it at once: an answer starts
    // the caller's media, an ending stops the ringing.
    let other = if member == call.from {
        call.to.clone()
    } else {
        call.from.clone()
    };
    knock(&state, &other, call.id);
    // An answer carries the callee's fresh relay credentials —
    // the caller's pair rode with the invitation.
    let ice = if action == "accept" {
        ice_for(&state, &member, now)
    } else {
        None
    };
    Ok(Json(json!({ "call": call, "ice": ice })))
}

#[derive(Deserialize)]
struct SignalRequest {
    call_id: u64,
    /// "offer", "answer", or "ice".
    kind: String,
    /// The envelope itself: an SDP block or one ICE candidate,
    /// as an opaque string the Core never reads.
    payload: String,
}

async fn send_signal(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<SignalRequest>,
) -> ApiResult<SignalEvent> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let from = session_member(&state, &headers, now)?;
    let event = state
        .calls
        .signal(
            &from,
            request.call_id,
            request.kind.trim().to_lowercase().as_str(),
            &request.payload,
            now,
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(event))
}

async fn list_signal(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<ListParams>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let events = state
        .calls
        .signal_for(&member, params.since.unwrap_or(0))
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({ "member": member, "events": events })))
}

/// Fresh relay credentials for the session member — the ICE
/// restart path, and the way a phone that was asleep when it
/// answered re-arms its relay pair mid-call.
async fn fresh_ice(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    match ice_for(&state, &member, now) {
        Some(ice) => Ok(Json(json!({ "ice": ice }))),
        None => Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "This house has no relay set. Calls travel direct.",
        )),
    }
}
