//! Comments everywhere (Run #10, Lane C) — the member roads for
//! the shared comment substrate (`crate::comments`).
//!
//! One shape on every surface, exactly Ivy's: reading a thread
//! (`GET .../comments`, the reader's own held words visible to
//! them alone), speaking on it (`POST .../comments`, a frozen
//! member refused, a demoted member's words born held), the
//! owner's held list (`GET .../comments/held`) and the owner's
//! release valve (`POST .../comments/{comment_id}/place`, Run #9's
//! valve: place publishes, refuse removes, owner only — another
//! member's target answers 404 like a target that does not stand).
//! A standing comment notifies the target's owner once, through
//! the Run #8 `push_once` road, with ids and names only — never
//! the words; a held comment notifies no one.
//!
//! Surfaces wired here (each route resolves its own target and
//! owner, and refuses a target that does not stand public):
//! - Herald publications — published only; owner is the author.
//! - Harp created shows — owner is the show's creator.
//! - Library Plaza wall pictures — published only; owner is the
//!   member who published the picture.
//! - Work posts — visible to the caller by the Work board's own
//!   rule; owner is the post's author.
//! - Forge repos — readable by the caller by the Forge's own
//!   rule; owner is the repo's owner; the target id is
//!   `owner/name`.
//!
//! Ivy, Plaza posts and Directory businesses already carry their
//! own comment threads and stay exactly as they are.

use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/api/v1/herald/publications/{id}/comments",
            get(list_comments_herald).post(create_comment_herald),
        )
        .route(
            "/api/v1/herald/publications/{id}/comments/held",
            get(list_held_herald),
        )
        .route(
            "/api/v1/herald/publications/{id}/comments/{comment_id}/place",
            post(place_held_herald),
        )
        .route(
            "/api/v1/harp/shows/{show_id}/comments",
            get(list_comments_harp).post(create_comment_harp),
        )
        .route(
            "/api/v1/harp/shows/{show_id}/comments/held",
            get(list_held_harp),
        )
        .route(
            "/api/v1/harp/shows/{show_id}/comments/{comment_id}/place",
            post(place_held_harp),
        )
        .route(
            "/api/v1/library/plaza/{id}/comments",
            get(list_comments_library).post(create_comment_library),
        )
        .route(
            "/api/v1/library/plaza/{id}/comments/held",
            get(list_held_library),
        )
        .route(
            "/api/v1/library/plaza/{id}/comments/{comment_id}/place",
            post(place_held_library),
        )
        .route(
            "/api/v1/work/{id}/comments",
            get(list_comments_work).post(create_comment_work),
        )
        .route("/api/v1/work/{id}/comments/held", get(list_held_work))
        .route(
            "/api/v1/work/{id}/comments/{comment_id}/place",
            post(place_held_work),
        )
        .route(
            "/api/v1/forge/repos/{owner}/{name}/comments",
            get(list_comments_forge).post(create_comment_forge),
        )
        .route(
            "/api/v1/forge/repos/{owner}/{name}/comments/held",
            get(list_held_forge),
        )
        .route(
            "/api/v1/forge/repos/{owner}/{name}/comments/{comment_id}/place",
            post(place_held_forge),
        )
        .route(
            "/api/v1/tally/polls/{id}/comments",
            get(list_comments_tally).post(create_comment_tally),
        )
        .route(
            "/api/v1/tally/polls/{id}/comments/held",
            get(list_held_tally),
        )
        .route(
            "/api/v1/tally/polls/{id}/comments/{comment_id}/place",
            post(place_held_tally),
        )
        .route(
            "/api/v1/proof/claims/{id}/comments",
            get(list_comments_proof).post(create_comment_proof),
        )
        .route(
            "/api/v1/proof/claims/{id}/comments/held",
            get(list_held_proof),
        )
        .route(
            "/api/v1/proof/claims/{id}/comments/{comment_id}/place",
            post(place_held_proof),
        )
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution the boards and Ivy roads perform. One vague 401
/// for every failure.
pub(super) fn session_member(
    state: &AppState,
    headers: &HeaderMap,
    now: u64,
) -> Result<String, ApiError> {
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

/// The Hunt's freeze, enforced on every speaking road.
pub(super) fn require_unfrozen(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_frozen(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table — the members who review safety cases — has reviewed it.",
        ));
    }
    Ok(())
}

