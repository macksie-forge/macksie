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
//! `family_circle`), and nothing else.
//!
//! Slice 3 stands the public gate (§4): the ask, narrow, and
//! flag roads, and the members' public shelf. A photograph
//! goes public only through the Round Table — the owner, or
//! a child's linked parent, asks; the house's first look
//! (crate::photoscreen) flags and never clears; a photo case
//! opens on the Table; the verdict executes in
//! `routes::table`. The public shelf shows only cleared
//! photographs, and only to members — the no-account porch
//! museum is the website lane's, not this room's.
//!
//! Slice 4 stands the game layer (§1, §5, §6): the quest
//! roads (standing quests, offering, answering), the family
//! shelves with their shaped holes, the pile on a kind page
//! (a number for grown readers, no number at all for a
//! family account), and the museum push — the porch museum's
//! Core half, fired at startup and whenever the public shelf
//! changes (a verdict lands, a flag, a narrow, a drop, a
//! merge), mirroring the meetings announcement's discipline:
//! quiet without an entrance, best-effort always.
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
//!
//! The portrait making (§2, the last piece of §8): three
//! further roads belong not to a member but to the portrait
//! hand — a neighbour process on the member's own node (the
//! `macksie-portrait-hand` bin) — and they open only under
//! the bridge word, the node's own operator word, compared
//! the way the entrance compares it. The hand reads the work
//! list, takes one ask's source photograph (released only
//! after the house's first look has read it: a photograph it
//! cannot read, or one where a person may stand, is held
//! back in the store and its bytes never leave the node),
//! and lands the made portrait through the Library's own
//! door, where the store records it beside the original.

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
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/teddy", get(read_shelf))
        .route("/api/v1/teddy/catalog", post(catalog))
        .route("/api/v1/teddy/edit", post(edit))
        .route("/api/v1/teddy/portrait", post(portrait))
        .route("/api/v1/teddy/portrait-queue", get(portrait_queue))
        .route("/api/v1/teddy/portrait-source", get(portrait_source))
        .route("/api/v1/teddy/portrait-fulfill", post(portrait_fulfill))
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
        .route("/api/v1/teddy/ask", post(ask_public))
        .route("/api/v1/teddy/narrow", post(narrow))
        .route("/api/v1/teddy/flag", post(flag_photo))
        .route("/api/v1/teddy/public", get(public_shelf))
        .route("/api/v1/teddy/quests", get(read_quests))
        .route("/api/v1/teddy/quests/offer", post(offer_quest))
        .route("/api/v1/teddy/quests/answer", post(answer_quest))
        .route("/api/v1/teddy/shelves", get(read_shelves))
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
async fn read_shelf(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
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
    Ok(Json(
        json!({ "specimen": state.teddy.specimen_json(&specimen) }),
    ))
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
    Ok(Json(
        json!({ "specimen": state.teddy.specimen_json(&specimen) }),
    ))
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
    Ok(Json(
        json!({ "specimen": state.teddy.specimen_json(&specimen) }),
    ))
}

