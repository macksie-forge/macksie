use crate::server::AppState;
use crate::{
    files::{
        FileDownloadRequest, FileDownloadResponse, FileListRequest, FileUploadRequest, StoredFile,
        Visibility, decode_base64, encode_base64,
    },
    plaza::{SignedPost, SignedTopic},
    sanctuary::{DiscoveryPolicy, SanctuaryFeedPreferences},
    server::util::{ApiError, ApiResult, api_error, now_unix, trusted_device_public_key},
    sync::{SyncPullRequest, SyncPullResponse, handle_pull_served},
};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Serialize)]
struct SanctuaryFeedPost {
    post: SignedPost,
    topic_name: String,
}

#[derive(Debug, Serialize)]
struct SanctuaryFeedResponse {
    preferences: SanctuaryFeedPreferences,
    topics: Vec<SignedTopic>,
    posts: Vec<SanctuaryFeedPost>,
}

async fn get_sanctuary_feed(
    State(state): State<Arc<AppState>>,
) -> ApiResult<SanctuaryFeedResponse> {
    sanctuary_feed_response(&state)
}

async fn update_sanctuary_feed(
    State(state): State<Arc<AppState>>,
    Json(preferences): Json<SanctuaryFeedPreferences>,
) -> ApiResult<SanctuaryFeedResponse> {
    state
        .sanctuary
        .set_feed_preferences(preferences)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    sanctuary_feed_response(&state)
}

fn sanctuary_feed_response(state: &AppState) -> ApiResult<SanctuaryFeedResponse> {
    let preferences = state
        .sanctuary
        .feed_preferences()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let topics = state
        .plaza
        .list_topics()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let topic_names: std::collections::HashMap<String, String> = topics
        .iter()
        .map(|topic| (topic.topic_id.clone(), topic.name.clone()))
        .collect();
    let included_topics: std::collections::HashSet<&str> = preferences
        .included_topic_ids
        .iter()
        .map(String::as_str)
        .collect();
    let muted_authors: std::collections::HashSet<String> = preferences
        .muted_authors
        .iter()
        .map(|author| author.to_lowercase())
        .collect();
    let muted_phrases: Vec<String> = preferences
        .muted_phrases
        .iter()
        .map(|phrase| phrase.to_lowercase())
        .collect();
    let included_languages: std::collections::HashSet<String> = preferences
        .included_languages
        .iter()
        .map(|language| language.to_ascii_lowercase())
        .collect();
    let mut posts = state
        .plaza
        .list_all_posts()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .into_iter()
        .filter(|post| {
            if !included_topics.is_empty() && !included_topics.contains(post.topic_id.as_str()) {
                return false;
            }
            if muted_authors.contains(&post.author_identity.to_lowercase()) {
                return false;
            }
            if preferences.hide_adult_content && post.adult_content {
                return false;
            }
            if !included_languages.is_empty()
                && !post
                    .language
                    .as_ref()
                    .is_some_and(|language| included_languages.contains(&language.to_ascii_lowercase()))
            {
                return false;
            }
            let body = post.body.to_lowercase();
            !muted_phrases.iter().any(|phrase| body.contains(phrase))
        })
        .filter_map(|post| {
            topic_names
                .get(&post.topic_id)
                .map(|topic_name| SanctuaryFeedPost {
                    post,
                    topic_name: topic_name.clone(),
                })
        })
        .collect::<Vec<_>>();
    posts.sort_by(|a, b| b.post.created_at_unix.cmp(&a.post.created_at_unix));
    Ok(Json(SanctuaryFeedResponse {
        preferences,
        topics,
        posts,
    }))
}

/// Sanctuary feed and private policy plus Vault file routes. Private feed
/// preferences and status stay on the authenticated local dashboard; signed
/// sibling-sync and file routes are reachable on the LAN for trusted devices.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/api/v1/sanctuary/feed",
            get(get_sanctuary_feed).put(update_sanctuary_feed),
        )
        .route(
            "/api/v1/sanctuary/policy",
            get(get_policy).put(update_policy),
        )
        .route("/api/v1/sanctuary/check/discovery", post(check_discovery))
        .route("/api/v1/sanctuary/check/contact", post(check_contact))
        .route("/api/v1/sync/pull", post(post_sync_pull))
        .route(
            "/api/v1/files",
            get(list_files_local).post(upload_file_local),
        )
        .route("/api/v1/files/{file_id}/content", get(get_file_content))
        .route("/api/v1/files/list", post(list_files_signed))
        .route("/api/v1/files/upload", post(upload_file_signed))
        .route("/api/v1/files/download", post(download_file_signed))
        .with_state(state)
}

pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/sync/pull", post(post_sync_pull))
        .route("/api/v1/files/list", post(list_files_signed))
        .route("/api/v1/files/upload", post(upload_file_signed))
        .route("/api/v1/files/download", post(download_file_signed))
        .with_state(state)
}

/// A sibling device of the same identity asks for everything it doesn't
/// have yet — the receiving half of same-identity multi-device sync (see
/// `sync.rs`). Authorized against the sibling cache, not the trusted-device
/// list — trusted devices are things *this* Core's own owner has paired,
/// while siblings are this identity's *other* Cores, learned from the
/// Directory.
async fn post_sync_pull(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SyncPullRequest>,
) -> ApiResult<SyncPullResponse> {
    if request.identity != state.identity.identity {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!(
                "This Core is {}, not {}",
                state.identity.identity, request.identity
            ),
        ));
    }

    handle_pull_served(
        &request,
        &state.sibling_cache,
        &state.messages,
        &state.pairing,
        &state.kin,
        &state.planner,
        &state.contacts,
        &state.saves,
        state.library.shelf_owner(),
    )
    .map(Json)
    .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

#[derive(Deserialize)]
struct LocalFileUpload {
    file_name: String,
    content_type: String,
    #[serde(default)]
    visibility: Visibility,
    content_base64: String,
}

/// Lists Vault files — local-only. Reaching this at all already proves the
/// caller is on this machine (the local router is bound to 127.0.0.1), the
/// same trust basis as the existing unsigned `GET /api/v1/messages`.
async fn list_files_local(State(state): State<Arc<AppState>>) -> ApiResult<Vec<StoredFile>> {
    state
        .files
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// Adds a file to the Vault from the local dashboard — no signature needed,
/// same local-machine trust basis as `list_files_local`. Stored under this
/// Core's own device ID, since it's Core acting on its own behalf.
async fn upload_file_local(
    State(state): State<Arc<AppState>>,
    Json(request): Json<LocalFileUpload>,
) -> ApiResult<StoredFile> {
    let bytes = decode_base64(&request.content_base64)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    state
        .files
        .save(
            request.file_name,
            request.content_type,
            &bytes,
            None,
            request.visibility,
            state.device.device_id.to_string(),
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

/// Streams a Vault file's raw bytes — local-only, so a plain `<a href>` in
/// the dashboard just downloads it with no JS/base64 needed.
async fn get_file_content(
    State(state): State<Arc<AppState>>,
    Path(file_id): Path<String>,
) -> Result<Response, ApiError> {
    let (metadata, bytes) = state
        .files
        .read(&file_id)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))?;

    let content_type = header::HeaderValue::from_str(&metadata.content_type)
        .unwrap_or_else(|_| header::HeaderValue::from_static("application/octet-stream"));

    let disposition = header::HeaderValue::from_str(&format!(
        "attachment; filename=\"{}\"",
        metadata.file_name.replace('"', "")
    ))
    .unwrap_or_else(|_| header::HeaderValue::from_static("attachment"));

    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        Body::from(bytes),
    )
        .into_response())
}

/// A trusted device of this identity, reached over the LAN (a different
/// machine, so unlike the local dashboard it needs a signed proof), asking
/// for the Vault's file catalog.
async fn list_files_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<FileListRequest>,
) -> ApiResult<Vec<StoredFile>> {
    let trusted = trusted_device_public_key(&state, &request.device_id)?;

    request
        .verify(&trusted)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    state
        .files
        .accept_signed_request(&request.signature, request.requested_at_unix)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    state
        .files
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn upload_file_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<FileUploadRequest>,
) -> ApiResult<StoredFile> {
    let trusted = trusted_device_public_key(&state, &request.device_id)?;

    request
        .verify(&trusted)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    state
        .files
        .accept_signed_request(&request.signature, request.uploaded_at_unix)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    let bytes = decode_base64(&request.content_base64)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    state
        .files
        .save(
            request.file_name,
            request.content_type,
            &bytes,
            Some(&request.content_hash),
            request.visibility,
            request.device_id,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn download_file_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<FileDownloadRequest>,
) -> ApiResult<FileDownloadResponse> {
    let trusted = trusted_device_public_key(&state, &request.device_id)?;

    request
        .verify(&trusted)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    state
        .files
        .accept_signed_request(&request.signature, request.requested_at_unix)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    let (metadata, bytes) = state
        .files
        .read(&request.file_id)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))?;

    Ok(Json(FileDownloadResponse {
        file_name: metadata.file_name,
        content_type: metadata.content_type,
        size_bytes: metadata.size_bytes,
        content_base64: encode_base64(&bytes),
    }))
}

