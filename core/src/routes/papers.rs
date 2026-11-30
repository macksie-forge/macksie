//! The Papers roads (MEETINGS-AND-WORK.md §4.2, slice W2):
//! private papers with named grants, and agreements signed
//! with two device keys, with the verify road that re-checks a
//! paper's hash and its stored signatures.
//!
//! Every handler resolves the member from the accounts access
//! token (the work roads' `session_member` pattern) and acts
//! only as that member. The paths are registered auth-exempt in
//! the local router's fail-closed set, like the work roads:
//! the member token is the credential, checked in every handler.
//! Local listener only.
//!
//! The honesty line (§4.2): a signature here proves key, text,
//! and time. No road asserts that an agreement is legally
//! enforceable — that is counsel territory.
//!
//! The family gate (§5): business rooms are absent in the
//! family version, so a family account is refused on every road
//! here, in one plain sentence, before anything is read or
//! written.

use crate::houses::house_ref_json;
use crate::papers::{Paper, paper_json, verify_json};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/papers", get(list_papers).post(create_private))
        .route("/api/v1/papers/agreements", post(create_agreement))
        .route("/api/v1/papers/{id}", get(paper_detail))
        .route("/api/v1/papers/{id}/grant", post(grant_paper))
        .route("/api/v1/papers/{id}/revoke-grant", post(revoke_grant))
        .route("/api/v1/papers/{id}/edit", post(edit_paper))
        .route("/api/v1/papers/{id}/sign", post(sign_paper))
        .route("/api/v1/papers/{id}/verify", get(verify_paper))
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

fn no_such_paper() -> ApiError {
    api_error(StatusCode::NOT_FOUND, "No such paper.")
}

/// A paper as the roads show it, from one reader's seat, with
/// the house it rests under carried as its id and name (W3,
/// §4.5) — the store's view names the id; the name over the
/// door is resolved here, where the houses store stands.
fn paper_view(state: &AppState, paper: &Paper, reader: &str, now: u64) -> Value {
    let mut view = paper_json(paper, reader, now);
    if let Some(house_id) = &paper.house {
        view["house"] = match state.houses.house(house_id) {
            Ok(Some(house)) => house_ref_json(&house),
            _ => json!({ "id": house_id, "name": Value::Null }),
        };
    }
    view
}

/// A store error from a housed creation: the house's
/// no-oracle sentence is a 404, the rest follow `store_error`.
fn housed_error(error: String) -> ApiError {
    if error == "No such house." {
        api_error(StatusCode::NOT_FOUND, error)
    } else {
        store_error(error)
    }
}

/// A store error shaped for the roads: the no-oracle sentence
/// is a 404, the family sentence is a 403 (the gate below
/// answers it first; this keeps the two in step), and every
/// other plain refusal is a 400.
fn store_error(error: String) -> ApiError {
    if error == "No such paper." {
        no_such_paper()
    } else if error == crate::papers::FAMILY_WORDS {
        api_error(StatusCode::FORBIDDEN, error)
    } else {
        bad_request(error)
    }
}