/// The bridge word, or the portrait hand's roads stay shut:
/// the node's own operator word, held by the accounts store,
/// compared without an early exit — the same discipline the
/// entrance's museum publish keeps. No word set on this node
/// means no hand can work here at all.
fn bridge_word_ok(state: &AppState, headers: &HeaderMap) -> bool {
    let Some(want) = state.accounts.bridge_secret_value() else {
        return false;
    };
    let Some(got) = headers
        .get("x-bridge-secret")
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let (a, b) = (got.as_bytes(), want.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn bridge_gate(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
    if bridge_word_ok(state, headers) {
        Ok(())
    } else {
        Err(api_error(
            StatusCode::UNAUTHORIZED,
            "That word does not open this door.",
        ))
    }
}

/// The portrait hand's work list: every queued ask in the
/// order it was made, each with the photograph it is made
/// from. Bridge word only — the list names other members'
/// things, and no member session opens it.
async fn portrait_queue(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    bridge_gate(&state, &headers)?;
    let queued = state.teddy.portrait_queue().map_err(server_error)?;
    let work: Vec<Value> = queued
        .iter()
        .map(|specimen| {
            json!({
                "owner": specimen.owner,
                "id": specimen.id,
                "name": specimen.name,
                "story": specimen.story,
                "source_path": crate::teddy::TeddyStore::portrait_source_path(specimen),
                "queued_at": specimen.portrait_queued_at,
            })
        })
        .collect();
    Ok(Json(json!({ "work": work })))
}

/// Take one ask's source photograph, for the hand to make
/// from. The house's first look reads the photograph here
/// first, as it does at the public gate: it flags and holds,
/// it never clears. A photograph it cannot read, or one
/// where a person may stand, is held in the store with the
/// soft words and its bytes are NOT answered — the maker's
/// hand is never fed a photograph of a person. Print in the
/// background does not hold a portrait: the portrait is the
/// owner's own card art, and the public gate still stands
/// over every public showing of the thing itself.
async fn portrait_source(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    bridge_gate(&state, &headers)?;
    let owner = query.get("owner").cloned().unwrap_or_default();
    let id = query.get("id").cloned().unwrap_or_default();
    let work = state
        .teddy
        .portrait_work(&owner, &id)
        .map_err(store_error)?;
    let source_path = crate::teddy::TeddyStore::portrait_source_path(&work);
    let bytes = photo_bytes(&state, &source_path)?;
    let reading = crate::photoscreen::screen_photo(&bytes);
    if !reading.readable {
        let reason = "The house could not read this photograph, so its portrait \
                      cannot be made from it yet. The photograph itself is \
                      untouched — it still stands on the shelf."
            .to_string();
        state
            .teddy
            .hold_portrait(&owner, &id, &reason)
            .map_err(store_error)?;
        return Ok(Json(json!({ "held": true, "reason": reason })));
    }
    if reading
        .flags
        .iter()
        .any(|flag| flag.contains("a person may be in this photo"))
    {
        let reason = "A person may be in this photograph. A portrait is made \
                      only from a photograph of the thing itself. Add a \
                      photograph of just the thing, and ask again."
            .to_string();
        state
            .teddy
            .hold_portrait(&owner, &id, &reason)
            .map_err(store_error)?;
        return Ok(Json(json!({ "held": true, "reason": reason })));
    }
    Ok(Json(json!({
        "owner": work.owner,
        "id": work.id,
        "name": work.name,
        "source_path": source_path,
        "content_type": museum_content_type(&source_path),
        "data": STANDARD.encode(&bytes),
    })))
}

#[derive(Deserialize)]
struct PortraitFulfillRequest {
    owner: String,
    id: String,
    maker: String,
    data: String,
}

/// Land a made portrait. The bytes enter through the
/// Library's own door — its strip, its naming, its index —
/// under `Portraits/` on the pictures shelf, and only then
/// does the record stand ready; a fulfillment for an ask
/// that no longer stands queued lands nothing and refuses
/// with the no-oracle sentence.
async fn portrait_fulfill(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PortraitFulfillRequest>,
) -> ApiResult<Value> {
    bridge_gate(&state, &headers)?;
    let maker = request.maker.trim().to_string();
    if maker.is_empty() || maker.chars().count() > 80 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "A portrait names its maker in a few words.".to_string(),
        ));
    }
    // The ask must stand queued before any byte lands, so a
    // stale fulfillment leaves nothing behind on the shelf.
    state
        .teddy
        .portrait_work(&request.owner, &request.id)
        .map_err(store_error)?;
    let bytes = STANDARD.decode(request.data.as_bytes()).map_err(|_| {
        api_error(
            StatusCode::BAD_REQUEST,
            "That portrait could not be read.".to_string(),
        )
    })?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(api_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "That portrait is larger than a card can hold.".to_string(),
        ));
    }
    let extension = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "jpg"
    } else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "A portrait is a PNG or a JPEG picture.".to_string(),
        ));
    };
    let stem: String = request.id.chars().take(8).collect();
    let name = format!("portrait-{stem}.{extension}");
    let temp = state.library.new_upload_temp();
    std::fs::write(&temp, &bytes).map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The portrait would not rest: {error}"),
        )
    })?;
    let landed =
        state
            .library
            .finish_upload(Shelf::Pictures, &name, Some("Portraits"), &temp, now()?);
    let (landed_path, _size, _stripped) = match landed {
        Ok(landed) => landed,
        Err(error) => {
            let _ = std::fs::remove_file(&temp);
            return Err(api_error(StatusCode::BAD_REQUEST, error));
        }
    };
    let specimen = match state.teddy.fulfill_portrait(
        &request.owner,
        &request.id,
        &landed_path,
        &maker,
        now()?,
    ) {
        Ok(specimen) => specimen,
        Err(error) => {
            // The ask stopped standing between the peek and
            // the landing: take the orphaned bytes back off
            // the shelf rather than leave art no record names.
            if let Some(root) = state.library.root(Shelf::Pictures) {
                let _ = std::fs::remove_file(root.join(&landed_path));
            }
            return Err(store_error(error));
        }
    };
    // A public specimen's new portrait belongs in the museum
    // beside its cleared photographs: push, as every public
    // change pushes.
    spawn_museum_push(&state);
    Ok(Json(
        json!({ "specimen": state.teddy.specimen_json(&specimen) }),
    ))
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
    // A dropped thing leaves the public shelf with it: the
    // porch's museum is stale until the push lands (§6).
    spawn_museum_push(&state);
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
    Ok(Json(
        json!({ "specimen": state.teddy.specimen_json(&specimen) }),
    ))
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
    Ok(Json(
        json!({ "specimen": state.teddy.specimen_json(&specimen) }),
    ))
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
    // Cleared photographs ride a merge onto the survivor:
    // the porch's museum follows (§6).
    spawn_museum_push(&state);
    Ok(Json(
        json!({ "specimen": state.teddy.specimen_json(&specimen) }),
    ))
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
    // The pile (§5): how many public specimens stand placed
    // directly on this kind — a fact about the catalog's
    // fullness for grown readers, and no number at all for a
    // family account: kids see no popularity numbers, ever.
    let kind_value = kind_json(&kind, count);
    let caller_is_family = state
        .accounts
        .family_view(&member)
        .map(|view| view.own_link.is_some())
        .unwrap_or(false);
    // The pile stands on the page, beside the kind — the
    // shape the app's kind-page reader speaks.
    let pile = if caller_is_family {
        Value::Null
    } else {
        json!(state.teddy.public_pile(&kind.id))
    };
    Ok(Json(json!({
        "kind": kind_value,
        "children": children,
        "specimens": specimens,
        "pile": pile,
    })))
}

