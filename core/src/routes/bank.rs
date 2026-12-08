//! THE BANK's Core face (TREASURY-WALLET.md Addendum B.6): the
//! watcher's cache view for the app, and the accrual ledger for
//! the founders.
//!
//! Member-session-bound like Talk — these paths are exempt from
//! the node bearer token (see `is_auth_exempt`) and carry their
//! own credential, the member's access token, resolved exactly
//! the way Talk resolves it. Deliberately **no LAN router**: the
//! Bank's public face is the website's own poller, and the Core's
//! copy serves the app through the door — no LAN route without a
//! deliberate decision, and the decision here is no.

use crate::{
    server::AppState,
    server::util::{ApiResult, api_error, now_unix},
};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/bank", get(bank_view))
        .route("/api/v1/bank/accrual", get(bank_accrual))
        .route("/api/v1/bank/info", get(bank_info))
        .route("/api/v1/bank/address", post(set_bank_address))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution Talk performs (see `routes::messages`). One vague
/// 401 for every failure, matching the accounts door: these
/// routes must not become an oracle for which tokens or names
/// are real.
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

type ApiError = (StatusCode, Json<serde_json::Value>);

/// The cache view: the pot's last reading, the accrual count,
/// and the two latches — so the app can show a member the Bank,
/// and show the founder his own reminder when a latch stands.
async fn bank_view(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<serde_json::Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let _member = session_member(&state, &headers, now)?;
    Ok(Json(state.bank.view(now)))
}

/// The accrual ledger's rows — founders only (Addendum B.6).
/// The pot's history is the founders' to read in the Core; the
/// Bank's *public* face (the current balance, for anyone) is the
/// website's own eye, by design.
async fn bank_accrual(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<serde_json::Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    if !state.accounts.is_founding(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "The ledger is the founders' to read.",
        ));
    }
    Ok(Json(serde_json::json!({
        "ok": true,
        "rows": state.bank.accrual_rows(),
    })))
}

/// The Bank info read (Run #14): the founder's one public
/// Bitcoin receive address and its `bitcoin:` URI, or two nulls
/// while no address is set. The address is public information —
/// it is printed for the whole world — so this read carries no
/// session at all, like the other public reads. Receive-only:
/// there is no road here that sends anything, and no key
/// material exists in Core to send with.
async fn bank_info(State(state): State<Arc<AppState>>) -> ApiResult<serde_json::Value> {
    let info = crate::bank::bank_info_json(state.bank.address().as_deref());
    let mut value = serde_json::json!({ "ok": true });
    if let Some(object) = info.as_object() {
        for (key, item) in object {
            value[key] = item.clone();
        }
    }
    Ok(Json(value))
}

#[derive(Debug, Deserialize)]
struct SetBankAddressRequest {
    /// The new receive address; an empty string clears the
    /// address back to "coming" (no address, nulls everywhere).
    address: String,
}

/// Set the Bank's address (Run #14) — node owner only: the
/// session must belong to a founding member, the same guard the
/// accrual ledger's read uses. Setting replaces; an empty
/// string clears. A shape the validator refuses is answered in
/// plain words, and nothing is stored.
async fn set_bank_address(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<SetBankAddressRequest>,
) -> ApiResult<serde_json::Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    if !state.accounts.is_founding(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only the owner of this computer can set the Bitcoin address.",
        ));
    }
    let trimmed = request.address.trim();
    let new_address = if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    };
    state
        .bank
        .set_address_live(new_address)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    bank_info(State(state)).await
}
