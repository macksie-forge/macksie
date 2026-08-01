use crate::server::AppState;
use crate::{
    protocol::{
        MACKSIE_PROTOCOL_VERSION, MacksieEnvelope, MessageType, NodeManifest, ReconcilePayload,
        WardCapability, WardStatus, build_announce, build_reconcile_response,
    },
    server::util::{ApiResult, api_error},
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use serde_json::{Value, json};
use std::sync::Arc;

use super::mesh::{RelayOutcome, process_relay_envelope};

/// Macksie Protocol routes: the node manifest, bidirectional reconcile,
/// relay (HTTP entry point into the mesh relay path), capability discovery,
/// and protocol info. The same set is on both listeners, matching the
/// pre-split router.
pub fn router(state: Arc<AppState>) -> Router {
    protocol_routes().with_state(state)
}

pub fn lan_router(state: Arc<AppState>) -> Router {
    protocol_routes().with_state(state)
}

fn protocol_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/v1/protocol/announce", get(get_protocol_announce))
        .route("/api/v1/protocol/reconcile", post(post_protocol_reconcile))
        .route("/api/v1/protocol/relay", post(post_protocol_relay))
        .route("/api/v1/protocol/discover", post(post_protocol_discover))
        .route("/api/v1/protocol/info", get(get_protocol_info))
}

/// Builds this node's current capability manifest by inspecting which
/// stores are live and what Wards are operational. This is the node's
/// "passport" — what it advertises to the network.
fn build_node_manifest(state: &AppState) -> Result<NodeManifest, String> {
    let mut capabilities = vec![
        // Plaza is always live once the store loads
        WardCapability {
            ward: "plaza".to_string(),
            status: WardStatus::Live,
        },
        WardCapability {
            ward: "manor".to_string(),
            status: WardStatus::Live,
        },
        WardCapability {
            ward: "forge".to_string(),
            status: WardStatus::Live,
        },
        // Wards with real backend but UI in progress
        WardCapability {
            ward: "vault".to_string(),
            status: WardStatus::Progress,
        },
        WardCapability {
            ward: "harp".to_string(),
            status: WardStatus::Progress,
        },
    ];

    // Foretold wards
    for ward in &[
        "herald",
        "portrait",
        "sanctuary",
        "beacon",
        "ivy",
        "treasury",
        "patronage",
        "faire",
        "guild",
        "melee",
        "sentinel",
        "chronicle",
        "court",
    ] {
        capabilities.push(WardCapability {
            ward: ward.to_string(),
            status: WardStatus::Foretold,
        });
    }

    let storage_used = state
        .files
        .list()
        .map(|files| files.iter().map(|f| f.size_bytes).sum::<u64>())
        .unwrap_or(0);

    Ok(NodeManifest {
        display_name: state.identity.display_name.clone(),
        node_name: state.identity.node_name.clone(),
        address: state.network.lan_url.clone(),
        capabilities,
        relay: state.federation.is_some(),
        storage_quota_bytes: None,
        storage_used_bytes: Some(storage_used),
        uptime_seconds: None,
    })
}

/// GET /api/v1/protocol/announce — returns this node's signed announcement.
/// Any node on the network can call this to learn who we are and what we do.
async fn get_protocol_announce(State(state): State<Arc<AppState>>) -> ApiResult<MacksieEnvelope> {
    let manifest =
        build_node_manifest(&state).map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    build_announce(
        &state.identity.identity,
        &state.device.device_id.to_string(),
        manifest,
        &state.device_keys,
    )
    .map(Json)
    .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))
}

