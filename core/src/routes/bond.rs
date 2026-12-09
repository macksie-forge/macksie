//! Bond and Meet-pass routes (MEET-COURTING-PROPOSAL §§2, 6, 7):
//! the two-key courting link between member accounts, the
//! Proposal inside it, and the sealed pass a member carries into
//! Meet. Local listener only, deliberately, like the accounts
//! door and Talk: there is no `lan_router` here.
//!
//! IDENTITY: every route takes the member from the accounts
//! session — the `Authorization: Bearer` access token, resolved
//! by `crate::accounts` — and acts only as that member. A request
//! names only the *other* member, never the actor, so no one can
//! ask, answer, propose, or end in another's name. These paths
//! are exempt from the node bearer <redacted> (see `is_auth_exempt`
//! in `server.rs`) for the same reason the Talk paths are: the
//! member's own access token is the credential, and it is checked
//! in every handler below (the fad4e35 precedent).
//!
//! The bond's state lives in the accounts store; these handlers
//! are only its HTTP shape, plus the two Talk deliveries the
//! design lays on the roads themselves: a proposal is delivered
//! as a message of the proposal kind in the pair's own thread,
//! and an ending leaves one system line there. `GET /bond` —
//! never the thread — is the authority on how anything stands.

use crate::{
    accounts::AccountsError,
    server::{
        AppState,
        util::{ApiError, ApiResult, api_error, now_unix},
    },
};
use axum::{
    Json, Router,
    body::Body,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::Response,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/bond", get(standing))
        .route("/api/v1/bond/ask", post(ask))
        .route("/api/v1/bond/answer", post(answer))
        .route("/api/v1/bond/end", post(end))
        .route("/api/v1/bond/propose", post(propose))
        .route("/api/v1/bond/propose/answer", post(propose_answer))
        .route("/api/v1/meet/pass", post(meet_pass))
        .route(
            "/api/v1/meet/photo",
            get(meet_photo).post(set_meet_photo),
        )
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution `/api/v1/accounts/me` performs. One vague 401 for
/// every failure, matching the accounts door: these routes must
/// not become an oracle for which tokens or names are real.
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

/// One error face per failure class (see `AccountsError`). A
/// family-class refusal is a closed door, not a malformed
/// request: 403, in plain words.
fn fail(error: AccountsError) -> ApiError {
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

#[derive(Debug, Deserialize)]
struct AskRequest {
    to: String,
}

#[derive(Debug, Deserialize)]
struct AnswerRequest {
    yes: bool,
}

#[derive(Debug, Deserialize)]
struct ProposeRequest {
    stone: String,
    /// The letter, when the proposer adds one (at most 333
    /// words — the store counts and refuses over).
    #[serde(default)]
    letter: Option<String>,
}

/// The member's own whole bond standing: their bond, their asks
/// standing in and out (each with the moment it fades), the
/// pair's standing proposal, their own proposal history, and
/// the cooldowns still running against them. Nothing about
/// anyone else.
async fn standing(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let standing = state
        .accounts
        .bond_standing(&member, now)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    Ok(Json(
        serde_json::to_value(standing).map_err(|error| {
            api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
        })?,
    ))
}

/// The first key: the session member asks the named member for
/// a bond. Every refusal is the store's plain words.
async fn ask(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AskRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let standing = state
        .accounts
        .bond_ask(&member, &request.to, now)
        .map_err(fail)?;
    Ok(Json(
        serde_json::to_value(standing).map_err(|error| {
            api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
        })?,
    ))
}

/// The second key: the asked member answers. Only the asked may
/// answer — the store knows whose record carries the incoming
/// ask, and the session names the answerer.
async fn answer(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AnswerRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let standing = state
        .accounts
        .bond_answer(&member, request.yes, now)
        .map_err(fail)?;
    Ok(Json(
        serde_json::to_value(standing).map_err(|error| {
            api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
        })?,
    ))
}

/// Either side ends the bond, quietly: no reason, no
/// announcement — only one private system line in the pair's
/// Talk thread, left here by the store's own message machinery,
/// so neither member learns it from a stranger's screen.
async fn end(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let partner = state.accounts.bond_end(&member, now).map_err(fail)?;
    state
        .talk_messages
        .send_system_line(&member, &partner, "The bond is ended.", now)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({ "ok": true, "with": partner })))
}

/// The Proposal: the store lays the record on both partners'
/// accounts, and the delivery lands here — a Talk message of
/// the proposal kind in the pair's own thread, carrying the
/// proposal's id and stone, its words the letter. Private, only
/// ever private: the pair's thread and no one else's.
async fn propose(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ProposeRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let record = state
        .accounts
        .bond_propose(&member, &request.stone, request.letter.as_deref(), now)
        .map_err(fail)?;
    let partner = state
        .accounts
        .bond_brief(&member)
        .map(|brief| brief.with)
        .ok_or_else(|| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "The proposal stands but its bond cannot be read.",
            )
        })?;
    let message = state
        .talk_messages
        .send_proposal(
            &member,
            &partner,
            &record.id,
            &record.stone,
            record.letter.as_deref().unwrap_or(""),
            now,
        )
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({
        "proposal": record,
        "message_id": message.id,
    })))
}

