//! The copies roads (backup-visibility brief, 2026-12-12): how many
//! times each library is backed up, where, and when each copy was
//! last verified. Owner only, like the shelves — the copies are of
//! the owner's own things. Local listener only.
//!
//! - `GET  /api/v1/copies`               the ledger as last verified
//!   (the "this computer" lines are read live).
//! - `POST /api/v1/copies/verify`        re-check every named copy now.
//! - `POST /api/v1/copies/places`        name a copy: `{library, name, kind, path?}`.
//! - `POST /api/v1/copies/places/remove` forget one: `{id}`.
//! - `POST /api/v1/copies/checkin`       another computer reports in:
//!   `{library, name, files}`.

use crate::copies::{self, HolderStanding, Tree};
use crate::library::{LIBRARY_OWNER_WORDS, Shelf};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/copies", get(report))
        .route("/api/v1/copies/verify", post(verify))
        .route("/api/v1/copies/places", post(add_place))
        .route("/api/v1/copies/places/remove", post(remove_place))
        .route("/api/v1/copies/checkin", post(check_in))
        .with_state(state)
}

fn owner(state: &AppState, headers: &HeaderMap, now: u64) -> Result<String, ApiError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    let (member, _family) = state
        .accounts
        .authenticate_access(token, now)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    if !state.library.is_shelf_owner(&member) {
        return Err(api_error(StatusCode::FORBIDDEN, LIBRARY_OWNER_WORDS));
    }
    Ok(member)
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))
}

fn bad(e: String) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, e)
}

/// The folders on this computer behind each library, where set.
fn roots(state: &AppState) -> Vec<(&'static str, PathBuf, &'static [&'static str])> {
    let mut out: Vec<(&'static str, PathBuf, &'static [&'static str])> = Vec::new();
    for (id, shelf) in [
        ("pictures", Shelf::Pictures),
        ("documents", Shelf::Files),
        ("music", Shelf::Music),
    ] {
        if let Some(root) = state.library.root(shelf) {
            out.push((id, root.to_path_buf(), &[]));
        }
    }
    if let Some(games) = &state.copies_games_root {
        out.push(("games", games.clone(), &[]));
    }
    if let Some(dir) = &state.copies_state_dir {
        // Another member's sealed copies, and this Core's own locks,
        // are not this member's data.
        out.push(("data", dir.clone(), &["held-backups", "tmp"]));
    }
    out
}

fn scan_all(state: &AppState) -> HashMap<String, Tree> {
    roots(state)
        .into_iter()
        .filter_map(|(id, root, skip)| {
            copies::scan_tree(&root, skip)
                .ok()
                .map(|tree| (id.to_string(), tree))
        })
        .collect()
}

fn holder(state: &AppState, member: &str) -> HolderStanding {
    HolderStanding::from_jewel(&state.accounts.backup_jewel(member))
}

/// File counts for the live "this computer" lines, counted by the
/// same walk the verification uses so the numbers always agree.
fn locals(state: &AppState) -> BTreeMap<String, (u64, u64)> {
    let mut out = BTreeMap::new();
    for (id, root, skip) in roots(state) {
        if let Ok(tree) = copies::scan_tree(&root, skip) {
            out.insert(id.to_string(), copies::stats(&tree));
        }
    }
    out
}

async fn report(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let n = now()?;
    let member = owner(&state, &headers, n)?;
    let answer = tokio::task::spawn_blocking(move || {
        state
            .copies
            .report(&locals(&state), &holder(&state, &member), n)
    })
    .await
    .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(answer))
}

async fn verify(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let n = now()?;
    let member = owner(&state, &headers, n)?;
    let answer = tokio::task::spawn_blocking(move || -> Result<Value, String> {
        let sources = scan_all(&state);
        state.copies.verify_all(&sources, n)?;
        let numbers: BTreeMap<String, (u64, u64)> = sources
            .iter()
            .map(|(k, t)| (k.clone(), copies::stats(t)))
            .collect();
        Ok(state.copies.report(&numbers, &holder(&state, &member), n))
    })
    .await
    .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(answer))
}

#[derive(Deserialize)]
struct PlaceBody {
    library: String,
    name: String,
    kind: String,
    #[serde(default)]
    path: Option<String>,
}

async fn add_place(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<PlaceBody>,
) -> ApiResult<Value> {
    let n = now()?;
    owner(&state, &headers, n)?;
    let place = state
        .copies
        .add_place(
            &body.library,
            &body.name,
            &body.kind,
            body.path.as_deref(),
            n,
        )
        .map_err(bad)?;
    Ok(Json(serde_json::to_value(place).unwrap_or(Value::Null)))
}

#[derive(Deserialize)]
struct RemoveBody {
    id: String,
}

async fn remove_place(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<RemoveBody>,
) -> ApiResult<Value> {
    let n = now()?;
    owner(&state, &headers, n)?;
    state.copies.remove_place(&body.id).map_err(bad)?;
    Ok(Json(serde_json::json!({ "removed": true })))
}

#[derive(Deserialize)]
struct CheckinBody {
    library: String,
    name: String,
    files: u64,
}

async fn check_in(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<CheckinBody>,
) -> ApiResult<Value> {
    let n = now()?;
    owner(&state, &headers, n)?;
    let expected = locals(&state)
        .get(&body.library)
        .map(|(f, _)| *f)
        .unwrap_or(0);
    state
        .copies
        .check_in(&body.library, &body.name, body.files, expected, n)
        .map_err(bad)?;
    Ok(Json(serde_json::json!({ "recorded": true })))
}
