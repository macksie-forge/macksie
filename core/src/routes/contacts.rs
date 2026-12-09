//! The Contacts roads (run #9, Lane A): the member's own
//! private address book.
//!
//! PRIVATE BY NATURE: every handler resolves the member from
//! the accounts access token (the planner roads'
//! `session_member` pattern) and acts only as that member, on
//! that member's own contacts. Another member's contact id
//! answers 404 with the same plain sentence as an id that does
//! not stand — no oracle. Nothing here is indexed and no answer
//! feeds a search surface. The paths are registered auth-exempt
//! in the local router's fail-closed set, like the planner
//! roads: the member token is the credential, checked in every
//! handler. Local listener only.

use crate::contacts::{BATCH_MAX, ContactInput, contact_json};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/contacts", get(list_contacts).post(create_contact))
        .route("/api/v1/contacts/import", post(import_contacts))
        .route("/api/v1/contacts/{id}", get(contact_detail))
        .route("/api/v1/contacts/{id}/edit", post(edit_contact))
        .route("/api/v1/contacts/{id}/remove", post(remove_contact))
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
    now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))
}
fn member(state: &AppState, headers: &HeaderMap) -> Result<(String, u64), ApiError> {
    let n = now()?;
    let m = session_member(state, headers, n)?;
    Ok((m, n))
}
fn bad_request(e: String) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, e)
}
fn server_error(e: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, e)
}
fn store_error(e: String) -> ApiError {
    if e == crate::contacts::no_such_contact() {
        api_error(StatusCode::NOT_FOUND, e)
    } else {
        bad_request(e)
    }
}

async fn list_contacts(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let contacts = state.contacts.list_for(&member).map_err(server_error)?;
    let contacts: Vec<Value> = contacts.iter().map(contact_json).collect();
    Ok(Json(json!({ "contacts": contacts })))
}

async fn create_contact(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ContactInput>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let c = state
        .contacts
        .create(&member, &req, now)
        .map_err(store_error)?;
    Ok(Json(contact_json(&c)))
}

async fn contact_detail(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let c = state
        .contacts
        .contact_for_owner(&id, &member)
        .map_err(server_error)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, crate::contacts::no_such_contact()))?;
    Ok(Json(contact_json(&c)))
}

#[derive(Deserialize)]
struct EditContactRequest {
    name: Option<String>,
    phones: Option<Vec<String>>,
    emails: Option<Vec<String>>,
    #[serde(default, deserialize_with = "double_option")]
    address: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    note: Option<Option<String>>,
}
fn double_option<'de, D, T>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    Option::<T>::deserialize(de).map(Some)
}

async fn edit_contact(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<EditContactRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let c = state
        .contacts
        .edit_partial(
            &member,
            &id,
            req.name.as_deref(),
            req.phones.as_deref(),
            req.emails.as_deref(),
            req.address,
            req.note,
            now,
        )
        .map_err(store_error)?;
    Ok(Json(contact_json(&c)))
}

async fn remove_contact(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    state
        .contacts
        .remove(&member, &id, now)
        .map_err(store_error)?;
    Ok(Json(json!({ "removed": true })))
}

#[derive(Deserialize)]
struct ImportRequest {
    contacts: Vec<ContactInput>,
}

/// Batch import: the member's own authenticated session only.
/// At most BATCH_MAX (500) contacts per call — a larger phone
/// book is split by the client into several calls. The whole
/// batch is validated first; one bad entry refuses it all.
async fn import_contacts(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ImportRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    if req.contacts.len() > BATCH_MAX {
        return Err(bad_request(format!(
            "A batch import carries at most {BATCH_MAX} contacts."
        )));
    }
    let created = state
        .contacts
        .import_batch(&member, &req.contacts, now)
        .map_err(store_error)?;
    let contacts: Vec<Value> = created.iter().map(contact_json).collect();
    Ok(Json(
        json!({ "imported": created.len(), "contacts": contacts }),
    ))
}
