//! Rooms routes — the chatrooms beside the boards
//! (EXPANSION.md §9; THIRTY-THREE.md space 10; the store is
//! `crate::chatrooms`). Every board may carry one room with the
//! same name and the same host: the board here is a seed-founded
//! Plaza topic, its host the topic's founder, read exactly as
//! `routes::boards` reads it. The room is the fast room —
//! presence, live text, the last stretch kept for latecomers —
//! and the pin is its bridge to the slow room: a pinned line
//! becomes a normal board post in the Plaza, with its author
//! attached, readable through the boards roads.
//!
//! Session-bound, members only, like the boards: every handler
//! resolves the member from the accounts access token. Local
//! listener only, deliberately, for the same reason: the paths
//! are exempt from the node bearer <redacted> (see
//! `is_auth_exempt` in `server.rs`), the list path exact and the
//! rest riding the `/api/v1/rooms/` prefix because the topic id
//! is part of them.
//!
//! The family version has no chatrooms at all (KIDS-MODE.md §2,
//! space 10): every road refuses a family-class account whole,
//! in the family's sentence, before anything is read or written
//! — the refusal records nothing.

use crate::chatrooms::{ChatRoom, RoomDoor, admit};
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
        .route("/api/v1/rooms", get(list_rooms))
        .route("/api/v1/rooms/{topic_id}", get(read_room))
        .route("/api/v1/rooms/{topic_id}/open", post(open_room))
        .route("/api/v1/rooms/{topic_id}/close", post(close_room))
        .route("/api/v1/rooms/{topic_id}/settings", post(room_settings))
        .route("/api/v1/rooms/{topic_id}/join", post(join_room))
        .route("/api/v1/rooms/{topic_id}/leave", post(leave_room))
        .route("/api/v1/rooms/{topic_id}/heartbeat", post(heartbeat))
        .route("/api/v1/rooms/{topic_id}/posts", post(post_line))
        .route("/api/v1/rooms/{topic_id}/marks", post(mark_line))
        .route("/api/v1/rooms/{topic_id}/pin", post(pin_line))
        .route("/api/v1/rooms/{topic_id}/report", post(report_stretch))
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

/// Best-effort social notification (run #8, lane B): a failed
/// push never fails the mark that caused it, and a member is
/// never notified of their own act. Summaries and payloads
/// carry ids and names only — never the line's words.
#[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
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
        eprintln!("rooms: could not push {kind} notification: {error}");
    }
}

fn bad_request(error: String) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, error)
}

fn internal(error: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

/// The family gate, first on every road: rooms do not exist in
/// the family version, so a family-class account is refused
/// whole and nothing is recorded — no room opened, no presence
/// stood, no line spoken, no report filed.
fn require_not_family(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_family(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            crate::chatrooms::FAMILY_WORDS,
        ));
    }
    Ok(())
}

/// The Hunt's freeze, on the speaking roads, in the Table's own
/// sentence (the boards roads' pattern).
fn require_unfrozen(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_frozen(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table — the members who review safety cases — has reviewed it.",
        ));
    }
    Ok(())
}

/// The board a room stands beside: a seed-founded Plaza topic,
/// its name, and its host — the topic's founder. An id no seed
/// founded is not a board and answers 404, exactly as the
/// boards roads answer it.
fn board_of(state: &AppState, topic_id: &str) -> Result<(String, String), ApiError> {
    let sets = state.seeds.all_completed().map_err(internal)?;
    if !sets
        .iter()
        .any(|set| set.boards.iter().any(|board| board.topic_id == topic_id))
    {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "No board stands under that name.",
        ));
    }
    let topics = state.plaza.list_topics().map_err(internal)?;
    let topic = topics
        .iter()
        .find(|topic| topic.topic_id == topic_id)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No board stands under that name."))?;
    Ok((topic.name.clone(), topic.founder_identity.clone()))
}

