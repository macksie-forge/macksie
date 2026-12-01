//! The Teddy Quest roads (TEDDY-QUEST.md §8, slices 1–2):
//! the shelf — catalog a photographed thing, read the shelf,
//! rename and retell, ask for a portrait, take a thing down —
//! and the kind-tree: place a thing on its shelf, add another
//! photograph of it, merge two records of one thing, walk the
//! tree and the kind pages, and the keeper's work of
//! confirming and merging kinds and opening the keeping to
//! other members.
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
//! `family_circle`), and nothing else: there is no public road
//! of any kind.
//!
//! The photo is the Library's: cataloging and adding a photo
//! first prove the named photo stands on the pictures shelf
//! as an image — the app uploaded it through the library
//! upload road, where EXIF is stripped at the door — and only
//! then does the record stand here. Dropping a specimen never
//! touches the photo.
//!
//! Kind-keeping: founding members keep kinds by birth; the
//! founders may open the keeping to other members (the
//! keepers road). Only a keeper sees the kind queue and
//! confirms or merges kinds; only a founding member grants
//! or lifts the keeping.

use crate::library::Shelf;
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use crate::teddy::{CatalogPlacement, kind_json};
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/teddy", get(read_shelf))
        .route("/api/v1/teddy/catalog", post(catalog))
        .route("/api/v1/teddy/edit", post(edit))
        .route("/api/v1/teddy/portrait", post(portrait))
        .route("/api/v1/teddy/drop", post(drop))
        .route("/api/v1/teddy/place", post(place))
        .route("/api/v1/teddy/add-photo", post(add_photo))
        .route("/api/v1/teddy/merge", post(merge))
        .route("/api/v1/teddy/tree", get(tree))
        .route("/api/v1/teddy/kind", get(kind_page))
        .route("/api/v1/teddy/proposals", get(proposals))
        .route("/api/v1/teddy/kinds/confirm", post(confirm_kind))
        .route("/api/v1/teddy/kinds/merge", post(merge_kinds))
        .route("/api/v1/teddy/keepers", post(keepers))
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
/// and the shelf sentence are 404s, and every other plain
/// refusal is a 400.
fn store_error(error: String) -> ApiError {
    if error == crate::teddy::NO_SUCH_SPECIMEN || error == crate::teddy::NO_SUCH_KIND {
        api_error(StatusCode::NOT_FOUND, error)
    } else {
        api_error(StatusCode::BAD_REQUEST, error)
    }
}

/// Whether this member keeps kinds, and whether they are a
/// founding member: founders keep by birth, and the store's
/// granted keepers stand beside them.
fn keeper_flags(state: &AppState, member: &str) -> (bool, bool) {
    let founder = state.accounts.is_founding(member);
    (state.teddy.is_keeper(member, founder), founder)
}

/// Prove a photo before a record may stand on it: the
/// pictures shelf must be lit, the path must resolve on it,
/// and the file must be an image — any failure is the one
/// sentence, so the road never says which check failed.
fn prove_photo(state: &AppState, photo_path: &str) -> Result<(), ApiError> {
    let photo_name = photo_path.rsplit('/').next().unwrap_or(photo_path);
    let photo_stands = state.library.is_lit(Shelf::Pictures)
        && state
            .library
            .resolve_bytes(Shelf::Pictures, photo_path)
            .is_ok()
        && crate::library::kind_for(photo_name) == "image";
    if !photo_stands {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "That photo does not stand on the pictures shelf.",
        ));
    }
    Ok(())
}

/// The shelf as this member sees it: their own specimens and
/// their family circle's, newest first — and who the reader
/// is in the kind-tree's keeping.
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
    let specimens: Vec<Value> = specimens
        .iter()
        .map(|specimen| state.teddy.specimen_json(specimen))
        .collect();
    let (keeper, founder) = keeper_flags(&state, &member);
    Ok(Json(json!({
        "specimens": specimens,
        "you": { "keeper": keeper, "founder": founder },
    })))
}

#[derive(Deserialize)]
struct NewKindRequest {
    name: String,
    #[serde(default)]
    parent_id: Option<String>,
    #[serde(default)]
    line: String,
}

#[derive(Deserialize)]
struct CatalogRequest {
    photo_path: String,
    name: String,
    story: String,
    #[serde(default)]
    kind_id: Option<String>,
    #[serde(default)]
    new_kind: Option<NewKindRequest>,
}

/// Catalog a photographed thing. The photo is proved first,
/// exactly as the record has always required; then the thing
/// takes its place — under a standing kind, under a kind
/// proposed in the same breath, or on no shelf yet.
async fn catalog(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CatalogRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    prove_photo(&state, &request.photo_path)?;
    if request.kind_id.is_some() && request.new_kind.is_some() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Give the thing one shelf: a standing shelf, or a new one — not both.",
        ));
    }
    let placement = if let Some(kind_id) = request.kind_id {
        CatalogPlacement::Under(kind_id)
    } else if let Some(new_kind) = request.new_kind {
        CatalogPlacement::Propose {
            name: new_kind.name,
            parent_id: new_kind.parent_id,
            line: new_kind.line,
        }
    } else {
        CatalogPlacement::None
    };
    let specimen = state
        .teddy
        .catalog(
            &member,
            &request.photo_path,
            &request.name,
            &request.story,
            placement,
            now()?,
        )
        .map_err(store_error)?;
    Ok(Json(json!({ "specimen": state.teddy.specimen_json(&specimen) })))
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
    Ok(Json(json!({ "specimen": state.teddy.specimen_json(&specimen) })))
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
    Ok(Json(json!({ "specimen": state.teddy.specimen_json(&specimen) })))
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

