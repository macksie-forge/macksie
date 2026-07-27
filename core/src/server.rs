use crate::{
    config::CoreConfig,
    device::Device,
    error::AppResult,
    identity::Identity,
    message::{MessageStore, SignedMessageRequest, StoredMessage},
    pairing::{PairingApproval, PairingChallenge, PairingManager, PairingStart, TrustedDevice},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::Html,
    routing::{get, post},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::net::TcpListener;

const DASHBOARD_HTML: &str = include_str!("../web/index.html");

struct AppState {
    identity: Identity,
    device: Device,
    public_key: String,
    pairing: PairingManager,
    messages: MessageStore,
}

#[derive(Debug, Serialize)]
struct PairingInfo {
    protocol_version: u8,
    identity: String,
    display_name: String,
    device_id: String,
    device_name: String,
    device_type: String,
    public_key: String,
}

type ApiError = (StatusCode, Json<Value>);
type ApiResult<T> = Result<Json<T>, ApiError>;

pub async fn run(
    identity: Identity,
    device: Device,
    public_key: String,
    pairing: PairingManager,
    messages: MessageStore,
    config: CoreConfig,
) -> AppResult<()> {
    let state = Arc::new(AppState {
        identity,
        device,
        public_key,
        pairing,
        messages,
    });

    let app = Router::new()
        .route("/", get(root))
        .route("/health", get(health))
        .route("/identity", get(get_identity))
        .route("/device", get(get_device))
        .route("/api/v1/health", get(health))
        .route("/api/v1/identity", get(get_identity))
        .route("/api/v1/device", get(get_device))
        .route("/api/v1/pairing/info", get(get_pairing_info))
        .route("/api/v1/pairing/start", post(start_pairing))
        .route(
            "/api/v1/pairing/challenge/{code}",
            get(get_pairing_challenge),
        )
        .route("/api/v1/pairing/approve", post(approve_pairing))
        .route("/api/v1/trusted-devices", get(get_trusted_devices))
        .route("/api/v1/messages", get(get_messages).post(post_message))
        .with_state(state);

    let address = format!("{}:{}", config.listen_address, config.listen_port);

    let listener = TcpListener::bind(&address)
        .await
        .map_err(|error| format!("Could not listen on {address}: {error}"))?;

    println!("Macksie Core {}", env!("CARGO_PKG_VERSION"));
    println!("Listening at http://{address}");
    println!("Pairing: POST http://{address}/api/v1/pairing/start");
    println!("Messages: http://{address}/api/v1/messages");

    axum::serve(listener, app)
        .await
        .map_err(|error| format!("Macksie Core server failed: {error}"))
}

fn api_error(status: StatusCode, message: impl Into<String>) -> ApiError {
    (status, Json(json!({ "error": message.into() })))
}

async fn root() -> Html<&'static str> {
    Html(DASHBOARD_HTML)
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "macksie-core",
        "version": env!("CARGO_PKG_VERSION")
    }))
}

async fn get_identity(State(state): State<Arc<AppState>>) -> Json<Identity> {
    Json(state.identity.clone())
}

async fn get_device(State(state): State<Arc<AppState>>) -> Json<Device> {
    Json(state.device.clone())
}

async fn get_pairing_info(State(state): State<Arc<AppState>>) -> Json<PairingInfo> {
    Json(PairingInfo {
        protocol_version: 1,
        identity: state.identity.identity.clone(),
        display_name: state.identity.display_name.clone(),
        device_id: state.device.device_id.to_string(),
        device_name: state.device.device_name.clone(),
        device_type: state.device.device_type.clone(),
        public_key: state.public_key.clone(),
    })
}

async fn start_pairing(State(state): State<Arc<AppState>>) -> ApiResult<PairingStart> {
    state
        .pairing
        .start()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn get_pairing_challenge(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> ApiResult<PairingChallenge> {
    state
        .pairing
        .challenge(&code)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn approve_pairing(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PairingApproval>,
) -> ApiResult<TrustedDevice> {
    state
        .pairing
        .approve(request)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_trusted_devices(State(state): State<Arc<AppState>>) -> ApiResult<Vec<TrustedDevice>> {
    state
        .pairing
        .trusted_devices()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn post_message(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SignedMessageRequest>,
) -> ApiResult<StoredMessage> {
    let trusted = state
        .pairing
        .trusted_devices()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    state
        .messages
        .accept(request, &trusted)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_messages(State(state): State<Arc<AppState>>) -> ApiResult<Vec<StoredMessage>> {
    state
        .messages
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use uuid::Uuid;

    fn test_state() -> Arc<AppState> {
        let suffix = Uuid::new_v4();

        Arc::new(AppState {
            identity: Identity {
                identity: "maxwell.macksie.com".to_string(),
                node_name: "megadesk".to_string(),
                display_name: "Maxwell".to_string(),
            },
            device: Device {
                device_id: Uuid::nil(),
                device_name: "megadesk".to_string(),
                device_type: "linux-desktop".to_string(),
            },
            public_key: "test-public-key".to_string(),
            pairing: PairingManager::load_from_path(
                PathBuf::from(
                    std::env::temp_dir().join(format!("macksie-trusted-test-{suffix}.json")),
                ),
                "maxwell.macksie.com",
            )
            .expect("test pairing manager"),
            messages: MessageStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-messages-test-{suffix}.json")),
            )
            .expect("test message store"),
        })
    }

    #[tokio::test]
    async fn health_reports_ok() {
        let Json(response) = health().await;

        assert_eq!(response["status"], "ok");
        assert_eq!(response["service"], "macksie-core");
    }

    #[tokio::test]
    async fn identity_handler_returns_identity() {
        let Json(response) = get_identity(State(test_state())).await;

        assert_eq!(response.identity, "maxwell.macksie.com");
    }

    #[tokio::test]
    async fn device_handler_returns_device() {
        let Json(response) = get_device(State(test_state())).await;

        assert_eq!(response.device_name, "megadesk");
    }

    #[tokio::test]
    async fn pairing_info_returns_public_information() {
        let Json(response) = get_pairing_info(State(test_state())).await;

        assert_eq!(response.protocol_version, 1);
        assert_eq!(response.identity, "maxwell.macksie.com");
        assert_eq!(response.public_key, "test-public-key");
    }

    #[tokio::test]
    async fn pairing_start_returns_six_digit_code() {
        let Json(response) = start_pairing(State(test_state()))
            .await
            .expect("start pairing");

        assert_eq!(response.code.len(), 6);
    }

    #[tokio::test]
    async fn message_list_starts_empty() {
        let Json(messages) = get_messages(State(test_state()))
            .await
            .expect("message list");

        assert!(messages.is_empty());
    }
}
