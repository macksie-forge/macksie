//! THE ROAD's Core face: the pack shelf — which region packs
//! this node holds, and the packs themselves, served whole or
//! by range so a phone can resume a long download (see
//! `crate::nav`).
//!
//! Member-session-bound like Talk and the Bank — these paths
//! are exempt from the node bearer (see `is_auth_exempt`) and
//! carry the member's access token instead. Deliberately **no
//! LAN router**: packs ride home through the door like
//! everything else in the house. Routing and searching are the
//! phone's own offline work once a pack lands; this face only
//! shelves and hands over.

use crate::server::AppState;
use crate::server::util::{ApiResult, api_error};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::Response,
    routing::get,
};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/nav/packs", get(nav_packs))
        .route("/api/v1/nav/packs/{id}", get(nav_pack_download))
        .route("/api/v1/nav/traffic", get(nav_traffic))
        .route("/api/v1/nav/probes", axum::routing::post(nav_probes))
        .route(
            "/api/v1/nav/requests",
            get(nav_requests).post(nav_request_create),
        )
        .with_state(state)
}

type ApiError = (StatusCode, Json<serde_json::Value>);

/// The member behind the presented access token — the same
/// resolution Talk and the Bank perform. One vague 401 for
/// every failure, matching the accounts door.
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

