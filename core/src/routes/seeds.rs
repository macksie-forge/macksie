//! Seeds routes — the antechamber's HTTP surface (design:
//! `SEEDING.md`). Local listener only, deliberately: there is no
//! `lan_router` here. Seed answers are one member speaking for
//! themselves, and that surface stays on the loopback side until the
//! mesh transport step gives it a wider road.
//!
//! IDENTITY (the §8 seam, closed): every route takes the member from
//! the accounts session — the `Authorization: Bearer` access token,
//! resolved by `crate::accounts` — and names no longer travel in
//! request bodies or paths. Planting names only the *invitee*: the
//! inviter is whoever the session belongs to, so a member can only
//! ever plant as themselves, and the invitee must be a real account
//! (the founder seeds accounts first; then seeds are planted for
//! them). Reading pending seeds, answering, and entry state all act
//! on the session member's own sets — there is no way to ask about
//! anyone else. The store's rules (one open set per invitee,
//! invitee-only answers, answer-once) hold beneath this, as before.
//!
//! These paths are exempt from the node bearer token (see
//! `is_auth_exempt` in `server.rs`) for the same reason the accounts
//! door is: the member's own access token is the credential, and it
//! is checked in every handler below.

use crate::seeds::{AnswerKind, Gift, SeedDraft};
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
        .route("/api/v1/seeds/plant", post(plant_seeds))
        .route("/api/v1/seeds/entry-state", get(entry_state))
        .route("/api/v1/seeds/pending", get(pending_seeds))
        .route("/api/v1/seeds/boards", get(member_boards))
        .route("/api/v1/seeds/{seed_id}/answer", post(answer_seed))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution `/api/v1/accounts/me` performs. One vague 401 for
/// every failure, matching the accounts door: these routes must not
/// become an oracle for which tokens or names are real.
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
struct PlantRequest {
    invitee: String,
    seeds: Vec<SeedDraftRequest>,
}

#[derive(Deserialize)]
struct SeedDraftRequest {
    gift: String,
    declaration: String,
    question: String,
}

#[derive(Deserialize)]
struct AnswerRequest {
    kind: String,
    body: String,
}

fn parse_gift(raw: &str) -> Result<Gift, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "time" => Ok(Gift::Time),
        "talent" => Ok(Gift::Talent),
        "treasure" => Ok(Gift::Treasure),
        other => Err(format!("Unknown gift '{other}'; the gifts are time, talent, treasure")),
    }
}

fn parse_kind(raw: &str) -> Result<AnswerKind, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "text" => Ok(AnswerKind::Text),
        "audio" => Ok(AnswerKind::Audio),
        "video" => Ok(AnswerKind::Video),
        other => Err(format!(
            "Unknown answer kind '{other}'; answers are text, audio, or video"
        )),
    }
}

async fn plant_seeds(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PlantRequest>,
) -> ApiResult<crate::seeds::SeedSet> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let inviter = session_member(&state, &headers, now)?;
    let invitee = request.invitee.trim().to_lowercase();
    // Seeds are planted for accounts, not for names in the wind: the
    // founder seeds the account first, and only then can its inviter
    // plant for it.
    let known = state
        .accounts
        .list_accounts()
        .iter()
        .any(|(name, _, _)| name == &invitee);
    if !known {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!("No account named '{invitee}' — seed the account before planting for it"),
        ));
    }
    let mut drafts = Vec::with_capacity(request.seeds.len());
    for draft in &request.seeds {
        let gift = parse_gift(&draft.gift)
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
        drafts.push(SeedDraft {
            gift,
            declaration: draft.declaration.clone(),
            question: draft.question.clone(),
        });
    }
    state
        .seeds
        .plant(&inviter, &invitee, drafts, now)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn entry_state(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let entry = state
        .seeds
        .entry_state(&member)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    // The placement rides along once it exists (it is written at
    // the third answer, on the completed set): the app speaks the
    // sentence on the "The door opens." beat and lights the first
    // spaces on the butterfly home.
    let placement = match state.seeds.completed_for(&member) {
        Ok(Some(set)) => set.placement,
        _ => None,
    };
    let (answered, total) = match state.seeds.pending_for(&member) {
        Ok(Some(set)) => (set.answered_count(), set.seeds.len()),
        _ => match state.seeds.completed_for(&member) {
            Ok(Some(set)) => (set.answered_count(), set.seeds.len()),
            _ => (0, 0),
        },
    };
    // The first-comment step (Run #10, Lane C) rides beside the
    // entry state, so the joining faces read the whole sequence
    // from the one door they already read: after the third answer
    // the door opens, and for a member whose activation laid the
    // step, `first_comment.required` stands until their first
    // comment posts. A member with no joining record — everyone
    // who joined before this run — reads `required: false` and
    // is never gated by it.
    let first_comment = match state.joining.record_for(&member) {
        Ok(Some(record)) => json!({
            "required": record.first_comment_id.is_none(),
            "done": record.first_comment_id.is_some(),
            "first_comment_id": record.first_comment_id,
        }),
        _ => json!({ "required": false, "done": true, "first_comment_id": null }),
    };
    Ok(Json(json!({
        "member": member,
        "state": entry,
        "answered": answered,
        "total": total,
        "placement": placement,
        "first_comment": first_comment,
    })))
}

async fn pending_seeds(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<crate::seeds::SeedSet> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    match state.seeds.pending_for(&member) {
        Ok(Some(set)) => Ok(Json(set)),
        Ok(None) => Err(api_error(
            StatusCode::NOT_FOUND,
            format!("No open set of seeds waits for {member}"),
        )),
        Err(error) => Err(api_error(StatusCode::INTERNAL_SERVER_ERROR, error)),
    }
}

async fn member_boards(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    match state.seeds.completed_for(&member) {
        Ok(Some(set)) => Ok(Json(json!({ "member": member, "boards": set.boards }))),
        Ok(None) => Ok(Json(json!({ "member": member, "boards": [] }))),
        Err(error) => Err(api_error(StatusCode::INTERNAL_SERVER_ERROR, error)),
    }
}

async fn answer_seed(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(seed_id): Path<String>,
    Json(request): Json<AnswerRequest>,
) -> ApiResult<Value> {
    let kind = parse_kind(&request.kind)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    // The tongue shades the placement's centre; read it at the
    // moment of the answer, as the member then speaks.
    let tongue = state.accounts.tongue(&member).flatten();
    // A kid's answers stay inside the family version
    // (KIDS-MODE.md §1.1): they found family-only boards, never
    // public seed boards — the family answer road founds none.
    let family_only = state.accounts.is_family(&member);
    let answer = |family_only: bool| {
        if family_only {
            state.seeds.answer_family(
                &member,
                &seed_id,
                kind,
                &request.body,
                now,
                tongue.as_deref(),
                &state.plaza,
                &state.device_keys,
            )
        } else {
            state.seeds.answer(
                &member,
                &seed_id,
                kind,
                &request.body,
                now,
                tongue.as_deref(),
                &state.plaza,
                &state.device_keys,
            )
        }
    };
    let outcome = answer(family_only)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(json!({
        "state": outcome.state,
        "answered": outcome.set.answered_count(),
        "total": outcome.set.seeds.len(),
        "boards": outcome.set.boards,
        "set": outcome.set,
    })))
}
