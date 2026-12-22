//! Texts' roads (sms.rs). Reading and sending need the member who owns
//! the number. The Telnyx webhook needs no session: it is believed only
//! when its Ed25519 signature checks out (see `SmsDesk::verify`).

use crate::server::AppState;
use crate::server::routes::notes::member_or_owner;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/sms", get(threads))
        .route("/api/v1/sms/send", post(send))
        .route("/api/v1/sms/telnyx", post(webhook))
        .with_state(state)
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))
}

async fn threads(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let me = member_or_owner(&state, &headers)?;
    Ok(Json(json!({
        "numbers": state.sms.numbers_of(&me),
        "sending": state.sms.can_send(),
        "receiving": state.sms.can_receive(),
        "threads": state.sms.threads(&me),
    })))
}

#[derive(Deserialize)]
struct SendBody {
    #[serde(default)]
    from: Option<String>,
    to: String,
    body: String,
}

async fn send(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<SendBody>,
) -> ApiResult<Value> {
    let me = member_or_owner(&state, &headers)?;
    let text = state
        .sms
        .send(&me, b.from.as_deref(), &b.to, &b.body, now()?)
        .await
        .map_err(|e| api_error(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(json!({ "text": text })))
}

async fn webhook(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Value> {
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    };
    state
        .sms
        .verify(
            header("telnyx-signature-ed25519"),
            header("telnyx-timestamp"),
            &body,
            now()?,
        )
        .map_err(|e| api_error(StatusCode::UNAUTHORIZED, e))?;
    let event: Value = serde_json::from_slice(&body)
        .map_err(|_| api_error(StatusCode::BAD_REQUEST, "Not JSON."))?;
    let kept = state
        .sms
        .receive(&event, now()?)
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "kept": kept.is_some() })))
}
