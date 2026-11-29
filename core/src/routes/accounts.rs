//! App account routes (RESEARCH-REFRESH §4): the activation / login /
//! refresh door the phone app talks to. The domain logic lives in
//! `crate::accounts`; this module is only the HTTP shape.
//!
//! Two deliberate placement decisions, per the contract in
//! `routes/mod.rs`:
//!
//! - **Local router only, no `lan_router`.** These routes exist to be
//!   reached by the account owner's own devices; until the mesh
//!   transport step lands, the dev app reaches this API on loopback
//!   (the Android emulator via 10.0.2.2). Exposing a credential door on
//!   the raw LAN listener is a separate decision, not a default.
//! - **Auth-exempt from the dashboard bearer token** (see
//!   `is_auth_exempt` in `server.rs`). These routes ARE authentication;
//!   each carries its own credentials and the store's per-account
//!   throttling. Requiring the local dashboard token here would make
//!   the app's first-run flow impossible, which is the same reasoning
//!   as the public signup route.

use crate::{
    accounts::{AccountsError, IssuedSession},
    server::{
        AppState,
        util::{ApiError, ApiResult, api_error, now_unix},
    },
};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/accounts/activate", post(activate))
        .route("/api/v1/accounts/activate/complete", post(complete))
        .route("/api/v1/accounts/login", post(login))
        .route("/api/v1/accounts/refresh/challenge", post(challenge))
        .route("/api/v1/accounts/refresh", post(refresh))
        .route("/api/v1/accounts/logout", post(logout))
        .route("/api/v1/accounts/me", get(me))
        .route("/api/v1/accounts/tongue", post(set_tongue))
        .route("/api/v1/accounts/layout", post(set_layout))
        .route("/api/v1/accounts/pins", post(set_pins))
        .route("/api/v1/accounts/iptv", post(set_iptv))
        .route("/api/v1/accounts/shop", post(set_shop))
        .route("/api/v1/accounts/pulse-follows", post(set_pulse_follows))
        .route("/api/v1/accounts/invite", post(invite))
        .route("/api/v1/accounts/claim", post(claim))
        .with_state(state)
}

#[derive(Debug, Deserialize)]
struct ActivateRequest {
    username: String,
    code: String,
}

#[derive(Debug, Serialize)]
struct ActivateResponse {
    account_name: String,
    ticket: String,
    ticket_expires_at_ms: u64,
}

#[derive(Debug, Deserialize)]
struct CompleteRequest {
    ticket: String,
    /// A Granted Bridge claim, when the new member carries one.
    /// Absent (every client written before the bridge) activates
    /// exactly as before.
    #[serde(default)]
    claim: Option<String>,
    password: String,
    backup_email: String,
    device_pubkey: String,
}

#[derive(Debug, Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Debug, Deserialize)]
struct RefreshChallengeRequest {
    refresh_token: String,
}

#[derive(Debug, Serialize)]
struct RefreshChallengeResponse {
    nonce: String,
}

#[derive(Debug, Deserialize)]
struct RefreshRequest {
    refresh_token: String,
    nonce: String,
    signature: String,
}

#[derive(Debug, Deserialize)]
struct LogoutRequest {
    refresh_token: String,
}

#[derive(Debug, Deserialize)]
struct TongueRequest {
    tongue: String,
}

#[derive(Debug, Deserialize)]
struct LayoutRequest {
    layout: std::collections::BTreeMap<u32, String>,
}

#[derive(Debug, Deserialize)]
struct PinsRequest {
    pins: std::collections::BTreeMap<u32, String>,
}

#[derive(Debug, Deserialize)]
struct IptvRequest {
    iptv: Option<crate::accounts::IptvKeeping>,
}

#[derive(Debug, Deserialize)]
struct ShopRequest {
    shop: Option<crate::accounts::ShopKeeping>,
}

#[derive(Debug, Deserialize)]
struct PulseFollowsRequest {
    follows: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct InviteRequest {
    invitee: String,
}

/// The session shape the app's `SessionTokens` mirrors.
#[derive(Debug, Serialize)]
struct SessionResponse {
    account_name: String,
    access_token: String,
    refresh_token: String,
    family_id: String,
    access_expires_at_ms: u64,
    refresh_expires_at_ms: u64,
}

impl From<IssuedSession> for SessionResponse {
    fn from(session: IssuedSession) -> Self {
        SessionResponse {
            account_name: session.account_name,
            access_token: session.access_token,
            refresh_token: session.refresh_token,
            family_id: session.family_id,
            access_expires_at_ms: session.access_expires_at_ms,
            refresh_expires_at_ms: session.refresh_expires_at_ms,
        }
    }
}

/// One error face per failure class (see `AccountsError`). Credential
/// failures share a single generic message on purpose.
fn fail(error: AccountsError) -> (StatusCode, Json<Value>) {
    match error {
        AccountsError::Rejected => {
            api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted.")
        }
        AccountsError::Throttled {
            retry_after_seconds,
        } => api_error(
            StatusCode::TOO_MANY_REQUESTS,
            format!("Too many attempts. Wait {retry_after_seconds} seconds and try again."),
        ),
        AccountsError::Disabled => api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "This door is closed for now. Ask the founder to re-arm it.",
        ),
        AccountsError::Policy(message) => api_error(StatusCode::BAD_REQUEST, message),
        AccountsError::Forbidden(message) => api_error(StatusCode::FORBIDDEN, message),
        AccountsError::Internal(message) => api_error(StatusCode::INTERNAL_SERVER_ERROR, message),
    }
}

