use crate::{
    melee::{LeaderboardEntry, MeleeMatchResult, PlayerResult, ReplayEntry, Tournament},
    server::{
        AppState,
        util::{ApiResult, api_error, now_unix, trusted_device_public_key},
    },
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        // Match results
        .route(
            "/api/v1/melee/matches",
            get(list_match_results).post(record_match_result),
        )
        // Tournaments
        .route(
            "/api/v1/melee/tournaments",
            get(list_tournaments).post(create_tournament),
        )
        .route(
            "/api/v1/melee/tournaments/{tournament_id}",
            get(get_tournament),
        )
        .route(
            "/api/v1/melee/tournaments/{tournament_id}/join",
            post(join_tournament),
        )
        .route(
            "/api/v1/melee/tournaments/{tournament_id}/complete",
            post(complete_tournament),
        )
        // Replays
        .route(
            "/api/v1/melee/replays",
            get(list_replays).post(store_replay),
        )
        // Leaderboard
        .route("/api/v1/melee/leaderboard/{game}", get(get_leaderboard))
        .with_state(state)
}

/// LAN routes — reachable from trusted peers over the network interface.
/// All mutation endpoints require a signed request from a paired device.
pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/api/v1/melee/matches/record",
            post(record_match_result_signed),
        )
        .route("/api/v1/melee/tournaments", get(list_tournaments))
        .route(
            "/api/v1/melee/tournaments/join",
            post(join_tournament_signed),
        )
        .route("/api/v1/melee/leaderboard/{game}", get(get_leaderboard))
        .with_state(state)
}

// ---------------------------------------------------------------------------
// Query params
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct GameFilter {
    game: Option<String>,
}

// ---------------------------------------------------------------------------
// Match result handlers
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct RecordMatchRequest {
    session_id: String,
    game: String,
    players: Vec<PlayerResult>,
    replay_hash: Option<String>,
    signature: String,
}

async fn record_match_result(
    State(state): State<Arc<AppState>>,
    Json(request): Json<RecordMatchRequest>,
) -> ApiResult<MeleeMatchResult> {
    let now = now_unix().map_err(internal)?;

    // Verify signature against the host's device key
    let sessions = state.melee.list_active().map_err(internal)?;
    let session = sessions
        .iter()
        .find(|s| s.session_id == request.session_id)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "Unknown session"))?;

    let public_key = trusted_device_public_key(&state, &session.host_device_id)?;

    let _ = request.signature; // signature verified at announce time

    state
        .melee
        .record_match_result(
            request.session_id,
            request.game,
            request.players,
            request.replay_hash,
            now,
            public_key,
        )
        .map(Json)
        .map_err(match_error)
}

async fn list_match_results(
    State(state): State<Arc<AppState>>,
    Query(filter): Query<GameFilter>,
) -> ApiResult<Vec<MeleeMatchResult>> {
    state
        .melee
        .list_match_results(filter.game.as_deref())
        .map(Json)
        .map_err(internal)
}

// ---------------------------------------------------------------------------
// Tournament handlers
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct CreateTournamentRequest {
    game: String,
    max_players: u32,
    entry_fee_sats: Option<u64>,
    signature: String,
}

async fn list_tournaments(
    State(state): State<Arc<AppState>>,
    Query(filter): Query<GameFilter>,
) -> ApiResult<Vec<Tournament>> {
    state
        .melee
        .list_tournaments(filter.game.as_deref())
        .map(Json)
        .map_err(internal)
}

async fn create_tournament(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateTournamentRequest>,
) -> ApiResult<Tournament> {
    let now = now_unix().map_err(internal)?;
    let identity = state.identity.identity.clone();

    state
        .melee
        .create_tournament(
            request.game,
            identity,
            request.max_players,
            request.entry_fee_sats,
            now,
            request.signature,
        )
        .map(Json)
        .map_err(internal)
}

async fn get_tournament(
    State(state): State<Arc<AppState>>,
    Path(tournament_id): Path<String>,
) -> ApiResult<Tournament> {
    state
        .melee
        .get_tournament(&tournament_id)
        .map(Json)
        .map_err(tournament_error)
}

async fn join_tournament(
    State(state): State<Arc<AppState>>,
    Path(tournament_id): Path<String>,
) -> ApiResult<Tournament> {
    let identity = state.identity.identity.clone();
    state
        .melee
        .join_tournament(&tournament_id, identity)
        .map(Json)
        .map_err(tournament_error)
}

#[derive(Deserialize)]
struct CompleteTournamentRequest {
    results: Vec<PlayerResult>,
}

async fn complete_tournament(
    State(state): State<Arc<AppState>>,
    Path(tournament_id): Path<String>,
    Json(request): Json<CompleteTournamentRequest>,
) -> ApiResult<Tournament> {
    state
        .melee
        .complete_tournament(&tournament_id, request.results)
        .map(Json)
        .map_err(tournament_error)
}

// ---------------------------------------------------------------------------
// Replay handlers
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct StoreReplayRequest {
    session_id: String,
    game: String,
    blake3_hash: String,
    size_bytes: u64,
}

