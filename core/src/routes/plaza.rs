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

async fn create_plaza_topic(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateTopicRequest>,
) -> ApiResult<SignedTopic> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .plaza
        .create_topic(
            request.name,
            &state.identity.identity,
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
    state
        .plaza
        .create_post_labeled(
            topic_id,
            &state.identity.identity,
            request.body,
            request.language,
            request.adult_content,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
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
    state
        .plaza
        .create_comment(
            post_id,
            request.parent_comment_id,
            &state.identity.identity,
            request.body,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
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
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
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
