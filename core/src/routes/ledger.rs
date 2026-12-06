//! The Ledger roads (MEETINGS-AND-WORK.md §4.3, slice W3):
//! invoices raised under a member's own name or a house's name,
//! the money face in piles, the paid mark by the one who owed,
//! and the unpaid mark by the one who issued. The face answer
//! also carries the caller's shop face: their own listings
//! count and the orders addressed to their shop, read from the
//! (e) shops store as it stands — the shop's orders and
//! takings face the owner here (§4.3).
//!
//! No money moves on these roads. The payer marks paid when
//! they say the money went; the issuer may mark unpaid again,
//! and the dispute stands in the open in the record. The
//! kingdom's pot is not in this answer: the Bank's face and a
//! business's money are different things, and the Ledger never
//! blends them. No Standing number stands here either —
//! Standing is Benevolence's and waits for its own item.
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

use crate::ledger::{face_json, invoice_json};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use crate::shop::order_json;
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
        .route("/api/v1/ledger", get(face))
        .route("/api/v1/ledger/invoices", post(create_invoice))
        .route("/api/v1/ledger/invoices/{id}/paid", post(mark_paid))
        .route("/api/v1/ledger/invoices/{id}/unpaid", post(mark_unpaid))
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

/// A store error shaped for the roads: the no-oracle sentences
/// are 404s, the family sentence is a 403 (the gate below
/// answers it first; this keeps the two in step), and every
/// other plain refusal is a 400.
fn store_error(error: String) -> ApiError {
    if error == "No such invoice." || error == "No such house." {
        api_error(StatusCode::NOT_FOUND, error)
    } else if error == crate::ledger::FAMILY_WORDS {
        api_error(StatusCode::FORBIDDEN, error)
    } else {
        bad_request(error)
    }
}

/// The family gate, checked before any read or write: a family
/// account has no Ledger (§5).
fn family_gate(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_family(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            crate::ledger::FAMILY_WORDS,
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
    #[serde(default)]
    house: Option<String>,
    payer: String,
    memo: String,
    #[serde(default)]
    amount: String,
    #[serde(default)]
    post_id: Option<String>,
}

async fn create_invoice(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let invoice = state
        .ledger
        .create_invoice(
            &state.accounts,
            &state.houses,
            &state.work,
            &member,
            request.house.as_deref(),
            &request.payer,
            &request.memo,
            &request.amount,
            request.post_id.as_deref(),
            now,
        )
        .map_err(store_error)?;
    Ok(Json(invoice_json(&invoice)))
}

/// The caller's shop face, read from the shops store as it
/// stands: the listings on their own shelf (the keeping on
/// their account record) and the orders addressed to their
/// shop, in the seller's view, newest first. A member with no
/// shop keeping reads a count of zero and the orders the store
/// holds for their name — the face is the store's own truth.
fn shop_face(state: &AppState, member: &str) -> Result<Value, ApiError> {
    let listings = state
        .accounts
        .shop(member)
        .map(|keeping| keeping.listings.len())
        .unwrap_or(0);
    let (orders_in, _orders_out) = state.shops.orders_for(member).map_err(server_error)?;
    let orders: Vec<Value> = orders_in
        .iter()
        .map(|order| order_json(order, true))
        .collect();
    Ok(json!({
        "listings": listings,
        "orders": orders,
    }))
}

/// The caller's money face: their own piles without `?house`,
/// or one house's piles with it — a house's face only for its
/// owner and hands. The shop face rides beside the piles.
async fn face(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let house_id = query.get("house").map(String::as_str);
    let face = state
        .ledger
        .face(&state.accounts, &state.houses, &member, house_id)
        .map_err(store_error)?;
    let mut answer = face_json(&face);
    answer["house"] = match house_id {
        Some(id) => Value::String(id.to_string()),
        None => Value::Null,
    };
    answer["shop"] = shop_face(&state, &member)?;
    // The Fair's settlements ride the face additively (§2.4):
    // the recorded settlement facts standing between the
    // caller and anyone — amount as written, payment hash,
    // proof rate. No money moves in this reading; the record
    // is the truth the settle road wrote.
    answer["market_settlements"] = Value::Array(
        state
            .market
            .settlements_for(&member)
            .map_err(server_error)?,
    );
    // The Fair's compute settlements ride the face the same
    // way (Slice C1): a confirmed job's recorded fact —
    // amount as written, payment hash. No money moves in
    // this reading either; the record is the truth.
    answer["compute_settlements"] = Value::Array(
        state
            .market
            .compute_settlements_for(&member)
            .map_err(server_error)?,
    );
    Ok(Json(answer))
}

#[derive(Deserialize)]
struct PaidRequest {
    #[serde(default)]
    receipt_ref: Option<String>,
}

/// Mark an invoice paid: the payer only. The body may be
/// empty; a receipt note may ride the mark.
async fn mark_paid(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<PaidRequest>>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let receipt_ref = body.and_then(|Json(request)| request.receipt_ref);
    let invoice = state
        .ledger
        .mark_paid(&state.accounts, &id, &member, receipt_ref.as_deref(), now)
        .map_err(store_error)?;
    Ok(Json(invoice_json(&invoice)))
}

/// Mark an invoice unpaid again: the issuer only. The dispute
/// stands in the open; the last paid time stays in the record.
async fn mark_unpaid(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let invoice = state
        .ledger
        .mark_unpaid(&state.accounts, &id, &member, now)
        .map_err(store_error)?;
    Ok(Json(invoice_json(&invoice)))
}
