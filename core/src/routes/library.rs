//! The Library roads (PHOTOS-AND-FILES.md §2): the house's
//! pictures, files and music shelves, served to the node's
//! OWNER only (security audit F1, 2026-12-01).
//!
//! Every handler resolves the member from the accounts access
//! token (the `session_member` pattern of the shops roads) and
//! the paths are registered auth-exempt beside them — the
//! member token is the credential, checked in every handler.
//! On the shelf roads the member must also BE the node's
//! owner (the `owner_member` gate below): the shelves hold
//! the owner's own pictures, music and files, so an account
//! on this node is never by itself a key to them. Anyone else
//! ever sees a picture only by the owner's exact signed grant
//! (the Kin grant roads in pic.rs, untouched). The Plaza wall
//! roads keep their own gates: the picks are the owner's, the
//! wall itself stays readable by the node's members.
//! Local listener only, like the shops: the library rides home
//! through the door.
//!
//! Refusals are plain words in the house `{error}` shape: an
//! unlit shelf, a path outside the root, an upload over the
//! cap, a malformed strippable image, an unknown album.

use crate::library::{
    LIBRARY_OWNER_WORDS, PLAZA_FAMILY_WORDS, PLAZA_NOT_PUBLISHED_WORDS, PLAZA_OWNER_WORDS, Shelf,
    UNLIT_WORDS, VERSIONS_FAMILY_WORDS, content_type_for, version_json,
};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::Response,
    routing::{get, post},
};
use futures_util::TryStreamExt as _;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/library", get(summary))
        .route("/api/v1/library/shelf", get(shelf))
        .route("/api/v1/library/photos", get(photos))
        .route("/api/v1/library/files", get(files))
        .route("/api/v1/library/music", get(music))
        .route("/api/v1/library/bytes", get(bytes))
        .route(
            "/api/v1/library/upload",
            post(upload).layer(DefaultBodyLimit::disable()),
        )
        .route("/api/v1/library/rescan", post(rescan))
        .route("/api/v1/library/albums", get(albums).post(make_album))
        .route("/api/v1/library/albums/{id}/add", post(album_add))
        .route("/api/v1/library/albums/{id}/remove", post(album_remove))
        .route("/api/v1/library/albums/{id}/drop", post(album_drop))
        .route("/api/v1/library/label", post(label))
        .route(
            "/api/v1/library/versions",
            get(list_versions).post(snapshot_version),
        )
        .route(
            "/api/v1/library/versions/{id}/restore",
            post(restore_version),
        )
        .route("/api/v1/library/versions/{id}/forget", post(forget_version))
        .route("/api/v1/library/publish", post(publish))
        .route("/api/v1/library/unpublish", post(unpublish))
        .route("/api/v1/library/plaza", get(plaza_wall))
        .route("/api/v1/library/plaza/bytes", get(plaza_bytes))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution the shops perform. One vague 401 for every
/// failure.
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

/// The owner gate for the shelf roads (F1): the signed-in
/// member must BE the node's shelf owner, named by
/// `backup_member_name` in the Core config and read through
/// the store's `shelf_owner`. A non-owner member is refused
/// in plain words; no owner named in the config, no Library
/// for anyone — the gate fails closed. (Run #18: this gate
/// is the SHELF owner only; the Plaza publisher is a
/// separate role, see `plaza_member` below.)
fn owner_member(state: &AppState, headers: &HeaderMap, now: u64) -> Result<String, ApiError> {
    let member = session_member(state, headers, now)?;
    if !state.library.is_shelf_owner(&member) {
        return Err(api_error(StatusCode::FORBIDDEN, LIBRARY_OWNER_WORDS));
    }
    Ok(member)
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn bad_request(error: String) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, error)
}

/// `GET /api/v1/library` — the three shelves' standing.
async fn summary(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let _member = owner_member(&state, &headers, now()?)?;
    Ok(Json(state.library.summary_json()))
}

/// `POST /api/v1/library/rescan` — the index is rebuilt from
/// the roots, and the answer is the summary it now reads.
async fn rescan(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let _member = owner_member(&state, &headers, now()?)?;
    state.library.rescan();
    Ok(Json(state.library.summary_json()))
}

