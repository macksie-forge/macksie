//! The Lists & Habits roads (founder directive 2026-11-29):
//! the member's own planner — lists per domain, items with
//! dues and reminders, and habits read by their days.
//!
//! PRIVATE BY NATURE: every handler resolves the member from
//! the accounts access token (the houses roads'
//! `session_member` pattern) and acts only as that member, on
//! that member's own lists. Another member's list or item id
//! answers 404 with the same plain sentence as an id that does
//! not stand — no oracle. Nothing here is indexed and no
//! answer feeds a search surface. The paths are registered
//! auth-exempt in the local router's fail-closed set, like the
//! houses roads: the member token is the credential, checked
//! in every handler. Local listener only.
//!
//! Family accounts are allowed on every road here: lists are
//! private, and nothing in the family canon bars a kid's own
//! list — so there is deliberately NO family gate in this
//! module (the business rooms' gate does not apply).

use crate::planner::{item_json, list_json};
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
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/planner/lists", get(list_lists).post(create_list))
        .route("/api/v1/planner/lists/{id}", get(list_detail))
        .route("/api/v1/planner/lists/{id}/items", post(add_item))
        .route("/api/v1/planner/lists/{id}/rename", post(rename_list))
        .route("/api/v1/planner/lists/{id}/remove", post(remove_list))
        .route("/api/v1/planner/items/{id}/done", post(mark_done))
        .route("/api/v1/planner/items/{id}/undone", post(mark_undone))
        .route("/api/v1/planner/items/{id}/remove", post(remove_item))
        .route("/api/v1/planner/items/{id}/edit", post(edit_item))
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

fn bad_request(error: String) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, error)
}

fn server_error(error: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

/// A store error shaped for the roads: the no-oracle sentences
/// are 404s, and every other plain refusal is a 400.
fn store_error(error: String) -> ApiError {
    if error == crate::planner::no_such_list() || error == crate::planner::no_such_item() {
        api_error(StatusCode::NOT_FOUND, error)
    } else {
        bad_request(error)
    }
}

/// The member's own day, offered by their phone as a
/// `?today=YYYY-MM-DD` query word on the readings and the
/// marks. Absent — an old client — the Core falls back to
/// the member's standing anchor, then to its UTC day (see
/// `PlannerStore::resolve_day`).
#[derive(Deserialize)]
struct TodayQuery {
    today: Option<String>,
}

#[derive(Deserialize)]
struct CreateListRequest {
    name: String,
    kind: String,
}

/// Found a list: a plain list, or a habits list.
async fn create_list(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateListRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let list = state
        .planner
        .create_list(&member, &request.name, &request.kind, now)
        .map_err(store_error)?;
    Ok(Json(list_json(&list, 0)))
}

/// The caller's lists, each with its open count. Only the
/// caller's — the planner holds no other reading.
async fn list_lists(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<TodayQuery>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let today = state
        .planner
        .resolve_day(&member, now, query.today.as_deref())
        .map_err(server_error)?;
    let lists = state
        .planner
        .lists_for(&member, &today)
        .map_err(server_error)?;
    let lists: Vec<Value> = lists
        .iter()
        .map(|(list, open)| list_json(list, *open))
        .collect();
    Ok(Json(json!({ "lists": lists })))
}

/// One of the caller's lists, with its items. A habits list
/// answers its items with their day stamps and today's state.
async fn list_detail(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<TodayQuery>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let list = state
        .planner
        .list_for_owner(&id, &member)
        .map_err(server_error)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, crate::planner::no_such_list()))?;
    let habit = list.kind == "habits";
    let today = state
        .planner
        .resolve_day(&member, now, query.today.as_deref())
        .map_err(server_error)?;
    let items = state.planner.items_of(&list.id).map_err(server_error)?;
    let open = items
        .iter()
        .filter(|item| {
            if habit {
                !item.days.iter().any(|day| day == &today)
            } else {
                !item.done
            }
        })
        .count();
    let items: Vec<Value> = items
        .iter()
        .map(|item| item_json(item, habit, &today))
        .collect();
    Ok(Json(
        json!({ "list": list_json(&list, open), "items": items }),
    ))
}

#[derive(Deserialize)]
struct AddItemRequest {
    words: String,
    due_at: Option<u64>,
    remind_at: Option<u64>,
    repeat: Option<String>,
    weekdays: Option<Vec<u8>>,
}

