//! The Forge roads (space 17): the in-app face for repos, and
//! the real git smart-HTTP transport.
//!
//! Every handler resolves the member from the accounts access
//! token (the planner roads' `session_member` pattern) and
//! acts only as that member. Git clients speak Basic auth
//! instead: the member name as the user and, as the password,
//! either their accounts access token (checked against the
//! accounts store) or a dedicated Forge git token (checked
//! against the Forge store's token hashes — see `forge.rs`).
//! A git token is scoped to this git transport alone: the
//! face's roads, including the git-token management roads
//! below, resolve members from the accounts store only, so a
//! git token presented there is refused. A token may further
//! be limited to named repos of its owner; the transport
//! resolves it against the repo on the road, and outside its
//! list it is refused exactly like an unknown token. A private repo answers
//! the one no-oracle sentence to everyone but its owner; a
//! public repo may be read and cloned by any member, and
//! pushed to or deleted only by its owner. Local listener
//! only — no LAN face, deliberately.

use crate::forge::{ForgeRepo, RepoVisibility, git_stateless, pkt_line};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/forge/repos", get(list_repos).post(create_repo))
        .route(
            "/api/v1/forge/repos/{owner}/{name}",
            get(get_repo).delete(delete_repo),
        )
        .route("/api/v1/forge/repos/{owner}/{name}/tree", get(get_tree))
        .route("/api/v1/forge/repos/{owner}/{name}/file", get(get_file))
        .route("/api/v1/forge/repos/{owner}/{name}/readme", get(get_readme))
        .route(
            "/api/v1/forge/git-tokens",
            get(list_git_tokens).post(create_git_token),
        )
        .route(
            "/api/v1/forge/git-tokens/{id}",
            axum::routing::delete(revoke_git_token),
        )
        .route(
            "/api/v1/forge/git/{owner}/{repo}/info/refs",
            get(git_info_refs),
        )
        .route(
            "/api/v1/forge/git/{owner}/{repo}/git-upload-pack",
            post(git_upload_pack),
        )
        .route(
            "/api/v1/forge/git/{owner}/{repo}/git-receive-pack",
            post(git_receive_pack),
        )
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

/// Git transport auth: Basic (member : token) or a Bearer
/// token, where the token is either the member's accounts
/// access token (the session road above) or a dedicated Forge
/// git token. Git tokens resolve through the Forge store only —
/// they never pass `session_member`, so they cannot open any
/// general API road.
fn git_member(
    state: &AppState,
    headers: &HeaderMap,
    now: u64,
    repo_owner: &str,
    repo_name: &str,
) -> Result<String, ApiError> {
    if let Ok(member) = session_member(state, headers, now) {
        return Ok(member);
    }
    // Bearer with a git token (the session Bearer was tried
    // above and refused). A repo-scoped git token resolves
    // only for its named repos; on any other repo it is
    // refused exactly like an unknown token.
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    if let Some(token) = bearer {
        if let Some(member) = state
            .forge
            .authenticate_git_token_for_repo(token, repo_owner, repo_name, now)
        {
            return Ok(member);
        }
    }
    let basic = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Basic "))
        .and_then(|encoded| STANDARD.decode(encoded).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok());
    if let Some(credentials) = basic {
        // The password carries the token; the user name is
        // checked against the resolved member, so a token
        // cannot be spent under someone else's name.
        if let Some((user, token)) = credentials.split_once(':') {
            if let Some((account_name, _)) = state.accounts.authenticate_access(token, now) {
                if account_name.eq_ignore_ascii_case(user) {
                    return Ok(account_name);
                }
            }
            if let Some(owner) = state
                .forge
                .authenticate_git_token_for_repo(token, repo_owner, repo_name, now)
            {
                if owner.eq_ignore_ascii_case(user) {
                    return Ok(owner);
                }
            }
        }
    }
    Err(api_error(
        StatusCode::UNAUTHORIZED,
        "Name or word not accepted.",
    ))
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn member(state: &AppState, headers: &HeaderMap) -> Result<(String, u64), ApiError> {
    let now = now()?;
    let member = session_member(state, headers, now)?;
    Ok((member, now))
}

fn store_error(error: String) -> ApiError {
    if error == crate::forge::NO_SUCH_REPO {
        api_error(StatusCode::NOT_FOUND, error)
    } else {
        api_error(StatusCode::BAD_REQUEST, error)
    }
}

fn repo_json(repo: &ForgeRepo) -> Value {
    json!({
        "id": repo.id,
        "owner": repo.owner,
        "name": repo.name,
        "description": repo.description,
        "visibility": repo.visibility,
        "created_at": repo.created_at,
        "default_branch": repo.default_branch,
        "clone_path": format!("/api/v1/forge/git/{}/{}.git", repo.owner, repo.name),
    })
}

#[derive(Deserialize)]
struct CreateRepoRequest {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    visibility: RepoVisibility,
}

async fn create_repo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateRepoRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let repo = state
        .forge
        .create_repo(
            &member,
            &request.name,
            &request.description,
            request.visibility,
            now,
        )
        .map_err(store_error)?;
    Ok(Json(repo_json(&repo)))
}

