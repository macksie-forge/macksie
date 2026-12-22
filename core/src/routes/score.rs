//! The Score's roads (score.rs): one number across all of Macksie that
//! rises when you make Macksie better and falls when you don't, with
//! every change listed and explained. The board is open to everyone;
//! your own page needs your session; only the Round Table adjusts a
//! Score by hand, and its reason is written into the open record.
//! Nothing here pays anyone: `would_pay` is shown, never sent.

use crate::server::AppState;
use crate::server::util::{ApiResult, api_error};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/score/me", get(mine))
        .route("/api/v1/score/board", get(board))
        .route("/api/v1/score/people/{name}", get(theirs))
        .route("/api/v1/score/people/{name}/adjust", post(adjust))
        .with_state(state)
}

fn page_json(state: &AppState, who: &str) -> Value {
    let (total, entries) = state.score.page(who);
    let lines: Vec<Value> = entries
        .iter()
        .map(|e| {
            json!({
                "kind": e.kind,
                "points": e.points,
                "words": e.note.clone().unwrap_or_else(|| e.kind.words().to_string()),
                "about": e.about,
                "at_unix": e.at_unix,
            })
        })
        .collect();
    json!({
        "name": who,
        "total": total,
        "level": crate::score::level(total),
        "lines": lines,
    })
}

async fn mine(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let me = crate::server::routes::notes::member_or_owner(&state, &headers)?;
    Ok(Json(page_json(&state, &me)))
}

async fn theirs(State(state): State<Arc<AppState>>, Path(name): Path<String>) -> ApiResult<Value> {
    Ok(Json(page_json(&state, name.trim().to_lowercase().as_str())))
}

async fn board(State(state): State<Arc<AppState>>) -> ApiResult<Value> {
    let rows: Vec<Value> = state
        .score
        .board(50)
        .into_iter()
        .map(|(name, total)| json!({ "name": name, "total": total, "level": crate::score::level(total) }))
        .collect();
    Ok(Json(json!({
        "board": rows,
        "words": "Scores rise when you make Macksie better and fall when you don't. Every change is listed on each person's page.",
    })))
}

#[derive(Deserialize)]
struct AdjustBody {
    points: i64,
    reason: String,
}

async fn adjust(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(name): Path<String>,
    Json(body): Json<AdjustBody>,
) -> ApiResult<Value> {
    let me = crate::server::routes::notes::member_or_owner(&state, &headers)?;
    let seated = state
        .table
        .is_seated(&me)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if !seated {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only the Round Table adjusts a Score.",
        ));
    }
    if body.points.abs() > 1000 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "One adjustment moves at most 1000 points.",
        ));
    }
    let who = name.trim().to_lowercase();
    let note = format!("{} (the Round Table, {me})", body.reason.trim());
    if body.reason.trim().is_empty() || !state.score.adjust(&who, body.points, &note) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "An adjustment needs points and a reason.",
        ));
    }
    Ok(Json(page_json(&state, &who)))
}
