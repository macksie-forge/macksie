//! Harp — the audio Ward's HTTP surface.
//!
//! `harp.rs` has been a complete, tested backend for some time (signed
//! tracks, a per-owner queue, its own persistence) with no way for any
//! application to reach it. These routes are that missing door; the logic
//! below is deliberately thin, because all of it already lives in
//! `HarpStore`.
//!
//! Scope discipline matches the module it exposes: this is signed audio
//! *metadata* and queue ordering only. No audio bytes move through here —
//! `audio_ref` points at content stored elsewhere (Vault today). Nothing
//! here streams, transcodes, or plays.
//!
//! Local-only, deliberately. A track is signed with this Core's own device
//! key, so creating one is an owner action and belongs on the loopback
//! listener behind the bearer token. There is no `lan_router`: publishing
//! tracks to other identities is federation work, and federation has its own
//! signed, reviewed path. A LAN route here would be an unreviewed second one.

use crate::{
    harp::{SignedTrack, TrackKind},
    server::AppState,
    server::util::{ApiError, ApiResult, api_error, now_unix},
};
use axum::{Json, Router, extract::{Query, State}, http::StatusCode, routing::get};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/harp/tracks", get(list_tracks).post(create_track))
        .route("/api/v1/harp/queue", get(get_queue).post(append_to_queue))
        .route("/api/v1/harp/discover", get(search_podcasts))
        .route("/api/v1/harp/episodes", get(list_episodes))
        .with_state(state)
}

const PODCAST_INDEX_API: &str = "https://api.podcastindex.org/api/1.0";
const MAX_INDEX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

#[derive(Deserialize)]
struct SearchQuery { q: String }

#[derive(Deserialize)]
struct PodcastIndexSearchResponse {
    #[serde(default)] feeds: Vec<PodcastIndexFeed>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct PodcastIndexFeed {
    id: u64,
    title: String,
    #[serde(default)] author: String,
    #[serde(default)] description: String,
    #[serde(default)] image: Option<String>,
    #[serde(default)] artwork: Option<String>,
    #[serde(default)] url: String,
    #[serde(default)] link: Option<String>,
    #[serde(default)] episode_count: u64,
}

#[derive(Deserialize)]
struct EpisodeQuery { feed_id: u64 }

#[derive(Deserialize)]
struct PodcastIndexEpisodeResponse {
    #[serde(default)] items: Vec<PodcastIndexEpisode>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct PodcastIndexEpisode {
    id: u64,
    title: String,
    #[serde(default)] description: String,
    #[serde(default)] enclosure_url: String,
    #[serde(default)] date_published: u64,
    #[serde(default)] duration: u64,
    #[serde(default)] image: Option<String>,
    #[serde(default)] value: Option<serde_json::Value>,
}

async fn search_podcasts(
    Query(query): Query<SearchQuery>,
) -> ApiResult<Vec<PodcastIndexFeed>> {
    let term = query.q.trim();
    if term.is_empty() || term.len() > 160 {
        return Err(api_error(StatusCode::BAD_REQUEST, "Search must be between 1 and 160 characters"));
    }
    let response: PodcastIndexSearchResponse = podcast_index_get("search/byterm", &[ ("q", term.to_string()) ]).await?;
    Ok(Json(response.feeds.into_iter().take(30).collect()))
}

async fn list_episodes(
    Query(query): Query<EpisodeQuery>,
) -> ApiResult<Vec<PodcastIndexEpisode>> {
    if query.feed_id == 0 {
        return Err(api_error(StatusCode::BAD_REQUEST, "Feed ID must be greater than zero"));
    }
    let response: PodcastIndexEpisodeResponse = podcast_index_get("episodes/byfeedid", &[ ("id", query.feed_id.to_string()), ("max", "30".to_string()) ]).await?;
    Ok(Json(response.items.into_iter().take(30).collect()))
}

