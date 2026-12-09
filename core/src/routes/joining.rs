//! The first-comment step of joining (Run #10, Lane C) — the
//! member roads over `crate::joining`.
//!
//! The step, in the joining sequence's own order: a new member
//! activates (the accounts door marks the join there, and only
//! there), answers their seeds, the door opens and their boards
//! are founded — and then, before the joining faces call the
//! joining done, this step stands: leave a first comment on the
//! commons surface the flow lands on, which is the first post of
//! the first board the member's own seeds founded (the seed post
//! itself, the welcome words of their own board).
//!
//! - `GET /api/v1/joining/first-comment` speaks the step's state
//!   for the session member: whether it stands for them at all
//!   (`required` — false for every member who joined before this
//!   run, who is never asked), whether the welcome surface stands
//!   ready (their door has opened), and where the comment goes.
//! - `POST /api/v1/joining/first-comment` posts the comment
//!   through the normal Plaza comment road — the same store, the
//!   same bounds, the same signature the Plaza roads speak — and
//!   only then clears the step. A member with no step standing
//!   is refused in plain words; nothing is ever recorded for
//!   them.
//!
//! - `GET /api/v1/joining/waiting` is the founder's own queue:
//!   who is waiting on the porch's Scroll (name, place, when),
//!   read-only, from the Core's five-minute cache of the
//!   entrance (see `places::ScrollWaiting`). It stands on the
//!   local router only — never on the LAN — and answers a
//!   founding member alone, since it names people who have
//!   asked to join and have not been let in.
//!
//! Existing members are never gated by any of this: signing in
//! does not consult this store, and no other road checks it. The
//! step binds the joining faces of new joins, by the record the
//! activation door laid, and no one else.

use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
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
        .route(
            "/api/v1/joining/first-comment",
            get(first_comment_state).post(post_first_comment),
        )
        .route("/api/v1/joining/waiting", get(scroll_waiting))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution the boards and seeds roads perform. One vague 401
/// for every failure.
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

/// The welcome surface for a member whose door has opened: the
/// first founded board of their completed seed set, and that
/// board's first post (the seed post the board was founded with).
fn welcome_surface(state: &AppState, member: &str) -> Option<(String, String)> {
    let set = state.seeds.completed_for(member).ok().flatten()?;
    let board = set.boards.first()?;
    let posts = state.plaza.list_posts(&board.topic_id).ok()?;
    let first = posts.first()?;
    Some((board.topic_id.clone(), first.post_id.clone()))
}

fn step_json(state: &AppState, member: &str) -> Result<Value, ApiError> {
    let record = state
        .joining
        .record_for(member)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let Some(record) = record else {
        // No record: this member joined before the step existed
        // (or by a road that lays no record). They are never
        // asked, and the step is not theirs.
        return Ok(json!({
            "member": member,
            "required": false,
            "done": true,
            "ready": false,
            "topic_id": Value::Null,
            "post_id": Value::Null,
        }));
    };
    let done = record.first_comment_id.is_some();
    let (topic_id, post_id) = match welcome_surface(state, member) {
        Some((topic_id, post_id)) => (Value::String(topic_id), Value::String(post_id)),
        None => (Value::Null, Value::Null),
    };
    Ok(json!({
        "member": member,
        "required": !done,
        "done": done,
        "ready": post_id != Value::Null,
        "topic_id": topic_id,
        "post_id": post_id,
        "first_comment_id": record.first_comment_id,
    }))
}

async fn first_comment_state(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    Ok(Json(step_json(&state, &member)?))
}

/// The people waiting on the Scroll, newest first, for the
/// founder's Invite queue: `{ "waiting": [ { name, place,
/// created_at } ] }`. A sick or unconfigured entrance answers
/// the last good rows, or an empty list — never an error.
async fn scroll_waiting(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    if !state.accounts.is_founding(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "The Scroll's waiting list is the founders' to read.",
        ));
    }
    let waiting = state
        .scroll_waiting
        .waiting(
            state.entrance_base_url.as_deref(),
            state.scroll_bridge_key.as_deref(),
            now,
        )
        .await;
    Ok(Json(json!({ "waiting": waiting })))
}

#[derive(Deserialize)]
struct FirstCommentRequest {
    body: String,
}

async fn post_first_comment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<FirstCommentRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    if state.accounts.is_frozen(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table — the members who review safety cases — has reviewed it.",
        ));
    }
    let pending = state
        .joining
        .step_pending(&member)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if !pending {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "No first-comment step stands for you — it belongs to new joins, and yours is done or was never laid.",
        ));
    }
    let (_topic_id, post_id) = welcome_surface(&state, &member).ok_or_else(|| {
        api_error(
            StatusCode::BAD_REQUEST,
            "Your door has not opened yet — answer your seeds first, and your first board will be waiting.",
        )
    })?;
    // The normal comment road: the Plaza store's own create, with
    // its bounds and its signature, on the welcome post.
    let comment = state
        .plaza
        .create_comment(
            post_id,
            None,
            &member,
            request.body,
            now,
            &state.device_keys,
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    let record = state
        .joining
        .complete_step(&member, &comment.comment_id, now)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({
        "member": member,
        "required": false,
        "done": true,
        "comment": {
            "comment_id": comment.comment_id,
            "post_id": comment.post_id,
            "author": comment.author_identity,
            "body": comment.body,
            "created_at_unix": comment.created_at_unix,
        },
        "completed_at_unix": record.completed_at_unix,
    })))
}
