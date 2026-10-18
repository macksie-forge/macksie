use crate::server::AppState;
use crate::{
    auth::AuthToken,
    calendar::{EventKind, SignedCalendarEvent},
    device::Device,
    identity::Identity,
    iptv::{CatalogRequest, Channel, fetch_catalog},
    notification::Notification,
    server::NetworkInfo,
    server::util::{ApiResult, VERSION, api_error},
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use getrandom::{
    SysRng,
    rand_core::{Rng, UnwrapErr},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    net::{IpAddr, UdpSocket},
    sync::Arc,
};

const DASHBOARD_HTML: &str = include_str!("../../web/index.html");
const LAN_HTML: &str = include_str!("../../web/lan.html");
const IPTV_HTML: &str = include_str!("../../web/iptv.html");

/// The private dashboard + local API. Registered on the 127.0.0.1 listener
/// only; nothing here is reachable from the LAN.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(local_root))
        .route("/health", get(health))
        .route("/identity", get(get_identity))
        .route("/device", get(get_device))
        .route("/api/v1/health", get(health))
        .route("/api/v1/identity", get(get_identity))
        .route("/api/v1/device", get(get_device))
        .route("/api/v1/network", get(get_network))
        .route("/api/v1/continuity/status", get(get_continuity_status))
        .route("/api/v1/node/status", get(get_node_status))
        .route("/api/v1/notifications", get(list_notifications))
        .route(
            "/api/v1/notifications/{notification_id}/read",
            post(mark_notification_read),
        )
        .route(
            "/api/v1/calendar/events",
            get(list_calendar_events).post(add_calendar_event),
        )
        .route(
            "/api/v1/calendar/events/{event_id}/complete",
            post(complete_calendar_event),
        )
        .route(
            "/api/v1/calendar/events/{event_id}",
            delete(remove_calendar_event),
        )
        .route("/api/v1/calendar/pending", get(list_calendar_pending))
        .route("/api/v1/calendar/bills", get(list_calendar_bills))
        .route("/iptv", get(iptv_root))
        .route("/api/v1/iptv/catalog", post(iptv_catalog))
        .with_state(state)
}

#[derive(Debug, Serialize)]
struct ContinuityStatus {
    sibling_count: usize,
    siblings: Vec<ContinuitySibling>,
}

#[derive(Debug, Serialize)]
struct ContinuitySibling {
    device_id: String,
    address: String,
}

async fn get_continuity_status(State(state): State<Arc<AppState>>) -> Json<ContinuityStatus> {
    let siblings: Vec<ContinuitySibling> = state
        .sibling_cache
        .snapshot()
        .into_iter()
        .map(|sibling| ContinuitySibling {
            device_id: sibling.device_id,
            address: sibling.address,
        })
        .collect();
    Json(ContinuityStatus {
        sibling_count: siblings.len(),
        siblings,
    })
}

/// The deliberately small subset of this module's routes reachable from the
/// LAN listener: only the phone-gateway page and health probe. Optional IPTV
/// provider fetching stays on the authenticated local API because it makes an
/// outbound request using owner-supplied credentials.
pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(lan_root))
        .route("/api/v1/health", get(health))
        .with_state(state)
}

/// `GET /?dev=<launch-token>` — the debug-only bootstrap described on
/// [`crate::auth::AuthState::enable_dev_dashboard`].
#[derive(Deserialize)]
struct DashboardQuery {
    dev: Option<String>,
}

async fn local_root(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DashboardQuery>,
) -> Response {
    // In a release build `consume_dev_launch` can never return true: nothing
    // is able to mint a launch token, so this always renders token-free.
    let bearer = query
        .dev
        .as_deref()
        .filter(|presented| state.auth.consume_dev_launch(presented))
        .map(|_| state.auth.token());

    secured_html(DASHBOARD_HTML, bearer.as_ref().map(AuthToken::as_str))
}

async fn lan_root() -> Response {
    secured_html(LAN_HTML, None)
}

