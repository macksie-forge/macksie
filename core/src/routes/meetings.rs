//! The Meetings roads (MEETINGS-AND-WORK.md §§1–3, slices M1+M2):
//! rooms on the hearth or the kingdom's relay — create, the door
//! list, the room detail with its thread, posts, the join that
//! mints a LiveKit token by standing, the hand queue, the host's
//! powers, leaving, and THE MOVE between placements — plus Go
//! Live: lives on the relay only, with their three doors, Ten
//! Marks, host stage acts, and the public announcement push to
//! the entrance.
//!
//! Every handler resolves the member from the accounts access
//! token (the shops roads' `session_member` pattern) and acts
//! only as that member. The paths are registered auth-exempt in
//! the local router's exact fail-closed set, like the shops and
//! the library: the member token is the credential, checked in
//! every handler. Local listener only.
//!
//! Placement plumbing (M2): every media operation resolves its
//! room's placement pipe — hearth rooms the M1 keys, relay rooms
//! and lives the relay keys. A placement whose keys are absent
//! refuses with its one plain sentence; the other placement is
//! unaffected. When NO placement is set, the M1 unlit sentence
//! governs. Non-members asking after a room or a live get the
//! house's no-oracle refusal: the same answer as no such thing.
//!
//! Host actions speak to the SFU first (the media truth) and
//! record state only after the SFU has accepted — a refused
//! media act writes nothing, not even its thread line.
//!
//! Meetings and lives are never recorded: no such code or road
//! exists here (§2.4's law is absence).

use crate::meetings::{
    LiveDoor, MeetingStore, Placement, detail_json, door_json, family_gate, grant_for,
    live_detail_json, live_json, live_visible,
};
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
        .route("/api/v1/meetings/media", get(media_state))
        .route("/api/v1/meetings/{id}", get(room_detail))
        .route("/api/v1/meetings/{id}/posts", post(post_to_room))
        .route("/api/v1/meetings/{id}/join", post(join_room))
        .route("/api/v1/meetings/{id}/hand", post(set_hand))
        .route("/api/v1/meetings/{id}/host", post(host_action))
        .route("/api/v1/meetings/{id}/leave", post(leave_room))
        .route("/api/v1/meetings/{id}/move", post(move_room))
        .route("/api/v1/meetings/{id}/golive", post(golive_from_room))
        .route("/api/v1/lives", get(list_lives).post(create_live))
        .route("/api/v1/lives/{id}", get(live_detail))
        .route("/api/v1/lives/{id}/posts", post(post_to_live))
        .route("/api/v1/lives/{id}/marks", post(mark_live))
        .route("/api/v1/lives/{id}/join", post(join_live))
        .route("/api/v1/lives/{id}/host", post(live_host_action))
        .route("/api/v1/lives/table/queue", get(lives_table_queue))
        .route("/api/v1/lives/{id}/table", post(live_table_action))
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

/// A member by session, or a visitor when no key is presented at all.
/// A key that is presented and refused still answers 401, so a stale
/// session is told to sign in again rather than silently shrinking.
fn member_or_visitor(
    state: &AppState,
    headers: &HeaderMap,
    now: u64,
) -> Result<Option<String>, ApiError> {
    if headers.get(header::AUTHORIZATION).is_none() {
        return Ok(None);
    }
    session_member(state, headers, now).map(Some)
}