/// Add an item to one of the caller's lists.
async fn add_item(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<AddItemRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let list = state
        .planner
        .list_for_owner(&id, &member)
        .map_err(server_error)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, crate::planner::no_such_list()))?;
    let item = state
        .planner
        .add_item_with_weekdays(
            &member,
            &id,
            &request.words,
            request.due_at,
            request.remind_at,
            request.repeat.as_deref(),
            request.weekdays.as_deref(),
            now,
        )
        .map_err(store_error)?;
    let today = crate::planner::day_stamp(now);
    Ok(Json(item_json(&item, list.kind == "habits", &today)))
}

/// Mark an item done. On a plain list, a repeating item's next
/// instance is answered beside it as `next` (null when none is
/// born). On a habits list, today is stamped onto its days.
async fn mark_done(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<TodayQuery>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let today = state
        .planner
        .resolve_day(&member, now, query.today.as_deref())
        .map_err(server_error)?;
    let (item, next) = state
        .planner
        .mark_done(&member, &id, now, &today)
        .map_err(store_error)?;
    let list = state
        .planner
        .list_for_owner(&item.list_id, &member)
        .map_err(server_error)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, crate::planner::no_such_list()))?;
    let habit = list.kind == "habits";
    Ok(Json(json!({
        "item": item_json(&item, habit, &today),
        "next": next.map(|born| item_json(&born, habit, &today)),
    })))
}

/// Mark an item not done: a habit loses today's stamp; a plain
/// item's done flag clears.
async fn mark_undone(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<TodayQuery>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let today = state
        .planner
        .resolve_day(&member, now, query.today.as_deref())
        .map_err(server_error)?;
    let item = state
        .planner
        .mark_undone(&member, &id, now, &today)
        .map_err(store_error)?;
    let list = state
        .planner
        .list_for_owner(&item.list_id, &member)
        .map_err(server_error)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, crate::planner::no_such_list()))?;
    Ok(Json(item_json(&item, list.kind == "habits", &today)))
}

/// Remove one of the caller's items.
async fn remove_item(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    state
        .planner
        .remove_item(&member, &id, now)
        .map_err(store_error)?;
    Ok(Json(json!({ "removed": true })))
}

#[derive(Deserialize)]
struct RenameRequest {
    name: String,
}

/// Rename one of the caller's lists.
async fn rename_list(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<TodayQuery>,
    Json(request): Json<RenameRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let list = state
        .planner
        .rename_list(&member, &id, &request.name, now)
        .map_err(store_error)?;
    let today = state
        .planner
        .resolve_day(&member, now, query.today.as_deref())
        .map_err(server_error)?;
    let lists = state
        .planner
        .lists_for(&member, &today)
        .map_err(server_error)?;
    let open = lists
        .iter()
        .find(|(standing, _)| standing.id == list.id)
        .map(|(_, open)| *open)
        .unwrap_or(0);
    Ok(Json(list_json(&list, open)))
}

/// Remove one of the caller's lists and every item in it.
async fn remove_list(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    state
        .planner
        .remove_list(&member, &id, now)
        .map_err(store_error)?;
    Ok(Json(json!({ "removed": true })))
}

#[derive(Deserialize)]
struct EditItemRequest {
    words: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    due_at: Option<Option<u64>>,
    #[serde(default, deserialize_with = "double_option")]
    remind_at: Option<Option<u64>>,
    repeat: Option<String>,
    weekdays: Option<Vec<u8>>,
}

fn double_option<'de, D, T>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    Option::<T>::deserialize(de).map(Some)
}

/// Edit one of the caller's items: any of words, due_at, remind_at,
/// repeat, weekdays. Same validation as creation; no-oracle 404.
async fn edit_item(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<EditItemRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let item = state
        .planner
        .edit_item(
            &member,
            &id,
            request.words.as_deref(),
            request.due_at,
            request.remind_at,
            request.repeat.as_deref(),
            request.weekdays.as_deref(),
            now,
        )
        .map_err(store_error)?;
    let list = state
        .planner
        .list_for_owner(&item.list_id, &member)
        .map_err(server_error)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, crate::planner::no_such_list()))?;
    let today = state
        .planner
        .resolve_day(&member, now, None)
        .map_err(server_error)?;
    Ok(Json(item_json(&item, list.kind == "habits", &today)))
}
