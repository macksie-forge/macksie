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
//! furniture is read honestly: the place board (founded at
//! the waking on the Plaza substrate, kind "place", addressed
//! by the place id), the Benevolence slot (the place's board
//! id where a board stands — Crestview's B1 board — and null
//! everywhere else), the Table chapter (its court in words —
//! its own chapter where one sits, the founding Table's trust
//! where none does; the chapter whole rides the room's own
//! `chapter` reading, Slice 3), topic boards (none hosted
//! yet), and the ledger window (the place's own cases in the
//! public ledger, counted here and read whole at the room's
//! top level, Slice 3).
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
//!
//! Slice 2 adds the petition roads: any member may propose a
//! place the pack does not hold (family accounts refused, as
//! at declare), the petitions list reads open first then
//! decided, and the decide road is seat-gated twice over —
//! only a seated member of the Round Table decides, and never
//! their own petition. A placement takes the tree's WRITE
//! guard, plants the node, and rewrites the overlay artifact
//! so the artifact always matches the petitions store. The
//! tree and room readings also carry the Scroll's raised
//! hands for the place being read (see `places::ScrollHands`).
//!
//! Slice 3 adds the chapters: the room reading carries the
//! place's chapter whole (see `crate::chapters`) — its
//! steward or council, its standing pool and seats, its lot
//! in a city, its own duty-holders, its welcome words — and
//! its ledger window: the public moderation ledger filtered
//! to the place's own cases, each line marked with the court
//! that stands over it (its chapter, the founding Table in
//! trust, or a case carried up). The chapter roads under
//! `/api/v1/places/{id}/chapter/` are the offices' own acts:
//! volunteer and stand down, stand as steward, set the
//! welcome, pin a board post, and — in a city, by its
//! council — seat or lift the place's Hunt duty-holders,
//! whose grants ride the accounts record's one roster.
//! Petition decisions move with the design (§3.4): the
//! chapter of the nearest lit ancestor decides — the
//! petition's parent first, then upward — and the founding
//! Table decides only where no chapter sits above the ask.

use crate::places::{DeclaredPlaces, PlaceLight, PlacePetition, PlacesStore, WorldTree};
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
use std::sync::{Arc, RwLockReadGuard, RwLockWriteGuard};

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/places/tree", get(tree))
        .route("/api/v1/places/mine", get(mine))
        .route("/api/v1/places/declare", post(declare))
        .route(
            "/api/v1/places/petitions",
            get(list_petitions).post(propose_petition),
        )
        .route("/api/v1/places/petitions/decide", post(decide_petition))
        .route("/api/v1/places/{id}", get(room))
        .route(
            "/api/v1/places/{id}/board",
            get(read_board).post(post_to_board),
        )
        .route("/api/v1/places/{id}/chapter/volunteer", post(chapter_volunteer))
        .route("/api/v1/places/{id}/chapter/steward", post(chapter_steward))
        .route("/api/v1/places/{id}/chapter/welcome", post(chapter_welcome))
        .route("/api/v1/places/{id}/chapter/pin", post(chapter_pin))
        .route("/api/v1/places/{id}/chapter/duty", post(chapter_duty))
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

/// The house's tree behind its read guard, or the one plain
/// not-shelved sentence. The served tree is mutable since
/// Slice 2 (a decided petition plants a place on it), so every
/// reader holds the guard for the reading. Lock order
/// everywhere: the tree guard first, then store locks — never
/// the reverse.
fn shelved(state: &AppState) -> Result<RwLockReadGuard<'_, WorldTree>, ApiError> {
    let tree = state
        .places_tree
        .as_ref()
        .ok_or_else(|| api_error(StatusCode::SERVICE_UNAVAILABLE, crate::places::NOT_SHELVED))?;
    tree.read()
        .map_err(|_| api_error(StatusCode::INTERNAL_SERVER_ERROR, "Places lock failed"))
}