/// The shelf: every pack this node holds, each with its true
/// size measured from the pack itself.
async fn nav_packs(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<serde_json::Value> {
    let now = crate::server::util::now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let _member = session_member(&state, &headers, now)?;
    Ok(Json(serde_json::json!({ "packs": state.nav.list() })))
}

/// One range of a file, parsed from a `Range` header: the byte
/// to start at and how many bytes to send. Handles the three
/// honest shapes (`start-end`, `start-`, `-suffix`); anything
/// else — multi-ranges, other units, inverted or out-of-file
/// spans — is refused, and the caller answers 416.
fn parse_range(header_value: &str, size: u64) -> Option<(u64, u64)> {
    let spec = header_value.trim().strip_prefix("bytes=")?;
    if spec.contains(',') {
        return None;
    }
    let (start_raw, end_raw) = spec.split_once('-')?;
    if start_raw.is_empty() {
        // A suffix range: the last N bytes.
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

/// Hand over a pack. Without a `Range` header the whole pack
/// streams; with one, exactly that span streams with a 206 —
/// the phone's download manager resumes where a dropped road
/// left it, never from the beginning.
async fn nav_pack_download(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let now = crate::server::util::now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let _member = session_member(&state, &headers, now)?;
    let Some((path, size)) = state.nav.pack_file(&id) else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "No such pack stands on this node's shelf.",
        ));
    };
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
            format!("The pack would not open: {error}"),
        )
    })?;
    if start > 0 {
        file.seek(std::io::SeekFrom::Start(start))
            .await
            .map_err(|error| {
                api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("The pack would not seek: {error}"),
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
    let headers_out = response.headers_mut();
    headers_out.insert(
        header::CONTENT_TYPE,
        "application/zip".parse().expect("content type"),
    );
    headers_out.insert(
        header::CONTENT_LENGTH,
        len.to_string().parse().expect("content length"),
    );
    headers_out.insert(
        header::ACCEPT_RANGES,
        "bytes".parse().expect("accept ranges"),
    );
    headers_out.insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"{id}.zip\"")
            .parse()
            .expect("content disposition"),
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

/// The pack's live traffic — member-read, like the shelf.
/// Segments appear only when at least three distinct trips
/// spoke inside the window; an honest empty list otherwise.
async fn nav_traffic(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> ApiResult<serde_json::Value> {
    let now = crate::server::util::now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let _member = session_member(&state, &headers, now)?;
    let pack = params.get("pack").map(|p| p.trim()).unwrap_or("");
    if pack.is_empty() || state.nav.pack_file(pack).is_none() {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "No such pack stands on this node's shelf.",
        ));
    }
    let now_bucket = now / crate::nav::TRAFFIC_BUCKET_SECONDS;
    Ok(Json(serde_json::json!({
        "pack": pack,
        "window_seconds": crate::nav::TRAFFIC_BUCKET_SECONDS * crate::nav::TRAFFIC_WINDOW_BUCKETS,
        "segments": state.nav.traffic(pack, now_bucket),
    })))
}

/// A member's own region asks, oldest first — the bench as
/// the asker sees it: what they asked for, and whether the
/// shelf has answered yet.
async fn nav_requests(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<serde_json::Value> {
    let now = crate::server::util::now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    Ok(Json(serde_json::json!({
        "requests": state.nav.requests_for(&member),
    })))
}

/// Leave an ask at the bench: a region's name, and a note if
/// the road needs one. The store speaks the refusals (already
/// standing, already asked, a full bench) in its own words.
async fn nav_request_create(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> ApiResult<serde_json::Value> {
    let now = crate::server::util::now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let region = body.get("region").and_then(|r| r.as_str()).unwrap_or("");
    let note = body.get("note").and_then(|n| n.as_str()).unwrap_or("");
    let placed = state
        .nav
        .add_request(&member, region, note, now)
        .map_err(|words| api_error(StatusCode::BAD_REQUEST, words))?;
    Ok(Json(serde_json::json!({
        "id": placed.id,
        "region": placed.region,
        "note": placed.note,
        "created_at": placed.created_at,
        "status": "waiting",
    })))
}

/// Take a batch of anonymous movement probes.
///
/// **This handler takes no credential, on purpose** — it is
/// the one door in the house with no lock, because a lock's
/// key would name the driver. The app sends probes without its
/// session; the payload holds a segment, a speed, a time
/// bucket, and a per-trip salt hash — nothing that can name a
/// member, and the handler neither asks nor logs who knocked.
/// What bounds the openness: the pack must stand on the shelf,
/// the batch is size-capped, every probe is validated, intake
/// is globally rate-limited, raw probes live only in memory
/// for a fifteen-minute window, and a segment publishes only
/// at three distinct trips (see `crate::nav`).
async fn nav_probes(
    State(state): State<Arc<AppState>>,
    Json(body): Json<serde_json::Value>,
) -> ApiResult<serde_json::Value> {
    let now = crate::server::util::now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let now_bucket = now / crate::nav::TRAFFIC_BUCKET_SECONDS;
    let pack = body.get("pack").and_then(|p| p.as_str()).unwrap_or("");
    let raw = body
        .get("probes")
        .and_then(|p| p.as_array())
        .cloned()
        .unwrap_or_default();
    if raw.len() > crate::nav::TRAFFIC_MAX_PROBES_PER_BATCH {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "That batch carries more probes than a minute of road.",
        ));
    }
    if pack.is_empty() || state.nav.pack_file(pack).is_none() {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "No such pack stands on this node's shelf.",
        ));
    }
    let probes: Vec<crate::nav::ProbeIn> = raw
        .iter()
        .filter_map(|entry| {
            Some(crate::nav::ProbeIn {
                edge: entry.get("edge")?.as_i64()?,
                speed_kmh: u32::try_from(entry.get("speed_kmh")?.as_u64()?).ok()?,
                bucket: entry.get("bucket")?.as_u64()?,
                salt: entry.get("salt")?.as_str()?.to_string(),
            })
        })
        .collect();
    match state.nav.take_probes(pack, &probes, now_bucket) {
        Ok(taken) => Ok(Json(serde_json::json!({ "taken": taken }))),
        Err(words) => Err(api_error(StatusCode::TOO_MANY_REQUESTS, words)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_parse_and_refuse() {
        assert_eq!(parse_range("bytes=0-99", 1000), Some((0, 100)));
        assert_eq!(parse_range("bytes=100-", 1000), Some((100, 900)));
        assert_eq!(parse_range("bytes=-50", 1000), Some((950, 50)));
        assert_eq!(parse_range("bytes=-5000", 1000), Some((0, 1000)));
        assert_eq!(parse_range("bytes=999-999", 1000), Some((999, 1)));
        assert_eq!(parse_range("bytes=1000-", 1000), None);
        assert_eq!(parse_range("bytes=200-100", 1000), None);
        assert_eq!(parse_range("bytes=0-1000", 1000), None);
        assert_eq!(parse_range("bytes=0-1,5-6", 1000), None);
        assert_eq!(parse_range("items=0-1", 1000), None);
        assert_eq!(parse_range("bytes=-0", 1000), None);
    }
}
