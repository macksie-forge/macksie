//! Seeds routes — the antechamber's HTTP surface (design:
//! `SEEDING.md`). Local listener only, deliberately: there is no
//! `lan_router` here. Seed answers are one member speaking for
//! themselves, and until the accounts session layer can prove who is
//! asking, that surface stays on the loopback side where the node's
//! own bearer token gates it.
//!
//! DEV-STAGE IDENTITY: `inviter`, `invitee`, and `member` arrive in
//! request bodies and paths because the accounts/session endpoints are
//! landing on a sibling branch. When they arrive, the member must be
//! taken from the session and planting must require the inviter's own
//! session; the store's rules (one open set per invitee, invitee-only
//! answers, answer-once) already hold regardless.

use crate::seeds::{AnswerKind, Gift, SeedDraft};
use crate::server::AppState;
use crate::server::util::{ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/seeds/plant", post(plant_seeds))
        .route("/api/v1/seeds/entry-state/{member}", get(entry_state))
        .route("/api/v1/seeds/pending/{member}", get(pending_seeds))
        .route("/api/v1/seeds/boards/{member}", get(member_boards))
        .route("/api/v1/seeds/{seed_id}/answer", post(answer_seed))
        .with_state(state)
}

#[derive(Deserialize)]
struct PlantRequest {
    inviter: String,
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
    member: String,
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
    Json(request): Json<PlantRequest>,
) -> ApiResult<crate::seeds::SeedSet> {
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
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .seeds
        .plant(&request.inviter, &request.invitee, drafts, now)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn entry_state(
    State(state): State<Arc<AppState>>,
    Path(member): Path<String>,
) -> ApiResult<Value> {
    let entry = state
        .seeds
        .entry_state(&member)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (answered, total) = match state.seeds.pending_for(&member) {
        Ok(Some(set)) => (set.answered_count(), set.seeds.len()),
        _ => match state.seeds.completed_for(&member) {
            Ok(Some(set)) => (set.answered_count(), set.seeds.len()),
            _ => (0, 0),
        },
    };
    Ok(Json(json!({
        "member": member,
        "state": entry,
        "answered": answered,
        "total": total,
    })))
}

async fn pending_seeds(
    State(state): State<Arc<AppState>>,
    Path(member): Path<String>,
) -> ApiResult<crate::seeds::SeedSet> {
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
    Path(member): Path<String>,
) -> ApiResult<Value> {
    match state.seeds.completed_for(&member) {
        Ok(Some(set)) => Ok(Json(json!({ "member": member, "boards": set.boards }))),
        Ok(None) => Ok(Json(json!({ "member": member, "boards": [] }))),
        Err(error) => Err(api_error(StatusCode::INTERNAL_SERVER_ERROR, error)),
    }
}

async fn answer_seed(
    State(state): State<Arc<AppState>>,
    Path(seed_id): Path<String>,
    Json(request): Json<AnswerRequest>,
) -> ApiResult<Value> {
    let kind = parse_kind(&request.kind)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let outcome = state
        .seeds
        .answer(
            &request.member,
            &seed_id,
            kind,
            &request.body,
            now,
            &state.plaza,
            &state.device_keys,
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(json!({
        "state": outcome.state,
        "answered": outcome.set.answered_count(),
        "total": outcome.set.seeds.len(),
        "boards": outcome.set.boards,
        "set": outcome.set,
    })))
}
