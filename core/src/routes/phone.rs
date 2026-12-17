//! Phone number routes (Run #14): a member's own number on
//! their own account — read it, add or change it (which starts
//! the code check), answer the code, or take it off.
//!
//! Placement, per the contract in `routes/mod.rs`:
//!
//! - **Local router only, no `lan_router`** — the same call the
//!   accounts door made: these roads carry a private number and
//!   a verification code, and they belong to the owner's own
//!   devices through the door, not the raw LAN listener.
//! - **Auth-exempt from the dashboard bearer** like the rest of
//!   the accounts door (see `is_auth_exempt` in `server.rs`);
//!   every handler here resolves the member's own session
//!   itself, the way Talk resolves it, and the number is only
//!   ever read or changed by that member's own session.
//!
//! The troll gate stands first in the add/change road: an
//! account in troll state can never add or check a number
//! (canon — trolls never get a phone number while trolls).

use crate::{
    accounts::AccountsError,
    phone,
    server::{
        AppState,
        util::{ApiError, ApiResult, api_error, now_unix},
    },
};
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
        .route("/api/v1/accounts/phone", get(get_phone).post(set_phone))
        .route("/api/v1/accounts/phone/confirm", post(confirm_phone))
        .route("/api/v1/accounts/phone/remove", post(remove_phone))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution Talk and the Bank perform. One vague 401 for
/// every failure: these routes must not become an oracle for
/// which tokens or names are real.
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

fn fail(error: AccountsError) -> ApiError {
    match error {
        AccountsError::Rejected => {
            api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted.")
        }
        AccountsError::Throttled {
            retry_after_seconds,
        } => api_error(
            StatusCode::TOO_MANY_REQUESTS,
            format!("Too many attempts. Wait {retry_after_seconds} seconds and try again."),
        ),
        AccountsError::Disabled => api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "This door is closed for now. Ask the founder to re-arm it.",
        ),
        AccountsError::Policy(message) => api_error(StatusCode::BAD_REQUEST, message),
        AccountsError::Forbidden(message) => api_error(StatusCode::FORBIDDEN, message),
        AccountsError::Internal(message) => api_error(StatusCode::INTERNAL_SERVER_ERROR, message),
    }
}

/// The member's own phone standing, full number included —
/// this is the ONLY road that ever serves the full number,
/// and it serves it only to the member's own session reading
/// their own record.
async fn get_phone(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let record = state.accounts.phone_record(&member);
    let mut value = phone::own_phone_json(record.as_ref());
    value["provider_on"] = json!(state.phone_provider.switched_on());
    Ok(Json(value))
}

#[derive(Debug, Deserialize)]
struct SetPhoneRequest {
    number: String,
}

/// Add or change the number: starts the check. The troll gate
/// stands first; then the provider must be switched on (the
/// shipped default is not — the answer says so plainly and
/// nothing is stored); then the number's shape; then the code
/// is drawn and handed to the provider, and only a sent code
/// leaves the account standing at pending.
async fn set_phone(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<SetPhoneRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    // Founder 2026-12-16: a phone number is a Round Table feature.
    // Trolls, saved or not, never hold one; a seat (knight or dame,
    // by invitation) and a clean record are both required.
    if state.accounts.is_troll_state(&member) || !state.accounts.holds_seat(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "A phone number comes with a seat at the Round Table.",
        ));
    }
    if !state.phone_provider.switched_on() {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            phone::NOT_SWITCHED_ON,
        ));
    }
    let number = phone::normalize_phone_number(&request.number)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    let code = state
        .phone_provider
        .deterministic_code(&number)
        .unwrap_or_else(phone::fresh_code);
    state
        .phone_provider
        .send_verification(&number, &code, now)
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?;
    state
        .accounts
        .phone_begin(&member, &number, &phone::code_hash(&code), now)
        .map_err(fail)?;
    let record = state.accounts.phone_record(&member);
    let mut value = phone::own_phone_json(record.as_ref());
    value["provider_on"] = json!(true);
    Ok(Json(value))
}

#[derive(Debug, Deserialize)]
struct ConfirmPhoneRequest {
    code: String,
}

/// Answer the code. Right code: verified. Wrong code: a plain
/// refusal, with the tries counted and capped in the store.
async fn confirm_phone(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ConfirmPhoneRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    // Founder 2026-12-16: a phone number is a Round Table feature.
    // Trolls, saved or not, never hold one; a seat (knight or dame,
    // by invitation) and a clean record are both required.
    if state.accounts.is_troll_state(&member) || !state.accounts.holds_seat(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "A phone number comes with a seat at the Round Table.",
        ));
    }
    let code = request.code.trim();
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "The code is six numbers. Check the code in the text and type those six numbers.",
        ));
    }
    state
        .accounts
        .phone_confirm(&member, &phone::code_hash(code), now)
        .map_err(fail)?;
    let record = state.accounts.phone_record(&member);
    Ok(Json(phone::own_phone_json(record.as_ref())))
}

/// Take the number off: back to none, whatever state it stood
/// in. Idempotent — removing nothing is a quiet success.
async fn remove_phone(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    state.accounts.phone_remove(&member, now).map_err(fail)?;
    Ok(Json(phone::own_phone_json(None)))
}