/// Best-effort social notification (Run #8): a failed push never
/// fails the action, a member is never notified of their own act,
/// and summaries/payloads carry ids and names only.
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
        eprintln!("comments: could not push {kind} notification: {error}");
    }
}

/// One surface target as its route resolved it: the stable
/// surface word, the target id the store keys on, the owner's
/// name, and the plain label notifications speak.
struct Target {
    surface: &'static str,
    target_id: String,
    owner: String,
    label: &'static str,
}

fn not_found() -> ApiError {
    api_error(StatusCode::NOT_FOUND, "No such target stands here.")
}

fn resolve_herald(state: &AppState, id: &str) -> Result<Target, ApiError> {
    let publication = state.herald.get(id).map_err(|_| not_found())?;
    if publication.status != crate::herald::PublicationStatus::Published {
        return Err(not_found());
    }
    Ok(Target {
        surface: "herald",
        target_id: id.to_string(),
        owner: publication.author_identity.clone(),
        label: "publication",
    })
}

fn resolve_harp(state: &AppState, show_id: &str) -> Result<Target, ApiError> {
    let show = state
        .harp
        .created_show(show_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(not_found)?;
    Ok(Target {
        surface: "harp",
        target_id: show_id.to_string(),
        owner: show.creator_identity.clone(),
        label: "show",
    })
}

fn resolve_library(state: &AppState, id: &str) -> Result<Target, ApiError> {
    let entry = state
        .library
        .plaza_wall()
        .into_iter()
        .find(|entry| entry["id"].as_str() == Some(id))
        .ok_or_else(not_found)?;
    let owner = entry["by"].as_str().ok_or_else(not_found)?.to_string();
    Ok(Target {
        surface: "library-plaza",
        target_id: id.to_string(),
        owner,
        label: "picture",
    })
}

fn resolve_work(state: &AppState, id: &str, caller: &str) -> Result<Target, ApiError> {
    let post = state
        .work
        .post_for_caller(id, caller)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(not_found)?;
    Ok(Target {
        surface: "work",
        target_id: id.to_string(),
        owner: post.author.clone(),
        label: "work post",
    })
}

fn resolve_forge(
    state: &AppState,
    owner: &str,
    name: &str,
    caller: &str,
) -> Result<Target, ApiError> {
    let repo = state
        .forge
        .get_repo(caller, owner, name)
        .map_err(|_| not_found())?;
    Ok(Target {
        surface: "forge",
        target_id: format!("{}/{}", repo.owner, repo.name),
        owner: repo.owner.clone(),
        label: "repo",
    })
}

#[derive(Deserialize)]
struct CreateCommentRequest {
    body: String,
    #[serde(default)]
    parent_comment_id: Option<String>,
}

fn create_inner(
    state: &AppState,
    headers: &HeaderMap,
    target: Target,
    request: CreateCommentRequest,
) -> ApiResult<crate::comments::ThreadComment> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(state, headers, now)?;
    require_unfrozen(state, &member)?;
    let comment = state
        .comments
        .create_comment(
            target.surface,
            &target.target_id,
            &target.owner,
            request.parent_comment_id,
            request.body,
            &member,
            now,
            &state.device_keys,
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    // A demoted member's comment is born held, in the same breath.
    let comment = if state.accounts.demotion(&member).is_some() {
        state
            .comments
            .hold_comment(&comment.comment_id)
            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
    } else {
        comment
    };
    // A standing comment notifies the target's owner (best
    // effort). A held comment stands for no reader yet, so it
    // notifies no one. The summary names the actor only.
    if !comment.held {
        notify_once(
            state,
            &target.owner,
            &member,
            "comment",
            format!("{member} commented on your {}", target.label),
            json!({
                "surface": target.surface,
                "target_id": target.target_id,
                "comment_id": comment.comment_id,
            }),
            &format!("comment:{}", comment.comment_id),
            now,
        );
    }
    Ok(Json(comment))
}

fn list_inner(
    state: &AppState,
    headers: &HeaderMap,
    target: Target,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    // A signed-in reader sees their own held words; an anonymous
    // one does not — the boards' and Ivy's reading rule.
    let viewer = session_member(state, headers, now).ok();
    state
        .comments
        .list_comments(target.surface, &target.target_id, viewer.as_deref())
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn list_held_inner(
    state: &AppState,
    headers: &HeaderMap,
    target: Target,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(state, headers, now)?;
    // The owner's valve, and only the owner's: another member's
    // target answers 404, exactly like a target that does not
    // stand — the Ivy held list's rule.
    if member != target.owner {
        return Err(not_found());
    }
    state
        .comments
        .list_held_comments_for_owner(target.surface, &target.target_id, &member)
        .map(Json)
        .map_err(|_| not_found())
}

#[derive(Deserialize)]
struct PlaceRequest {
    place: bool,
}

fn place_inner(
    state: &AppState,
    headers: &HeaderMap,
    target: Target,
    comment_id: String,
    request: PlaceRequest,
) -> ApiResult<crate::comments::ThreadComment> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(state, headers, now)?;
    require_unfrozen(state, &member)?;
    if member != target.owner {
        return Err(not_found());
    }
    state
        .comments
        .place_comment_by_owner(
            target.surface,
            &target.target_id,
            &comment_id,
            &member,
            request.place,
        )
        .map(Json)
        .map_err(|error| {
            if error == "Unknown target" || error == "Comment not found" {
                not_found()
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })
}

// ---- Tally (polls) ----
//
// Each poll's discussion is this same substrate — no second chat
// system. The target is the poll; the owner is the asker. A poll
// the caller may not see (a Room poll for a room they cannot
// enter) answers 404 like a poll that does not exist.

fn resolve_tally(state: &AppState, headers: &HeaderMap, id: &str) -> Result<Target, ApiError> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let viewer = session_member(state, headers, now).ok();
    let poll = state
        .tally
        .get(id, now)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(not_found)?;
    let allowed = viewer
        .as_deref()
        .map(|member| super::tally::may_see(state, &poll, member))
        .unwrap_or(false);
    if !allowed {
        return Err(not_found());
    }
    Ok(Target {
        surface: "tally",
        target_id: poll.poll_id.clone(),
        owner: poll.asker.clone(),
        label: "poll",
    })
}

async fn create_comment_tally(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<CreateCommentRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let target = resolve_tally(&state, &headers, &id)?;
    create_inner(&state, &headers, target, request)
}

async fn list_comments_tally(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let target = resolve_tally(&state, &headers, &id)?;
    list_inner(&state, &headers, target)
}

async fn list_held_tally(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let target = resolve_tally(&state, &headers, &id)?;
    list_held_inner(&state, &headers, target)
}

async fn place_held_tally(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, comment_id)): Path<(String, String)>,
    Json(request): Json<PlaceRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let target = resolve_tally(&state, &headers, &id)?;
    place_inner(&state, &headers, target, comment_id, request)
}