fn room_of(state: &AppState, topic_id: &str) -> Result<ChatRoom, ApiError> {
    state
        .chatrooms
        .room(topic_id)
        .map_err(internal)?
        .filter(|room| room.open)
        .ok_or_else(|| {
            api_error(
                StatusCode::NOT_FOUND,
                "No open room stands beside that board.",
            )
        })
}

fn presence_json(state: &AppState, topic_id: &str) -> Value {
    json!(
        state
            .chatrooms
            .presence(topic_id)
            .iter()
            .map(|held| json!({
                "member": held.member,
                "worn_name": held.worn_name,
                "joined_at": held.joined_at,
            }))
            .collect::<Vec<_>>()
    )
}

fn room_json(state: &AppState, room: &ChatRoom, with_messages: bool) -> Value {
    let mut view = json!({
        "topic_id": room.topic_id,
        "name": room.name,
        "host": room.host,
        "door": room.door.as_str(),
        "invited": room.invited,
        "allow_trolls": room.allow_trolls,
        "slow_seconds": room.slow_seconds,
        "open": room.open,
        "kept_stretch": crate::chatrooms::KEPT_STRETCH,
        "presence": presence_json(state, &room.topic_id),
    });
    if with_messages {
        view["messages"] = json!(
            room.messages
                .iter()
                .map(|held| json!({
                    "id": held.id,
                    "author": held.author,
                    "worn_name": held.worn_name,
                    "body": held.body,
                    "at": held.at,
                    "pinned": room.pinned.contains(&held.id),
                }))
                .collect::<Vec<_>>()
        );
    }
    view
}

/// Whether a room stands open to this member's reading: the
/// host always; anyone at all for a public door (reading is open
/// to every troll, saved or not, and to a reader with no session
/// — speaking is another road); otherwise anyone the door admits
/// under their own name — an invited room the member cannot
/// enter does not show them its talk.
fn may_read(room: &ChatRoom, member: &str) -> bool {
    room.door == RoomDoor::Public || member == room.host || admit(room, member, member).is_ok()
}

/// Who is reading: `None` for a reader who brought no session at
/// all (public rooms only, no account named in the answer), the
/// member for a good session, a 401 for a session that is not
/// good. A family-class reader is still refused whole.
fn reader(state: &AppState, headers: &HeaderMap, now: u64) -> Result<Option<String>, ApiError> {
    if !headers.contains_key(header::AUTHORIZATION) {
        return Ok(None);
    }
    let member = session_member(state, headers, now)?;
    require_not_family(state, &member)?;
    Ok(Some(member))
}

/// A room's public face for a reader with no session: the same
/// room, with who is standing in it reduced to the names worn.
fn room_json_open(state: &AppState, room: &ChatRoom, with_messages: bool) -> Value {
    let mut view = room_json(state, room, with_messages);
    view["presence"] = json!(
        state
            .chatrooms
            .presence(&room.topic_id)
            .iter()
            .map(|held| json!({ "worn_name": held.worn_name }))
            .collect::<Vec<_>>()
    );
    view["link"] = json!(format!("/rooms/{}", room.topic_id));
    view
}

async fn list_rooms(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now()?;
    let reader = reader(&state, &headers, now)?;
    let rooms = state.chatrooms.open_rooms().map_err(internal)?;
    let seen = |room: &&ChatRoom| match &reader {
        Some(member) => may_read(room, member),
        None => room.door == RoomDoor::Public,
    };
    let views: Vec<Value> = rooms
        .iter()
        .filter(seen)
        .map(|room| room_json_open(&state, room, false))
        .collect();
    Ok(Json(json!({ "member": reader, "rooms": views })))
}

async fn read_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(topic_id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let reader = reader(&state, &headers, now)?;
    let room = room_of(&state, &topic_id)?;
    let allowed = match &reader {
        Some(member) => may_read(&room, member),
        None => room.door == RoomDoor::Public,
    };
    if !allowed {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "This room is for the invited only, and your name is not on its list.",
        ));
    }
    Ok(Json(room_json_open(&state, &room, true)))
}

