//! Ivy — video sharing routes (short, medium, long).
//!
//! Run #3 (2026-12-03) adds the commons surface: the Latest and
//! Following feeds (newest first, cursor-paginated, no ranking of any
//! kind), comments, Ten-Marks (a like is a 👍 Rise), creator pages,
//! follows, and the publish/place roads. Member-acting roads resolve
//! the member from the session token, as the boards and shops roads
//! do; a frozen member may read but not speak (the Hunt's sentence);
//! a demoted member's published clip or comment is born held and a
//! seated Table member places or refuses it. Adult clips are hidden
//! from viewers who do not see adult content — linked child accounts
//! never do, and the Sanctuary default (hide) stands until a member's
//! own preferences say otherwise, exactly as on the Plaza surfaces.

use crate::ivy::{
    CAPTION_REFUSAL, DEFAULT_FEED_PAGE, MAX_CAPTION_BYTES, MAX_VIDEO_BYTES, NewVideoMeta,
    SignedVideo, VideoAudience,
};
use crate::server::AppState;
use crate::server::util::{ApiResult, api_error, now_unix};
use crate::table::Mark;
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/ivy/public/videos", get(list_public_ivy_videos))
        .route(
            "/api/v1/ivy/public/videos/{video_id}",
            get(get_public_ivy_video),
        )
        .route(
            "/api/v1/ivy/public/videos/{video_id}/stream",
            get(stream_public_ivy_video),
        )
        .route(
            "/api/v1/ivy/videos",
            get(list_ivy_videos)
                .post(create_ivy_video)
                .layer(DefaultBodyLimit::max(MAX_CREATE_BODY_BYTES)),
        )
        .route(
            "/api/v1/ivy/videos/{video_id}",
            get(get_ivy_video).delete(delete_ivy_video),
        )
        .route(
            "/api/v1/ivy/videos/{video_id}/stream",
            get(stream_ivy_video),
        )
        .route("/api/v1/ivy/videos/{video_id}/cover", get(get_ivy_cover))
        .route(
            "/api/v1/ivy/videos/{video_id}/captions",
            get(get_ivy_captions)
                .post(set_ivy_captions)
                .delete(remove_ivy_captions),
        )
        .route(
            "/api/v1/ivy/videos/{video_id}/publish",
            post(publish_ivy_video),
        )
        .route("/api/v1/ivy/videos/{video_id}/place", post(place_ivy_video))
        .route(
            "/api/v1/ivy/videos/{video_id}/comments",
            get(list_ivy_comments).post(create_ivy_comment),
        )
        .route(
            "/api/v1/ivy/videos/{video_id}/comments/held",
            get(list_held_ivy_comments),
        )
        .route(
            "/api/v1/ivy/videos/{video_id}/comments/{comment_id}/place",
            post(place_held_ivy_comment),
        )
        .route("/api/v1/ivy/videos/{video_id}/mark", post(mark_ivy_video))
        .route("/api/v1/ivy/table/queue", get(ivy_table_queue))
        .route("/api/v1/ivy/videos/{video_id}/like", post(like_ivy_video))
        .route("/api/v1/ivy/feed/latest", get(feed_latest))
        .route("/api/v1/ivy/feed/foryou", get(feed_for_you))
        .route(
            "/api/v1/ivy/mine",
            get(list_my_ivy_videos)
                .post(create_my_ivy_video)
                .layer(DefaultBodyLimit::max(MAX_MINE_BODY_BYTES)),
        )
        .route(
            "/api/v1/ivy/mine/{video_id}",
            axum::routing::delete(delete_my_ivy_video),
        )
        .route("/api/v1/ivy/mine/uploads", post(begin_upload))
        .route(
            "/api/v1/ivy/mine/uploads/{upload_id}",
            get(upload_status)
                .put(put_chunk)
                // POST too: the desktop's raw-bytes bridge speaks only POST.
                .post(put_chunk)
                .delete(cancel_upload)
                .layer(DefaultBodyLimit::max(
                    crate::ivy::UPLOAD_CHUNK_BYTES + 64 * 1024,
                )),
        )
        .route(
            "/api/v1/ivy/mine/uploads/{upload_id}/finish",
            post(finish_upload).layer(DefaultBodyLimit::max(4 * 1024 * 1024)),
        )
        .route(
            "/api/v1/ivy/mine/{video_id}/stream",
            get(stream_my_ivy_video),
        )
        .route(
            "/api/v1/ivy/mine/{video_id}/comments",
            post(set_my_ivy_comments),
        )
        .route("/api/v1/ivy/feed/following", get(feed_following))
        .route("/api/v1/ivy/creators/{creator}", get(creator_page))
        .route(
            "/api/v1/ivy/follows",
            get(list_follows).post(follow_creator),
        )
        .route(
            "/api/v1/ivy/follows/{creator}",
            axum::routing::delete(unfollow_creator),
        )
        .layer(DefaultBodyLimit::max(MAX_VIDEO_BYTES * 4 / 3 + 1024 * 1024))
        .with_state(state)
}

