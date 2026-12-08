//! Talk routes — direct messages between the world's two members
//! (design: `crate::messages`). Local listener only, deliberately,
//! like the accounts door and the antechamber: there is no
//! `lan_router` here.
//!
//! IDENTITY: every route takes the member from the accounts
//! session — the `Authorization: Bearer` access token, resolved by
//! `crate::accounts` — and the sender is always that member, never
//! a name in the body. A request names only the *recipient*, and
//! the recipient must be a real account (the same check planting
//! makes of the invitee): in the two-member world that leaves
//! exactly one possible recipient, the other member. Listing shows
//! the session member's own conversation and no one else's — there
//! is no way to ask about anyone else.
//!
//! These paths are exempt from the node bearer token (see
//! `is_auth_exempt` in `server.rs`) for the same reason the seeds
//! paths are: the member's own access token is the credential, and
//! it is checked in every handler below. That exemption is also
//! the whole of what the door needed: the relay replays requests
//! against this loopback stack and adds no surface of its own, so
//! Talk rides the door exactly as the antechamber does.
//!
//! The path is `/api/v1/talk`, not `/api/v1/messages`: the bare
//! messages path already belongs to `routes::com` (the trusted-
//! device transport), an older subsystem with its own store.
//!
//! VOICE NOTES (v2): a recording is uploaded first —
//! `POST /api/v1/talk/media`, the raw bytes as the body, the
//! shape declared by Content-Type — and then sent as a message
//! whose `attachment` names the upload, so a note is never
//! half-sent. `GET /api/v1/talk/media` (the id rides as a query
//! parameter, so the path stays one exact allowlist entry) serves
//! the bytes to the two members of the conversation and no one
//! else. The media rules themselves — the cap, the shapes,
//! ownership — live in `crate::messages`.

use crate::messages::DirectMessage;
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/talk", post(send_message))
        .route("/api/v1/talk", get(list_messages))
        .route(
            "/api/v1/talk/media",
            post(upload_media).layer(DefaultBodyLimit::max(crate::messages::MAX_VOICE_NOTE_BYTES)),
        )
        .route("/api/v1/talk/media", get(download_media))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution `/api/v1/accounts/me` performs. One vague 401 for
/// every failure, matching the accounts door: these routes must
/// not become an oracle for which tokens or names are real.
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
fn require_unfrozen(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_frozen(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table — the members who review safety cases — has reviewed it.",
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
struct SendRequest {
    to: String,
    /// The words. Required for a text message (the store refuses
    /// an empty one, as in v1); a voice note's caption may be
    /// absent or empty.
    #[serde(default)]
    body: String,
    /// The media id of an uploaded voice note, when this message
    /// carries one. Absent for plain words.
    #[serde(default)]
    attachment: Option<String>,
    /// The fuse, when the sender lights one (EXPANSION.md §1):
    /// how many seconds the message stands before it vanishes —
    /// an hour, a day, or a week, and nothing else. Absent (or
    /// null) means the message stays, exactly as before vanishing
    /// existed.
    #[serde(default)]
    vanish_after_seconds: Option<u64>,
}

#[derive(Deserialize)]
struct ListParams {
    /// The last message id the reader has seen; the answer is
    /// everything newer. Absent means the whole conversation.
    since: Option<u64>,
}

async fn send_message(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<SendRequest>,
) -> ApiResult<DirectMessage> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let from = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &from)?;
    let to = request.to.trim().to_lowercase();
    // Messages go to members, not to names in the wind: the
    // recipient's account must exist, exactly as planting checks
    // the invitee. With two accounts in the world, the only
    // recipient left standing is the other member.
    let known = state
        .accounts
        .list_accounts()
        .iter()
        .any(|(name, _, _)| name == &to);
    if !known {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!(
                "There is no member with the name '{to}'. Check the name and try again — you can only send messages to Macksie members."
            ),
        ));
    }
    // Vanishing (EXPANSION.md §1): a fuse must be one of the
    // three the pillar names, and the family version does not
    // offer vanishing at all (KIDS-MODE.md §2, space 1) — a
    // vanishing message offered by or to a family-class account
    // is refused whole, in the store's own sentence, before any
    // words are recorded. An ordinary message from a kid stands
    // exactly as before: the rule refuses the fuse, never the
    // kid's words.
    if let Some(seconds) = request.vanish_after_seconds {
        if !crate::messages::vanish_lifetime_supported(seconds) {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                crate::messages::VANISH_FUSE_WORDS,
            ));
        }
        if state.accounts.is_family(&from) || state.accounts.is_family(&to) {
            return Err(api_error(
                StatusCode::FORBIDDEN,
                crate::messages::VANISH_FAMILY_WORDS,
            ));
        }
    }
    // The family version's contact rule (KIDS-MODE.md §3): a
    // kid's whole world is their family circle plus their
    // approved friends, and a grown-up who is not a linked
    // parent has no channel to a kid at all. One helper asks
    // the question for Talk and for the kingdom mail alike
    // (`crate::friends::contact_allowed`), so the rule cannot
    // drift between rooms.
    if !crate::friends::contact_allowed(&state.accounts, &state.friends, &from, &to) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            crate::friends::CONTACT_WORDS,
        ));
    }
    // A voice note names its recording; the media store vouches
    // that the upload is the sender's own and not already sent.
    let attachment = match request.attachment.as_deref().map(str::trim) {
        Some(media_id) if !media_id.is_empty() => Some(
            state
                .talk_media
                .claim(&from, media_id)
                .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
        ),
        _ => None,
    };
    let message = match (&attachment, request.vanish_after_seconds) {
        (Some(attachment), Some(seconds)) => state.talk_messages.send_voice_vanishing(
            &from,
            &to,
            &request.body,
            attachment.clone(),
            seconds,
            now,
        ),
        (Some(attachment), None) => {
            state
                .talk_messages
                .send_voice(&from, &to, &request.body, attachment.clone(), now)
        }
        (None, Some(seconds)) => {
            state
                .talk_messages
                .send_vanishing(&from, &to, &request.body, seconds, now)
        }
        (None, None) => state.talk_messages.send(&from, &to, &request.body, now),
    }
    .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    if let Some(attachment) = &attachment {
        // Bookkeeping: the upload now rides on this message. A
        // failure here must not un-send the message — downloads
        // resolve through the message record itself — so it is
        // deliberately not fatal.
        let _ = state.talk_media.mark_attached(&attachment.id, message.id);
    }
    // The notification (run #8): the words are stored, so the
    // recipient gets exactly one entry naming the sender — never
    // the message body, in the summary or the payload. push_once
    // keys the entry to this stored message's id, so a retry of
    // the same send cannot double-notify; a distinct message has
    // a distinct id and notifies once itself. Best-effort, like
    // the planner reminder producer: a failed notification must
    // never fail the send, so the result is deliberately dropped.
    // A member writing to themselves is not notified.
    if from != to {
        let _ = state.notifications.push_once(
            &to,
            "talk".to_string(),
            from.clone(),
            format!("New message from {from}"),
            json!({ "with": from, "message_id": message.id.to_string() }),
            now,
            &format!("talk:{}", message.id),
        );
    }
    // The wake: the words are stored, so now knock on the
    // recipient's ntfy topic and let their phone come and fetch
    // them. Spawned and forgotten on purpose — a slow or dead
    // wake server must never slow or fail a send, and the send
    // above has already succeeded in every way that matters. The
    // knock carries only the newest message id (see
    // `crate::wake`); voice notes ride this same path, since a
    // note is a message like any other once it is stored.
    if state.wake.enabled() {
        if let Some(secret) = state.accounts.wake_secret(&to) {
            let wake = state.wake.clone();
            let http = state.http.clone();
            let topic = crate::wake::topic_for_secret(&secret);
            let latest = message.id;
            tokio::spawn(async move {
                wake.publish(&http, &topic, latest).await;
            });
        }
    }
    Ok(Json(message))
}

