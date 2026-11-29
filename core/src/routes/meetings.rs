//! The Meetings roads (MEETINGS-AND-WORK.md §§1–2, slice M1):
//! rooms on the home node's hearth — create, the door list, the
//! room detail with its thread, posts, the join that mints a
//! LiveKit token by standing, the hand queue, the host's powers,
//! and leaving.
//!
//! Every handler resolves the member from the accounts access
//! token (the shops roads' `session_member` pattern) and acts
//! only as that member. The paths are registered auth-exempt in
//! the local router's exact fail-closed set, like the shops and
//! the library: the member token is the credential, checked in
//! every handler. Local listener only.
//!
//! When the LiveKit keys are not set on this house, EVERY road
//! answers the one unlit sentence — never a fake empty room
//! list. Non-members asking after a room get the house's
//! no-oracle refusal: the same answer as no such room.
//!
//! Host actions speak to the SFU first (the media truth) and
//! record state only after the SFU has accepted — a refused
//! media act writes nothing, not even its thread line.

use crate::meetings::{MeetingStore, Placement, door_json, detail_json, family_gate, grant_for};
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
        .route("/api/v1/meetings", get(list_rooms).post(create_room))
        .route("/api/v1/meetings/{id}", get(room_detail))
        .route("/api/v1/meetings/{id}/posts", post(post_to_room))
        .route("/api/v1/meetings/{id}/join", post(join_room))
        .route("/api/v1/meetings/{id}/hand", post(set_hand))
        .route("/api/v1/meetings/{id}/host", post(host_action))
        .route("/api/v1/meetings/{id}/leave", post(leave_room))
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

fn unlit() -> ApiError {
    bad_request(crate::meetings::UNLIT_WORDS.to_string())
}

/// The lit pipe, or the one unlit sentence every road shares.
fn lit(state: &AppState) -> Result<&crate::meetings::LiveKit, ApiError> {
    state.livekit.as_ref().ok_or_else(unlit)
}

fn no_such_room() -> ApiError {
    api_error(StatusCode::NOT_FOUND, "No such meeting room.")
}

/// The member's room, or the no-oracle refusal — a non-member
/// and a stranger to the id hear exactly the same words.
fn member_room(
    store: &MeetingStore,
    id: &str,
    member: &str,
) -> Result<crate::meetings::Room, ApiError> {
    store
        .room_for_member(id, member)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(no_such_room)
}

/// Who is present, when the SFU can be asked: a count, or `None`
/// (the door shows null) when the SFU cannot be reached. A room
/// the SFU has never heard of is an empty room, which is a count
/// of zero — ListParticipants answers for it.
async fn present(state: &AppState, room_id: &str, now: u64) -> Option<usize> {
    let livekit = state.livekit.as_ref()?;
    livekit.list_participants(room_id, now).await.ok().map(|list| list.len())
}

/// Knock on a member's wake topic about a scheduled meeting —
/// the content-free Wake knock (see `crate::wake`), spawned and
/// forgotten exactly like Talk's: a dead wake server fails
/// nothing; the room waits in the Core.
fn knock(state: &AppState, member: &str, room_id: &str) {
    if !state.wake.enabled() {
        return;
    }
    let Some(secret) = state.accounts.wake_secret(member) else {
        return;
    };
    let wake = state.wake.clone();
    let http = state.http.clone();
    let topic = crate::wake::topic_for_secret(&secret);
    let payload = crate::wake::meeting_payload(room_id);
    tokio::spawn(async move {
        wake.publish_payload(&http, &topic, &payload).await;
    });
}

#[derive(Deserialize)]
struct CreateRequest {
    name: String,
    #[serde(default)]
    members: Vec<String>,
    #[serde(default)]
    placement: Option<String>,
    #[serde(default)]
    persistent: bool,
    #[serde(default)]
    scheduled_at: Option<u64>,
    #[serde(default)]
    cap: Option<u32>,
}

/// Create a room. A scheduled room knocks on every invitee's
/// wake — never the host's; the host made the room.
async fn create_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    lit(&state)?;
    let placement = match request.placement.as_deref() {
        None => Placement::Hearth,
        Some(raw) => Placement::parse(raw)
            .ok_or_else(|| bad_request("a room stands on the 'hearth' for now".to_string()))?,
    };
    let room = state
        .meetings
        .create_room(
            &state.accounts,
            &member,
            &request.name,
            &request.members,
            placement,
            request.persistent,
            request.scheduled_at,
            request.cap,
            now,
        )
        .map_err(bad_request)?;
    if request.scheduled_at.is_some() {
        for invitee in &room.members {
            if invitee != &member {
                knock(&state, invitee, &room.id);
            }
        }
    }
    Ok(Json(door_json(&room, Some(0))))
}

/// The caller's rooms as door views, with the SFU's own present
/// count on each door — null where the SFU cannot be reached.
async fn list_rooms(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    lit(&state)?;
    let rooms = state
        .meetings
        .rooms_for(&member)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let mut views = Vec::new();
    for room in &rooms {
        views.push(door_json(room, present(&state, &room.id, now).await));
    }
    Ok(Json(json!({ "rooms": views })))
}

