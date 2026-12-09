//! LOCATION SHARING's Core face (see `crate::location` for the
//! consent law the store keeps): the member's own switch, their
//! published position, and the circle's positions.
//!
//! Member-session-bound like Talk and the Bank — these paths are
//! exempt from the node bearer <redacted> (see `is_auth_exempt`) and
//! carry their own credential, the member's access token,
//! resolved exactly the way the Bank resolves it. Deliberately
//! **no LAN router**: where a member is, is door traffic only.
//!
//! The audience rule is enforced here as well as in the store:
//! the circle read asks the accounts store for the viewer's
//! invite circle and nothing else — a name outside the circle is
//! never looked up, so it can never leak.

use crate::{
    location::PublishError,
    server::AppState,
    server::util::{ApiResult, api_error, now_unix},
};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/location/share", post(share))
        .route("/api/v1/location/publish", post(publish))
        .route("/api/v1/location/circle", get(circle))
        .route("/api/v1/location/me", get(me))
        .with_state(state)
}

type ApiError = (StatusCode, Json<serde_json::Value>);

/// The member behind the presented access token — the same
/// resolution the Bank performs. One vague 401 for every failure:
/// these routes must not become an oracle for which tokens or
/// names are real.
fn session_member(state: &AppState, headers: &HeaderMap, now: u64) -> Result<String, ApiError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    let (account_name, _family_id) = state
        .accounts
        .authenticate_access(token, now)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    Ok(account_name)
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn position_json(position: crate::location::Position) -> serde_json::Value {
    serde_json::json!({
        "lat": position.lat,
        "lon": position.lon,
        "accuracy_m": position.accuracy_m,
        "at": position.at,
    })
}

fn own_state(state: &AppState, member: &str) -> serde_json::Value {
    serde_json::json!({
        "ok": true,
        "sharing": state.location.sharing(member),
        "position": state.location.own_position(member).map(position_json),
    })
}

#[derive(Deserialize)]
struct ShareBody {
    on: bool,
}

/// The member's own hand on the switch. Turning off wipes the
/// stored position in the same store write (see `crate::location`).
async fn share(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<ShareBody>,
) -> ApiResult<serde_json::Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    state
        .location
        .set_sharing(&member, body.on)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(own_state(&state, &member)))
}

#[derive(Deserialize)]
struct PublishBody {
    lat: f64,
    lon: f64,
    accuracy_m: f64,
    /// The fix's own time, when the phone offers one. Believable
    /// times are taken as given; the server's clock fills the gap
    /// and judges the claim (a fix from next week, or from last
    /// month, is not a position — it is a story).
    at: Option<u64>,
}

/// Offer a position. The store accepts it only while the
/// member's sharing stands; while it does not, this is a 403 and
/// nothing is kept.
async fn publish(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<PublishBody>,
) -> ApiResult<serde_json::Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let at = match body.at {
        Some(at) if at <= now + 600 && at + 7 * 86_400 >= now => at,
        Some(_) => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "That time is not believable.",
            ));
        }
        None => now,
    };
    let position = crate::location::Position {
        lat: body.lat,
        lon: body.lon,
        accuracy_m: body.accuracy_m,
        at,
    };
    state.location.publish(&member, position).map_err(|error| {
        let status = match error {
            PublishError::NotSharing => StatusCode::FORBIDDEN,
            PublishError::Invalid(_) => StatusCode::BAD_REQUEST,
            PublishError::Store(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        api_error(status, error.to_string())
    })?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "position": position_json(position),
    })))
}

/// The positions the viewer may see: their invite circle's
/// sharing members, latest fix each. Everyone else — and every
/// circle member who is off or silent — is simply absent.
async fn circle(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<serde_json::Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let circle = state.accounts.invite_circle(&member).unwrap_or_default();
    let people: Vec<serde_json::Value> = state
        .location
        .visible_positions(&circle)
        .into_iter()
        .map(|(name, position)| {
            let mut entry = position_json(position);
            entry["name"] = serde_json::Value::String(name);
            entry
        })
        .collect();
    Ok(Json(serde_json::json!({
        "ok": true,
        "people": people,
    })))
}

/// The member's own standing: the flag, their kept position (if
/// any), and the names of their circle — the whole of who can
/// see them while they share, so the app can say it plainly.
async fn me(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<serde_json::Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let mut view = own_state(&state, &member);
    view["visible_to"] = serde_json::json!(
        state.accounts.invite_circle(&member).unwrap_or_default()
    );
    Ok(Json(view))
}
