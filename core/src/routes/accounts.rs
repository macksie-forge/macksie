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
        .route("/api/v1/accounts/troll", post(troll_enter))
        .route("/api/v1/accounts/troll/challenge", post(troll_challenge))
        .route("/api/v1/accounts/troll/save", post(troll_save))
        .route("/api/v1/accounts/me", get(me))
        .route("/api/v1/wake/status", get(wake_status))
        .route("/api/v1/accounts/me/backup", get(me_backup))
        .route("/api/v1/accounts/tongue", post(set_tongue))
        .route("/api/v1/accounts/layout", post(set_layout))
        .route("/api/v1/accounts/pins", post(set_pins))
        .route("/api/v1/accounts/iptv", post(set_iptv))
        .route("/api/v1/accounts/shop", post(set_shop))
        .route("/api/v1/accounts/pulse-follows", post(set_pulse_follows))
        .route("/api/v1/accounts/invite", post(invite))
        .route("/api/v1/accounts/claim", post(claim))
        .route("/api/v1/accounts/passes", get(passes_list))
        .route("/api/v1/accounts/passes/revoke", post(passes_revoke))
        .route("/api/v1/accounts/passes/reissue", post(passes_reissue))
        .route("/api/v1/accounts/passes/short", post(passes_short))
        .route("/api/v1/door/device-join", post(device_join_create))
        .route("/api/v1/door/device-join/poll", post(device_join_poll))
        .route("/api/v1/accounts/devices", get(devices_list))
        .route("/api/v1/accounts/devices/pending", get(devices_pending))
        .route("/api/v1/accounts/devices/approve", post(devices_approve))
        .route("/api/v1/accounts/devices/deny", post(devices_deny))
        .route("/api/v1/accounts/devices/revoke", post(devices_revoke))
        .route("/api/v1/accounts/family", get(family_view))
        .route("/api/v1/accounts/family/bring-in", post(family_bring_in))
        .route("/api/v1/accounts/family/link", post(family_link))
        .route("/api/v1/accounts/family/unlink", post(family_unlink))
        .route("/api/v1/accounts/family/graduate", post(family_graduate))
        .route(
            "/api/v1/accounts/family/graduate/accept",
            post(family_graduate_accept),
        )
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

#[derive(Debug, Deserialize)]
struct TrollChallengeRequest {
    device_pubkey: String,
}

#[derive(Debug, Deserialize)]
struct TrollEnterRequest {
    device_pubkey: String,
    nonce: String,
    signature: String,
}

#[derive(Debug, Deserialize)]
struct TrollSaveRequest {
    name: String,
    password: String,
}

/// The troll road is for the machine this Core runs on. A request
/// that was carried here from somewhere else (the door relay, a
/// reverse proxy or a tunnel) may not make or enter a troll: that
/// would be open registration on the internet.
fn from_this_machine(headers: &HeaderMap) -> Result<(), ApiError> {
    const CARRIED: [&str; 5] = [
        crate::door::RELAYED_HEADER,
        "x-forwarded-for",
        "x-real-ip",
        "cf-connecting-ip",
        "forwarded",
    ];
    if CARRIED.iter().any(|name| headers.contains_key(*name)) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "A troll account is made on your own computer or phone, not from far away.",
        ));
    }
    Ok(())
}

async fn troll_challenge(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<TrollChallengeRequest>,
) -> ApiResult<RefreshChallengeResponse> {
    from_this_machine(&headers)?;
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let nonce = state
        .accounts
        .troll_challenge(&request.device_pubkey, now)
        .map_err(fail)?;
    Ok(Json(RefreshChallengeResponse { nonce }))
}

async fn troll_enter(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<TrollEnterRequest>,
) -> ApiResult<SessionResponse> {
    from_this_machine(&headers)?;
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let session = state
        .accounts
        .troll_enter(
            &request.device_pubkey,
            &request.nonce,
            &request.signature,
            now,
        )
        .map_err(fail)?;
    Ok(Json(session.into()))
}

