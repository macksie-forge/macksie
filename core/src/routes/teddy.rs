//! The Teddy Quest roads (TEDDY-QUEST.md §8, slice 1):
//! Scarlett's shelf — catalog a photographed thing, read the
//! shelf, rename and retell, ask for a portrait, take a thing
//! down.
//!
//! Session-bound, members only, like the wall/planner roads:
//! every handler resolves the member from the accounts access
//! token (the `session_member` pattern) and acts only as that
//! member. The paths are registered auth-exempt in the local
//! router's fail-closed set, like the wall roads: the member
//! token is the credential, checked in every handler. Local
//! listener only.
//!
//! There is NO family gate here — family accounts are the
//! point of this room. What a member sees is their own shelf
//! plus their family circle's (the accounts store's
//! `family_circle`), and nothing else: slice 1 has no public
//! road of any kind.
//!
//! The photo is the Library's: cataloging first proves the
//! named photo stands on the pictures shelf as an image —
//! the app uploaded it through the library upload road, where
//! EXIF is stripped at the door — and only then does the
//! record stand here. Dropping a specimen never touches the
//! photo.

use crate::library::Shelf;
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use crate::teddy::specimen_json;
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
        .route("/api/v1/teddy", get(read_shelf))
        .route("/api/v1/teddy/catalog", post(catalog))
        .route("/api/v1/teddy/edit", post(edit))
        .route("/api/v1/teddy/portrait", post(portrait))
        .route("/api/v1/teddy/drop", post(drop))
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

fn member(state: &AppState, headers: &HeaderMap) -> Result<String, ApiError> {
    session_member(state, headers, now()?)
}

fn server_error(error: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

/// A store error shaped for the roads: the no-oracle sentence
/// is a 404, and every other plain refusal is a 400.
fn store_error(error: String) -> ApiError {
    if error == crate::teddy::NO_SUCH_SPECIMEN {
        api_error(StatusCode::NOT_FOUND, error)
    } else {
        api_error(StatusCode::BAD_REQUEST, error)
    }
}

/// The shelf as this member sees it: their own specimens and
/// their family circle's, newest first.
async fn read_shelf(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let circle = state.accounts.family_circle(&member);
    let specimens = state
        .teddy
        .visible(&member, &circle)
        .map_err(server_error)?;
    let specimens: Vec<Value> = specimens.iter().map(specimen_json).collect();
    Ok(Json(json!({ "specimens": specimens })))
}

#[derive(Deserialize)]
struct CatalogRequest {
    photo_path: String,
    name: String,
    story: String,
}

/// Catalog a photographed thing. The photo is proved first:
/// the pictures shelf must be lit, the path must resolve on
/// it, and the file must be an image — any failure is the one
/// sentence, so the road never says which check failed.
async fn catalog(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CatalogRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let photo_name = request
        .photo_path
        .rsplit('/')
        .next()
        .unwrap_or(&request.photo_path);
    let photo_stands = state.library.is_lit(Shelf::Pictures)
        && state
            .library
            .resolve_bytes(Shelf::Pictures, &request.photo_path)
            .is_ok()
        && crate::library::kind_for(photo_name) == "image";
    if !photo_stands {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "That photo does not stand on the pictures shelf.",
        ));
    }
    let specimen = state
        .teddy
        .catalog(
            &member,
            &request.photo_path,
            &request.name,
            &request.story,
            now()?,
        )
        .map_err(store_error)?;
    Ok(Json(json!({ "specimen": specimen_json(&specimen) })))
}

#[derive(Deserialize)]
struct EditRequest {
    id: String,
    name: String,
    story: String,
}

/// Rename a thing and retell its story — the owner's act only.
async fn edit(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<EditRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let specimen = state
        .teddy
        .edit(&member, &request.id, &request.name, &request.story)
        .map_err(store_error)?;
    Ok(Json(json!({ "specimen": specimen_json(&specimen) })))
}

#[derive(Deserialize)]
struct IdRequest {
    id: String,
}

/// Ask for the thing's portrait: the ask queues, and asking
/// again answers as it stands.
async fn portrait(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<IdRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let specimen = state
        .teddy
        .queue_portrait(&member, &request.id, now()?)
        .map_err(store_error)?;
    Ok(Json(json!({ "specimen": specimen_json(&specimen) })))
}

/// Take a thing off the shelf. Only the record goes — the
/// photo is the Library's and stays where it stands.
async fn drop(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<IdRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    state
        .teddy
        .drop(&member, &request.id)
        .map_err(store_error)?;
    Ok(Json(json!({ "ok": true })))
}
