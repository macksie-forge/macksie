//! THE FIELD's Core face (see `crate::game` for the game's
//! law): waystones, the rendezvous, and the Bloom.
//!
//! Member-session-bound like Talk and the location roads —
//! these paths are exempt from the node bearer <redacted> (see
//! `is_auth_exempt`) and carry their own credential, the
//! member's access token, resolved exactly the way the Bank
//! resolves it. Deliberately **no LAN router**: where members
//! play is door traffic only, like where they are.
//!
//! Two gates stand in these handlers, on top of the store's
//! own law, because they belong to other stores: the family
//! mark (item (c)'s — a family account is refused at every
//! member road, in plain words) and the Sentry flag (the
//! location store's — planting, opening, and rendezvous fixes
//! require the member's sharing to stand; the refusal is the
//! game's own words for the location store's law).
//!
//! The one anonymous road is the Bloom contribution: it
//! carries no credential on purpose (the traffic probes'
//! precedent), because nothing in it can name a member — a
//! cell and a token. It is rate-capped in the store instead.

use crate::{
    game::GameError,
    location::Position,
    server::AppState,
    server::util::{ApiResult, api_error, now_unix},
};
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/game/mine", get(mine))
        .route("/api/v1/game/stones", post(plant).get(near))
        .route("/api/v1/game/stones/open", post(open))
        .route("/api/v1/game/rendezvous", get(rendezvous_state))
        .route("/api/v1/game/rendezvous/ask", post(rendezvous_ask))
        .route("/api/v1/game/rendezvous/answer", post(rendezvous_answer))
        .route("/api/v1/game/rendezvous/fix", post(rendezvous_fix))
        .route("/api/v1/game/rendezvous/leave", post(rendezvous_leave))
        .route(
            "/api/v1/game/bloom",
            post(bloom_contribute).get(bloom_flowers),
        )
        .with_state(state)
}

type ApiError = (StatusCode, Json<Value>);

/// The member behind the presented access token — the same
/// resolution the Bank and the location roads perform. One
/// vague 401 for every failure: these routes must not become
/// an oracle for which tokens or names are real.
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

/// The family gate: the Field is a grown members' game, at
/// every road, in plain words (item (c)'s refusal shape).
fn grown(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_family(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Family accounts do not enter the Field — the game is for grown members only.",
        ));
    }
    Ok(())
}

/// The Sentry gate: the place-games open only while the
/// member shares. The words are the game store's own.
fn sharing(state: &AppState, member: &str) -> Result<(), ApiError> {
    if !state.location.sharing(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            GameError::NotSharing.to_string(),
        ));
    }
    Ok(())
}

fn fail(error: GameError) -> ApiError {
    let status = match error {
        GameError::NotSharing => StatusCode::FORBIDDEN,
        GameError::Refused(_) => StatusCode::BAD_REQUEST,
        GameError::RateLimited(_) => StatusCode::TOO_MANY_REQUESTS,
        GameError::Store(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    api_error(status, error.to_string())
}

/// Knock on a member's wake topic about the game. Spawned and
/// forgotten, exactly like the call knock: the payload is the
/// fact and nothing else (`game:stone` / `game:meet` — no
/// place, no name, no words); the game itself waits in the
/// Core, behind the member's own session.
fn knock(state: &AppState, member: &str, payload: &str) {
    if !state.wake.enabled() {
        return;
    }
    let Some(secret) = state.accounts.wake_secret(member) else {
        return;
    };
    let wake = state.wake.clone();
    let http = state.http.clone();
    let topic = crate::wake::topic_for_secret(&secret);
    let payload = payload.to_string();
    tokio::spawn(async move {
        wake.publish_payload(&http, &topic, &payload).await;
    });
}

/// A fix offered in a body: coordinates, accuracy, and the
/// fix's own time when the phone offers one — believable
/// times are taken as given; the server's clock fills the gap
/// and judges the claim (the location road's rule, shared).
#[derive(Deserialize)]
struct FixBody {
    lat: f64,
    lon: f64,
    accuracy_m: f64,
    at: Option<u64>,
}

fn fix(body: &FixBody, now: u64) -> Result<Position, ApiError> {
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
    Ok(Position {
        lat: body.lat,
        lon: body.lon,
        accuracy_m: body.accuracy_m,
        at,
    })
}

/// Who a member may ask to meet: their invite circle and
/// their bond partner — people they already have a road to.
fn partners(state: &AppState, member: &str) -> Vec<String> {
    let mut names: Vec<String> = state.accounts.invite_circle(member).unwrap_or_default();
    if let Some(brief) = state.accounts.bond_brief(member) {
        if !names.contains(&brief.with) {
            names.push(brief.with);
        }
    }
    names.retain(|name| name != member);
    names.sort();
    names
}

// ----- the room's home -----

/// The member's whole standing in the Field, in one read:
/// the Sentry flag, the pouch and the stones, the gift
/// history, who they may ask to meet, and how their
/// rendezvous stands.
async fn mine(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    grown(&state, &member)?;
    let view = state.game.mine(&member, now).map_err(fail)?;
    let rendezvous = state.game.rv_state(&member, now);
    Ok(Json(json!({
        "ok": true,
        "sharing": state.location.sharing(&member),
        "pouch": view.pouch,
        "standing": view.standing,
        "planted": view.planted,
        "received": view.received,
        "partners": partners(&state, &member),
        "rendezvous": rendezvous,
    })))
}

// ----- waystones -----

#[derive(Deserialize)]
struct PlantBody {
    kind: String,
    note: String,
    #[serde(flatten)]
    fix: FixBody,
    dwell_seconds: u64,
}

/// Plant a stone where the member stands. The Sentry flag
/// must stand; the store keeps the rest of the law.
async fn plant(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<PlantBody>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    grown(&state, &member)?;
    sharing(&state, &member)?;
    let position = fix(&body.fix, now)?;
    let stone = state
        .game
        .plant(
            &member,
            &body.kind,
            &body.note,
            position,
            body.dwell_seconds,
            now,
        )
        .map_err(fail)?;
    Ok(Json(json!({ "ok": true, "stone": stone })))
}

#[derive(Deserialize)]
struct NearQuery {
    lat: f64,
    lon: f64,
    radius_m: f64,
}

/// Standing stones near a place: kind, age, distance — never
/// the note, never the planter (the store's `StoneNear`
/// carries no such fields, so this road cannot leak them).
async fn near(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<NearQuery>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    grown(&state, &member)?;
    let stones = state
        .game
        .near(&member, query.lat, query.lon, query.radius_m, now)
        .map_err(fail)?;
    Ok(Json(json!({ "ok": true, "stones": stones })))
}

#[derive(Deserialize)]
struct OpenBody {
    id: String,
    #[serde(flatten)]
    fix: FixBody,
}

/// Open a stone: the offered fix proves the 33 paces and is
/// never stored. The planter is knocked — the fact, and
/// nothing else rides the knock.
async fn open(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<OpenBody>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    grown(&state, &member)?;
    sharing(&state, &member)?;
    let position = fix(&body.fix, now)?;
    let stone = state
        .game
        .open(&body.id, &member, position, now)
        .map_err(fail)?;
    let planter = stone.planter.clone();
    knock(&state, &planter, &crate::wake::game_stone_payload());
    Ok(Json(json!({ "ok": true, "gift": stone })))
}

// ----- the rendezvous -----

/// The member's rendezvous standing, and the compass when
/// they stand together.
async fn rendezvous_state(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    grown(&state, &member)?;
    let view = state.game.rv_state(&member, now);
    Ok(Json(json!({ "ok": true, "rendezvous": view })))
}

#[derive(Deserialize)]
struct AskBody {
    to: String,
}

/// Ask a partner to meet. The road checks the relationship —
/// circle or bond — before the store checks the standing:
/// strangers are Meet's ladder, not this game's.
async fn rendezvous_ask(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<AskBody>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    grown(&state, &member)?;
    if state.accounts.is_family(&body.to) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Family accounts do not enter the Field — the game is for grown members only.",
        ));
    }
    if !partners(&state, &member).contains(&body.to) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "You can only ask someone you already have a road to — your circle, or your bond.",
        ));
    }
    state.game.rv_ask(&member, &body.to, now).map_err(fail)?;
    knock(&state, &body.to, &crate::wake::game_meet_payload());
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct AnswerBody {
    yes: bool,
}