async fn troll_save(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<TrollSaveRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (key, _family) = session_member(&state, &headers, now)?;
    let name = state
        .accounts
        .save_troll(&key, &request.name, &request.password, now)
        .map_err(fail)?;
    Ok(Json(
        json!({ "account_name": key, "display_name": name, "troll": false }),
    ))
}

#[derive(Debug, Deserialize)]
struct PassRequest {
    pass_id: String,
}

/// A pass as the giver's app receives it: the file's contents and
/// the same thing as a link.
fn pass_json(pass: &crate::accounts::Pass) -> Value {
    json!({
        "file_name": format!("{}.macksie-pass", pass.seat),
        "pass": pass,
        "link": pass.link(),
    })
}

async fn passes_list(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (member, _family) = session_member(&state, &headers, now)?;
    Ok(Json(
        json!({ "passes": state.accounts.passes(Some(&member), now) }),
    ))
}

async fn passes_revoke(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PassRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (member, _family) = session_member(&state, &headers, now)?;
    state
        .accounts
        .revoke_pass(&request.pass_id, Some(&member), now)
        .map_err(fail)?;
    Ok(Json(json!({ "ok": true })))
}

async fn passes_reissue(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PassRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (member, _family) = session_member(&state, &headers, now)?;
    let pass = state
        .accounts
        .reissue_pass(&request.pass_id, Some(&member), "", now)
        .map_err(fail)?;
    Ok(Json(pass_json(&pass)))
}

async fn passes_short(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<PassRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (member, _family) = session_member(&state, &headers, now)?;
    let code = state
        .accounts
        .add_short_code(&request.pass_id, Some(&member), now)
        .map_err(fail)?;
    Ok(Json(json!({ "short_code": code })))
}

/// The session shape the app's `SessionTokens` mirrors.
#[derive(Debug, Serialize)]
struct SessionResponse {
    account_name: String,
    display_name: String,
    troll: bool,
    device_id: Option<String>,
    access_token: String,
    refresh_token: String,
    family_id: String,
    access_expires_at_ms: u64,
    refresh_expires_at_ms: u64,
}

impl From<IssuedSession> for SessionResponse {
    fn from(session: IssuedSession) -> Self {
        SessionResponse {
            device_id: session.device_id,
            account_name: session.account_name,
            display_name: session.display_name,
            troll: session.troll,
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
    // The first-comment step of joining (Run #10, Lane C): a
    // completed activation through this door — and only that —
    // lays the new member's step in the joining store. Signing
    // in never comes near this: existing members gain no record
    // and are never asked. Best-effort beside the session: a
    // failed mark never fails the activation itself.
    if let Err(error) = state.joining.mark_new_join(&session.account_name, now) {
        eprintln!("joining: could not mark new join: {error}");
    }
    Ok(Json(session.into()))
}

async fn login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<LoginRequest>,
) -> ApiResult<SessionResponse> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let source = super::signup::request_source(&headers);
    let session = state
        .accounts
        .login(&request.username, &request.password, &source, now)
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
        "display_name": state.accounts.display_name(&account_name),
        "troll": state.accounts.is_unsaved_troll(&account_name),
        "age_band": state.accounts.age_band(&account_name, crate::accounts::year_of_unix(now)),
        "family_id": family_id,
        "tongue": tongue,
        "invites_used": invites_used,
        "invites_left": invites_left,
        "carried": state.accounts.carried(&account_name),
        "bond": state.accounts.bond_brief(&account_name),
        "layout": state.accounts.layout(&account_name),
        "arrangement": crate::arrangement::arrangement_json(&state.arrangement.for_member(&account_name)),
        "pins": state.accounts.pins(&account_name),
        "iptv": state.accounts.iptv(&account_name),
        "shop": state.accounts.shop(&account_name),
        "pulse_follows": state.accounts.pulse_follows(&account_name),
        "meet_photo": state.accounts.meet_photo(&account_name),
        "is_family": state.accounts.is_family(&account_name),
        "warning": state.accounts.warning(&account_name),
        "demotion": state.accounts.demotion(&account_name),
        "backup": state.accounts.backup_jewel(&account_name),
        "wake_secret": wake_secret,
        "wake_topic": wake_secret.as_deref().map(crate::wake::topic_for_secret),
        "wake_base_url": state.wake.base_url(),
    })))
}

