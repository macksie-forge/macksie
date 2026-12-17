//! The open stacks' roads: search Project Gutenberg, read a book,
//! see its cover. Public books, so open to everyone: no account,
//! no token, and nothing about the reader leaves the Core.

use crate::server::AppState;
use crate::server::util::{ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::Response,
    routing::get,
};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/books", get(search))
        .route("/api/v1/books/{id}/text", get(text))
        .route("/api/v1/books/{id}/cover", get(cover))
        .with_state(state)
}

async fn search(
    State(state): State<Arc<AppState>>,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let get = |k: &str| query.get(k).map(String::as_str).unwrap_or("");
    let page = get("page").parse::<u32>().unwrap_or(1).min(2000);
    let result = state
        .open_stacks
        .search(get("q"), get("topic"), get("lang"), page, now)
        .await
        .map_err(|e| api_error(StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(json!(result)))
}

async fn text(State(state): State<Arc<AppState>>, Path(id): Path<u64>) -> Response {
    match state.open_stacks.text(id).await {
        Ok(text) => Response::builder()
            .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .header(header::CACHE_CONTROL, "private, max-age=86400")
            .body(Body::from(text))
            .unwrap_or_default(),
        Err(words) => Response::builder()
            .status(StatusCode::BAD_GATEWAY)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({ "error": words }).to_string()))
            .unwrap_or_default(),
    }
}

async fn cover(State(state): State<Arc<AppState>>, Path(id): Path<u64>) -> Response {
    match state.open_stacks.cover(id).await {
        Ok(bytes) => Response::builder()
            .header(header::CONTENT_TYPE, "image/jpeg")
            .header(header::CACHE_CONTROL, "public, max-age=604800")
            .body(Body::from(bytes))
            .unwrap_or_default(),
        Err(_) => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::empty())
            .unwrap_or_default(),
    }
}