// ---- Proof (claims) ----
//
// Each claim's long argument is this same substrate — no second
// chat system. The target is the claim; the owner is the asker.

fn resolve_proof(state: &AppState, id: &str) -> Result<Target, ApiError> {
    let claim = state
        .proof
        .get(id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(not_found)?;
    Ok(Target {
        surface: "proof",
        target_id: claim.claim_id.clone(),
        owner: claim.asker.clone(),
        label: "claim",
    })
}

async fn create_comment_proof(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<CreateCommentRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let target = resolve_proof(&state, &id)?;
    create_inner(&state, &headers, target, request)
}

async fn list_comments_proof(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let target = resolve_proof(&state, &id)?;
    list_inner(&state, &headers, target)
}

async fn list_held_proof(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let target = resolve_proof(&state, &id)?;
    list_held_inner(&state, &headers, target)
}

async fn place_held_proof(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, comment_id)): Path<(String, String)>,
    Json(request): Json<PlaceRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let target = resolve_proof(&state, &id)?;
    place_inner(&state, &headers, target, comment_id, request)
}

// ---- Herald ----

async fn create_comment_herald(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<CreateCommentRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let target = resolve_herald(&state, &id)?;
    create_inner(&state, &headers, target, request)
}

async fn list_comments_herald(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let target = resolve_herald(&state, &id)?;
    list_inner(&state, &headers, target)
}