/// A visitor may watch a public live while it is on air, and nothing else.
fn visitor_may_watch(live: &crate::meetings::Live) -> bool {
    live.door == crate::meetings::LiveDoor::Public && live.ended_at.is_none()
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

fn relay_unlit() -> ApiError {
    bad_request(crate::meetings::RELAY_UNLIT_WORDS.to_string())
}

/// The pipe for one placement, when its keys are set.
fn pipe(state: &AppState, placement: Placement) -> Option<&crate::meetings::LiveKit> {
    match placement {
        Placement::Hearth => state.livekit.as_ref(),
        Placement::Relay => state.livekit_relay.as_ref(),
    }
}

/// The pipe for one placement, or that placement's one plain
/// unlit sentence.
fn lit_for(state: &AppState, placement: Placement) -> Result<&crate::meetings::LiveKit, ApiError> {
    pipe(state, placement).ok_or_else(|| match placement {
        Placement::Hearth => unlit(),
        Placement::Relay => relay_unlit(),
    })
}

/// Any pipe at all, or the M1 unlit sentence — the gate for the
/// roads that read the record and need no media truth.
/// GET /api/v1/meetings/media — whether the house's media server
/// is lit and answering, in words (app-gaps brief 3). Three honest
/// states and no more; the answer carries no URL, key, or secret.
/// The relay reports itself not built yet (slice M2) and is never
/// probed.
async fn media_state(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now()?;
    let _member = session_member(&state, &headers, now)?;
    let Some(livekit) = &state.livekit else {
        return Ok(Json(json!({
            "state": "not_set_up",
            "words": crate::meetings::UNLIT_WORDS,
            "relay": "not_built",
            "relay_words": "The kingdom's relay is not built yet.",
        })));
    };
    let answering = livekit.probe(now).await;
    Ok(Json(json!({
        "state": if answering { "answering" } else { "not_answering" },
        "words": if answering {
            "The media server is set up and answering."
        } else {
            "The media server is set up but not answering just now."
        },
        "relay": "not_built",
        "relay_words": "The kingdom's relay is not built yet.",
    })))
}

fn any_lit(state: &AppState) -> Result<(), ApiError> {
    if state.livekit.is_some() || state.livekit_relay.is_some() {
        Ok(())
    } else {
        Err(unlit())
    }
}

/// The relay pipe, or the relay sentence — every lives road,
/// since lives place only on the relay.
fn relay_lit(state: &AppState) -> Result<&crate::meetings::LiveKit, ApiError> {
    lit_for(state, Placement::Relay)
}

fn no_such_room() -> ApiError {
    api_error(StatusCode::NOT_FOUND, "No such meeting room.")
}

fn no_such_live() -> ApiError {
    api_error(StatusCode::NOT_FOUND, "No such live.")
}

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

/// A live the caller may see, or the no-oracle refusal.
fn visible_live(
    state: &AppState,
    id: &str,
    member: &str,
) -> Result<crate::meetings::Live, ApiError> {
    let live = state
        .meetings
        .live_by_id(id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(no_such_live)?;
    if live_visible(&live, &state.accounts, member) {
        Ok(live)
    } else {
        Err(no_such_live())
    }
}

/// Who is present in a room, when its placement's SFU can be
/// asked: a count, or `None` (the door shows null) when it
/// cannot be reached or that placement is unlit.
async fn present(state: &AppState, room: &crate::meetings::Room, now: u64) -> Option<usize> {
    let livekit = pipe(state, room.placement)?;
    livekit
        .list_participants(&room.id, now)
        .await
        .ok()
        .map(|list| list.len())
}

/// Watchers present at a live, by the relay's own word.
async fn watchers(state: &AppState, live_id: &str, now: u64) -> Option<usize> {
    let livekit = state.livekit_relay.as_ref()?;
    livekit
        .list_participants(live_id, now)
        .await
        .ok()
        .map(|list| list.len())
}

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

/// The public announcement push (§3, M2): when a PUBLIC live
/// starts or ends, the entrance hears of it at
/// `{entrance_base_url}/internal/lives/announce`, carrying the
/// bridge word in `X-Bridge-Secret` — the same secret the
/// accounts store already holds for the troll bridge. Best
/// effort: no entrance configured, no bridge word, or a failed
/// push is logged to stderr and never fails the road. Members
/// and invited lives are never pushed.
async fn announce(state: &AppState, live: &crate::meetings::Live) {
    if live.door != LiveDoor::Public {
        return;
    }
    let Some(base) = state.entrance_base_url.as_deref() else {
        return;
    };
    let Some(secret) = state.accounts.bridge_secret_value() else {
        eprintln!(
            "lives: no bridge word set; the public announcement for live {} was not pushed",
            live.id
        );
        return;
    };
    let url = format!("{}/internal/lives/announce", base.trim_end_matches('/'));
    let body = json!({
        "id": live.id,
        "title": live.title,
        "host": live.host,
        "started_at": live.started_at,
        "ended_at": live.ended_at,
        "on_air": live.ended_at.is_none(),
    });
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
                "lives: the entrance answered {} to the announcement for live {}",
                response.status(),
                live.id
            );
        }
        Err(error) => {
            eprintln!(
                "lives: the announcement for live {} could not be pushed ({error})",
                live.id
            );
        }
    }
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
    #[serde(default)]
    sealed: Option<bool>,
}

