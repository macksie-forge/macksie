//! Passwords' roads (passwords.rs). Every road needs the member (session,
//! or the desktop house key as the owner); the item roads also need a
//! live unlock token in the body, bound to that same member.
//! Nothing sent here is a secret in the clear: proofs are one-way, keys
//! arrive wrapped, items arrive sealed.

use crate::passwords::Setup;
use crate::server::AppState;
use crate::server::routes::notes::member_or_owner;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/passwords", get(status).post(create))
        .route("/api/v1/passwords/unlock", post(unlock))
        .route("/api/v1/passwords/lock", post(lock))
        .route("/api/v1/passwords/rekey", post(rekey))
        .route("/api/v1/passwords/items/list", post(items))
        .route("/api/v1/passwords/items/{id}", post(put_item))
        .route("/api/v1/passwords/items/{id}/remove", post(remove_item))
        .with_state(state)
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))
}

fn bad(e: String) -> ApiError {
    if e.contains("locked") || e.contains("not the right") {
        api_error(StatusCode::FORBIDDEN, e)
    } else {
        api_error(StatusCode::BAD_REQUEST, e)
    }
}

/// The unlock token travels in the body (the desktop bridge carries no
/// extra headers), bound to the session's member.
fn unlocked(state: &AppState, headers: &HeaderMap, token: &str) -> Result<String, ApiError> {
    let me = member_or_owner(state, headers)?;
    state.passwords.check(&me, token, now()?).map_err(bad)
}

async fn status(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let me = member_or_owner(&state, &headers)?;
    let kdf = state.passwords.status(&me);
    Ok(Json(json!({ "exists": kdf.is_some(), "kdf": kdf })))
}

async fn create(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(s): Json<Setup>,
) -> ApiResult<Value> {
    let me = member_or_owner(&state, &headers)?;
    state.passwords.create(&me, &s, now()?).map_err(bad)?;
    Ok(Json(json!({ "made": true })))
}

#[derive(Deserialize)]
struct UnlockBody {
    proof: String,
    #[serde(default)]
    recovery: bool,
}

async fn unlock(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<UnlockBody>,
) -> ApiResult<Value> {
    let me = member_or_owner(&state, &headers)?;
    let (token, wrapped) = state
        .passwords
        .unlock(&me, &b.proof, b.recovery, now()?)
        .map_err(bad)?;
    Ok(Json(
        json!({ "unlock": token, "wrapped_key": wrapped, "seconds": crate::passwords::UNLOCK_SECONDS }),
    ))
}

#[derive(Deserialize)]
struct Token {
    unlock: String,
}

async fn lock(State(state): State<Arc<AppState>>, Json(b): Json<Token>) -> ApiResult<Value> {
    state.passwords.lock(&b.unlock);
    Ok(Json(json!({ "locked": true })))
}

#[derive(Deserialize)]
struct RekeyBody {
    unlock: String,
    #[serde(flatten)]
    setup: Setup,
}

async fn rekey(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<RekeyBody>,
) -> ApiResult<Value> {
    let me = unlocked(&state, &headers, &b.unlock)?;
    state.passwords.rekey(&me, &b.setup).map_err(bad)?;
    Ok(Json(json!({ "rekeyed": true })))
}

async fn items(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<Token>,
) -> ApiResult<Value> {
    let me = unlocked(&state, &headers, &b.unlock)?;
    Ok(Json(json!({ "items": state.passwords.items(&me) })))
}

#[derive(Deserialize)]
struct ItemBody {
    unlock: String,
    blob: String,
}

async fn put_item(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<ItemBody>,
) -> ApiResult<Value> {
    let me = unlocked(&state, &headers, &b.unlock)?;
    let item = state
        .passwords
        .put(&me, &id, &b.blob, now()?)
        .map_err(bad)?;
    Ok(Json(json!({ "item": item })))
}

async fn remove_item(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<Token>,
) -> ApiResult<Value> {
    let me = unlocked(&state, &headers, &b.unlock)?;
    state.passwords.remove(&me, &id).map_err(bad)?;
    Ok(Json(json!({ "removed": id })))
}
