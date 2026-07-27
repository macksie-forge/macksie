use crate::{config::CoreConfig, device::Device, error::AppResult, identity::Identity};
use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;
use std::sync::Arc;
use tokio::net::TcpListener;

#[derive(Clone)]
struct AppState {
    identity: Identity,
    device: Device,
    public_key: String,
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

pub async fn run(
    identity: Identity,
    device: Device,
    public_key: String,
    config: CoreConfig,
) -> AppResult<()> {
    let state = Arc::new(AppState {
        identity,
        device,
        public_key,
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
        .with_state(state);

    let address = format!("{}:{}", config.listen_address, config.listen_port);

    let listener = TcpListener::bind(&address)
        .await
        .map_err(|error| format!("Could not listen on {address}: {error}"))?;

    println!("Macksie Core {}", env!("CARGO_PKG_VERSION"));
    println!("Listening at http://{address}");
    println!("Pairing info: http://{address}/api/v1/pairing/info");

    axum::serve(listener, app)
        .await
        .map_err(|error| format!("Macksie Core server failed: {error}"))
}

async fn root() -> &'static str {
    "Macksie Core is running."
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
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

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn test_state() -> Arc<AppState> {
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
        })
    }

    #[tokio::test]
    async fn health_reports_ok() {
        let Json(response) = health().await;

        assert_eq!(response["status"], "ok");
        assert_eq!(response["service"], "macksie-core");
        assert_eq!(response["version"], env!("CARGO_PKG_VERSION"));
    }

    #[tokio::test]
    async fn identity_handler_returns_identity() {
        let Json(response) = get_identity(State(test_state())).await;

        assert_eq!(response.identity, "maxwell.macksie.com");
        assert_eq!(response.node_name, "megadesk");
    }

    #[tokio::test]
    async fn device_handler_returns_device() {
        let Json(response) = get_device(State(test_state())).await;

        assert_eq!(response.device_name, "megadesk");
        assert_eq!(response.device_type, "linux-desktop");
    }

    #[tokio::test]
    async fn pairing_info_contains_public_device_identity() {
        let Json(response) = get_pairing_info(State(test_state())).await;

        assert_eq!(response.protocol_version, 1);
        assert_eq!(response.identity, "maxwell.macksie.com");
        assert_eq!(response.device_name, "megadesk");
        assert_eq!(response.public_key, "test-public-key");
    }
}