/// One room's door plus its thread. Members only.
async fn room_detail(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    lit(&state)?;
    let room = member_room(&state.meetings, &id, &member)?;
    let present = present(&state, &room.id, now).await;
    Ok(Json(detail_json(&room, present)))
}

#[derive(Deserialize)]
struct PostRequest {
    body: String,
}

/// Speak in the room's thread.
async fn post_to_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<PostRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    lit(&state)?;
    // The no-oracle check rides the store's member lookup: a
    // non-member's post is refused exactly like a missing room.
    member_room(&state.meetings, &id, &member)?;
    let room = state
        .meetings
        .post(&id, &member, &request.body, now)
        .map_err(|error| match error.as_str() {
            "No such meeting room." => no_such_room(),
            _ => bad_request(error),
        })?;
    let present = present(&state, &room.id, now).await;
    Ok(Json(detail_json(&room, present)))
}

/// Join the meeting: mint the member's LiveKit token, with the
/// grants their standing earns. A full room refuses plainly; an
/// unreachable SFU refuses plainly — no token is ever minted on
/// a guess. The family gate is checked again here, at the mint.
async fn join_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let livekit = lit(&state)?.clone();
    let room = member_room(&state.meetings, &id, &member)?;
    family_gate(&state.accounts, &member, &room.members).map_err(bad_request)?;
    let participants = livekit
        .list_participants(&room.id, now)
        .await
        .map_err(|_| {
            bad_request(
                "The meeting could not be reached just now, so no one can be let in.".to_string(),
            )
        })?;
    let already_in = participants.iter().any(|p| p.identity == member);
    if !already_in && participants.len() >= room.cap as usize {
        return Err(bad_request(format!(
            "This room is full — {} present of {} it can hold.",
            participants.len(),
            room.cap
        )));
    }
    let on_stage = room.stage.iter().any(|held| held == &member);
    let has_voice = room.voice.iter().any(|held| held == &member);
    let token = livekit.access_token(&room.id, &member, &grant_for(on_stage, has_voice), now);
    let mut answer = json!({
        "url": livekit.hearth_url,
        "token": token,
        "sealed": room.sealed,
        "stage": on_stage,
        "voice": has_voice,
    });
    if room.sealed {
        if let Some(key) = &room.e2ee_key {
            answer["e2ee_key"] = Value::String(key.clone());
        }
    }
    Ok(Json(answer))
}

#[derive(Deserialize)]
struct HandRequest {
    up: bool,
}

/// Raise or lower the caller's own hand.
async fn set_hand(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<HandRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    lit(&state)?;
    let room = state
        .meetings
        .set_hand(&id, &member, request.up)
        .map_err(|error| match error.as_str() {
            "No such meeting room." => no_such_room(),
            _ => bad_request(error),
        })?;
    let present = present(&state, &room.id, now).await;
    Ok(Json(door_json(&room, present)))
}

#[derive(Deserialize)]
struct HostRequest {
    action: String,
    member: String,
}

/// A host act. Media truth first: the permission change, the
/// mute, or the removal is applied at the SFU, and only then is
/// the state recorded (with its system line in the thread). A
/// media act the SFU refuses writes nothing. `pass_host` moves
/// no media, so it records directly.
async fn host_action(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<HostRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let livekit = lit(&state)?.clone();
    let room = member_room(&state.meetings, &id, &member)?;
    if room.host != member {
        return Err(bad_request("Only the room's host may do that.".to_string()));
    }
    let target = request.member.trim().to_lowercase();
    if !room.members.iter().any(|held| held == &target) {
        return Err(bad_request(format!("'{target}' is not a member of this room.")));
    }
    match request.action.as_str() {
        "stage" | "floor" | "voice" | "unvoice" => {
            // The permission the target's NEW standing earns.
            let (stage, voice) = match request.action.as_str() {
                "stage" => (true, room.voice.iter().any(|held| held == &target)),
                "floor" => (false, room.voice.iter().any(|held| held == &target)),
                "voice" => (room.stage.iter().any(|held| held == &target), true),
                _ => (room.stage.iter().any(|held| held == &target), false),
            };
            livekit
                .update_permission(&room.id, &target, &grant_for(stage, voice), now)
                .await
                .map_err(bad_request)?;
        }
        "mute" => {
            livekit.mute_participant(&room.id, &target, now).await.map_err(bad_request)?;
        }
        "remove" => {
            livekit.remove_participant(&room.id, &target, now).await.map_err(bad_request)?;
        }
        "pass_host" => {}
        _ => return Err(bad_request("That is not a host action.".to_string())),
    }
    let room = state
        .meetings
        .apply_host_action(&id, &member, &request.action, &target, now)
        .map_err(bad_request)?;
    let present = present(&state, &room.id, now).await;
    Ok(Json(detail_json(&room, present)))
}

/// Leave the meeting's live standing: off the stage, out of
/// the queue, off the voice list. The member stays a member;
/// the host leaving keeps the host role.
async fn leave_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    lit(&state)?;
    let room = state
        .meetings
        .leave(&id, &member)
        .map_err(|error| match error.as_str() {
            "No such meeting room." => no_such_room(),
            _ => bad_request(error),
        })?;
    let present = present(&state, &room.id, now).await;
    Ok(Json(door_json(&room, present)))
}
