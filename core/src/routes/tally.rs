//! Tally routes — the polling app (app #34; design: `crate::tally`).
//!
//! IDENTITY: every road takes the member from the accounts session
//! (`Authorization: Bearer`), never a name in a body. The vote is
//! keyed by that name in the store, which is how one member gets
//! one vote. The Daily Question's poster must be a founding
//! account (knight or dame); nothing in a request can claim it.
//!
//! FAIRNESS: no road here orders by votes, comments, or any
//! engagement. Lists are newest-first or closing-soonest-first.
//! A quiet poll never names a voter to anyone; a poll that hides
//! results until voted gives its counts to the voter, the asker,
//! or everyone once it is FINAL.

use super::comments::{require_unfrozen, session_member};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use crate::tally::{self, Answer, Attach, Poll};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/tally/home", get(home))
        .route("/api/v1/tally/polls", post(create))
        .route("/api/v1/tally/polls/{id}", get(read))
        .route("/api/v1/tally/polls/{id}/vote", post(vote))
        .route("/api/v1/tally/polls/{id}/suggest", post(suggest))
        .route(
            "/api/v1/tally/polls/{id}/suggestions/{choice_id}",
            post(decide),
        )
        .route("/api/v1/tally/polls/{id}/close", post(close))
        .route("/api/v1/tally/polls/{id}/pin", post(pin))
        .route("/api/v1/tally/daily", get(daily_read).post(daily_post))
        .route(
            "/api/v1/tally/attached/{surface}/{target_id}",
            get(attached),
        )
        .route("/api/v1/tally/wall/{member}", get(wall))
        .with_state(state)
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn internal(error: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

fn not_found() -> ApiError {
    api_error(StatusCode::NOT_FOUND, "No such poll stands here.")
}

/// Unsaved trolls read, but never vote, ask, or suggest: they are
/// free to mint, so their voice could not be one member's voice.
/// A saved troll is a member account and passes.
fn require_member(state: &AppState, member: &str) -> Result<(), ApiError> {
    require_unfrozen(state, member)?;
    if state.accounts.is_troll_state(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Save your troll with a name and a password to open Tally.",
        ));
    }
    Ok(())
}

/// May this member see (and so vote in, and speak on) this poll?
/// Room polls are for that room's members only.
pub(crate) fn may_see(state: &AppState, poll: &Poll, member: &str) -> bool {
    match &poll.attach {
        Some(attach) if attach.surface == "room" => state
            .chatrooms
            .room(&attach.target_id)
            .ok()
            .flatten()
            .map(|room| crate::chatrooms::admit(&room, member, member).is_ok())
            .unwrap_or(false),
        _ => true,
    }
}

fn check_attach(state: &AppState, attach: &Attach, member: &str) -> Result<(), ApiError> {
    let bad = |words: &str| api_error(StatusCode::BAD_REQUEST, words.to_string());
    match attach.surface.as_str() {
        "plaza" => {
            let found = state
                .plaza
                .post_by_id(&attach.target_id)
                .map_err(internal)?;
            found
                .map(|_| ())
                .ok_or_else(|| bad("That Plaza post does not stand."))
        }
        "commons" => {
            let topics = state.plaza.list_topics().map_err(internal)?;
            topics
                .iter()
                .any(|t| t.topic_id == attach.target_id)
                .then_some(())
                .ok_or_else(|| bad("That Commons topic does not stand."))
        }
        "room" => {
            let room = state
                .chatrooms
                .room(&attach.target_id)
                .map_err(internal)?
                .ok_or_else(|| bad("That Room does not stand."))?;
            crate::chatrooms::admit(&room, member, member)
                .map_err(|error| api_error(StatusCode::FORBIDDEN, error))
        }
        _ => Err(bad("Attach to a plaza post, a commons topic, or a room.")),
    }
}