/// The tree behind its write guard — only the petition
/// decision plants, and only it writes.
fn shelved_mut(state: &AppState) -> Result<RwLockWriteGuard<'_, WorldTree>, ApiError> {
    let tree = state
        .places_tree
        .as_ref()
        .ok_or_else(|| api_error(StatusCode::SERVICE_UNAVAILABLE, crate::places::NOT_SHELVED))?;
    tree.write()
        .map_err(|_| api_error(StatusCode::INTERNAL_SERVER_ERROR, "Places lock failed"))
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

/// One place's living declarers — the chapters store's
/// counting set, and the member count's own set.
fn declarers_of(state: &AppState, place_id: &str) -> Result<Vec<String>, ApiError> {
    Ok(state
        .places
        .activation(place_id)
        .map_err(server_error)?
        .map(|record| record.declarers())
        .unwrap_or_default())
}

/// One place's chapter, read whole (see `crate::chapters`).
fn chapter_view_of(
    state: &AppState,
    place_id: &str,
) -> Result<crate::chapters::ChapterView, ApiError> {
    let declarers = declarers_of(state, place_id)?;
    state.chapters.view(place_id, &declarers).map_err(server_error)
}

/// The chapter as the room and the chapter roads speak it:
/// the offices named as the design names them, and the
/// caller's own standing among them.
fn chapter_json(
    view: &crate::chapters::ChapterView,
    caller: &str,
    declarers: &[String],
) -> Value {
    json!({
        "place_id": view.place_id,
        "tier": view.tier,
        "member_count": view.member_count,
        "court": if view.chapter_stands {
            "its own chapter sits"
        } else {
            "held in trust by the founding Table"
        },
        "chapter_stands": view.chapter_stands,
        "steward": view.steward,
        "steward_since": view.steward_since,
        "council": view.council,
        "seats": view.seats,
        "pool": view.pool,
        "sortition": view.sortition.as_ref().map(|lot| json!({
            "basis": lot.basis,
            "pool_size": lot.pool_size,
        })),
        "duty_holders": view.duty_holders,
        "welcome_words": view.welcome_words,
        "pins": view.pins,
        "you": {
            "declared_here": declarers.iter().any(|name| name == caller),
            "in_pool": view.pool.iter().any(|name| name == caller),
            "seated": view.seated(caller),
            "stewardship": view.holds_stewardship(caller),
            "duty": view.duty_holders.iter().any(|name| name == caller),
        },
    })
}

/// The place's ledger window (§3.3's furniture): the public
/// moderation ledger filtered to this place's own cases,
/// oldest first, each line marked with the court that
/// stands over it — the place's chapter, the founding Table
/// holding the case in trust, the founding Table by the
/// steward's carrying, or the founding Table on appeal.
/// Trustee cases stand marked from the day they open
/// (§5.2.3): the window is the place's own sight of its
/// trust.
fn ledger_window_json(state: &AppState, place_id: &str) -> Result<Vec<Value>, ApiError> {
    let cases = state.table.cases().map_err(server_error)?;
    let by_id: std::collections::HashMap<u64, &crate::table::Case> =
        cases.iter().map(|case| (case.id, case)).collect();
    let ledger = state.table.ledger().map_err(server_error)?;
    let mut entries = Vec::new();
    for entry in &ledger {
        let Some(case) = by_id.get(&entry.case_id) else {
            continue;
        };
        if case.place_id.as_deref() != Some(place_id) {
            continue;
        }
        let court = if entry.kind == crate::table::LedgerKind::Carried {
            "carried to the founding Table"
        } else if matches!(
            entry.kind,
            crate::table::LedgerKind::AppealOpened | crate::table::LedgerKind::AppealVerdict
        ) {
            "the founding Table, on appeal"
        } else if case.carried_by.is_some() {
            "carried to the founding Table"
        } else if case.trustee {
            "held in trust by the founding Table"
        } else {
            "this place's chapter"
        };
        entries.push(json!({
            "seq": entry.seq,
            "at": entry.at_unix,
            "kind": entry.kind,
            "case_id": entry.case_id,
            "actor": entry.actor,
            "verdict": entry.verdict,
            "appeal_verdict": entry.appeal_verdict,
            "court": court,
        }));
    }
    Ok(entries)
}

