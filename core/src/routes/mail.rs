//! Mail routes — the member's letters, read and written through
//! the home Core (design: the mail stand-up of 2026-11-28, reader
//! added the same day).
//!
//! The letters themselves live on the kingdom's mail server; the
//! Core is only the road (see `crate::mail`). Every handler resolves
//! the member from the accounts access token — the `session_member`
//! pattern of `routes::boards` — and acts only as that member, with
//! that member's own mail key. A member whose mail is not tied gets
//! the plain truth (`mail_set: false` on the list, the same words
//! as an error on read/send) — never invented letters.
//!
//! Session-bound like the antechamber, so these paths are exempt
//! from the node bearer <redacted> (see `is_auth_exempt` in
//! `server.rs`). Exact paths only. The mail password never appears
//! in any response or log.

use crate::mail;
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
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
        .route("/api/v1/mail", get(list_letters))
        .route("/api/v1/mail/read", get(read_letter))
        .route("/api/v1/mail/send", post(send_letter))
        .with_state(state)
}

/// The member behind the presented access token — one vague 401
/// for every failure, exactly as the boards speak.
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

/// The Hunt's freeze, enforced on this speaking road
/// (MODERATION.md §4.2): a frozen account may read, and may
/// appeal, but may not speak until the Table has reviewed
/// its case. The sentence is the Table's own, spoken whole
/// and the same on every speaking road in the kingdom.
fn require_unfrozen(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_frozen(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table — the members who review safety cases — has reviewed it.",
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
struct ListQuery {
    folder: Option<String>,
    limit: Option<usize>,
}

async fn list_letters(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    if state.mail.credential_for(&member).is_none() {
        return Ok(Json(json!({
            "member": member,
            "mail_set": false,
            "letters": [],
        })));
    }
    let folder = query.folder.unwrap_or_else(|| "INBOX".to_string());
    let limit = query.limit.unwrap_or(30);
    let address = mail::mail_address(&member)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error.to_string()))?;
    let letters = mail::list_letters(&state.mail, &member, &folder, limit)
        .await
        .map_err(|error| {
            if error.starts_with("That folder does not stand") {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_GATEWAY, error)
            }
        })?;
    let letters: Vec<Value> = letters
        .iter()
        .map(|letter| {
            json!({
                "uid": letter.uid,
                "from": letter.from,
                "subject": letter.subject,
                "date_unix": letter.date_unix,
                "seen": letter.seen,
                "has_attachment": letter.has_attachment,
            })
        })
        .collect();
    Ok(Json(json!({
        "member": member,
        "address": address,
        "mail_set": true,
        "folder": folder,
        "letters": letters,
    })))
}

#[derive(Deserialize)]
struct ReadQuery {
    uid: Option<u32>,
    folder: Option<String>,
}

async fn read_letter(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<ReadQuery>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let uid = query
        .uid
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "A letter is read by its number."))?;
    let folder = query.folder.unwrap_or_else(|| "INBOX".to_string());
    let letter = mail::read_letter(&state.mail, &member, &folder, uid)
        .await
        .map_err(|error| {
            if error == mail::UNSET_WORDS {
                api_error(StatusCode::BAD_REQUEST, error)
            } else if error.starts_with("No letter stands") {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_GATEWAY, error)
            }
        })?;
    Ok(Json(json!({
        "member": member,
        "uid": uid,
        "from": letter.from,
        "to": letter.to,
        "subject": letter.subject,
        "date_unix": letter.date_unix,
        "text": letter.text,
        "from_html": letter.from_html,
    })))
}

#[derive(Deserialize)]
struct SendBody {
    to: String,
    subject: String,
    body: String,
}

async fn send_letter(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<SendBody>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    // The family version's contact rule (KIDS-MODE.md §§2–3):
    // a kid's letters stay inside the kingdom, with family and
    // approved friends only — no outside addresses — and a
    // grown-up who is not a linked parent has no channel to a
    // kid, by letter any more than by Talk. The address that
    // names a kingdom member is that member's own address
    // (`<name>@macksie.com`, `crate::mail::mail_address`); any
    // other address is outside the kingdom. The one helper
    // (`crate::friends::contact_allowed`) is asked exactly as
    // Talk asks it.
    {
        let to = body.to.trim().to_lowercase();
        let kingdom_member = to
            .strip_suffix("@macksie.com")
            .map(|local| local.trim().to_string())
            .filter(|local| state.accounts.member_exists(local));
        let allowed = match &kingdom_member {
            Some(recipient) => {
                crate::friends::contact_allowed(&state.accounts, &state.friends, &member, recipient)
            }
            None => !state.accounts.is_family(&member),
        };
        if !allowed {
            return Err(api_error(
                StatusCode::FORBIDDEN,
                crate::friends::CONTACT_WORDS,
            ));
        }
    }
    let from = mail::send_letter(&state.mail, &member, &body.to, &body.subject, &body.body)
        .await
        .map_err(|error| {
            if error == mail::UNSET_WORDS {
                api_error(StatusCode::BAD_REQUEST, error)
            } else if error.starts_with("That") || error.starts_with("A subject") {
                api_error(StatusCode::BAD_REQUEST, error)
            } else {
                api_error(StatusCode::BAD_GATEWAY, error)
            }
        })?;
    Ok(Json(json!({
        "member": member,
        "sent": true,
        "from": from,
        "to": body.to.trim(),
    })))
}
