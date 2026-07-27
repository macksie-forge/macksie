use crate::{config::CoreConfig, device::Device, error::AppResult, identity::Identity};
use axum::{Json, Router, extract::State, routing::get};
use std::sync::Arc;
use tokio::net::TcpListener;

#[derive(Clone)]
struct AppState {
    identity: Identity,
    device: Device,
}

pub async fn run(identity: Identity, device: Device, config: CoreConfig) -> AppResult<()> {
    let state = Arc::new(AppState { identity, device });

    let app = Router::new()
        .route("/", get(root))
        .route("/health", get(health))
        .route("/identity", get(get_identity))
        .route("/device", get(get_device))
        .route("/api/v1/health", get(health))
        .route("/api/v1/identity", get(get_identity))
        .route("/api/v1/device", get(get_device))
        .with_state(state);

    let address = format!("{}:{}", config.listen_address, config.listen_port);

    let listener = TcpListener::bind(&address)
        .await
        .map_err(|error| format!("Could not listen on {address}: {error}"))?;

    println!("Macksie Core {}", env!("CARGO_PKG_VERSION"));
    println!("Listening at http://{address}");
    println!("Identity: http://{address}/api/v1/identity");
    println!("Device: http://{address}/api/v1/device");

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
}
