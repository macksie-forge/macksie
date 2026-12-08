//! Boards routes — the commons reading space (design: `SEEDING.md`).
//! Every seed+answer pair founds a Plaza board at the door, and a
//! board is only a board if members can read it. These routes are
//! that reading: the list of founded boards, and one board's posts —
//! the seed text first and the answer second, exactly as they were
//! planted into the Plaza.
//!
//! Session-bound, members only, like the antechamber: every handler
//! resolves the member from the accounts access token (the
//! `session_member` pattern of `routes::seeds`). Any member may read
//! any founded board — the boards are the commons — but a topic id
//! that no seed founded is not a board and answers 404: the Plaza's
//! wider topic surface stays behind the dashboard token, and these
//! routes must not become a back door into it.
//!
//! Local listener only, deliberately (the same reasoning as
//! `routes::seeds`): the member's own access token is the credential,
//! so these paths are exempt from the node bearer token (see
//! `is_auth_exempt` in `server.rs`). The list path is exact; the
//! read-one path rides the `/api/v1/boards/` prefix because the
//! topic id is part of it — everything under that prefix still lands
//! in these handlers and still needs a member session, so the
//! exemption widens nothing.

use crate::seeds::SeedSet;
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
use std::collections::HashMap;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/boards", get(list_boards))
        .route(
            "/api/v1/boards/{topic_id}",
            get(read_board).post(post_to_board),
        )
        .route("/api/v1/boards/place", post(place_post))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution `/api/v1/accounts/me` performs, copied from
/// `routes::seeds`. One vague 401 for every failure: these routes
/// must not become an oracle for which tokens or names are real.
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

/// The Hunt's freeze, enforced on this speaking road
/// (MODERATION.md §4.2): a frozen account may read, and may
/// appeal, but may not speak until the Table has reviewed
/// its case. The sentence is the Table's own, spoken whole
/// and the same on every speaking road in the kingdom.
/// Best-effort social notification (Run #8, Lane B; the reply
/// road Run #8 could not wire, wired by Run #10 Lane C): a failed
/// push never fails the action that caused it, and a member is
/// never notified of their own act. Summaries and payloads carry
/// ids and names only — never content bodies.
fn notify_once(
    state: &AppState,
    owner: &str,
    actor: &str,
    kind: &str,
    summary: String,
    payload: Value,
    dedupe_key: &str,
    now: u64,
) {
    if owner.trim().eq_ignore_ascii_case(actor.trim()) {
        return;
    }
    if let Err(error) = state.notifications.push_once(
        owner,
        kind.to_string(),
        actor.to_string(),
        summary,
        payload,
        now,
        dedupe_key,
    ) {
        eprintln!("boards: could not push {kind} notification: {error}");
    }
}

fn require_unfrozen(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_frozen(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table — the members who review safety cases — has reviewed it.",
        ));
    }
    Ok(())
}

/// One founded board as both routes speak of it: the gift, the
/// Plaza topic it lives in, and the pair whose seed founded it.
fn board_json(
    set: &SeedSet,
    gift: &crate::seeds::Gift,
    topic_id: &str,
    name: Option<&str>,
    founded_at_unix: Option<u64>,
) -> Value {
    json!({
        "gift": gift,
        "topic_id": topic_id,
        "name": name,
        "inviter": set.inviter,
        "invitee": set.invitee,
        "founded_at_unix": founded_at_unix,
    })
}

async fn list_boards(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let topics = state
        .plaza
        .list_topics()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let by_id: HashMap<&str, &crate::plaza::SignedTopic> = topics
        .iter()
        .map(|topic| (topic.topic_id.as_str(), topic))
        .collect();
    let sets = state
        .seeds
        .all_completed()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let mut boards = Vec::new();
    for set in &sets {
        for board in &set.boards {
            let topic = by_id.get(board.topic_id.as_str()).copied();
            boards.push(board_json(
                set,
                &board.gift,
                &board.topic_id,
                topic.map(|topic| topic.name.as_str()),
                topic.map(|topic| topic.created_at_unix),
            ));
        }
    }
    Ok(Json(json!({ "member": member, "boards": boards })))
}