async fn list_repos(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let mine = state.forge.list_mine(&member).map_err(store_error)?;
    let public = state.forge.list_public().map_err(store_error)?;
    Ok(Json(json!({
        "mine": mine.iter().map(|repo| repo_json(repo)).collect::<Vec<_>>(),
        "public": public.iter().map(|repo| repo_json(repo)).collect::<Vec<_>>(),
        // The tip line (Run #14): the Bank's one address value,
        // or nulls while none is set.
        "tip": crate::bank::tip_json(state.bank.address().as_deref()),
    })))
}

async fn get_repo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((owner, name)): Path<(String, String)>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let repo = state
        .forge
        .get_repo(&member, &owner, &name)
        .map_err(store_error)?;
    Ok(Json(repo_json(&repo)))
}

async fn delete_repo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((owner, name)): Path<(String, String)>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let repo = state
        .forge
        .delete_repo(&member, &owner, &name)
        .map_err(store_error)?;
    Ok(Json(repo_json(&repo)))
}

#[derive(Deserialize)]
struct TreeQuery {
    #[serde(rename = "ref")]
    reference: Option<String>,
    #[serde(default)]
    path: String,
}

async fn get_tree(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((owner, name)): Path<(String, String)>,
    Query(query): Query<TreeQuery>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let entries = state
        .forge
        .list_tree(
            &member,
            &owner,
            &name,
            query.reference.as_deref(),
            &query.path,
        )
        .map_err(store_error)?;
    Ok(Json(json!({ "entries": entries })))
}

#[derive(Deserialize)]
struct FileQuery {
    #[serde(rename = "ref")]
    reference: Option<String>,
    path: String,
}

async fn get_file(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((owner, name)): Path<(String, String)>,
    Query(query): Query<FileQuery>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let file = state
        .forge
        .read_file(
            &member,
            &owner,
            &name,
            query.reference.as_deref(),
            &query.path,
        )
        .map_err(store_error)?;
    Ok(Json(serde_json::to_value(file).map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not shape the file: {error}"),
        )
    })?))
}

async fn get_readme(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((owner, name)): Path<(String, String)>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let readme = state
        .forge
        .readme(&member, &owner, &name)
        .map_err(|error| {
            if error == crate::forge::NO_SUCH_REPO {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::NOT_FOUND, error)
            }
        })?;
    Ok(Json(serde_json::to_value(readme).map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not shape the README: {error}"),
        )
    })?))
}

// --- git tokens ------------------------------------------------
//
// Session-authenticated management roads for the git transport's
// dedicated tokens. The plain token is returned once, by the
// create road only; list and revoke answer the public view.

fn git_token_json(view: &crate::forge::GitTokenView) -> Value {
    json!({
        "id": view.id,
        "owner": view.owner,
        "label": view.label,
        "created_at": view.created_at,
        "last_used_at": view.last_used_at,
        "repos": view.repos,
    })
}

#[derive(Deserialize)]
struct CreateGitTokenRequest {
    #[serde(default)]
    label: String,
    /// Optional per-repo scope: names of the caller's own
    /// repos this token may open. Absent or empty = the token
    /// is not repo-scoped, exactly as tokens always were.
    #[serde(default)]
    repos: Vec<String>,
}

async fn create_git_token(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateGitTokenRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let (view, plain) = state
        .forge
        .create_git_token(&member, &request.label, &request.repos, now)
        .map_err(store_error)?;
    let mut body = git_token_json(&view);
    body["token"] = json!(plain);
    Ok(Json(body))
}

async fn list_git_tokens(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let tokens = state
        .forge
        .list_git_tokens(&member)
        .map_err(store_error)?;
    Ok(Json(json!({
        "tokens": tokens.iter().map(git_token_json).collect::<Vec<_>>(),
    })))
}

async fn revoke_git_token(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let view = state
        .forge
        .revoke_git_token(&member, &id)
        .map_err(|error| {
            if error == crate::forge::NO_SUCH_GIT_TOKEN {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                store_error(error)
            }
        })?;
    Ok(Json(git_token_json(&view)))
}

// --- real git smart-HTTP transport ---------------------------

