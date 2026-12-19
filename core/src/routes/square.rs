//! The Square's roads (square.rs): the Plaza feed. Reading is open to
//! everyone (visitors see Everyone posts); posting, cheering, answering
//! and circles need a member session. The desktop's own house key
//! stands for the house's owner member.

use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use crate::square::{Attachment, Audience, Post, Who};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{delete, get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/square", get(feed))
        .route("/api/v1/square/posts", post(create))
        .route("/api/v1/square/posts/{id}", delete(remove))
        .route("/api/v1/square/posts/{id}/cheer", post(cheer))
        .route("/api/v1/square/posts/{id}/comments", post(comment))
        .route("/api/v1/square/posts/{id}/comments/{comment}", delete(remove_comment))
        .route("/api/v1/square/posts/{id}/report", post(report))
        .route("/api/v1/square/posts/{id}/mark", post(mark))
        .route("/api/v1/square/posts/{id}/place", post(place))
        .route("/api/v1/square/table/queue", get(table_queue))
        .route("/api/v1/square/circles", get(circles).post(save_circle))
        .route("/api/v1/square/circles/{id}", delete(remove_circle))
        .with_state(state)
}

/// Who is asking: a member by session, the owner by the house key, or
/// nobody (a visitor). A presented key that is neither is refused, so a
/// stale session is told to sign in again instead of silently reading
/// as a visitor.
struct Caller {
    name: Option<String>,
    is_owner: bool,
}

fn caller(state: &AppState, headers: &HeaderMap) -> Result<Caller, ApiError> {
    let presented = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok());
    let Some(presented) = presented else { return Ok(Caller { name: None, is_owner: false }) };
    let owner = state.library.plaza_publisher().map(str::to_string);
    if state.auth.verify_header(Some(presented)) {
        return Ok(Caller { name: owner, is_owner: true });
    }
    let token = presented
        .strip_prefix("Bearer ")
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Sign in again to go on."))?;
    let now = now()?;
    let (name, _) = state
        .accounts
        .authenticate_access(token, now)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Sign in again to go on."))?;
    let is_owner = owner.as_deref() == Some(name.as_str());
    Ok(Caller { name: Some(name), is_owner })
}

fn member(c: &Caller) -> Result<&str, ApiError> {
    c.name.as_deref().ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Sign in to do that."))
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))
}

fn bad(e: String) -> ApiError {
    if e.contains("not here") {
        api_error(StatusCode::NOT_FOUND, e)
    } else if e.starts_with("Only ") || e.contains("not one of yours") {
        api_error(StatusCode::FORBIDDEN, e)
    } else if e.starts_with("Sign in") {
        api_error(StatusCode::UNAUTHORIZED, e)
    } else {
        api_error(StatusCode::BAD_REQUEST, e)
    }
}

/// A post as the caller may see it: reports are the Table's business
/// (a count, for the owner only), and which circle a post went to is
/// the author's to know.
fn shown(state: &AppState, p: &Post, c: &Caller) -> Value {
    let mine = c.name.as_deref() == Some(p.author.as_str());
    let audience = match &p.audience {
        Audience::Everyone => json!({ "kind": "everyone" }),
        Audience::Kin => json!({ "kind": "kin" }),
        Audience::OnlyMe => json!({ "kind": "only_me" }),
        Audience::Circle(id) if mine => {
            let name = state.square.circles_of(&p.author).into_iter().find(|x| &x.id == id).map(|x| x.name);
            json!({ "kind": "circle", "circle": id, "name": name })
        }
        Audience::Circle(_) => json!({ "kind": "circle" }),
    };
    let me = c.name.as_deref().unwrap_or("");
    json!({
        "id": p.id,
        "author": p.author,
        "body": p.body,
        "attachments": p.attachments,
        "audience": audience,
        "createdAtUnix": p.created_at_unix,
        "cheers": p.cheers.len(),
        "cheered": p.cheers.contains(me),
        "marks": p.mark_counts(),
        "myMarks": p.marks_of(me),
        "collapsed": p.collapsed(),
        "comments": p.comments.iter().map(|x| json!({
            "id": x.id, "author": x.author, "body": x.body, "createdAtUnix": x.created_at_unix,
            "mayRemove": c.is_owner || x.author == me || mine,
        })).collect::<Vec<_>>(),
        "held": p.held,
        "mine": mine,
        "mayRemove": mine || c.is_owner,
        "reports": if c.is_owner { json!(p.reports.len()) } else { Value::Null },
    })
}

