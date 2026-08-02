use crate::server::AppState;
use crate::{
    files::{
        FileDownloadRequest, FileDownloadResponse, FileListRequest, FileUploadRequest, StoredFile,
        Visibility, decode_base64, encode_base64,
    },
    sanctuary::DiscoveryPolicy,
    server::util::{ApiError, ApiResult, api_error, now_unix, trusted_device_public_key},
    sync::{SyncPullRequest, SyncPullResponse, handle_pull},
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

/// Answers the vision's "how well-backed-up am I" question directly: how
/// many of this identity's other Cores are currently known and reachable
/// via the sibling-sync mechanism (see `sync.rs`). Redundancy is meant to
/// be visible to the person, not hidden infrastructure — this is Sanctuary
/// surfacing that.
#[derive(Debug, Serialize)]
struct SanctuaryStatus {
    sibling_count: usize,
    siblings: Vec<SanctuarySibling>,
}

#[derive(Debug, Serialize)]
struct SanctuarySibling {
    device_id: String,
    address: String,
}

/// Sanctuary (backup/continuity) and Vault (files) routes. The status and
/// local-file routes stay on the dashboard; the signed sibling-sync and
/// file routes are reachable on the LAN because that's how a trusted device
/// of the same identity syncs.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/sanctuary/status", get(get_sanctuary_status))
        .route("/api/v1/sanctuary/policy", get(get_policy).put(update_policy))
        .route(
            "/api/v1/sanctuary/check/discovery",
            post(check_discovery),
        )
        .route(
            "/api/v1/sanctuary/check/contact",
            post(check_contact),
        )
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

/// Identities currently reachable on the local network, discovered with no
/// Directory involved at all (see `mesh.rs`). Read-only, same sensitivity
/// tier as `/api/v1/network` — anyone who can already reach this Core's LAN
/// port can see this.
async fn get_sanctuary_status(State(state): State<Arc<AppState>>) -> Json<SanctuaryStatus> {
    let siblings: Vec<SanctuarySibling> = state
        .sibling_cache
        .snapshot()
        .into_iter()
        .map(|sibling| SanctuarySibling {
            device_id: sibling.device_id,
            address: sibling.address,
        })
        .collect();

    Json(SanctuaryStatus {
        sibling_count: siblings.len(),
        siblings,
    })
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

    handle_pull(
        &request,
        &state.sibling_cache,
        &state.messages,
        &state.pairing,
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

    policy.updated_at_unix = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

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
    let discoverable = state.sanctuary.is_discoverable_by(
        &request.target_identity,
        request.caller_identity.as_deref(),
    );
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
    let allowed =
        state
            .sanctuary
            .can_receive_from(&request.target_identity, &request.sender_identity);
    Json(ContactCheckResponse { allowed })
}
