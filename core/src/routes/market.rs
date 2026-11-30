//! The Fair's storage roads (COMPUTE-AND-STORAGE-MARKET.md
//! §4, Slice S1): offers, contracts, settlement records, the
//! exit ceremony, and the node-to-node proof challenge.
//!
//! The member roads resolve the member from the accounts
//! access token (the planner/ledger roads' `session_member`
//! pattern) and act only as that member. Their paths are
//! registered auth-exempt in the local router's fail-closed
//! set, exactly: the member token is the credential, checked
//! in every handler. Local listener only.
//!
//! The challenge road is node-to-node: it carries the backup
//! holder's pairing token (`X-Backup-Token`), the same
//! credential the gift holder services authenticate with, and
//! it answers ONLY a hash, never bytes (§2.3).
//!
//! Family accounts are refused at every member road with the
//! family sentence, before any read or write: the Fair is
//! absent in the family version.
//!
//! NO MONEY MOVES on the settle road (canon update
//! 2026-11-29): it records the settlement fact — amount as
//! written, payment hash, proof rate — into the contract and
//! the Ledger face's reading. The record is the truth; no
//! payment is made or claimed by it.

use crate::market::{contract_json, offer_json};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    routing::{delete, get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/api/v1/market/storage/offers",
            get(board).post(publish_offer),
        )
        .route(
            "/api/v1/market/storage/offers/mine",
            delete(remove_my_offer),
        )
        .route("/api/v1/market/storage/contracts", post(propose_contract))
        .route(
            "/api/v1/market/storage/contracts/mine",
            get(contracts_mine),
        )
        .route(
            "/api/v1/market/storage/contracts/{id}/accept",
            post(accept_contract),
        )
        .route(
            "/api/v1/market/storage/contracts/{id}/decline",
            post(decline_contract),
        )
        .route(
            "/api/v1/market/storage/contracts/{id}/envelope",
            post(register_envelope),
        )
        .route(
            "/api/v1/market/storage/contracts/{id}/settle",
            post(settle_contract),
        )
        .route(
            "/api/v1/market/storage/contracts/{id}/close",
            post(close_contract),
        )
        .route("/api/v1/market/storage/challenge", post(challenge))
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

/// A store error shaped for the roads: the no-such sentences
/// are 404s, the family sentence is a 403, and every other
/// plain refusal is a 400.
fn store_error(error: String) -> ApiError {
    if error == crate::market::no_such_contract() || error == crate::market::no_such_offer() {
        api_error(StatusCode::NOT_FOUND, error)
    } else if error == crate::market::FAMILY_WORDS {
        api_error(StatusCode::FORBIDDEN, error)
    } else {
        bad_request(error)
    }
}

