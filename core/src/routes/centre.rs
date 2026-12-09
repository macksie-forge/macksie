//! The Centre's roads (space 33, Heaven and Hell) — the Dark
//! Side room's face and the public ledger's own road. The
//! judgements themselves are the Round Table's (see
//! `crate::table` and `routes::table`): the Centre is where
//! they land. Cleared words stand back in the open, stamped
//! weighed-and-cleared on their case; cast words stand here.
//!
//! THE GATES are the shipped ones, read on every road, every
//! time — the same gate Ivy's adult clips stand behind (see
//! `routes::ivy`'s `adult_ok`), never widened:
//!
//! - a family/kid-class account, or a linked child account,
//!   is hard-blocked: the room answers them exactly as a room
//!   that does not exist answers — same status, same words —
//!   whatever their preferences say;
//! - an adult who has not lifted the veil in their Sanctuary
//!   feed preferences finds the room DARK (the default): the
//!   road answers, and names nothing that stands inside;
//! - only an opted-in adult finds the room lit.
//!
//! Targeted harassment is still moderated even here: a lit
//! member may flag what stands in this room, and the flag
//! opens a case at the Table like any other words — a remove
//! verdict on that case takes the item out of this room too,
//! and an illegality verdict takes it out of the world (see
//! `routes::table`).
//!
//! These paths are exempt from the node bearer <redacted> (see
//! `is_auth_exempt` in `server.rs`) for the same reason the
//! Table's are: the member's own access token is the
//! credential, and it is checked in every handler below.
//! Local listener only, like the Table's — no `lan_router`.

use crate::darkside::DarkKind;
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use crate::table::IvyRef;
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
        .route("/api/v1/centre/dark", get(dark_room))
        .route("/api/v1/centre/dark/flag", post(flag_dark_item))
        .route("/api/v1/centre/ledger", get(public_ledger))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution the Table performs. One vague 401 for every
/// failure, so these routes are no oracle for which tokens
/// or names are real.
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

/// The freeze sentence, the same words as on the Table's
/// roads: a frozen account may read, and may appeal — but
/// may not speak, and flagging is speaking.
const FROZEN_WORDS: &str = "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table — the members who review safety cases — has reviewed it.";

fn require_unfrozen(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_frozen(member) {
        return Err(api_error(StatusCode::FORBIDDEN, FROZEN_WORDS));
    }
    Ok(())
}

/// Where a member stands at the Dark Side's gate.
enum DarkGate {
    /// A child, by either road the house knows childhood:
    /// the family/kid class on the account, or a living link
    /// to a parent. Hard-blocked, always.
    Child,
    /// An adult who has not lifted the veil: the room is
    /// dark, by the default and by their own standing word.
    Dark,
    /// An adult whose own preference lifts the veil.
    Lit,
}

/// Read the gate for this member, fresh, from the shipped
/// pieces: the accounts store's family class and family
/// links (the child's two shapes), and the Sanctuary feed
/// preferences' adult veil — exactly the gate `routes::ivy`
/// reads for adult clips, with the family class added, as
/// the Dark Side is a room and not a feed.
fn dark_gate(state: &AppState, member: &str) -> DarkGate {
    if state.accounts.is_family(member)
        || !crate::friends::linked_parents_of(&state.accounts, member).is_empty()
    {
        return DarkGate::Child;
    }
    match state.sanctuary.feed_preferences() {
        Ok(preferences) if !preferences.hide_adult_content => DarkGate::Lit,
        _ => DarkGate::Dark,
    }
}

/// The answer a room that does not exist gives — spoken to a
/// child at this gate, and to anyone reaching for an item
/// that does not stand, so the road is no oracle for what
/// stands behind the gate or in the room.
fn no_room() -> ApiError {
    api_error(StatusCode::NOT_FOUND, "No room by that name.")
}

/// The Dark Side room as the asking member may stand in it.
/// A child is answered as if the room were not; an adult who
/// has not opted in finds it dark and nameless inside; an
/// opted-in adult reads what stands there, every item
/// wearing its red mark.
async fn dark_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    match dark_gate(&state, &member) {
        DarkGate::Child => Err(no_room()),
        DarkGate::Dark => Ok(Json(json!({
            "standing": "dark",
            "line": "The Dark Side stands behind the gate. It is dark until you lift the veil on adult content in your Sanctuary preferences — and it is never open to a child.",
            "items": [],
        }))),
        DarkGate::Lit => {
            let items = state
                .darkside
                .standing()
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
            Ok(Json(json!({
                "standing": "lit",
                "line": "The Dark Side: what the Table weighed, would not keep in the open, and would not destroy. Everything here is marked red. Harassment is still moderated here — flag what targets a member and the Table will weigh it again.",
                "items": items,
            })))
        }
    }
}

#[derive(Deserialize)]
struct FlagDarkRequest {
    item_id: u64,
}

/// Flag what stands in the Dark Side: the harassment road
/// that runs even here. The flag opens a case at the Table
/// on the item's own words — a Talk case on the message, an
/// Ivy case on the clip or comment — and the answer carries
/// the case. Only a lit member can flag (they alone can see
/// what they flag); everyone else is answered as if neither
/// room nor item existed, in the same words.
async fn flag_dark_item(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<FlagDarkRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    if !matches!(dark_gate(&state, &member), DarkGate::Lit) {
        return Err(no_room());
    }
    require_unfrozen(&state, &member)?;
    let item = state
        .darkside
        .item(request.item_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(no_room)?;
    let store_error = |error: String| api_error(StatusCode::BAD_REQUEST, error);
    let case = match item.kind {
        DarkKind::Talk => {
            let message_id: u64 = item.source_id.parse().map_err(|_| no_room())?;
            // A case already standing on these words is the
            // whole answer, as on the flag road itself.
            let open = state
                .table
                .cases()
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
                .into_iter()
                .find(|case| {
                    case.message_id == message_id
                        && case.status == crate::table::CaseStatus::Open
                });
            match open {
                Some(case) => case,
                None => state
                    .table
                    .flag(message_id, &item.author, &item.body, &member, now)
                    .map_err(store_error)?,
            }
        }
        DarkKind::IvyClip | DarkKind::IvyComment => {
            let (video_id, comment_id) = match item.kind {
                DarkKind::IvyClip => (item.source_id.clone(), None),
                _ => {
                    // A comment item's source names the comment;
                    // its clip is read from the Ivy store.
                    let comment = state
                        .ivy
                        .comment_by_id(&item.source_id)
                        .map_err(|error| {
                            api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
                        })?
                        .ok_or_else(no_room)?;
                    (comment.video_id, Some(item.source_id.clone()))
                }
            };
            state
                .table
                .flag_ivy(
                    IvyRef {
                        video_id,
                        comment_id,
                    },
                    &item.author,
                    &item.body,
                    now,
                )
                .map_err(store_error)?
        }
    };
    Ok(Json(json!({ "case": case })))
}

/// The public ledger: every case opened and every verdict
/// decided at the Table, in the order the world's judgement
/// happened — who, what, when, and the verdict spoken. Any
/// member reads the whole of it; that is what public means.
async fn public_ledger(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let _member = session_member(&state, &headers, now)?;
    let ledger = state
        .table
        .ledger()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({ "ledger": ledger })))
}