/// Answer a standing ask: YES opens the 33-minute window.
async fn rendezvous_answer(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<AnswerBody>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    grown(&state, &member)?;
    let partner = state.game.rv_answer(&member, body.yes, now).map_err(fail)?;
    Ok(Json(json!({ "ok": true, "partner": partner })))
}

/// Offer a fix inside the window. The Sentry flag must
/// stand — turning sharing off starves your own compass,
/// here as everywhere.
async fn rendezvous_fix(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<FixBody>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    grown(&state, &member)?;
    sharing(&state, &member)?;
    let position = fix(&body, now)?;
    state.game.rv_fix(&member, position, now).map_err(fail)?;
    Ok(Json(json!({ "ok": true })))
}

/// Leave: the wipe, now. The partner learns it on their next
/// read, exactly once — the store keeps the courtesy flag.
async fn rendezvous_leave(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    grown(&state, &member)?;
    let ended = state.game.rv_leave(&member, now);
    Ok(Json(json!({ "ok": true, "ended": ended })))
}

// ----- the bloom -----

/// Take one anonymous contribution. The body is read loosely
/// (the probes' shape): a malformed contribution is refused
/// in plain words, never half-kept.
async fn bloom_contribute(
    State(state): State<Arc<AppState>>,
    Json(body): Json<Value>,
) -> ApiResult<Value> {
    let now = now()?;
    let cell = body
        .get("cell")
        .and_then(|cell| cell.as_array())
        .and_then(|pair| Some((pair.first()?.as_i64()?, pair.get(1)?.as_i64()?)))
        .ok_or_else(|| {
            api_error(
                StatusCode::BAD_REQUEST,
                "A bloom offering names its cell — two whole numbers, nothing finer.",
            )
        })?;
    let token = body
        .get("token")
        .and_then(|token| token.as_str())
        .ok_or_else(|| {
            api_error(
                StatusCode::BAD_REQUEST,
                "A bloom offering carries its token.",
            )
        })?;
    state
        .game
        .bloom_contribute(cell, token, now)
        .map_err(fail)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct BloomQuery {
    lat: f64,
    lon: f64,
    radius_m: f64,
}

/// Flowers near a place: bloomed cell centres, and nothing
/// else — below k a cell is absent, which is the whole of
/// what anyone learns.
async fn bloom_flowers(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<BloomQuery>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    grown(&state, &member)?;
    let flowers = state
        .game
        .bloom_flowers(query.lat, query.lon, query.radius_m, now)
        .map_err(fail)?;
    let flowers: Vec<Value> = flowers
        .into_iter()
        .map(|(lat, lon)| json!({ "lat": lat, "lon": lon }))
        .collect();
    Ok(Json(json!({ "ok": true, "flowers": flowers })))
}
