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
//!
//! Run #3 (2026-12-03) completes the podcast side on the same local door:
//! Podcast Index search/episodes through `crate::podcast_index` (runtime
//! credentials file, parsed blind — never env-only, never logged), saved
//! shows, server-side playback state + episode queue, episode downloads
//! into Harp's own storage under the daily trickle cap, and member-created
//! shows with a generated RSS feed served from this Core. The Podcast
//! Index feed-submission road exists and is owner-triggered per show; it
//! is never called by tests or by any automatic path.

use crate::{
    harp::{
        CreatedEpisode, CreatedShow, DownloadRecord, DownloadState, EpisodeQueue, PlaybackState,
        Playlist, SavedShow, SignedTrack, TrackKind, TrackUpdate, render_podcast_feed,
    },
    podcast_index::{self, PodcastIndexCredentials},
    server::AppState,
    server::util::{ApiError, ApiResult, api_error, now_unix},
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/harp/tracks", get(list_tracks).post(create_track))
        .route(
            "/api/v1/harp/tracks/{track_id}",
            patch(update_track).delete(delete_track),
        )
        .route("/api/v1/harp/queue", get(get_queue).post(append_to_queue))
        .route(
            "/api/v1/harp/playlists",
            get(list_playlists).post(create_playlist),
        )
        .route(
            "/api/v1/harp/playlists/{playlist_id}",
            get(get_playlist)
                .patch(rename_playlist)
                .delete(delete_playlist),
        )
        .route(
            "/api/v1/harp/playlists/{playlist_id}/tracks",
            post(add_playlist_track),
        )
        .route(
            "/api/v1/harp/playlists/{playlist_id}/tracks/{track_id}",
            delete(remove_playlist_track),
        )
        .route(
            "/api/v1/harp/playlists/{playlist_id}/order",
            post(reorder_playlist),
        )
        .route("/api/v1/harp/discover", get(search_podcasts))
        .route("/api/v1/harp/episodes", get(list_episodes))
        .route(
            "/api/v1/harp/saved-shows",
            get(list_saved_shows).post(save_show).delete(unsave_show),
        )
        .route(
            "/api/v1/harp/playback",
            get(get_playback).post(set_playback),
        )
        .route(
            "/api/v1/harp/episode-queue",
            get(get_episode_queue).post(set_episode_queue),
        )
        .route(
            "/api/v1/harp/downloads",
            get(list_downloads).post(start_download),
        )
        .route("/api/v1/harp/downloads/{download_id}", get(get_download))
        .route(
            "/api/v1/harp/downloads/{download_id}/content",
            get(download_content),
        )
        .route(
            "/api/v1/harp/my-shows",
            get(list_my_shows).post(create_my_show),
        )
        .route(
            "/api/v1/harp/my-shows/{show_id}/episodes",
            get(list_my_episodes).post(add_my_episode),
        )
        .route(
            "/api/v1/harp/my-shows/{show_id}/submit",
            post(submit_my_show),
        )
        .route("/api/v1/harp/shows/{show_id}/feed.xml", get(show_feed))
        .route(
            "/api/v1/harp/shows/{show_id}/episodes/{episode_id}/audio",
            get(show_episode_audio),
        )
        .with_state(state)
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
}

