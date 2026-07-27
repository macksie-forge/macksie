mod identity;

use axum::{extract::State, routing::get, Json, Router};
use identity::{load_identity, Identity};
use std::sync::Arc;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    let identity = load_identity();
    let shared_identity = Arc::new(identity);

    let app = Router::new()
        .route("/", get(root))
        .route("/identity", get(get_identity))
        .with_state(shared_identity);

    let address = "127.0.0.1:7331";
    let listener = TcpListener::bind(address)
        .await
        .expect("Could not start Macksie Core");

    println!("Macksie Core 0.0.1");
    println!("Listening at http://{address}");
    println!("Identity endpoint: http://{address}/identity");

    axum::serve(listener, app)
        .await
        .expect("Macksie Core server failed");
}

async fn root() -> &'static str {
    "Macksie Core is running."
}

async fn get_identity(
    State(identity): State<Arc<Identity>>,
) -> Json<Identity> {
    Json((*identity).clone())
}
