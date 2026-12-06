use crate::server::AppState;
use crate::{
    crypto::EncryptedPayload,
    files::Visibility,
    kin::{Capability, Grant, KIN_PROTOCOL_VERSION},
    pic::{
        PortraitProfile, PrivateAlbumView, SignedAlbumReadRequest, SignedKinAlbumReadRequest,
        test_album,
    },
    server::util::{ApiResult, api_error, now_unix, trusted_device_public_key},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

/// Portrait (Pic) routes: the private test album. The signed read path is
/// reachable from the LAN because a trusted device reads the album over the
/// LAN; the local routes stay local.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/api/v1/pic/profile",
            get(get_profile_local).put(save_profile_local),
        )
        .route(
            "/api/v1/pic/albums",
            get(list_albums_local).post(create_album_local),
        )
        .route("/api/v1/pic/albums/{album_id}", get(get_album_local))
        .route("/api/v1/pic/albums/read", post(read_album_signed))
        .route("/api/v1/pic/albums/read-kin", post(read_album_from_kin))
        .route("/api/v1/pic/albums/test", get(get_test_album_local))
        .route(
            "/api/v1/kin/test-album/grant",
            post(grant_test_album_access),
        )
        .with_state(state)
}

async fn get_profile_local(State(state): State<Arc<AppState>>) -> ApiResult<PortraitProfile> {
    state
        .pic_profile
        .get(&state.identity.display_name)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn save_profile_local(
    State(state): State<Arc<AppState>>,
    Json(profile): Json<PortraitProfile>,
) -> ApiResult<PortraitProfile> {
    state
        .pic_profile
        .save(profile)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

#[derive(Debug, Deserialize)]
pub(crate) struct CreateAlbumRequest {
    pub(crate) title: String,
    #[serde(default)]
    pub(crate) file_ids: Vec<String>,
}

async fn list_albums_local(State(state): State<Arc<AppState>>) -> ApiResult<Vec<PrivateAlbumView>> {
    state
        .pic_albums
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

pub(crate) async fn create_album_local(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateAlbumRequest>,
) -> ApiResult<PrivateAlbumView> {
    let known_files = state
        .files
        .list()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    for file_id in &request.file_ids {
        let Some(file) = known_files.iter().find(|file| &file.file_id == file_id) else {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                format!("Unknown Vault file {file_id}"),
            ));
        };
        if file.visibility != Visibility::Private {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                format!(
                    "Vault file {file_id} is public; private albums accept private objects only"
                ),
            ));
        }
        if !file.content_type.starts_with("image/") {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                format!("Vault file {file_id} is not an image"),
            ));
        }
    }
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .pic_albums
        .create(
            &state.identity.identity,
            request.title,
            request.file_ids,
            now,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_album_local(
    State(state): State<Arc<AppState>>,
    Path(album_id): Path<String>,
) -> ApiResult<PrivateAlbumView> {
    state
        .pic_albums
        .get(&album_id)
        .map(|album| Json(album.owner_view()))
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/pic/albums/read", post(read_album_signed))
        .route("/api/v1/pic/albums/read-kin", post(read_album_from_kin))
        .with_state(state)
}

#[derive(Debug, Serialize)]
struct SharedPrivateAlbum {
    album_id: String,
    encrypted_payload: EncryptedPayload,
    warning: &'static str,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CreateTestAlbumGrantRequest {
    pub(crate) device_id: String,
}

pub(crate) async fn grant_test_album_access(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateTestAlbumGrantRequest>,
) -> ApiResult<Grant> {
    trusted_device_public_key(&state, &request.device_id)?;
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let album = test_album(&state.identity.identity)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let mut grant = Grant {
        protocol_version: KIN_PROTOCOL_VERSION,
        grant_id: uuid::Uuid::new_v4().to_string(),
        relationship_id: format!("same-identity:{}", state.identity.identity),
        issuer_identity: state.identity.identity.clone(),
        audience_identity: state.identity.identity.clone(),
        capability: Capability::PicAlbumRead,
        resource_id: album.resource_id(),
        audience_device_id: Some(request.device_id),
        not_before_unix: now,
        expires_at_unix: Some(now.saturating_add(30 * 24 * 60 * 60)),
        constraints: BTreeMap::new(),
        issued_at_unix: now,
        signature: "pending".to_string(),
    };
    grant.signature = state
        .sign_bytes(
            &grant
                .proof_bytes()
                .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
        )
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let public_key = state
        .signing_public_key()
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    state
        .kin
        .accept_grant_verified(grant.clone(), &public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(grant))
}

pub(crate) async fn get_test_album_local(
    State(state): State<Arc<AppState>>,
) -> ApiResult<PrivateAlbumView> {
    test_album(&state.identity.identity)
        .map(|album| Json(album.owner_view()))
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn read_album_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SignedAlbumReadRequest>,
) -> ApiResult<PrivateAlbumView> {
    let trusted = trusted_device_public_key(&state, &request.device_id)?;
    request
        .verify(&trusted)
        .map_err(|error| api_error(StatusCode::UNAUTHORIZED, error))?;
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if now.abs_diff(request.requested_at_unix) > 300 {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "Pic request timestamp is outside the five-minute freshness window",
        ));
    }
    let album = if request.album_id == crate::pic::TEST_ALBUM_ID {
        test_album(&state.identity.identity)
            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
    } else {
        state
            .pic_albums
            .get(&request.album_id)
            .map_err(|error| api_error(StatusCode::NOT_FOUND, error))?
    };
    album
        .read_from_store(
            &state.kin,
            &state.identity.identity,
            &request.device_id,
            now,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::FORBIDDEN, error))
}

async fn read_album_from_kin(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SignedKinAlbumReadRequest>,
) -> ApiResult<SharedPrivateAlbum> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if now.abs_diff(request.requested_at_unix) > 300 {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "Kin Pic request timestamp is outside the five-minute freshness window",
        ));
    }
    let federation = state.federation.as_ref().ok_or_else(|| {
        api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Directory verification is not configured on this Core",
        )
    })?;
    let Some((_address, audience_public_key)) = federation
        .resolve(&request.audience_identity)
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?
    else {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "Kin Pic audience identity is unknown",
        ));
    };
    request
        .verify(&audience_public_key)
        .map_err(|error| api_error(StatusCode::UNAUTHORIZED, error))?;
    state
        .files
        .accept_signed_request(&request.signature, request.requested_at_unix)
        .map_err(|error| api_error(StatusCode::UNAUTHORIZED, error))?;

    let album = state
        .pic_albums
        .get(&request.album_id)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))?;
    let encrypted_payload = album
        .read_encrypted_from_store(&state.kin, &state.files, &request, now)
        .map_err(|error| api_error(StatusCode::FORBIDDEN, error))?;
    Ok(Json(SharedPrivateAlbum {
        album_id: request.album_id,
        encrypted_payload,
        warning: "Revocation prevents future reads but cannot erase plaintext already received.",
    }))
}
