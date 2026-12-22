//! Play routes — the Melee Arcade (design: `MELEE-ARCADE.md`).
//!
//! The member's own library, served by their own node's Core: the
//! shelves, one shelf, the art the node holds, a launch spoken to
//! the node's own desktop, and the upload road that shelves a rom
//! the member owns. Session-bound, members only, like the boards:
//! every handler resolves the member from the accounts access token
//! (the `session_member` pattern of `routes::boards`), and the
//! library served is the node's own — there is no route here that
//! names another member, another node, or a rom's bytes.
//!
//! Local listener only, deliberately (the same reasoning as
//! `routes::seeds` and `routes::boards`): the member's own access
//! token is the credential, so these paths are exempt from the node
//! bearer <redacted> (see `is_auth_exempt` in `server.rs`). The list
//! paths are exact; the shelf, media, upload and tray paths ride
//! their prefixes because an id is part of them — everything under
//! those prefixes still lands in these handlers and still needs a
//! member session, so the exemption widens nothing.

use crate::play::CompleteOutcome;
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/play/systems", get(list_systems))
        .route("/api/v1/play/table", get(read_table))
        .route(
            "/api/v1/play/table/{system}",
            axum::routing::put(put_system),
        )
        .route("/api/v1/play/systems/{system}", get(read_shelf))
        .route("/api/v1/play/media/{*entry_id}", get(read_media))
        .route("/api/v1/play/launch", post(launch_entry))
        .route("/api/v1/play/uploads", post(upload_chunk))
        .route("/api/v1/play/uploads/{id}", get(upload_status))
        .route("/api/v1/play/uploads/{id}/complete", post(upload_complete))
        .route("/api/v1/play/tray", get(list_tray))
        .route("/api/v1/play/tray/{id}/shelve", post(tray_shelve))
        .route("/api/v1/play/tray/{id}", delete(tray_take_back))
        .route("/api/v1/play/kart", get(read_kart_board))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution `/api/v1/boards` performs. One vague 401 for every
/// failure: these routes must not become an oracle for which
/// tokens or names are real.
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
    now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// The shelves: per system, its name and how its entries stand —
/// the app renders the counts as piles, so the numbers are the
/// payload and the entries stay on their own shelf route.
async fn list_systems(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let member = session_member(&state, &headers, now()?)?;
    let Some(library) = state.play.library() else {
        return Ok(Json(json!({ "member": member, "systems": [] })));
    };
    let systems: Vec<Value> = library
        .shelves
        .iter()
        .map(|shelf| {
            let ready = shelf
                .entries
                .iter()
                .filter(|entry| entry.state == "ready")
                .count();
            json!({
                "system": shelf.system,
                "name": shelf.name,
                "total": shelf.entries.len(),
                "ready": ready,
                "dim": shelf.entries.len() - ready,
            })
        })
        .collect();
    Ok(Json(json!({ "member": member, "systems": systems })))
}

/// The Core-owned system table (DP2): every definition as the
/// kingdom's own data stands — the seed's source is history; this
/// is the truth the Play API reads.
async fn read_table(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let member = session_member(&state, &headers, now()?)?;
    let table = state
        .play
        .system_table()
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "This desk has no library."))?;
    let systems: Vec<Value> = table
        .systems
        .iter()
        .map(|def| {
            let mut extensions: Vec<&String> = def.extensions.iter().collect();
            extensions.sort();
            json!({
                "system": def.name,
                "name": def.fullname,
                "extensions": extensions,
                "commands": def.commands,
                "route": def.route,
            })
        })
        .collect();
    Ok(Json(json!({ "member": member, "systems": systems })))
}

#[derive(Deserialize)]
struct PutSystemRequest {
    name: Option<String>,
    extensions: Option<Vec<String>>,
    commands: Option<Vec<String>>,
    route: Option<String>,
}

