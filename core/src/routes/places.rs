//! Places routes — the Commons world tree over the wire
//! (COMMONS-WORLD.md Slice 1, the lit path).
//!
//! Member-session roads, like the Benevolence roads: every
//! handler resolves the member from the accounts access token
//! and acts only as that member, so these paths are exempt from
//! the node bearer <redacted> in the local router's fail-closed
//! exempt set (see `is_auth_exempt` in `server.rs`). The tree,
//! mine, and declare paths are exact; the room and board paths
//! ride the `/api/v1/places/` prefix because the place id —
//! colons and all — is part of them.
//!
//! When this house holds no World Pack, every road answers the
//! one plain sentence (`places::NOT_SHELVED`) and nothing else
//! in the house is affected.
//!
//! The room reading (§3.3, §4.2, §5): the door (name, level,
//! parent chain), the state in the design's words (dark / lit /
//! dormant, with the fine light word — first light, hearth,
//! village, chapter, city in full, on a lit path), the member
//! count AS A NUMBER, and the people shelf as a count only:
//! below 33 members no name is ever assembled into a roster,
//! and above it only the butterflies of members who chose to
//! be listed would stand — no listing switch exists yet, so
//! the listed shelf stands honestly empty at every size. The
//! furniture is stubbed honestly: the place board (founded at
//! the waking on the Plaza substrate, kind "place", addressed
//! by the place id), the Benevolence slot (the place's board
//! id where a board stands — Crestview's B1 board — and null
//! everywhere else), the Table chapter (in trust until a place
//! seats its own at 33, §5.3 — chapter seating is Slice 3),
//! topic boards (none hosted yet), and the ledger window
//! (empty until the place's first case).
//!
//! Who may post to a place board is §3.4's rule: members who
//! belong to the place — they declared it, or it is an ancestor
//! of a place they declared (§4.1: ancestors are automatic).
//! A dark place's board exists and is honest-empty: any member
//! may read it; nobody may post, because nobody belongs yet.
//!
//! Family accounts are refused at declare with the family
//! sentence (KIDS-MODE.md: the Commons is not a room of the
//! family version; a kid's leaf is the family's business).
//! Place READING follows the grown-up roads for every member.

use crate::places::{DeclaredPlaces, PlaceLight, PlacesStore, WorldTree};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/places/tree", get(tree))
        .route("/api/v1/places/mine", get(mine))
        .route("/api/v1/places/declare", post(declare))
        .route("/api/v1/places/{id}", get(room))
        .route(
            "/api/v1/places/{id}/board",
            get(read_board).post(post_to_board),
        )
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

/// The house's tree, or the one plain not-shelved sentence.
fn shelved(state: &AppState) -> Result<&Arc<WorldTree>, ApiError> {
    state
        .places_tree
        .as_ref()
        .ok_or_else(|| api_error(StatusCode::SERVICE_UNAVAILABLE, crate::places::NOT_SHELVED))
}

/// One place as the roads speak of it: its door.
fn door_json(tree: &WorldTree, place_id: &str) -> Value {
    let node = tree.get(place_id).expect("validated place");
    json!({
        "id": node.id,
        "name": node.name,
        "level": node.level,
        "retired": node.retired,
    })
}

/// A place's light + count, read from the store against the tree.
fn light_of(
    store: &PlacesStore,
    tree: &WorldTree,
    place_id: &str,
) -> Result<(PlaceLight, usize), ApiError> {
    store.light(tree, place_id).map_err(server_error)
}

/// The room reading for one place (§3.3's furniture, §4.2's
/// people shelf, §5's light) — shared by the room road and
/// embedded nowhere else.
fn room_json(state: &AppState, tree: &WorldTree, place_id: &str) -> Result<Value, ApiError> {
    tree.get(place_id).ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "That place is not on the tree. The tree holds the places the World Pack names.",
        )
    })?;
    let (light, count) = light_of(&state.places, tree, place_id)?;
    let activation = state.places.activation(place_id).map_err(server_error)?;
    let ancestors: Vec<Value> = tree
        .ancestors_of(place_id)
        .iter()
        .map(|ancestor| door_json(tree, &ancestor.id))
        .collect();
    // The Benevolence slot (§3.3): the place's board id where a
    // board stands there, null until one does. The board record
    // carries both addresses (§1's reconciliation): the tree id
    // it is addressed by, and the board's own name.
    let benevolence = match state
        .benevolence
        .board_place_id(crate::benevolence::PLACE)
        .map_err(server_error)?
    {
        Some(board_place) if board_place == place_id => {
            json!(crate::benevolence::PLACE)
        }
        _ => Value::Null,
    };
    Ok(json!({
        "place": door_json(tree, place_id),
        "ancestors": ancestors,
        "state": light.state(),
        "light": light.word(count),
        "member_count": count,
        "people": {
            // §4.2: counts only under 33; above 33, only the
            // butterflies of members who chose to be listed —
            // and no listing switch exists yet, so the listed
            // shelf stands honestly empty at every size.
            "count": count,
            "listed": [],
        },
        "woken_at": activation.as_ref().and_then(|record| record.woken_at),
        "dormant": activation.as_ref().map(|record| record.dormant).unwrap_or(false),
        "furniture": {
            "place_board": {
                "kind": "place",
                "address": place_id,
                "topic_id": activation.as_ref().and_then(|record| record.board_topic_id.clone()),
            },
            "benevolence": benevolence,
            "table_chapter": if count >= 33 { "may seat its own chapter" } else { "held in trust by the founding Table" },
            "topic_boards": [],
            "ledger_window": { "entries": 0 },
        },
        "benevolence": benevolence,
    }))
}

