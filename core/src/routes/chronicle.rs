//! Owner-only Chronicle timeline, personal memory creation, deletion, and export.

use crate::{
    chronicle::{ChronicleEvent, ChronicleFilter, ChronicleVisibility},
    server::AppState,
    server::util::{ApiResult, api_error, now_unix},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/api/v1/chronicle/events",
            get(list_events).post(create_memory),
        )
        .route("/api/v1/chronicle/events/{event_id}", delete(delete_event))
        .route("/api/v1/chronicle/export", get(export_timeline))
        .with_state(state)
}

#[derive(Deserialize)]
struct CreateMemoryRequest {
    title: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    participants: Vec<String>,
    occurred_at_unix: Option<u64>,
}

#[derive(Serialize)]
struct ChronicleExport {
    format_version: u8,
    events: Vec<ChronicleEvent>,
    deleted_event_ids: Vec<String>,
}

async fn list_events(State(state): State<Arc<AppState>>) -> ApiResult<Vec<ChronicleEvent>> {
    state
        .chronicle
        .events(&ChronicleFilter {
            identity: Some(state.identity.identity.clone()),
            limit: 500,
            ..ChronicleFilter::default()
        })
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn create_memory(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateMemoryRequest>,
) -> ApiResult<ChronicleEvent> {
    validate_memory(&request).map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let occurred_at_unix = request.occurred_at_unix.unwrap_or(now);
    let event_id = Uuid::new_v4().to_string();
    let publisher_identity = state.identity.identity.clone();
    let publisher_device = state.device.device_id.to_string();

    let content = serde_json::to_vec(&serde_json::json!({
        "title": request.title,
        "description": request.description,
        "tags": request.tags,
        "participants": request.participants,
        "occurred_at_unix": occurred_at_unix,
    }))
    .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let payload_hash = blake3::hash(&content).to_hex().to_string();
    let proof = serde_json::to_vec(&serde_json::json!({
        "event_id": event_id,
        "event_type": "memory",
        "title": request.title,
        "description": request.description,
        "tags": request.tags,
        "participants": request.participants,
        "occurred_at_unix": occurred_at_unix,
        "published_at_unix": now,
        "publisher_identity": publisher_identity,
        "publisher_device": publisher_device,
        "visibility": "private",
        "payload_hash": payload_hash,
    }))
    .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let keep_signature = state
        .sign_bytes(&proof)
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let event = ChronicleEvent {
        event_id,
        event_type: "memory".to_string(),
        title: request.title,
        description: request.description,
        tags: request.tags,
        participants: request.participants,
        occurred_at_unix,
        published_at_unix: now,
        publisher_identity,
        publisher_device,
        visibility: ChronicleVisibility::Private,
        payload_hash,
        keep_signature,
    };
    state
        .chronicle
        .publish(event.clone())
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn delete_event(
    State(state): State<Arc<AppState>>,
    Path(event_id): Path<String>,
) -> ApiResult<serde_json::Value> {
    let owned = state
        .chronicle
        .events(&ChronicleFilter {
            identity: Some(state.identity.identity.clone()),
            limit: 0,
            ..ChronicleFilter::default()
        })
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if !owned.iter().any(|event| event.event_id == event_id) {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Chronicle event not found",
        ));
    }
    state
        .chronicle
        .delete(&event_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(
        serde_json::json!({ "deleted": true, "event_id": event_id }),
    ))
}

async fn export_timeline(State(state): State<Arc<AppState>>) -> ApiResult<ChronicleExport> {
    let (events, deleted_event_ids) = state
        .chronicle
        .export(&state.identity.identity)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(ChronicleExport {
        format_version: 1,
        events,
        deleted_event_ids,
    }))
}

fn validate_memory(request: &CreateMemoryRequest) -> Result<(), String> {
    if request.title.trim().is_empty() || request.title.len() > 128 {
        return Err("Memory title must be nonempty and at most 128 bytes".to_string());
    }
    if request
        .description
        .as_ref()
        .is_some_and(|text| text.len() > 4096)
    {
        return Err("Memory description exceeds 4096 bytes".to_string());
    }
    if request.tags.len() > 16
        || request
            .tags
            .iter()
            .any(|tag| tag.trim().is_empty() || tag.len() > 64)
    {
        return Err(
            "Memory tags must contain at most 16 nonempty labels of 64 bytes each".to_string(),
        );
    }
    if request.participants.len() > 100
        || request
            .participants
            .iter()
            .any(|person| person.trim().is_empty() || person.len() > 256)
    {
        return Err(
            "Memory participants must contain at most 100 nonempty identities of 256 bytes each"
                .to_string(),
        );
    }
    Ok(())
}