#[derive(Deserialize)]
struct OpenRequest {
    door: String,
    #[serde(default)]
    invited: Vec<String>,
    #[serde(default)]
    allow_trolls: bool,
    #[serde(default)]
    slow_seconds: u64,
}

/// Open the room beside a board: the board's host, and no one
/// else — the room carries the board's name and host by
/// construction, read from the board itself, never from the
/// request.
async fn open_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(topic_id): Path<String>,
    Json(request): Json<OpenRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_not_family(&state, &member)?;
    require_unfrozen(&state, &member)?;
    let (name, host) = board_of(&state, &topic_id)?;
    if member != host {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only the board's host may open its room.",
        ));
    }
    let door = RoomDoor::parse(&request.door).ok_or_else(|| {
        bad_request("a room's door is 'public', 'members', or 'invited'".to_string())
    })?;
    for invited in &request.invited {
        let name = invited.trim().to_lowercase();
        if !name.is_empty() && !state.accounts.member_exists(&name) {
            return Err(bad_request(format!(
                "No member named '{name}' stands in this house, so the room cannot invite them."
            )));
        }
    }
    let room = state
        .chatrooms
        .open_room(
            &topic_id,
            &name,
            &host,
            door,
            &request.invited,
            request.allow_trolls,
            request.slow_seconds,
            now,
        )
        .map_err(bad_request)?;
    Ok(Json(room_json(&state, &room, true)))
}

async fn close_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(topic_id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_not_family(&state, &member)?;
    let room = room_of(&state, &topic_id)?;
    if member != room.host {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only the room's host may close it.",
        ));
    }
    let room = state.chatrooms.close_room(&topic_id).map_err(bad_request)?;
    Ok(Json(room_json(&state, &room, false)))
}

#[derive(Deserialize)]
struct SettingsRequest {
    #[serde(default)]
    slow_seconds: Option<u64>,
    #[serde(default)]
    allow_trolls: Option<bool>,
}

/// The host's guards, raised while the room stands: slow mode,
/// and the door to troll costumes.
async fn room_settings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(topic_id): Path<String>,
    Json(request): Json<SettingsRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_not_family(&state, &member)?;
    let room = room_of(&state, &topic_id)?;
    if member != room.host {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only the room's host may set its guards.",
        ));
    }
    let room = state
        .chatrooms
        .set_guards(&topic_id, request.slow_seconds, request.allow_trolls)
        .map_err(bad_request)?;
    Ok(Json(room_json(&state, &room, false)))
}

#[derive(Deserialize)]
struct JoinRequest {
    #[serde(default)]
    worn_name: Option<String>,
}

/// Stand in a room, under the name worn in this space — the
/// member's own name by default, a persona, or a troll costume
/// where the room allows costumes. The door decides.
async fn join_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(topic_id): Path<String>,
    Json(request): Json<JoinRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_not_family(&state, &member)?;
    require_unfrozen(&state, &member)?;
    room_of(&state, &topic_id)?;
    let worn = request
        .worn_name
        .as_deref()
        .map(str::trim)
        .filter(|worn| !worn.is_empty())
        .map(str::to_string)
        // A saved troll keeps its `troll:` key but is a named
        // member now: it stands under the name it saved, not the
        // mask, unless it asks for the mask by name.
        .unwrap_or_else(|| state.accounts.display_name(&member));
    state
        .chatrooms
        .join(&topic_id, &member, &worn, now)
        .map_err(|error| api_error(StatusCode::FORBIDDEN, error))?;
    Ok(Json(json!({
        "topic_id": topic_id,
        "member": member,
        "worn_name": worn,
        "presence": presence_json(&state, &topic_id),
    })))
}

async fn leave_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(topic_id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_not_family(&state, &member)?;
    room_of(&state, &topic_id)?;
    state
        .chatrooms
        .leave(&topic_id, &member)
        .map_err(bad_request)?;
    Ok(Json(json!({
        "topic_id": topic_id,
        "presence": presence_json(&state, &topic_id),
    })))
}

