//! The Game Saves roads (run #15, Lane A): the member's own
//! game saves, their backups, and the Cemu multiplayer
//! (Pretendo) setup reading for the one wired game.
//!
//! Every handler resolves the member from the accounts access
//! token (the contacts roads' `session_member` pattern) and
//! acts only as that member, on that member's own mapped
//! owner's saves. The paths are registered auth-exempt in the
//! local router's fail-closed set, like the contacts roads:
//! the member token is the credential, checked in every
//! handler. Local listener only.

use crate::saves::{WIRED_GAMES, saves_owner_for_identity, wired_game};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/saves/games", get(list_games))
        .route("/api/v1/saves/status", get(saves_status))
        .route("/api/v1/saves/backups", get(list_backups))
        .route("/api/v1/saves/restore", post(restore_backup))
        .route("/api/v1/saves/sync-now", post(sync_now))
        .route("/api/v1/saves/multiplayer", get(multiplayer_status))
        .route(
            "/api/v1/saves/multiplayer/select-pretendo",
            post(select_pretendo),
        )
        .route("/api/v1/saves/local-setup", post(local_setup))
        .with_state(state)
}

fn session_member(state: &AppState, headers: &HeaderMap, now: u64) -> Result<String, ApiError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    let (account_name, _family_id) = state
        .accounts
        .authenticate_access(token, now)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    Ok(account_name)
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))
}

/// The caller's mapped saves owner: the member's account name
/// under the same first-label mapping sync uses.
fn member_owner(state: &AppState, headers: &HeaderMap) -> Result<String, ApiError> {
    let n = now()?;
    let member = session_member(state, headers, n)?;
    saves_owner_for_identity(&member)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))
}

fn bad_request(e: String) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, e)
}
fn server_error(e: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, e)
}

fn status_json(status: &crate::saves::GameSaveStatus) -> Value {
    json!({
        "game_id": status.game_id,
        "has_save": status.has_save,
        "stamp": status.stamp,
        "origin_device": status.origin_device,
        "file_count": status.file_count,
        "total_bytes": status.total_bytes,
        "backups": status.backups,
        "cemu_found": status.cemu_found,
    })
}

fn all_statuses(state: &AppState, owner: &str) -> Result<Vec<Value>, ApiError> {
    let mut out = Vec::new();
    for game in WIRED_GAMES {
        let status = state
            .saves
            .status_for(owner, game.id)
            .map_err(server_error)?;
        out.push(status_json(&status));
    }
    Ok(out)
}

async fn list_games(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let _owner = member_owner(&state, &headers)?;
    let games: Vec<Value> = WIRED_GAMES
        .iter()
        .map(|game| {
            json!({
                "id": game.id,
                "name": game.name,
                "platform": game.platform,
                "emulator": game.emulator,
            })
        })
        .collect();
    Ok(Json(json!({ "games": games })))
}

async fn saves_status(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let owner = member_owner(&state, &headers)?;
    // Reading the standing state imports what is on disk
    // first, in the standing order, so the answer is fresh.
    state.saves.reconcile_import(&owner).map_err(server_error)?;
    Ok(Json(json!({ "games": all_statuses(&state, &owner)? })))
}

async fn list_backups(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let owner = member_owner(&state, &headers)?;
    let game_id = query.get("game").cloned().unwrap_or_default();
    if wired_game(&game_id).is_none() {
        return Err(bad_request(
            "That game is not set up for save sync.".to_string(),
        ));
    }
    let backups = state
        .saves
        .list_backups(&owner, &game_id)
        .map_err(server_error)?;
    let backups: Vec<Value> = backups
        .iter()
        .map(|b| {
            json!({
                "id": b.id,
                "game_id": b.game_id,
                "stamp": b.stamp,
                "origin_device": b.origin_device,
                "file_count": b.file_count,
                "total_bytes": b.total_bytes,
            })
        })
        .collect();
    Ok(Json(json!({ "backups": backups })))
}

#[derive(Deserialize)]
struct RestoreRequest {
    game_id: String,
    backup_id: String,
}

async fn restore_backup(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<RestoreRequest>,
) -> ApiResult<Value> {
    let owner = member_owner(&state, &headers)?;
    let status = state
        .saves
        .restore_backup(&owner, &req.game_id, &req.backup_id)
        .map_err(|e| {
            if e == "No such backup." {
                api_error(StatusCode::NOT_FOUND, e)
            } else {
                bad_request(e)
            }
        })?;
    Ok(Json(status_json(&status)))
}

async fn sync_now(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let owner = member_owner(&state, &headers)?;
    state.saves.reconcile_import(&owner).map_err(server_error)?;
    state.saves.export_to_disk(&owner).map_err(server_error)?;
    Ok(Json(json!({
        "games": all_statuses(&state, &owner)?,
        "note": "This device's game folder has been checked and the newest copy put in place here. Save sync with your other devices runs on its own on the normal cycle.",
    })))
}

fn probe_json(probe: &crate::saves::MultiplayerProbe) -> Value {
    json!({
        "cemu_found": probe.cemu_found,
        "settings_found": probe.settings_found,
        "online_enabled": probe.online_enabled,
        "active_service_raw": probe.active_service_raw,
        "active_service_label": probe.active_service_label,
        "otp_present": probe.otp_present,
        "seeprom_present": probe.seeprom_present,
        "account_present": probe.account_present,
        "setup_state": probe.setup_state,
    })
}

async fn multiplayer_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let _owner = member_owner(&state, &headers)?;
    Ok(Json(probe_json(&state.saves.probe_multiplayer())))
}

async fn select_pretendo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let _owner = member_owner(&state, &headers)?;
    let probe = state.saves.select_pretendo().map_err(bad_request)?;
    Ok(Json(json!({
        "multiplayer": probe_json(&probe),
        "note": "Pretendo is now selected in Cemu's settings. Restart Cemu for the change to take hold.",
    })))
}

#[derive(Deserialize)]
struct LocalSetupRequest {
    cemu_data_dir: String,
}

async fn local_setup(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<LocalSetupRequest>,
) -> ApiResult<Value> {
    let owner = member_owner(&state, &headers)?;
    state
        .saves
        .set_local_cemu_dir(&req.cemu_data_dir)
        .map_err(bad_request)?;
    state.saves.reconcile_import(&owner).map_err(server_error)?;
    Ok(Json(json!({
        "multiplayer": probe_json(&state.saves.probe_multiplayer()),
        "games": all_statuses(&state, &owner)?,
    })))
}
