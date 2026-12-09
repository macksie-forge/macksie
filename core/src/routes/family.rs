//! The family version's roads (KIDS-MODE.md §§1.2, 2, 3, 5 —
//! the family-version mode item, Core half): friends between
//! kids with a parent's yes on each side, the THIS FEELS BAD
//! reports and their stones, the parent dashboard, a
//! parent's hand on their child's Drawer pins (space 30),
//! and a parent's hand on their child's butterfly
//! arrangement (Modules Plan Wave 1: quiet and pins are the
//! parent's to choose, and the parent's reset stands).
//!
//! Every handler resolves the member from the accounts access
//! token (the houses roads' `session_member` pattern) and acts
//! only as that member. The paths are registered auth-exempt in
//! the local router's fail-closed set, like the houses roads:
//! the member token is the credential, checked in every handler.
//! Local listener only.
//!
//! The dashboard answers WITHOUT a creations field on purpose:
//! the widening ladder (§4) is a later slice, and its store is
//! not invented here. What the dashboard carries is contacts,
//! reports, the approvals queue, and the child's pins (§1.2).
//!
//! Nothing here is indexed and no answer feeds a search
//! surface: a kid's contacts, reports, and pins are read by
//! the kid and their linked parents, and by no one else.

use crate::friends::{connection_json, is_linked_parent};
use crate::kid_reports::report_json;
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/family/friends", get(list_friends))
        .route("/api/v1/family/friends/request", post(request_friend))
        .route("/api/v1/family/friends/approve", post(approve_friend))
        .route("/api/v1/family/friends/end", post(end_friend))
        .route(
            "/api/v1/family/reports",
            get(list_reports).post(create_report),
        )
        .route("/api/v1/family/reports/{id}/state", post(set_report_state))
        .route("/api/v1/family/dashboard", get(dashboard))
        .route("/api/v1/family/pins", post(set_child_pins))
        .route("/api/v1/family/arrangement", post(set_child_arrangement))
        .with_state(state)
}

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

fn member(state: &AppState, headers: &HeaderMap) -> Result<(String, u64), ApiError> {
    let now = now()?;
    let member = session_member(state, headers, now)?;
    Ok((member, now))
}

/// Best-effort social notification (run #8, lane B): a failed
/// push never fails the friend action that caused it, and no
/// one is notified of their own act. Summaries and payloads
/// carry names only — never content bodies.
#[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
fn notify_once(
    state: &AppState,
    owner: &str,
    actor: &str,
    kind: &str,
    summary: String,
    payload: Value,
    dedupe_key: &str,
    now: u64,
) {
    if owner.trim().eq_ignore_ascii_case(actor.trim()) {
        return;
    }
    if let Err(error) = state.notifications.push_once(
        owner,
        kind.to_string(),
        actor.to_string(),
        summary,
        payload,
        now,
        dedupe_key,
    ) {
        eprintln!("family: could not push {kind} notification: {error}");
    }
}

fn bad_request(error: String) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, error)
}