/// The kind queue — a keeper's reading only: every proposed
/// kind, oldest first, with the keeper's working count.
async fn proposals(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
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

// ---- The public gate (slice 3, §4) ----

#[derive(Deserialize)]
struct PhotoGateRequest {
    id: String,
    photo_path: String,
}

/// Is this member a linked parent of that member? The
/// accounts store's family view is the record: the parent's
/// children are the members whose link names them.
fn is_linked_parent(state: &AppState, parent: &str, owner: &str) -> bool {
    state
        .accounts
        .family_view(parent)
        .map(|view| view.children.iter().any(|child| child.child == owner))
        .unwrap_or(false)
}

/// The gate's hand (§4.2, §5): for an adult's specimen, the
/// owner — or a linked parent of the owner, where one stands.
/// For a CHILD's specimen (its owner carries a family link),
/// the hand is the linked parent's and no one else's — not
/// even the child's own: a child's gates are a parent's
/// deliberate act, widened and narrowed by the parent alone.
/// Anyone else hears the one no-oracle sentence, exactly as
/// if the thing did not stand at all.
fn gate_owner(
    state: &AppState,
    member: &str,
    specimen: &crate::teddy::Specimen,
) -> Result<String, ApiError> {
    let owner_is_child = state
        .accounts
        .family_view(&specimen.owner)
        .map(|view| view.own_link.is_some())
        .unwrap_or(false);
    let hand = if owner_is_child {
        is_linked_parent(state, member, &specimen.owner)
    } else {
        member == specimen.owner || is_linked_parent(state, member, &specimen.owner)
    };
    if hand {
        Ok(specimen.owner.clone())
    } else {
        Err(api_error(
            StatusCode::NOT_FOUND,
            crate::teddy::NO_SUCH_SPECIMEN,
        ))
    }
}

fn specimen_or_none(state: &AppState, id: &str) -> Result<crate::teddy::Specimen, ApiError> {
    state
        .teddy
        .specimen_by_id(id)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, crate::teddy::NO_SUCH_SPECIMEN))
}