/// GET /api/v1/wake/status — whether the house's wake server
/// (the knock that wakes sleeping phones) is set up and
/// answering, in words (app-gaps brief 4). The probe publishes
/// nothing and the answer carries no URL, token, or topic. It
/// also says what it cannot know: a listening phone is beyond
/// any server's answer.
async fn wake_status(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let _member = session_member(&state, &headers, now)?;
    let wake_state = state.wake.probe(&state.http, now).await;
    let (state_word, words) = match wake_state {
        crate::wake::WakeState::NotSetUp => (
            "not_set_up",
            "No wake server is set up on this house, so nothing knocks a sleeping phone awake.",
        ),
        crate::wake::WakeState::Answering => {
            ("answering", "The wake server is set up and answering.")
        }
        crate::wake::WakeState::KeyNotAccepted => (
            "key_not_accepted",
            "The wake server answers, but it does not accept this Core's key — the lock-down and the Core disagree.",
        ),
        crate::wake::WakeState::NotAnswering => (
            "not_answering",
            "The wake server is set up but not answering just now.",
        ),
    };
    Ok(Json(json!({
        "state": state_word,
        "words": words,
        "limit": "This tells you the server answers. It cannot tell you a phone is listening.",
    })))
}

/// The member's own backup standing — the same backup jewel the
/// /me answer carries, on its own road. The session names the
/// member; there is no name in the path and no way to ask about
/// anyone else: an unauthenticated caller gets the one vague 401,
/// and a signed-in member reads only their own standing (last
/// run, next run, bytes copied today, whether the holder's copy
/// is current).
async fn me_backup(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id) = session_member(&state, &headers, now)?;
    Ok(Json(state.accounts.backup_jewel(&account_name)))
}

// ---- LOG IN ONCE: devices + the family link (item (g)) ----

/// The member behind the presented access token, with the
/// device their session rides — device grants are verified
/// against THAT device's live registered key, no other.
fn session_member_device(
    state: &AppState,
    headers: &HeaderMap,
    now: u64,
) -> Result<(String, String, Option<String>), ApiError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    state
        .accounts
        .authenticate_access_with_device(token, now)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))
}

#[derive(Debug, Deserialize)]
struct DeviceJoinRequest {
    device_pubkey: String,
    #[serde(default = "default_device_class")]
    class: String,
    name: String,
}

fn default_device_class() -> String {
    "other".to_string()
}

/// A new device asks to join an account. No session — the
/// new device has none; what it gets back is the spoken
/// code, its poll secret, and ten minutes.
async fn device_join_create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<DeviceJoinRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let created = state
        .device_joins
        .create(&request.device_pubkey, &request.class, &request.name, now)
        .map_err(|message| api_error(StatusCode::BAD_REQUEST, message))?;
    Ok(Json(json!({
        "join_id": created.join_id,
        "user_code": created.user_code,
        "poll_secret": created.poll_secret,
        "expires_at": created.expires_at,
        "expires_at_ms": created.expires_at.saturating_mul(1000),
    })))
}

#[derive(Debug, Deserialize)]
struct DeviceJoinPollRequest {
    join_id: String,
    poll_secret: String,
}

/// The joining device asks how its join stands. On approval
/// the answer carries its session exactly once.
async fn device_join_poll(
    State(state): State<Arc<AppState>>,
    Json(request): Json<DeviceJoinPollRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let outcome = state
        .device_joins
        .poll(&request.join_id, &request.poll_secret, now)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    let mut answer = json!({ "status": outcome.status });
    if let Some(access) = outcome.access_token {
        answer = json!({
            "status": outcome.status,
            "account_name": outcome.account,
            "device_id": outcome.device_id,
            "access_token": access,
            "refresh_token": outcome.refresh_token,
            "family_id": outcome.session_family_id,
            "access_expires_at_ms": outcome.access_expires_at_ms,
            "refresh_expires_at_ms": outcome.refresh_expires_at_ms,
        });
    }
    Ok(Json(answer))
}