/// `GET /api/v1/library/photos` — the pictures shelf as a
/// timeline, paged, searched, and gathered by album.
/// GET /api/v1/library/shelf — the public shelf, read through
/// the Core's cached entrance reader (app-gaps brief 5). The
/// Core stores none of it; the count is the shelf's own. Session
/// member only, like its neighbours.
async fn shelf(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now()?;
    let _member = session_member(&state, &headers, now)?;
    let rows = state
        .library_shelf
        .shelf(state.entrance_base_url.as_deref(), now)
        .await;
    Ok(Json(json!({
        "about": "This is the public shelf — works anyone may read and keep.",
        "count": rows.len(),
        "shelf": rows,
    })))
}

async fn photos(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let _member = owner_member(&state, &headers, now()?)?;
    if !state.library.is_lit(Shelf::Pictures) {
        return Err(bad_request(UNLIT_WORDS.to_string()));
    }
    let offset: usize = query
        .get("offset")
        .and_then(|raw| raw.parse().ok())
        .unwrap_or(0);
    let limit: usize = query
        .get("limit")
        .and_then(|raw| raw.parse().ok())
        .filter(|limit| *limit > 0)
        .unwrap_or(60)
        .min(500);
    let q = query.get("q").map(String::as_str).unwrap_or("");
    let album_paths = match query.get("album") {
        Some(album_id) if !album_id.is_empty() => {
            Some(state.library.album_paths(album_id).map_err(bad_request)?)
        }
        _ => None,
    };
    let (items, total) = state
        .library
        .photos(offset, limit, q, album_paths.as_deref());
    Ok(Json(json!({ "items": items, "total": total })))
}

/// `GET /api/v1/library/files` — one folder of the files
/// shelf, folders first then newest.
async fn files(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let _member = owner_member(&state, &headers, now()?)?;
    let folder = query.get("folder").map(String::as_str).unwrap_or("");
    let (items, total) = state.library.files_listing(folder).map_err(bad_request)?;
    Ok(Json(json!({ "items": items, "total": total })))
}

/// `GET /api/v1/library/music` — one folder of the music
/// shelf, in the files shelf's own shape: folders first,
/// then its tracks newest first.
async fn music(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let _member = owner_member(&state, &headers, now()?)?;
    let folder = query.get("folder").map(String::as_str).unwrap_or("");
    let (items, total) = state
        .library
        .shelf_listing(Shelf::Music, folder)
        .map_err(bad_request)?;
    Ok(Json(json!({ "items": items, "total": total })))
}

/// One range of a file, parsed from a `Range` header — the
/// nav-pack pattern: `start-end`, `start-`, `-suffix`; anything
/// else is refused and the caller answers 416.
fn parse_range(header_value: &str, size: u64) -> Option<(u64, u64)> {
    let spec = header_value.trim().strip_prefix("bytes=")?;
    if spec.contains(',') {
        return None;
    }
    let (start_raw, end_raw) = spec.split_once('-')?;
    if start_raw.is_empty() {
        let suffix: u64 = end_raw.trim().parse().ok()?;
        if suffix == 0 || size == 0 {
            return None;
        }
        let len = suffix.min(size);
        return Some((size - len, len));
    }
    let start: u64 = start_raw.trim().parse().ok()?;
    if start >= size {
        return None;
    }
    let end: u64 = if end_raw.trim().is_empty() {
        size - 1
    } else {
        end_raw.trim().parse().ok()?
    };
    if end < start || end >= size {
        return None;
    }
    Some((start, end - start + 1))
}

/// `GET /api/v1/library/bytes` — one file's bytes, whole or by
/// Range, with the content type its extension speaks.
async fn bytes(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, ApiError> {
    let _member = owner_member(&state, &headers, now()?)?;
    let shelf = query
        .get("shelf")
        .and_then(|raw| Shelf::parse(raw))
        .ok_or_else(|| bad_request("A shelf is pictures, files or music.".to_string()))?;
    let rel = query.get("path").map(String::as_str).unwrap_or("");
    let path = state
        .library
        .resolve_bytes(shelf, rel)
        .map_err(bad_request)?;
    let size = tokio::fs::metadata(&path)
        .await
        .map(|metadata| metadata.len())
        .map_err(|error| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("That file would not speak: {error}"),
            )
        })?;
    let range = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
        .map(|value| parse_range(value, size));
    let (start, len, partial) = match range {
        Some(Some(span)) => (span.0, span.1, true),
        Some(None) => {
            let mut response = Response::new(Body::empty());
            *response.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
            response.headers_mut().insert(
                header::CONTENT_RANGE,
                format!("bytes */{size}").parse().expect("range header"),
            );
            return Ok(response);
        }
        None => (0, size, false),
    };
    let mut file = tokio::fs::File::open(&path).await.map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("That file would not open: {error}"),
        )
    })?;
    if start > 0 {
        use tokio::io::AsyncSeekExt;
        file.seek(std::io::SeekFrom::Start(start))
            .await
            .map_err(|error| {
                api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("That file would not seek: {error}"),
                )
            })?;
    }
    let stream = tokio_util::io::ReaderStream::new(file.take(len));
    let mut response = Response::new(Body::from_stream(stream));
    *response.status_mut() = if partial {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let headers_out = response.headers_mut();
    headers_out.insert(
        header::CONTENT_TYPE,
        content_type_for(&name).parse().expect("content type"),
    );
    headers_out.insert(
        header::CONTENT_LENGTH,
        len.to_string().parse().expect("content length"),
    );
    headers_out.insert(
        header::ACCEPT_RANGES,
        "bytes".parse().expect("accept ranges"),
    );
    if partial {
        headers_out.insert(
            header::CONTENT_RANGE,
            format!("bytes {}-{}/{}", start, start + len - 1, size)
                .parse()
                .expect("content range"),
        );
    }
    Ok(response)
}

