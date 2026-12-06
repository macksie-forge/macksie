//! MRCP route handlers — HTTP endpoints for the Macksie Resolution and
//! Continuity Protocol. Handle bindings, reachability records, and relay
//! reservations are all reachable on the local API under `/api/v1/mrcp/`.

use crate::{
    mrcp::{
        HandleBindingV1, MacksieIdentityId, ReachabilityRecordV1, RelayReservationV1,
    },
    server::{
        AppState,
        util::{ApiResult, api_error},
    },
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Router
// ---------------------------------------------------------------------------

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/mrcp/handles", get(list_handles).post(store_handle))
        .route(
            "/api/v1/mrcp/resolve/{namespace}/{handle}",
            get(resolve_handle),
        )
        .route(
            "/api/v1/mrcp/handles/chain/{namespace}/{handle}",
            get(handle_chain),
        )
        .route(
            "/api/v1/mrcp/reachability",
            get(list_reachability).post(store_reachability),
        )
        .route(
            "/api/v1/mrcp/reachability/{identity_id}",
            get(resolve_reachability),
        )
        .route(
            "/api/v1/mrcp/reservations",
            get(list_reservations).post(store_reservation),
        )
        .route("/api/v1/mrcp/purge", post(purge_expired))
        .with_state(state)
}

// ---------------------------------------------------------------------------
// Handle bindings
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct StoreHandleRequest {
    binding: HandleBindingV1,
    public_key: String,
}

async fn list_handles(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<HandleBindingV1>> {
    let bindings = state
        .mrcp_resolver
        .list_handle_bindings()
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(bindings))
}

async fn store_handle(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<StoreHandleRequest>,
) -> ApiResult<serde_json::Value> {
    state
        .mrcp_resolver
        .store_handle_binding(payload.binding, &payload.public_key)
        .map_err(|e| api_error(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(serde_json::json!({ "stored": true })))
}

async fn resolve_handle(
    State(state): State<Arc<AppState>>,
    Path((namespace, handle)): Path<(String, String)>,
) -> ApiResult<serde_json::Value> {
    match state
        .mrcp_resolver
        .resolve_handle(&namespace, &handle)
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?
    {
        Some(identity_id) => Ok(Json(serde_json::json!({
            "identity_id": identity_id.to_string(),
        }))),
        None => Err(api_error(
            StatusCode::NOT_FOUND,
            format!("no binding for {namespace}/{handle}"),
        )),
    }
}

async fn handle_chain(
    State(state): State<Arc<AppState>>,
    Path((namespace, handle)): Path<(String, String)>,
) -> ApiResult<Vec<HandleBindingV1>> {
    let chain = state
        .mrcp_resolver
        .resolve_handle_chain(&namespace, &handle)
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(chain))
}

// ---------------------------------------------------------------------------
// Reachability
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct StoreReachabilityRequest {
    record: ReachabilityRecordV1,
    public_key: String,
}

async fn list_reachability(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<ReachabilityRecordV1>> {
    let records = state
        .mrcp_resolver
        .list_reachability()
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(records))
}

async fn store_reachability(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<StoreReachabilityRequest>,
) -> ApiResult<serde_json::Value> {
    let stored = state
        .mrcp_resolver
        .store_reachability(payload.record, &payload.public_key)
        .map_err(|e| api_error(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(serde_json::json!({ "stored": stored })))
}

async fn resolve_reachability(
    State(state): State<Arc<AppState>>,
    Path(identity_id): Path<String>,
) -> ApiResult<Vec<ReachabilityRecordV1>> {
    let id = MacksieIdentityId::parse(&identity_id).map_err(|e| {
        api_error(StatusCode::BAD_REQUEST, format!("invalid identity_id: {e}"))
    })?;
    let records = state
        .mrcp_resolver
        .resolve_reachability(&id)
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(records))
}

// ---------------------------------------------------------------------------
// Relay reservations
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct StoreReservationRequest {
    reservation: RelayReservationV1,
    public_key: String,
}

async fn list_reservations(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<RelayReservationV1>> {
    let reservations = state
        .mrcp_resolver
        .list_relay_reservations()
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(reservations))
}

async fn store_reservation(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<StoreReservationRequest>,
) -> ApiResult<serde_json::Value> {
    state
        .mrcp_resolver
        .store_relay_reservation(payload.reservation, &payload.public_key)
        .map_err(|e| api_error(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(serde_json::json!({ "stored": true })))
}

// ---------------------------------------------------------------------------
// Maintenance
// ---------------------------------------------------------------------------

async fn purge_expired(
    State(state): State<Arc<AppState>>,
) -> ApiResult<serde_json::Value> {
    let purged = state
        .mrcp_resolver
        .purge_expired()
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(serde_json::json!({ "purged": purged })))
}
