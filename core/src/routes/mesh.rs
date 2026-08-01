use crate::server::AppState;
use crate::{
    melee::{AnnounceSessionRequest, ListSessionsRequest, MeleeSession},
    mesh::MeshPeer,
    server::util::{ApiResult, api_error, unix_now_or},
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use std::sync::Arc;

/// Mesh routes: the UDP-discovered peer table, netplay (Melee) sessions,
/// and the shared envelope-processing core that both the HTTP relay and the
/// real UDP relay listener funnel through.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/mesh/peers", get(get_mesh_peers))
        .route(
            "/api/v1/melee/sessions",
            get(list_melee_sessions_local).post(announce_melee_session_local),
        )
        .with_state(state)
}

pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/mesh/peers", get(get_mesh_peers))
        .route(
            "/api/v1/melee/sessions/announce",
            post(announce_melee_session_signed),
        )
        .route(
            "/api/v1/melee/sessions/list",
            post(list_melee_sessions_signed),
        )
        .with_state(state)
}

async fn get_mesh_peers(State(state): State<Arc<AppState>>) -> Json<Vec<MeshPeer>> {
    Json(state.mesh_peers.snapshot())
}

#[derive(Deserialize)]
struct LocalMeleeAnnounce {
    game_title: String,
    netplay_address: String,
    #[serde(default)]
    announced_at_unix: u64,
}

/// Announces this Core's own netplay session from the local dashboard — no
/// signature needed, same local-machine trust basis as `upload_file_local`.
/// Stored under this Core's own device ID.
async fn announce_melee_session_local(
    State(state): State<Arc<AppState>>,
    Json(request): Json<LocalMeleeAnnounce>,
) -> ApiResult<MeleeSession> {
    state
        .melee
        .announce(
            state.device.device_id.to_string(),
            request.game_title,
            request.netplay_address,
            unix_now_or(request.announced_at_unix),
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn list_melee_sessions_local(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<MeleeSession>> {
    state
        .melee
        .list_active()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// A trusted device of this identity, reached over the LAN, announcing (or
/// refreshing) the netplay session it's hosting — see `list_files_signed`
/// for why a signature is required here but not on the local routes.
async fn announce_melee_session_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<AnnounceSessionRequest>,
) -> ApiResult<MeleeSession> {
    let trusted = crate::server::util::trusted_device_public_key(&state, &request.device_id)?;

    request
        .verify(&trusted)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    state
        .melee
        .accept_signed_request(&request.signature, request.announced_at_unix)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    state
        .melee
        .announce(
            request.device_id,
            request.game_title,
            request.netplay_address,
            request.announced_at_unix,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn list_melee_sessions_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ListSessionsRequest>,
) -> ApiResult<Vec<MeleeSession>> {
    let trusted = crate::server::util::trusted_device_public_key(&state, &request.device_id)?;

    request
        .verify(&trusted)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    state
        .melee
        .accept_signed_request(&request.signature, request.requested_at_unix)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    state
        .melee
        .list_active()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// Outcome of processing a Relay envelope, shared by the HTTP endpoint and
/// the real UDP mesh relay path (see [`spawn_mesh_relay`]) — both transports
/// funnel into [`process_relay_envelope`] so relay/loop/TTL logic lives in
/// exactly one place regardless of which wire it arrived on.
pub(crate) enum RelayOutcome {
    Delivered,
    Forwarded(Vec<String>),
}

/// Verifies the relay, checks for loops, decrements TTL, and floods to
/// every currently known mesh peer — not just the first one seen.
///
/// Real bug fixed here (2026-07-31): this previously only ever tried
/// `peers.first()`, so relay silently died any time that one arbitrary
/// peer wasn't actually on the path to the recipient — with no retry
/// against any other known peer. It also built the forwarding URL as
/// `format!("http://{}/...", peer.address)`, but `peer.address` already
/// includes its own `http://` scheme (see `mesh.rs`'s own test), so the
/// request always went to a malformed double-scheme URL and never had a
/// chance of succeeding even against that first peer. Flooding to every
/// known peer is also what actually makes this "mesh relay" rather than
/// "relay if we happen to be lucky" — the envelope's own TTL and
/// loop-detection (`trace`) already exist specifically to make flooding
/// safe, they just weren't being used for anything before this.
///
/// Real gap closed here (2026-07-31): forwarding used to always go over
/// HTTP even though every candidate in `peers` came from `mesh_peers`, the
/// UDP-discovered peer table — so "mesh relay" never actually touched the
/// mesh. Each peer is now tried over real UDP first
/// (`mesh::send_envelope_via_mesh`, straight to their `MESH_RELAY_PORT`),
/// falling back to HTTP only if the mesh send itself errors (peer address
/// didn't parse, or the envelope was too large for a datagram).
pub(crate) async fn process_relay_envelope(
    state: &Arc<AppState>,
    envelope: crate::protocol::MacksieEnvelope,
) -> Result<RelayOutcome, String> {
    if envelope.message_type != crate::protocol::MessageType::Relay {
        return Err("Expected Relay message type".to_string());
    }

    // Check if the inner message is for us
    if envelope.is_delivered_to(&state.identity.identity) {
        return Ok(RelayOutcome::Delivered);
    }

    let peers = state.mesh_peers.snapshot();
    if peers.is_empty() {
        return Err("No route to recipient".to_string());
    }

    let next_hops: Vec<String> = peers.iter().map(|p| p.device_id.clone()).collect();
    let my_identity = state.identity.identity.clone();
    let my_device_id = state.device.device_id.to_string();
    let mut forwarded_to = Vec::new();

    for peer in &peers {
        // build_relay wraps `envelope` in a new outer envelope signed by
        // this node, rather than mutating and re-sending it under the
        // original signature — see build_relay's own doc comment for why
        // that's the only sound option once we're not the original signer.
        let relayed = match crate::protocol::build_relay(
            &my_identity,
            &my_device_id,
            &envelope,
            next_hops.clone(),
            &state.device_keys,
        ) {
            Ok(relayed) => relayed,
            // TTL exhausted or we're already in the trace — true for every
            // peer this round, no point trying the rest.
            Err(_) => break,
        };

        let sent_over_mesh = crate::mesh::send_envelope_via_mesh(peer, &relayed)
            .await
            .is_ok();

        let sent = sent_over_mesh
            || state
                .http
                .post(format!("{}/api/v1/protocol/relay", peer.address))
                .timeout(std::time::Duration::from_secs(3))
                .json(&relayed)
                .send()
                .await
                .is_ok();

        if sent {
            forwarded_to.push(peer.device_id.clone());
        }
    }

    if forwarded_to.is_empty() {
        return Err("Could not reach any mesh peer to relay through".to_string());
    }

    Ok(RelayOutcome::Forwarded(forwarded_to))
}

/// Spawns the real UDP mesh relay path: binds `MESH_RELAY_PORT` via
/// `mesh::spawn_mesh_relay_listener` and, for every envelope it decodes,
/// runs the exact same [`process_relay_envelope`] logic the HTTP endpoint
/// uses — envelopes addressed to us are simply consumed (there's no HTTP
/// caller to answer with a "delivered" status here), and everything else
/// continues its journey through the mesh/HTTP fallback chain.
pub(crate) fn spawn_mesh_relay(state: Arc<AppState>) {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    crate::mesh::spawn_mesh_relay_listener(tx);

    tokio::spawn(async move {
        while let Some(envelope) = rx.recv().await {
            if let Err(error) = process_relay_envelope(&state, envelope).await {
                eprintln!("Mesh relay processing failed: {error}");
            }
        }
    });
}
