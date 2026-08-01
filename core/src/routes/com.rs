use crate::server::AppState;
use crate::{
    com::{
        ComSendRequest, ComSendResponse, DecryptRequest, DecryptResponse, EncryptRequest,
        KeyLookupResponse, PublishKeyRequest, SignedKeyPublication,
    },
    federation::{FederatedMessage, RelaySendRequest, verify_federated_message},
    message::{SignedMessageRequest, StoredMessage},
    pairing::{PairingApproval, PairingChallenge, PairingStart, TrustedDevice},
    server::util::{ApiError, ApiResult, api_error},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;

/// What a pairing-capable device sees before it decides to pair: who this
/// Core is, what device it is, and the key the pairing handshake verifies.
#[derive(Debug, Serialize)]
pub(crate) struct PairingInfo {
    pub(crate) protocol_version: u8,
    pub(crate) identity: String,
    pub(crate) display_name: String,
    pub(crate) device_id: String,
    pub(crate) device_name: String,
    pub(crate) device_type: String,
    pub(crate) public_key: String,
}

/// Com (Herald) routes: encrypted messaging, key exchange, pairing, and the
/// outgoing relay of federated messages. All reachable locally.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/com/key", post(publish_key).get(list_keys))
        .route("/api/v1/com/key/{identity}", get(lookup_key))
        .route("/api/v1/com/encrypt", post(com_encrypt))
        .route("/api/v1/com/decrypt", post(com_decrypt))
        .route("/api/v1/com/send", post(com_send))
        .route("/api/v1/pairing/info", get(get_pairing_info))
        .route("/api/v1/pairing/start", post(start_pairing))
        .route(
            "/api/v1/pairing/challenge/{code}",
            get(get_pairing_challenge),
        )
        .route("/api/v1/pairing/approve", post(approve_pairing))
        .route("/api/v1/trusted-devices", get(get_trusted_devices))
        .route("/api/v1/messages", get(get_messages).post(post_message))
        .route("/api/v1/federation/messages", post(post_federated_message))
        .route("/api/v1/federation/send", post(post_federation_send))
        .with_state(state)
}

/// The subset of Com routes reachable on the LAN listener: the pairing
/// handshake itself (which is how a phone becomes trusted in the first
/// place) and the signed federated-message inbox.
pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/pairing/info", get(get_pairing_info))
        .route(
            "/api/v1/pairing/challenge/{code}",
            get(get_pairing_challenge),
        )
        .route("/api/v1/pairing/approve", post(approve_pairing))
        .route("/api/v1/messages", post(post_message))
        .route("/api/v1/federation/messages", post(post_federated_message))
        .route("/api/v1/federation/send", post(post_federation_send))
        .with_state(state)
}

// ===== Key exchange handlers =====