#[derive(Deserialize)]
struct PodcastIndexSearchResponse {
    #[serde(default)]
    feeds: Vec<PodcastIndexFeed>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct PodcastIndexFeed {
    id: u64,
    title: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    image: Option<String>,
    #[serde(default)]
    artwork: Option<String>,
    #[serde(default)]
    url: String,
    #[serde(default)]
    link: Option<String>,
    #[serde(default)]
    episode_count: u64,
}

#[derive(Deserialize)]
struct EpisodeQuery {
    feed_id: u64,
}

#[derive(Deserialize)]
struct PodcastIndexEpisodeResponse {
    #[serde(default)]
    items: Vec<PodcastIndexEpisode>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct PodcastIndexEpisode {
    id: u64,
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    enclosure_url: String,
    #[serde(default)]
    date_published: u64,
    #[serde(default)]
    duration: u64,
    #[serde(default)]
    image: Option<String>,
    #[serde(default)]
    value: Option<serde_json::Value>,
}

/// Resolve this Core's Podcast Index credentials (config-named file,
/// then environment) or answer one plain 503. Credential contents never
/// pass through here in any form a log could keep.
fn podcast_credentials(state: &AppState) -> Result<PodcastIndexCredentials, ApiError> {
    podcast_index::resolve_credentials(state.podcast_index_credentials_path())
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(|| {
            api_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Podcast Index is not configured on this Core. Name the credentials file in the Core config (podcast_index_credentials_path) or set PODCAST_INDEX_API_KEY and PODCAST_INDEX_API_SECRET in the Core service environment.",
            )
        })
}

async fn search_podcasts(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Vec<PodcastIndexFeed>> {
    let term = query.q.trim();
    if term.is_empty() || term.len() > 160 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Search must be between 1 and 160 characters",
        ));
    }
    let credentials = podcast_credentials(&state)?;
    let timestamp = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let request = podcast_index::search_request(&credentials, term, timestamp);
    let response: PodcastIndexSearchResponse = podcast_index::get_json(&request)
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?;
    Ok(Json(response.feeds.into_iter().take(30).collect()))
}

async fn list_episodes(
    State(state): State<Arc<AppState>>,
    Query(query): Query<EpisodeQuery>,
) -> ApiResult<Vec<PodcastIndexEpisode>> {
    if query.feed_id == 0 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Feed ID must be greater than zero",
        ));
    }
    let credentials = podcast_credentials(&state)?;
    let timestamp = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let request = podcast_index::episodes_request(&credentials, query.feed_id, timestamp);
    let response: PodcastIndexEpisodeResponse = podcast_index::get_json(&request)
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?;
    Ok(Json(response.items.into_iter().take(30).collect()))
}

// -- Saved shows --------------------------------------------------------------

async fn list_saved_shows(State(state): State<Arc<AppState>>) -> ApiResult<Vec<SavedShow>> {
    state
        .harp
        .saved_shows_for(&state.identity.identity)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

#[derive(Deserialize)]
struct SaveShowRequest {
    feed_id: u64,
    title: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    image: Option<String>,
    #[serde(default)]
    feed_url: String,
}

async fn save_show(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SaveShowRequest>,
) -> ApiResult<SavedShow> {
    if request.feed_id == 0 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Feed ID must be greater than zero",
        ));
    }
    let saved_at_unix = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .harp
        .save_show(SavedShow {
            owner_identity: state.identity.identity.clone(),
            feed_id: request.feed_id,
            title: request.title,
            author: request.author,
            description: request.description,
            image: request.image,
            feed_url: request.feed_url,
            saved_at_unix,
        })
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

#[derive(Deserialize)]
struct UnsaveShowQuery {
    feed_id: u64,
}

async fn unsave_show(
    State(state): State<Arc<AppState>>,
    Query(query): Query<UnsaveShowQuery>,
) -> ApiResult<serde_json::Value> {
    let removed = state
        .harp
        .unsave_show(&state.identity.identity, query.feed_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if removed {
        Ok(Json(serde_json::json!({ "removed": true })))
    } else {
        Err(api_error(
            StatusCode::NOT_FOUND,
            "That show is not in your library",
        ))
    }
}

// -- Playback state -------------------------------------------------------------

#[derive(Deserialize)]
struct PlaybackQuery {
    #[serde(default)]
    key: Option<String>,
}

async fn get_playback(
    State(state): State<Arc<AppState>>,
    Query(query): Query<PlaybackQuery>,
) -> ApiResult<serde_json::Value> {
    match query.key {
        Some(key) => {
            let found = state
                .harp
                .playback_for(&state.identity.identity, &key)
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
            Ok(Json(serde_json::to_value(found).unwrap_or(serde_json::Value::Null)))
        }
        None => state
            .harp
            .list_playback(&state.identity.identity)
            .map(|all| Json(serde_json::to_value(all).unwrap_or(serde_json::Value::Null)))
            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error)),
    }
}

#[derive(Deserialize)]
struct SetPlaybackRequest {
    episode_key: String,
    position_seconds: u64,
    #[serde(default)]
    duration_seconds: u64,
    #[serde(default)]
    finished: bool,
    #[serde(default = "default_speed")]
    speed_milli: u32,
}

fn default_speed() -> u32 {
    1000
}