/// LAN visitors may list and stream public videos, but not upload or delete.
/// The Latest feed and creator pages are public reads, so they stand on
/// the LAN surface too — always with adult content hidden, as a visitor
/// has spoken no preference.
pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/ivy/videos", get(list_public_ivy_videos))
        .route("/api/v1/ivy/videos/{video_id}", get(get_public_ivy_video))
        .route(
            "/api/v1/ivy/videos/{video_id}/stream",
            get(stream_public_ivy_video),
        )
        .route(
            "/api/v1/ivy/videos/{video_id}/captions",
            get(get_public_ivy_captions),
        )
        .route("/api/v1/ivy/feed/latest", get(feed_latest_lan))
        .route("/api/v1/ivy/creators/{creator}", get(creator_page_lan))
        .with_state(state)
}

/// The member behind the presented access token — the same resolution
/// the boards and shops roads perform. One vague 401 for every
/// failure: these routes must not become an oracle for which tokens
/// or names are real.
fn session_member(
    state: &AppState,
    headers: &HeaderMap,
    now: u64,
) -> Result<String, crate::server::util::ApiError> {
    // The house key belongs to the owner on their own machine: their
    // desktop Ivy acts as them, as Notes and Plaza already do.
    if state.auth.verify_header(
        headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok()),
    ) {
        if let Some(owner) = state.library.plaza_publisher() {
            return Ok(owner.to_string());
        }
    }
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

/// The Hunt's freeze, enforced on Ivy's speaking roads: a frozen
/// account may read, and may appeal, but may not speak.
fn require_unfrozen(state: &AppState, member: &str) -> Result<(), crate::server::util::ApiError> {
    if state.accounts.is_frozen(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table — the members who review safety cases — has reviewed it.",
        ));
    }
    Ok(())
}

/// Best-effort social notification (run #8, lane B): a failed
/// push never fails the action that caused it, and a member is
/// never notified of their own act. Summaries and payloads
/// carry ids and names only — never content bodies.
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
        eprintln!("ivy: could not push {kind} notification: {error}");
    }
}

/// Whether this viewer may see adult-marked clips: never for a linked
/// child account, and only when the member's own Sanctuary preferences
/// do not hide adult content (the default hides it) — the Plaza rule.
fn adult_ok(state: &AppState, member: &str) -> bool {
    if !crate::friends::linked_parents_of(&state.accounts, member).is_empty() {
        return false;
    }
    match state.sanctuary.feed_preferences() {
        Ok(preferences) => !preferences.hide_adult_content,
        Err(_) => false,
    }
}

#[derive(Deserialize)]
struct ListQuery {
    format: Option<String>,
}

#[derive(Deserialize)]
struct FeedQuery {
    cursor: Option<String>,
    limit: Option<usize>,
    /// Ivy's three modes: short, medium or long. Absent means every length.
    #[serde(default)]
    format: Option<String>,
}

#[derive(Deserialize)]
struct CreateVideoRequest {
    title: String,
    description: String,
    format: String,
    duration_seconds: u64,
    #[serde(default)]
    audience: VideoAudience,
    #[serde(default)]
    rights_attested: bool,
    #[serde(default)]
    adult_content: bool,
    file_name: String,
    file_base64: String,
    /// Declared frame width in pixels (vertical shorts: height > width).
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    /// Optional client-supplied cover frame, base64, with its file name
    /// (the name decides the EXIF strip at the door).
    #[serde(default)]
    cover_base64: Option<String>,
    #[serde(default)]
    cover_file_name: Option<String>,
}

