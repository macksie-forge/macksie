//! The Work Board roads (MEETINGS-AND-WORK.md §4.1 + §4.1.1,
//! slice W1): posts of need, skill, and shift; the take; the
//! two-key witnessed close that writes a Work Record; the
//! withdraw; and the records roads — a member's acts, read by any
//! member, because a Work Record is public by default (§4.1.1).
//!
//! Every handler resolves the member from the accounts access
//! token (the meetings roads' `session_member` pattern) and acts
//! only as that member. The paths are registered auth-exempt in
//! the local router's fail-closed set, like the meetings roads:
//! the member token is the credential, checked in every handler.
//! Local listener only.
//!
//! Paid work mints no Standing (§4.1.1): no road here reads or
//! writes any standing, and the record these roads return
//! carries no standing field. No money moves here either — the
//! two-key close is the witness, and a receipt note is words the
//! parties attach, hashed into the record, never interpreted.
//!
//! The family gate (§5): business rooms are absent in the family
//! version, so a family account is refused on every road here,
//! in one plain sentence, before anything is read or written.

use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use crate::work::{post_json, record_json};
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
        .route("/api/v1/work", get(list_posts).post(create_post))
        .route("/api/v1/work/records", get(list_records))
        .route("/api/v1/work/mine", get(mine))
        .route("/api/v1/work/{id}", get(post_detail))
        .route("/api/v1/work/{id}/take", post(take_post))
        .route("/api/v1/work/{id}/close", post(close_post))
        .route("/api/v1/work/{id}/withdraw", post(withdraw_post))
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

fn no_such_post() -> ApiError {
    api_error(StatusCode::NOT_FOUND, "No such work post.")
}

/// The family gate, checked before any read or write: a family
/// account has no Work Board (§5).
fn family_gate(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_family(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            crate::work::FAMILY_WORDS,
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
    kind: String,
    title: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    price: String,
    #[serde(default, rename = "where")]
    where_: String,
    #[serde(default)]
    when_text: String,
}

async fn create_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let post = state
        .work
        .create_post(
            &state.accounts,
            &member,
            &request.kind,
            &request.title,
            &request.body,
            &request.price,
            &request.where_,
            &request.when_text,
            now,
        )
        .map_err(bad_request)?;
    Ok(Json(post_json(&post)))
}

async fn list_posts(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let posts = state
        .work
        .list_visible(&member, query.get("kind").map(String::as_str))
        .map_err(bad_request)?;
    let posts: Vec<Value> = posts.iter().map(post_json).collect();
    Ok(Json(json!({ "posts": posts })))
}

async fn post_detail(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let post = state
        .work
        .post_for_caller(&id, &member)
        .map_err(server_error)?
        .ok_or_else(no_such_post)?;
    Ok(Json(post_json(&post)))
}

async fn take_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let post = state
        .work
        .take(&state.accounts, &id, &member, now)
        .map_err(|error| {
            if error == "No such work post." {
                no_such_post()
            } else {
                bad_request(error)
            }
        })?;
    Ok(Json(post_json(&post)))
}

#[derive(Deserialize)]
struct CloseRequest {
    #[serde(default)]
    receipt_ref: Option<String>,
}

async fn close_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<CloseRequest>>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let receipt_ref = body.and_then(|Json(request)| request.receipt_ref);
    let outcome = state
        .work
        .close(&state.accounts, &id, &member, receipt_ref.as_deref(), now)
        .map_err(|error| {
            if error == "No such work post." {
                no_such_post()
            } else {
                bad_request(error)
            }
        })?;
    Ok(Json(json!({
        "post": post_json(&outcome.post),
        "record": outcome.record.as_ref().map(record_json),
        "close_pending": outcome.record.is_none()
            && outcome.post.state == crate::work::WorkState::Taken,
    })))
}

async fn withdraw_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let post = state
        .work
        .withdraw(&state.accounts, &id, &member, now)
        .map_err(|error| {
            if error == "No such work post." {
                no_such_post()
            } else {
                bad_request(error)
            }
        })?;
    Ok(Json(post_json(&post)))
}

/// One member's Work Records (§4.1.1): public by default — any
/// member may read another member's acts. The answer is a list
/// of acts, newest first. It is never a number or a score.
async fn list_records(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let (_member, _now) = member(&state, &headers)?;
    let Some(target) = query.get("member") else {
        return Err(bad_request(
            "Say which member's work records you want.".to_string(),
        ));
    };
    let target = target.trim().to_lowercase();
    if !state.accounts.member_exists(&target) {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            format!("No member named '{target}' stands in this house."),
        ));
    }
    let records = state.work.records_for(&target).map_err(server_error)?;
    let records: Vec<Value> = records.iter().map(record_json).collect();
    Ok(Json(json!({ "member": target, "records": records })))
}

/// The caller's own Board card (§4.1): their posts in every
/// state, standing next to their Work Records — the
/// witnessed-history link in W1 is this one answer.
async fn mine(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let posts = state.work.posts_by(&member).map_err(server_error)?;
    let records = state.work.records_for(&member).map_err(server_error)?;
    let posts: Vec<Value> = posts.iter().map(post_json).collect();
    let records: Vec<Value> = records.iter().map(record_json).collect();
    Ok(Json(json!({ "posts": posts, "records": records })))
}