/// Edit one system definition in the owned table — the editing
/// road. Only the words given are changed; a route must be
/// `direct` or `retrodeck`, in plain words or not at all.
async fn put_system(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(system): Path<String>,
    Json(request): Json<PutSystemRequest>,
) -> ApiResult<Value> {
    let member = session_member(&state, &headers, now()?)?;
    if let Some(route) = &request.route
        && route != "direct"
        && route != "retrodeck"
    {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "A route is direct or retrodeck — no third road stands.",
        ));
    }
    let play = state.play.clone();
    let system_in = system.clone();
    let updated = tokio::task::spawn_blocking(move || -> Result<_, String> {
        let table = play.system_table().ok_or("This desk has no library.")?;
        let mut def = table
            .get(&system_in)
            .cloned()
            .ok_or("No shelf stands under that name.")?;
        if let Some(name) = request.name {
            def.fullname = name;
        }
        if let Some(extensions) = request.extensions {
            def.extensions = extensions.into_iter().collect();
        }
        if let Some(commands) = request.commands {
            def.commands = commands;
        }
        if let Some(route) = request.route {
            def.route = route;
        }
        play.update_system(def)
    })
    .await
    .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
    .map_err(|reason| api_error(StatusCode::BAD_REQUEST, reason))?;
    let def = updated.get(&system).unwrap();
    Ok(Json(json!({
        "member": member,
        "system": def.name,
        "route": def.route,
    })))
}

/// One shelf whole: its entries as the scan verified them —
/// last-played first among the member's own history, then by name.
async fn read_shelf(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(system): Path<String>,
) -> ApiResult<Value> {
    let member = session_member(&state, &headers, now()?)?;
    let library = state
        .play
        .library()
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "This desk has no library."))?;
    let shelf = library
        .shelf(&system)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No shelf stands under that name."))?;
    Ok(Json(json!({
        "member": member,
        "system": shelf.system,
        "name": shelf.name,
        "entries": shelf.entries,
    })))
}

/// The art the node holds for one entry. Bytes, not JSON — the one
/// route here that answers outside the envelope, with the image's
/// own content type and nothing else.
async fn read_media(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(entry_id): Path<String>,
) -> Result<Response, ApiError> {
    let _member = session_member(&state, &headers, now()?)?;
    let path = state
        .play
        .media_path(&entry_id)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No art stands for that game."))?;
    let bytes = crate::state_seal::read(&path)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let content_type = match path
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .as_deref()
    {
        Some("jpg") | Some("jpeg") => "image/jpeg",
        _ => "image/png",
    };
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, content_type)],
        bytes,
    )
        .into_response())
}

#[derive(Deserialize)]
struct LaunchRequest {
    entry_id: String,
}

/// Speak the launch to this node's desktop. The answer is honest
/// about what happened: the node's own machinery took the game, or
/// the reason it could not.
async fn launch_entry(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<LaunchRequest>,
) -> ApiResult<Value> {
    let member = session_member(&state, &headers, now()?)?;
    let play = state.play.clone();
    let entry_id = request.entry_id;
    // A launch reads the whole index and spawns a process; keep it
    // off the async workers.
    let command = tokio::task::spawn_blocking(move || play.launch(&entry_id))
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|reason| api_error(StatusCode::CONFLICT, reason))?;
    Ok(Json(json!({
        "member": member,
        "status": "launched",
        "command": command,
    })))
}

/// One chunk of an upload. The first chunk names the file (header
/// `x-upload-name`), its whole size when known (`x-upload-size`)
/// and the shelf the member chose, when they chose one
/// (`x-upload-system`); every chunk names its offset
/// (`x-upload-offset`) and, after the first, its upload
/// (`x-upload-id`). The answer is always how much stands staged.
async fn upload_chunk(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Value> {
    let member = session_member(&state, &headers, now()?)?;
    let header_value = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    };
    let offset: u64 = header_value("x-upload-offset")
        .and_then(|text| text.parse().ok())
        .unwrap_or(0);
    let upload_id = header_value("x-upload-id");
    let upload_name = header_value("x-upload-name");
    let upload_size = header_value("x-upload-size").and_then(|text| text.parse().ok());
    let upload_system = header_value("x-upload-system");
    let play = state.play.clone();
    let meta = tokio::task::spawn_blocking(move || -> Result<_, String> {
        match upload_id {
            Some(id) => play.append_chunk(&id, offset, &body),
            None => {
                let name =
                    upload_name.ok_or_else(|| "The first chunk must name its file.".to_string())?;
                let meta = play.begin_upload(&name, upload_size, upload_system.as_deref())?;
                if offset == 0 && !body.is_empty() {
                    play.append_chunk(&meta.id, 0, &body)
                } else {
                    Ok(meta)
                }
            }
        }
    })
    .await
    .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
    .map_err(|reason| {
        // A chunk spoken at the wrong offset is a state conflict,
        // not a malformed ask — the upload stands at another byte.
        if reason.contains("Chunk starts at") {
            api_error(StatusCode::CONFLICT, reason)
        } else {
            api_error(StatusCode::BAD_REQUEST, reason)
        }
    })?;
    Ok(Json(json!({
        "member": member,
        "upload_id": meta.id,
        "received": meta.received,
        "size": meta.size,
    })))
}

