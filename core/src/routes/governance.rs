use crate::server::AppState;
use crate::{
    governance::{
        AppealReviewRequest, BallotResult, BlockAction, BlockCountResponse, CastVoteRequest,
        CreateBallotRequest, CreateBlockRequest, CreateCharterRequest, CreateModerationRequest,
        ModerationEvent, RoomCharter, SignedAppeal, SignedBallot, SignedBlockEvent, SignedVote,
        SubmitAppealRequest,
    },
    server::util::{ApiResult, api_error},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use std::sync::Arc;

/// Governance routes: ballots, votes, blocks, charters, moderation, and
/// appeals. Local-only — governance is a court on this node, not something
/// the LAN listener answers.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/api/v1/governance/ballots",
            get(list_ballots).post(create_ballot),
        )
        .route("/api/v1/governance/votes", post(cast_vote))
        .route(
            "/api/v1/governance/ballots/{ballot_id}/result",
            get(get_ballot_result),
        )
        .route("/api/v1/governance/blocks", post(create_block_event))
        .route(
            "/api/v1/governance/blocks/{identity}/count",
            get(get_block_count),
        )
        .route(
            "/api/v1/governance/charters",
            get(list_charters).post(create_charter),
        )
        .route("/api/v1/governance/charters/{charter_id}", get(get_charter))
        .route(
            "/api/v1/governance/moderation",
            get(list_moderation).post(create_moderation_event),
        )
        .route(
            "/api/v1/governance/moderation/{identity}",
            get(get_moderation_for_identity),
        )
        .route(
            "/api/v1/governance/appeals",
            get(list_appeals).post(submit_appeal),
        )
        .route("/api/v1/governance/appeals/{appeal_id}", get(get_appeal))
        .route(
            "/api/v1/governance/appeals/{appeal_id}/review",
            post(review_appeal),
        )
        .with_state(state)
}

async fn list_ballots(State(state): State<Arc<AppState>>) -> ApiResult<Vec<SignedBallot>> {
    state
        .governance
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn create_ballot(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateBallotRequest>,
) -> ApiResult<SignedBallot> {
    state
        .governance
        .create(
            request,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn cast_vote(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CastVoteRequest>,
) -> ApiResult<SignedVote> {
    state
        .governance
        .cast(
            request,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            &state.device_keys,
        )
        .map(Json)
        .map_err(vote_error)
}

async fn get_ballot_result(
    State(state): State<Arc<AppState>>,
    Path(ballot_id): Path<String>,
) -> ApiResult<BallotResult> {
    state
        .governance
        .result(&ballot_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

// ===== Block handlers =====

async fn create_block_event(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateBlockRequest>,
) -> ApiResult<SignedBlockEvent> {
    let result = match request.action {
        BlockAction::Block => state.blocks.block(
            &request.blocked_identity,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            &state.device_keys,
        ),
        BlockAction::Unblock => state.blocks.unblock(
            &request.blocked_identity,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            &state.device_keys,
        ),
    };
    result
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_block_count(
    State(state): State<Arc<AppState>>,
    Path(identity): Path<String>,
) -> ApiResult<BlockCountResponse> {
    state
        .blocks
        .block_count(&identity)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

// ===== Charter handlers =====

async fn list_charters(State(state): State<Arc<AppState>>) -> ApiResult<Vec<RoomCharter>> {
    state
        .charters
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn create_charter(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateCharterRequest>,
) -> ApiResult<RoomCharter> {
    state
        .charters
        .create(request, &state.identity.identity, &state.device_keys)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_charter(
    State(state): State<Arc<AppState>>,
    Path(charter_id): Path<String>,
) -> ApiResult<RoomCharter> {
    state
        .charters
        .get(&charter_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

// ===== Moderation handlers =====

async fn list_moderation(State(state): State<Arc<AppState>>) -> ApiResult<Vec<ModerationEvent>> {
    state
        .moderation
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn create_moderation_event(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateModerationRequest>,
) -> ApiResult<ModerationEvent> {
    state
        .moderation
        .create(
            request,
            &state.identity.identity,
            "Crown",
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_moderation_for_identity(
    State(state): State<Arc<AppState>>,
    Path(identity): Path<String>,
) -> ApiResult<Vec<ModerationEvent>> {
    state
        .moderation
        .for_identity(&identity)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

// ===== Appeal handlers =====

async fn list_appeals(State(state): State<Arc<AppState>>) -> ApiResult<Vec<SignedAppeal>> {
    state
        .appeals
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn submit_appeal(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SubmitAppealRequest>,
) -> ApiResult<SignedAppeal> {
    let notices = state
        .moderation
        .for_identity(&state.identity.identity)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if !notices
        .iter()
        .any(|notice| notice.event_id == request.event_id)
    {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Moderation notice not found for this identity".to_string(),
        ));
    }
    let existing = state
        .appeals
        .list()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if existing.iter().any(|appeal| {
        appeal.event_id == request.event_id && appeal.appellant_identity == state.identity.identity
    }) {
        return Err(api_error(
            StatusCode::CONFLICT,
            "An appeal has already been filed for this notice".to_string(),
        ));
    }
    state
        .appeals
        .submit(
            request,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_appeal(
    State(state): State<Arc<AppState>>,
    Path(appeal_id): Path<String>,
) -> ApiResult<SignedAppeal> {
    state
        .appeals
        .get(&appeal_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn review_appeal(
    State(state): State<Arc<AppState>>,
    Path(appeal_id): Path<String>,
    Json(request): Json<AppealReviewRequest>,
) -> ApiResult<SignedAppeal> {
    state
        .appeals
        .review(
            &appeal_id,
            request,
            &state.identity.identity,
            "Local Court reviewer",
            &state.device.device_id.to_string(),
            &state.device_keys,
        )
        .map(Json)
        .map_err(appeal_error)
}

/// A vote's error shaped for the road: a ballot that does not
/// stand is a 404 — the same answer the ballot-result road
/// gives for the same sentence — and every other plain
/// refusal is a 400. Before this mapping, voting on a ghost
/// ballot answered 400 while reading its result answered 404
/// (Lane A 500-sweep, 2026-12-03).
fn vote_error(error: String) -> (StatusCode, Json<serde_json::Value>) {
    if error == "Ballot not found" {
        api_error(StatusCode::NOT_FOUND, error)
    } else {
        api_error(StatusCode::BAD_REQUEST, error)
    }
}

/// An appeal review's error shaped for the road: an appeal
/// that does not stand is a 404 — the same answer the appeal
/// read road gives — and every other plain refusal is a 400.
fn appeal_error(error: String) -> (StatusCode, Json<serde_json::Value>) {
    if error == "Appeal not found" {
        api_error(StatusCode::NOT_FOUND, error)
    } else {
        api_error(StatusCode::BAD_REQUEST, error)
    }
}
