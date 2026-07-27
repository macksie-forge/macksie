use crate::{config::CoreConfig, identity::Identity};
use axum::{Json, Router, extract::State, routing::get};
use std::sync::Arc;
use tokio::net::TcpListener;

pub async fn run(identity: Identity, config: CoreConfig) {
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
        .expect("Could not start Macksie Core");

    println!("Macksie Core 0.0.1");
    println!("Listening at http://{address}");
    println!("Identity endpoint: http://{address}/api/v1/identity");

    axum::serve(listener, app)
        .await
        .expect("Macksie Core server failed");
}

async fn root() -> &'static str {
    "Macksie Core is running."
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": "macksie-core",
        "version": "0.0.1"
    }))
}

async fn get_identity(State(identity): State<Arc<Identity>>) -> Json<Identity> {
    Json((*identity).clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn health_handler_reports_ok() {
        let Json(response) = health().await;

        assert_eq!(response["status"], "ok");
        assert_eq!(response["service"], "macksie-core");
        assert_eq!(response["version"], "0.0.1");
    }

    #[tokio::test]
    async fn identity_handler_returns_identity() {
        let identity = Arc::new(Identity {
            identity: "maxwell.macksie.com".to_string(),
            node_name: "megadesk".to_string(),
            display_name: "Maxwell".to_string(),
        });

        let Json(response) = get_identity(State(identity)).await;

        assert_eq!(response.identity, "maxwell.macksie.com");
        assert_eq!(response.node_name, "megadesk");
        assert_eq!(response.display_name, "Maxwell");
    }
}
