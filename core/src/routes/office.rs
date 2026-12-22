//! Office's roads (office.rs): Docs, Sheets and Slides. Every road needs
//! the member; a paper answers only its owner and the people it is shared
//! with, and to anyone else it does not exist.

use crate::office::{OfficeError, Paper};
use crate::server::AppState;
use crate::server::routes::notes::member_or_owner;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/office", get(list).post(create))
        .route("/api/v1/office/{id}", get(open).put(save).delete(remove))
        .route("/api/v1/office/{id}/share", post(share))
        .layer(DefaultBodyLimit::max(crate::office::MAX_BODY + 64 * 1024))
        .with_state(state)
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))
}

fn refuse(e: OfficeError) -> ApiError {
    let status = match e {
        OfficeError::NotFound => StatusCode::NOT_FOUND,
        OfficeError::Forbidden => StatusCode::FORBIDDEN,
        OfficeError::Conflict(_) => StatusCode::CONFLICT,
        OfficeError::Bad(_) => StatusCode::BAD_REQUEST,
    };
    api_error(status, e.to_string())
}

fn view(p: &Paper, access: &str) -> Value {
    json!({
        "id": p.id, "kind": p.kind, "title": p.title, "owner": p.owner,
        "version": p.version, "size": p.size, "access": access,
        "shared": if access == "owner" { json!(p.shared) } else { json!({}) },
        "createdAt": p.created_at_unix, "updatedAt": p.updated_at_unix, "updatedBy": p.updated_by,
    })
}

async fn list(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let who = member_or_owner(&state, &headers)?;
    let papers: Vec<Value> = state
        .office
        .list(
            &who,
            q.get("kind").map(String::as_str).filter(|k| !k.is_empty()),
        )
        .iter()
        .map(|(p, a)| view(p, a))
        .collect();
    Ok(Json(json!({ "papers": papers })))
}

#[derive(Deserialize)]
struct NewPaper {
    kind: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    body: String,
}

async fn create(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(r): Json<NewPaper>,
) -> ApiResult<Value> {
    let who = member_or_owner(&state, &headers)?;
    let p = state
        .office
        .create(&who, &r.kind, &r.title, &r.body, now()?)
        .map_err(refuse)?;
    Ok(Json(json!({ "paper": view(&p, "owner") })))
}

async fn open(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let who = member_or_owner(&state, &headers)?;
    let (p, access, body) = state.office.open(&who, &id).map_err(refuse)?;
    Ok(Json(json!({ "paper": view(&p, access), "body": body })))
}

#[derive(Deserialize)]
struct SavePaper {
    #[serde(default)]
    title: Option<String>,
    body: String,
    version: u64,
}

async fn save(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(r): Json<SavePaper>,
) -> ApiResult<Value> {
    let who = member_or_owner(&state, &headers)?;
    let p = state
        .office
        .save(&who, &id, r.title.as_deref(), &r.body, r.version, now()?)
        .map_err(refuse)?;
    let access = if p.owner == who.trim().to_lowercase() {
        "owner"
    } else {
        "edit"
    };
    Ok(Json(json!({ "paper": view(&p, access) })))
}

async fn remove(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let who = member_or_owner(&state, &headers)?;
    state.office.remove(&who, &id).map_err(refuse)?;
    Ok(Json(json!({ "removed": id })))
}

#[derive(Deserialize)]
struct Share {
    with: String,
    level: String,
}

async fn share(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(r): Json<Share>,
) -> ApiResult<Value> {
    let who = member_or_owner(&state, &headers)?;
    if r.level != "none" && !state.accounts.member_exists(&r.with) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!("No member named '{}'.", r.with.trim()),
        ));
    }
    let p = state
        .office
        .share(&who, &id, &r.with, &r.level)
        .map_err(refuse)?;
    Ok(Json(json!({ "paper": view(&p, "owner") })))
}