/// One poll as the caller may see it. Votes themselves are never
/// serialized; only counts, the caller's own answer, and (on a
/// named poll, once results are visible) who voted what.
pub(crate) fn view(poll: &Poll, caller: &str) -> Value {
    let mine = poll.votes.get(caller);
    let is_final = poll.is_closed();
    let results_visible =
        !poll.hide_until_voted || is_final || mine.is_some() || poll.asker == caller;
    let approved: Vec<Value> = poll
        .approved_choices()
        .map(|c| json!({ "choice_id": c.id, "label": c.label, "photo": c.photo, "suggested_by": c.suggested_by }))
        .collect();
    // Waiting suggestions: the asker sees all; a suggester sees their own.
    let waiting: Vec<Value> = poll
        .choices
        .iter()
        .filter(|c| !c.approved)
        .filter(|c| poll.asker == caller || c.suggested_by.as_deref() == Some(caller))
        .map(|c| json!({ "choice_id": c.id, "label": c.label, "photo": c.photo, "suggested_by": c.suggested_by }))
        .collect();
    let voters = if poll.named && results_visible {
        Some(
            poll.votes
                .iter()
                .map(|(member, vote)| json!({ "member": member, "answer": vote.answer }))
                .collect::<Vec<_>>(),
        )
    } else {
        None
    };
    json!({
        "poll_id": poll.poll_id,
        "asker": poll.asker,
        "question": poll.question,
        "kind": poll.kind,
        "yes_no": poll.yes_no,
        "choices": approved,
        "waiting_suggestions": waiting,
        "created_at_unix": poll.created_at_unix,
        "closes_at_unix": poll.closes_at_unix,
        "closed_at_unix": poll.closed_at_unix,
        "final": is_final,
        "allow_change": poll.allow_change,
        "named": poll.named,
        "hide_until_voted": poll.hide_until_voted,
        "attach": poll.attach,
        "daily": poll.daily_day.is_some(),
        "pinned": poll.pinned,
        "my_vote": mine.map(|v| &v.answer),
        "results_visible": results_visible,
        "counts": if results_visible { tally::count(poll) } else { Value::Null },
        "voters": voters,
    })
}

fn lookup(state: &AppState, id: &str, member: &str, now: u64) -> Result<Poll, ApiError> {
    let poll = state
        .tally
        .get(id, now)
        .map_err(internal)?
        .ok_or_else(not_found)?;
    if !may_see(state, &poll, member) {
        return Err(not_found());
    }
    Ok(poll)
}

#[derive(Deserialize)]
struct CreateRequest {
    #[serde(flatten)]
    poll: tally::NewPoll,
}

async fn create(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_member(&state, &member)?;
    if let Some(attach) = &request.poll.attach {
        check_attach(&state, attach, &member)?;
    }
    let poll = state
        .tally
        .create_poll(&member, request.poll, None, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(view(&poll, &member)))
}

async fn read(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    Ok(Json(view(&lookup(&state, &id, &member, now)?, &member)))
}

#[derive(Deserialize)]
struct VoteRequest {
    answer: Answer,
}

async fn vote(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<VoteRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_member(&state, &member)?;
    let before = lookup(&state, &id, &member, now)?;
    // A claim's poll (Proof) stays shut until the claim has evidence.
    super::proof::evidence_gate(&state, &before)?;
    let poll = state
        .tally
        .cast_vote(&id, &member, request.answer, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(view(&poll, &member)))
}

#[derive(Deserialize)]
struct SuggestRequest {
    label: String,
    #[serde(default)]
    photo: Option<String>,
}

async fn suggest(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<SuggestRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_member(&state, &member)?;
    let before = lookup(&state, &id, &member, now)?;
    if before.attach.as_ref().is_some_and(|a| a.surface == "proof") {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "A claim's vote has four fixed answers: True, False, Mixed, Unproven.",
        ));
    }
    state
        .tally
        .suggest(&id, &member, &request.label, request.photo, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(view(&lookup(&state, &id, &member, now)?, &member)))
}

#[derive(Deserialize)]
struct DecideRequest {
    approve: bool,
}

async fn decide(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, choice_id)): Path<(String, String)>,
    Json(request): Json<DecideRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let poll = state
        .tally
        .decide_suggestion(&id, &member, &choice_id, request.approve, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(view(&poll, &member)))
}

async fn close(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let poll = state
        .tally
        .close(&id, &member, now)
        .map_err(|_| not_found())?;
    Ok(Json(view(&poll, &member)))
}

#[derive(Deserialize)]
struct PinRequest {
    pinned: bool,
}

async fn pin(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<PinRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let poll = state
        .tally
        .pin(&id, &member, request.pinned, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(view(&poll, &member)))
}

async fn daily_read(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let today = state
        .tally
        .daily_for(now / tally::DAY, now)
        .map_err(internal)?;
    Ok(Json(json!({ "daily": today.map(|p| view(&p, &member)) })))
}