/// The Proposal's answer: only the partner may give it — the
/// store refuses the proposer's own answer. YES betroths the
/// bond; NO seals the proposal and the bond stays courting.
/// Nothing is announced either way, here or anywhere.
async fn propose_answer(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AnswerRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let record = state
        .accounts
        .bond_propose_answer(&member, request.yes, now)
        .map_err(fail)?;
    Ok(Json(json!({ "proposal": record })))
}

/// The member's road into Meet: a short-lived sealed pass,
/// minted by the store under the bridge word for an entered,
/// grown member's own session — and for no one else.
async fn meet_pass(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let pass = state.accounts.mint_meet_pass(&member, now).map_err(fail)?;
    Ok(Json(json!({ "pass": pass })))
}

#[derive(Debug, Deserialize)]
struct MeetPhotoQuery {
    /// Whose photo to read. Absent, the caller's own — and a
    /// member always sees their own photo sharp.
    #[serde(default)]
    member: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SetMeetPhotoRequest {
    /// The pictures-shelf path of the caller's own photo, or
    /// null to put the photo down.
    #[serde(default)]
    path: Option<String>,
}

/// Choose the caller's own Meet photo: a picture that stands
/// on this node's pictures shelf as an image. The shelf is
/// the node's owner's; a member whose photo does not stand
/// there has no Meet photo yet, and the refusal says so in
/// plain words.
async fn set_meet_photo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<SetMeetPhotoRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    if state.accounts.is_family(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Family accounts do not enter Meet — the photo is for grown members only.",
        ));
    }
    if let Some(path) = &request.path {
        let name = path.rsplit('/').next().unwrap_or(path);
        let stands = state.library.is_lit(crate::library::Shelf::Pictures)
            && state
                .library
                .resolve_bytes(crate::library::Shelf::Pictures, path)
                .is_ok()
            && crate::library::kind_for(name) == "image";
        if !stands {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "That photo does not stand on the pictures shelf.",
            ));
        }
    }
    let set = state
        .accounts
        .set_meet_photo(&member, request.path, now)
        .map_err(fail)?;
    Ok(Json(json!({ "meet_photo": set })))
}

/// Read a member's Meet photo — THE PRIVACY LADDER, IN BYTES
/// (founder rule, 2026-11-30; see `crate::meet_photo`).
///
/// The caller is a member of this node; the member named (or
/// the caller, unnamed) must have chosen a Meet photo. Then:
///
/// - the member's OWN photo is served sharp, always;
/// - another member's photo is served sharp only once the
///   pair's Talk thread holds the threshold of exchanged
///   messages, counted by the server from the thread itself;
/// - before that, the answer is the server's mosaicked
///   derivative — the sharp bytes are never in the response,
///   so no client can unblur what it was never sent.
///
/// The answer says which it served in `x-meet-photo`:
/// `sharp` or `mosaic`. Family accounts hold no Meet photo
/// and are refused the road, as at the pass.
async fn meet_photo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<MeetPhotoQuery>,
) -> Result<Response, ApiError> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let viewer = session_member(&state, &headers, now)?;
    let owner = query
        .member
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(&viewer)
        .to_string();
    if state.accounts.is_family(&owner) || !state.accounts.member_exists(&owner) {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "That member has no Meet photo.",
        ));
    }
    let Some(path) = state.accounts.meet_photo(&owner) else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "That member has no Meet photo.",
        ));
    };
    let resolved = state
        .library
        .resolve_bytes(crate::library::Shelf::Pictures, &path)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))?;
    let bytes = tokio::fs::read(&resolved).await.map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("That photo would not speak: {error}"),
        )
    })?;
    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    let content_type = crate::library::content_type_for(&name);
    let exchanged = if viewer.eq_ignore_ascii_case(&owner) {
        usize::MAX
    } else {
        state
            .talk_messages
            .exchanged_between(&viewer, &owner, now)
            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
    };
    let (served, mode) = if crate::meet_photo::may_serve_sharp(&viewer, &owner, exchanged) {
        (bytes, "sharp")
    } else {
        (
            crate::meet_photo::mosaic_photo(&bytes)
                .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
            "mosaic",
        )
    };
    let mut response = Response::new(Body::from(served));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        content_type.parse().expect("content type"),
    );
    response.headers_mut().insert(
        "x-meet-photo",
        mode.parse().expect("meet photo mode"),
    );
    Ok(response)
}