async fn heartbeat(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(topic_id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_not_family(&state, &member)?;
    room_of(&state, &topic_id)?;
    state
        .chatrooms
        .heartbeat(&topic_id, &member, now)
        .map_err(bad_request)?;
    Ok(Json(json!({
        "topic_id": topic_id,
        "presence": presence_json(&state, &topic_id),
    })))
}

#[derive(Deserialize)]
struct PostRequest {
    body: String,
}

/// Speak in a room: the speaker stands in it, slow mode holds
/// a too-fast second line, and the line joins the kept stretch
/// — the store lets the oldest go past the stretch.
async fn post_line(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(topic_id): Path<String>,
    Json(request): Json<PostRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_not_family(&state, &member)?;
    require_unfrozen(&state, &member)?;
    let room = room_of(&state, &topic_id)?;
    let message = state
        .chatrooms
        .post(&topic_id, &member, &request.body, now)
        .map_err(bad_request)?;
    // The notifications (run #8): the line is stored, so every
    // member standing in the room — the presence roster is the
    // room's honest participant list: join/heartbeat keeps a name
    // standing, silence and the sweep let it go — except the
    // poster gets exactly one entry naming the room and the
    // poster, never the line's body. Members not standing in the
    // room at post time get none: presence is the roster, and no
    // wider one is invented. push_once keys each entry to this
    // stored line's id, so a retry cannot double-notify.
    // Best-effort per recipient: a failed notification must
    // never fail the post.
    let mut notified: Vec<String> = Vec::new();
    for held in state.chatrooms.presence(&topic_id) {
        if held.member == member || notified.contains(&held.member) {
            continue;
        }
        notified.push(held.member.clone());
        let _ = state.notifications.push_once(
            &held.member,
            "room".to_string(),
            member.clone(),
            format!("New post in {} from {member}", room.name),
            json!({ "topic_id": topic_id, "line_id": message.id.to_string() }),
            now,
            &format!("room:{topic_id}:{}", message.id),
        );
    }
    Ok(Json(json!({
        "id": message.id,
        "author": message.author,
        "worn_name": message.worn_name,
        "body": message.body,
        "at": message.at,
    })))
}

#[derive(Deserialize)]
struct MarkRequest {
    message_id: u64,
    mark: String,
}

/// Place or lift a Ten Mark on a line of room talk. The Rise
/// count is the pin-by-marks road's measure.
async fn mark_line(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(topic_id): Path<String>,
    Json(request): Json<MarkRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_not_family(&state, &member)?;
    require_unfrozen(&state, &member)?;
    room_of(&state, &topic_id)?;
    if !state.chatrooms.is_present(&topic_id, &member) {
        return Err(bad_request(
            "You are not standing in this room — join it first.".to_string(),
        ));
    }
    let mark = crate::table::Mark::parse(&request.mark)
        .ok_or_else(|| bad_request("that is not one of the Ten Marks".to_string()))?;
    let (placed, rise) = state
        .chatrooms
        .toggle_mark(&topic_id, &member, request.message_id, mark)
        .map_err(bad_request)?;
    // Room marks toggle like Ivy's: only a placement is an
    // event, and the line's author is named on the room record.
    // A mark on your own line notifies no one (the helper's
    // actor==owner guard), and a lift notifies no one.
    if placed {
        let author = state
            .chatrooms
            .room(&topic_id)
            .ok()
            .flatten()
            .and_then(|room| {
                room.messages
                    .iter()
                    .find(|line| line.id == request.message_id)
                    .map(|line| line.author.clone())
            });
        if let Some(author) = author {
            notify_once(
                &state,
                &author,
                &member,
                "mark",
                format!("{member} gave your message a mark"),
                json!({ "topic_id": topic_id, "message_id": request.message_id, "mark": mark.as_str() }),
                &format!(
                    "room-mark:{topic_id}:{}:{member}:{}",
                    request.message_id,
                    mark.as_str()
                ),
                now,
            );
        }
    }
    Ok(Json(json!({ "placed": placed, "rise": rise })))
}

#[derive(Deserialize)]
struct PinRequest {
    message_id: u64,
}

/// PIN TO THE BOARD: turn a line of room talk into a normal
/// board post, with its author attached — the one road from
/// ephemeral to standing. The host may pin any line; anyone
/// standing in the room may pin a line the marks have raised
/// ([`crate::chatrooms::PIN_RISE_THRESHOLD`] distinct Rise
/// marks). The post lands in the Plaza under its author's name
/// and reads back through the boards roads like any post.
async fn pin_line(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(topic_id): Path<String>,
    Json(request): Json<PinRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_not_family(&state, &member)?;
    require_unfrozen(&state, &member)?;
    let room = room_of(&state, &topic_id)?;
    let message = room
        .messages
        .iter()
        .find(|held| held.id == request.message_id)
        .cloned()
        .ok_or_else(|| bad_request("No such line stands in this room's stretch.".to_string()))?;
    if member != room.host {
        let rise = state
            .chatrooms
            .rise_count(&topic_id, request.message_id)
            .map_err(internal)?;
        if rise < crate::chatrooms::PIN_RISE_THRESHOLD {
            return Err(api_error(
                StatusCode::FORBIDDEN,
                "Only the room's host may pin a line, or the marks may — this line has not been raised by enough Rise marks.",
            ));
        }
        if !state.chatrooms.is_present(&topic_id, &member) {
            return Err(bad_request(
                "You are not standing in this room — join it first.".to_string(),
            ));
        }
    }
    let post = state
        .plaza
        .create_post(
            topic_id.clone(),
            &message.author,
            message.body.clone(),
            now,
            &state.device_keys,
        )
        .map_err(bad_request)?;
    state
        .chatrooms
        .note_pinned(&topic_id, request.message_id)
        .map_err(bad_request)?;
    Ok(Json(json!({
        "post_id": post.post_id,
        "author": post.author_identity,
        "body": post.body,
        "created_at_unix": post.created_at_unix,
    })))
}

#[derive(Deserialize)]
struct ReportRequest {
    #[serde(default)]
    from_id: Option<u64>,
    #[serde(default)]
    to_id: Option<u64>,
}

/// REPORT A STRETCH: capture the reported stretch of room talk
/// for the Table. The room stays ephemeral; the report is not —
/// the case opens in the Table's own flag machinery, its
/// snapshot the stretch spoken under the names its authors
/// wore, standing under the room-report id base so it can never
/// be mistaken for a Talk message's case.
async fn report_stretch(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(topic_id): Path<String>,
    Json(request): Json<ReportRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_not_family(&state, &member)?;
    require_unfrozen(&state, &member)?;
    room_of(&state, &topic_id)?;
    if !state.chatrooms.is_present(&topic_id, &member) {
        return Err(bad_request(
            "You are not standing in this room — join it first.".to_string(),
        ));
    }
    let (first_author, snapshot, report_no) = state
        .chatrooms
        .report_stretch(&topic_id, request.from_id, request.to_id)
        .map_err(bad_request)?;
    let case_id = crate::chatrooms::ROOM_REPORT_ID_BASE + report_no;
    let case = state
        .table
        .flag(case_id, &first_author, &snapshot, &member, now)
        .map_err(bad_request)?;
    if let Err(error) = state
        .table
        .record_mark(&member, case_id, crate::table::Mark::Flag, now)
    {
        eprintln!("rooms: the flag mark on room report {case_id} went unrecorded: {error}");
    }
    Ok(Json(json!({
        "case_id": case.id,
        "message_id": case.message_id,
        "from": case.from,
        "flagged_by": case.flagged_by,
        "body": case.body,
    })))
}
