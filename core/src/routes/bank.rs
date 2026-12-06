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
    routing::get,
};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/bank", get(bank_view))
        .route("/api/v1/bank/accrual", get(bank_accrual))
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
