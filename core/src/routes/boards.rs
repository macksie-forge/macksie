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
    routing::get,
};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/boards", get(list_boards))
        .route("/api/v1/boards/{topic_id}", get(read_board))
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

/// One founded board as both routes speak of it: the gift, the
/// Plaza topic it lives in, and the pair whose seed founded it.
fn board_json(set: &SeedSet, gift: &crate::seeds::Gift, topic_id: &str, name: Option<&str>, founded_at_unix: Option<u64>) -> Value {
    json!({
        "gift": gift,
        "topic_id": topic_id,
        "name": name,
        "inviter": set.inviter,
        "invitee": set.invitee,
        "founded_at_unix": founded_at_unix,
    })
}

async fn list_boards(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let topics = state
        .plaza
        .list_topics()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let by_id: HashMap<&str, &crate::plaza::SignedTopic> =
        topics.iter().map(|topic| (topic.topic_id.as_str(), topic)).collect();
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
    let (set, board) = founding.ok_or_else(|| {
        api_error(StatusCode::NOT_FOUND, "No board stands under that name.")
    })?;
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
    let posts: Vec<Value> = posts
        .iter()
        .map(|post| {
            json!({
                "post_id": post.post_id,
                "author": post.author_identity,
                "body": post.body,
                "created_at_unix": post.created_at_unix,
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
