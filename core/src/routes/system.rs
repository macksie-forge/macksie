use crate::server::AppState;
use crate::{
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
    extract::{Path, State},
    http::StatusCode,
    response::Html,
    routing::{delete, get, post},
};
use serde::Deserialize;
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

/// The deliberately small subset of this module's routes reachable from the
/// LAN listener: the phone-gateway page and the read-only health/IPTV
/// endpoints. Nothing that mutates local state.
pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(lan_root))
        .route("/api/v1/health", get(health))
        .route("/iptv", get(iptv_root))
        .route("/api/v1/iptv/catalog", post(iptv_catalog))
        .with_state(state)
}

async fn local_root(State(state): State<Arc<AppState>>) -> Html<String> {
    Html(inject_auth_bootstrap(DASHBOARD_HTML, &state.auth.token().as_str()))
}

async fn lan_root() -> Html<&'static str> {
    Html(LAN_HTML)
}

/// Injects `window.MACKSIE_AUTH_TOKEN` into a served page so the page's own
/// JavaScript can authenticate every API call. A cross-origin page can
/// never read this value (same-origin policy) nor send it (CORS preflight
/// blocks the Authorization header), so putting the token in the page does
/// not weaken the local API — it is the only way the dashboard itself is
/// allowed in.
fn inject_auth_bootstrap(page: &str, token: &str) -> String {
    let script = format!(
        "<script>window.MACKSIE_AUTH_TOKEN = {};</script>",
        serde_json::to_string(token).expect("token is JSON-safe")
    );
    page.replace("</head>", &format!("{script}\n</head>"))
}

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

pub(crate) fn local_ipv4() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:80").ok()?;

    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(address) if !address.is_loopback() => Some(address.to_string()),
        _ => None,
    }
}

async fn iptv_root(State(state): State<Arc<AppState>>) -> Html<String> {
    Html(inject_auth_bootstrap(IPTV_HTML, &state.auth.token().as_str()))
}

async fn iptv_catalog(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CatalogRequest>,
) -> ApiResult<Vec<Channel>> {
    fetch_catalog(&state.http, &request)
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