async fn list_ivy_videos(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListQuery>,
) -> ApiResult<Vec<SignedVideo>> {
    state
        .ivy
        .list_videos(query.format.as_deref())
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn list_public_ivy_videos(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListQuery>,
) -> ApiResult<Vec<SignedVideo>> {
    state
        .ivy
        .list_public_videos(query.format.as_deref())
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn get_ivy_video(
    State(state): State<Arc<AppState>>,
    Path(video_id): Path<String>,
) -> ApiResult<SignedVideo> {
    state
        .ivy
        .get_video(&video_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn get_public_ivy_video(
    State(state): State<Arc<AppState>>,
    Path(video_id): Path<String>,
) -> ApiResult<SignedVideo> {
    state
        .ivy
        .get_public_video(&video_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn create_ivy_video(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateVideoRequest>,
) -> ApiResult<SignedVideo> {
    let author = state.shelf_publisher_identity.clone();
    // The owner's own road (the node's token, on loopback): a clip may
    // be as big as its format allows, so a loader can shelve a Saga
    // (feature film, up to 2 GiB) in one piece.
    let cap = crate::ivy::max_bytes_for_format(&request.format);
    make_video(&state, request, &author, cap).await
}

/// A member's own upload (founder 2026-12-18: "users can post whatever
/// the fuck they want but needs to be size limited and stored on my home
/// servers"): the clip carries the member's own name, counts against their
/// own 32 GB, and is private until they publish it. In one piece a clip is
/// Glimpse-sized (64 MiB); bigger clips come up in chunks.
async fn create_my_ivy_video(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateVideoRequest>,
) -> ApiResult<SignedVideo> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    make_video(&state, request, &member, MAX_VIDEO_BYTES).await
}

async fn list_my_ivy_videos(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Vec<SignedVideo>> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    state
        .ivy
        .list_videos(None)
        .map(|all| {
            Json(
                all.into_iter()
                    .filter(|v| makes(&state, &member, v))
                    .collect(),
            )
        })
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn delete_my_ivy_video(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(video_id): Path<String>,
) -> ApiResult<SignedVideo> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let video = state
        .ivy
        .get_video(&video_id)
        .map_err(|_| api_error(StatusCode::NOT_FOUND, "Unknown video"))?;
    if !makes(&state, &member, &video) {
        return Err(api_error(StatusCode::NOT_FOUND, "Unknown video"));
    }
    state
        .ivy
        .delete_video(&video_id, &state.device_keys)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

#[derive(Deserialize)]
struct CommentsSetting {
    on: bool,
}

/// The maker turns comments on or off for one of their clips. Anyone
/// else gets the answer a missing clip gives.
async fn set_my_ivy_comments(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(video_id): Path<String>,
    Json(request): Json<CommentsSetting>,
) -> ApiResult<SignedVideo> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let video = state
        .ivy
        .get_video(&video_id)
        .map_err(|_| api_error(StatusCode::NOT_FOUND, "Unknown video"))?;
    if !makes(&state, &member, &video) {
        return Err(api_error(StatusCode::NOT_FOUND, "Unknown video"));
    }
    state
        .ivy
        .set_comments_on(&video_id, request.on)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

/// Is `member` this clip's maker? Their own clips, and for the house's
/// owner the clips the house made before members uploaded in their name.
fn makes(state: &AppState, member: &str, video: &SignedVideo) -> bool {
    video.author_identity == member
        || (state.library.plaza_publisher() == Some(member)
            && video.author_identity == state.shelf_publisher_identity)
}

/// The body bound of the owner's one-piece road: a 2 GiB Saga and a
/// 2 MiB cover as base64, plus 1 MiB for the rest of the JSON.
const MAX_CREATE_BODY_BYTES: usize = crate::ivy::MAX_LONG_VIDEO_BYTES / 3 * 4
    + 4
    + crate::ivy::MAX_COVER_BYTES / 3 * 4
    + 4
    + 1024 * 1024;
/// The body bound of the member's one-piece road: a Glimpse and a cover.
const MAX_MINE_BODY_BYTES: usize = MAX_VIDEO_BYTES * 4 / 3 + 4 * 1024 * 1024;

/// A size in words for a refusal: "2 GB", "64 MB".
fn size_words(bytes: usize) -> String {
    const GIB: usize = 1024 * 1024 * 1024;
    if bytes >= GIB && bytes.is_multiple_of(GIB) {
        format!("{} GB", bytes / GIB)
    } else {
        format!("{} MB", bytes / (1024 * 1024))
    }
}

async fn make_video(
    state: &AppState,
    mut request: CreateVideoRequest,
    author: &str,
    cap: usize,
) -> ApiResult<SignedVideo> {
    if request.file_base64.len() > cap / 3 * 4 + 8 {
        return Err(api_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("Video exceeds the {} upload limit", size_words(cap)),
        ));
    }
    // The base64 text is let go as soon as it is decoded: a 2 GiB film
    // is otherwise held as 2.7 GB of text beside its bytes.
    let file_base64 = std::mem::take(&mut request.file_base64);
    let file_bytes = STANDARD
        .decode(&file_base64)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, format!("Invalid base64: {error}")))?;
    drop(file_base64);
    let cover = match (request.cover_base64, request.cover_file_name) {
        (Some(base64), Some(name)) => {
            let bytes = STANDARD.decode(&base64).map_err(|error| {
                api_error(
                    StatusCode::BAD_REQUEST,
                    format!("Invalid cover base64: {error}"),
                )
            })?;
            Some((bytes, name))
        }
        (None, None) => None,
        _ => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "A cover frame needs both its bytes and its file name",
            ));
        }
    };

    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .ivy
        .create_video_with_meta(
            request.title,
            request.description,
            request.format,
            request.duration_seconds,
            request.audience,
            request.rights_attested,
            request.adult_content,
            file_bytes,
            &request.file_name,
            author,
            now,
            &state.device_keys,
            NewVideoMeta {
                width: request.width,
                height: request.height,
                cover,
            },
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn stream_ivy_video(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(video_id): Path<String>,
) -> Response {
    stream_video_bytes(&state, &video_id, &headers)
}

/// A member watches their own clip before they publish it.
async fn stream_my_ivy_video(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(video_id): Path<String>,
) -> Response {
    let Ok(now) = now_unix() else {
        return api_error(StatusCode::INTERNAL_SERVER_ERROR, "clock").into_response();
    };
    let member = match session_member(&state, &headers, now) {
        Ok(m) => m,
        Err(e) => return e.into_response(),
    };
    match state.ivy.get_video(&video_id) {
        Ok(v) if makes(&state, &member, &v) => stream_video_bytes(&state, &video_id, &headers),
        _ => api_error(StatusCode::NOT_FOUND, "Unknown video").into_response(),
    }
}

fn stream_video_bytes(state: &AppState, video_id: &str, headers: &HeaderMap) -> Response {
    let video = match state.ivy.get_video(video_id) {
        Ok(v) => v,
        Err(error) => return api_error(StatusCode::NOT_FOUND, error).into_response(),
    };
    // The clip rests sealed; only the pieces a range touches are opened.
    let len = match state.ivy.video_plain_len(video_id) {
        Ok(len) => len,
        Err(error) => return api_error(StatusCode::NOT_FOUND, error).into_response(),
    };
    let unreadable = |error: String| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not read video file: {error}"),
        )
        .into_response()
    };

    let content_type = guess_content_type(&video.file_name);
    // Byte ranges let a player seek and let the next clip preload its
    // head without pulling the whole file: `Range: bytes=a-b`, `a-`,
    // or `-n`. An unsatisfiable range is a plain 416.
    let (status, start, end) = match headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
    {
        Some(range) => match parse_range(range, len) {
            Some((start, end)) => (StatusCode::PARTIAL_CONTENT, start, end),
            None => {
                return Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{len}"))
                    .body(Body::empty())
                    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
            }
        },
        None => (StatusCode::OK, 0, len.saturating_sub(1)),
    };
    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ACCEPT_RANGES, "bytes");
    if status == StatusCode::PARTIAL_CONTENT {
        builder = builder.header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"));
    }
    if len == 0 {
        return builder
            .header(header::CONTENT_LENGTH, 0)
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }
    // The range streams from disk a block at a time (run 21: a seek in a
    // 1.6 GB film used to pull the whole film into memory). The first
    // block is opened before the answer is sent, so a clip that does not
    // open is a plain 500; a later piece that fails cuts the stream.
    let mut range = match state.ivy.open_video_range(video_id, start, end) {
        Ok(range) => range,
        Err(error) => return unreadable(error),
    };
    let first = match range.next_block() {
        Ok(block) => block,
        Err(error) => return unreadable(error),
    };
    builder
        .header(header::CONTENT_LENGTH, end - start + 1)
        .body(range_body(first, range))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// A body that hands out `first`, then the rest of `range` block by