fn server_error(error: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

/// A friend-store error shaped for the roads: the no-oracle
/// sentence is a 404, and every other plain refusal is a 400.
fn friend_error(error: String) -> ApiError {
    if error == crate::friends::NO_SUCH_FRIENDSHIP {
        api_error(StatusCode::NOT_FOUND, error)
    } else {
        bad_request(error)
    }
}

/// A report-store error shaped for the roads: the no-oracle
/// sentence is a 404, the Table sentence is a 403, and every
/// other plain refusal is a 400.
fn report_error(error: String) -> ApiError {
    if error == crate::kid_reports::NO_SUCH_REPORT {
        api_error(StatusCode::NOT_FOUND, error)
    } else if error == crate::kid_reports::TABLE_WORDS {
        api_error(StatusCode::FORBIDDEN, error)
    } else {
        bad_request(error)
    }
}

fn no_such_child() -> ApiError {
    api_error(StatusCode::NOT_FOUND, "No such child.")
}

/// The children this member is a linked parent of, as the
/// accounts store reads them.
fn linked_children(state: &AppState, member: &str) -> Vec<String> {
    state
        .accounts
        .family_view(member)
        .map(|view| {
            view.children
                .iter()
                .map(|child| child.child.clone())
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------------
// Friends (§3)
// ---------------------------------------------------------------------

#[derive(Deserialize)]
struct OtherRequest {
    other: String,
}

/// Ask for a friend: the caller is a kid, the other is a kid.
async fn request_friend(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<OtherRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let connection = state
        .friends
        .request(&state.accounts, &member, &request.other, now)
        .map_err(friend_error)?;
    // The asked child hears of the ask (best-effort). The store
    // refuses a duplicate standing request, so a repeat ask
    // errors above and never reaches this push; the dedupe key
    // is the connection's own stable id.
    notify_once(
        &state,
        &connection.b,
        &member,
        "friend_request",
        format!("{member} asked to be friends"),
        json!({ "from": member }),
        &format!("friend_request:{}", connection.id),
        now,
    );
    Ok(Json(connection_json(&connection)))
}

#[derive(Deserialize)]
struct IdRequest {
    id: String,
}

/// Say yes for your child's side: a linked parent of either
/// child. A parent linked to neither side learns nothing.
async fn approve_friend(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<IdRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let connection = state
        .friends
        .approve(&state.accounts, &member, &request.id, now)
        .map_err(friend_error)?;
    // Approval is per side, by a linked parent: the friendship
    // stands only when both sides have said yes. The original
    // requester hears of it at exactly that completing moment —
    // the store refuses an approve on a standing friendship, so
    // this transition fires once. The actor named is the parent
    // whose hand completed it.
    if connection.state == crate::friends::FriendState::Friends {
        notify_once(
            &state,
            &connection.requested_by,
            &member,
            "friend_accepted",
            format!("{member} accepted your friend request"),
            json!({ "from": member }),
            &format!("friend_accepted:{}", connection.id),
            now,
        );
    }
    Ok(Json(connection_json(&connection)))
}

/// End a connection: a linked parent of either side, at once.
async fn end_friend(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<IdRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let connection = state
        .friends
        .end(&state.accounts, &member, &request.id, now)
        .map_err(friend_error)?;
    Ok(Json(connection_json(&connection)))
}

/// Read the friend roads from where the caller stands: a kid
/// reads their standing friends and their pending requests,
/// with the sides' approvals in plain fields; a linked parent
/// reads the approvals queue across their linked kids, and
/// each kid's standing friends with who approved and when —
/// the dashboard's Contacts (§1.2). A member who is neither
/// reads empty lists.
async fn list_friends(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    if state.accounts.is_family(&member) {
        let connections = state
            .friends
            .connections_for(&member)
            .map_err(server_error)?;
        let friends: Vec<Value> = connections
            .iter()
            .filter(|connection| connection.state == crate::friends::FriendState::Friends)
            .map(connection_json)
            .collect();
        let pending: Vec<Value> = connections
            .iter()
            .filter(|connection| connection.state == crate::friends::FriendState::Pending)
            .map(connection_json)
            .collect();
        return Ok(Json(json!({ "friends": friends, "pending": pending })));
    }
    let children = linked_children(&state, &member);
    let queue = state
        .friends
        .pending_for_children(&children)
        .map_err(server_error)?;
    let approvals: Vec<Value> = queue.iter().map(connection_json).collect();
    let mut contacts = Vec::new();
    for child in &children {
        let connections = state.friends.connections_for(child).map_err(server_error)?;
        let friends: Vec<Value> = connections
            .iter()
            .filter(|connection| connection.state == crate::friends::FriendState::Friends)
            .map(connection_json)
            .collect();
        contacts.push(json!({ "child": child, "friends": friends }));
    }
    Ok(Json(
        json!({ "approvals": approvals, "contacts": contacts }),
    ))
}

// ---------------------------------------------------------------------
// Reports — THIS FEELS BAD (§5)
// ---------------------------------------------------------------------

#[derive(Deserialize)]
struct ReportRequest {
    subject_kind: String,
    subject_ref: String,
    #[serde(default)]
    why: String,
}

/// The tap: a kid reports a thing that feels bad.
async fn create_report(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ReportRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let report = state
        .kid_reports
        .create(
            &state.accounts,
            &member,
            &request.subject_kind,
            &request.subject_ref,
            &request.why,
            now,
        )
        .map_err(report_error)?;
    Ok(Json(report_json(&report)))
}

/// Read the reports from where the caller stands: a kid reads
/// their own stones; a linked parent reads the reports their
/// linked kids made and the reports about their kids (the
/// plain subject match the store keeps). Anyone else reads
/// empty lists — a kid's reports are not a public surface.
async fn list_reports(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    if state.accounts.is_family(&member) {
        let mine = state
            .kid_reports
            .reports_by(&member)
            .map_err(server_error)?;
        let mine: Vec<Value> = mine.iter().map(report_json).collect();
        return Ok(Json(json!({ "reports": mine })));
    }
    let children = linked_children(&state, &member);
    let mut made = Vec::new();
    for child in &children {
        let reports = state.kid_reports.reports_by(child).map_err(server_error)?;
        made.extend(reports.iter().map(report_json));
    }
    let about = state
        .kid_reports
        .reports_about(&children)
        .map_err(server_error)?;
    let about: Vec<Value> = about.iter().map(report_json).collect();
    Ok(Json(json!({ "made": made, "about": about })))
}

#[derive(Deserialize)]
struct StateRequest {
    state: String,
}

/// Move a report's stone: the Table's hand only.
async fn set_report_state(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<StateRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let report = state
        .kid_reports
        .set_state(&state.table, &member, &id, &request.state, now)
        .map_err(report_error)?;
    Ok(Json(report_json(&report)))
}

// ---------------------------------------------------------------------
// The parent dashboard (§1.2) and the Drawer pins (§2, space 30)
// ---------------------------------------------------------------------

#[derive(Deserialize)]
struct DashboardQuery {
    child: Option<String>,
}

/// One child's dashboard, for their linked parents only —
/// everyone else gets the no-oracle answer, so the road never
/// confirms that a child stands. Contacts, reports, the
/// approvals queue, and the child's pins. No creations field:
/// the widening ladder (§4) is a later slice.
async fn dashboard(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<DashboardQuery>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let child = query
        .child
        .map(|child| child.trim().to_lowercase())
        .filter(|child| !child.is_empty())
        .ok_or_else(|| bad_request("A child's name is needed.".to_string()))?;
    if !is_linked_parent(&state.accounts, &member, &child) {
        return Err(no_such_child());
    }
    let connections = state
        .friends
        .connections_for(&child)
        .map_err(server_error)?;
    let contacts: Vec<Value> = connections
        .iter()
        .filter(|connection| connection.state == crate::friends::FriendState::Friends)
        .map(|connection| {
            let friend = connection.other(&child).unwrap_or_default();
            let mut approved_by: Vec<String> = Vec::new();
            if let Some(by) = &connection.approvals.a_side_by {
                approved_by.push(by.clone());
            }
            if let Some(by) = &connection.approvals.b_side_by
                && !approved_by.contains(by)
            {
                approved_by.push(by.clone());
            }
            json!({
                "friend": friend,
                "approved_by_sides": {
                    "a_side": connection.approvals.a_side,
                    "b_side": connection.approvals.b_side,
                },
                "approved_by": approved_by,
                "when": connection.decided_at,
            })
        })
        .collect();
    let approvals: Vec<Value> = connections
        .iter()
        .filter(|connection| connection.state == crate::friends::FriendState::Pending)
        .map(connection_json)
        .collect();
    let made = state.kid_reports.reports_by(&child).map_err(server_error)?;
    let made: Vec<Value> = made.iter().map(report_json).collect();
    let about = state
        .kid_reports
        .reports_about(std::slice::from_ref(&child))
        .map_err(server_error)?;
    let about: Vec<Value> = about.iter().map(report_json).collect();
    let pins = state.accounts.pins(&child);
    Ok(Json(json!({
        "child": child,
        "contacts": contacts,
        "reports": { "made": made, "about": about },
        "approvals": approvals,
        "pins": pins,
    })))
}

#[derive(Deserialize)]
struct ChildPinsRequest {
    child: String,
    pins: BTreeMap<u32, String>,
}

/// Set a child's Drawer pins (space 30): a linked parent's
/// hand on their own child's launcher. The pins are validated
/// exactly as the member's own pins road validates them — the
/// same store road writes them, under the child's name. The
/// child's own pins road keeps working for the child's own
/// hand; this is an added hand, not a lock.
async fn set_child_pins(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ChildPinsRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let child = request.child.trim().to_lowercase();
    if !is_linked_parent(&state.accounts, &member, &child) {
        return Err(no_such_child());
    }
    let saved =
        state
            .accounts
            .set_pins(&child, request.pins, now)
            .map_err(|error| match error {
                crate::accounts::AccountsError::Policy(message) => bad_request(message),
                crate::accounts::AccountsError::Forbidden(message) => {
                    api_error(StatusCode::FORBIDDEN, message)
                }
                _ => server_error("The pins could not be set.".to_string()),
            })?;
    Ok(Json(json!({ "child": child, "pins": saved })))
}

// ---------------------------------------------------------------------
// The child's arrangement (Modules Plan Wave 1)
// ---------------------------------------------------------------------

#[derive(Deserialize)]
struct ChildArrangementRequest {
    child: String,
    arrangement: crate::arrangement::Arrangement,
}

/// A linked parent writes their child's whole arrangement:
/// the quiet spaces and the pins are the parent's to choose,
/// and writing the house set is the parent's reset. A hang is
/// refused by the store's family validation — the family
/// version keeps every kit, so nothing hangs on a child's
/// butterfly. A child the caller is not a linked parent of
/// answers with the same plain 404 as a child who does not
/// stand at all — no oracle, as everywhere in this module.
async fn set_child_arrangement(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ChildArrangementRequest>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let child = request.child.trim().to_lowercase();
    if !is_linked_parent(&state.accounts, &member, &child) {
        return Err(no_such_child());
    }
    let ctx = crate::server::routes::arrangement::hang_context(&state, &child)?;
    let saved = state
        .arrangement
        .set(&child, request.arrangement, &ctx)
        .map_err(bad_request)?;
    Ok(Json(json!({
        "child": child,
        "arrangement": crate::arrangement::arrangement_json(&saved),
    })))
}