/// The room reading for one place (§3.3's furniture, §4.2's
/// people shelf, §5's light) — shared by the room road and
/// embedded nowhere else.
fn room_json(
    state: &AppState,
    tree: &WorldTree,
    place_id: &str,
    hands_raised: usize,
    member: &str,
) -> Result<Value, ApiError> {
    tree.get(place_id).ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "That place is not on the tree. The tree holds the places the World Pack names.",
        )
    })?;
    let (light, count) = light_of(&state.places, tree, place_id)?;
    // The Scroll's raised hands for this place's name (Slice
    // 2), counted by the room handler and handed in: the count
    // is fetched without the tree guard held, so the reading
    // never waits on the entrance with the tree locked.
    let mut place = door_json(tree, place_id);
    place["hands_raised"] = json!(hands_raised);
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
    // The chapter and the ledger window (Slice 3): the
    // place's own government, and its own sight of the
    // public ledger.
    let declarers = declarers_of(state, place_id)?;
    let chapter = state
        .chapters
        .view(place_id, &declarers)
        .map_err(server_error)?;
    let chapter_value = chapter_json(&chapter, member, &declarers);
    let ledger_window = ledger_window_json(state, place_id)?;
    let table_chapter_words: String = if chapter.chapter_stands {
        "Its own chapter of the Round Table sits here.".to_string()
    } else if count >= crate::chapters::CHAPTER_MIN_MEMBERS {
        format!(
            "This place may seat its own chapter of the Round Table — {} of 3 seats stand filled.",
            chapter.seats.len()
        )
    } else {
        "held in trust by the founding Table".to_string()
    };
    Ok(json!({
        "place": place,
        "hands_raised": hands_raised,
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
            // The directory's count (BUSINESS-DIRECTORY.md §6):
            // the place subtree's true pack count, 0 when the
            // directory is not shelved — the full list lives on
            // the directory's own road, as the chapter's whole
            // reading lives on its own surfaces.
            "businesses": {
                "count": state
                    .directory_index
                    .as_ref()
                    .map(|index| index.count_under(place_id))
                    .unwrap_or(0),
            },
            "table_chapter": table_chapter_words,
            "topic_boards": [],
            "ledger_window": { "entries": ledger_window.len() },
        },
        "benevolence": benevolence,
        "chapter": chapter_value,
        "ledger_window": { "entries": ledger_window },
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
    let from = query.from.as_deref().unwrap_or("pl:EARTH").to_string();
    // The whole reading is assembled under the tree's read
    // guard; the raised-hands counts are fetched afterwards,
    // with no guard held — the reading never waits on the
    // entrance with the tree locked, and the guard never has
    // to cross an await.
    let (pack_version, mut place, state_word, light_word, member_count, ancestors, mut children, place_name, child_names) =
        {
            let tree = shelved(&state)?;
            let node = tree.get(&from).ok_or_else(|| {
                api_error(
                    StatusCode::NOT_FOUND,
                    "That place is not on the tree. The tree holds the places the World Pack names.",
                )
            })?;
            let ancestors: Vec<Value> = tree
                .ancestors_of(&from)
                .iter()
                .map(|ancestor| door_json(&tree, &ancestor.id))
                .collect();
            let mut children = Vec::new();
            let mut child_names = Vec::new();
            for child in tree.children_of(&from) {
                let (light, count) = light_of(&state.places, &tree, &child.id)?;
                let mut entry = door_json(&tree, &child.id);
                entry["state"] = json!(light.state());
                entry["light"] = json!(light.word(count));
                entry["member_count"] = json!(count);
                child_names.push(child.name.clone());
                children.push(entry);
            }
            let (light, count) = light_of(&state.places, &tree, &from)?;
            (
                tree.pack_version.clone(),
                door_json(&tree, &node.id),
                light.state(),
                light.word(count),
                count,
                ancestors,
                children,
                node.name.clone(),
                child_names,
            )
        };
    place["hands_raised"] = json!(
        state
            .scroll_hands
            .count_for(state.entrance_base_url.as_deref(), &place_name, now)
            .await
    );
    for (entry, name) in children.iter_mut().zip(child_names.iter()) {
        entry["hands_raised"] = json!(
            state
                .scroll_hands
                .count_for(state.entrance_base_url.as_deref(), name, now)
                .await
        );
    }
    Ok(Json(json!({
        "pack_version": pack_version,
        "place": place,
        "state": state_word,
        "light": light_word,
        "member_count": member_count,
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
    let member = session_member(&state, &headers, now)?;
    // The raised-hands count is fetched before the tree guard
    // is taken (the name is read under a short guard first);
    // an unknown place counts nothing and the room reading
    // itself answers the 404.
    let place_name = {
        let tree = shelved(&state)?;
        tree.get(&place_id).map(|node| node.name.clone())
    };
    let hands_raised = match &place_name {
        Some(name) => {
            state
                .scroll_hands
                .count_for(state.entrance_base_url.as_deref(), name, now)
                .await
        }
        None => 0,
    };
    let tree = shelved(&state)?;
    Ok(Json(room_json(&state, &tree, &place_id, hands_raised, &member)?))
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
            &tree,
            &member,
            &request.home,
            &request.roots,
            &request.road,
            now,
        )
        .map_err(bad_request)?;
    for place_id in &outcome.newly_woken {
        waking_stone(&state, &tree, place_id, &member, now)?;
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
    Ok(Json(board_json(&state, &tree, &place_id, &member)?))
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
        .belongs(&tree, &member, &place_id)
        .map_err(server_error)?
    {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only members of this place can post to its board. Declare this place, or a place under it, and the board is yours to speak on.",
        ));
    }
    let topic_id = ensure_board(&state, &tree, &place_id, &member, now)?.ok_or_else(|| {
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

// ----------------------------------------------------------------
// Chapters (Slice 3)
// ----------------------------------------------------------------

/// The chapter roads' common door: the member, the place on
/// the tree, and its living declarers.
fn chapter_door(
    state: &AppState,
    headers: &HeaderMap,
    place_id: &str,
) -> Result<(String, Vec<String>), ApiError> {
    let now = now()?;
    let member = session_member(state, headers, now)?;
    let tree = shelved(state)?;
    if tree.get(place_id).is_none() {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "That place is not on the tree. The tree holds the places the World Pack names.",
        ));
    }
    let declarers = declarers_of(state, place_id)?;
    Ok((member, declarers))
}

#[derive(Deserialize)]
struct ChapterStandRequest {
    stand: bool,
}

/// POST /api/v1/places/{id}/chapter/volunteer — stand for
/// the place's chapter, or stand down. The seats themselves
/// are the derivation's: the first three of the pool below
/// the city tier, the lot's in a city.
async fn chapter_volunteer(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(place_id): Path<String>,
    Json(request): Json<ChapterStandRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let (member, declarers) = chapter_door(&state, &headers, &place_id)?;
    let view = state
        .chapters
        .volunteer(&place_id, &member, &declarers, request.stand, now)
        .map_err(bad_request)?;
    Ok(Json(chapter_json(&view, &member, &declarers)))
}

/// POST /api/v1/places/{id}/chapter/steward — stand as the
/// place's steward, or step down. The office opens at nine
/// members; the store keeps the tier and the membership.
async fn chapter_steward(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(place_id): Path<String>,
    Json(request): Json<ChapterStandRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let (member, declarers) = chapter_door(&state, &headers, &place_id)?;
    let view = state
        .chapters
        .steward(&place_id, &member, &declarers, request.stand, now)
        .map_err(bad_request)?;
    Ok(Json(chapter_json(&view, &member, &declarers)))
}

#[derive(Deserialize)]
struct ChapterWelcomeRequest {
    words: String,
}

/// POST /api/v1/places/{id}/chapter/welcome — set the
/// place's welcome words: the steward's housekeeping, the
/// first words of the room. Empty words clear them.
async fn chapter_welcome(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(place_id): Path<String>,
    Json(request): Json<ChapterWelcomeRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let (member, declarers) = chapter_door(&state, &headers, &place_id)?;
    let view = state
        .chapters
        .set_welcome(&place_id, &member, &declarers, &request.words, now)
        .map_err(bad_request)?;
    Ok(Json(chapter_json(&view, &member, &declarers)))
}

#[derive(Deserialize)]
struct ChapterPinRequest {
    post_id: String,
    pinned: bool,
}

/// POST /api/v1/places/{id}/chapter/pin — pin or unpin one
/// of the place board's posts: the steward's housekeeping.
/// The post must stand on this place's board.
async fn chapter_pin(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(place_id): Path<String>,
    Json(request): Json<ChapterPinRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let (member, declarers) = chapter_door(&state, &headers, &place_id)?;
    if request.pinned {
        let activation = state.places.activation(&place_id).map_err(server_error)?;
        let on_board = match activation
            .as_ref()
            .and_then(|record| record.board_topic_id.as_ref())
        {
            Some(topic_id) => state
                .plaza
                .list_posts(topic_id)
                .map_err(server_error)?
                .iter()
                .any(|post| post.post_id == request.post_id),
            None => false,
        };
        if !on_board {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "That post does not stand on this place's board.",
            ));
        }
    }
    let view = state
        .chapters
        .pin(
            &place_id,
            &member,
            &declarers,
            &request.post_id,
            request.pinned,
            now,
        )
        .map_err(bad_request)?;
    Ok(Json(chapter_json(&view, &member, &declarers)))
}

#[derive(Deserialize)]
struct ChapterDutyRequest {
    member: String,
    seat: bool,
}

/// POST /api/v1/places/{id}/chapter/duty — seat or lift one
/// of the place's own Hunt duty-holders (a city in full, by
/// its council; HUNT.md §7). The place's list is the
/// chapters store's; the grant itself rides the accounts
/// record — the kingdom's one roster — landed when a
/// seating is new, and lifted when the name stands on no
/// place's list any more.
async fn chapter_duty(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(place_id): Path<String>,
    Json(request): Json<ChapterDutyRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let (member, declarers) = chapter_door(&state, &headers, &place_id)?;
    let target = request.member.trim().to_lowercase();
    let (view, changed) = state
        .chapters
        .seat_duty(&place_id, &member, &declarers, &target, request.seat, now)
        .map_err(bad_request)?;
    if changed {
        if request.seat {
            state
                .accounts
                .set_hunt_duty(&target, true, now)
                .map_err(|error| server_error(error.to_string()))?;
        } else if state
            .chapters
            .duty_places(&target)
            .map_err(server_error)?
            .is_empty()
        {
            state
                .accounts
                .set_hunt_duty(&target, false, now)
                .map_err(|error| server_error(error.to_string()))?;
        }
    }
    Ok(Json(chapter_json(&view, &member, &declarers)))
}

// ----------------------------------------------------------------
// Petitions (Slice 2)
// ----------------------------------------------------------------

/// The court that decides a petition (COMMONS-WORLD.md
/// §3.4, as Slice 3 seats it): the chapter of the nearest
/// place on the parent's chain that seats one — the parent
/// itself first, then upward toward Earth — and the
/// founding Table where no chapter sits above the ask.
struct PetitionCourt {
    seats: Vec<String>,
    place_id: Option<String>,
    place_name: Option<String>,
}

fn petition_court(
    state: &AppState,
    tree: &WorldTree,
    parent_id: &str,
) -> Result<PetitionCourt, ApiError> {
    for node in tree.chain_of(parent_id).iter().rev() {
        let view = chapter_view_of(state, &node.id)?;
        if view.chapter_stands {
            return Ok(PetitionCourt {
                seats: view.seats.clone(),
                place_id: Some(node.id.clone()),
                place_name: Some(node.name.clone()),
            });
        }
    }
    Ok(PetitionCourt {
        seats: state.table.seats().map_err(server_error)?,
        place_id: None,
        place_name: None,
    })
}

/// One petition as the roads speak of it. `mine` and
/// `decidable` are read against the caller and the deciding
/// court: a petition is decidable by this caller when it
/// stands open, the caller sits on the deciding bench, and
/// the petition is not their own. The answer names the
/// court, so no one guesses whose hands the ask is in.
fn petition_json(
    state: &AppState,
    petition: &PlacePetition,
    tree: &WorldTree,
    caller: &str,
) -> Result<Value, ApiError> {
    let parent_name = tree
        .get(&petition.parent_id)
        .map(|parent| parent.name.clone())
        .unwrap_or_else(|| petition.parent_id.clone());
    let court = petition_court(state, tree, &petition.parent_id)?;
    Ok(json!({
        "id": petition.id,
        "name": petition.name,
        "parent_id": petition.parent_id,
        "parent_name": parent_name,
        "by": petition.by,
        "proposed_at": petition.proposed_at,
        "status": petition.status,
        "decided_by": petition.decided_by,
        "decided_at": petition.decided_at,
        "decision_words": petition.decision_words,
        "place_id": petition.place_id,
        "mine": petition.by == caller,
        "decidable": petition.status == "open"
            && court.seats.iter().any(|seated| seated == caller)
            && petition.by != caller,
        "court": {
            "kind": if court.place_id.is_some() { "chapter" } else { "founding" },
            "place_id": court.place_id,
            "place_name": court.place_name,
        },
    }))
}

#[derive(Deserialize)]
struct ProposePetitionRequest {
    name: String,
    parent_id: String,
}

/// POST /api/v1/places/petitions — ask the Table for a place
/// the tree does not hold. Family accounts are refused, as at
/// declare: the Commons is not a room of the family version.
async fn propose_petition(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ProposePetitionRequest>,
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
    let petition = state
        .place_petitions
        .propose(&tree, &member, &request.name, &request.parent_id, now)
        .map_err(bad_request)?;
    Ok(Json(petition_json(&state, &petition, &tree, &member)?))
}

/// GET /api/v1/places/petitions — the petitions before the
/// Table: the open ones first, oldest first (the order they
/// were asked), then the decided, newest first.
async fn list_petitions(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let tree = shelved(&state)?;
    let mut petitions = state.place_petitions.petitions().map_err(server_error)?;
    petitions.sort_by(|a, b| {
        let a_open = a.status == "open";
        let b_open = b.status == "open";
        match (a_open, b_open) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            (true, true) => a.id.cmp(&b.id),
            (false, false) => b
                .decided_at
                .cmp(&a.decided_at)
                .then_with(|| b.id.cmp(&a.id)),
        }
    });
    let mut spoken = Vec::new();
    for petition in &petitions {
        spoken.push(petition_json(&state, petition, &tree, &member)?);
    }
    Ok(Json(json!({ "petitions": spoken })))
}

#[derive(Deserialize)]
struct DecidePetitionRequest {
    id: u64,
    decision: String,
    #[serde(default)]
    words: Option<String>,
}

/// POST /api/v1/places/petitions/decide — the deciding
/// court decides (§3.4): the chapter of the nearest place
/// above the ask that seats one, or the founding Table where
/// none does. The bench gate stands first — only a seated
/// member of the deciding court decides — and never their
/// own petition. A placement takes the tree's write guard
/// (lock order: tree first, then the store), and the overlay
/// artifact is rewritten after the decision so it always
/// matches the store.
async fn decide_petition(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<DecidePetitionRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let mut tree = shelved_mut(&state)?;
    let existing = state
        .place_petitions
        .get(request.id)
        .map_err(server_error)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No petition by that number stands."))?;
    let court = petition_court(&state, &tree, &existing.parent_id)?;
    if !court.seats.iter().any(|seated| seated == &member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            match &court.place_name {
                Some(name) => format!(
                    "The chapter of {name} decides petitions for the places under it. Only its seated members can decide this one."
                ),
                None => {
                    "Only a seated member of the Round Table can decide a place petition."
                        .to_string()
                }
            },
        ));
    }
    if existing.by == member {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "A member does not decide their own petition. Another seat of the Table decides it.",
        ));
    }
    let petition = state
        .place_petitions
        .decide(
            &mut tree,
            request.id,
            &member,
            &request.decision,
            request.words.as_deref(),
            now,
        )
        .map_err(bad_request)?;
    let pack_version = tree.pack_version.clone();
    state
        .place_petitions
        .write_overlay_beside(&pack_version)
        .map_err(server_error)?;
    Ok(Json(petition_json(&state, &petition, &tree, &member)?))
}
