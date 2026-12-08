use crate::kin::{AuthorizationRequest, Capability, Decision};
use crate::server::AppState;
use crate::{
    com::{
        ComSendRequest, ComSendResponse, DecryptRequest, DecryptResponse, EncryptRequest,
        KeyLookupResponse, PublishKeyRequest, SignedKeyPublication,
    },
    federation::{FederatedMessage, RelaySendRequest, verify_federated_message},
    message::{SignedMessageRequest, StoredMessage},
    pairing::{PairingApproval, PairingChallenge, PairingStart, TrustedDevice},
    server::util::{ApiError, ApiResult, api_error, now_unix},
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
    // A local caller may ask Core to publish its key, but it may not choose
    // which identity or device the signed publication claims to represent.
    // H-05 Stage F: identity metadata read through the trait boundary.
    request.identity = state
        .identity_signer
        .identity()
        .await
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    request.device_id = state
        .identity_signer
        .device_id()
        .await
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    // device_name is not yet on the IdentitySigner trait — read from
    // the concrete field until the trait grows a metadata accessor.
    request.device_name = state.device.device_name.clone();
    request.exchange_public_key_base64 =
        state
            .identity_signer
            .exchange_public_key_base64()
            .await
            .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    state
        .key_exchange
        .publish(request, &state.device_keys)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

/// Looks up a peer's current signed key-exchange publication. The
/// caller must either be looking up its own identity (the local node's
/// published key) or hold an active, non-revoked Kin grant for the
/// `com.key.read` capability on the target identity. Unauthorized
/// callers get a generic 404 — the error text does not reveal whether
/// the target identity has a publication, so a scanner cannot
/// enumerate keys by trying names.
pub(crate) async fn lookup_key(
    State(state): State<Arc<AppState>>,
    Path(identity): Path<String>,
) -> ApiResult<KeyLookupResponse> {
    let caller_identity = &state.identity.identity;

    // Self-lookups are always allowed — a node may read its own key.
    if identity != *caller_identity {
        let now = now_unix().unwrap_or(0);
        let decision = state
            .kin
            .authorize(&AuthorizationRequest {
                audience_identity: caller_identity,
                audience_device_id: &state.device.device_id.to_string(),
                capability: Capability::ComKeyRead,
                resource_id: &identity,
                at_unix: now,
            })
            .unwrap_or(Decision::Denied(crate::kin::Denial::NoMatchingGrant));

        if !matches!(decision, Decision::Allowed { .. }) {
            return Err(api_error(
                StatusCode::NOT_FOUND,
                "no key publication available for this identity",
            ));
        }
    }

    state.key_exchange.lookup(&identity).map(Json).map_err(|_| {
        api_error(
            StatusCode::NOT_FOUND,
            "no key publication available for this identity",
        )
    })
}

/// Lists key publications. Restricted to the local node's own
/// identity so a local caller can confirm what it has published
/// without exposing every peer's key to any process holding the
/// bearer token.
async fn list_keys(State(state): State<Arc<AppState>>) -> ApiResult<Vec<SignedKeyPublication>> {
    state
        .key_exchange
        .list_for_identity(&state.identity.identity)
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
    let payload = state
        .key_exchange
        .encrypt_for_identity(&request.recipient_identity, &request.plaintext)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    let encrypted_body = serde_json::to_string(&payload).map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not serialize encrypted message: {error}"),
        )
    })?;

    let mesh_peer = state.mesh_peers.resolve(&request.recipient_identity);
    let (via, message_id) = if let Some(peer) = mesh_peer {
        let client = crate::tls::client_for_peer(
            &state.http,
            &peer.address,
            peer.tls_certificate_sha256.as_deref(),
        )
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?;
        let message_id = crate::federation::deliver_to_address_with_content_type(
            &client,
            &peer.address,
            &state.identity.identity,
            &request.recipient_identity,
            &encrypted_body,
            "application/vnd.macksie.e2ee",
            &state.device_keys,
        )
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?;
        ("mesh", message_id)
    } else {
        let federation = state.federation.as_ref().ok_or_else(|| {
            api_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "No nearby peer was found, and federation is not configured on this Core",
            )
        })?;
        let Some((address, _public_key, certificate_sha256)) = federation
            .resolve_transport(&request.recipient_identity)
            .await
            .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?
        else {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                format!(
                    "{} is not registered with the Directory",
                    request.recipient_identity
                ),
            ));
        };
        let client =
            crate::tls::client_for_peer(&state.http, &address, certificate_sha256.as_deref())
                .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?;
        let message_id = crate::federation::deliver_to_address_with_content_type(
            &client,
            &address,
            &state.identity.identity,
            &request.recipient_identity,
            &encrypted_body,
            "application/vnd.macksie.e2ee",
            &state.device_keys,
        )
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?;
        ("directory", message_id)
    };

    let local_message_id = uuid::Uuid::parse_str(&message_id).map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Federation returned an invalid message ID: {error}"),
        )
    })?;
    state
        .messages
        .store_unsigned(
            local_message_id,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            &encrypted_body,
            "application/vnd.macksie.e2ee",
        )
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    Ok(Json(ComSendResponse {
        message_id,
        encrypted_payload: payload,
        delivered: true,
        via: via.to_string(),
    }))
}