fn who<'a>(state: &'a AppState, c: &'a Caller, family: &'a dyn Fn(&str) -> Vec<String>) -> Who<'a> {
    let _ = state;
    Who { viewer: c.name.as_deref(), is_owner: c.is_owner, family_of: family }
}

async fn feed(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let c = caller(&state, &headers)?;
    let family = |n: &str| state.accounts.family_circle(n);
    let view = q.get("view").map(String::as_str).unwrap_or("everyone");
    if view.len() > 80 {
        return Err(api_error(StatusCode::BAD_REQUEST, "That view is not known."));
    }
    let before = q.get("before").and_then(|b| b.parse::<u64>().ok());
    let (posts, next) = state.square.feed(&who(&state, &c, &family), view, before);
    let circles = c
        .name
        .as_deref()
        .map(|n| state.square.circles_of(n).into_iter().map(|x| json!({ "id": x.id, "name": x.name, "count": x.members.len() })).collect::<Vec<_>>())
        .unwrap_or_default();
    Ok(Json(json!({
        "posts": posts.iter().map(|p| shown(&state, p, &c)).collect::<Vec<_>>(),
        "next": next,
        "me": c.name,
        "circles": circles,
    })))
}

#[derive(Deserialize)]
struct NewPost {
    #[serde(default)]
    body: String,
    #[serde(default)]
    attachments: Vec<Attachment>,
    #[serde(default)]
    audience: Option<String>,
    #[serde(default)]
    circle: Option<String>,
}

async fn create(State(state): State<Arc<AppState>>, headers: HeaderMap, Json(r): Json<NewPost>) -> ApiResult<Value> {
    let c = caller(&state, &headers)?;
    let name = member(&c)?.to_string();
    if state.accounts.is_frozen(&name) {
        return Err(api_error(StatusCode::FORBIDDEN, "This account is paused, so it cannot post right now."));
    }
    let audience = match r.audience.as_deref().unwrap_or("everyone") {
        "everyone" => Audience::Everyone,
        "kin" => Audience::Kin,
        "only_me" => Audience::OnlyMe,
        "circle" => Audience::Circle(r.circle.clone().ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "Pick a circle."))?),
        _ => return Err(api_error(StatusCode::BAD_REQUEST, "Pick who sees it: Everyone, Kin, a circle or Only me.")),
    };
    // A demoted member's posts wait for the Table before anyone else
    // sees them, as on the boards.
    let held = state.accounts.demotion(&name).is_some();
    let p = state.square.post(&name, &r.body, &r.attachments, audience, held, now()?).map_err(bad)?;
    if !p.held {
        state.score.record(&p.author, crate::score::Kind::Posted, Some(&p.id));
    }
    Ok(Json(json!({ "post": shown(&state, &p, &c) })))
}

async fn remove(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<String>) -> ApiResult<Value> {
    let c = caller(&state, &headers)?;
    member(&c)?;
    let family = |n: &str| state.accounts.family_circle(n);
    state.square.delete(&id, &who(&state, &c, &family)).map_err(bad)?;
    Ok(Json(json!({ "removed": id })))
}

async fn cheer(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<String>) -> ApiResult<Value> {
    let c = caller(&state, &headers)?;
    member(&c)?;
    let family = |n: &str| state.accounts.family_circle(n);
    let p = state.square.cheer(&id, &who(&state, &c, &family)).map_err(bad)?;
    score_rise(&state, &c, &p);
    Ok(Json(json!({ "post": shown(&state, &p, &c) })))
}

#[derive(Deserialize)]
struct NewComment {
    body: String,
}

async fn comment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(r): Json<NewComment>,
) -> ApiResult<Value> {
    let c = caller(&state, &headers)?;
    let name = member(&c)?.to_string();
    if state.accounts.is_frozen(&name) || state.accounts.demotion(&name).is_some() {
        return Err(api_error(StatusCode::FORBIDDEN, "Answers from this account wait for the Table right now."));
    }
    let family = |n: &str| state.accounts.family_circle(n);
    let p = state.square.comment(&id, &who(&state, &c, &family), &r.body, now()?).map_err(bad)?;
    if let Some(me) = c.name.as_deref() {
        if me != p.author {
            state.score.record(me, crate::score::Kind::Answered, Some(&p.id));
        }
    }
    Ok(Json(json!({ "post": shown(&state, &p, &c) })))
}