/// Read a photo's bytes off the pictures shelf, for the
/// house's first look and for the Hunt's hash. Any failure
/// is the one shelf sentence.
fn photo_bytes(state: &AppState, photo_path: &str) -> Result<Vec<u8>, ApiError> {
    let path = state
        .library
        .resolve_bytes(Shelf::Pictures, photo_path)
        .map_err(|_| {
            api_error(
                StatusCode::BAD_REQUEST,
                "That photo does not stand on the pictures shelf.",
            )
        })?;
    crate::state_seal::read(&path).map_err(|_| {
        api_error(
            StatusCode::BAD_REQUEST,
            "That photo does not stand on the pictures shelf.",
        )
    })
}

/// Ask for one photograph to go public (§4.2). The hand is
/// the owner's, or the linked parent's for a child's thing.
/// The house's first look runs here: it flags, it never
/// clears, and a photo it cannot read is refused outright —
/// no case opens on a photo the house could not look at.
/// The ask opens the photo case on the Table's own
/// machinery, and the record stands waiting on its number.
async fn ask_public(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PhotoGateRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let specimen = specimen_or_none(&state, &request.id)?;
    let owner = gate_owner(&state, &member, &specimen)?;
    let bytes = photo_bytes(&state, &request.photo_path)?;
    let reading = crate::photoscreen::screen_photo(&bytes);
    if !reading.readable {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "The house could not read that photo, so it cannot be asked onto the public shelf. Try another photograph of the thing.",
        ));
    }
    let asked = state
        .teddy
        .begin_ask(
            &owner,
            &member,
            &request.id,
            &request.photo_path,
            reading.flags.clone(),
            now()?,
        )
        .map_err(store_error)?;
    let photo_ref = crate::table::PhotoRef {
        owner: owner.clone(),
        specimen_id: request.id.clone(),
        photo_path: request.photo_path.clone(),
    };
    let case = match state.table.flag_photo(
        &owner,
        &member,
        &asked.name,
        photo_ref,
        &reading.flags,
        "asked onto the public shelf",
        now()?,
    ) {
        Ok(case) => case,
        Err(error) => {
            // The case could not open: the ask is undone, so
            // no photo waits on a case that does not stand.
            let _ = state
                .teddy
                .cancel_ask(&owner, &request.id, &request.photo_path);
            return Err(api_error(StatusCode::BAD_REQUEST, error));
        }
    };
    let stamped = state
        .teddy
        .stamp_case(&owner, &request.id, &request.photo_path, case.id)
        .map_err(server_error)?;
    Ok(Json(json!({
        "specimen": state.teddy.specimen_json(&stamped),
        "case": case,
    })))
}