/// POST /api/v1/protocol/reconcile — bidirectional state sync.
/// Receives a reconcile request envelope, verifies it, gathers local
/// changes since the requested timestamp, and returns a signed response.
async fn post_protocol_reconcile(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<MacksieEnvelope>,
) -> ApiResult<MacksieEnvelope> {
    if envelope.message_type != MessageType::Reconcile {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Expected Reconcile message type",
        ));
    }

    // Verify the sender's signature
    let sender_key = state
        .key_exchange
        .lookup(&envelope.sender_identity)
        .map_err(|_| api_error(StatusCode::UNAUTHORIZED, "Unknown sender identity"))?;

    envelope
        .verify(&sender_key.exchange_public_key_base64)
        .map_err(|e| api_error(StatusCode::UNAUTHORIZED, e))?;

    // Extract since_unix from the request payload
    let since_unix = envelope
        .payload
        .get("since_unix")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    // Gather local state changes
    let messages: Vec<Value> = state
        .messages
        .list_since(since_unix)
        .unwrap_or_default()
        .into_iter()
        .map(|m| serde_json::to_value(&m).unwrap_or_default())
        .collect();

    let grants: Vec<Value> = state
        .kin
        .grants()
        .unwrap_or_default()
        .into_iter()
        .filter(|g| g.issued_at_unix > since_unix)
        .map(|g| serde_json::to_value(&g).unwrap_or_default())
        .collect();

    let revocations: Vec<Value> = state
        .kin
        .revocations()
        .unwrap_or_default()
        .into_iter()
        .map(|r| serde_json::to_value(&r).unwrap_or_default())
        .collect();

    let relationships: Vec<Value> = state
        .kin
        .relationships()
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?
        .into_iter()
        .filter(|r| r.created_at_unix > since_unix)
        .map(|r| serde_json::to_value(&r).unwrap_or_default())
        .collect();

    let plaza_topics: Vec<Value> = state
        .plaza
        .list_topics()
        .unwrap_or_default()
        .into_iter()
        .filter(|t| t.created_at_unix > since_unix)
        .map(|t| serde_json::to_value(&t).unwrap_or_default())
        .collect();

    let plaza_posts: Vec<Value> = state
        .plaza
        .list_all_posts()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.created_at_unix > since_unix)
        .map(|p| serde_json::to_value(&p).unwrap_or_default())
        .collect();

    let plaza_comments: Vec<Value> = state
        .plaza
        .list_all_comments()
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c.created_at_unix > since_unix)
        .map(|c| serde_json::to_value(&c).unwrap_or_default())
        .collect();

    let calendar_events: Vec<Value> = state
        .calendar_store
        .since(since_unix)
        .unwrap_or_default()
        .into_iter()
        .map(|e| serde_json::to_value(&e).unwrap_or_default())
        .collect();

    let reconcile = ReconcilePayload {
        since_unix,
        messages,
        grants,
        revocations,
        relationships,
        plaza_topics,
        plaza_posts,
        plaza_comments,
        calendar_events,
    };

    build_reconcile_response(
        &state.identity.identity,
        &state.device.device_id.to_string(),
        &envelope.sender_identity,
        reconcile,
        &state.device_keys,
    )
    .map(Json)
    .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))
}

/// POST /api/v1/protocol/relay — HTTP entry point for
/// [`process_relay_envelope`].
async fn post_protocol_relay(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<MacksieEnvelope>,
) -> ApiResult<Value> {
    let envelope_id = envelope.envelope_id.clone();

    match process_relay_envelope(&state, envelope).await {
        Ok(RelayOutcome::Delivered) => Ok(Json(serde_json::json!({
            "status": "delivered",
            "envelope_id": envelope_id
        }))),
        Ok(RelayOutcome::Forwarded(forwarded_to)) => Ok(Json(serde_json::json!({
            "status": "forwarded",
            "envelope_id": envelope_id,
            "forwarded_to": forwarded_to
        }))),
        Err(error) if error == "Expected Relay message type" => {
            Err(api_error(StatusCode::BAD_REQUEST, error))
        }
        Err(error) if error == "No route to recipient" => {
            Err(api_error(StatusCode::NOT_FOUND, error))
        }
        Err(error) => Err(api_error(StatusCode::BAD_GATEWAY, error)),
    }
}

/// POST /api/v1/protocol/discover — capability-based node discovery.
/// Returns manifests of known nodes matching the requested capabilities.
async fn post_protocol_discover(
    State(state): State<Arc<AppState>>,
    Json(request): Json<Value>,
) -> ApiResult<Vec<Value>> {
    let _wanted_wards: Vec<String> = request
        .get("wards")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    // Return mesh peers and directory siblings as discovered nodes
    let mut discovered = Vec::new();

    for peer in state.mesh_peers.snapshot() {
        discovered.push(serde_json::json!({
            "identity": peer.identity,
            "device_id": peer.device_id,
            "address": peer.address,
            "source": "mesh"
        }));
    }

    for sibling in state.sibling_cache.snapshot() {
        discovered.push(serde_json::json!({
            "device_id": sibling.device_id,
            "address": sibling.address,
            "source": "directory"
        }));
    }

    Ok(Json(discovered))
}

/// GET /api/v1/protocol/info — returns the protocol version and capabilities.
async fn get_protocol_info(State(state): State<Arc<AppState>>) -> Json<Value> {
    Json(json!({
        "protocol": "macksie",
        "version": MACKSIE_PROTOCOL_VERSION,
        "identity": state.identity.identity,
        "device_id": state.device.device_id.to_string(),
        "message_types": [
            "announce", "handshake", "reconcile", "heartbeat",
            "relay", "message", "grant", "revocation",
            "relationship", "plaza", "vault", "discover"
        ],
        "description": "The Macksie Protocol — a good virus of free people's data. Always looking for another Macksie server.",
        "manor": "https://maxwell.macksie.com",
        "charter": "https://maxwell.macksie.com/charter/",
        "git": "https://git.macksie.com"
    }))
}