async fn podcast_index_get<T: for<'de> Deserialize<'de>>(
    path: &str,
    query: &[(&str, String)],
) -> Result<T, ApiError> {
    let key = std::env::var("PODCAST_INDEX_API_KEY").ok().filter(|value| !value.trim().is_empty());
    let secret = std::env::var("PODCAST_INDEX_API_SECRET").ok().filter(|value| !value.trim().is_empty());
    let (Some(key), Some(secret)) = (key, secret) else {
        return Err(api_error(StatusCode::SERVICE_UNAVAILABLE, "Podcast Index is not configured on this Core. Set PODCAST_INDEX_API_KEY and PODCAST_INDEX_API_SECRET in the Core service environment."));
    };
    let timestamp = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let auth_input = format!("{key}{secret}{timestamp}");
    let auth_hash = ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, auth_input.as_bytes());
    let authorization = auth_hash.as_ref().iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    let query_string = query.iter().map(|(name, value)| format!("{}={}", encode_query(name), encode_query(value))).collect::<Vec<_>>().join("&");
    let url = format!("{PODCAST_INDEX_API}/{path}?{query_string}");
    let mut response = reqwest::Client::new()
        .get(url)
        .header("User-Agent", "Macksie-Harp/0.1 (podcast discovery)")
        .header("X-Auth-Date", timestamp.to_string())
        .header("X-Auth-Key", key)
        .header("Authorization", authorization)
        .send().await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, format!("Podcast Index request failed: {error}")))?;
    if !response.status().is_success() {
        return Err(api_error(StatusCode::BAD_GATEWAY, format!("Podcast Index returned {}", response.status())));
    }
    if response.content_length().is_some_and(|length| length > MAX_INDEX_RESPONSE_BYTES as u64) {
        return Err(api_error(StatusCode::BAD_GATEWAY, "Podcast Index response exceeded the size limit"));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| api_error(StatusCode::BAD_GATEWAY, format!("Could not read Podcast Index response: {error}")))? {
        if bytes.len().saturating_add(chunk.len()) > MAX_INDEX_RESPONSE_BYTES {
            return Err(api_error(StatusCode::BAD_GATEWAY, "Podcast Index response exceeded the size limit"));
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|error| api_error(StatusCode::BAD_GATEWAY, format!("Podcast Index response was not valid JSON: {error}")))
}

fn encode_query(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push('%');
            encoded.push_str(&format!("{byte:02X}"));
        }
    }
    encoded
}

#[derive(Deserialize)]
struct NewTrack {
    title: String,
    /// Where the audio actually lives — a Vault file id today. Core stores
    /// the reference and never the bytes.
    audio_ref: String,
    kind: TrackKind,
    duration_seconds: u32,
    /// Optional `value::ValueBlock` id carrying the payment split for this
    /// track. Harp references attribution rather than duplicating it.
    #[serde(default)]
    value_block_id: Option<String>,
}

#[derive(Deserialize)]
struct QueueAppend {
    track_id: String,
}

/// The queue, plus the tracks it names resolved in order. The client should
/// not have to fetch the whole catalog and join it by hand, and an entry
/// whose track has since disappeared is reported honestly as unresolved
/// rather than silently dropped.
#[derive(Serialize)]
struct QueueView {
    owner_identity: String,
    track_ids: Vec<String>,
    tracks: Vec<SignedTrack>,
    unresolved_track_ids: Vec<String>,
}

/// Every signed track this Core holds. Read-only and unsigned: reaching the
/// loopback listener at all already proves the caller is on this machine,
/// the same trust basis as `GET /api/v1/messages`.
async fn list_tracks(State(state): State<Arc<AppState>>) -> ApiResult<Vec<SignedTrack>> {
    state
        .harp
        .list_tracks()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// Signs a new track with this Core's device key, under this Core's own
/// identity. The owner is always the creator here — there is no path to
/// sign a track on someone else's behalf, and there should not be one.
async fn create_track(
    State(state): State<Arc<AppState>>,
    Json(request): Json<NewTrack>,
) -> ApiResult<SignedTrack> {
    let created_at_unix = now_unix().map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not read the clock: {error}"),
        )
    })?;

    state
        .harp
        .create_track(
            request.title,
            request.audio_ref,
            request.kind,
            request.duration_seconds,
            &state.identity.identity,
            request.value_block_id,
            created_at_unix,
            &state.device_keys,
        )
        .map(Json)
        // Validation failures here are the caller's (empty title, zero
        // duration, oversized reference), so they are a 400, not a 500.
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

/// This identity's queue, with its tracks resolved.
async fn get_queue(State(state): State<Arc<AppState>>) -> ApiResult<QueueView> {
    let queue = state
        .harp
        .queue_for(&state.identity.identity)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let catalog = state
        .harp
        .list_tracks()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    Ok(Json(resolve_queue(
        queue.owner_identity,
        queue.track_ids,
        catalog,
    )))
}