// ── Sanctuary policy routes ────────────────────────────────────────

#[derive(Serialize)]
struct PolicyResponse {
    identity: String,
    public_discovery: DiscoveryPolicy,
    contact_policy: crate::sanctuary::ContactPolicy,
    voice_policy: crate::sanctuary::VoicePolicy,
    stream_policy: crate::sanctuary::StreamPolicy,
    updated_at_unix: u64,
}

async fn get_policy(State(state): State<Arc<AppState>>) -> Json<PolicyResponse> {
    let policy = state.sanctuary.get_policy(&state.identity.identity);
    Json(PolicyResponse {
        identity: policy.identity,
        public_discovery: policy.public_discovery,
        contact_policy: policy.contact_policy,
        voice_policy: policy.voice_policy,
        stream_policy: policy.stream_policy,
        updated_at_unix: policy.updated_at_unix,
    })
}

#[derive(Deserialize)]
struct UpdatePolicyRequest {
    #[serde(default)]
    public_discovery: Option<DiscoveryPolicy>,
    #[serde(default)]
    contact_policy: Option<crate::sanctuary::ContactPolicy>,
    #[serde(default)]
    voice_policy: Option<crate::sanctuary::VoicePolicy>,
    #[serde(default)]
    stream_policy: Option<crate::sanctuary::StreamPolicy>,
}

async fn update_policy(
    State(state): State<Arc<AppState>>,
    Json(request): Json<UpdatePolicyRequest>,
) -> ApiResult<PolicyResponse> {
    let mut policy = state.sanctuary.get_policy(&state.identity.identity);

    if let Some(pd) = request.public_discovery {
        policy.public_discovery = pd;
    }
    if let Some(cp) = request.contact_policy {
        policy.contact_policy = cp;
    }
    if let Some(vp) = request.voice_policy {
        policy.voice_policy = vp;
    }
    if let Some(sp) = request.stream_policy {
        policy.stream_policy = sp;
    }

    policy.updated_at_unix =
        now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    state
        .sanctuary
        .set_policy(policy.clone())
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    Ok(Json(PolicyResponse {
        identity: policy.identity,
        public_discovery: policy.public_discovery,
        contact_policy: policy.contact_policy,
        voice_policy: policy.voice_policy,
        stream_policy: policy.stream_policy,
        updated_at_unix: policy.updated_at_unix,
    }))
}

#[derive(Deserialize)]
struct DiscoveryCheckRequest {
    target_identity: String,
    caller_identity: Option<String>,
}

#[derive(Serialize)]
struct DiscoveryCheckResponse {
    discoverable: bool,
}

/// Check whether a target identity can be discovered by a caller. Returns
/// the same response shape whether the identity exists or not — no signal
/// leakage.
async fn check_discovery(
    State(state): State<Arc<AppState>>,
    Json(request): Json<DiscoveryCheckRequest>,
) -> Json<DiscoveryCheckResponse> {
    let discoverable = state
        .sanctuary
        .is_discoverable_by(&request.target_identity, request.caller_identity.as_deref());
    Json(DiscoveryCheckResponse { discoverable })
}

#[derive(Deserialize)]
struct ContactCheckRequest {
    target_identity: String,
    sender_identity: String,
}

#[derive(Serialize)]
struct ContactCheckResponse {
    allowed: bool,
}

async fn check_contact(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ContactCheckRequest>,
) -> Json<ContactCheckResponse> {
    let allowed = state
        .sanctuary
        .can_receive_from(&request.target_identity, &request.sender_identity);
    Json(ContactCheckResponse { allowed })
}