/// The family gate, checked before any read or write: a family
/// account has no Papers (§5).
fn family_gate(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_family(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            crate::papers::FAMILY_WORDS,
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
    /// The house this paper rests under, when it rests under
    /// one (W3): the house's id. Only its owner and hands may
    /// rest a paper in its drawer.
    #[serde(default)]
    house: Option<String>,
    title: String,
    #[serde(default)]
    text: String,
}

async fn create_private(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let paper = match &request.house {
        Some(house_id) => state
            .papers
            .create_private_housed(
                &state.accounts,
                &state.houses,
                &member,
                house_id,
                &request.title,
                &request.text,
                now,
            )
            .map_err(housed_error)?,
        None => state
            .papers
            .create_private(&state.accounts, &member, &request.title, &request.text, now)
            .map_err(store_error)?,
    };
    Ok(Json(paper_view(&state, &paper, &member, now)))
}

/// The caller's Papers: their own papers, papers under a live
/// grant to them (marked as granted), and agreements they are
/// party to.
async fn list_papers(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    // ?house=<id> lists one house's drawer (W3): the papers
    // that rest under the house's name, read by its owner and
    // hands only — anyone else gets the no-oracle answer.
    if let Some(house_id) = query.get("house") {
        let papers = state
            .papers
            .list_for_house(&state.accounts, &state.houses, &member, house_id, now)
            .map_err(housed_error)?;
        let papers: Vec<Value> = papers
            .iter()
            .map(|paper| paper_view(&state, paper, &member, now))
            .collect();
        return Ok(Json(json!({ "papers": papers })));
    }
    let papers = state
        .papers
        .list_for_caller(&state.accounts, &member, now)
        .map_err(store_error)?;
    let papers: Vec<Value> = papers
        .iter()
        .map(|paper| paper_view(&state, paper, &member, now))
        .collect();
    Ok(Json(json!({ "papers": papers })))
}

async fn paper_detail(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let paper = match state
        .papers
        .paper_for_caller(&state.accounts, &id, &member, now)
        .map_err(server_error)?
    {
        Some(paper) => Some(paper),
        None => state
            .papers
            .house_paper_for_member(&state.accounts, &state.houses, &id, &member, now)
            .map_err(server_error)?,
    }
    .ok_or_else(no_such_paper)?;
    Ok(Json(paper_view(&state, &paper, &member, now)))
}

#[derive(Deserialize)]
struct GrantRequest {
    member: String,
    days: u64,
}

async fn grant_paper(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<GrantRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let paper = state
        .papers
        .grant(
            &state.accounts,
            &id,
            &member,
            &request.member,
            request.days,
            now,
        )
        .map_err(store_error)?;
    Ok(Json(paper_view(&state, &paper, &member, now)))
}

#[derive(Deserialize)]
struct RevokeGrantRequest {
    member: String,
}

async fn revoke_grant(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<RevokeGrantRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let paper = state
        .papers
        .revoke_grant(&state.accounts, &id, &member, &request.member, now)
        .map_err(store_error)?;
    Ok(Json(paper_view(&state, &paper, &member, now)))
}

#[derive(Deserialize)]
struct EditRequest {
    text: String,
}

async fn edit_paper(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<EditRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let paper = state
        .papers
        .edit(&state.accounts, &id, &member, &request.text, now)
        .map_err(store_error)?;
    Ok(Json(paper_view(&state, &paper, &member, now)))
}

#[derive(Deserialize)]
struct AgreementRequest {
    /// The house this agreement rests under, when it rests
    /// under one (W3): the house's id.
    #[serde(default)]
    house: Option<String>,
    other: String,
    title: String,
    #[serde(default)]
    text: String,
}

async fn create_agreement(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AgreementRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let paper = match &request.house {
        Some(house_id) => state
            .papers
            .create_agreement_housed(
                &state.accounts,
                &state.houses,
                &member,
                house_id,
                &request.other,
                &request.title,
                &request.text,
                now,
            )
            .map_err(housed_error)?,
        None => state
            .papers
            .create_agreement(
                &state.accounts,
                &member,
                &request.other,
                &request.title,
                &request.text,
                now,
            )
            .map_err(store_error)?,
    };
    Ok(Json(paper_view(&state, &paper, &member, now)))
}

#[derive(Deserialize)]
struct SignRequest {
    pubkey: String,
    signature: String,
}

async fn sign_paper(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<SignRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let paper = state
        .papers
        .sign(
            &state.accounts,
            &id,
            &member,
            &request.pubkey,
            &request.signature,
            now,
        )
        .map_err(store_error)?;
    Ok(Json(paper_view(&state, &paper, &member, now)))
}

/// The verify road: for the agreement's two parties only —
/// everyone else gets the no-oracle answer. The answer carries
/// the stored hash, whether the stored words still hash to it,
/// and each stored signature's standing under its stored key.
async fn verify_paper(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let report = state
        .papers
        .verify(&state.accounts, &id, &member, now)
        .map_err(server_error)?
        .ok_or_else(no_such_paper)?;
    Ok(Json(verify_json(&report)))
}
