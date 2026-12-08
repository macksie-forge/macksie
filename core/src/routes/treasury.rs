//! Treasury's first working slice: signed creator terms and collaborator
//! attribution. Payment execution and settlement verification stay separate.

use crate::{
    server::AppState,
    server::util::{ApiResult, api_error},
    value::{Collaborator, ValueBlock, ValueBlockVisibility},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use serde::Deserialize;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/api/v1/treasury/blocks",
            get(list_blocks).post(create_block),
        )
        .route("/api/v1/treasury/blocks/{block_id}", get(get_block))
        .with_state(state)
}

/// The LAN surface contains explicitly public creator terms only.
pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/treasury/blocks", get(list_public_blocks))
        .route("/api/v1/treasury/blocks/{block_id}", get(get_public_block))
        .with_state(state)
}

#[derive(Deserialize)]
struct CreateBlock {
    content_id: String,
    #[serde(default)]
    collaborators: Vec<Collaborator>,
    suggested_amount_msat: Option<u64>,
    #[serde(default)]
    visibility: ValueBlockVisibility,
}

async fn list_blocks(State(state): State<Arc<AppState>>) -> ApiResult<Vec<ValueBlock>> {
    state
        .treasury
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn list_public_blocks(State(state): State<Arc<AppState>>) -> ApiResult<Vec<ValueBlock>> {
    state
        .treasury
        .list_public()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn get_block(
    State(state): State<Arc<AppState>>,
    Path(block_id): Path<String>,
) -> ApiResult<ValueBlock> {
    state
        .treasury
        .get(&block_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn get_public_block(
    State(state): State<Arc<AppState>>,
    Path(block_id): Path<String>,
) -> ApiResult<ValueBlock> {
    let block = state
        .treasury
        .get(&block_id)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))?;
    if block.visibility != ValueBlockVisibility::Public {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Public value block not found",
        ));
    }
    Ok(Json(block))
}

async fn create_block(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateBlock>,
) -> ApiResult<ValueBlock> {
    let block = ValueBlock::signed_with_visibility(
        request.content_id,
        state.identity.identity.clone(),
        request.collaborators,
        request.suggested_amount_msat,
        request.visibility,
        crate::server::util::now_unix()
            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?,
        &state.device_keys,
    )
    .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    state
        .treasury
        .add(block, &state.identity.identity)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}