/// The family gate, checked before any read or write: a
/// family account has no Fair.
fn family_gate(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_family(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            crate::market::FAMILY_WORDS,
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
struct OfferRequest {
    gib_offered: f64,
    price: String,
    trickle_gib_day: f64,
    #[serde(default)]
    min_months: u64,
}

/// Publish (or replace) my node's standing offer.
async fn publish_offer(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<OfferRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let offer = state
        .market
        .publish_offer(
            &state.accounts,
            &member,
            request.gib_offered,
            &request.price,
            request.trickle_gib_day,
            request.min_months,
            now,
        )
        .map_err(store_error)?;
    let board = state.market.board().map_err(server_error)?;
    let (free, record) = board
        .iter()
        .find(|(standing, _, _)| standing.member == member)
        .map(|(_, free, record)| (*free, record.clone()))
        .unwrap_or((offer.gib_free, crate::market::HoldingRecord {
            months_held: 0,
            proofs_answered: 0,
            proofs_missed: 0,
        }));
    Ok(Json(offer_json(&offer, free, &record)))
}

/// Remove my node's standing offer.
async fn remove_my_offer(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    state
        .market
        .remove_my_offer(&state.accounts, &member)
        .map_err(store_error)?;
    Ok(Json(json!({ "removed": true })))
}

/// The board: every standing offer, chronological, with the
/// witnessed holding counts attached.
async fn board(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let (_member, _now) = member(&state, &headers)?;
    let board = state.market.board().map_err(server_error)?;
    let offers: Vec<Value> = board
        .iter()
        .map(|(offer, free, record)| offer_json(offer, *free, record))
        .collect();
    Ok(Json(json!({ "offers": offers })))
}

#[derive(Deserialize)]
struct ProposeRequest {
    holder: String,
    gib: f64,
    months: u64,
    trickle_gib_day: f64,
    #[serde(default)]
    envelope_id: Option<String>,
    #[serde(default)]
    replaces_id: Option<String>,
}

/// Propose a contract to a holder on the board.
async fn propose_contract(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ProposeRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let contract = state
        .market
        .propose_contract(
            &state.accounts,
            &member,
            &request.holder,
            request.gib,
            request.months,
            request.trickle_gib_day,
            request.envelope_id.as_deref(),
            request.replaces_id.as_deref(),
            now,
        )
        .map_err(store_error)?;
    Ok(Json(contract_json(&contract)))
}

/// Set the holder shelf's quota + ceremony flag for a
/// contract on THIS node, when this Core holds the shelf.
fn sync_holder_shelf(state: &AppState, contract: &crate::market::StorageContract) {
    if let Some(dir) = state.market.state_dir() {
        let expedited = contract.state == crate::market::ContractState::Settling;
        let _ = crate::member_backup::set_market_quota(
            Some(&dir),
            &contract.id,
            crate::market::contract_quota_bytes(contract),
            expedited,
        );
    }
}

/// The holder accepts a proposed contract.
async fn accept_contract(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let contract = state
        .market
        .accept_contract(&state.accounts, &member, &id, now)
        .map_err(store_error)?;
    sync_holder_shelf(&state, &contract);
    Ok(Json(contract_json(&contract)))
}

/// The holder declines a proposed contract.
async fn decline_contract(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let contract = state
        .market
        .decline_contract(&state.accounts, &member, &id, now)
        .map_err(store_error)?;
    Ok(Json(contract_json(&contract)))
}

/// My contracts, both sides, with proof rates.
async fn contracts_mine(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let mine = state
        .market
        .contracts_mine(&state.accounts, &member)
        .map_err(store_error)?;
    let contracts: Vec<Value> = mine.iter().map(contract_json).collect();
    Ok(Json(json!({ "contracts": contracts })))
}

#[derive(Deserialize)]
struct EnvelopeRequest {
    envelope_id: String,
    #[serde(default)]
    chunk_hashes: Vec<String>,
}

/// Register my envelope's index (package id + sealed chunk
/// hashes) on my contract — size and hash only ever.
async fn register_envelope(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<EnvelopeRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let contract = state
        .market
        .register_envelope(
            &state.accounts,
            &member,
            &id,
            &request.envelope_id,
            request.chunk_hashes,
            now,
        )
        .map_err(store_error)?;
    Ok(Json(contract_json(&contract)))
}

#[derive(Deserialize)]
struct SettleRequest {
    amount: String,
    payment_hash: String,
}

/// Record a month's settlement into the contract and the
/// Ledger face's reading. NO MONEY MOVES: the amount as
/// written and the payment hash (the receipt) are recorded,
/// with the month's proof rate read from the proof record.
async fn settle_contract(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<SettleRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let contract = state
        .market
        .settle(
            &state.accounts,
            &member,
            &id,
            &request.amount,
            &request.payment_hash,
            now,
        )
        .map_err(store_error)?;
    Ok(Json(contract_json(&contract)))
}

/// End a contract at term, or begin the §2.5 exit ceremony.
async fn close_contract(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let contract = state
        .market
        .close(&state.accounts, &member, &id, now)
        .map_err(store_error)?;
    // During the ceremony window the holder's intake for this
    // contract honours the expedited exit trickle.
    sync_holder_shelf(&state, &contract);
    Ok(Json(contract_json(&contract)))
}

#[derive(Deserialize)]
struct ChallengeRequest {
    contract: String,
    chunk_index: u64,
    nonce: String,
}

/// The node-to-node proof road (§2.3): a buyer's Core asks
/// for H(chunk ‖ nonce) for one sealed chunk of a contract.
/// Authenticated by the backup pairing token, exactly as the
/// gift holder services authenticate node-to-node; the paired
/// member must be the contract's buyer. The answer is ONLY
/// the hash, never bytes.
async fn challenge(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ChallengeRequest>,
) -> ApiResult<Value> {
    let token = headers
        .get("x-backup-token")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    let Some(dir) = state.market.state_dir() else {
        return Err(server_error("The market shelf has no house.".to_string()));
    };
    let paired = crate::member_backup::authenticate_token(Some(&dir), token)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    let contract = state
        .market
        .contract_for_party(&request.contract, &paired)
        .map_err(server_error)?
        .filter(|contract| contract.buyer == paired)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, crate::market::no_such_contract()))?;
    let _ = contract;
    match crate::member_backup::answer_market_challenge(
        Some(&dir),
        &request.contract,
        request.chunk_index,
        &request.nonce,
    ) {
        Some(hash) => Ok(Json(json!({ "hash": hash }))),
        None => Err(api_error(
            StatusCode::NOT_FOUND,
            "That chunk is not held here.",
        )),
    }
}