/// `POST /api/v1/library/upload` — the raw request body IS the
/// file (the Talk voice pattern, bigger): streamed to a temp
/// file under the shelf's cap, stripped at the door when a
/// picture (§1), then placed by the store — never overwriting.
async fn upload(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    body: Body,
) -> ApiResult<Value> {
    let now = now()?;
    let _member = owner_member(&state, &headers, now)?;
    let shelf = query
        .get("shelf")
        .and_then(|raw| Shelf::parse(raw))
        .ok_or_else(|| bad_request("A shelf is pictures, files or music.".to_string()))?;
    if !state.library.is_lit(shelf) {
        return Err(bad_request(UNLIT_WORDS.to_string()));
    }
    let name = query.get("name").map(String::as_str).unwrap_or("");
    if name.trim().is_empty() {
        return Err(bad_request("An upload needs a name.".to_string()));
    }
    let cap = shelf.upload_cap();
    let temp = state.library.new_upload_temp();
    let streamed = stream_to_temp(body, &temp, cap).await;
    let written = match streamed {
        Ok(written) => written,
        Err(error) => {
            let _ = tokio::fs::remove_file(&temp).await;
            return Err(error);
        }
    };
    if written > cap {
        let _ = tokio::fs::remove_file(&temp).await;
        return Err(api_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!(
                "That is larger than this shelf takes — {} at most.",
                if shelf == Shelf::Pictures {
                    "100 MiB"
                } else {
                    "2 GiB"
                }
            ),
        ));
    }
    let folder = query.get("folder").map(String::as_str);
    match state.library.finish_upload(shelf, name, folder, &temp, now) {
        Ok((path, size, stripped)) => Ok(Json(json!({
            "path": path,
            "size": size,
            "stripped": stripped,
        }))),
        Err(error) => {
            let _ = tokio::fs::remove_file(&temp).await;
            Err(bad_request(error))
        }
    }
}

/// Stream a request body into a temp file, counting as it
/// goes; the read stops one byte past the cap so an over-cap
/// upload is refused without ever resting whole.
async fn stream_to_temp(body: Body, temp: &std::path::Path, cap: u64) -> Result<u64, ApiError> {
    let stream = body.into_data_stream().map_err(std::io::Error::other);
    let reader = tokio_util::io::StreamReader::new(stream);
    tokio::pin!(reader);
    let mut limited = reader.as_mut().take(cap + 1);
    let mut file = tokio::fs::File::create(temp).await.map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The upload's resting place would not open: {error}"),
        )
    })?;
    let written = tokio::io::copy(&mut limited, &mut file)
        .await
        .map_err(|error| {
            api_error(
                StatusCode::BAD_REQUEST,
                format!("The upload broke on its way in: {error}"),
            )
        })?;
    file.flush().await.map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The upload would not settle: {error}"),
        )
    })?;
    Ok(written)
}

/// `GET /api/v1/library/albums` — the hand-made albums.
async fn albums(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let _member = owner_member(&state, &headers, now()?)?;
    Ok(Json(json!({ "albums": state.library.albums() })))
}

#[derive(Deserialize)]
struct AlbumRequest {
    name: String,
}

/// `POST /api/v1/library/albums` — make an album.
async fn make_album(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AlbumRequest>,
) -> ApiResult<Value> {
    let _member = owner_member(&state, &headers, now()?)?;
    let album = state
        .library
        .make_album(&request.name)
        .map_err(bad_request)?;
    Ok(Json(album))
}

#[derive(Deserialize)]
struct PathRequest {
    path: String,
}

