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
    server::util::{ApiResult, api_error, now_unix},
};
use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/harp/tracks", get(list_tracks).post(create_track))
        .route("/api/v1/harp/queue", get(get_queue).post(append_to_queue))
        .with_state(state)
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
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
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