async fn set_playback(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SetPlaybackRequest>,
) -> ApiResult<PlaybackState> {
    let updated_at_unix = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .harp
        .set_playback(PlaybackState {
            owner_identity: state.identity.identity.clone(),
            episode_key: request.episode_key,
            position_seconds: request.position_seconds,
            duration_seconds: request.duration_seconds,
            finished: request.finished,
            speed_milli: request.speed_milli,
            updated_at_unix,
        })
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

// -- Episode queue ----------------------------------------------------------------

async fn get_episode_queue(State(state): State<Arc<AppState>>) -> ApiResult<EpisodeQueue> {
    state
        .harp
        .episode_queue_for(&state.identity.identity)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

#[derive(Deserialize)]
struct SetEpisodeQueueRequest {
    episode_keys: Vec<String>,
}

async fn set_episode_queue(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SetEpisodeQueueRequest>,
) -> ApiResult<EpisodeQueue> {
    state
        .harp
        .set_episode_queue(&state.identity.identity, request.episode_keys)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

// -- Downloads ----------------------------------------------------------------------

#[derive(Deserialize)]
struct StartDownloadRequest {
    episode_key: String,
    title: String,
    enclosure_url: String,
}

async fn list_downloads(State(state): State<Arc<AppState>>) -> ApiResult<Vec<DownloadRecord>> {
    state
        .harp
        .downloads_for(&state.identity.identity)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn get_download(
    State(state): State<Arc<AppState>>,
    Path(download_id): Path<String>,
) -> ApiResult<DownloadRecord> {
    state
        .harp
        .download_by_id(&download_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .filter(|record| record.owner_identity == state.identity.identity)
        .map(Json)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "Download not found"))
}

/// Queue an episode download into this member's own Harp storage. The
/// daily trickle cap is checked before anything moves; the transfer runs
/// in the background and the record is the progress a client shows.
async fn start_download(
    State(state): State<Arc<AppState>>,
    Json(request): Json<StartDownloadRequest>,
) -> ApiResult<DownloadRecord> {
    let now = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let day_start = now - (now % 86_400);
    let already = state
        .harp
        .downloaded_bytes_since(&state.identity.identity, day_start)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if already >= crate::harp::MAX_DAILY_DOWNLOAD_BYTES {
        return Err(api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "Today's download pacing limit is reached. Downloads resume tomorrow — the trickle is the kingdom's pacing law, not a tier.",
        ));
    }
    let record = state
        .harp
        .create_download(
            &state.identity.identity,
            &request.episode_key,
            &request.title,
            &request.enclosure_url,
            now,
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    if record.state == DownloadState::Queued {
        let task_state = state.clone();
        let download_id = record.download_id.clone();
        let url = record.enclosure_url.clone();
        tokio::spawn(async move {
            run_download(task_state, download_id, url).await;
        });
    }
    Ok(Json(record))
}

async fn run_download(state: Arc<AppState>, download_id: String, url: String) {
    let mark = |state: &AppState,
                download_state: DownloadState,
                downloaded: u64,
                total: Option<u64>,
                local_file: Option<String>,
                error: Option<String>| {
        let now = now_unix().unwrap_or(0);
        let _ = state.harp.update_download(
            &download_id,
            download_state,
            downloaded,
            total,
            local_file,
            error,
            now,
        );
    };
    mark(&state, DownloadState::Downloading, 0, None, None, None);
    let result: Result<(u64, Option<u64>, String), String> = async {
        let mut response = reqwest::Client::new()
            .get(&url)
            .header("User-Agent", "Macksie-Harp/0.1 (episode download)")
            .send()
            .await
            .map_err(|error| format!("Download failed: {error}"))?;
        if !response.status().is_success() {
            return Err(format!(
                "The publisher's server answered {}",
                response.status()
            ));
        }
        let total = response.content_length();
        if let Some(total) = total
            && total > crate::harp::MAX_EPISODE_DOWNLOAD_BYTES
        {
            return Err("That episode is larger than Harp downloads".to_string());
        }
        let dir = state.harp.downloads_dir();
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|error| format!("Could not create the download folder: {error}"))?;
        let file_name = format!("{download_id}.audio");
        let path = dir.join(&file_name);
        let mut file = tokio::fs::File::create(&path)
            .await
            .map_err(|error| format!("Could not create the download file: {error}"))?;
        use tokio::io::AsyncWriteExt;
        let mut downloaded: u64 = 0;
        let mut last_marked: u64 = 0;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| format!("Download interrupted: {error}"))?
        {
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded > crate::harp::MAX_EPISODE_DOWNLOAD_BYTES {
                let _ = tokio::fs::remove_file(&path).await;
                return Err("That episode is larger than Harp downloads".to_string());
            }
            file.write_all(&chunk)
                .await
                .map_err(|error| format!("Could not save the download: {error}"))?;
            if downloaded - last_marked >= 256 * 1024 {
                last_marked = downloaded;
                mark(
                    &state,
                    DownloadState::Downloading,
                    downloaded,
                    total,
                    None,
                    None,
                );
            }
        }
        file.flush()
            .await
            .map_err(|error| format!("Could not finish the download: {error}"))?;
        Ok((downloaded, total, file_name))
    }
    .await;
    match result {
        Ok((downloaded, total, file_name)) => {
            mark(
                &state,
                DownloadState::Done,
                downloaded,
                total,
                Some(file_name),
                None,
            );
        }
        Err(error) => {
            mark(&state, DownloadState::Failed, 0, None, None, Some(error));
        }
    }
}

async fn download_content(
    State(state): State<Arc<AppState>>,
    Path(download_id): Path<String>,
) -> Response {
    let record = match state.harp.download_by_id(&download_id) {
        Ok(Some(record)) if record.owner_identity == state.identity.identity => record,
        Ok(_) => {
            return api_error(StatusCode::NOT_FOUND, "Download not found").into_response();
        }
        Err(error) => {
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, error).into_response();
        }
    };
    let Some(local_file) = record.local_file.clone() else {
        return api_error(StatusCode::NOT_FOUND, "That download has not finished")
            .into_response();
    };
    let path = state.harp.downloads_dir().join(&local_file);
    match tokio::fs::read(&path).await {
        Ok(bytes) => (
            [(header::CONTENT_TYPE, "application/octet-stream")],
            bytes,
        )
            .into_response(),
        Err(_) => api_error(StatusCode::NOT_FOUND, "The downloaded file is gone")
            .into_response(),
    }
}