/// Renders a page under the hardened header set. `token` is `None` for every
/// production response: an unauthenticated `GET /` must not carry a bearer
/// token, because loopback is not a trustworthy principal — another local
/// user, another local process, or a process that binds port 7331 first can
/// all read that response. Same-origin policy protects the value from a
/// cross-origin *page*, not from a peer process on the same host.
///
/// The desktop application authenticates through the Tauri command layer,
/// where the token is read from `<state-dir>/auth-token` (0600) and never
/// crosses into JavaScript. The only path that still injects a token is the
/// debug-only `--dev-dashboard` launch flow (see `auth::AuthState`).
fn secured_html(page: &str, token: Option<&str>) -> Response {
    secured_html_with_media(page, token, false)
}

fn secured_html_with_media(page: &str, token: Option<&str>, provider_media: bool) -> Response {
    let mut nonce_bytes = [0_u8; 18];
    UnwrapErr(SysRng).fill_bytes(&mut nonce_bytes);
    let nonce = STANDARD.encode(nonce_bytes);

    let mut body = page.to_string();
    if let Some(token) = token {
        let script = format!(
            "<script>window.MACKSIE_AUTH_TOKEN = {};</script>",
            serde_json::to_string(token).expect("token is JSON-safe")
        );
        body = body.replace("</head>", &format!("{script}\n</head>"));
    }
    body = body
        .replace("<script>", &format!("<script nonce=\"{nonce}\">"))
        .replace("<style>", &format!("<style nonce=\"{nonce}\">"));

    let media_src = if provider_media { "'self' blob: http: https:" } else { "'self' blob:" };
    let image_src = if provider_media { "'self' data: blob: http: https:" } else { "'self' data: blob:" };
    let connect_src = if provider_media { "'self' http: https:" } else { "'self'" };
    let script_src = if provider_media { format!("'nonce-{nonce}' https://cdn.jsdelivr.net") } else { format!("'nonce-{nonce}'") };
    let policy = format!(
        "default-src 'none'; script-src {script_src}; style-src 'nonce-{nonce}'; \
         img-src {image_src}; connect-src {connect_src}; font-src 'self'; \
         media-src {media_src}; object-src 'none'; base-uri 'none'; \
         form-action 'self'; frame-ancestors 'none'"
    );
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_str(&policy).expect("generated CSP is a valid header"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, max-age=0"),
    );
    headers.insert("pragma", HeaderValue::from_static("no-cache"));
    headers.insert(
        "permissions-policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    headers.insert(
        "cross-origin-opener-policy",
        HeaderValue::from_static("same-origin"),
    );

    (headers, Html(body)).into_response()
}

// No agenda. Just protocol.
pub(crate) async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "macksie-core",
        "version": VERSION
    }))
}

pub(crate) async fn get_identity(State(state): State<Arc<AppState>>) -> Json<Identity> {
    Json(state.identity.clone())
}

async fn get_device(State(state): State<Arc<AppState>>) -> Json<Device> {
    Json(state.device.clone())
}

pub(crate) async fn get_network(State(state): State<Arc<AppState>>) -> Json<NetworkInfo> {
    Json(state.network.clone())
}

/// Node status through the H-05 trait boundary: identity, content stats,
/// authorization checkpoint, and delivery health — all read through the
/// four trait adapters rather than the concrete stores. This proves the
/// Keep can operate against a Node it talks to only via traits.
async fn get_node_status(State(state): State<Arc<AppState>>) -> ApiResult<Value> {
    let identity = state
        .identity_signer
        .identity()
        .await
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let device_id = state
        .identity_signer
        .device_id()
        .await
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let signing_key = state
        .identity_signer
        .signing_public_key_base64()
        .await
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let content_count = state
        .content_store
        .list_metadata()
        .await
        .map(|list| list.len())
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let checkpoint = state
        .authorization_query
        .authorization_checkpoint()
        .await
        .ok();

    let delivery_probe = state
        .event_delivery
        .deliver_checkpoint(macksie_node_api::SignedCheckpoint {
            checkpoint_id: format!("probe-{}", crate::server::util::now_unix().unwrap_or(0)),
            producer_identity: identity.clone(),
            produced_at_unix: crate::server::util::now_unix().unwrap_or(0),
            grant_count: 0,
            revocation_count: 0,
            merkle_root_hex: String::new(),
            signature_base64: String::new(),
        })
        .await
        .ok();

    Ok(Json(json!({
        "identity": identity,
        "device_id": device_id,
        "signing_key_prefix": signing_key.chars().take(8).collect::<String>(),
        "content_objects": content_count,
        "authorization_checkpoint": checkpoint.map(|cp| json!({
            "checkpoint_id": cp.checkpoint_id,
            "grant_count": cp.grant_count,
            "revocation_count": cp.revocation_count,
            "merkle_root_hex": cp.merkle_root_hex,
        })),
        "event_delivery_healthy": delivery_probe.is_some(),
    })))
}