async fn list_messages(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<ListParams>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    // The read runs the vanishing sweep's pass first (the
    // Split's catch-up idiom): an expired message is gone from
    // the store — and its recording from the media store —
    // before the answer is shaped, not merely hidden from it.
    crate::messages::sweep_vanished_once(&state, now);
    let messages = state
        .talk_messages
        .list_for(&member, params.since.unwrap_or(0), now)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    // The marks' arithmetic rides along: a message the Ten
    // Marks have collapsed is named as such, its words still
    // delivered — collapse is a state, not a deletion, and
    // "read it anyway" is the reader's tap (see `crate::table`).
    let collapsed = state
        .table
        .collapsed_ids()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let messages: Vec<Value> = messages
        .into_iter()
        .map(|message| {
            let mut value = serde_json::to_value(&message)
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
            if collapsed.contains(&message.id) {
                value["collapsed"] = json!(true);
            }
            Ok(value)
        })
        .collect::<Result<_, ApiError>>()?;
    let latest = state
        .talk_messages
        .latest_id()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({
        "member": member,
        "messages": messages,
        "latest": latest,
        // The member's own phone standing (Run #14): state and
        // last four only — never the full number — plus the
        // plain note the Talk face shows about calls and texts.
        "phone": crate::phone::talk_phone_json(&state.accounts, &member, state.phone_provider.switched_on()),
    })))
}

#[derive(Deserialize)]
struct MediaParams {
    /// The media id of the recording to hear. A query parameter,
    /// not a path segment, on purpose: the door's allowlist is a
    /// list of exact paths, and `/api/v1/talk/media` stays one.
    id: String,
}

/// Upload one voice note: the raw bytes are the body, spoken in
/// the shape the Content-Type declares. The answer names the
/// recording; sending it is a separate step (`POST /api/v1/talk`
/// with the id as `attachment`).
async fn upload_media(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    let mime = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.split(';').next().unwrap_or("").trim().to_lowercase())
        .unwrap_or_default();
    if !crate::messages::voice_note_mime_supported(&mime) {
        return Err(api_error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "A voice note is spoken as m4a (audio/mp4) or ogg (audio/ogg).",
        ));
    }
    let entry = state
        .talk_media
        .store_upload(&member, &mime, &body, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": entry.id,
            "mime": entry.mime,
            "size_bytes": entry.size_bytes,
        })),
    ))
}

/// Hear one voice note. The recording is served to its speaker
/// and to the member the carrying message was sent to — the pair
/// of the conversation — and to no one else: every other asking,
/// including for names that do not exist, gets the same 404, so
/// the route is not an oracle for which recordings are real.
async fn download_media(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<MediaParams>,
) -> Result<Response, ApiError> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let not_found = || api_error(StatusCode::NOT_FOUND, "No voice note by that name.");
    // The same catch-up: a vanished note's bytes have left the
    // media store, so its name answers like any unknown name.
    crate::messages::sweep_vanished_once(&state, now);
    let entry = state
        .talk_media
        .entry(&params.id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(not_found)?;
    let in_conversation = state
        .talk_messages
        .message_with_attachment(&entry.id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .map(|message| message.from == member || message.to == member)
        .unwrap_or(false);
    if entry.owner != member && !in_conversation {
        return Err(not_found());
    }
    let bytes = state
        .talk_media
        .read(&entry)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok((
        [
            (header::CONTENT_TYPE, entry.mime.clone()),
            (header::CONTENT_LENGTH, bytes.len().to_string()),
        ],
        bytes,
    )
        .into_response())
}
