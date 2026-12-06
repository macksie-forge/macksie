//! THE SPLIT's Core faces (PROFIT-SHARING.md §5.2, §5.3, §8):
//! the member's own view of their counted share, and the whole
//! public accounting — the settlement table, folded live from
//! the two ledgers anyone may recompute from.
//!
//! Member-session-bound like the Bank's faces — these paths are
//! exempt from the node bearer token (see `is_auth_exempt`) and
//! carry their own credential, the member's access token,
//! resolved exactly the way the Bank resolves it. Deliberately
//! **no LAN router** and **no write road of any kind**: the
//! Split computes and shows; it does not pay, and there is no
//! road here that could. Settlement stands `counsel_pending`
//! (§7.1) on every answer's face.
//!
//! Every read first runs the same catch-up the sweep runs, so a
//! face never reads stale books: any pot day the Bank's ledger
//! has closed is divided before the answer is built.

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
        .route("/api/v1/split", get(split_view))
        .route("/api/v1/split/table", get(split_table))
        .route("/api/v1/split/ledger", get(split_ledger))
        .with_state(state)
}

/// The member behind the presented access token — the Bank's
/// own resolution (see `routes::bank`). One vague 401 for every
/// failure: these routes must not become an oracle for which
/// tokens or names are real.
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

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// Divide any undivided pot day before answering. Bookkeeping
/// failure is logged by the sweep already; a read that cannot
/// divide still answers from the books as they stand rather
/// than failing the member's face.
fn catch_up(state: &AppState) {
    if let Err(error) = state
        .split
        .catch_up(&state.bank, &state.accounts, &state.benevolence)
    {
        eprintln!("split: a read's catch-up went unwritten: {error}");
    }
}

/// The member's own view (§5.2): the rule in plain numbers, the
/// whole accounting's totals, the Commons reserve against its
/// cap, and their own folded share — counted, growing, and
/// plainly not a payment.
async fn split_view(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<serde_json::Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    catch_up(&state);
    Ok(Json(state.split.member_view(&member, &state.bank, now)))
}

/// The public reconciliation (§5.3): the whole table, every
/// member's line under their member identifier, the residual
/// and its reasons — recomputable by anyone from the ledgers.
async fn split_table(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<serde_json::Value> {
    let now = now()?;
    let _member = session_member(&state, &headers, now)?;
    catch_up(&state);
    Ok(Json(state.split.table_view(&state.bank, now)))
}

/// The raw books — founders only, the Bank accrual's posture
/// (Addendum B.6): the split-accrual lines, the Commons lines,
/// and the Charter text in force, so the founders can audit the
/// fold against the files themselves.
async fn split_ledger(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<serde_json::Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    if !state.accounts.is_founding(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "The ledger is the founders' to read.",
        ));
    }
    catch_up(&state);
    let records: Vec<serde_json::Value> = state
        .split
        .records()
        .iter()
        .map(|record| serde_json::to_value(record).unwrap_or(serde_json::Value::Null))
        .collect();
    let commons: Vec<serde_json::Value> = state
        .split
        .commons_records()
        .iter()
        .map(|record| serde_json::to_value(record).unwrap_or(serde_json::Value::Null))
        .collect();
    Ok(Json(serde_json::json!({
        "ok": true,
        "config": state.split.config(),
        "records": records,
        "commons": commons,
        "chain_ok": crate::split::verify_split_records(&state.split.records()),
        "commons_chain_ok": crate::split::verify_commons_records(
            &state.split.commons_records()
        ),
    })))
}