fn device_view(device: &crate::accounts::DeviceRecord, calling: Option<&str>) -> Value {
    json!({
        "id": device.id,
        "key": device.key,
        "class": device.class.label(),
        "name": device.name,
        "added_at": device.added_at,
        "added_by": device.added_by,
        "last_seen_at": device.last_seen_at,
        "revoked": device.revoked,
        "current": calling == Some(device.id.as_str()),
    })
}

/// The member's own devices, the one this session rides
/// marked as current.
async fn devices_list(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id, device_id) = session_member_device(&state, &headers, now)?;
    let current = state
        .accounts
        .session_device_id(&account_name, device_id.as_deref());
    let devices = state
        .accounts
        .devices(&account_name)
        .iter()
        .map(|device| device_view(device, current.as_deref()))
        .collect::<Vec<_>>();
    Ok(Json(json!({ "devices": devices })))
}

/// The joins waiting for this house's word: code, class,
/// name, and age. The grant binds a join to the granter's
/// own account — the code is spoken by the person holding
/// the new device, in the room.
async fn devices_pending(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id) = session_member(&state, &headers, now)?;
    // The bench's codes are credentials: spoken by the person
    // joining, typed by the approver. Founders see them (they
    // hold the house's bench); every other member sees which
    // devices wait, but never a code that is not theirs to speak
    // — a listed code would let any member approve or deny a
    // stranger's join with one tap.
    let founding = state.accounts.is_founding(&account_name);
    let pending = state
        .device_joins
        .pending(now)
        .iter()
        .map(|join| {
            json!({
                "join_id": join.join_id,
                "user_code": if founding { json!(join.user_code) } else { Value::Null },
                "class": join.class,
                "name": join.name,
                "device_pubkey": join.device_pubkey,
                "created_at": join.created_at,
                "age_seconds": now.saturating_sub(join.created_at),
                "expires_at": join.expires_at,
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(json!({ "pending": pending })))
}

#[derive(Debug, Deserialize)]
struct DeviceApproveRequest {
    user_code: String,
    signature: String,
}

/// The grant: the session device signs the join (see
/// `accounts::device_join_signed_bytes` for the exact
/// bytes), and Core verifies it against that device's LIVE
/// registered key — never a key carried in the request.
/// Wrong or absent signature, a revoked granter, an expired
/// or unknown code: plain-words refusals, and failed grants
/// count against the join until it dies.
async fn devices_approve(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<DeviceApproveRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id, device_id) = session_member_device(&state, &headers, now)?;
    let Some(join) = state.device_joins.find_by_code(&request.user_code, now) else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "That code does not match a device waiting to join — it may have expired (joins wait ten minutes) or already been answered.",
        ));
    };
    let granter_key = state
        .accounts
        .session_device_key(&account_name, device_id.as_deref())
        .ok_or_else(|| {
            api_error(
                StatusCode::FORBIDDEN,
                "This session's device no longer stands on your account, so it cannot grant a join.",
            )
        })?;
    if request.signature.trim().is_empty()
        || !crate::accounts::verify_device_join_signature(
            &granter_key,
            &join.join_id,
            &join.device_pubkey,
            &join.user_code,
            &request.signature,
        )
    {
        let _ = state.device_joins.record_attempt(&join.join_id);
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "That signature does not hold against this device's registered key — the join was not granted.",
        ));
    }
    let granter_id = state
        .accounts
        .session_device_id(&account_name, device_id.as_deref())
        .unwrap_or_else(|| "password".to_string());
    let class = crate::accounts::DeviceClass::parse(&join.class).unwrap_or_default();
    let record = state
        .accounts
        .add_device(
            &account_name,
            &join.device_pubkey,
            class,
            &join.name,
            &granter_id,
            now,
        )
        .map_err(fail)?;
    let session = state
        .accounts
        .issue_device_session(&account_name, &record.id, now)
        .map_err(fail)?;
    state
        .device_joins
        .mark_approved(
            &join.join_id,
            &account_name,
            &record.id,
            &session.access_token,
            &session.refresh_token,
            &session.family_id,
            session.access_expires_at_ms,
            session.refresh_expires_at_ms,
        )
        .map_err(|message| api_error(StatusCode::INTERNAL_SERVER_ERROR, message))?;
    Ok(Json(json!({
        "ok": true,
        "device": device_view(&record, None),
    })))
}

