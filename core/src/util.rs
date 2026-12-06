use crate::{error::AppResult, server::AppState};
use axum::{Json, http::StatusCode};
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};

/// The response envelope every HTTP handler returns errors with: an HTTP
/// status plus a JSON body of the shape `{ "error": "..." }`.
pub type ApiError = (StatusCode, Json<Value>);

/// The Cargo package version, published once so every surface (health
/// endpoint, startup banner, logs) reports the same value.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The success shape every JSON HTTP handler returns. `Json<T>` on `Ok`,
/// the shared `ApiError` envelope on `Err`.
pub type ApiResult<T> = Result<Json<T>, ApiError>;

/// Builds the shared `{ "error": message }` error response. Every route
/// module uses this so error shapes stay identical across the API.
pub fn api_error(status: StatusCode, message: impl Into<String>) -> ApiError {
    (status, Json(json!({ "error": message.into() })))
}

/// Current Unix time in seconds, as `AppResult` so a clock behind the epoch
/// surfaces as a real error instead of wrapping around silently. This is the
/// one shared clock for every handler that timestamps state.
pub fn now_unix() -> AppResult<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| format!("System clock is before Unix epoch: {error}"))
}

/// Uses `requested` when it's non-zero (a caller-supplied timestamp), else
/// falls back to the current clock. Keeps optional timestamp fields
/// honest instead of inventing values.
pub fn unix_now_or(requested: u64) -> u64 {
    if requested != 0 {
        return requested;
    }

    now_unix().unwrap_or(0)
}

/// Looks up a trusted device's public key by device ID, so a signed LAN
/// request can be verified against the key this Core actually issued to
/// that device at pairing time. Returns the shared `ApiError` shape so
/// handlers can `?` it directly.
pub fn trusted_device_public_key(state: &AppState, device_id: &str) -> Result<String, ApiError> {
    let trusted = state
        .pairing
        .trusted_devices()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    trusted
        .iter()
        .find(|device| device.device_id == device_id)
        .map(|device| device.public_key.clone())
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "Sender device is not trusted"))
}
