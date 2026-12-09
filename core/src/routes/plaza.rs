use crate::server::AppState;
use crate::{
    plaza::{SignedComment, SignedPost, SignedTopic, SignedTrollFlag},
    server::util::{ApiResult, api_error, now_unix},
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

/// Plaza (The Wall) routes: topics, posts, comments, and troll flags. The
/// same set is reachable on the local dashboard and on the LAN listener,
/// matching the pre-split router.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/api/v1/plaza/topics",
            get(list_plaza_topics).post(create_plaza_topic),
        )
        .route(
            "/api/v1/plaza/topics/{topic_id}/posts",
            get(list_plaza_posts).post(create_plaza_post),
        )
        .route(
            "/api/v1/plaza/posts/{post_id}/comments",
            get(list_plaza_comments).post(create_plaza_comment),
        )
        .route(
            "/api/v1/plaza/posts/{post_id}/troll-flag",
            post(troll_flag_plaza_post),
        )
        .route(
            "/api/v1/plaza/troll-score/{identity}",
            get(get_plaza_troll_score),
        )
        .with_state(state)
}

/// LAN visitors may read public Plaza records, but they may not ask the
/// owner's Core to create and sign records on their behalf. Signed remote
/// submission is a future protocol surface, not an anonymous HTTP write.
pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/plaza/topics", get(list_plaza_topics))
        .route(
            "/api/v1/plaza/topics/{topic_id}/posts",
            get(list_plaza_posts),
        )
        .route(
            "/api/v1/plaza/posts/{post_id}/comments",
            get(list_plaza_comments),
        )
        .route(
            "/api/v1/plaza/troll-score/{identity}",
            get(get_plaza_troll_score),
        )
        .with_state(state)
}

#[derive(Deserialize)]
struct CreateTopicRequest {
    name: String,
    rules: String,
    /// Who signs this topic (run #22): a member name this house
    /// may speak as — see `plaza_author_identity`. Absent (every
    /// client today) signs as the Plaza publisher, as before.
    #[serde(default)]
    as_member: Option<String>,
}

#[derive(Deserialize)]
struct CreatePostRequest {
    body: String,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    adult_content: bool,
    /// The reply road (Run #10, Lane C): the post this post
    /// answers, on the same store road the boards speak. A reply
    /// carries no language/adult labels in v3's first shape.
    #[serde(default)]
    parent_post_id: Option<String>,
    /// Who signs this post (run #22): see `plaza_author_identity`.
    #[serde(default)]
    as_member: Option<String>,
}

#[derive(Deserialize)]
struct CreateCommentRequest {
    body: String,
    parent_comment_id: Option<String>,
    /// Who signs this comment (run #22): see `plaza_author_identity`.
    #[serde(default)]
    as_member: Option<String>,
}

async fn list_plaza_topics(State(state): State<Arc<AppState>>) -> ApiResult<Vec<SignedTopic>> {
    state
        .plaza
        .list_topics()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// The Hunt's freeze, enforced on the Plaza's speaking roads
/// (MODERATION.md §4.2). The freeze is read for the node's own
/// identity — the acting node's account — while the words
/// themselves sign as the Plaza publisher (run #20:
/// `plaza_member_name` resolved by `publisher_identity_for`,
/// the node identity when unset) or, since run #22, as the
/// member this house serves when a request names them (see
/// `plaza_author_identity`); a named author's own freeze binds
/// too (`require_author_unfrozen`). The same sentence the Table
/// speaks, whole, on every speaking road in the kingdom.
fn require_unfrozen(state: &AppState) -> Result<(), crate::server::util::ApiError> {
    if state.accounts.is_frozen(&state.identity.identity) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table — the members who review safety cases — has reviewed it.",
        ));
    }
    Ok(())
}

/// The same freeze, read for a named Plaza author (run #22):
/// when the words sign as someone other than the node's own
/// identity, that account's freeze binds too.
fn require_author_unfrozen(
    state: &AppState,
    author: &str,
) -> Result<(), crate::server::util::ApiError> {
    if author != state.identity.identity && state.accounts.is_frozen(author) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table — the members who review safety cases — has reviewed it.",
        ));
    }
    Ok(())
}

