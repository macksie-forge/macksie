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
    body::{Body, Bytes},
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::Response,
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
        .route(
            "/api/v1/market/compute/offers",
            get(compute_board).post(publish_compute_offer),
        )
        .route(
            "/api/v1/market/compute/offers/mine",
            delete(remove_my_compute_offer),
        )
        .route("/api/v1/market/compute/jobs", post(propose_job))
        .route("/api/v1/market/compute/jobs/mine", get(jobs_mine))
        .route(
            "/api/v1/market/compute/jobs/{id}/accept",
            post(accept_job),
        )
        .route(
            "/api/v1/market/compute/jobs/{id}/decline",
            post(decline_job),
        )
        .route(
            "/api/v1/market/compute/jobs/{id}/inputs",
            post(upload_job_input),
        )
        .route(
            "/api/v1/market/compute/jobs/{id}/input",
            get(download_job_input),
        )
        .route(
            "/api/v1/market/compute/jobs/{id}/running",
            post(mark_job_running),
        )
        .route(
            "/api/v1/market/compute/jobs/{id}/deliver",
            post(deliver_job),
        )
        .route("/api/v1/market/compute/jobs/{id}/fail", post(fail_job))
        .route(
            "/api/v1/market/compute/jobs/{id}/result",
            get(job_result),
        )
        .route(
            "/api/v1/market/compute/jobs/{id}/confirm",
            post(confirm_job),
        )
        .route(
            "/api/v1/market/compute/jobs/{id}/dispute",
            post(dispute_job),
        )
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

// ---------------------------------------------------------------------------
// The Compute Market roads — Slice C1 (§1 + §4)
// ---------------------------------------------------------------------------
//
// Member-session roads, exactly as the storage roads: the
// member token is the credential, checked in every handler,
// and family accounts are refused before any read or write
// with the compute family sentence. Every answer carries the
// privacy truth in its `words` field (§1.4) — the store's
// JSON builders put it there, so no client can miss it.
//
// The input roads follow the backup path's shape (§3): the
// buyer's audio crosses in content-addressed chunks into the
// job's scratch on this node, and the seller's runner reads
// the assembled input back — assembled and hash-verified by
// the store before a byte of it is handed over.

/// The family gate for compute roads, checked before any
/// read or write: a family account has no Fair.
fn family_gate_compute(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_family(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            crate::market::COMPUTE_FAMILY_WORDS,
        ));
    }
    Ok(())
}

fn member_compute(state: &AppState, headers: &HeaderMap) -> Result<(String, u64), ApiError> {
    let now = now()?;
    let member = session_member(state, headers, now)?;
    family_gate_compute(state, &member)?;
    Ok((member, now))
}

/// A compute store error shaped for the roads: the no-such
/// sentences are 404s, the family sentences are 403s, and
/// every other plain refusal (the sealed sentence included)
/// is a 400.
fn compute_store_error(error: String) -> ApiError {
    if error == crate::market::no_such_job() || error == crate::market::no_such_offer() {
        api_error(StatusCode::NOT_FOUND, error)
    } else if error == crate::market::COMPUTE_FAMILY_WORDS {
        api_error(StatusCode::FORBIDDEN, error)
    } else {
        bad_request(error)
    }
}

#[derive(Deserialize)]
struct ComputeOfferRequest {
    #[serde(default = "default_transcribe_class")]
    class: String,
    price: String,
    #[serde(default)]
    window_start_hour: u64,
    #[serde(default)]
    window_end_hour: u64,
    #[serde(default = "default_max_queue")]
    max_queue: u64,
    #[serde(default)]
    model: String,
    #[serde(default = "default_offer_state")]
    state: String,
}

fn default_transcribe_class() -> String {
    crate::market::TRANSCRIBE_CLASS.to_string()
}
fn default_max_queue() -> u64 {
    3
}
fn default_offer_state() -> String {
    "open".to_string()
}

/// Publish (or replace) my node's standing compute offer.
/// The hardware card is detected by this Core from this
/// machine — the request carries no hardware words at all.
async fn publish_compute_offer(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ComputeOfferRequest>,
) -> ApiResult<Value> {
    let (member, now) = member_compute(&state, &headers)?;
    let offer = state
        .market
        .publish_compute_offer(
            &state.accounts,
            &member,
            &request.class,
            &request.price,
            request.window_start_hour,
            request.window_end_hour,
            request.max_queue,
            &request.model,
            &request.state,
            now,
        )
        .map_err(compute_store_error)?;
    let board = state.market.compute_board().map_err(server_error)?;
    let record = board
        .iter()
        .find(|(standing, _)| standing.member == member)
        .map(|(_, record)| record.clone())
        .unwrap_or(crate::market::ComputeRecord {
            jobs_done: 0,
            jobs_confirmed: 0,
            jobs_disputed: 0,
        });
    Ok(Json(crate::market::compute_offer_json(&offer, &record)))
}

