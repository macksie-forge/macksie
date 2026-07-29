use crate::registry::{Directory, DirectoryEntry, DirectoryRegistration};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::net::TcpListener;

type ApiError = (StatusCode, Json<Value>);
type ApiResult<T> = Result<Json<T>, ApiError>;

pub async fn run(directory: Directory, listen_address: String, listen_port: u16) -> Result<(), String> {
    let address = format!("{listen_address}:{listen_port}");
    let state = Arc::new(directory);

    let listener = TcpListener::bind(&address)
        .await
        .map_err(|error| format!("Could not listen on {address}: {error}"))?;

    println!("Macksie Directory {}", env!("CARGO_PKG_VERSION"));
    println!("Listening on http://{address}");

    let router = Router::new()
        .route("/api/v1/health", get(health))
        .route(
            "/api/v1/directory/{identity}",
            get(lookup_identity).put(register_identity),
        )
        .route(
            "/api/v1/directory/{identity}/devices",
            get(list_identity_devices),
        )
        .with_state(state);

    axum::serve(listener, router)
        .await
        .map_err(|error| format!("Macksie Directory failed: {error}"))
}

fn api_error(status: StatusCode, message: impl Into<String>) -> ApiError {
    (status, Json(json!({ "error": message.into() })))
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "macksie-directory",
        "version": env!("CARGO_PKG_VERSION")
    }))
}

async fn register_identity(
    State(directory): State<Arc<Directory>>,
    Path(identity): Path<String>,
    Json(mut request): Json<DirectoryRegistration>,
) -> ApiResult<DirectoryEntry> {
    if request.identity != identity {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "identity in the URL must match the identity in the request body",
        ));
    }

    request.identity = identity;

    directory
        .register(request)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn lookup_identity(
    State(directory): State<Arc<Directory>>,
    Path(identity): Path<String>,
) -> ApiResult<DirectoryEntry> {
    match directory
        .lookup(&identity)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
    {
        Some(entry) => Ok(Json(entry)),
        None => Err(api_error(StatusCode::NOT_FOUND, "Unknown identity")),
    }
}

/// Every currently-registered device for an identity — used by a person's
/// own devices to find each other for multi-device sync.
async fn list_identity_devices(
    State(directory): State<Arc<Directory>>,
    Path(identity): Path<String>,
) -> ApiResult<Vec<DirectoryEntry>> {
    directory
        .list_devices(&identity)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}