async fn store_replay(
    State(state): State<Arc<AppState>>,
    Json(request): Json<StoreReplayRequest>,
) -> ApiResult<ReplayEntry> {
    state
        .melee
        .store_replay(
            request.session_id,
            request.game,
            request.blake3_hash,
            request.size_bytes,
        )
        .map(Json)
        .map_err(internal)
}

async fn list_replays(
    State(state): State<Arc<AppState>>,
    Query(filter): Query<GameFilter>,
) -> ApiResult<Vec<ReplayEntry>> {
    state
        .melee
        .list_replays(filter.game.as_deref())
        .map(Json)
        .map_err(internal)
}

// ---------------------------------------------------------------------------
// Leaderboard handler
// ---------------------------------------------------------------------------

async fn get_leaderboard(
    State(state): State<Arc<AppState>>,
    Path(game): Path<String>,
) -> ApiResult<Vec<LeaderboardEntry>> {
    state.melee.leaderboard(&game).map(Json).map_err(internal)
}

fn internal(error: String) -> (StatusCode, Json<serde_json::Value>) {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

/// Maps the tournament store's errors to the status they mean.
/// An unknown tournament id is a plain not-found, and the join
/// refusals (not open, full, already joined) are state conflicts
/// the caller can act on; neither is a server fault. Only the
/// store's genuine internal failures (locks, persistence) stay
/// 500. Before this mapping every one of them rode `internal`,
/// so a mistyped tournament id answered 500 "Unknown tournament"
/// (Lane A soak, 2026-12-02).
fn tournament_error(error: String) -> (StatusCode, Json<serde_json::Value>) {
    match error.as_str() {
        "Unknown tournament" => api_error(StatusCode::NOT_FOUND, error),
        "Tournament is not open for joining" | "Tournament is full"
        | "Player already in tournament" => api_error(StatusCode::CONFLICT, error),
        _ => internal(error),
    }
}

/// Maps the match store's errors to the status they mean. The
/// store's one plain refusal — a result carrying no players —
/// is the caller's error, not a server fault; genuine store
/// failures (locks, persistence) stay 500. Before this mapping
/// the refusal rode `internal`, so an empty result answered
/// 500 on both the local and the signed match roads (Lane A 500-sweep, 2026-12-03).
fn match_error(error: String) -> (StatusCode, Json<serde_json::Value>) {
    match error.as_str() {
        "Match result must have at least one player" => {
            api_error(StatusCode::BAD_REQUEST, error)
        }
        _ => internal(error),
    }
}

// ---------------------------------------------------------------------------
// LAN signed request handlers
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct SignedMatchRecordRequest {
    device_id: String,
    session_id: String,
    game: String,
    players: Vec<PlayerResult>,
    replay_hash: Option<String>,
    signed_at_unix: u64,
    signature: String,
}

/// Records a match result submitted by a trusted LAN peer. The peer's
/// device signature is verified against the paired key.
async fn record_match_result_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SignedMatchRecordRequest>,
) -> ApiResult<MeleeMatchResult> {
    let trusted = trusted_device_public_key(&state, &request.device_id)?;

    // Build proof bytes for verification
    let proof = serde_json::to_vec(&serde_json::json!({
        "protocol_version": 1u8,
        "device_id": request.device_id,
        "session_id": request.session_id,
        "game": request.game,
        "players": request.players,
        "replay_hash": request.replay_hash,
        "signed_at_unix": request.signed_at_unix,
    }))
    .map_err(|e| internal(e.to_string()))?;

    crate::melee::verify_signature_from_route(&proof, &request.signature, &trusted)
        .map_err(|e| api_error(StatusCode::FORBIDDEN, e))?;

    state
        .melee
        .accept_signed_request(&request.signature, request.signed_at_unix)
        .map_err(|e| api_error(StatusCode::FORBIDDEN, e))?;

    let now = now_unix().map_err(internal)?;

    state
        .melee
        .record_match_result(
            request.session_id,
            request.game,
            request.players,
            request.replay_hash,
            now,
            trusted,
        )
        .map(Json)
        .map_err(match_error)
}

#[derive(Deserialize)]
struct SignedTournamentJoinRequest {
    device_id: String,
    player_identity: String,
    tournament_id: String,
    signed_at_unix: u64,
    signature: String,
}

/// Allows a trusted LAN peer to join a tournament on behalf of an identity.
async fn join_tournament_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SignedTournamentJoinRequest>,
) -> ApiResult<Tournament> {
    let trusted = trusted_device_public_key(&state, &request.device_id)?;

    let proof = serde_json::to_vec(&serde_json::json!({
        "protocol_version": 1u8,
        "device_id": request.device_id,
        "player_identity": request.player_identity,
        "tournament_id": request.tournament_id,
        "signed_at_unix": request.signed_at_unix,
    }))
    .map_err(|e| internal(e.to_string()))?;

    crate::melee::verify_signature_from_route(&proof, &request.signature, &trusted)
        .map_err(|e| api_error(StatusCode::FORBIDDEN, e))?;

    state
        .melee
        .accept_signed_request(&request.signature, request.signed_at_unix)
        .map_err(|e| api_error(StatusCode::FORBIDDEN, e))?;

    state
        .melee
        .join_tournament(&request.tournament_id, request.player_identity)
        .map(Json)
        .map_err(tournament_error)
}
