//! Owner-authenticated, local Sentinel report inbox and review decisions.

use crate::{
    sentinel::{ReportDisposition, SentinelDecision, SentinelInboxItem, SentinelReport},
    server::AppState,
    server::util::{ApiResult, api_error, now_unix},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/api/v1/sentinel/reports",
            get(list_reports).post(create_report),
        )
        .route(
            "/api/v1/sentinel/reports/{report_id}/decision",
            post(decide_report),
        )
        .with_state(state)
}

#[derive(Deserialize)]
struct CreateReportRequest {
    target_identity: String,
    source: String,
    source_reference: Option<String>,
    reason: String,
    details: Option<String>,
}

#[derive(Deserialize)]
struct DecideReportRequest {
    disposition: ReportDisposition,
    note: String,
}

async fn list_reports(State(state): State<Arc<AppState>>) -> ApiResult<Vec<SentinelInboxItem>> {
    state
        .sentinel
        .inbox()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn create_report(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateReportRequest>,
) -> ApiResult<SentinelReport> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .sentinel
        .record_report(
            &state.identity.identity,
            request.target_identity,
            request.source,
            request.source_reference,
            request.reason,
            request.details,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn decide_report(
    State(state): State<Arc<AppState>>,
    Path(report_id): Path<String>,
    Json(request): Json<DecideReportRequest>,
) -> ApiResult<SentinelDecision> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .sentinel
        .decide(
            &report_id,
            request.disposition,
            request.note,
            &state.identity.identity,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| {
            // A report that was never filed is a 404; every
            // other plain refusal is a 400 (Lane A 500-sweep, 2026-12-03).
            if error == "Sentinel report not found" {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })
}