/// Remove my node's standing compute offer.
async fn remove_my_compute_offer(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let (member, _now) = member_compute(&state, &headers)?;
    state
        .market
        .remove_my_compute_offer(&state.accounts, &member)
        .map_err(compute_store_error)?;
    Ok(Json(json!({ "removed": true })))
}

/// The compute board: every standing offer, chronological,
/// detected cards, witnessed counts, the privacy truth.
async fn compute_board(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let (_member, _now) = member_compute(&state, &headers)?;
    let board = state.market.compute_board().map_err(server_error)?;
    let offers: Vec<Value> = board
        .iter()
        .map(|(offer, record)| crate::market::compute_offer_json(offer, record))
        .collect();
    Ok(Json(json!({ "offers": offers })))
}

#[derive(Deserialize)]
struct ProposeJobRequest {
    seller: String,
    #[serde(default = "default_privacy")]
    privacy: String,
    input_hash: String,
    input_bytes: u64,
    #[serde(default)]
    input_seconds: f64,
}

fn default_privacy() -> String {
    "personal".to_string()
}

/// Propose a job to a seller on the board. A sealed job is
/// refused here in the plain sentence (§1.4).
async fn propose_job(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ProposeJobRequest>,
) -> ApiResult<Value> {
    let (member, now) = member_compute(&state, &headers)?;
    let job = state
        .market
        .propose_job(
            &state.accounts,
            &member,
            &request.seller,
            &request.privacy,
            &request.input_hash,
            request.input_bytes,
            request.input_seconds,
            now,
        )
        .map_err(compute_store_error)?;
    Ok(Json(crate::market::compute_job_json(&job, false)))
}

/// My jobs, both sides. The result text never rides this
/// list — the result road is the buyer's reading.
async fn jobs_mine(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let (member, _now) = member_compute(&state, &headers)?;
    let mine = state
        .market
        .jobs_mine(&state.accounts, &member)
        .map_err(compute_store_error)?;
    let jobs: Vec<Value> = mine
        .iter()
        .map(|job| crate::market::compute_job_json(job, false))
        .collect();
    Ok(Json(json!({ "jobs": jobs })))
}

/// The seller accepts a proposed job (inside their window).
async fn accept_job(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member_compute(&state, &headers)?;
    let job = state
        .market
        .accept_job(&state.accounts, &member, &id, now)
        .map_err(compute_store_error)?;
    Ok(Json(crate::market::compute_job_json(&job, false)))
}

/// The seller declines a proposed job.
async fn decline_job(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member_compute(&state, &headers)?;
    let job = state
        .market
        .decline_job(&state.accounts, &member, &id, now)
        .map_err(compute_store_error)?;
    Ok(Json(crate::market::compute_job_json(&job, false)))
}

/// One input chunk crosses into the job's scratch: the raw
/// body is one chunk, content-addressed by the store, in the
/// backup path's shape. The buyer only, while the job waits
/// or stands accepted.
async fn upload_job_input(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> ApiResult<Value> {
    let (member, _now) = member_compute(&state, &headers)?;
    let job = state
        .market
        .job_for_party(&id, &member)
        .map_err(server_error)?
        .filter(|job| job.buyer == member)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, crate::market::no_such_job()))?;
    if !matches!(
        job.state,
        crate::market::JobState::Proposed | crate::market::JobState::Accepted
    ) {
        return Err(bad_request(
            "That job no longer takes input — it has started, or it has ended.".to_string(),
        ));
    }
    let Some(dir) = state.market.state_dir() else {
        return Err(server_error("The job scratch has no house.".to_string()));
    };
    let chunk_id = crate::market::put_job_input_chunk(&dir, &id, job.input_bytes, &body)
        .map_err(bad_request)?;
    let (chunks, bytes) = crate::market::job_input_standing(&dir, &id);
    Ok(Json(json!({
        "chunk_id": chunk_id,
        "chunks": chunks,
        "bytes": bytes,
        "words": crate::market::PRIVACY_WORDS,
    })))
}

/// The seller's runner reads the job's input back: assembled
/// from its chunks in arrival order and verified against the
/// buyer's declared hash by the store. Only the seller, only
/// while the job stands accepted or running. The bytes are
/// the buyer's audio — this road is the cage's door, and it
/// opens for the seller's session alone.
async fn download_job_input(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let (member, _now) = member_compute(&state, &headers)?;
    let job = state
        .market
        .job_for_party(&id, &member)
        .map_err(server_error)?
        .filter(|job| job.seller == member)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, crate::market::no_such_job()))?;
    if !matches!(
        job.state,
        crate::market::JobState::Accepted | crate::market::JobState::Running
    ) {
        return Err(bad_request(
            "That job's input is read while the job stands accepted or running.".to_string(),
        ));
    }
    let Some(dir) = state.market.state_dir() else {
        return Err(server_error("The job scratch has no house.".to_string()));
    };
    let bytes = crate::market::assemble_job_input(&dir, &id, &job.input_hash).map_err(bad_request)?;
    Ok(Response::new(Body::from(bytes)))
}