// ===== Pairing handlers =====

pub(crate) async fn get_pairing_info(State(state): State<Arc<AppState>>) -> ApiResult<PairingInfo> {
    let session_active = state.pairing.has_active_session().unwrap_or(false);

    if session_active {
        let public_key = state
            .signing_public_key()
            .await
            .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        Ok(Json(PairingInfo {
            protocol_version: 1,
            identity: state.identity.identity.clone(),
            display_name: state.identity.display_name.clone(),
            device_id: state.device.device_id.to_string(),
            device_name: state.device.device_name.clone(),
            device_type: state.device.device_type.clone(),
            public_key,
        }))
    } else {
        Ok(Json(PairingInfo {
            protocol_version: 1,
            identity: String::new(),
            display_name: String::new(),
            device_id: String::new(),
            device_name: String::new(),
            device_type: String::new(),
            public_key: String::new(),
        }))
    }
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

    let sender_public_key = match resolve_sender_key(&state, &message.from_identity).await {
        Ok(Some(key)) => key,
        Ok(None) => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                format!("{} is not a known identity", message.from_identity),
            ));
        }
        Err(error) => return Err(error),
    };

    verify_federated_message(&message, &sender_public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    // Sanctuary contact policy: reject messages from unknown senders when
    // the local identity's contact policy is ApprovedOnly or AllowList.
    if !state
        .sanctuary
        .can_receive_from(&state.identity.identity, &message.from_identity)
    {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Contact policy does not permit messages from this sender",
        ));
    }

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

/// Whose key must a federated message verify against? The Directory is
/// authoritative whenever it can name the sender. But two Cores on one
/// LAN with no internet have no Directory to ask — and they do not need
/// one: a nearby node's announcement is signed by the identity it names
/// and binds that identity to its key (see `mesh`), and the send side of
/// this protocol already trusts the mesh table to find a peer and key
/// its delivery. The receive side accepts the same evidence. Refusals
/// are unchanged: an unknown sender is refused exactly as before, and
/// when neither the Directory nor a nearby peer can name them, a
/// Directory failure (or its absence) is reported as it always was.
async fn resolve_sender_key(state: &AppState, identity: &str) -> Result<Option<String>, ApiError> {
    if let Some(federation) = &state.federation {
        match federation.resolve(identity).await {
            Ok(Some((_address, key))) => return Ok(Some(key)),
            Ok(None) => {}
            Err(error) => {
                if let Some(peer) = state.mesh_peers.resolve(identity) {
                    return Ok(Some(peer.public_key));
                }
                return Err(api_error(StatusCode::BAD_GATEWAY, error));
            }
        }
    }
    if let Some(peer) = state.mesh_peers.resolve(identity) {
        return Ok(Some(peer.public_key));
    }
    if state.federation.is_none() {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Federation is not configured on this Core",
        ));
    }
    Ok(None)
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
        let client = crate::tls::client_for_peer(
            &state.http,
            &peer.address,
            peer.tls_certificate_sha256.as_deref(),
        )
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?;
        crate::federation::deliver_to_address(
            &client,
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