/// Appends a track to this identity's queue. A track id that does not exist
/// is rejected rather than stored, so a queue never accumulates entries that
/// can never play.
async fn append_to_queue(
    State(state): State<Arc<AppState>>,
    Json(request): Json<QueueAppend>,
) -> ApiResult<QueueView> {
    let queue = state
        .harp
        .append_to_queue(&state.identity.identity, &request.track_id)
        .map_err(|error| {
            // A track that was never signed is a 404 — the
            // same answer the track read gives for it; every
            // other plain refusal is a 400 (Lane A 500-sweep, 2026-12-03).
            if error == "Track not found" {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })?;
    let catalog = state
        .harp
        .list_tracks()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    Ok(Json(resolve_queue(
        queue.owner_identity,
        queue.track_ids,
        catalog,
    )))
}

/// Joins queue ids against the catalog, preserving queue order and naming
/// anything that could not be resolved instead of quietly shortening the
/// list — the caller should be able to see that a queued track is missing.
fn resolve_queue(
    owner_identity: String,
    track_ids: Vec<String>,
    catalog: Vec<SignedTrack>,
) -> QueueView {
    let mut tracks = Vec::new();
    let mut unresolved_track_ids = Vec::new();

    for track_id in &track_ids {
        match catalog.iter().find(|track| &track.track_id == track_id) {
            Some(track) => tracks.push(track.clone()),
            None => unresolved_track_ids.push(track_id.clone()),
        }
    }

    QueueView {
        owner_identity,
        track_ids,
        tracks,
        unresolved_track_ids,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harp::HarpStore;

    fn track(track_id: &str) -> SignedTrack {
        SignedTrack {
            protocol_version: 1,
            track_id: track_id.to_string(),
            title: format!("track {track_id}"),
            audio_ref: "vault/file".to_string(),
            kind: TrackKind::Music,
            duration_seconds: 30,
            creator_identity: "maxwell.macksie.com".to_string(),
            value_block_id: None,
            created_at_unix: 0,
            signature: String::new(),
        }
    }

    #[test]
    fn resolve_queue_keeps_queue_order_not_catalog_order() {
        let view = resolve_queue(
            "maxwell.macksie.com".to_string(),
            vec!["b".to_string(), "a".to_string()],
            vec![track("a"), track("b")],
        );

        let order: Vec<&str> = view.tracks.iter().map(|t| t.track_id.as_str()).collect();
        assert_eq!(order, vec!["b", "a"]);
        assert!(view.unresolved_track_ids.is_empty());
    }

    #[test]
    fn resolve_queue_reports_missing_tracks_instead_of_dropping_them() {
        let view = resolve_queue(
            "maxwell.macksie.com".to_string(),
            vec!["a".to_string(), "ghost".to_string()],
            vec![track("a")],
        );

        assert_eq!(view.track_ids.len(), 2, "the queue itself is not rewritten");
        assert_eq!(view.tracks.len(), 1);
        assert_eq!(view.unresolved_track_ids, vec!["ghost".to_string()]);
    }

    #[test]
    fn a_track_can_be_created_then_listed_and_queued() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let store = HarpStore::load_from_paths(
            directory.path().join("tracks.json"),
            directory.path().join("queues.json"),
        )
        .expect("harp store");
        let keys = crate::crypto::load_or_create_device_keys(&directory.path().join("keys.json"))
            .expect("device keys");

        let created = store
            .create_track(
                "Golden Hour".to_string(),
                "vault/abc".to_string(),
                TrackKind::Music,
                214,
                "maxwell.macksie.com",
                None,
                1_754_000_000,
                &keys,
            )
            .expect("create track");

        assert_eq!(store.list_tracks().expect("list").len(), 1);

        let queue = store
            .append_to_queue("maxwell.macksie.com", &created.track_id)
            .expect("append");
        assert_eq!(queue.track_ids, vec![created.track_id.clone()]);

        let view = resolve_queue(
            queue.owner_identity,
            queue.track_ids,
            store.list_tracks().expect("list"),
        );
        assert_eq!(view.tracks.len(), 1);
        assert_eq!(view.tracks[0].title, "Golden Hour");
    }

    #[test]
    fn queueing_an_unknown_track_is_rejected() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let store = HarpStore::load_from_paths(
            directory.path().join("tracks.json"),
            directory.path().join("queues.json"),
        )
        .expect("harp store");

        let result = store.append_to_queue("maxwell.macksie.com", "does-not-exist");

        assert!(
            result.is_err(),
            "a queue must never hold a track that cannot play"
        );
    }
}