/// block, each block read and opened off the async workers.
fn range_body(first: Option<Vec<u8>>, range: crate::ivy::VideoRange) -> Body {
    let head = futures_util::stream::iter(
        first.map(|b| Ok::<_, std::io::Error>(axum::body::Bytes::from(b))),
    );
    let rest = futures_util::stream::unfold(Some(range), |state| async move {
        let mut range = state?;
        let step = tokio::task::spawn_blocking(move || {
            let block = range.next_block();
            (range, block)
        })
        .await;
        match step {
            Ok((range, Ok(Some(block)))) => Some((Ok(axum::body::Bytes::from(block)), Some(range))),
            Ok((_, Ok(None))) => None,
            Ok((_, Err(error))) => Some((Err(std::io::Error::other(error)), None)),
            Err(error) => Some((Err(std::io::Error::other(error.to_string())), None)),
        }
    });
    Body::from_stream(futures_util::StreamExt::chain(head, rest))
}

/// Parse one HTTP byte range against a body length. Returns the
/// inclusive (start, end) it names, or None when it cannot be met.
fn parse_range(header_value: &str, len: u64) -> Option<(u64, u64)> {
    if len == 0 {
        return None;
    }
    let spec = header_value.strip_prefix("bytes=")?;
    if spec.contains(',') {
        return None; // one range at a time, honestly
    }
    let (start_raw, end_raw) = spec.split_once('-')?;
    if start_raw.is_empty() {
        // Suffix range: the last n bytes.
        let n: u64 = end_raw.parse().ok()?;
        if n == 0 {
            return None;
        }
        let start = len.saturating_sub(n);
        return Some((start, len - 1));
    }
    let start: u64 = start_raw.parse().ok()?;
    if start >= len {
        return None;
    }
    let end: u64 = if end_raw.is_empty() {
        len - 1
    } else {
        end_raw.parse::<u64>().ok()?.min(len - 1)
    };
    if end < start {
        return None;
    }
    Some((start, end))
}

async fn stream_public_ivy_video(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(video_id): Path<String>,
) -> Response {
    match state.ivy.get_public_video(&video_id) {
        Ok(_) => stream_video_bytes(&state, &video_id, &headers),
        Err(error) => api_error(StatusCode::NOT_FOUND, error).into_response(),
    }
}

async fn get_ivy_cover(
    State(state): State<Arc<AppState>>,
    Path(video_id): Path<String>,
) -> Response {
    let video = match state.ivy.get_public_video(&video_id) {
        Ok(v) => v,
        Err(error) => return api_error(StatusCode::NOT_FOUND, error).into_response(),
    };
    if let Err(error) = state.ivy.cover_file_path(&video_id) {
        return api_error(StatusCode::NOT_FOUND, error).into_response();
    }
    let bytes = match state.ivy.read_cover(&video_id) {
        Ok(b) => b,
        Err(error) => {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Could not read cover file: {error}"),
            )
            .into_response();
        }
    };
    let cover_name = video.cover_file_name.clone().unwrap_or_default();
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, guess_image_content_type(&cover_name))
        .header(header::CONTENT_LENGTH, bytes.len())
        .body(Body::from(bytes))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

// ---- Captions ----
//
// Captions follow the video's own visibility, as the stream does: the
// owner's local road (the node's own token, like upload and delete)
// reads them for any clip; the LAN reads them only for a public one.

#[derive(Deserialize)]
struct CaptionsRequest {
    file_base64: String,
}