async fn create_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let placement = match request.placement.as_deref() {
        None => Placement::Hearth,
        Some(raw) => Placement::parse(raw).ok_or_else(|| {
            bad_request("a room stands on the 'hearth' or the 'relay'".to_string())
        })?,
    };
    lit_for(&state, placement)?;
    let room = state
        .meetings
        .create_room_ex(
            &state.accounts,
            &member,
            &request.name,
            &request.members,
            placement,
            request.persistent,
            request.scheduled_at,
            request.cap,
            request.sealed,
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

async fn list_rooms(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    any_lit(&state)?;
    let rooms = state
        .meetings
        .rooms_for(&member)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let mut views = Vec::new();
    for room in &rooms {
        views.push(door_json(room, present(&state, room, now).await));
    }
    Ok(Json(json!({ "rooms": views })))
}

async fn room_detail(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    any_lit(&state)?;
    let room = member_room(&state.meetings, &id, &member)?;
    let present = present(&state, &room, now).await;
    Ok(Json(detail_json(&room, present)))
}

#[derive(Deserialize)]
struct PostRequest {
    body: String,
}

async fn post_to_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<PostRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    any_lit(&state)?;
    member_room(&state.meetings, &id, &member)?;
    let room = state
        .meetings
        .post(&id, &member, &request.body, now)
        .map_err(|error| match error.as_str() {
            "No such meeting room." => no_such_room(),
            _ => bad_request(error),
        })?;
    let present = present(&state, &room, now).await;
    Ok(Json(detail_json(&room, present)))
}

async fn join_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    any_lit(&state)?;
    let room = member_room(&state.meetings, &id, &member)?;
    let livekit = lit_for(&state, room.placement)?.clone();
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
        "url": livekit.client_url,
        "token": token,
        "sealed": room.sealed,
        "stage": on_stage,
        "voice": has_voice,
    });
    if room.sealed
        && let Some(key) = &room.e2ee_key
    {
        answer["e2ee_key"] = Value::String(key.clone());
    }
    Ok(Json(answer))
}

#[derive(Deserialize)]
struct HandRequest {
    up: bool,
}

async fn set_hand(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<HandRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    any_lit(&state)?;
    let room = state
        .meetings
        .set_hand(&id, &member, request.up)
        .map_err(|error| match error.as_str() {
            "No such meeting room." => no_such_room(),
            _ => bad_request(error),
        })?;
    let present = present(&state, &room, now).await;
    Ok(Json(door_json(&room, present)))
}

/// Every meetings host action aims at one member (stage,
/// floor, voice, unvoice, mute, remove, pass_host), so
/// `member` stays mandatory here. Lives are different: their
/// `end` takes no member — see LiveHostRequest below.
#[derive(Deserialize)]
struct HostRequest {
    action: String,
    member: String,
}

/// A lives host act: `member` is present only for the acts
/// that aim at one (pull_up, drop). `end` carries no member,
/// so the field is optional at the wire; pull_up and drop
/// refuse plainly when it is absent, and end ignores it.
#[derive(Deserialize)]
struct LiveHostRequest {
    action: String,
    #[serde(default)]
    member: Option<String>,
}

async fn host_action(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<HostRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    any_lit(&state)?;
    let room = member_room(&state.meetings, &id, &member)?;
    let livekit = lit_for(&state, room.placement)?.clone();
    if room.host != member {
        return Err(bad_request("Only the room's host may do that.".to_string()));
    }
    let target = request.member.trim().to_lowercase();
    if !room.members.iter().any(|held| held == &target) {
        return Err(bad_request(format!(
            "'{target}' is not a member of this room."
        )));
    }
    match request.action.as_str() {
        "stage" | "floor" | "voice" | "unvoice" => {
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
            livekit
                .mute_participant(&room.id, &target, now)
                .await
                .map_err(bad_request)?;
        }
        "remove" => {
            livekit
                .remove_participant(&room.id, &target, now)
                .await
                .map_err(bad_request)?;
        }
        "pass_host" => {}
        _ => return Err(bad_request("That is not a host action.".to_string())),
    }
    let room = state
        .meetings
        .apply_host_action(&id, &member, &request.action, &target, now)
        .map_err(bad_request)?;
    let present = present(&state, &room, now).await;
    Ok(Json(detail_json(&room, present)))
}

async fn leave_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    any_lit(&state)?;
    let room = state
        .meetings
        .leave(&id, &member)
        .map_err(|error| match error.as_str() {
            "No such meeting room." => no_such_room(),
            _ => bad_request(error),
        })?;
    let present = present(&state, &room, now).await;
    Ok(Json(door_json(&room, present)))
}

