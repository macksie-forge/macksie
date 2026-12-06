use crate::{
    guild::{GuildMembership, GuildRecord, GuildRole, GuildTask, GuildTaskState, NewGuildTask},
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
use serde::Deserialize;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/guilds", get(list_guilds).post(create_guild))
        .route(
            "/api/v1/guilds/{guild_id}/members",
            get(list_members).post(add_member),
        )
        .route(
            "/api/v1/guilds/{guild_id}/tasks",
            get(list_tasks).post(create_task),
        )
        .route(
            "/api/v1/guilds/tasks/{task_id}/state",
            post(update_task_state),
        )
        .with_state(state)
}

#[derive(Deserialize)]
struct CreateGuildRequest {
    name: String,
    purpose: String,
}

#[derive(Deserialize)]
struct AddMemberRequest {
    identity: String,
    role: GuildRole,
}

#[derive(Deserialize)]
struct CreateTaskRequest {
    title: String,
    detail: String,
    assignee_identity: Option<String>,
}

#[derive(Deserialize)]
struct UpdateTaskRequest {
    state: GuildTaskState,
}

async fn list_guilds(State(state): State<Arc<AppState>>) -> ApiResult<Vec<GuildRecord>> {
    state.guild.guilds().map(Json).map_err(internal)
}

async fn create_guild(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateGuildRequest>,
) -> ApiResult<GuildRecord> {
    let now = now_unix().map_err(internal)?;
    state
        .guild
        .create_guild(
            request.name,
            request.purpose,
            &state.identity.identity,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(bad_request)
}

async fn list_members(
    State(state): State<Arc<AppState>>,
    Path(guild_id): Path<String>,
) -> ApiResult<Vec<GuildMembership>> {
    state
        .guild
        .memberships(&guild_id)
        .map(Json)
        .map_err(internal)
}

async fn add_member(
    State(state): State<Arc<AppState>>,
    Path(guild_id): Path<String>,
    Json(request): Json<AddMemberRequest>,
) -> ApiResult<GuildMembership> {
    let now = now_unix().map_err(internal)?;
    state
        .guild
        .add_member(
            &guild_id,
            request.identity,
            request.role,
            &state.identity.identity,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(bad_request)
}

async fn list_tasks(
    State(state): State<Arc<AppState>>,
    Path(guild_id): Path<String>,
) -> ApiResult<Vec<GuildTask>> {
    state.guild.tasks(&guild_id).map(Json).map_err(internal)
}

async fn create_task(
    State(state): State<Arc<AppState>>,
    Path(guild_id): Path<String>,
    Json(request): Json<CreateTaskRequest>,
) -> ApiResult<GuildTask> {
    let now = now_unix().map_err(internal)?;
    state
        .guild
        .create_task(
            &guild_id,
            NewGuildTask {
                title: request.title,
                detail: request.detail,
                assignee_identity: request.assignee_identity,
            },
            &state.identity.identity,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(guild_error)
}

async fn update_task_state(
    State(state): State<Arc<AppState>>,
    Path(task_id): Path<String>,
    Json(request): Json<UpdateTaskRequest>,
) -> ApiResult<GuildTask> {
    let now = now_unix().map_err(internal)?;
    state
        .guild
        .update_task(
            &task_id,
            request.state,
            &state.identity.identity,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(guild_error)
}

fn bad_request(error: String) -> (StatusCode, Json<serde_json::Value>) {
    api_error(StatusCode::BAD_REQUEST, error)
}
fn internal(error: String) -> (StatusCode, Json<serde_json::Value>) {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

/// A Guild task write's error shaped for the road: a guild or
/// task that does not stand is a 404, and every other plain
/// refusal is a 400. Before this mapping, adding a task to a
/// ghost guild or moving a ghost task answered 400 (Lane A 500-sweep, 2026-12-03).
fn guild_error(error: String) -> (StatusCode, Json<serde_json::Value>) {
    match error.as_str() {
        "Unknown Guild" | "Unknown Guild task" => api_error(StatusCode::NOT_FOUND, error),
        _ => bad_request(error),
    }
}