async fn activate(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ActivateRequest>,
) -> ApiResult<ActivateResponse> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let ticket = state
        .accounts
        .begin_activation(&request.username, &request.code, now)
        .map_err(fail)?;
    Ok(Json(ActivateResponse {
        account_name: request.username.trim().to_lowercase(),
        ticket,
        ticket_expires_at_ms: (now + 15 * 60).saturating_mul(1_000),
    }))
}

async fn complete(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CompleteRequest>,
) -> ApiResult<SessionResponse> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let session = state
        .accounts
        .complete_activation(
            &request.ticket,
            &request.password,
            &request.backup_email,
            &request.device_pubkey,
            request.claim.as_deref(),
            now,
        )
        .map_err(fail)?;
    Ok(Json(session.into()))
}

async fn login(
    State(state): State<Arc<AppState>>,
    Json(request): Json<LoginRequest>,
) -> ApiResult<SessionResponse> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let session = state
        .accounts
        .login(&request.username, &request.password, now)
        .map_err(fail)?;
    Ok(Json(session.into()))
}

async fn challenge(
    State(state): State<Arc<AppState>>,
    Json(request): Json<RefreshChallengeRequest>,
) -> ApiResult<RefreshChallengeResponse> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let nonce = state
        .accounts
        .refresh_challenge(&request.refresh_token, now)
        .map_err(fail)?;
    Ok(Json(RefreshChallengeResponse { nonce }))
}

async fn refresh(
    State(state): State<Arc<AppState>>,
    Json(request): Json<RefreshRequest>,
) -> ApiResult<SessionResponse> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let session = state
        .accounts
        .refresh(
            &request.refresh_token,
            &request.nonce,
            &request.signature,
            now,
        )
        .map_err(fail)?;
    Ok(Json(session.into()))
}

async fn logout(
    State(state): State<Arc<AppState>>,
    Json(request): Json<LogoutRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .accounts
        .logout(&request.refresh_token, now)
        .map_err(fail)?;
    Ok(Json(json!({ "ok": true })))
}

/// The member behind the presented access token — the same
/// resolution the seeds routes perform. One vague 401 for every
/// failure: this door must not become an oracle for which tokens
/// or names are real.
fn session_member(
    state: &AppState,
    headers: &HeaderMap,
    now: u64,
) -> Result<(String, String), ApiError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    state
        .accounts
        .authenticate_access(token, now)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))
}

/// Who the presented access token belongs to — the smallest possible
/// authenticated read, so clients (and tests) can prove a token works.
/// The tongue rides along: `null` until the member has answered the
/// entry ritual's first question. So does the member's giving:
/// `invites_used` / `invites_left`, counted from the same record
/// the invite path enforces, so the phone can speak the count
/// plainly before an invite is ever attempted. `invites_left` is
/// `null` for a founding member — their giving has no number.
/// And the wake: `wake_secret` (drawn on this very call if it is
/// the first), the `wake_topic` derived from it, and the
/// `wake_base_url` the Core knocks on — the phone's whole
/// subscription in one answer, given to the member's own session
/// and no one else. All three are `null` only in the shapes
/// where wakes do not exist for this house (no secret drawn is
/// impossible here — the call itself draws it; a null base
/// means the house publishes no wakes).
async fn me(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, family_id) = session_member(&state, &headers, now)?;
    let tongue = state.accounts.tongue(&account_name).flatten();
    let (invites_used, invites_left) = state
        .accounts
        .invite_counts(&account_name)
        .unwrap_or((0, Some(0)));
    let wake_secret = state.accounts.wake_secret(&account_name);
    Ok(Json(json!({
        "account_name": account_name,
        "family_id": family_id,
        "tongue": tongue,
        "invites_used": invites_used,
        "invites_left": invites_left,
        "carried": state.accounts.carried(&account_name),
        "bond": state.accounts.bond_brief(&account_name),
        "layout": state.accounts.layout(&account_name),
        "pins": state.accounts.pins(&account_name),
        "iptv": state.accounts.iptv(&account_name),
        "shop": state.accounts.shop(&account_name),
        "pulse_follows": state.accounts.pulse_follows(&account_name),
        "warning": state.accounts.warning(&account_name),
        "demotion": state.accounts.demotion(&account_name),
        "backup": state.accounts.backup_jewel(&account_name),
        "wake_secret": wake_secret,
        "wake_topic": wake_secret.as_deref().map(crate::wake::topic_for_secret),
        "wake_base_url": state.wake.base_url(),
    })))
}