/// Narrow one photograph back to private (§5): the owner or
/// the linked parent, at any moment, instantly — no case,
/// no permission, no waiting.
async fn narrow(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PhotoGateRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let specimen = specimen_or_none(&state, &request.id)?;
    let owner = gate_owner(&state, &member, &specimen)?;
    let narrowed = state
        .teddy
        .narrow(&owner, &request.id, &request.photo_path)
        .map_err(store_error)?;
    // A narrowed photo leaves the public shelf in this act:
    // the porch's museum follows (§6).
    spawn_museum_push(&state);
    Ok(Json(
        json!({ "specimen": state.teddy.specimen_json(&narrowed) }),
    ))
}

#[derive(Deserialize)]
struct FlagPhotoRequest {
    id: String,
    photo_path: String,
    /// The flag says a child could be known from this photo:
    /// the Hunt's fast lane, not a fresh photo case.
    #[serde(default)]
    child_identifiable: Option<bool>,
}

/// Flag a public photograph (§4.2.4): any member may, and
/// the photo leaves the public shelf in this same act. An
/// ordinary flag opens a fresh photo case; a flag that says
/// a child could be known from the photo opens the Hunt's
/// case instead — its card carries the photo bytes' SHA-256
/// and the child-safety lane, never the photo.
async fn flag_photo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<FlagPhotoRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let specimen = specimen_or_none(&state, &request.id)?;
    let owner = specimen.owner.clone();
    let hunt = request.child_identifiable.unwrap_or(false);
    // The Hunt's hash is taken from the photo's own bytes
    // before anything moves.
    let photo_hash = if hunt {
        let bytes = photo_bytes(&state, &request.photo_path)?;
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(&bytes);
        let mut hex = String::with_capacity(digest.len() * 2);
        for byte in digest {
            hex.push_str(&format!("{byte:02x}"));
        }
        Some(hex)
    } else {
        None
    };
    let flagged = state
        .teddy
        .flag_down(&member, &request.id, &request.photo_path, hunt, now()?)
        .map_err(store_error)?;
    let photo_ref = crate::table::PhotoRef {
        owner: owner.clone(),
        specimen_id: request.id.clone(),
        photo_path: request.photo_path.clone(),
    };
    let case = if let Some(hash) = &photo_hash {
        state
            .table
            .flag_photo_hunt(&owner, &member, photo_ref, hash, now()?)
    } else {
        state.table.flag_photo(
            &owner,
            &member,
            &flagged.name,
            photo_ref,
            &[],
            "flagged down from the public shelf",
            now()?,
        )
    }
    .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    let stamped = state
        .teddy
        .stamp_case(&owner, &request.id, &request.photo_path, case.id)
        .map_err(server_error)?;
    // A flagged photo leaves the public shelf in this act:
    // the porch's museum follows (§6).
    spawn_museum_push(&state);
    Ok(Json(json!({
        "specimen": state.teddy.specimen_json(&stamped),
        "case": case,
    })))
}