async fn read_board(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(topic_id): Path<String>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let sets = state
        .seeds
        .all_completed()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    // A board is a topic a seed founded — nothing else. An id that
    // no completed set claims is not a board, however real a Plaza
    // topic it might be.
    let mut founding: Option<(&SeedSet, &crate::seeds::SeedBoard)> = None;
    for set in &sets {
        if let Some(board) = set.boards.iter().find(|board| board.topic_id == topic_id) {
            founding = Some((set, board));
            break;
        }
    }
    let (set, board) = founding
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No board stands under that name."))?;
    let topics = state
        .plaza
        .list_topics()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let topic = topics
        .iter()
        .find(|topic| topic.topic_id == topic_id)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No board stands under that name."))?;
    let posts = state
        .plaza
        .list_posts(&topic_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    // Held posts (the demotion mask, MODERATION.md §2.5) are
    // withheld from public reads: a member reading a board
    // sees the placed words and — marked, as their own — their
    // own held words, and no one else's held words at all.
    let posts: Vec<Value> = posts
        .iter()
        .filter(|post| !post.held || post.author_identity == member)
        .map(|post| {
            json!({
                "post_id": post.post_id,
                "parent_post_id": post.parent_post_id,
                "author": post.author_identity,
                "body": post.body,
                "created_at_unix": post.created_at_unix,
                "held": post.held,
                "placed_by": post.placed_by,
                "refused_by": post.refused_by,
            })
        })
        .collect();
    Ok(Json(json!({
        "member": member,
        "board": board_json(set, &board.gift, &board.topic_id, Some(topic.name.as_str()), Some(topic.created_at_unix)),
        "topic": { "name": topic.name, "rules": topic.rules },
        "posts": posts,
    })))
}

#[derive(Deserialize)]
struct BoardPostRequest {
    body: String,
    /// The reply road (Run #10, Lane C): the post this post
    /// answers. Absent — every client written before replies —
    /// is a top-level post, exactly as before.
    #[serde(default)]
    parent_post_id: Option<String>,
}

/// Speak on a founded board. The session names the author —
/// no name travels in the body — and the post is signed by
/// the house key into the Plaza exactly as the seed posts
/// were. A demoted member's post is born held (MODERATION.md
/// §2.5): it stands in the record, marked, for its author to
/// see and for a seated Table member to place, and it is
/// withheld from every other reader until then.
async fn post_to_board(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(topic_id): Path<String>,
    Json(request): Json<BoardPostRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    let sets = state
        .seeds
        .all_completed()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if !sets
        .iter()
        .any(|set| set.boards.iter().any(|board| board.topic_id == topic_id))
    {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "No board stands under that name.",
        ));
    }
    let parent_post_id = request.parent_post_id.clone();
    let post = match &parent_post_id {
        Some(parent_id) => state
            .plaza
            .create_post_reply(
                topic_id,
                parent_id.clone(),
                &member,
                request.body,
                now,
                &state.device_keys,
            )
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
        None => state
            .plaza
            .create_post(topic_id, &member, request.body, now, &state.device_keys)
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
    };
    let post = if state.accounts.demotion(&member).is_some() {
        state
            .plaza
            .hold_post(&post.post_id)
            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
    } else {
        post
    };
    // A standing reply notifies the parent post's author, exactly
    // once (Run #8's push_once road, dedupe keyed to this reply).
    // A held reply stands for no reader yet, so it notifies no
    // one — the held rule every speaking road in the kingdom
    // keeps. The summary names the actor only, never the words.
    if !post.held {
        if let Some(parent_id) = &parent_post_id {
            if let Ok(Some(parent)) = state.plaza.post_by_id(parent_id) {
                notify_once(
                    &state,
                    &parent.author_identity,
                    &member,
                    "reply",
                    format!("{member} replied to your post"),
                    json!({
                        "topic_id": post.topic_id,
                        "post_id": post.post_id,
                        "parent_post_id": parent_id,
                    }),
                    &format!("reply:{}", post.post_id),
                    now,
                );
            }
        }
    }
    Ok(Json(json!({
        "post_id": post.post_id,
        "parent_post_id": post.parent_post_id,
        "author": post.author_identity,
        "body": post.body,
        "created_at_unix": post.created_at_unix,
        "held": post.held,
        "placed_by": post.placed_by,
        "refused_by": post.refused_by,
    })))
}

#[derive(Deserialize)]
struct PlaceRequest {
    post_id: String,
    place: bool,
}

/// Place a held board post, or refuse it (PULSE.md §6): a
/// seated Table member's act, and no one else's — the seat is
/// checked against the Table's own roll. Placing lifts the
/// hold and names the placer on the post; refusing keeps the
/// hold and names the refuser.
async fn place_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PlaceRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    let seated = state
        .table
        .is_seated(&member)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if !seated {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only the seated may place a held post — take your seat at the Table first",
        ));
    }
    let post = state
        .plaza
        .place_post(&request.post_id, &member, request.place)
        .map_err(|error| {
            // A post that does not stand is a 404; every other
            // plain refusal is a 400 (Lane A 500-sweep, 2026-12-03).
            if error == "Post not found" {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })?;
    Ok(Json(json!({
        "post_id": post.post_id,
        "author": post.author_identity,
        "body": post.body,
        "created_at_unix": post.created_at_unix,
        "held": post.held,
        "placed_by": post.placed_by,
        "refused_by": post.refused_by,
    })))
}