fn captions_error(error: String) -> crate::server::util::ApiError {
    let status = if error == "Unknown video" || error == "This video has no captions" {
        StatusCode::NOT_FOUND
    } else if error == CAPTION_REFUSAL {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::INTERNAL_SERVER_ERROR
    };
    api_error(status, error)
}

fn captions_bytes(state: &AppState, video_id: &str) -> Response {
    if let Err(error) = state.ivy.captions_file_path(video_id) {
        return api_error(StatusCode::NOT_FOUND, error).into_response();
    }
    match state.ivy.read_captions(video_id) {
        Ok(bytes) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/vtt; charset=utf-8")
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(header::CONTENT_LENGTH, bytes.len())
            .body(Body::from(bytes))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not read captions file: {error}"),
        )
        .into_response(),
    }
}

async fn get_ivy_captions(
    State(state): State<Arc<AppState>>,
    Path(video_id): Path<String>,
) -> Response {
    captions_bytes(&state, &video_id)
}

async fn get_public_ivy_captions(
    State(state): State<Arc<AppState>>,
    Path(video_id): Path<String>,
) -> Response {
    match state.ivy.get_public_video(&video_id) {
        Ok(_) => captions_bytes(&state, &video_id),
        Err(error) => api_error(StatusCode::NOT_FOUND, error).into_response(),
    }
}

async fn set_ivy_captions(
    State(state): State<Arc<AppState>>,
    Path(video_id): Path<String>,
    Json(request): Json<CaptionsRequest>,
) -> ApiResult<SignedVideo> {
    let refuse = || api_error(StatusCode::BAD_REQUEST, CAPTION_REFUSAL);
    if request.file_base64.len() > MAX_CAPTION_BYTES * 4 / 3 + 8 {
        return Err(refuse());
    }
    let bytes = STANDARD
        .decode(&request.file_base64)
        .map_err(|_| refuse())?;
    state
        .ivy
        .set_captions(&video_id, &bytes)
        .map(Json)
        .map_err(captions_error)
}

async fn remove_ivy_captions(
    State(state): State<Arc<AppState>>,
    Path(video_id): Path<String>,
) -> ApiResult<SignedVideo> {
    state
        .ivy
        .remove_captions(&video_id)
        .map(Json)
        .map_err(captions_error)
}