/// The public shelf, for members: every specimen with a
/// cleared photograph, shown with only its cleared
/// photographs standing. A photo with no verdict never
/// appears here — the shelf is the gate's answer, whole.
async fn public_shelf(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let _member = member(&state, &headers)?;
    let specimens = state.teddy.public_shelf().map_err(server_error)?;
    let specimens: Vec<Value> = specimens
        .iter()
        .map(|specimen| state.teddy.public_specimen_json(specimen))
        .collect();
    Ok(Json(json!({ "specimens": specimens })))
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

// ---- The game layer (slice 4, §1, §5, §6) ----

/// The quests standing for this member, and the quests they
/// have offered (§1): gentle errands with no streak, no
/// timer, and no expiry. A standing quest carries the
/// member's own answer when they have answered — the
/// answering thing's id and name, and when — and no one
/// else's answers are counted or shown anywhere.
async fn read_quests(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let (standing, offered) = state.teddy.quest_views(&member).map_err(server_error)?;
    let quests: Vec<Value> = standing
        .iter()
        .map(|(quest, answer)| {
            crate::teddy::quest_json(
                quest,
                answer.as_ref().map(|(specimen_id, specimen_name, at)| {
                    json!({
                        "specimen_id": specimen_id,
                        "specimen_name": specimen_name,
                        "at": at,
                    })
                }),
            )
        })
        .collect();
    let offered: Vec<Value> = offered
        .iter()
        .map(|quest| crate::teddy::quest_json(quest, None))
        .collect();
    Ok(Json(json!({ "quests": quests, "offered": offered })))
}

#[derive(Deserialize)]
struct OfferQuestRequest {
    text: String,
    #[serde(default)]
    to: Option<String>,
}

/// Offer a gentle quest (§1): to the whole house, or to one
/// member in particular. The refusals are plain words: no
/// words at all, too many words, a name nobody in this house
/// holds, and — for a child's quests — anyone but their
/// linked parent: a child's quests come from their family.
async fn offer_quest(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<OfferQuestRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    // The words are lawed first, before anything can stand.
    crate::teddy::valid_quest_text(&request.text)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    let offered_to = match &request.to {
        Some(name) if !name.trim().is_empty() => {
            let name = name.trim().to_lowercase();
            if !state.accounts.member_exists(&name) {
                return Err(api_error(
                    StatusCode::BAD_REQUEST,
                    "There is no member by that name in this house.",
                ));
            }
            let target_is_family = state
                .accounts
                .family_view(&name)
                .map(|view| view.own_link.is_some())
                .unwrap_or(false);
            if target_is_family && !is_linked_parent(&state, &member, &name) {
                return Err(api_error(
                    StatusCode::BAD_REQUEST,
                    "Quests for a child come from their family.",
                ));
            }
            Some(name)
        }
        _ => None,
    };
    let quest = state
        .teddy
        .offer_quest(&member, &request.text, offered_to, now()?)
        .map_err(store_error)?;
    Ok(Json(
        json!({ "quest": crate::teddy::quest_json(&quest, None) }),
    ))
}

#[derive(Deserialize)]
struct AnswerQuestRequest {
    quest_id: String,
    specimen_id: String,
}

/// Answer a quest with one of the member's own things (§1):
/// the thing's card carries the quest's mark from here on.
/// An unknown quest, a quest not standing for the caller,
/// and a thing that is not theirs all hear the one no-oracle
/// sentence; a quest answered already refuses in plain
/// words, naming the thing that carries its mark.
async fn answer_quest(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AnswerQuestRequest>,
) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let at = now()?;
    let (specimen, quest) = state
        .teddy
        .answer_quest(&member, &request.quest_id, &request.specimen_id, at)
        .map_err(store_error)?;
    Ok(Json(json!({
        "specimen": state.teddy.specimen_json(&specimen),
        "quest": crate::teddy::quest_json(&quest, Some(json!({
            "specimen_id": specimen.id,
            "specimen_name": specimen.name,
            "at": at,
        }))),
    })))
}

/// Family shelves with shaped holes (§1): the member's own
/// shelf and the family's, side by side. A shelf is a kind
/// with children; a hole is lit when the scope's things
/// include one placed on that kind or anywhere beneath it.
async fn read_shelves(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let member = member(&state, &headers)?;
    let circle = state.accounts.family_circle(&member);
    let mut family = vec![member.clone()];
    family.extend(circle);
    let (mine, family_shelves) = state
        .teddy
        .shelves(std::slice::from_ref(&member), &family)
        .map_err(server_error)?;
    Ok(Json(json!({
        "mine": shelves_json(&mine),
        "family": shelves_json(&family_shelves),
    })))
}

