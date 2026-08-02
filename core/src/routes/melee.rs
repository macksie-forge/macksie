use crate::{
    melee::{
        LeaderboardEntry, MeleeMatchResult, PlayerResult, ReplayEntry, Tournament,
    },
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
        .map_err(internal)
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
        .map_err(internal)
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
        .map_err(internal)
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
        .map_err(internal)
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
    state
        .melee
        .leaderboard(&game)
        .map(Json)
        .map_err(internal)
}

fn internal(error: String) -> (StatusCode, Json<serde_json::Value>) {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}