// -- Created shows --------------------------------------------------------------------

async fn list_my_shows(State(state): State<Arc<AppState>>) -> ApiResult<Vec<CreatedShow>> {
    state
        .harp
        .created_shows_for(&state.shelf_publisher_identity)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// One of the member's own shows' episodes, oldest first (Run #9,
/// Lane C): the list the show's face was missing — the store has
/// always kept the episodes (`created_episodes_for`); only the
/// road was absent. A show that is not this member's answers
/// "Show not found", exactly as the add-episode road answers it.
async fn list_my_episodes(
    State(state): State<Arc<AppState>>,
    Path(show_id): Path<String>,
) -> ApiResult<Vec<CreatedEpisode>> {
    let show = state
        .harp
        .created_show(&show_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .filter(|show| show.creator_identity == state.shelf_publisher_identity)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "Show not found"))?;
    let _ = show;
    state
        .harp
        .created_episodes_for(&show_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

#[derive(Deserialize)]
struct CreateShowRequest {
    title: String,
    description: String,
    author: String,
    #[serde(default = "default_language")]
    language: String,
    #[serde(default)]
    categories: Vec<String>,
    /// Vault file id of artwork uploaded through the Vault's image road
    /// (where the house EXIF rules live). Must be one of this member's
    /// own image files.
    #[serde(default)]
    artwork_file_id: Option<String>,
}

fn default_language() -> String {
    "en".to_string()
}

async fn create_my_show(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateShowRequest>,
) -> ApiResult<CreatedShow> {
    if let Some(artwork_file_id) = &request.artwork_file_id {
        let files = state
            .files
            .list()
            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
        let artwork = files.iter().find(|file| &file.file_id == artwork_file_id);
        match artwork {
            Some(file) if file.content_type.starts_with("image/") => {}
            Some(_) => {
                return Err(api_error(
                    StatusCode::BAD_REQUEST,
                    "Artwork must be an image file from your Vault",
                ));
            }
            None => {
                return Err(api_error(
                    StatusCode::BAD_REQUEST,
                    "Artwork file not found in your Vault",
                ));
            }
        }
    }
    let created_at_unix = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .harp
        .create_show(
            request.title,
            request.description,
            request.author,
            request.language,
            request.categories,
            request.artwork_file_id,
            &state.shelf_publisher_identity,
            created_at_unix,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

#[derive(Deserialize)]
struct AddEpisodeRequest {
    title: String,
    #[serde(default)]
    description: String,
    /// Vault file id of the episode audio, uploaded through the Vault.
    audio_file_id: String,
    #[serde(default)]
    duration_seconds: u64,
}

async fn add_my_episode(
    State(state): State<Arc<AppState>>,
    Path(show_id): Path<String>,
    Json(request): Json<AddEpisodeRequest>,
) -> ApiResult<CreatedEpisode> {
    let show = state
        .harp
        .created_show(&show_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .filter(|show| show.creator_identity == state.shelf_publisher_identity)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "Show not found"))?;
    let _ = show;
    let files = state
        .files
        .list()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let audio = files
        .iter()
        .find(|file| file.file_id == request.audio_file_id)
        .ok_or_else(|| {
            api_error(
                StatusCode::BAD_REQUEST,
                "Episode audio file not found in your Vault",
            )
        })?;
    if !audio.content_type.starts_with("audio/") {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Episode audio must be an audio file from your Vault",
        ));
    }
    let published_at_unix = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let episode = CreatedEpisode {
        episode_id: uuid::Uuid::new_v4().to_string(),
        show_id: show_id.clone(),
        title: request.title,
        description: request.description,
        audio_file_id: audio.file_id.clone(),
        audio_content_type: audio.content_type.clone(),
        size_bytes: audio.size_bytes,
        duration_seconds: request.duration_seconds,
        published_at_unix,
    };
    state
        .harp
        .add_created_episode(episode)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

fn feed_base_url(state: &AppState) -> String {
    state
        .network_public_address()
        .unwrap_or_else(|| state.local_url())
}

/// The show's RSS feed, hosted from this Core at a stable URL. Public by
/// nature — a feed only works if podcast apps can fetch it — and it
/// contains only what the creator put in the show itself.
async fn show_feed(
    State(state): State<Arc<AppState>>,
    Path(show_id): Path<String>,
) -> Response {
    let show = match state.harp.created_show(&show_id) {
        Ok(Some(show)) => show,
        Ok(None) => {
            return api_error(StatusCode::NOT_FOUND, "Show not found").into_response();
        }
        Err(error) => {
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, error).into_response();
        }
    };
    let episodes = match state.harp.created_episodes_for(&show_id) {
        Ok(episodes) => episodes,
        Err(error) => {
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, error).into_response();
        }
    };
    let body = render_podcast_feed(&show, &episodes, &feed_base_url(&state));
    (
        [(header::CONTENT_TYPE, "application/rss+xml; charset=utf-8")],
        body,
    )
        .into_response()
}