pub(crate) fn local_ipv4() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:80").ok()?;

    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(address) if !address.is_loopback() => Some(address.to_string()),
        _ => None,
    }
}

async fn iptv_root(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DashboardQuery>,
) -> Response {
    // Same dev-only gating as `local_root`: production never embeds the
    // bearer token in a page response. The desktop application reads the
    // token from the on-disk file (0600) through the Tauri command layer.
    let bearer = query
        .dev
        .as_deref()
        .filter(|presented| state.auth.consume_dev_launch(presented))
        .map(|_| state.auth.token());

    let mut response = secured_html_with_media(IPTV_HTML, bearer.as_ref().map(AuthToken::as_str), true);
    // Browser playback needs a cookie because exposing the long-lived Core
    // bearer token to page JavaScript would weaken the local API boundary.
    // This random credential is HttpOnly, SameSite strict, short-lived, and
    // accepted only on /api/v1/iptv/catalog.
    match state.auth.create_iptv_session() {
        Ok(session) => {
            if let Ok(value) = HeaderValue::from_str(&format!(
                "macksie_iptv_session={session}; HttpOnly; SameSite=Strict; Path=/api/v1/iptv; Max-Age=1800"
            )) {
                response.headers_mut().insert(header::SET_COOKIE, value);
            }
        }
        Err(error) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, error).into_response(),
    }
    response
}

async fn iptv_catalog(
    State(_state): State<Arc<AppState>>,
    Json(request): Json<CatalogRequest>,
) -> ApiResult<Vec<Channel>> {
    fetch_catalog(&request)
        .await
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))
}

// ===== Notification handlers =====