/// Who signs a Plaza topic, post, or comment (run #22). The
/// default is unchanged since run #20: the Plaza publisher
/// (`plaza_member_name`). A request may instead name
/// `as_member` — the founder's ruling that the node's own
/// person (the member this house serves, `backup_member_name`;
/// on the desks, maxwell) posts on the Plaza in his own name
/// too, beside the publisher. Only this house's own people may
/// be named: the Plaza publisher, the served member, or the
/// node identity itself (the same person when no names are
/// set). Any other name is refused — these roads can never be
/// used to put words in another member's mouth. This opens
/// Plaza speaking only: the served member's private roads
/// (shelves, sync, planner, contacts, saves) keep their own
/// rules, untouched.
fn plaza_author_identity(
    state: &AppState,
    as_member: Option<&str>,
) -> Result<String, crate::server::util::ApiError> {
    let Some(name) = as_member.map(str::trim).filter(|name| !name.is_empty()) else {
        return Ok(state.plaza_publisher_identity.clone());
    };
    let candidate = crate::config::publisher_identity_for(Some(name), &state.identity.identity);
    if candidate == state.plaza_publisher_identity
        || candidate == state.served_member_identity
        || candidate == state.identity.identity
    {
        Ok(candidate)
    } else {
        Err(api_error(
            StatusCode::FORBIDDEN,
            crate::plaza::PLAZA_AUTHOR_WORDS,
        ))
    }
}

async fn create_plaza_topic(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateTopicRequest>,
) -> ApiResult<SignedTopic> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    require_unfrozen(&state)?;
    let author = plaza_author_identity(&state, request.as_member.as_deref())?;
    require_author_unfrozen(&state, &author)?;
    state
        .plaza
        .create_topic(
            request.name,
            &author,
            request.rules,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

/// Optional paging for a topic's posts. With neither field set the whole
/// topic comes back, as it always did.
#[derive(Deserialize)]
struct PostPageParams {
    /// How many posts to skip from the start of the topic's list.
    offset: Option<usize>,
    /// The most posts to return after the offset. Clamped to
    /// `MAX_POSTS_PAGE_LIMIT` by the store.
    limit: Option<usize>,
}

async fn list_plaza_posts(
    State(state): State<Arc<AppState>>,
    Path(topic_id): Path<String>,
    Query(params): Query<PostPageParams>,
) -> ApiResult<Vec<SignedPost>> {
    state
        .plaza
        .list_posts_page(&topic_id, params.offset.unwrap_or(0), params.limit)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn create_plaza_post(
    State(state): State<Arc<AppState>>,
    Path(topic_id): Path<String>,
    Json(request): Json<CreatePostRequest>,
) -> ApiResult<SignedPost> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    require_unfrozen(&state)?;
    let author = plaza_author_identity(&state, request.as_member.as_deref())?;
    require_author_unfrozen(&state, &author)?;
    match request.parent_post_id {
        Some(parent_id) => state
            .plaza
            .create_post_reply(
                topic_id,
                parent_id,
                &author,
                request.body,
                now,
                &state.device_keys,
            )
            .map(Json)
            .map_err(plaza_error),
        None => state
            .plaza
            .create_post_labeled(
                topic_id,
                &author,
                request.body,
                request.language,
                request.adult_content,
                now,
                &state.device_keys,
            )
            .map(Json)
            .map_err(plaza_error),
    }
}

async fn list_plaza_comments(
    State(state): State<Arc<AppState>>,
    Path(post_id): Path<String>,
) -> ApiResult<Vec<SignedComment>> {
    state
        .plaza
        .list_comments(&post_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn create_plaza_comment(
    State(state): State<Arc<AppState>>,
    Path(post_id): Path<String>,
    Json(request): Json<CreateCommentRequest>,
) -> ApiResult<SignedComment> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    require_unfrozen(&state)?;
    let author = plaza_author_identity(&state, request.as_member.as_deref())?;
    require_author_unfrozen(&state, &author)?;
    state
        .plaza
        .create_comment(
            post_id,
            request.parent_comment_id,
            &author,
            request.body,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(plaza_error)
}

async fn troll_flag_plaza_post(
    State(state): State<Arc<AppState>>,
    Path(post_id): Path<String>,
) -> ApiResult<SignedTrollFlag> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .plaza
        .troll_flag_post(&post_id, &state.identity.identity, now, &state.device_keys)
        .map(Json)
        .map_err(plaza_error)
}

async fn get_plaza_troll_score(
    State(state): State<Arc<AppState>>,
    Path(identity): Path<String>,
) -> ApiResult<Value> {
    let score = state
        .plaza
        .troll_score(&identity)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({ "identity": identity, "troll_score": score })))
}

/// A Plaza write's error shaped for the road: a topic or post
/// that does not stand is a 404, and every other plain refusal
/// is a 400. Before this mapping, posting under a ghost topic
/// or commenting on a ghost post answered 400 (Lane A 500-sweep, 2026-12-03).
fn plaza_error(error: String) -> (StatusCode, Json<serde_json::Value>) {
    match error.as_str() {
        "Topic not found" | "Post not found" | "Parent comment not found" => {
            api_error(StatusCode::NOT_FOUND, error)
        }
        _ => api_error(StatusCode::BAD_REQUEST, error),
    }
}