async fn delete_ivy_video(
    State(state): State<Arc<AppState>>,
    Path(video_id): Path<String>,
) -> ApiResult<SignedVideo> {
    state
        .ivy
        .delete_video(&video_id, &state.device_keys)
        .map(Json)
        .map_err(|error| {
            // A video that does not stand is a 404 — the same
            // answer the read and stream roads give for it;
            // every other plain refusal is a 400 (Lane A 500-sweep, 2026-12-03).
            if error == "Unknown video" {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })
}

// ---- The feeds ----

fn feed_json(page: crate::ivy::FeedPage, tip: Value) -> Value {
    json!({
        "items": page.items,
        "next_cursor": page.next_cursor,
        // The tip line (Run #14): the Bank's one address value,
        // or nulls while none is set.
        "tip": tip,
    })
}

async fn feed_latest(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<FeedQuery>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    // A signed-in member reads by their own adult-content rule; an
    // anonymous read on the local surface hides adult clips.
    let see_adult = match session_member(&state, &headers, now) {
        Ok(member) => adult_ok(&state, &member),
        Err(_) => false,
    };
    state
        .ivy
        .feed_latest_of(
            query.format.as_deref(),
            query.cursor.as_deref(),
            query.limit.unwrap_or(DEFAULT_FEED_PAGE),
            see_adult,
        )
        .map(|page| {
            Json(feed_json(
                page,
                crate::bank::tip_json(state.bank.address().as_deref()),
            ))
        })
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// For You: the formula in `IvyStore::feed_for_you`, open to anyone; a
/// signed-in member's own marks push what they have already seen back.
async fn feed_for_you(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<FeedQuery>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now).ok();
    let see_adult = member.as_deref().is_some_and(|m| adult_ok(&state, m));
    state
        .ivy
        .feed_for_you(
            member.as_deref(),
            query.format.as_deref(),
            query.cursor.as_deref(),
            query.limit.unwrap_or(DEFAULT_FEED_PAGE),
            see_adult,
            now,
        )
        .map(|page| {
            Json(feed_json(
                page,
                crate::bank::tip_json(state.bank.address().as_deref()),
            ))
        })
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn feed_latest_lan(
    State(state): State<Arc<AppState>>,
    Query(query): Query<FeedQuery>,
) -> ApiResult<Value> {
    state
        .ivy
        .feed_latest_of(
            query.format.as_deref(),
            query.cursor.as_deref(),
            query.limit.unwrap_or(DEFAULT_FEED_PAGE),
            false,
        )
        .map(|page| {
            Json(feed_json(
                page,
                crate::bank::tip_json(state.bank.address().as_deref()),
            ))
        })
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn feed_following(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<FeedQuery>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let see_adult = adult_ok(&state, &member);
    state
        .ivy
        .feed_following_of(
            &member,
            query.format.as_deref(),
            query.cursor.as_deref(),
            query.limit.unwrap_or(DEFAULT_FEED_PAGE),
            see_adult,
        )
        .map(|page| {
            Json(feed_json(
                page,
                crate::bank::tip_json(state.bank.address().as_deref()),
            ))
        })
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn creator_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(creator): Path<String>,
    Query(query): Query<FeedQuery>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let see_adult = match session_member(&state, &headers, now) {
        Ok(member) => adult_ok(&state, &member),
        Err(_) => false,
    };
    creator_page_inner(&state, &creator, &query, see_adult)
}

async fn creator_page_lan(
    State(state): State<Arc<AppState>>,
    Path(creator): Path<String>,
    Query(query): Query<FeedQuery>,
) -> ApiResult<Value> {
    creator_page_inner(&state, &creator, &query, false)
}

fn creator_page_inner(
    state: &AppState,
    creator: &str,
    query: &FeedQuery,
    see_adult: bool,
) -> ApiResult<Value> {
    let followers = state
        .ivy
        .followers_of_creator(creator)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .ivy
        .creator_clips(
            creator,
            query.cursor.as_deref(),
            query.limit.unwrap_or(DEFAULT_FEED_PAGE),
            see_adult,
        )
        .map(|page| {
            Json(json!({
                "creator": creator,
                "follower_count": followers.len(),
                "items": page.items,
                "next_cursor": page.next_cursor,
            }))
        })
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

// ---- Publish and place ----

#[derive(Deserialize)]
struct PublishRequest {
    #[serde(default)]
    rights_attested: bool,
}

/// Publish a clip to the commons: the creator's explicit act. A
/// demoted member's clip is born held (MODERATION.md §2.5) and waits
/// for a seated Table member to place it.
async fn publish_ivy_video(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(video_id): Path<String>,
    Json(request): Json<PublishRequest>,
) -> ApiResult<SignedVideo> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    // Only the clip's maker publishes it: a member their own clips, the
    // house's owner the house's (found 2026-12-19: any member who knew a
    // private clip's id could publish it).
    let standing = state
        .ivy
        .get_video(&video_id)
        .map_err(|_| api_error(StatusCode::NOT_FOUND, "Unknown video"))?;
    if !makes(&state, &member, &standing) {
        return Err(api_error(StatusCode::NOT_FOUND, "Unknown video"));
    }
    let held = state.accounts.demotion(&member).is_some();
    let video = state
        .ivy
        .publish_video(&video_id, request.rights_attested, held, &state.device_keys)
        .map_err(|error| {
            if error == "Unknown video" {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })?;
    // The Centre's intake: a clip born held flows into the
    // Table as an Ivy case, so a panel weighs it — the held
    // queue no longer waits on one seated hand alone. The
    // seated place road and the owner's roads still stand;
    // the case's execution is tolerant of a clip another hand
    // already placed. A failed intake never unpublishes the
    // clip: it stands held, as it did before the Centre.
    if video.held
        && let Err(error) = state.table.flag_ivy(
            crate::table::IvyRef {
                video_id: video.video_id.clone(),
                comment_id: None,
            },
            &member,
            &video.title,
            now,
        )
    {
        eprintln!("ivy: the Centre's intake of a held clip failed: {error}");
    }
    if !video.held && video.audience == crate::ivy::VideoAudience::Public {
        state
            .score
            .record(&member, crate::score::Kind::Posted, Some(&video.video_id));
    }
    Ok(Json(video))
}

#[derive(Deserialize)]
struct PlaceRequest {
    place: bool,
}

/// Place a held clip, or refuse it: a seated Table member's act, and
/// no one else's — the seat is checked against the Table's own roll,
/// exactly as on the boards road.
/// The Round Table's Ivy queue: reported and held clips, for the seated only.
async fn ivy_table_queue(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let seated = state
        .table
        .is_seated(&member)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if !seated {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only the Round Table sees the queue of reported clips",
        ));
    }
    let queue = state
        .ivy
        .table_queue()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({ "items": queue })))
}

async fn place_ivy_video(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(video_id): Path<String>,
    Json(request): Json<PlaceRequest>,
) -> ApiResult<SignedVideo> {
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
            "Only the seated may place a held clip — take your seat at the Table first",
        ));
    }
    state
        .ivy
        .place_video(&video_id, &member, request.place)
        .map(Json)
        .map_err(|error| {
            if error == "Unknown video" {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })
}

// ---- Comments ----

#[derive(Deserialize)]
struct CreateCommentRequest {
    body: String,
    #[serde(default)]
    parent_comment_id: Option<String>,
}

async fn create_ivy_comment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(video_id): Path<String>,
    Json(request): Json<CreateCommentRequest>,
) -> ApiResult<crate::ivy::IvyComment> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    let comment = state
        .ivy
        .create_comment(
            &video_id,
            request.parent_comment_id,
            request.body,
            &member,
            now,
            &state.device_keys,
        )
        .map_err(|error| {
            if error == "Unknown video" {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })?;
    // A demoted member's comment is born held, in the same breath.
    let comment = if state.accounts.demotion(&member).is_some() {
        state
            .ivy
            .hold_comment(&comment.comment_id)
            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
    } else {
        comment
    };
    // The Centre's intake, as for a held clip: a comment born
    // held opens an Ivy case at the Table in the same breath.
    if comment.held
        && let Err(error) = state.table.flag_ivy(
            crate::table::IvyRef {
                video_id: video_id.clone(),
                comment_id: Some(comment.comment_id.clone()),
            },
            &member,
            &comment.body,
            now,
        )
    {
        eprintln!("ivy: the Centre's intake of a held comment failed: {error}");
    }
    // A standing comment notifies the clip's owner (best-effort).
    // A held comment stands for no reader yet, so it notifies no
    // one. The summary names the actor only — never the words.
    if !comment.held
        && let Ok(video) = state.ivy.get_video(&video_id)
    {
        notify_once(
            &state,
            &video.author_identity,
            &member,
            "comment",
            format!("{member} commented on your video"),
            json!({ "video_id": video_id, "comment_id": comment.comment_id }),
            &format!("comment:{}", comment.comment_id),
            now,
        );
    }
    Ok(Json(comment))
}