/// How much of an upload stands staged — the resume point.
async fn upload_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let member = session_member(&state, &headers, now()?)?;
    let meta = state
        .play
        .upload_status(&id)
        .map_err(|reason| api_error(StatusCode::NOT_FOUND, reason))?;
    Ok(Json(json!({
        "member": member,
        "upload_id": meta.id,
        "filename": meta.filename,
        "received": meta.received,
        "size": meta.size,
    })))
}

#[derive(Deserialize)]
struct CompleteRequest {
    system: Option<String>,
}

/// Finish an upload: it lands on its shelf, or in the tray with
/// its reason — both are answers, not errors.
async fn upload_complete(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<CompleteRequest>,
) -> ApiResult<Value> {
    let member = session_member(&state, &headers, now()?)?;
    let play = state.play.clone();
    let outcome =
        tokio::task::spawn_blocking(move || play.complete_upload(&id, request.system.as_deref()))
            .await
            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
            .map_err(|reason| api_error(StatusCode::BAD_REQUEST, reason))?;
    Ok(Json(outcome_json(member, outcome)))
}

/// The tray: what waits on the doorstep, and why.
async fn list_tray(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let member = session_member(&state, &headers, now()?)?;
    let items: Vec<Value> = state
        .play
        .tray_list()
        .iter()
        .map(|item| {
            json!({
                "id": item.id,
                "filename": item.filename,
                "reason": item.reason,
            })
        })
        .collect();
    Ok(Json(json!({ "member": member, "tray": items })))
}

#[derive(Deserialize)]
struct ShelveRequest {
    system: String,
}

/// Name a tray item's shelf, and it goes there — or stays, with a
/// fresher reason, when that shelf will not take it.
async fn tray_shelve(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<ShelveRequest>,
) -> ApiResult<Value> {
    let member = session_member(&state, &headers, now()?)?;
    let play = state.play.clone();
    let outcome = tokio::task::spawn_blocking(move || play.tray_shelve(&id, &request.system))
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|reason| api_error(StatusCode::BAD_REQUEST, reason))?;
    Ok(Json(outcome_json(member, outcome)))
}

/// Take a tray item back. It was never shelved and never backed
/// up; after this it is simply gone from the node.
async fn tray_take_back(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let member = session_member(&state, &headers, now()?)?;
    state
        .play
        .tray_take_back(&id)
        .map_err(|reason| api_error(StatusCode::NOT_FOUND, reason))?;
    Ok(Json(json!({ "member": member, "taken_back": true })))
}

/// The Kingdom Kart board: the game server's own store,
/// passed through faithfully — its nights and its tracks, as
/// they stand in `<kart_store_path>/leaderboard.json`. When
/// no store stands (unset, missing, or unparsable), the road
/// answers the honest unlit sentence at 200, the library's
/// discipline. A reading face: session auth only, no family
/// gate — Play stands in the family version.
async fn read_kart_board(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let _member = session_member(&state, &headers, now()?)?;
    let board = state.kart_store_path.as_deref().and_then(|dir| {
        let text =
            crate::state_seal::read_to_string(std::path::Path::new(dir).join("leaderboard.json"))
                .ok()?;
        let store: Value = serde_json::from_str(&text).ok()?;
        let nights = store.get("nights")?.clone();
        let tracks = store.get("tracks")?.clone();
        Some(json!({ "nights": nights, "tracks": tracks }))
    });
    match board {
        Some(board) => Ok(Json(board)),
        None => Ok(Json(json!({
            "unlit": "Kingdom Kart has no board on this node yet."
        }))),
    }
}

fn outcome_json(member: String, outcome: CompleteOutcome) -> Value {
    match outcome {
        CompleteOutcome::Shelved(system) => json!({
            "member": member,
            "shelved": system,
        }),
        CompleteOutcome::Tray { id, reason } => json!({
            "member": member,
            "tray": id,
            "reason": reason,
        }),
    }
}