/// Enclosure target for created-show episodes: the episode's Vault audio,
/// served so podcast apps can fetch it. Only files a creator attached to
/// their own show are reachable here, and only through the show's ids.
async fn show_episode_audio(
    State(state): State<Arc<AppState>>,
    Path((show_id, episode_id)): Path<(String, String)>,
) -> Response {
    let episodes = match state.harp.created_episodes_for(&show_id) {
        Ok(episodes) => episodes,
        Err(error) => {
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, error).into_response();
        }
    };
    let Some(episode) = episodes.iter().find(|ep| ep.episode_id == episode_id) else {
        return api_error(StatusCode::NOT_FOUND, "Episode not found").into_response();
    };
    match state.files.read(&episode.audio_file_id) {
        Ok((stored, bytes)) => (
            [(header::CONTENT_TYPE, stored.content_type.clone())],
            bytes,
        )
            .into_response(),
        Err(_) => api_error(StatusCode::NOT_FOUND, "Episode audio is gone").into_response(),
    }
}

/// Submit one of the member's own shows to Podcast Index. Owner-triggered
/// only, one show at a time, and the feed must be this Core's own stable
/// feed URL — Harp submits nothing it does not host.
async fn submit_my_show(
    State(state): State<Arc<AppState>>,
    Path(show_id): Path<String>,
) -> ApiResult<serde_json::Value> {
    let show = state
        .harp
        .created_show(&show_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .filter(|show| show.creator_identity == state.shelf_publisher_identity)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "Show not found"))?;
    let _ = show;
    let credentials = podcast_credentials(&state)?;
    let timestamp = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let feed_url = format!(
        "{}/api/v1/harp/shows/{}/feed.xml",
        feed_base_url(&state).trim_end_matches('/'),
        show_id
    );
    let request = podcast_index::submit_feed_request(&credentials, &feed_url, timestamp);
    let response: serde_json::Value = podcast_index::get_json(&request)
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?;
    Ok(Json(serde_json::json!({
        "submitted": true,
        "feed_url": feed_url,
        "podcast_index": response,
    })))
}

