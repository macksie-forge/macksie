//! Tip jar roads: anyone reads a person's jar; a member sets their own.
use crate::server::AppState;
use crate::server::util::{ApiResult, api_error, now_unix};
use crate::tipjar::TipJar;
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::get,
};
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/tips/me", get(mine).put(set_mine))
        .route("/api/v1/tips/{name}", get(theirs))
        .with_state(state)
}

fn shown(name: &str, jar: Option<TipJar>) -> Value {
    let jar = jar.unwrap_or_default();
    json!({
        "name": name,
        "open": !jar.is_empty(),
        "lightning": jar.lightning,
        "bitcoin": jar.bitcoin,
        "links": jar.links,
        "note": jar.note,
        "words": "Tips go straight to them. Macksie never holds or touches the money.",
    })
}

async fn theirs(State(state): State<Arc<AppState>>, Path(name): Path<String>) -> ApiResult<Value> {
    let name = name.trim().to_lowercase();
    if name.is_empty() || name.len() > 64 || !state.accounts.member_exists(&name) {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "There is nobody here by that name.",
        ));
    }
    // A paused account's jar is closed while the Table looks.
    let jar = if state.accounts.is_frozen(&name) {
        None
    } else {
        state.tipjars.get(&name)
    };
    Ok(Json(shown(&name, jar)))
}

async fn mine(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let name = crate::server::routes::notes::member_or_owner(&state, &headers)?;
    Ok(Json(shown(&name, state.tipjars.get(&name))))
}

async fn set_mine(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(jar): Json<TipJar>,
) -> ApiResult<Value> {
    let name = crate::server::routes::notes::member_or_owner(&state, &headers)?;
    if state.accounts.is_troll_state(&name) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Save your account first, then you can open a tip jar.",
        ));
    }
    if state.accounts.is_frozen(&name) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "This account is paused, so its tip jar is closed for now.",
        ));
    }
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let saved = state
        .tipjars
        .set(&name, &jar, now)
        .map_err(|e| api_error(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(shown(&name, Some(saved))))
}