async fn list_ivy_comments(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(video_id): Path<String>,
) -> ApiResult<Vec<crate::ivy::IvyComment>> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    // A signed-in reader sees their own held words; an anonymous one
    // does not — the boards' reading rule.
    let viewer = session_member(&state, &headers, now).ok();
    state
        .ivy
        .list_comments(&video_id, viewer.as_deref())
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

/// The held comments on the member's own clip (Run #9, Lane C):
/// the owner's release valve. The store answers "Unknown video"
/// for a clip that is not the member's own, exactly as for a clip
/// that does not exist, and that answer rides home as a 404.
async fn list_held_ivy_comments(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(video_id): Path<String>,
) -> ApiResult<Vec<crate::ivy::IvyComment>> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    state
        .ivy
        .list_held_comments_for_owner(&video_id, &member)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

/// Place a held comment on the member's own clip, or refuse it
/// (Run #9, Lane C): placing publishes the comment for every
/// reader; refusing removes it. Owner-only — the store's gate
/// answers another member's clip as "Unknown video" (404).
async fn place_held_ivy_comment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((video_id, comment_id)): Path<(String, String)>,
    Json(request): Json<PlaceRequest>,
) -> ApiResult<crate::ivy::IvyComment> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    state
        .ivy
        .place_comment_by_owner(&video_id, &comment_id, &member, request.place)
        .map(Json)
        .map_err(|error| {
            if error == "Unknown video" || error == "Comment not found" {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })
}

// ---- Marks (a like is a Rise) ----

#[derive(Deserialize)]
struct MarkRequest {
    mark: String,
}

fn mark_response(
    state: &AppState,
    member: &str,
    video_id: &str,
    mark: Mark,
    now: u64,
    like: bool,
) -> ApiResult<Value> {
    // Marks stand on the commons surface: the clip must stand public.
    let video = state
        .ivy
        .get_public_video(video_id)
        .map_err(|_| api_error(StatusCode::NOT_FOUND, "Unknown video"))?;
    let (placed, counts) = state
        .ivy
        .toggle_mark(member, video_id, mark, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    // A Rise on a member's clip moves the maker's Score, both ways.
    if mark == Mark::Rise
        && video.author_identity != member
        && state.accounts.member_exists(&video.author_identity)
    {
        let kind = if placed {
            crate::score::Kind::Cheered
        } else {
            crate::score::Kind::Uncheered
        };
        state
            .score
            .record(&video.author_identity, kind, Some(video_id));
    }
    // Marks toggle: only a placement is an event. A second call
    // with the same mark withdraws it and notifies no one; the
    // dedupe key names the placement, so a re-placement after a
    // withdrawal is the same key and does not notify twice.
    if placed {
        if like {
            notify_once(
                state,
                &video.author_identity,
                member,
                "like",
                format!("{member} liked your video"),
                json!({ "video_id": video_id, "mark": mark.as_str() }),
                &format!("like:{video_id}:{member}"),
                now,
            );
        } else {
            notify_once(
                state,
                &video.author_identity,
                member,
                "mark",
                format!("{member} gave your video a mark"),
                json!({ "video_id": video_id, "mark": mark.as_str() }),
                &format!("mark:{video_id}:{member}:{}", mark.as_str()),
                now,
            );
        }
    }
    let mine = state
        .ivy
        .viewer_marks(member, video_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({
        "video_id": video_id,
        "mark": mark.as_str(),
        "placed": placed,
        "counts": counts,
        "viewer_marks": mine.iter().map(|mark| mark.as_str()).collect::<Vec<_>>(),
    })))
}

async fn mark_ivy_video(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(video_id): Path<String>,
    Json(request): Json<MarkRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    let mark = Mark::parse(&request.mark)
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "that is not one of the Ten Marks"))?;
    mark_response(&state, &member, &video_id, mark, now, false)
}

/// A like, by its plain name: a 👍 Rise mark through the Ten Marks,
/// toggled by the marks' own rule. There is no separate like counter.
async fn like_ivy_video(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(video_id): Path<String>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    mark_response(&state, &member, &video_id, Mark::Rise, now, true)
}

// ---- Follows ----

#[derive(Deserialize)]
struct FollowRequest {
    creator: String,
}