#[derive(Deserialize)]
struct MoveRequest {
    to: String,
}

/// THE MOVE (§1.3): the host walks the room to the other
/// placement. The target must be lit; the room must not already
/// stand there. Nobody's live connection migrates — the door
/// view is the truth and the app re-enters.
async fn move_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<MoveRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    any_lit(&state)?;
    let room = member_room(&state.meetings, &id, &member)?;
    if room.host != member {
        return Err(bad_request("Only the room's host may do that.".to_string()));
    }
    let to = Placement::parse(&request.to)
        .ok_or_else(|| bad_request("a room moves to the 'hearth' or the 'relay'".to_string()))?;
    lit_for(&state, to)?;
    let room = state
        .meetings
        .move_room(&id, &member, to, now)
        .map_err(bad_request)?;
    let present = present(&state, &room, now).await;
    Ok(Json(detail_json(&room, present)))
}

// ---- Go Live ----

#[derive(Deserialize)]
struct CreateLiveRequest {
    title: String,
    door: String,
    #[serde(default)]
    members: Vec<String>,
    /// "video" (default) or "audio".
    #[serde(default)]
    kind: String,
    /// "ivy" (default) or "harp".
    #[serde(default)]
    app: String,
    /// Members who share the stage from the start.
    #[serde(default)]
    cohosts: Vec<String>,
}

async fn create_live(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateLiveRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    relay_lit(&state)?;
    let door = LiveDoor::parse(&request.door).ok_or_else(|| {
        bad_request("a live's door is 'public', 'members', or 'invited'".to_string())
    })?;
    let live = state
        .meetings
        .create_live(
            &state.accounts,
            &member,
            &request.title,
            door,
            &request.members,
            now,
        )
        .map_err(bad_request)?;
    let live = state
        .meetings
        .style_live(
            &live.id,
            &member,
            &request.kind,
            &request.app,
            &request.cohosts,
        )
        .map_err(bad_request)?;
    announce(&state, &live).await;
    Ok(Json(live_json(&live, Some(0))))
}

async fn list_lives(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now()?;
    let member = member_or_visitor(&state, &headers, now)?;
    relay_lit(&state)?;
    let mut lives = state
        .meetings
        .lives_for(&state.accounts, member.as_deref().unwrap_or(""))
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if member.is_none() {
        lives.retain(visitor_may_watch);
    }
    let mut views = Vec::new();
    for live in &lives {
        views.push(live_json(live, watchers(&state, &live.id, now).await));
    }
    Ok(Json(json!({ "lives": views })))
}

async fn live_detail(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    relay_lit(&state)?;
    let live = match member_or_visitor(&state, &headers, now)? {
        Some(member) => visible_live(&state, &id, &member)?,
        None => public_live(&state, &id)?,
    };
    let watchers = watchers(&state, &live.id, now).await;
    Ok(Json(live_detail_json(&live, watchers)))
}