fn unauthenticated() -> Response {
    let mut response =
        api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted.").into_response();
    response.headers_mut().insert(
        header::WWW_AUTHENTICATE,
        header::HeaderValue::from_static("Basic realm=\"Macksie Forge\""),
    );
    response
}

fn git_repo_name(raw: &str) -> String {
    raw.strip_suffix(".git").unwrap_or(raw).to_string()
}

#[derive(Deserialize)]
struct InfoRefsQuery {
    service: Option<String>,
}

async fn git_info_refs(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((owner, repo)): Path<(String, String)>,
    Query(query): Query<InfoRefsQuery>,
) -> Response {
    let now = match now() {
        Ok(now) => now,
        Err(error) => return error.into_response(),
    };
    let name = git_repo_name(&repo);
    let member = match git_member(&state, &headers, now, &owner, &name) {
        Ok(member) => member,
        Err(_) => return unauthenticated(),
    };
    let service = query.service.unwrap_or_default();
    let short = match service.as_str() {
        "git-upload-pack" => "upload-pack",
        "git-receive-pack" => "receive-pack",
        _ => return api_error(StatusCode::BAD_REQUEST, "Unknown git service.").into_response(),
    };
    let record = match state.forge.get_repo(&member, &owner, &name) {
        Ok(record) => record,
        Err(error) => return store_error(error).into_response(),
    };
    if short == "receive-pack" && record.owner != member.to_lowercase() {
        return api_error(
            StatusCode::FORBIDDEN,
            "Only the owner may push to this repo.",
        )
        .into_response();
    }
    let dir = state.forge.repo_dir(&record.owner, &record.name);
    let advertised =
        tokio::task::spawn_blocking(move || git_stateless(&dir, short, true, &[])).await;
    match advertised {
        Ok(result) => match result {
            Ok(refs) => {
                let mut body = pkt_line(&format!("# service={service}\n"));
                body.extend_from_slice(b"0000");
                body.extend_from_slice(&refs);
                Response::builder()
                    .status(StatusCode::OK)
                    .header(
                        header::CONTENT_TYPE,
                        format!("application/x-{service}-advertisement"),
                    )
                    .header(header::CACHE_CONTROL, "no-cache")
                    .body(Body::from(body))
                    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
            }
            Err(error) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error).into_response(),
        },
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The git transport stalled: {error}"),
        )
        .into_response(),
    }
}

async fn git_service(
    state: Arc<AppState>,
    headers: HeaderMap,
    owner: String,
    repo: String,
    body: Bytes,
    service: &'static str,
    short: &'static str,
) -> Response {
    let now = match now() {
        Ok(now) => now,
        Err(error) => return error.into_response(),
    };
    let name = git_repo_name(&repo);
    let member = match git_member(&state, &headers, now, &owner, &name) {
        Ok(member) => member,
        Err(_) => return unauthenticated(),
    };
    let record = match state.forge.get_repo(&member, &owner, &name) {
        Ok(record) => record,
        Err(error) => return store_error(error).into_response(),
    };
    if short == "receive-pack" && record.owner != member.to_lowercase() {
        return api_error(
            StatusCode::FORBIDDEN,
            "Only the owner may push to this repo.",
        )
        .into_response();
    }
    let dir = state.forge.repo_dir(&record.owner, &record.name);
    // The transport shells out to git; run it off the async
    // worker so a slow push never stalls the router.
    let result = tokio::task::spawn_blocking(move || {
        if short == "receive-pack" {
            // The repo size cap (run #9): a push that would take
            // the repo past MAX_REPO_BYTES is refused with a
            // plain error and rolled back inside the Forge
            // store, so the repo is never left half-written.
            crate::forge::receive_pack(&dir, &body)
        } else {
            git_stateless(&dir, short, false, &body)
        }
    })
    .await;
    match result {
        Ok(Ok(bytes)) => Response::builder()
            .status(StatusCode::OK)
            .header(
                header::CONTENT_TYPE,
                format!("application/x-{service}-result"),
            )
            .header(header::CACHE_CONTROL, "no-cache")
            .body(Body::from(bytes))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        Ok(Err(error)) => api_error(StatusCode::INTERNAL_SERVER_ERROR, error).into_response(),
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The git transport stalled: {error}"),
        )
        .into_response(),
    }
}

async fn git_upload_pack(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((owner, repo)): Path<(String, String)>,
    body: Bytes,
) -> Response {
    git_service(
        state,
        headers,
        owner,
        repo,
        body,
        "git-upload-pack",
        "upload-pack",
    )
    .await
}

async fn git_receive_pack(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((owner, repo)): Path<(String, String)>,
    body: Bytes,
) -> Response {
    git_service(
        state,
        headers,
        owner,
        repo,
        body,
        "git-receive-pack",
        "receive-pack",
    )
    .await
}
