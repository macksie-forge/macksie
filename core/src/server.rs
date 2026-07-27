use crate::{config::CoreConfig, error::AppResult, identity::Identity};
use axum::{Json, Router, extract::State, routing::get};
use std::sync::Arc;
use tokio::net::TcpListener;

pub async fn run(identity: Identity, config: CoreConfig) -> AppResult<()> {
    let shared_identity = Arc::new(identity);

    let app = Router::new()
        .route("/", get(root))
        .route("/health", get(health))
        .route("/identity", get(get_identity))
        .route("/api/v1/health", get(health))
        .route("/api/v1/identity", get(get_identity))
        .with_state(shared_identity);

    let address = format!("{}:{}", config.listen_address, config.listen_port);

    let listener = TcpListener::bind(&address)
        .await
        .map_err(|error| format!("Could not listen on {address}: {error}"))?;

    println!("Macksie Core {}", env!("CARGO_PKG_VERSION"));
    println!("Listening at http://{address}");
    println!("Health endpoint: http://{address}/api/v1/health");
    println!("Identity endpoint: http://{address}/api/v1/identity");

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

async fn get_identity(State(identity): State<Arc<Identity>>) -> Json<Identity> {
    Json((*identity).clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn health_reports_ok() {
        let Json(response) = health().await;

        assert_eq!(response["status"], "ok");
        assert_eq!(response["service"], "macksie-core");
        assert_eq!(response["version"], env!("CARGO_PKG_VERSION"));
    }

    #[tokio::test]
    async fn identity_handler_returns_identity() {
        let expected = Identity {
            identity: "maxwell.macksie.com".to_string(),
            node_name: "megadesk".to_string(),
            display_name: "Maxwell".to_string(),
        };

        let Json(actual) = get_identity(State(Arc::new(expected.clone()))).await;

        assert_eq!(actual, expected);
    }
}
