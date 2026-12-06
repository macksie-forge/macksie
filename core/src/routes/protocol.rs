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
/// and protocol info. Topology discovery stays local because its peer and
/// sibling addresses are private operational state, not a public LAN graph.
pub fn router(state: Arc<AppState>) -> Router {
    protocol_routes()
        .route("/api/v1/protocol/discover", post(post_protocol_discover))
        .with_state(state)
}

pub fn lan_router(state: Arc<AppState>) -> Router {
    protocol_routes().with_state(state)
}

fn protocol_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/v1/protocol/announce", get(get_protocol_announce))
        .route("/api/v1/protocol/reconcile", post(post_protocol_reconcile))
        .route("/api/v1/protocol/relay", post(post_protocol_relay))
        .route("/api/v1/protocol/info", get(get_protocol_info))
}

/// Canonical Ward order and the readiness this Core can honestly advertise.
/// `Progress` means an implemented foundation exists, but the complete Ward
/// workflow is not yet a production-ready capability. A route shell alone is
/// not enough to move a Ward out of `Foretold`.
fn ward_capabilities() -> Vec<WardCapability> {
    [
        ("manor", WardStatus::Progress),
        ("plaza", WardStatus::Progress),
        ("herald", WardStatus::Progress),
        ("portrait", WardStatus::Progress),
        ("court", WardStatus::Progress),
        ("vault", WardStatus::Progress),
        ("sanctuary", WardStatus::Progress),
        ("beacon", WardStatus::Progress),
        ("harp", WardStatus::Progress),
        ("ivy", WardStatus::Progress),
        ("treasury", WardStatus::Progress),
        ("patronage", WardStatus::Progress),
        ("faire", WardStatus::Foretold),
        ("guild", WardStatus::Progress),
        ("melee", WardStatus::Progress),
        ("sentinel", WardStatus::Progress),
        ("chronicle", WardStatus::Progress),
        // Git hosting is a separate service, not an installed extension or
        // package catalog. This node has no Forge extension runtime yet.
        ("forge", WardStatus::Foretold),
    ]
    .into_iter()
    .map(|(ward, status)| WardCapability {
        ward: ward.to_string(),
        status,
    })
    .collect()
}

/// Builds this node's current capability manifest by inspecting which
/// stores are live and what Wards are operational. This is the node's
/// "passport" — what it advertises to the network.
fn build_node_manifest(state: &AppState) -> Result<NodeManifest, String> {
    let storage_used = state
        .files
        .list()
        .map(|files| files.iter().map(|f| f.size_bytes).sum::<u64>())
        .unwrap_or(0);

    Ok(NodeManifest {
        display_name: state.identity.display_name.clone(),
        node_name: state.identity.node_name.clone(),
        address: state.network.lan_url.clone(),
        capabilities: ward_capabilities(),
        relay: state.federation.is_some(),
        storage_quota_bytes: None,
        storage_used_bytes: Some(storage_used),
        uptime_seconds: None,
        // §3: the signed info gains the storage-holder reading
        // — this node's own name is the member its shelves
        // speak for in the lab shape (backup_member_name's
        // fallback is the node identity; the market store's
        // offers key on the member name, and a node with no
        // standing offer advertises a market shelf of zero).
        storage_holder: {
            // The member this node's shelves speak for: the
            // backup config's member name when set, else the
            // node's display name (member_backup's own
            // fallback shape).
            let member = state
                .market
                .state_dir()
                .and_then(|dir| crate::config::load_core_config(Some(&dir)).ok())
                .and_then(|config| config.backup_member_name)
                .unwrap_or_else(|| state.identity.display_name.to_lowercase());
            crate::market::storage_holder_info(&state.market, &member).ok()
        },
        // §3, Slice C1: the compute advertisement, read from
        // the same member's standing offer and the runner's
        // heartbeat on this node.
        compute: {
            let member = state
                .market
                .state_dir()
                .and_then(|dir| crate::config::load_core_config(Some(&dir)).ok())
                .and_then(|config| config.backup_member_name)
                .unwrap_or_else(|| state.identity.display_name.to_lowercase());
            Some(crate::market::compute_info(&state.market, &member))
        },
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

#[cfg(test)]
mod tests {
    use super::ward_capabilities;
    use crate::protocol::WardStatus;
    use std::collections::HashSet;

    #[test]
    fn capabilities_are_the_eighteen_canonical_wards_in_order() {
        let capabilities = ward_capabilities();
        let names: Vec<_> = capabilities.iter().map(|item| item.ward.as_str()).collect();

        assert_eq!(
            names,
            [
                "manor",
                "plaza",
                "herald",
                "portrait",
                "court",
                "vault",
                "sanctuary",
                "beacon",
                "harp",
                "ivy",
                "treasury",
                "patronage",
                "faire",
                "guild",
                "melee",
                "sentinel",
                "chronicle",
                "forge",
            ]
        );
        assert_eq!(names.iter().copied().collect::<HashSet<_>>().len(), 18);
        assert_eq!(capabilities[0].status, WardStatus::Progress);
        assert_eq!(capabilities[1].status, WardStatus::Progress);
        assert_eq!(capabilities[9].status, WardStatus::Progress);
        assert_eq!(capabilities[10].status, WardStatus::Progress);
        assert_eq!(capabilities[17].status, WardStatus::Foretold);
    }
}