async fn list_notifications(State(state): State<Arc<AppState>>) -> ApiResult<Vec<Notification>> {
    state
        .notifications
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn mark_notification_read(
    State(state): State<Arc<AppState>>,
    Path(notification_id): Path<String>,
) -> ApiResult<Notification> {
    state
        .notifications
        .mark_read(&notification_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

// ===== Calendar handlers =====

#[derive(Deserialize)]
struct AddCalendarEventRequest {
    title: String,
    date: String,
    #[serde(default)]
    time: String,
    #[serde(default = "default_event_kind")]
    kind: String,
    #[serde(default)]
    amount_cents: i64,
    #[serde(default)]
    recurring: String,
    #[serde(default)]
    notes: String,
}

fn default_event_kind() -> String {
    "event".to_string()
}

fn parse_event_kind(s: &str) -> EventKind {
    match s {
        "task" => EventKind::Task,
        "bill" => EventKind::Bill,
        "reminder" => EventKind::Reminder,
        "deadline" => EventKind::Deadline,
        _ => EventKind::Event,
    }
}

async fn list_calendar_events(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<SignedCalendarEvent>> {
    state
        .calendar_store
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn add_calendar_event(
    State(state): State<Arc<AppState>>,
    Json(request): Json<AddCalendarEventRequest>,
) -> ApiResult<SignedCalendarEvent> {
    state
        .calendar_store
        .add(
            &state.identity.identity,
            &state.device.device_id.to_string(),
            request.title,
            request.date,
            request.time,
            parse_event_kind(&request.kind),
            request.amount_cents,
            request.recurring,
            request.notes,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn complete_calendar_event(
    State(state): State<Arc<AppState>>,
    Path(event_id): Path<String>,
) -> ApiResult<SignedCalendarEvent> {
    state
        .calendar_store
        .complete(&event_id, &state.device_keys)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn remove_calendar_event(
    State(state): State<Arc<AppState>>,
    Path(event_id): Path<String>,
) -> ApiResult<Value> {
    state
        .calendar_store
        .remove(&event_id)
        .map(|_| Json(json!({ "status": "removed", "event_id": event_id })))
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn list_calendar_pending(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<SignedCalendarEvent>> {
    state
        .calendar_store
        .pending()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn list_calendar_bills(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<SignedCalendarEvent>> {
    state
        .calendar_store
        .bills()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    async fn response_text(response: Response) -> String {
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("read secured HTML body");
        String::from_utf8(bytes.to_vec()).expect("HTML is UTF-8")
    }

    #[tokio::test]
    async fn secured_html_nonce_authorizes_only_its_own_inline_blocks() {
        let response = secured_html(DASHBOARD_HTML, Some("private-test-token"));
        let policy = response
            .headers()
            .get(header::CONTENT_SECURITY_POLICY)
            .expect("CSP header")
            .to_str()
            .expect("CSP text")
            .to_string();
        let nonce = policy
            .split("script-src 'nonce-")
            .nth(1)
            .and_then(|rest| rest.split('\'').next())
            .expect("script nonce in policy");
        let body = response_text(response).await;

        assert!(body.contains("private-test-token"));
        assert!(body.contains(&format!("<script nonce=\"{nonce}\">")));
        assert!(body.contains(&format!("<style nonce=\"{nonce}\">")));
        assert!(!body.contains("<script>"));
        assert!(!body.contains("<style>"));
        assert!(!body.contains("onclick="));
        assert!(policy.contains("default-src 'none'"));
        assert!(policy.contains("frame-ancestors 'none'"));
    }

    #[tokio::test]
    async fn lan_pages_never_receive_the_local_bearer_token() {
        let dashboard = response_text(secured_html(LAN_HTML, None)).await;

        assert!(!dashboard.contains("window.MACKSIE_AUTH_TOKEN ="));
        assert!(!dashboard.contains("private-test-token"));
    }

    /// H-02: the production dashboard (no dev launch token) must not carry
    /// any credential. A `GET /` without a valid `?dev=` parameter is the
    /// normal production path — the response must not contain the server-
    /// side injection assignment. The variable name may still appear in
    /// the page's own JavaScript (it reads `window.MACKSIE_AUTH_TOKEN` if
    /// set), but the server must never write a value into it.
    #[tokio::test]
    async fn production_dashboard_never_embeds_a_credential() {
        let body = response_text(secured_html(DASHBOARD_HTML, None)).await;

        assert!(
            !body.contains("window.MACKSIE_AUTH_TOKEN ="),
            "production dashboard must not assign MACKSIE_AUTH_TOKEN"
        );
        // The IPTV page used to unconditionally inject the token. Verify
        // that the same secured_html(None) path produces no assignment.
        let iptv_body = response_text(secured_html(IPTV_HTML, None)).await;
        assert!(
            !iptv_body.contains("window.MACKSIE_AUTH_TOKEN ="),
            "production IPTV page must not assign MACKSIE_AUTH_TOKEN"
        );
    }

    #[test]
    fn hardened_headers_are_present() {
        let response = secured_html("<html><head></head></html>", None);
        assert_eq!(
            response.headers().get(header::X_CONTENT_TYPE_OPTIONS),
            Some(&HeaderValue::from_static("nosniff"))
        );
        assert_eq!(
            response.headers().get(header::REFERRER_POLICY),
            Some(&HeaderValue::from_static("no-referrer"))
        );
        assert_eq!(
            response.headers().get("cross-origin-opener-policy"),
            Some(&HeaderValue::from_static("same-origin"))
        );
        assert_eq!(
            response.headers().get(header::CACHE_CONTROL),
            Some(&HeaderValue::from_static("no-store, max-age=0"))
        );
    }
}
