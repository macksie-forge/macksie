//! Lantern — the public-pages proxy routes (Run #4, Lane 4).
//!
//! One road: `POST /api/v1/lantern/proxy` with `{ "url": "…" }`
//! answers `{ url, status, contentType, body }` for a public
//! logged-out page, carried by `crate::lantern`. Every refusal
//! the road makes is the plain-words reason from that module.
//!
//! Local-only, deliberately: the road sits on the loopback
//! listener, and there is no `lan_router` — carrying pages for
//! the LAN is not this road's job. The path stands in
//! `is_auth_exempt` because its callers carry two different
//! credentials — the desktop face rides the node's own token
//! (through Tauri's `core_request`), the phone rides the
//! member's session (its repositories' shape) — so the handler
//! resolves the caller itself, accepting either credential and
//! no third thing. Whichever credential arrived, the proxy
//! fetch is built from scratch in `crate::lantern` and forwards
//! none of it: no Authorization, no Cookie, no session header
//! of any kind reaches the page.

use crate::lantern::fetch_public_page;
use crate::server::AppState;
use crate::server::util::{ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    routing::post,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/lantern/proxy", post(proxy_public_page))
        .with_state(state)
}

#[derive(Deserialize)]
struct ProxyRequest {
    url: String,
}

/// The caller behind this request: the node's own token, or a
/// member's session — the two credentials this road's clients
/// carry. One vague 401 for every failure, as on the other
/// member roads: this road must not become an oracle for which
/// tokens or names are real.
fn require_caller(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(), crate::server::util::ApiError> {
    let presented = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok());
    if state.auth.verify_header(presented) {
        return Ok(());
    }
    let token = presented
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .accounts
        .authenticate_access(token, now)
        .map(|_| ())
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))
}

async fn proxy_public_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ProxyRequest>,
) -> ApiResult<serde_json::Value> {
    require_caller(&state, &headers)?;
    let page = fetch_public_page(&request.url, state.lantern_proxy_allow_loopback)
        .await
        .map_err(|reason| api_error(StatusCode::FORBIDDEN, reason))?;
    Ok(Json(json!({
        "url": page.final_url,
        "status": page.status,
        "contentType": page.content_type,
        "body": page.body,
    })))
}