fn shelves_json(shelves: &[crate::teddy::Shelf]) -> Vec<Value> {
    shelves
        .iter()
        .map(|shelf| {
            json!({
                "kind_id": shelf.kind.id,
                "name": shelf.kind.name,
                "holes": shelf.holes.iter().map(|hole| {
                    json!({
                        "kind_id": hole.kind.id,
                        "name": hole.kind.name,
                        "lit": hole.lit,
                    })
                }).collect::<Vec<Value>>(),
            })
        })
        .collect()
}

/// A museum photograph's content type, by its path: the
/// gate's screen reads JPEG and PNG, so a cleared photograph
/// is one of the two, and its name says which.
fn museum_content_type(photo_path: &str) -> &'static str {
    let name = photo_path.rsplit('/').next().unwrap_or(photo_path);
    let extension = name.rsplit('.').next().unwrap_or("");
    if extension.eq_ignore_ascii_case("png") {
        "image/png"
    } else {
        "image/jpeg"
    }
}

/// Push the museum to the porch (§6): the Core's half of the
/// porch museum. It mirrors the meetings announcement's
/// discipline exactly — a no-op when the entrance is not
/// named, the bridge word from the accounts store (a stderr
/// note when it is unset), and best-effort always: a failed
/// push is a note on stderr, never a failed road. The
/// catalog is the museum view; the photographs ride as
/// their museum keys with their bytes, resolved through the
/// pictures shelf the same way the gate resolves them — and
/// a photograph whose bytes cannot be read is left out of
/// the push, with a line on stderr saying so.
pub(crate) async fn push_museum(state: &AppState) {
    let Some(base) = state.entrance_base_url.as_deref() else {
        return;
    };
    let Some(secret) = state.accounts.bridge_secret_value() else {
        eprintln!("museum: no bridge word set; the museum was not pushed");
        return;
    };
    let catalog = state.teddy.museum_view(now().unwrap_or(0));
    let mut photos = Vec::new();
    for (key, owner, photo_path) in state.teddy.museum_photo_refs() {
        let bytes = state
            .library
            .resolve_bytes(Shelf::Pictures, &photo_path)
            .and_then(|resolved| {
                crate::state_seal::read(&resolved).map_err(|error| error.to_string())
            });
        // The Meet ladder holds on the porch too (founder
        // rule, 2026-11-30; see `crate::meet_photo`): a
        // photograph that is its owner's Meet photo rides the
        // push only as the mosaicked derivative — the porch
        // is read by strangers, who stand at zero exchanges
        // with everyone.
        let bytes = match bytes {
            Ok(bytes)
                if state
                    .accounts
                    .meet_photo(&owner)
                    .map(|meet| meet == photo_path)
                    .unwrap_or(false) =>
            {
                crate::meet_photo::mosaic_photo(&bytes)
            }
            other => other,
        };
        match bytes {
            Ok(bytes) => photos.push(json!({
                "key": key,
                "content_type": museum_content_type(&photo_path),
                "data": STANDARD.encode(&bytes),
            })),
            Err(_) => {
                eprintln!(
                    "museum: the photo {photo_path} of {owner} could not be read; it was left out of the push"
                );
            }
        }
    }
    let url = format!("{}/internal/museum/publish", base.trim_end_matches('/'));
    let body = json!({ "catalog": catalog, "photos": photos });
    let sent = state
        .http
        .post(&url)
        .header("X-Bridge-Secret", secret)
        .json(&body)
        .timeout(std::time::Duration::from_secs(3))
        .send()
        .await;
    match sent {
        Ok(response) if response.status().is_success() => {}
        Ok(response) => {
            eprintln!(
                "museum: the entrance answered {} to the museum push",
                response.status()
            );
        }
        Err(error) => {
            eprintln!("museum: the museum could not be pushed ({error})");
        }
    }
}

/// Fire the museum push off a road's back (§6): the public
/// shelf changed, so the porch's copy is stale until this
/// lands — and the road never waits on it.
pub(crate) fn spawn_museum_push(state: &Arc<AppState>) {
    let state = state.clone();
    tokio::spawn(async move {
        push_museum(&state).await;
    });
}