/// The Daily Question: one house question a day, posted by a
/// knight or dame (a founding account, which no member can grant
/// themselves), answered by everybody. It closes at the
/// end of its day.
async fn daily_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_member(&state, &member)?;
    // Founding accounts (the knights and dames) are marked only by
    // the operator's own command line, never by any road a member
    // can call. Table seats are NOT used: `/api/v1/table/seat` lets
    // any member sit by choice, which would make the slot self-assigned.
    if !state.accounts.is_founding(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only a knight or dame of the Round Table can post the Daily Question.",
        ));
    }
    let day = now / tally::DAY;
    let mut new = request.poll;
    new.attach = None;
    new.closes_in = None;
    let poll = state
        .tally
        .create_poll(&member, new, Some(day), now)
        .map_err(|error| {
            let status = if error.contains("already posted") {
                StatusCode::CONFLICT
            } else {
                StatusCode::BAD_REQUEST
            };
            api_error(status, error)
        })?;
    // Pin the deadline to the end of the day: a house question is for today.
    let ends = (day + 1) * tally::DAY;
    let poll = state
        .tally
        .set_deadline(&poll.poll_id, ends, now)
        .map_err(internal)?;
    Ok(Json(view(&poll, &member)))
}

/// Tally's home: your polls, polls you voted in, closing soon,
/// the Daily Question, and the newest. Time alone orders them —
/// there is no ranking by votes or comments, anywhere.
async fn home(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let mut seen: Vec<Poll> = state
        .tally
        .all(now)
        .map_err(internal)?
        .into_iter()
        .filter(|p| may_see(&state, p, &member))
        .collect();
    seen.sort_by_key(|p| std::cmp::Reverse(p.created_at_unix));
    let show = |polls: Vec<&Poll>| -> Vec<Value> {
        polls
            .into_iter()
            .take(50)
            .map(|p| view(p, &member))
            .collect()
    };
    let mine: Vec<&Poll> = seen.iter().filter(|p| p.asker == member).collect();
    let voted: Vec<&Poll> = seen
        .iter()
        .filter(|p| p.votes.contains_key(&member))
        .collect();
    let mut closing: Vec<&Poll> = seen
        .iter()
        .filter(|p| !p.is_closed() && p.closes_at_unix.is_some())
        .collect();
    closing.sort_by_key(|p| p.closes_at_unix);
    let newest: Vec<&Poll> = seen.iter().collect();
    let daily = seen
        .iter()
        .find(|p| p.daily_day == Some(now / tally::DAY))
        .map(|p| view(p, &member));
    Ok(Json(json!({
        "sentence": "Ask a question, let people vote, watch the count together.",
        "order": "Newest first, and soonest-closing first. Never ranked by votes or comments.",
        "daily": daily,
        "mine": show(mine),
        "voted": show(voted),
        "closing_soon": show(closing),
        "newest": show(newest),
    })))
}

/// Polls attached to one Plaza post, Commons topic, or Room, newest first.
async fn attached(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((surface, target_id)): Path<(String, String)>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let mut polls: Vec<Poll> = state
        .tally
        .all(now)
        .map_err(internal)?
        .into_iter()
        .filter(|p| {
            p.attach
                .as_ref()
                .is_some_and(|a| a.surface == surface && a.target_id == target_id)
        })
        .filter(|p| may_see(&state, p, &member))
        .collect();
    polls.sort_by_key(|p| std::cmp::Reverse(p.created_at_unix));
    Ok(Json(json!({
        "polls": polls.iter().map(|p| view(p, &member)).collect::<Vec<_>>()
    })))
}

/// A member's Wall shelf: the polls they pinned (FINAL) and the
/// votes they cast on *named* polls. Quiet polls never appear here.
async fn wall(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(who): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let viewer = session_member(&state, &headers, now)?;
    let mut polls: Vec<Poll> = state
        .tally
        .all(now)
        .map_err(internal)?
        .into_iter()
        .filter(|p| may_see(&state, p, &viewer))
        .collect();
    polls.sort_by_key(|p| std::cmp::Reverse(p.created_at_unix));
    let pinned: Vec<Value> = polls
        .iter()
        .filter(|p| p.pinned && p.asker == who)
        .map(|p| view(p, &viewer))
        .collect();
    let named_votes: Vec<Value> = polls
        .iter()
        .filter(|p| p.named && p.votes.contains_key(&who))
        .map(|p| {
            let vote = &p.votes[&who];
            json!({
                "poll_id": p.poll_id, "question": p.question,
                "answer": vote.answer, "voted_at_unix": vote.voted_at_unix,
            })
        })
        .collect();
    Ok(Json(
        json!({ "member": who, "pinned": pinned, "named_votes": named_votes }),
    ))
}
