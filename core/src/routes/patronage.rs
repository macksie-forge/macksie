//! Signed campaign terms and updates; no payment execution.
use crate::{
    patronage::{
        Campaign, CampaignStatus, CampaignUpdateRequest, CreateCampaignRequest,
        SetCampaignStatusRequest,
    },
    server::{
        AppState,
        util::{ApiResult, api_error, now_unix},
    },
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/patronage/campaigns", get(list).post(create))
        .route("/api/v1/patronage/campaigns/{id}", get(detail).put(edit))
        .route("/api/v1/patronage/campaigns/{id}/status", post(status))
        .route("/api/v1/patronage/campaigns/{id}/updates", post(update))
        .route("/api/v1/patronage/export", get(list))
        .with_state(state)
}

pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/patronage/campaigns", get(public_list))
        .route("/api/v1/patronage/campaigns/{id}", get(public_detail))
        .with_state(state)
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Vec<Campaign>> {
    state.patronage.all().map(Json).map_err(internal)
}
async fn detail(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> ApiResult<Campaign> {
    state
        .patronage
        .get(&id)
        .map(Json)
        .map_err(|e| api_error(StatusCode::NOT_FOUND, e))
}
async fn public_list(State(state): State<Arc<AppState>>) -> ApiResult<Vec<Campaign>> {
    let now = now_unix().map_err(internal)?;
    state
        .patronage
        .open_campaigns()
        .map(|campaigns| {
            Json(
                campaigns
                    .into_iter()
                    .filter(|c| c.closes_at_unix.is_none_or(|deadline| deadline > now))
                    .collect(),
            )
        })
        .map_err(internal)
}
async fn public_detail(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Campaign> {
    let campaign = state
        .patronage
        .get(&id)
        .map_err(|e| api_error(StatusCode::NOT_FOUND, e))?;
    let now = now_unix().map_err(internal)?;
    if campaign.status != CampaignStatus::Open
        || campaign
            .closes_at_unix
            .is_some_and(|deadline| deadline <= now)
    {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Public campaign not found",
        ));
    }
    Ok(Json(campaign))
}
async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateCampaignRequest>,
) -> ApiResult<Campaign> {
    state
        .patronage
        .create(
            request,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            now_unix().map_err(internal)?,
            &state.device_keys,
        )
        .map(Json)
        .map_err(bad_request)
}
async fn edit(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<CreateCampaignRequest>,
) -> ApiResult<Campaign> {
    state
        .patronage
        .update_draft(
            &id,
            request,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            now_unix().map_err(internal)?,
            &state.device_keys,
        )
        .map(Json)
        .map_err(campaign_error)
}
async fn status(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<SetCampaignStatusRequest>,
) -> ApiResult<Campaign> {
    state
        .patronage
        .set_status(
            &id,
            request.status,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            now_unix().map_err(internal)?,
            &state.device_keys,
        )
        .map(Json)
        .map_err(campaign_error)
}
async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<CampaignUpdateRequest>,
) -> ApiResult<Campaign> {
    state
        .patronage
        .add_update(
            &id,
            request,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            now_unix().map_err(internal)?,
            &state.device_keys,
        )
        .map(Json)
        .map_err(campaign_error)
}
fn internal(error: impl ToString) -> crate::server::util::ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}
fn bad_request(error: impl ToString) -> crate::server::util::ApiError {
    api_error(StatusCode::BAD_REQUEST, error.to_string())
}

/// A campaign write's error shaped for the road: a campaign
/// that does not stand is a 404 — the same answer the campaign
/// read roads give — and every other plain refusal is a 400.
/// Before this mapping, editing, closing, or posting an update
/// to a ghost campaign answered 400 while reading it answered
/// 404 (Lane A 500-sweep, 2026-12-03).
fn campaign_error(error: String) -> (StatusCode, Json<serde_json::Value>) {
    if error == "Patronage campaign not found" {
        api_error(StatusCode::NOT_FOUND, error)
    } else {
        bad_request(error)
    }
}