/// The runner marks an accepted job running (one at a time).
async fn mark_job_running(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member_compute(&state, &headers)?;
    let job = state
        .market
        .mark_job_running(&state.accounts, &member, &id, now)
        .map_err(compute_store_error)?;
    Ok(Json(crate::market::compute_job_json(&job, false)))
}

#[derive(Deserialize)]
struct DeliverRequest {
    text: String,
    seconds_wall: f64,
    seconds_cpu: f64,
    input_seconds: f64,
    #[serde(default)]
    model: String,
}

/// The runner delivers the result text and the meter. The
/// Core hashes the text it receives — the hash on the job is
/// the Core's own, never the runner's word.
async fn deliver_job(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<DeliverRequest>,
) -> ApiResult<Value> {
    let (member, now) = member_compute(&state, &headers)?;
    let job = state
        .market
        .deliver_job(
            &state.accounts,
            &member,
            &id,
            &request.text,
            crate::market::Metering {
                seconds_wall: request.seconds_wall,
                seconds_cpu: request.seconds_cpu,
                input_seconds: request.input_seconds,
                model: if request.model.is_empty() {
                    crate::market::TRANSCRIBE_MODEL.to_string()
                } else {
                    request.model
                },
            },
            now,
        )
        .map_err(compute_store_error)?;
    // The run is over: the input scratch is wiped (§1.5.6) —
    // only the result and the meter stay on the seller's node.
    if let Some(dir) = state.market.state_dir() {
        let _ = crate::market::wipe_job_input(&dir, &id);
    }
    Ok(Json(crate::market::compute_job_json(&job, false)))
}

#[derive(Deserialize)]
struct FailRequest {
    reason: String,
}

/// The runner reports a job failed, in plain words.
async fn fail_job(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<FailRequest>,
) -> ApiResult<Value> {
    let (member, now) = member_compute(&state, &headers)?;
    let job = state
        .market
        .fail_job(&state.accounts, &member, &id, &request.reason, now)
        .map_err(compute_store_error)?;
    if let Some(dir) = state.market.state_dir() {
        let _ = crate::market::wipe_job_input(&dir, &id);
    }
    Ok(Json(crate::market::compute_job_json(&job, false)))
}

/// Read a job's result. THE BUYER reads the text — the
/// result reading is the buyer's (§1.4's honesty: the
/// seller's machine saw the INPUT; it does not get a second
/// copy of the buyer's text from this road). The seller
/// reads the state, the hash, and the meter.
async fn job_result(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, _now) = member_compute(&state, &headers)?;
    let job = state
        .market
        .job_for_party(&id, &member)
        .map_err(server_error)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, crate::market::no_such_job()))?;
    let include_text = job.buyer == member;
    Ok(Json(crate::market::compute_job_json(&job, include_text)))
}

#[derive(Deserialize)]
struct ConfirmJobRequest {
    amount: String,
    payment_hash: String,
}

/// The buyer confirms a done job and records the settlement
/// fact — amount as written, payment hash (the receipt).
/// NO MONEY MOVES through this record.
async fn confirm_job(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<ConfirmJobRequest>,
) -> ApiResult<Value> {
    let (member, now) = member_compute(&state, &headers)?;
    let job = state
        .market
        .confirm_job(
            &state.accounts,
            &member,
            &id,
            &request.amount,
            &request.payment_hash,
            now,
        )
        .map_err(compute_store_error)?;
    Ok(Json(crate::market::compute_job_json(&job, true)))
}

#[derive(Deserialize)]
struct DisputeJobRequest {
    reason: String,
}

/// Open a dispute: the dispute and its evidence packet are
/// recorded on the job (the job record is the dispute's
/// home), and the packet is ALSO brought before the Round
/// Table as a flag-shaped entry the Table can hold — an
/// ordinary flag whose body is the evidence packet and whose
/// message id is derived from the job id, because the
/// Table's cases are keyed to Talk messages and a job is not
/// one (the seam is named in market.rs, at the compute
/// section's head). The case id records back onto the job.
async fn dispute_job(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<DisputeJobRequest>,
) -> ApiResult<Value> {
    let (member, now) = member_compute(&state, &headers)?;
    let job = state
        .market
        .dispute_job(&state.accounts, &member, &id, &request.reason, now)
        .map_err(compute_store_error)?;
    let evidence = job
        .dispute
        .as_ref()
        .map(|dispute| dispute.evidence.clone())
        .unwrap_or_default();
    let (job, table_note) = match state.table.flag(
        crate::market::job_table_message_id(&job.id),
        &job.seller,
        &evidence,
        &member,
        now,
    ) {
        Ok(case) => match state.market.set_job_table_case(&job.id, case.id) {
            Ok(with_case) => (with_case, None),
            Err(_) => (
                job,
                Some(
                    "The Table has the evidence, but its case number did not record onto the job."
                        .to_string(),
                ),
            ),
        },
        Err(error) => (
            job,
            Some(format!(
                "The dispute stands on the job. The Table's door did not open for it: {error}"
            )),
        ),
    };
    let mut answer = crate::market::compute_job_json(&job, false);
    answer["table_note"] = json!(table_note);
    Ok(Json(answer))
}