async fn list_held_herald(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let target = resolve_herald(&state, &id)?;
    list_held_inner(&state, &headers, target)
}

async fn place_held_herald(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, comment_id)): Path<(String, String)>,
    Json(request): Json<PlaceRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let target = resolve_herald(&state, &id)?;
    place_inner(&state, &headers, target, comment_id, request)
}

// ---- Harp ----

async fn create_comment_harp(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(show_id): Path<String>,
    Json(request): Json<CreateCommentRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let target = resolve_harp(&state, &show_id)?;
    create_inner(&state, &headers, target, request)
}

async fn list_comments_harp(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(show_id): Path<String>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let target = resolve_harp(&state, &show_id)?;
    list_inner(&state, &headers, target)
}

async fn list_held_harp(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(show_id): Path<String>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let target = resolve_harp(&state, &show_id)?;
    list_held_inner(&state, &headers, target)
}

async fn place_held_harp(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((show_id, comment_id)): Path<(String, String)>,
    Json(request): Json<PlaceRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let target = resolve_harp(&state, &show_id)?;
    place_inner(&state, &headers, target, comment_id, request)
}

// ---- Library Plaza wall ----

async fn create_comment_library(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<CreateCommentRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let target = resolve_library(&state, &id)?;
    create_inner(&state, &headers, target, request)
}

async fn list_comments_library(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let target = resolve_library(&state, &id)?;
    list_inner(&state, &headers, target)
}

async fn list_held_library(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let target = resolve_library(&state, &id)?;
    list_held_inner(&state, &headers, target)
}

async fn place_held_library(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, comment_id)): Path<(String, String)>,
    Json(request): Json<PlaceRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let target = resolve_library(&state, &id)?;
    place_inner(&state, &headers, target, comment_id, request)
}

// ---- Work ----

async fn create_comment_work(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<CreateCommentRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let target = resolve_work(&state, &id, &member)?;
    create_inner(&state, &headers, target, request)
}

async fn list_comments_work(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let viewer = session_member(&state, &headers, now).unwrap_or_default();
    let target = resolve_work(&state, &id, &viewer)?;
    list_inner(&state, &headers, target)
}

async fn list_held_work(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let target = resolve_work(&state, &id, &member)?;
    list_held_inner(&state, &headers, target)
}

async fn place_held_work(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, comment_id)): Path<(String, String)>,
    Json(request): Json<PlaceRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let target = resolve_work(&state, &id, &member)?;
    place_inner(&state, &headers, target, comment_id, request)
}

// ---- Forge ----

async fn create_comment_forge(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((owner, name)): Path<(String, String)>,
    Json(request): Json<CreateCommentRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let target = resolve_forge(&state, &owner, &name, &member)?;
    create_inner(&state, &headers, target, request)
}

async fn list_comments_forge(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((owner, name)): Path<(String, String)>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let viewer = session_member(&state, &headers, now).unwrap_or_default();
    let target = resolve_forge(&state, &owner, &name, &viewer)?;
    list_inner(&state, &headers, target)
}

async fn list_held_forge(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((owner, name)): Path<(String, String)>,
) -> ApiResult<Vec<crate::comments::ThreadComment>> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let target = resolve_forge(&state, &owner, &name, &member)?;
    list_held_inner(&state, &headers, target)
}

async fn place_held_forge(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((owner, name, comment_id)): Path<(String, String, String)>,
    Json(request): Json<PlaceRequest>,
) -> ApiResult<crate::comments::ThreadComment> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let target = resolve_forge(&state, &owner, &name, &member)?;
    place_inner(&state, &headers, target, comment_id, request)
}