/// Found a place's board on the Plaza substrate if it has none
/// yet, and return its topic id. The board's address is the
/// place id; the topic is the machinery it rides (§9: a seed
/// board is addressed by a gift, a place board by a place —
/// one substrate).
fn ensure_board(
    state: &AppState,
    tree: &WorldTree,
    place_id: &str,
    founder: &str,
    now: u64,
) -> Result<Option<String>, ApiError> {
    let activation = state.places.activation(place_id).map_err(server_error)?;
    if let Some(record) = &activation {
        if let Some(topic_id) = &record.board_topic_id {
            return Ok(Some(topic_id.clone()));
        }
    }
    // Only a lit (or once-lit) place has a board standing; a
    // dark place's board exists as the honest-empty reading
    // and is founded at its waking.
    let is_awake = activation
        .as_ref()
        .map(|record| record.woken_at.is_some())
        .unwrap_or(false);
    if !is_awake {
        return Ok(None);
    }
    let node = tree.get(place_id).ok_or_else(|| {
        api_error(StatusCode::NOT_FOUND, "That place is not on the tree.")
    })?;
    let topic = state
        .plaza
        .create_topic(
            node.name.clone(),
            founder,
            "The place board: public posts by the members of this place, placed here by belonging.".to_string(),
            now,
            &state.device_keys,
        )
        .map_err(server_error)?;
    state
        .places
        .set_board_topic(place_id, &topic.topic_id)
        .map_err(server_error)?;
    Ok(Some(topic.topic_id))
}

/// Write the waking stone to a newly woken place's board
/// (§5.2): a single systemic, honest post recording the waking.
/// The stone names the place and the day; it names the member
/// only as "a first neighbour" — the shelf never assembles a
/// roster (§4.2), and the stone is the shelf's first stone.
fn waking_stone(
    state: &AppState,
    tree: &WorldTree,
    place_id: &str,
    member: &str,
    now: u64,
) -> Result<(), ApiError> {
    let topic_id = ensure_board(state, tree, place_id, member, now)?;
    if let Some(topic_id) = topic_id {
        let node = tree.get(place_id).expect("validated place");
        state
            .plaza
            .create_post(
                topic_id,
                member,
                format!(
                    "{} woke today: a first neighbour declared this place, and its light is lit.",
                    node.name
                ),
                now,
                &state.device_keys,
            )
            .map_err(server_error)?;
    }
    Ok(())
}

#[derive(Deserialize)]
struct TreeQuery {
    from: Option<String>,
}

/// GET /api/v1/places/tree?from=<place-id> — skeleton
/// navigation: the node's door, its ancestor chain, and its
/// children, each child carrying its light so a walker can see
/// which way the lit path runs.
async fn tree(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<TreeQuery>,
) -> ApiResult<Value> {
    let now = now()?;
    let _member = session_member(&state, &headers, now)?;
    let tree = shelved(&state)?;
    let from = query.from.as_deref().unwrap_or("pl:EARTH");
    let node = tree.get(from).ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "That place is not on the tree. The tree holds the places the World Pack names.",
        )
    })?;
    let ancestors: Vec<Value> = tree
        .ancestors_of(from)
        .iter()
        .map(|ancestor| door_json(tree, &ancestor.id))
        .collect();
    let mut children = Vec::new();
    for child in tree.children_of(from) {
        let (light, count) = light_of(&state.places, tree, &child.id)?;
        let mut entry = door_json(tree, &child.id);
        entry["state"] = json!(light.state());
        entry["light"] = json!(light.word(count));
        entry["member_count"] = json!(count);
        children.push(entry);
    }
    let (light, count) = light_of(&state.places, tree, from)?;
    Ok(Json(json!({
        "pack_version": tree.pack_version,
        "place": door_json(tree, &node.id),
        "state": light.state(),
        "light": light.word(count),
        "member_count": count,
        "ancestors": ancestors,
        "children": children,
    })))
}

/// GET /api/v1/places/{id} — the room.
async fn room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(place_id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let _member = session_member(&state, &headers, now)?;
    let tree = shelved(&state)?;
    Ok(Json(room_json(&state, tree, &place_id)?))
}

#[derive(Deserialize)]
struct DeclareRequest {
    home: String,
    #[serde(default)]
    roots: Vec<String>,
    #[serde(default)]
    road: Vec<String>,
}