// -- Tracks and the music queue (original Harp surface) -------------------------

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
    /// The tip line (Run #14): the Bank's one address value,
    /// or nulls while none is set. `resolve_queue` fills nulls;
    /// the queue road replaces them with the standing value.
    tip: serde_json::Value,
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

/// Signs a new track with this Core's device key, under the shelf
/// publisher identity (run #20): the node identity itself, or the
/// member `shelf_member_name` names — the one sanctioned exception
/// to signing as oneself, mirroring the Plaza publisher of run #18.
/// The owner is always that publisher here — there is no other path
/// to sign a track on someone else's behalf, and there should not
/// be one.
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
            &state.shelf_publisher_identity,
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

    let mut view = resolve_queue(queue.owner_identity, queue.track_ids, catalog);
    view.tip = crate::bank::tip_json(state.bank.address().as_deref());
    Ok(Json(view))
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
        tip: crate::bank::tip_json(None),
    }
}

// -- Track delete / update ------------------------------------------------

#[derive(Deserialize)]
struct UpdateTrackRequest {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    audio_ref: Option<String>,
    #[serde(default)]
    kind: Option<TrackKind>,
    #[serde(default)]
    duration_seconds: Option<u32>,
    /// Present-and-null clears the value block; absent leaves it alone.
    #[serde(default)]
    value_block_id: Option<Option<String>>,
}