async fn follow_creator(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<FollowRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    let creator = request.creator.trim().to_string();
    // The follow road is idempotent: following a creator already
    // followed changes nothing, so the notification rides only
    // on the state change — read the standing list first.
    let already = state
        .ivy
        .follows_of_member(&member)
        .map(|follows| follows.iter().any(|standing| standing == &creator))
        .unwrap_or(false);
    let follows = state
        .ivy
        .follow(&member, &request.creator, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    if !already {
        // A re-follow after an unfollow is a new follow record
        // with a new creation stamp: the dedupe key carries the
        // stamp plus a fresh id, so the new event notifies again
        // while a repeated (no-change) follow never reaches here.
        notify_once(
            &state,
            &creator,
            &member,
            "follow",
            format!("{member} follows you now"),
            json!({ "creator": creator, "follower": member }),
            &format!("follow:{member}:{creator}:{now}:{}", uuid::Uuid::new_v4()),
            now,
        );
    }
    Ok(Json(json!({ "follows": follows })))
}

async fn unfollow_creator(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(creator): Path<String>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    state
        .ivy
        .unfollow(&member, &creator)
        .map(|follows| Json(json!({ "follows": follows })))
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn list_follows(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    state
        .ivy
        .follows_of_member(&member)
        .map(|follows| Json(json!({ "follows": follows })))
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn guess_content_type(file_name: &str) -> &'static str {
    let lower = file_name.to_lowercase();
    if lower.ends_with(".mp4") {
        "video/mp4"
    } else if lower.ends_with(".webm") {
        "video/webm"
    } else if lower.ends_with(".ogv") || lower.ends_with(".ogg") {
        "video/ogg"
    } else if lower.ends_with(".mov") {
        "video/quicktime"
    } else if lower.ends_with(".avi") {
        "video/x-msvideo"
    } else {
        "video/mp4"
    }
}

fn guess_image_content_type(file_name: &str) -> &'static str {
    let lower = file_name.to_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else {
        "image/jpeg"
    }
}

// ---- Chunked uploads (Tales and Sagas: up to 256 MB and 2 GB) ----

#[derive(Deserialize)]
struct BeginUpload {
    file_name: String,
    format: String,
    size_bytes: u64,
}

fn upload_json(u: &crate::ivy::Upload) -> Value {
    json!({
        "upload_id": u.id,
        "received": u.received,
        "size_bytes": u.size_bytes,
        "chunk_bytes": crate::ivy::UPLOAD_CHUNK_BYTES,
        "format": u.format,
    })
}

fn upload_error(error: String) -> crate::server::util::ApiError {
    if error.contains("not here") {
        api_error(StatusCode::NOT_FOUND, error)
    } else if error.starts_with("Expected the chunk") {
        api_error(StatusCode::CONFLICT, error)
    } else {
        api_error(StatusCode::BAD_REQUEST, error)
    }
}

async fn begin_upload(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(r): Json<BeginUpload>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    let upload = state
        .ivy
        .begin_upload(&member, &r.file_name, &r.format, r.size_bytes, now)
        .map_err(upload_error)?;
    Ok(Json(upload_json(&upload)))
}

async fn upload_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(upload_id): Path<String>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let upload = state
        .ivy
        .upload_of(&member, &upload_id)
        .ok_or_else(|| upload_error("That upload is not here.".to_string()))?;
    Ok(Json(upload_json(&upload)))
}

#[derive(Deserialize)]
struct ChunkQuery {
    offset: u64,
}

async fn put_chunk(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(upload_id): Path<String>,
    Query(q): Query<ChunkQuery>,
    body: axum::body::Bytes,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let upload = state
        .ivy
        .add_chunk(&member, &upload_id, q.offset, &body)
        .map_err(upload_error)?;
    Ok(Json(upload_json(&upload)))
}

async fn cancel_upload(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(upload_id): Path<String>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    state
        .ivy
        .cancel_upload(&member, &upload_id)
        .map_err(upload_error)?;
    Ok(Json(json!({ "cancelled": upload_id })))
}

#[derive(Deserialize)]
struct FinishUpload {
    title: String,
    #[serde(default)]
    description: String,
    duration_seconds: u64,
    #[serde(default)]
    audience: VideoAudience,
    #[serde(default)]
    rights_attested: bool,
    #[serde(default)]
    adult_content: bool,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    cover_base64: Option<String>,
    #[serde(default)]
    cover_file_name: Option<String>,
}

/// The last chunk is in: the clip is stripped, checked and shelved like
/// any other, private until its maker publishes it.
async fn finish_upload(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(upload_id): Path<String>,
    Json(r): Json<FinishUpload>,
) -> ApiResult<SignedVideo> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    let cover = match (r.cover_base64, r.cover_file_name) {
        (Some(base64), Some(name)) => Some((
            STANDARD.decode(&base64).map_err(|error| {
                api_error(
                    StatusCode::BAD_REQUEST,
                    format!("Invalid cover base64: {error}"),
                )
            })?,
            name,
        )),
        (None, None) => None,
        _ => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "A cover frame needs both its bytes and its file name",
            ));
        }
    };
    let (upload, bytes) = state
        .ivy
        .take_upload(&member, &upload_id)
        .map_err(upload_error)?;
    let ivy = &state.ivy;
    let keys = &state.device_keys;
    let video = ivy
        .create_video_with_meta(
            r.title,
            r.description,
            upload.format.clone(),
            r.duration_seconds,
            r.audience,
            r.rights_attested,
            r.adult_content,
            bytes,
            &upload.file_name,
            &member,
            now,
            keys,
            NewVideoMeta {
                width: r.width,
                height: r.height,
                cover,
            },
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(video))
}