#[derive(Deserialize)]
struct PlaceRequest {
    id: String,
    kind_id: String,
}

/// Place a thing on its shelf — the owner's act only. The
/// move stands on the specimen's record.
async fn place(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PlaceRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let specimen = state
        .teddy
        .place(&member, &request.id, &request.kind_id, now()?)
        .map_err(store_error)?;
    Ok(Json(json!({ "specimen": state.teddy.specimen_json(&specimen) })))
}

#[derive(Deserialize)]
struct AddPhotoRequest {
    id: String,
    photo_path: String,
}

/// Add another photograph of the same thing. The photo is
/// proved on the pictures shelf first, exactly like
/// cataloging; the card keeps the new photograph's year.
async fn add_photo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AddPhotoRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    prove_photo(&state, &request.photo_path)?;
    let specimen = state
        .teddy
        .add_photo(&member, &request.id, &request.photo_path, now()?)
        .map_err(store_error)?;
    Ok(Json(json!({ "specimen": state.teddy.specimen_json(&specimen) })))
}

#[derive(Deserialize)]
struct MergeRequest {
    id: String,
    into_id: String,
}

/// Merge one of the owner's things into another of the
/// owner's things: the survivor answers.
async fn merge(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<MergeRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let specimen = state
        .teddy
        .merge_specimens(&member, &request.id, &request.into_id, now()?)
        .map_err(store_error)?;
    Ok(Json(json!({ "specimen": state.teddy.specimen_json(&specimen) })))
}

/// The whole kind-tree as this member sees it: every standing
/// kind, each counting only the specimens this member may
/// see, and whether the reader keeps kinds.
async fn tree(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let circle = state.accounts.family_circle(&member);
    let kinds = state.teddy.tree(&member, &circle).map_err(server_error)?;
    let kinds: Vec<Value> = kinds
        .iter()
        .map(|(kind, count)| kind_json(kind, *count))
        .collect();
    let (keeper, _founder) = keeper_flags(&state, &member);
    Ok(Json(json!({ "kinds": kinds, "keeper": keeper })))
}

/// One kind's page: the kind, its standing children, and the
/// specimens standing directly under it that this member may
/// see, newest first.
async fn kind_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let circle = state.accounts.family_circle(&member);
    let id = query.get("id").cloned().unwrap_or_default();
    let (kind, count, children, specimens) = state
        .teddy
        .kind_page(&member, &circle, &id)
        .map_err(store_error)?;
    let children: Vec<Value> = children
        .iter()
        .map(|(child, count)| kind_json(child, *count))
        .collect();
    let specimens: Vec<Value> = specimens
        .iter()
        .map(|specimen| state.teddy.specimen_json(specimen))
        .collect();
    Ok(Json(json!({
        "kind": kind_json(&kind, count),
        "children": children,
        "specimens": specimens,
    })))
}

/// The kind queue — a keeper's reading only: every proposed
/// kind, oldest first, with the keeper's working count.
async fn proposals(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let (keeper, _founder) = keeper_flags(&state, &member);
    if !keeper {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only a keeper of kinds can see the kind queue.",
        ));
    }
    let proposals = state.teddy.proposals().map_err(server_error)?;
    let proposals: Vec<Value> = proposals
        .iter()
        .map(|(kind, count)| kind_json(kind, *count))
        .collect();
    Ok(Json(json!({ "proposals": proposals })))
}

#[derive(Deserialize)]
struct ConfirmKindRequest {
    id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    parent_id: Option<String>,
}

/// Confirm a proposed kind — a keeper's act, with the
/// keeper's rename and re-place riding in the same breath.
async fn confirm_kind(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ConfirmKindRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let (keeper, _founder) = keeper_flags(&state, &member);
    if !keeper {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only a keeper of kinds can do that.",
        ));
    }
    let kind = state
        .teddy
        .confirm_kind(
            &member,
            &request.id,
            request.name,
            request.parent_id,
            now()?,
        )
        .map_err(store_error)?;
    let count = state.teddy.specimen_count(&kind.id);
    Ok(Json(json!({ "kind": kind_json(&kind, count) })))
}

#[derive(Deserialize)]
struct MergeKindsRequest {
    from_id: String,
    into_id: String,
}

/// Merge one kind into another — a keeper's act. The
/// standing kind answers.
async fn merge_kinds(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<MergeKindsRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let (keeper, _founder) = keeper_flags(&state, &member);
    if !keeper {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only a keeper of kinds can do that.",
        ));
    }
    let kind = state
        .teddy
        .merge_kinds(&member, &request.from_id, &request.into_id, now()?)
        .map_err(store_error)?;
    let count = state.teddy.specimen_count(&kind.id);
    Ok(Json(json!({ "kind": kind_json(&kind, count) })))
}

#[derive(Deserialize)]
struct KeepersRequest {
    member: String,
    grant: bool,
}

/// Open kind-keeping to another member, or lift it — a
/// founding member's act only.
async fn keepers(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<KeepersRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    if !state.accounts.is_founding(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only a founding member can open kind-keeping to another member.",
        ));
    }
    let keepers = if request.grant {
        state.teddy.grant_keeper(&request.member)
    } else {
        state.teddy.lift_keeper(&request.member)
    }
    .map_err(server_error)?;
    Ok(Json(json!({ "ok": true, "keepers": keepers })))
}