#[derive(Debug, Deserialize)]
struct DeviceCodeRequest {
    user_code: String,
}

/// The refusal: a waiting join is denied by code.
async fn devices_deny(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<DeviceCodeRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (_account_name, _family_id) = session_member(&state, &headers, now)?;
    let Some(join) = state.device_joins.find_by_code(&request.user_code, now) else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "That code does not match a device waiting to join.",
        ));
    };
    state
        .device_joins
        .mark_denied(&join.join_id)
        .map_err(|message| api_error(StatusCode::INTERNAL_SERVER_ERROR, message))?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
struct DeviceRevokeRequest {
    device_id: String,
}

/// Revokes one of the member's own devices: the mark lands
/// and that device's sessions die in the same save.
async fn devices_revoke(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<DeviceRevokeRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id) = session_member(&state, &headers, now)?;
    state
        .accounts
        .revoke_device(&account_name, &request.device_id, &account_name, now)
        .map_err(fail)?;
    Ok(Json(json!({ "ok": true })))
}

/// The member's family standing, both sides of the link.
async fn family_view(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id) = session_member(&state, &headers, now)?;
    let view = state
        .accounts
        .family_view(&account_name)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    Ok(Json(serde_json::to_value(view).map_err(|error| {
        api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
    })?))
}

#[derive(Debug, Deserialize)]
struct BringInRequest {
    child_name: String,
    birth_year: u32,
    #[serde(default)]
    attestation: bool,
}

/// BRING A CHILD IN (KIDS-MODE.md §1.1): the kid account is
/// born linked to the caller, and the answer carries the
/// child's own single-use activation code exactly once —
/// the child walks the same door as everyone, into the
/// family version.
async fn family_bring_in(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<BringInRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id) = session_member(&state, &headers, now)?;
    let issued = state
        .accounts
        .bring_in_child(
            &account_name,
            &request.child_name,
            request.birth_year,
            request.attestation,
            now,
        )
        .map_err(fail)?;
    Ok(Json(json!({
        "parent": account_name,
        "child": issued.invitee,
        "code": issued.code,
        "code_expires_at_ms": issued.expires_at.saturating_mul(1000),
        "pass": state
            .accounts
            .pass_for(&issued.invitee, &issued.code, "")
            .map(|pass| pass_json(&pass)),
    })))
}

#[derive(Debug, Deserialize)]
struct LinkRequest {
    child: String,
    #[serde(default)]
    attestation: bool,
}

/// A second parent appends their link, on their own
/// attestation (KIDS-MODE.md §9.3).
async fn family_link(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<LinkRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id) = session_member(&state, &headers, now)?;
    state
        .accounts
        .family_link_parent(&account_name, &request.child, request.attestation, now)
        .map_err(fail)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
struct ChildRequest {
    child: String,
}

/// A linked parent removes only their own link, instantly.
async fn family_unlink(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ChildRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id) = session_member(&state, &headers, now)?;
    state
        .accounts
        .family_unlink(&account_name, &request.child, now)
        .map_err(fail)?;
    Ok(Json(json!({ "ok": true })))
}

/// A linked parent sets the child's graduation standing;
/// the young member's own acceptance finishes it.
async fn family_graduate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ChildRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id) = session_member(&state, &headers, now)?;
    state
        .accounts
        .family_graduate(&account_name, &request.child, now)
        .map_err(fail)?;
    Ok(Json(json!({ "ok": true })))
}

/// The young member accepts their graduation: the link and
/// the class mark clear whole.
async fn family_graduate_accept(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let (account_name, _family_id) = session_member(&state, &headers, now)?;
    state
        .accounts
        .family_graduate_accept(&account_name, now)
        .map_err(fail)?;
    Ok(Json(json!({ "ok": true })))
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
        "pass": state
            .accounts
            .pass_for(&issued.invitee, &issued.code, "")
            .map(|pass| pass_json(&pass)),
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
