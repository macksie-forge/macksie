use axum::{extract::State, routing::get, Json, Router};
use serde::{Deserialize, Serialize};
use std::{env, fs, path::PathBuf, sync::Arc};
use tokio::net::TcpListener;

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Identity {
    identity: String,
    node_name: String,
    display_name: String,
}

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

fn load_identity() -> Identity {
    let home = env::var("HOME").expect("HOME environment variable is not set");

    let config_path = PathBuf::from(home)
        .join(".config")
        .join("macksie")
        .join("identity.json");

    let config_text = fs::read_to_string(&config_path).unwrap_or_else(|error| {
        panic!("Could not read {}: {}", config_path.display(), error)
    });

    serde_json::from_str(&config_text).unwrap_or_else(|error| {
        panic!("Invalid identity file {}: {}", config_path.display(), error)
    })
}

async fn root() -> &'static str {
    "Macksie Core is running."
}

async fn get_identity(
    State(identity): State<Arc<Identity>>,
) -> Json<Identity> {
    Json((*identity).clone())
}