/// POST /api/v1/places/declare — set home / roots / road.
/// Validates every id against the pack, wakes what the
/// declaration lights (§5.2), stones each newly woken place's
/// board, and mirrors the declaration onto the member's
/// existing placement record (the seed placement, extended
/// additively) whenever they hold one.
async fn declare(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<DeclareRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    if state.accounts.is_family(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            crate::places::FAMILY_WORDS,
        ));
    }
    let tree = shelved(&state)?;
    let outcome = state
        .places
        .declare(
            tree,
            &member,
            &request.home,
            &request.roots,
            &request.road,
            now,
        )
        .map_err(bad_request)?;
    for place_id in &outcome.newly_woken {
        waking_stone(&state, tree, place_id, &member, now)?;
    }
    // The mirror onto the placement record: the door's record
    // and the tree's record agree, in the placement's own shape.
    state
        .seeds
        .record_declared_places(
            &member,
            &outcome.declared.home,
            &outcome.declared.roots,
            &outcome.declared.road,
        )
        .map_err(server_error)?;
    Ok(Json(json!({
        "member": member,
        "home": outcome.declared.home,
        "roots": outcome.declared.roots,
        "road": outcome.declared.road,
        "leaf": outcome.declared.leaf(&member),
        "newly_woken": outcome.newly_woken,
        "went_dormant": outcome.went_dormant,
    })))
}

/// GET /api/v1/places/mine — my declared places and my leaf.
async fn mine(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let _tree = shelved(&state)?;
    let declared: Option<DeclaredPlaces> =
        state.places.declared_for(&member).map_err(server_error)?;
    Ok(Json(match declared {
        Some(declared) => json!({
            "member": member,
            "home": declared.home,
            "roots": declared.roots,
            "road": declared.road,
            "leaf": declared.leaf(&member),
            "declared_at": declared.declared_at,
        }),
        None => json!({
            "member": member,
            "home": Value::Null,
            "roots": [],
            "road": [],
            "leaf": Value::Null,
            "declared_at": Value::Null,
        }),
    }))
}

/// The board reading shared by GET: the place's board as the
/// boards machinery holds it — the waking stone first, then
/// its members' posts. A dark place's board is honest-empty.
fn board_json(
    state: &AppState,
    tree: &WorldTree,
    place_id: &str,
    reader: &str,
) -> Result<Value, ApiError> {
    if tree.get(place_id).is_none() {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "That place is not on the tree. The tree holds the places the World Pack names.",
        ));
    }
    let activation = state.places.activation(place_id).map_err(server_error)?;
    let topic_id = activation
        .as_ref()
        .and_then(|record| record.board_topic_id.clone());
    let posts = match &topic_id {
        Some(topic_id) => state
            .plaza
            .list_posts(topic_id)
            .map_err(server_error)?
            .iter()
            .filter(|post| !post.held || post.author_identity == reader)
            .map(|post| {
                json!({
                    "post_id": post.post_id,
                    "author": post.author_identity,
                    "body": post.body,
                    "created_at_unix": post.created_at_unix,
                    "held": post.held,
                })
            })
            .collect::<Vec<Value>>(),
        None => Vec::new(),
    };
    Ok(json!({
        "place_id": place_id,
        "kind": "place",
        "topic_id": topic_id,
        "posts": posts,
    }))
}

/// GET /api/v1/places/{id}/board — read a place board. Any
/// member may read any place's board: the commons is public
/// to the kingdom, and a dark board reads honest-empty.
async fn read_board(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(place_id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let tree = shelved(&state)?;
    Ok(Json(board_json(&state, tree, &place_id, &member)?))
}

#[derive(Deserialize)]
struct BoardPostRequest {
    body: String,
}

/// POST /api/v1/places/{id}/board — speak on a place board.
/// §3.4's rule: members who belong to the place, and no one
/// else. A demoted member's post is born held, exactly as on
/// the seed boards (MODERATION.md §2.5).
async fn post_to_board(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(place_id): Path<String>,
    Json(request): Json<BoardPostRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let tree = shelved(&state)?;
    if tree.get(&place_id).is_none() {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "That place is not on the tree. The tree holds the places the World Pack names.",
        ));
    }
    if !state
        .places
        .belongs(tree, &member, &place_id)
        .map_err(server_error)?
    {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only members of this place can post to its board. Declare this place, or a place under it, and the board is yours to speak on.",
        ));
    }
    let topic_id = ensure_board(&state, tree, &place_id, &member, now)?.ok_or_else(|| {
        api_error(
            StatusCode::FORBIDDEN,
            "This place is dark. Its board opens when its first member wakes it.",
        )
    })?;
    let post = state
        .plaza
        .create_post(topic_id, &member, request.body, now, &state.device_keys)
        .map_err(bad_request)?;
    let post = if state.accounts.demotion(&member).is_some() {
        state
            .plaza
            .hold_post(&post.post_id)
            .map_err(server_error)?
    } else {
        post
    };
    Ok(Json(json!({
        "post_id": post.post_id,
        "author": post.author_identity,
        "body": post.body,
        "created_at_unix": post.created_at_unix,
        "held": post.held,
    })))
}
