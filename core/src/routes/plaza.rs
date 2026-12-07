use crate::server::AppState;
use crate::{
    plaza::{SignedComment, SignedPost, SignedTopic, SignedTrollFlag},
    server::util::{ApiResult, api_error, now_unix},
};
use axum::{
    Json, Router,
    extract::{Path, State},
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
}

#[derive(Deserialize)]
struct CreateCommentRequest {
    body: String,
    parent_comment_id: Option<String>,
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
/// the node identity when unset). The same sentence the Table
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

async fn create_plaza_topic(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateTopicRequest>,
) -> ApiResult<SignedTopic> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    require_unfrozen(&state)?;
    state
        .plaza
        .create_topic(
            request.name,
            &state.plaza_publisher_identity,
            request.rules,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn list_plaza_posts(
    State(state): State<Arc<AppState>>,
    Path(topic_id): Path<String>,
) -> ApiResult<Vec<SignedPost>> {
    state
        .plaza
        .list_posts(&topic_id)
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
    match request.parent_post_id {
        Some(parent_id) => state
            .plaza
            .create_post_reply(
                topic_id,
                parent_id,
                &state.plaza_publisher_identity,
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
                &state.plaza_publisher_identity,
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
    state
        .plaza
        .create_comment(
            post_id,
            request.parent_comment_id,
            &state.plaza_publisher_identity,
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
