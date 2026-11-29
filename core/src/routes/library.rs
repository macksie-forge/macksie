//! The Library roads (PHOTOS-AND-FILES.md §2): the house's
//! pictures and files shelves, served to members only.
//!
//! Every handler resolves the member from the accounts access
//! token (the `session_member` pattern of the shops roads) and
//! the paths are registered auth-exempt beside them — the
//! member token is the credential, checked in every handler.
//! Local listener only, like the shops: the library rides home
//! through the door.
//!
//! Refusals are plain words in the house `{error}` shape: an
//! unlit shelf, a path outside the root, an upload over the
//! cap, a malformed strippable image, an unknown album.

use crate::library::{Shelf, UNLIT_WORDS, content_type_for};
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
        .route("/api/v1/library/photos", get(photos))
        .route("/api/v1/library/files", get(files))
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

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn bad_request(error: String) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, error)
}

/// `GET /api/v1/library` — the two shelves' standing.
async fn summary(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let _member = session_member(&state, &headers, now()?)?;
    Ok(Json(state.library.summary_json()))
}

/// `POST /api/v1/library/rescan` — the index is rebuilt from
/// the roots, and the answer is the summary it now reads.
async fn rescan(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let _member = session_member(&state, &headers, now()?)?;
    state.library.rescan();
    Ok(Json(state.library.summary_json()))
}

/// `GET /api/v1/library/photos` — the pictures shelf as a
/// timeline, paged, searched, and gathered by album.
async fn photos(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let _member = session_member(&state, &headers, now()?)?;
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
        Some(album_id) if !album_id.is_empty() => Some(
            state
                .library
                .album_paths(album_id)
                .map_err(bad_request)?,
        ),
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
    let _member = session_member(&state, &headers, now()?)?;
    let folder = query.get("folder").map(String::as_str).unwrap_or("");
    let (items, total) = state.library.files_listing(folder).map_err(bad_request)?;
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
    let _member = session_member(&state, &headers, now()?)?;
    let shelf = query
        .get("shelf")
        .and_then(|raw| Shelf::parse(raw))
        .ok_or_else(|| bad_request("A shelf is pictures or files.".to_string()))?;
    let rel = query.get("path").map(String::as_str).unwrap_or("");
    let path = state.library.resolve_bytes(shelf, rel).map_err(bad_request)?;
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
    let _member = session_member(&state, &headers, now)?;
    let shelf = query
        .get("shelf")
        .and_then(|raw| Shelf::parse(raw))
        .ok_or_else(|| bad_request("A shelf is pictures or files.".to_string()))?;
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
    match state
        .library
        .finish_upload(shelf, name, folder, &temp, now)
    {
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
    let stream = body
        .into_data_stream()
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::Other, error));
    let reader = tokio_util::io::StreamReader::new(stream);
    tokio::pin!(reader);
    let mut limited = reader.as_mut().take(cap + 1);
    let mut file = tokio::fs::File::create(temp).await.map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The upload's resting place would not open: {error}"),
        )
    })?;
    let written = tokio::io::copy(&mut limited, &mut file).await.map_err(|error| {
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
    let _member = session_member(&state, &headers, now()?)?;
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
    let _member = session_member(&state, &headers, now()?)?;
    let album = state.library.make_album(&request.name).map_err(bad_request)?;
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
    let _member = session_member(&state, &headers, now()?)?;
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
    let _member = session_member(&state, &headers, now()?)?;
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
    let _member = session_member(&state, &headers, now()?)?;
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
    let _member = session_member(&state, &headers, now()?)?;
    let shelf = Shelf::parse(&request.shelf)
        .ok_or_else(|| bad_request("A shelf is pictures or files.".to_string()))?;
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