async fn remove_comment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, comment)): Path<(String, String)>,
) -> ApiResult<Value> {
    let c = caller(&state, &headers)?;
    let family = |n: &str| state.accounts.family_circle(n);
    let p = state.square.delete_comment(&id, &comment, &who(&state, &c, &family)).map_err(bad)?;
    Ok(Json(json!({ "post": shown(&state, &p, &c) })))
}

async fn report(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<String>) -> ApiResult<Value> {
    let c = caller(&state, &headers)?;
    let family = |n: &str| state.accounts.family_circle(n);
    state.square.report(&id, &who(&state, &c, &family)).map_err(bad)?;
    Ok(Json(json!({ "reported": id, "words": "Thank you. The Table will look at it." })))
}

async fn circles(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let c = caller(&state, &headers)?;
    let name = member(&c)?;
    Ok(Json(json!({ "circles": state.square.circles_of(name) })))
}

#[derive(Deserialize)]
struct CircleIn {
    #[serde(default)]
    id: Option<String>,
    name: String,
    #[serde(default)]
    members: Vec<String>,
}

async fn save_circle(State(state): State<Arc<AppState>>, headers: HeaderMap, Json(r): Json<CircleIn>) -> ApiResult<Value> {
    let c = caller(&state, &headers)?;
    let name = member(&c)?.to_string();
    let exists = |n: &str| state.accounts.member_exists(n);
    let circle = state.square.save_circle(&name, r.id.as_deref(), &r.name, &r.members, &exists).map_err(bad)?;
    Ok(Json(json!({ "circle": circle })))
}

async fn remove_circle(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<String>) -> ApiResult<Value> {
    let c = caller(&state, &headers)?;
    let name = member(&c)?.to_string();
    state.square.delete_circle(&name, &id).map_err(bad)?;
    Ok(Json(json!({ "removed": id })))
}

#[derive(Deserialize)]
struct MarkBody {
    mark: String,
}

/// One of the Ten Marks on a post (placing it again withdraws it).
async fn mark(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<MarkBody>,
) -> ApiResult<Value> {
    let c = caller(&state, &headers)?;
    let family = |n: &str| state.accounts.family_circle(n);
    let p = state.square.mark(&id, &who(&state, &c, &family), &body.mark).map_err(bad)?;
    if body.mark.trim().eq_ignore_ascii_case("rise") {
        score_rise(&state, &c, &p);
    }
    Ok(Json(json!({ "post": shown(&state, &p, &c) })))
}

fn seated(state: &AppState, c: &Caller) -> Result<(), ApiError> {
    if c.is_owner {
        return Ok(());
    }
    let name = member(c)?;
    match state.table.is_seated(name) {
        Ok(true) => Ok(()),
        _ => Err(api_error(StatusCode::FORBIDDEN, "Only the Round Table may do that.".to_string())),
    }
}

/// Reported and held Plaza posts, for the Round Table.
async fn table_queue(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let c = caller(&state, &headers)?;
    seated(&state, &c)?;
    let posts = state.square.table_queue().map_err(bad)?;
    let items: Vec<Value> = posts
        .iter()
        .map(|p| {
            let mut view = shown(&state, p, &c);
            view["reports"] = json!(p.reports.len());
            view
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
struct PlaceBody {
    place: String,
}

/// The Round Table lets a post stand, or keeps it held.
async fn place(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<PlaceBody>,
) -> ApiResult<Value> {
    let c = caller(&state, &headers)?;
    seated(&state, &c)?;
    let stand = match body.place.as_str() {
        "stand" => true,
        "hold" => false,
        _ => return Err(bad("A post is placed 'stand' or 'hold'.".to_string())),
    };
    let p = state.square.place(&id, stand).map_err(bad)?;
    if !stand {
        state.score.record(&p.author, crate::score::Kind::HeldByTable, Some(&p.id));
    }
    Ok(Json(json!({ "post": shown(&state, &p, &c) })))
}

/// A Rise placed on someone else's post lifts the author's Score; taking
/// it back takes the point back. Nobody lifts their own Score.
fn score_rise(state: &AppState, c: &Caller, p: &Post) {
    let Some(me) = c.name.as_deref() else { return };
    let me = me.trim().to_lowercase();
    if me == p.author {
        return;
    }
    let kind = if p.cheers.contains(&me) {
        crate::score::Kind::Cheered
    } else {
        crate::score::Kind::Uncheered
    };
    state.score.record(&p.author, kind, Some(&p.id));
}