/// `POST /api/v1/library/albums/{id}/add` — gather a picture.
async fn album_add(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<PathRequest>,
) -> ApiResult<Value> {
    let _member = owner_member(&state, &headers, now()?)?;
    let album = state
        .library
        .album_add(&id, &request.path)
        .map_err(bad_request)?;
    Ok(Json(album))
}

/// `POST /api/v1/library/albums/{id}/remove` — let one go.
async fn album_remove(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<PathRequest>,
) -> ApiResult<Value> {
    let _member = owner_member(&state, &headers, now()?)?;
    let album = state
        .library
        .album_remove(&id, &request.path)
        .map_err(bad_request)?;
    Ok(Json(album))
}

/// `POST /api/v1/library/albums/{id}/drop` — end the album.
async fn album_drop(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let _member = owner_member(&state, &headers, now()?)?;
    state.library.album_drop(&id).map_err(bad_request)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct LabelRequest {
    shelf: String,
    path: String,
    #[serde(default)]
    labels: Vec<String>,
}

/// `POST /api/v1/library/label` — set one entry's whole label
/// set, in the member's own words.
async fn label(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<LabelRequest>,
) -> ApiResult<Value> {
    let _member = owner_member(&state, &headers, now()?)?;
    let shelf = Shelf::parse(&request.shelf)
        .ok_or_else(|| bad_request("A shelf is pictures, files or music.".to_string()))?;
    let labels = state
        .library
        .set_labels(shelf, &request.path, request.labels)
        .map_err(bad_request)?;
    Ok(Json(json!({
        "shelf": shelf.as_str(),
        "path": request.path,
        "labels": labels,
    })))
}

// ----- the Workbench versions (§4.4, W3) -----
//
// Versions are a work room: the family gate stands on these
// roads alone in this module (§5 — the Library's shelves are
// the house's shelves, but the Workbench is a business room,
// absent in the family version), answered in the Versions
// room's own plain sentence.

/// The gates for the versions roads, in the Plaza gate's
/// order: a family account keeps no versions (§5), and the
/// versions are taken over the owner's shelves, so the
/// owner gate (F1) stands here too.
fn versions_member(state: &AppState, headers: &HeaderMap) -> Result<(String, u64), ApiError> {
    let now = now()?;
    let member = session_member(state, headers, now)?;
    if state.accounts.is_family(&member) {
        return Err(api_error(StatusCode::FORBIDDEN, VERSIONS_FAMILY_WORDS));
    }
    if !state.library.is_shelf_owner(&member) {
        return Err(api_error(StatusCode::FORBIDDEN, LIBRARY_OWNER_WORDS));
    }
    Ok((member, now))
}

#[derive(Deserialize)]
struct VersionRequest {
    path: String,
    note: String,
    #[serde(default)]
    shelf: Option<String>,
}

/// `POST /api/v1/library/versions` — take a version of one
/// library file: a snapshot of its bytes as they stand now,
/// named in the maker's plain words.
async fn snapshot_version(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<VersionRequest>,
) -> ApiResult<Value> {
    let (member, now) = versions_member(&state, &headers)?;
    let shelf = match &request.shelf {
        Some(raw) => Some(
            Shelf::parse(raw)
                .ok_or_else(|| bad_request("A shelf is pictures, files or music.".to_string()))?,
        ),
        None => None,
    };
    let version = state
        .library
        .snapshot_version(&member, shelf, &request.path, &request.note, now)
        .map_err(bad_request)?;
    Ok(Json(version_json(&version)))
}

/// `GET /api/v1/library/versions?path=<path>` — one file's
/// versions, newest first.
async fn list_versions(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let (_member, _now) = versions_member(&state, &headers)?;
    let Some(path) = query.get("path") else {
        return Err(bad_request(
            "Say which file's versions you want.".to_string(),
        ));
    };
    let versions = state.library.versions_for(path);
    let versions: Vec<Value> = versions.iter().map(version_json).collect();
    Ok(Json(json!({ "path": path, "versions": versions })))
}

/// `POST /api/v1/library/versions/{id}/restore` — write one
/// version's bytes back over its file.
async fn restore_version(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (_member, _now) = versions_member(&state, &headers)?;
    let version = state.library.restore_version(&id).map_err(bad_request)?;
    Ok(Json(version_json(&version)))
}

/// `POST /api/v1/library/versions/{id}/forget` — drop one
/// version: its card and its bytes. The file stands untouched.
async fn forget_version(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (_member, _now) = versions_member(&state, &headers)?;
    let version = state.library.forget_version(&id).map_err(bad_request)?;
    Ok(Json(json!({ "forgotten": version_json(&version) })))
}

// ----- the Plaza wall (space 12, founder order 2026-12-01) -----
//
// Pictures are private by default. The owner picks one, the
// Core strips it at publish and hangs the stripped copy on
// the Plaza wall; unpublishing takes the copy down and the
// picture is private again. The gates stand in this order: a
// member session, not a family account (the versions gate's
// shape), and the node's owner — the pictures on the shelf
// are the owner's, so the picks are the owner's. The wall
// itself — the list and the copies' bytes — is readable by
// every member of the node: that is v1's honest "public",
// everyone in this house's Macksie world.

/// The Plaza publish gate: member, not family, the Plaza
/// publisher. Run #18 split: the publisher is
/// `plaza_member_name` when set, else the shelf owner
/// (`LibraryStore::plaza_publisher`) — NOT necessarily the
/// shelf owner, whose private shelves stay gated separately.
fn plaza_member(state: &AppState, headers: &HeaderMap) -> Result<(String, u64), ApiError> {
    let now = now()?;
    let member = session_member(state, headers, now)?;
    if state.accounts.is_family(&member) {
        return Err(api_error(StatusCode::FORBIDDEN, PLAZA_FAMILY_WORDS));
    }
    if !state.library.is_plaza_publisher(&member) {
        return Err(api_error(StatusCode::FORBIDDEN, PLAZA_OWNER_WORDS));
    }
    Ok((member, now))
}

/// `POST /api/v1/library/publish` — put one picture on the
/// Plaza wall: the store strips it at publish and keeps only
/// the stripped copy; the original is never touched.
async fn publish(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PathRequest>,
) -> ApiResult<Value> {
    let (member, now) = plaza_member(&state, &headers)?;
    let entry = state
        .library
        .publish_picture(&member, &request.path, now)
        .map_err(bad_request)?;
    Ok(Json(entry))
}

/// `POST /api/v1/library/unpublish` — take one picture down:
/// the wall entry goes and the stripped copy is deleted; the
/// picture is private again.
async fn unpublish(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PathRequest>,
) -> ApiResult<Value> {
    let (_member, _now) = plaza_member(&state, &headers)?;
    let entry = state
        .library
        .unpublish_picture(&request.path)
        .map_err(bad_request)?;
    Ok(Json(json!({ "unpublished": entry })))
}

/// `GET /api/v1/library/plaza` — the wall as it stands, newest
/// first, for any member of the node.
async fn plaza_wall(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let _member = session_member(&state, &headers, now()?)?;
    let items = state.library.plaza_wall();
    let total = items.len();
    Ok(Json(json!({ "items": items, "total": total })))
}

/// `GET /api/v1/library/plaza/bytes?id=<id>` — one wall
/// picture's bytes: the stripped copy from the state dir,
/// never the original in the library root.
async fn plaza_bytes(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, ApiError> {
    let member = session_member(&state, &headers, now()?)?;
    let id = query.get("id").map(String::as_str).unwrap_or("");
    let (copy, name) = state
        .library
        .plaza_copy_for(id)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, PLAZA_NOT_PUBLISHED_WORDS))?;
    let mut bytes = tokio::fs::read(&copy).await.map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("That picture would not speak: {error}"),
        )
    })?;
    // The Meet ladder holds on the Plaza too (founder rule,
    // 2026-11-30; see `crate::meet_photo`): a wall picture
    // that is the owner's Meet photo is served to another
    // member only as the mosaicked derivative until the pair
    // has exchanged the threshold of Talk messages — putting
    // a picture on the wall must not become a side door
    // around the ladder. The owner always sees it sharp.
    if let Some(source) = state.library.plaza_source_path(id) {
        let owner = state.library.shelf_owner().unwrap_or("");
        let is_meet_photo = !owner.is_empty()
            && state
                .accounts
                .meet_photo(owner)
                .map(|meet| meet == source)
                .unwrap_or(false);
        if is_meet_photo && !member.eq_ignore_ascii_case(owner) {
            let exchanged = state
                .talk_messages
                .exchanged_between(&member, owner, now()?)
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
            if !crate::meet_photo::may_serve_sharp(&member, owner, exchanged) {
                bytes = crate::meet_photo::mosaic_photo(&bytes)
                    .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
            }
        }
    }
    let mut response = Response::new(Body::from(bytes));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        content_type_for(&name).parse().expect("content type"),
    );
    Ok(response)
}
