use crate::server::AppState;
use crate::{
    kin::{Capability, Grant, KIN_PROTOCOL_VERSION},
    pic::{PrivateAlbumView, SignedAlbumReadRequest, test_album},
    server::util::{ApiResult, api_error, now_unix, trusted_device_public_key},
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::Arc};

/// Portrait (Pic) routes: the private test album. The signed read path is
/// reachable from the LAN because a trusted device reads the album over the
/// LAN; the local routes stay local.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/pic/albums/test", get(get_test_album_local))
        .route(
            "/api/v1/kin/test-album/grant",
            post(grant_test_album_access),
        )
        .with_state(state)
}

pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/pic/albums/read", post(read_album_signed))
        .with_state(state)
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
    grant.signature = state.device_keys.sign_base64(
        &grant
            .proof_bytes()
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
    );
    state
        .kin
        .accept_grant_verified(grant.clone(), &state.device_keys.public_key_base64())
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
    let album = test_album(&state.identity.identity)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if request.album_id != album.resource_id().trim_start_matches("pic.album/") {
        return Err(api_error(StatusCode::NOT_FOUND, "Private album not found"));
    }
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