fn public_live(state: &AppState, id: &str) -> Result<crate::meetings::Live, ApiError> {
    state
        .meetings
        .live_by_id(id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .filter(visitor_may_watch)
        .ok_or_else(no_such_live)
}

async fn post_to_live(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<PostRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    relay_lit(&state)?;
    visible_live(&state, &id, &member)?;
    let live = state
        .meetings
        .post_to_live(&id, &member, &request.body, now)
        .map_err(|error| match error.as_str() {
            "No such live." => no_such_live(),
            _ => bad_request(error),
        })?;
    let watchers = watchers(&state, &live.id, now).await;
    Ok(Json(live_detail_json(&live, watchers)))
}

#[derive(Deserialize)]
struct MarkRequest {
    mark: String,
}

async fn mark_live(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<MarkRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    relay_lit(&state)?;
    visible_live(&state, &id, &member)?;
    let mark = crate::table::Mark::parse(&request.mark)
        .ok_or_else(|| bad_request("that is not one of the Ten Marks".to_string()))?;
    let (_live, placed, counts) = state
        .meetings
        .toggle_live_mark(&id, &member, mark)
        .map_err(|error| match error.as_str() {
            "No such live." => no_such_live(),
            _ => bad_request(error),
        })?;
    Ok(Json(json!({ "placed": placed, "counts": counts })))
}

#[derive(Deserialize)]
struct JoinLiveRequest {
    role: String,
}

/// Join a live: on the stage (stage members only, publish
/// grants) or in the crowd (anyone who can see it,
/// subscribe-only). The relay's own count enforces the cap; a
/// caller already present may re-join. An ended live refuses.
async fn join_live(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<JoinLiveRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let relay = relay_lit(&state)?.clone();
    let Some(member) = member_or_visitor(&state, &headers, now)? else {
        // A visitor watches a public live from the crowd under a passing
        // name; they cannot take the stage, speak in the thread or mark.
        if request.role != "watch" {
            return Err(api_error(
                StatusCode::UNAUTHORIZED,
                "Sign in to take the stage.",
            ));
        }
        let live = public_live(&state, &id)?;
        let participants = relay.list_participants(&live.id, now).await.map_err(|_| {
            bad_request(
                "The live could not be reached just now, so no one can be let in.".to_string(),
            )
        })?;
        if participants.len() >= live.cap as usize {
            return Err(bad_request(format!(
                "This live is full: {} watching of {} it can hold.",
                participants.len(),
                live.cap
            )));
        }
        let identity = format!(
            "visitor-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..8]
        );
        let token = relay.access_token(&live.id, &identity, &grant_for(false, false), now);
        return Ok(Json(
            json!({ "url": relay.client_url, "token": token, "identity": identity, "visitor": true }),
        ));
    };
    let live = visible_live(&state, &id, &member)?;
    if live.ended_at.is_some() {
        return Err(bad_request("This live has ended.".to_string()));
    }
    let stage = match request.role.as_str() {
        "stage" => {
            if !live.stage.iter().any(|held| held == &member) {
                return Err(bad_request(
                    "Only those on the stage may join it.".to_string(),
                ));
            }
            true
        }
        "watch" => false,
        _ => {
            return Err(bad_request(
                "a live is joined as 'stage' or 'watch'".to_string(),
            ));
        }
    };
    let participants = relay.list_participants(&live.id, now).await.map_err(|_| {
        bad_request("The live could not be reached just now, so no one can be let in.".to_string())
    })?;
    let already_in = participants.iter().any(|p| p.identity == member);
    if !already_in && participants.len() >= live.cap as usize {
        return Err(bad_request(format!(
            "This live is full — {} watching of {} it can hold.",
            participants.len(),
            live.cap
        )));
    }
    let token = relay.access_token(&live.id, &member, &grant_for(stage, false), now);
    Ok(Json(json!({ "url": relay.client_url, "token": token })))
}

/// A live host act. Media truth first, like the rooms:
/// pull_up speaks UpdateParticipant only for a member who is
/// present (absent refuses plainly, nothing recorded); drop
/// unpublishes a present member; end deletes the relay room,
/// then the record closes and its line lands in the thread.
async fn live_host_action(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<LiveHostRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let relay = relay_lit(&state)?.clone();
    let live = visible_live(&state, &id, &member)?;
    if live.host != member {
        return Err(bad_request("Only the live's host may do that.".to_string()));
    }
    let target = match request.action.as_str() {
        "pull_up" | "drop" => match request
            .member
            .as_deref()
            .map(|held| held.trim().to_lowercase())
            .filter(|held| !held.is_empty())
        {
            Some(target) => target,
            None => return Err(bad_request("That host action needs a member.".to_string())),
        },
        "end" => String::new(),
        _ => return Err(bad_request("That is not a host action.".to_string())),
    };
    match request.action.as_str() {
        "pull_up" => {
            if live.ended_at.is_some() {
                return Err(bad_request("This live has ended.".to_string()));
            }
            let participants = relay
                .list_participants(&live.id, now)
                .await
                .map_err(|_| bad_request("The live could not be reached just now.".to_string()))?;
            if !participants.iter().any(|p| p.identity == target) {
                return Err(bad_request(format!(
                    "'{target}' is not in the live right now, so they cannot be pulled up."
                )));
            }
            relay
                .update_permission(&live.id, &target, &grant_for(true, false), now)
                .await
                .map_err(bad_request)?;
        }
        "drop" => {
            let participants = relay
                .list_participants(&live.id, now)
                .await
                .unwrap_or_default();
            if participants.iter().any(|p| p.identity == target) {
                relay
                    .update_permission(&live.id, &target, &grant_for(false, false), now)
                    .await
                    .map_err(bad_request)?;
            }
        }
        "end" => {
            if live.ended_at.is_none() {
                relay
                    .delete_room(&live.id, now)
                    .await
                    .map_err(bad_request)?;
            }
        }
        _ => return Err(bad_request("That is not a host action.".to_string())),
    }
    let live = state
        .meetings
        .apply_live_host_action(&id, &member, &request.action, &target, now)
        .map_err(bad_request)?;
    if request.action == "end" {
        announce(&state, &live).await;
    }
    let watchers = watchers(&state, &live.id, now).await;
    Ok(Json(live_detail_json(&live, watchers)))
}

// ---- The Round Table over lives ----

fn seated_or_refuse(state: &AppState, member: &str) -> Result<(), ApiError> {
    let seated = state
        .table
        .is_seated(member)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if seated {
        Ok(())
    } else {
        Err(api_error(
            StatusCode::FORBIDDEN,
            "Only the Round Table may do that.".to_string(),
        ))
    }
}

/// Lives on air that viewers reported, for the Round Table.
async fn lives_table_queue(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    seated_or_refuse(&state, &member)?;
    let lives = state
        .meetings
        .reported_lives()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let mut items = Vec::new();
    for live in &lives {
        items.push(live_json(live, watchers(&state, &live.id, now).await));
    }
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
struct LiveTableRequest {
    action: String,
    #[serde(default)]
    reason: String,
}

/// The Round Table ends a live, whoever hosts it. The relay room
/// closes first (media truth), then the record, with the reason in
/// the thread for all to read.
async fn live_table_action(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<LiveTableRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    seated_or_refuse(&state, &member)?;
    if request.action != "end" {
        return Err(bad_request("The Table may only end a live.".to_string()));
    }
    let live = state
        .meetings
        .live_by_id(&id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(no_such_live)?;
    if live.ended_at.is_none() {
        if let Ok(relay) = relay_lit(&state) {
            let _ = relay.delete_room(&live.id, now).await;
        }
    }
    let live = state
        .meetings
        .table_end_live(&id, &member, &request.reason, now)
        .map_err(bad_request)?;
    announce(&state, &live).await;
    let watchers = watchers(&state, &live.id, now).await;
    Ok(Json(live_detail_json(&live, watchers)))
}

// ---- A call goes live ----

#[derive(Deserialize)]
struct GoLiveFromRoomRequest {
    /// "ivy" (a video live) or "harp" (an audio live, a podcast).
    #[serde(default)]
    app: String,
    #[serde(default)]
    title: String,
    /// "public" (default) or "members".
    #[serde(default)]
    door: String,
}

/// The call's host takes it live: a new live opens, the call's
/// members share its stage (the stage holds 9, first come), and the
/// call itself stays as it was. Harp lives are audio; Ivy lives are
/// video. Everyone on the call is told in the call's thread.
async fn golive_from_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<GoLiveFromRoomRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    relay_lit(&state)?;
    let room = member_room(&state.meetings, &id, &member)?;
    if room.host != member {
        return Err(bad_request(
            "Only the call's host may take it live.".to_string(),
        ));
    }
    let app = match request.app.trim() {
        "harp" => "harp",
        "plaza" => "plaza",
        _ => "ivy",
    };
    let kind = if app == "harp" { "audio" } else { "video" };
    let door_word = if request.door.trim().is_empty() {
        "public"
    } else {
        request.door.trim()
    };
    let door = LiveDoor::parse(door_word)
        .ok_or_else(|| bad_request("a live's door is 'public' or 'members'".to_string()))?;
    if matches!(door, LiveDoor::Invited) {
        return Err(bad_request(
            "A call goes live to 'public' or 'members'.".to_string(),
        ));
    }
    let title = if request.title.trim().is_empty() {
        room.name.clone()
    } else {
        request.title.trim().to_string()
    };
    let cohosts: Vec<String> = room
        .members
        .iter()
        .filter(|held| **held != member)
        .take(8)
        .cloned()
        .collect();
    let live = state
        .meetings
        .create_live(&state.accounts, &member, &title, door, &[], now)
        .map_err(bad_request)?;
    let live = state
        .meetings
        .style_live(&live.id, &member, kind, app, &cohosts)
        .map_err(bad_request)?;
    let _ = state.meetings.post(
        &room.id,
        &member,
        &format!(
            "This call is live on {}: \"{}\"",
            match app {
                "harp" => "Harp",
                "plaza" => "the Plaza",
                _ => "Ivy",
            },
            live.title
        ),
        now,
    );
    announce(&state, &live).await;
    Ok(Json(live_json(&live, Some(0))))
}