/// Edit one of this member's own tracks. The Core re-signs it, so the
/// edited track still verifies. Another member's track — and a missing
/// one — both answer 404, the house no-oracle shape.
async fn update_track(
    State(state): State<Arc<AppState>>,
    Path(track_id): Path<String>,
    Json(request): Json<UpdateTrackRequest>,
) -> ApiResult<SignedTrack> {
    state
        .harp
        .update_track(
            &track_id,
            &state.shelf_publisher_identity,
            TrackUpdate {
                title: request.title,
                audio_ref: request.audio_ref,
                kind: request.kind,
                duration_seconds: request.duration_seconds,
                value_block_id: request.value_block_id,
            },
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| {
            if error == "Track not found" {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })
}

/// Delete one of this member's own tracks, with its queue entries,
/// playlist entries, and playback state (the store cleans all three).
async fn delete_track(
    State(state): State<Arc<AppState>>,
    Path(track_id): Path<String>,
) -> ApiResult<serde_json::Value> {
    state
        .harp
        .delete_track(&track_id, &state.shelf_publisher_identity)
        .map(|_| Json(serde_json::json!({ "deleted": true })))
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

// -- Named playlists ---------------------------------------------------------

/// A playlist plus its tracks resolved in order, the same honest shape
/// as the queue view: a missing track is named, never silently dropped.
#[derive(Serialize)]
struct PlaylistView {
    playlist_id: String,
    owner_identity: String,
    name: String,
    track_ids: Vec<String>,
    tracks: Vec<SignedTrack>,
    unresolved_track_ids: Vec<String>,
    created_at_unix: u64,
    updated_at_unix: u64,
}

fn playlist_view(playlist: Playlist, catalog: &[SignedTrack]) -> PlaylistView {
    let resolved = resolve_queue(
        playlist.owner_identity.clone(),
        playlist.track_ids.clone(),
        catalog.to_vec(),
    );
    PlaylistView {
        playlist_id: playlist.playlist_id,
        owner_identity: playlist.owner_identity,
        name: playlist.name,
        track_ids: playlist.track_ids,
        tracks: resolved.tracks,
        unresolved_track_ids: resolved.unresolved_track_ids,
        created_at_unix: playlist.created_at_unix,
        updated_at_unix: playlist.updated_at_unix,
    }
}

fn playlist_error(error: String) -> ApiError {
    if error == "Playlist not found" || error == "Track not found" {
        api_error(StatusCode::NOT_FOUND, error)
    } else {
        api_error(StatusCode::BAD_REQUEST, error)
    }
}

async fn view_for(
    state: &AppState,
    playlist: Playlist,
) -> Result<PlaylistView, ApiError> {
    let catalog = state
        .harp
        .list_tracks()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(playlist_view(playlist, &catalog))
}

async fn list_playlists(State(state): State<Arc<AppState>>) -> ApiResult<Vec<PlaylistView>> {
    let playlists = state
        .harp
        .playlists_for(&state.identity.identity)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let catalog = state
        .harp
        .list_tracks()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(
        playlists
            .into_iter()
            .map(|playlist| playlist_view(playlist, &catalog))
            .collect(),
    ))
}

#[derive(Deserialize)]
struct CreatePlaylistRequest {
    name: String,
}

async fn create_playlist(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreatePlaylistRequest>,
) -> ApiResult<PlaylistView> {
    let now = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let playlist = state
        .harp
        .create_playlist(&state.identity.identity, &request.name, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    view_for(&state, playlist).await.map(Json)
}

async fn get_playlist(
    State(state): State<Arc<AppState>>,
    Path(playlist_id): Path<String>,
) -> ApiResult<PlaylistView> {
    let playlist = state
        .harp
        .playlist_for(&state.identity.identity, &playlist_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "Playlist not found"))?;
    view_for(&state, playlist).await.map(Json)
}

#[derive(Deserialize)]
struct RenamePlaylistRequest {
    name: String,
}

async fn rename_playlist(
    State(state): State<Arc<AppState>>,
    Path(playlist_id): Path<String>,
    Json(request): Json<RenamePlaylistRequest>,
) -> ApiResult<PlaylistView> {
    let now = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let playlist = state
        .harp
        .rename_playlist(&state.identity.identity, &playlist_id, &request.name, now)
        .map_err(playlist_error)?;
    view_for(&state, playlist).await.map(Json)
}

async fn delete_playlist(
    State(state): State<Arc<AppState>>,
    Path(playlist_id): Path<String>,
) -> ApiResult<serde_json::Value> {
    state
        .harp
        .delete_playlist(&state.identity.identity, &playlist_id)
        .map(|_| Json(serde_json::json!({ "deleted": true })))
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

#[derive(Deserialize)]
struct PlaylistTrackRequest {
    track_id: String,
}

async fn add_playlist_track(
    State(state): State<Arc<AppState>>,
    Path(playlist_id): Path<String>,
    Json(request): Json<PlaylistTrackRequest>,
) -> ApiResult<PlaylistView> {
    let now = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let playlist = state
        .harp
        .add_track_to_playlist(
            &state.identity.identity,
            &playlist_id,
            &request.track_id,
            now,
        )
        .map_err(playlist_error)?;
    view_for(&state, playlist).await.map(Json)
}

async fn remove_playlist_track(
    State(state): State<Arc<AppState>>,
    Path((playlist_id, track_id)): Path<(String, String)>,
) -> ApiResult<PlaylistView> {
    let now = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let playlist = state
        .harp
        .remove_track_from_playlist(&state.identity.identity, &playlist_id, &track_id, now)
        .map_err(playlist_error)?;
    view_for(&state, playlist).await.map(Json)
}

#[derive(Deserialize)]
struct ReorderPlaylistRequest {
    track_ids: Vec<String>,
}

async fn reorder_playlist(
    State(state): State<Arc<AppState>>,
    Path(playlist_id): Path<String>,
    Json(request): Json<ReorderPlaylistRequest>,
) -> ApiResult<PlaylistView> {
    let now = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let playlist = state
        .harp
        .reorder_playlist(
            &state.identity.identity,
            &playlist_id,
            request.track_ids,
            now,
        )
        .map_err(playlist_error)?;
    view_for(&state, playlist).await.map(Json)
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