/// A member gives one of their three invites. The session names the
/// inviter — no inviter name travels in the body, so nobody can
/// spend another member's invites — and the answer carries the
/// invitee's single-use activation code exactly once, for the
/// inviter's hand to carry to the invitee. The store enforces the
/// rest: only the entered may invite, names must be free and
/// well-formed, and three invites is the whole of a member's
/// giving — a founding member's giving is unnumbered.
async fn invite(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<InviteRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id) = session_member(&state, &headers, now)?;
    let issued = state
        .accounts
        .issue_invite(&account_name, &request.invitee, now)
        .map_err(fail)?;
    Ok(Json(json!({
        "inviter": account_name,
        "invitee": issued.invitee,
        "code": issued.code,
        "code_expires_at_ms": issued.expires_at.saturating_mul(1000),
    })))
}

#[derive(Debug, Deserialize)]
struct ClaimRequest {
    claim: String,
}

/// The Granted Bridge's post-entry door: a member who has already
/// entered lays the claim the Table granted their troll on their
/// account. The session names the member — no name travels in the
/// body, so a claim can only ever land on its presenter's own
/// account — and the store does the rest: the seal must verify,
/// the claim must be unspent, and it must be the member's first.
async fn claim(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ClaimRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id) = session_member(&state, &headers, now)?;
    let carried = state
        .accounts
        .redeem_claim(&account_name, &request.claim, now)
        .map_err(fail)?;
    Ok(Json(json!({
        "account_name": account_name,
        "carried": carried,
    })))
}

/// The first question of the entry ritual — "How do you speak?"
/// The member answers it for their own account only: the session
/// names the member, and no name travels in the body, so there is
/// no way to speak for anyone else.
/// The member arranges their own butterfly: the whole layout map
/// rides in one answer and is validated whole by the store (spaces
/// 22 and 33 never move). The answer is the saved map.
async fn set_layout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<LayoutRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _) = session_member(&state, &headers, now)?;
    let saved = state
        .accounts
        .set_layout(&account_name, request.layout, now)
        .map_err(fail)?;
    Ok(Json(json!({ "layout": saved })))
}

/// The member pins their phone's apps to their butterfly: the
/// whole pin map rides in one answer and is validated whole by
/// the store (never the centre, never Du's post). The answer is
/// the saved map.
async fn set_pins(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PinsRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _) = session_member(&state, &headers, now)?;
    let saved = state
        .accounts
        .set_pins(&account_name, request.pins, now)
        .map_err(fail)?;
    Ok(Json(json!({ "pins": saved })))
}

/// The member sets down their Channels keeping — their own IPTV
/// source + favourites — on their own account, so every surface
/// they sign in on finds their channels standing. The whole
/// keeping rides in one answer and is validated whole by the
/// store, in the website's own source shape. The answer is the
/// saved keeping (null when put down).
async fn set_iptv(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<IptvRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _) = session_member(&state, &headers, now)?;
    let saved = state
        .accounts
        .set_iptv(&account_name, request.iptv, now)
        .map_err(fail)?;
    Ok(Json(json!({ "iptv": saved })))
}

/// The member sets down their shop keeping — the sign, the
/// door, the listings — on their own account, so every surface
/// they sign in on finds their shop standing (PULSE.md §6).
/// The whole keeping rides in one answer and is validated
/// whole by the store; a refused shop writes nothing. The
/// answer is the saved keeping (null when put down) — the
/// keeper's own view, fulfillment notes and all, spoken only
/// to the keeper's own session.
async fn set_shop(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ShopRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _) = session_member(&state, &headers, now)?;
    let saved = state
        .accounts
        .set_shop(&account_name, request.shop, now)
        .map_err(fail)?;
    Ok(Json(json!({ "shop": saved })))
}

/// The member sets down the whole list of shops their Pulse
/// follows (PULSE.md §6): opt-in, revocable at any moment by
/// setting the list again. A troll mask is followed as
/// `troll:<mask>`. Validated whole by the store.
async fn set_pulse_follows(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PulseFollowsRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _) = session_member(&state, &headers, now)?;
    let saved = state
        .accounts
        .set_pulse_follows(&account_name, request.follows, now)
        .map_err(fail)?;
    Ok(Json(json!({ "pulse_follows": saved })))
}

async fn set_tongue(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<TongueRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id) = session_member(&state, &headers, now)?;
    state
        .accounts
        .set_tongue(&account_name, &request.tongue, now)
        .map_err(fail)?;
    Ok(Json(json!({
        "account_name": account_name,
        "tongue": state.accounts.tongue(&account_name).flatten(),
    })))
}
