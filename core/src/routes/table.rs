//! Round Table routes — the commons court (design:
//! `crate::table`). Local listener only, deliberately, like the
//! accounts door, the antechamber, and Talk: there is no
//! `lan_router` here.
//!
//! IDENTITY: every route takes the member from the accounts
//! session — the `Authorization: Bearer` access token, resolved
//! by `crate::accounts` — and the actor is always that member,
//! never a name in the body. A flag names only a Talk message;
//! a vote names only a case and a verdict.
//!
//! EXECUTION: the court's verdicts carry themselves out. The
//! moment a vote decides a case for removal, this module marks
//! the message removed in the Talk store — the words are
//! withheld from Talk listings from then on, and the record
//! itself stays, because the ledger's case holds its snapshot
//! and the world keeps what it judged. No other hand touches
//! the message.
//!
//! These paths are exempt from the node bearer token (see
//! `is_auth_exempt` in `server.rs`) for the same reason the Talk
//! paths are: the member's own access token is the credential,
//! and it is checked in every handler below. The paths are
//! exact — `/api/v1/table` and its three action paths — and
//! anything longer stays behind the dashboard token,
//! fail-closed, so the door relay adds no surface of its own.

use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use crate::table::{Case, Verdict};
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
        .route("/api/v1/table", get(table_state))
        .route("/api/v1/table/seat", post(set_seat))
        .route("/api/v1/table/flag", post(flag_message))
        .route("/api/v1/table/vote", post(cast_vote))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution Talk performs. One vague 401 for every failure,
/// matching the accounts door: these routes must not become an
/// oracle for which tokens or names are real.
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

/// The Table as the asking member sees it: whether they sit,
/// who sits, every case, and the whole public ledger.
async fn table_state(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let store_error = |error: String| api_error(StatusCode::INTERNAL_SERVER_ERROR, error);
    Ok(Json(json!({
        "member": member,
        "seated": state.table.is_seated(&member).map_err(store_error)?,
        "seats": state.table.seats().map_err(store_error)?,
        "cases": state.table.cases().map_err(store_error)?,
        "ledger": state.table.ledger().map_err(store_error)?,
    })))
}

#[derive(Deserialize)]
struct SeatRequest {
    sit: bool,
}

/// Take a seat at the Table, or leave it. Voluntary both ways.
async fn set_seat(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<SeatRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let seats = state
        .table
        .set_seat(&member, request.sit)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(json!({
        "member": member,
        "seated": request.sit,
        "seats": seats,
    })))
}

#[derive(Deserialize)]
struct FlagRequest {
    message_id: u64,
}

/// Bring one Talk message before the Table. The message must
/// exist — the Table judges words that were spoken — and its
/// author and words are snapshotted into the case here, so the
/// case stands even if the words are later removed.
async fn flag_message(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<FlagRequest>,
) -> ApiResult<Case> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let message = state
        .talk_messages
        .message_by_id(request.message_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(|| {
            api_error(
                StatusCode::BAD_REQUEST,
                "No message by that number — the Table judges words that were spoken",
            )
        })?;
    let case = state
        .table
        .flag(message.id, &message.from, &message.body, &member, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(case))
}

#[derive(Deserialize)]
struct VoteRequest {
    case_id: u64,
    verdict: String,
}

/// Speak a verdict on a case. The seat and the authorship
/// rules are refusals of standing, so they are answered before
/// the store is asked (the store enforces them again, where
/// the record lives). A deciding remove verdict is executed
/// here, at once: the Talk record is marked removed.
async fn cast_vote(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<VoteRequest>,
) -> ApiResult<Case> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let verdict = match request.verdict.trim().to_lowercase().as_str() {
        "keep" => Verdict::Keep,
        "remove" => Verdict::Remove,
        _ => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "A verdict is spoken as 'keep' or 'remove'",
            ))
        }
    };
    let case = state
        .table
        .case(request.case_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "No case by that number"))?;
    let seated = state
        .table
        .is_seated(&member)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if !seated {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only the seated may judge — take your seat at the Table first",
        ));
    }
    if case.from == member {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your own words are before the Table — you do not judge them",
        ));
    }
    let outcome = state
        .table
        .vote(request.case_id, &member, verdict, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    if outcome.decided == Some(Verdict::Remove) {
        // The verdict carries itself out: the words are
        // withheld from Talk from this moment, and the record
        // stays — the ledger needs what it judged.
        state
            .talk_messages
            .mark_removed(outcome.case.message_id)
            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    }
    Ok(Json(outcome.case))
}