async fn publish_key(
    State(state): State<Arc<AppState>>,
    Json(mut request): Json<PublishKeyRequest>,
) -> ApiResult<SignedKeyPublication> {
    if request.exchange_public_key_base64.is_empty() {
        request.exchange_public_key_base64 = state.device_keys.exchange_public_key_base64();
    }
    state
        .key_exchange
        .publish(request, &state.device_keys)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn lookup_key(
    State(state): State<Arc<AppState>>,
    Path(identity): Path<String>,
) -> ApiResult<KeyLookupResponse> {
    state
        .key_exchange
        .lookup(&identity)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn list_keys(State(state): State<Arc<AppState>>) -> ApiResult<Vec<SignedKeyPublication>> {
    state
        .key_exchange
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn com_encrypt(
    State(state): State<Arc<AppState>>,
    Json(request): Json<EncryptRequest>,
) -> ApiResult<crate::crypto::EncryptedPayload> {
    state
        .key_exchange
        .encrypt_for_identity(&request.recipient_identity, &request.plaintext)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn com_decrypt(
    State(state): State<Arc<AppState>>,
    Json(request): Json<DecryptRequest>,
) -> ApiResult<DecryptResponse> {
    let plaintext = crate::crypto::decrypt_e2ee(
        &request.encrypted_payload,
        state.device_keys.exchange_private(),
    )
    .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(DecryptResponse { plaintext }))
}

async fn com_send(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ComSendRequest>,
) -> ApiResult<ComSendResponse> {
    let (message_id, payload) = state
        .key_exchange
        .encrypt_and_store(
            &request.recipient_identity,
            &request.plaintext,
            &state.device.device_id.to_string(),
            &state.identity.identity,
            &state.messages,
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(ComSendResponse {
        message_id: message_id.to_string(),
        encrypted_payload: payload,
    }))
}

// ===== Pairing handlers =====

pub(crate) async fn get_pairing_info(State(state): State<Arc<AppState>>) -> Json<PairingInfo> {
    Json(PairingInfo {
        protocol_version: 1,
        identity: state.identity.identity.clone(),
        display_name: state.identity.display_name.clone(),
        device_id: state.device.device_id.to_string(),
        device_name: state.device.device_name.clone(),
        device_type: state.device.device_type.clone(),
        public_key: state.device_keys.public_key_base64(),
    })
}

pub(crate) async fn start_pairing(State(state): State<Arc<AppState>>) -> ApiResult<PairingStart> {
    state
        .pairing
        .start()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn get_pairing_challenge(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> ApiResult<PairingChallenge> {
    state
        .pairing
        .challenge(&code)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn approve_pairing(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PairingApproval>,
) -> ApiResult<TrustedDevice> {
    state
        .pairing
        .approve(request)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_trusted_devices(State(state): State<Arc<AppState>>) -> ApiResult<Vec<TrustedDevice>> {
    state
        .pairing
        .trusted_devices()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

// ===== Message handlers =====

async fn post_message(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SignedMessageRequest>,
) -> ApiResult<StoredMessage> {
    let trusted = state
        .pairing
        .trusted_devices()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    state
        .messages
        .accept(request, &trusted)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

pub(crate) async fn get_messages(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<StoredMessage>> {
    state
        .messages
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

// ===== Federated messaging handlers =====

pub(crate) async fn post_federated_message(
    State(state): State<Arc<AppState>>,
    Json(message): Json<FederatedMessage>,
) -> ApiResult<StoredMessage> {
    if message.to_identity != state.identity.identity {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!(
                "This Core is {}, not {}",
                state.identity.identity, message.to_identity
            ),
        ));
    }

    let Some(federation) = &state.federation else {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Federation is not configured on this Core",
        ));
    };

    let Some((_address, sender_public_key)) = federation
        .resolve(&message.from_identity)
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?
    else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!("{} is not a known identity", message.from_identity),
        ));
    };

    verify_federated_message(&message, &sender_public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    state
        .messages
        .accept_federated(
            message.message_id,
            message.from_identity,
            message.body,
            message.content_type,
            message.sent_at_unix,
            message.signature,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

/// A trusted local device asks this Core to relay a message outward to
/// another identity. The device's request is verified against the same
/// trusted-device list used by `/api/v1/messages`; the outgoing message
/// itself is then signed with this Core's own identity key.
pub(crate) async fn post_federation_send(
    State(state): State<Arc<AppState>>,
    Json(request): Json<RelaySendRequest>,
) -> ApiResult<Value> {
    // Prefer a nearby peer found on the local network over the Directory —
    // this is what lets delivery keep working with no wider internet at
    // all (see `mesh.rs`). Only when nobody nearby has this identity do we
    // need Directory-based federation configured, which in turn requires
    // internet access to reach the Directory at all.
    let mesh_peer = state.mesh_peers.resolve(&request.to_identity);

    if mesh_peer.is_none() && state.federation.is_none() {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "No nearby peer was found, and federation is not configured on this Core",
        ));
    }

    let trusted = state
        .pairing
        .trusted_devices()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    let device = trusted
        .iter()
        .find(|device| device.device_id == request.sender_device_id)
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "Sender device is not trusted"))?;

    request
        .verify(&device.public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    let via = if let Some(peer) = mesh_peer {
        crate::federation::deliver_to_address(
            &state.http,
            &peer.address,
            &state.identity.identity,
            &request.to_identity,
            &request.body,
            &state.device_keys,
        )
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?;

        "mesh"
    } else {
        federation_send_via_directory(&state, &request).await?;
        "directory"
    };

    Ok(Json(serde_json::json!({
        "sent": true,
        "to_identity": request.to_identity,
        "via": via
    })))
}

async fn federation_send_via_directory(
    state: &AppState,
    request: &RelaySendRequest,
) -> Result<(), ApiError> {
    let federation = state
        .federation
        .as_ref()
        .expect("checked for Some above alongside the mesh-peer check");

    federation
        .send(
            &state.identity.identity,
            &request.to_identity,
            &request.body,
            &state.device_keys,
        )
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))
}
