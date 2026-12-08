//! Business Directory roads (BUSINESS-DIRECTORY.md §6) — the
//! Commons directory's member face. Local listener only,
//! deliberately, like the places and the boards.
//!
//! IDENTITY: every handler resolves the member from the
//! accounts access token and acts only as that member; the
//! author of a comment is always the session's member, never a
//! name in the body.
//!
//! THE FAMILY GATE stands in `member()`, used by EVERY handler,
//! reads included — the Benevolence form, not the places form —
//! because the family version has no Commons public life: a
//! family account is refused everywhere in the directory with
//! the directory's own sentence, and the store refuses a family
//! speaker again in its own entry points.
//!
//! COMMENTING is the seed-board rule: any member may comment on
//! any business — NOT the place board's belonging gate. The
//! decision is the design's (§6), stated here so it is a
//! decision, not an inheritance. Speaking roads call
//! `require_unfrozen`; a demoted member's comment is born held
//! on the Plaza, like a board post.
//!
//! A thread is one Plaza topic per business, founded lazily by
//! the first comment: the topic is created, the post spoken,
//! and only then are the thread mapping and the comment's
//! bridge record persisted — in one save, in the directory
//! store. A refused post founds nothing. Only topic ids the
//! directory itself materialized are readable through these
//! roads (the seed-board guard's shape).
//!
//! MODERATION rides the photo road's precedent (§5): each
//! comment carries a namespaced numeric id
//! (`DIRECTORY_ID_BASE + comment_no`) in the Table's keyspace.
//! The mark road below resolves the comment in the DIRECTORY
//! store — never in Talk — snapshots {author, body} into the
//! Table, and the verdict executes in `routes::table::cast_vote`
//! on the case's business payload.

use crate::directory::{BusinessIndex, BusinessRecord};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use crate::table::{HuntCategory, Mark};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/directory/coverage", get(coverage))
        .route("/api/v1/directory/search", get(search))
        .route("/api/v1/directory/places/{place_id}", get(place_list))
        .route("/api/v1/directory/businesses/{biz_id}", get(business_page))
        .route(
            "/api/v1/directory/businesses/{biz_id}/comments",
            get(read_comments).post(post_comment),
        )
        .route(
            "/api/v1/directory/businesses/{biz_id}/comments/{post_id}/mark",
            post(mark_comment),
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

/// The Hunt's freeze, enforced on the directory's speaking
/// roads (MODERATION.md §4.2): a frozen account may read, and
/// may appeal, but may not speak until the Table has reviewed
/// its case. The sentence is the Table's own, spoken whole.
fn require_unfrozen(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_frozen(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table — the members who review safety cases — has reviewed it.",
        ));
    }
    Ok(())
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn bad_request(error: String) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, error)
}

fn server_error(error: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

/// The member behind the token, family-gated: EVERY directory
/// handler stands behind this helper (see the module note).
fn member(state: &AppState, headers: &HeaderMap) -> Result<(String, u64), ApiError> {
    let now = now()?;
    let member = session_member(state, headers, now)?;
    if state.accounts.is_family(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            crate::directory::FAMILY_WORDS,
        ));
    }
    Ok((member, now))
}

/// The shelved index, or the one plain not-shelved sentence.
fn shelved(state: &AppState) -> Result<&BusinessIndex, ApiError> {
    state.directory_index.as_deref().ok_or_else(|| {
        api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            crate::directory::NOT_SHELVED,
        )
    })
}

/// The name a place stands under, read from the World Pack
/// tree when it is shelved; the id itself otherwise.
fn place_name(state: &AppState, place_id: &str) -> String {
    match &state.places_tree {
        Some(tree) => match tree.read() {
            Ok(tree) => tree
                .get(place_id)
                .map(|node| node.name.clone())
                .unwrap_or_else(|| place_id.to_string()),
            Err(_) => place_id.to_string(),
        },
        None => place_id.to_string(),
    }
}

/// Whether a place stands on the tree at all (only asked when
/// the tree is shelved; without a tree the directory still
/// answers from its own anchor index).
fn place_known(state: &AppState, place_id: &str) -> bool {
    match &state.places_tree {
        Some(tree) => match tree.read() {
            Ok(tree) => tree.contains(place_id),
            Err(_) => true,
        },
        None => true,
    }
}

/// The trusteeship a case born on a business's anchor place
/// stands under: trustee when the place seats no chapter of
/// its own (the founding Table then holds the case), read from
/// the place's chapter the way the Table's own roads read it.
fn trustee_for(state: &AppState, place_id: &str) -> bool {
    let declarers = state
        .places
        .activation(place_id)
        .map(|record| record.map(|record| record.declarers()).unwrap_or_default())
        .unwrap_or_default();
    match state.chapters.view(place_id, &declarers) {
        Ok(view) => !view.chapter_stands,
        Err(_) => true,
    }
}

/// One business as the lists speak of it: the facts a reader
/// chooses by, its anchor words, and its thread's summary.
fn summary_json(state: &AppState, record: &BusinessRecord) -> Result<Value, ApiError> {
    let thread = state.directory.thread(&record.id).map_err(server_error)?;
    let (materialized, comment_count) = match &thread {
        Some(_) => (
            true,
            state
                .directory
                .comment_count(&record.id)
                .map_err(server_error)?,
        ),
        None => (false, 0),
    };
    Ok(json!({
        "id": record.id,
        "name": record.name,
        "basic_category": record.basic_category,
        "brand": record.brand,
        "anchor": {
            "place_id": record.anchor_place,
            "method": record.anchor_method,
            "words": record.anchor_words(&place_name(state, &record.anchor_place)),
            "distance_m": record.anchor_distance,
        },
        "thread": { "materialized": materialized, "comment_count": comment_count },
    }))
}

/// A page of a sorted list, cut by the directory's pagination
/// idiom (§4): `?limit=` (default 50, max 200) and `?before=`
/// the last id of the previous page, in the list's sort order.
fn paginate<T: Clone>(
    items: &[T],
    id_of: impl Fn(&T) -> String,
    limit: usize,
    before: Option<&str>,
) -> Vec<T> {
    let start = match before {
        Some(before) => items
            .iter()
            .position(|item| id_of(item) == before)
            .map(|position| position + 1)
            .unwrap_or(items.len()),
        None => 0,
    };
    items.iter().skip(start).take(limit).cloned().collect()
}

fn page_limit(query: &HashMap<String, String>) -> usize {
    query
        .get("limit")
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|limit| *limit > 0)
        .unwrap_or(50)
        .min(200)
}

/// The honesty surface: what the directory holds, from which
/// release, and what it is — the counts are the packs' own.
async fn coverage(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let (_member, _now) = member(&state, &headers)?;
    let index = shelved(&state)?;
    let regions: Vec<Value> = index
        .packs()
        .iter()
        .map(|pack| {
            json!({
                "region": pack.region,
                "file": pack.file,
                "pack_version": pack.pack_version,
                "overture_release": pack.overture_release,
                "ingested_at": pack.ingested_at,
                "count": pack.count,
            })
        })
        .collect();
    Ok(Json(json!({
        "about": crate::directory::ABOUT_WORDS,
        "total_businesses": index.len(),
        "total_records": index.total_records(),
        "regions": regions,
        "attribution": index.attribution(),
    })))
}

/// Businesses anchored in one place's subtree, paginated,
/// sorted by name — or by newest discussion first with
/// `?order=discussed` — never by any score (§4).
async fn place_list(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(place_id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let (_member, _now) = member(&state, &headers)?;
    let index = shelved(&state)?;
    if !place_known(&state, &place_id) {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "That place is not on the tree. The tree holds the places the World Pack names.",
        ));
    }
    let mut records: Vec<&BusinessRecord> = index.businesses_under(&place_id);
    let count = records.len();
    if query.get("order").map(|value| value.as_str()) == Some("discussed") {
        let threads: HashMap<String, u64> = state
            .directory
            .threads()
            .map_err(server_error)?
            .into_iter()
            .map(|(biz_id, thread)| (biz_id, thread.last_comment_at_unix))
            .collect();
        records.sort_by(|a, b| {
            let activity = |record: &BusinessRecord| threads.get(&record.id).copied().unwrap_or(0);
            activity(b)
                .cmp(&activity(a))
                .then_with(|| {
                    crate::places::normalize_place_name(&a.name)
                        .cmp(&crate::places::normalize_place_name(&b.name))
                })
                .then_with(|| a.id.cmp(&b.id))
        });
    } else {
        records.sort_by(|a, b| {
            crate::places::normalize_place_name(&a.name)
                .cmp(&crate::places::normalize_place_name(&b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
    }
    let page = paginate(
        &records,
        |record| record.id.clone(),
        page_limit(&query),
        query.get("before").map(|value| value.as_str()),
    );
    let mut businesses = Vec::new();
    for record in &page {
        businesses.push(summary_json(&state, record)?);
    }
    Ok(Json(json!({
        "place": { "id": place_id, "name": place_name(&state, &place_id) },
        "count": count,
        "businesses": businesses,
    })))
}

/// Name search over the pack's normalized-name index, with an
/// optional place-subtree filter (§6).
async fn search(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let (_member, _now) = member(&state, &headers)?;
    let index = shelved(&state)?;
    let spoken = query.get("q").cloned().unwrap_or_default();
    let place = query.get("place").map(|value| value.as_str());
    if let Some(place_id) = place {
        if !place_known(&state, place_id) {
            return Err(api_error(
                StatusCode::NOT_FOUND,
                "That place is not on the tree. The tree holds the places the World Pack names.",
            ));
        }
    }
    let mut records: Vec<&BusinessRecord> = index.search(&spoken, place);
    records.sort_by(|a, b| {
        crate::places::normalize_place_name(&a.name)
            .cmp(&crate::places::normalize_place_name(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });
    let count = records.len();
    let page = paginate(
        &records,
        |record| record.id.clone(),
        page_limit(&query),
        query.get("before").map(|value| value.as_str()),
    );
    let mut businesses = Vec::new();
    for record in &page {
        businesses.push(summary_json(&state, record)?);
    }
    Ok(Json(json!({
        "query": spoken,
        "place": place,
        "count": count,
        "businesses": businesses,
    })))
}

/// The thread summary a business page carries: nothing exists
/// for a business nobody has discussed.
fn thread_summary(state: &AppState, biz_id: &str) -> Result<Value, ApiError> {
    let thread = state.directory.thread(biz_id).map_err(server_error)?;
    match thread {
        Some(thread) => Ok(json!({
            "materialized": true,
            "topic_id": thread.topic_id,
            "founded_by": thread.founded_by,
            "founded_at_unix": thread.founded_at_unix,
            "comment_count": state.directory.comment_count(biz_id).map_err(server_error)?,
            "correction_count": state.directory.correction_count(biz_id).map_err(server_error)?,
        })),
        None => Ok(json!({
            "materialized": false,
            "topic_id": Value::Null,
            "comment_count": 0,
            "correction_count": 0,
        })),
    }
}

/// One business's page: the dataset facts with their sources
/// and licences, the anchor's honest words, and the thread
/// summary. A retired stub renders the closed/moved words with
/// its thread summary intact beneath.
async fn business_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(biz_id): Path<String>,
) -> ApiResult<Value> {
    let (_member, _now) = member(&state, &headers)?;
    let index = shelved(&state)?;
    let record = index.get(&biz_id).ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "That business is not in the directory. The directory holds the businesses its packs name.",
        )
    })?;
    let thread = thread_summary(&state, &record.id)?;
    if record.retired {
        return Ok(Json(json!({
            "business": { "id": record.id, "retired": true },
            "words": crate::directory::RETIRED_WORDS,
            "thread": thread,
        })));
    }
    let sources: Vec<Value> = record
        .sources
        .iter()
        .map(|source| {
            json!({
                "dataset": source.dataset,
                "id": source.id,
                "license": source.license,
            })
        })
        .collect();
    Ok(Json(json!({
        "business": {
            "id": record.id,
            "gers": record.gers,
            "name": record.name,
            "basic_category": record.basic_category,
            "taxonomy": record.taxonomy,
            "address": {
                "freeform": record.address_freeform,
                "locality": record.address_locality,
                "region": record.address_region,
                "postcode": record.address_postcode,
                "country": record.address_country,
            },
            "lat": record.lat,
            "lon": record.lon,
            "phones": record.phones,
            "websites": record.websites,
            "brand": record.brand,
            "sources": sources,
            "confidence": record.confidence,
            "operating_status": record.operating_status,
            "retired": false,
            "anchor": {
                "place_id": record.anchor_place,
                "method": record.anchor_method,
                "words": record.anchor_words(&place_name(&state, &record.anchor_place)),
                "distance_m": record.anchor_distance,
                "gazetteer_name": if record.anchor_gazetteer.is_empty() {
                    Value::Null
                } else {
                    json!(record.anchor_gazetteer)
                },
            },
            "refresh": {
                "pack_version": index.packs().get(record.pack).map(|pack| pack.pack_version.clone()).unwrap_or_default(),
                "region": index.packs().get(record.pack).map(|pack| pack.region.clone()).unwrap_or_default(),
                "overture_release": index.packs().get(record.pack).map(|pack| pack.overture_release.clone()).unwrap_or_default(),
                "ingested_at": index.packs().get(record.pack).map(|pack| pack.ingested_at.clone()).unwrap_or_default(),
            },
        },
        "corrections_note": "Dataset facts are never edited by members. A comment may stand as a proposed correction, labelled in the thread; a later refresh may fix the fact upstream.",
        "thread": thread,
    })))
}

/// One comment as the thread reads it. The states render in
/// plain words with the body withheld — removed, quarantined —
/// while a collapsed comment shows its counts with its body
/// behind the reader's choice, as Talk does.
fn comment_json(
    state: &AppState,
    post: &crate::plaza::SignedPost,
    comment_no: u64,
    record: &crate::directory::CommentRecord,
    collapsed: bool,
) -> Result<Value, ApiError> {
    let counts = state
        .table
        .counts_for(crate::directory::namespaced_id(comment_no))
        .map_err(server_error)?;
    let correction = state
        .directory
        .is_correction(&post.post_id)
        .map_err(server_error)?;
    let (state_word, words, body) = if record.removed {
        (
            "removed",
            "This comment was removed by the Table. Its words are kept in the record, not on this page.",
            Value::Null,
        )
    } else if record.quarantined {
        (
            "quarantined",
            "These words stand quarantined under the Hunt. Only their hash is kept on the public record while the Table reviews them.",
            Value::Null,
        )
    } else if post.held {
        (
            "held",
            "These words stand held. Only their author reads them here until the Table places them.",
            json!(post.body),
        )
    } else if collapsed {
        (
            "collapsed",
            "These words stand collapsed under their marks.",
            json!(post.body),
        )
    } else {
        ("standing", "", json!(post.body))
    };
    Ok(json!({
        "post_id": post.post_id,
        "comment_no": comment_no,
        "author": post.author_identity,
        "body": body,
        "created_at_unix": post.created_at_unix,
        "held": post.held,
        "state": state_word,
        "state_words": words,
        "collapsed": collapsed && !record.removed && !record.quarantined,
        "correction": correction,
        "correction_label": if correction { json!("Correction proposed") } else { Value::Null },
        "marks": counts,
    }))
}

/// The thread reading: honest-empty until the first comment
/// founds it. Held filtering is the house rule, copied exactly:
/// a reader sees all standing posts plus their own held posts,
/// never another's held posts.
async fn read_comments(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(biz_id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let index = shelved(&state)?;
    if index.get(&biz_id).is_none() {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "That business is not in the directory. The directory holds the businesses its packs name.",
        ));
    }
    let thread = state.directory.thread(&biz_id).map_err(server_error)?;
    let Some(thread) = thread else {
        return Ok(Json(json!({
            "biz_id": biz_id,
            "materialized": false,
            "comments": [],
        })));
    };
    let posts = state
        .plaza
        .list_posts(&thread.topic_id)
        .map_err(server_error)?;
    let collapsed_ids = state.table.collapsed_ids().map_err(server_error)?;
    let mut comments: Vec<Value> = Vec::new();
    for post in &posts {
        let Some((comment_no, record)) = state
            .directory
            .comment_by_post(&post.post_id)
            .map_err(server_error)?
        else {
            continue;
        };
        if record.biz_id != biz_id {
            continue;
        }
        // The Plaza-held filter (demotion births): another's
        // held post is never rendered. A directory-held
        // (quarantined/removed) comment renders as its state —
        // its body is withheld inside comment_json.
        if post.held && !record.quarantined && !record.removed && post.author_identity != member {
            continue;
        }
        comments.push(comment_json(
            &state,
            post,
            comment_no,
            &record,
            collapsed_ids.contains(&crate::directory::namespaced_id(comment_no)),
        )?);
    }
    let total = comments.len();
    let page = paginate(
        &comments,
        |comment| comment["post_id"].as_str().unwrap_or_default().to_string(),
        page_limit(&query),
        query.get("before").map(|value| value.as_str()),
    );
    Ok(Json(json!({
        "biz_id": biz_id,
        "materialized": true,
        "topic_id": thread.topic_id,
        "count": total,
        "comments": page,
    })))
}

#[derive(Deserialize)]
struct CommentRequest {
    body: String,
    #[serde(default)]
    correction: bool,
}

/// Speak on a business's thread — founding it on the first
/// comment. Any member may speak (see the module note); a
/// frozen account may not; a demoted member's comment is born
/// held. A refused post founds nothing: the body is lawed
/// before any topic exists, and the mapping is persisted only
/// with the spoken post, in one save.
async fn post_comment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(biz_id): Path<String>,
    Json(request): Json<CommentRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    require_unfrozen(&state, &member)?;
    let index = shelved(&state)?;
    let record = index.get(&biz_id).ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "That business is not in the directory. The directory holds the businesses its packs name.",
        )
    })?;
    // The Plaza's own body law, spoken before anything is
    // founded: 1 to 16 KiB of words (plaza's MAX_POST_BODY_BYTES
    // rule, in the directory's plain sentence).
    if request.body.trim().is_empty() || request.body.len() > 16 * 1024 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "A comment carries words: between one letter and 16 KiB of them.",
        ));
    }
    let existing = state.directory.thread(&biz_id).map_err(server_error)?;
    let (topic_id, founding) = match &existing {
        Some(thread) => (thread.topic_id.clone(), false),
        None => {
            let topic = state
                .plaza
                .create_topic(
                    record.name.clone(),
                    &member,
                    "The business directory thread: members speak about this business here, under the same three hands as every other word in the kingdom — the Ten Marks, the panels, and the Hunt.".to_string(),
                    now,
                    &state.device_keys,
                )
                .map_err(bad_request)?;
            (topic.topic_id, true)
        }
    };
    let post = state
        .plaza
        .create_post(
            topic_id.clone(),
            &member,
            request.body.clone(),
            now,
            &state.device_keys,
        )
        .map_err(bad_request)?;
    let post = if state.accounts.demotion(&member).is_some() {
        state.plaza.hold_post(&post.post_id).map_err(server_error)?
    } else {
        post
    };
    let comment_no = if founding {
        state
            .directory
            .found_and_record(
                &state.accounts,
                &biz_id,
                &topic_id,
                &member,
                &record.name,
                &record.gers,
                &post.post_id,
                request.correction,
                now,
            )
            .map_err(bad_request)?
    } else {
        state
            .directory
            .record_comment(
                &state.accounts,
                &biz_id,
                &member,
                &post.post_id,
                request.correction,
                now,
            )
            .map_err(bad_request)?
    };
    let (_, record) = state
        .directory
        .comment_by_post(&post.post_id)
        .map_err(server_error)?
        .ok_or_else(|| server_error("The comment went unrecorded".to_string()))?;
    let comment = comment_json(&state, &post, comment_no, &record, false)?;
    Ok(Json(json!({
        "biz_id": biz_id,
        "materialized": true,
        "topic_id": topic_id,
        "comment": comment,
    })))
}

#[derive(Deserialize)]
struct MarkRequest {
    mark: String,
    /// The Hunt's lane, when the mark is Quarantine:
    /// child_safety (the default), imminent_violence, or
    /// clearly_illegal.
    #[serde(default)]
    category: Option<String>,
}

/// Set one of the Ten Marks on a directory comment (§5). The
/// comment is resolved in the directory store — never in Talk —
/// and its author and words are snapshotted into the Table
/// under its namespaced id. Ordinary marks toggle; Flag opens
/// (or attaches to) the comment's case, born into its anchor
/// place; Quarantine calls the Hunt.
async fn mark_comment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((biz_id, post_id)): Path<(String, String)>,
    Json(request): Json<MarkRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    require_unfrozen(&state, &member)?;
    let index = shelved(&state)?;
    let record = index.get(&biz_id).ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "That business is not in the directory. The directory holds the businesses its packs name.",
        )
    })?;
    let mark = Mark::parse(&request.mark).ok_or_else(|| {
        api_error(
            StatusCode::BAD_REQUEST,
            "A mark is one of the ten: rise, sink, witness, protect, flag, dispute, appeal, validate, quarantine, redeem",
        )
    })?;
    let Some((comment_no, comment)) = state
        .directory
        .comment_by_post(&post_id)
        .map_err(server_error)?
    else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "No comment by that name on this business.",
        ));
    };
    if comment.biz_id != biz_id {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "No comment by that name on this business.",
        ));
    }
    if comment.removed {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Those words were removed by the Table.",
        ));
    }
    let post = state
        .plaza
        .post_by_id(&post_id)
        .map_err(server_error)?
        .ok_or_else(|| {
            api_error(
                StatusCode::NOT_FOUND,
                "No comment by that name on this business.",
            )
        })?;
    let namespaced = crate::directory::namespaced_id(comment_no);
    let business_ref = crate::table::BusinessRef {
        biz_id: biz_id.clone(),
        post_id: post_id.clone(),
        comment_no,
    };
    let mut case_json = Value::Null;
    let outcome = match mark {
        Mark::Flag => {
            let open = state
                .table
                .cases()
                .map_err(server_error)?
                .into_iter()
                .find(|case| {
                    case.message_id == namespaced && case.status == crate::table::CaseStatus::Open
                });
            let case = match open {
                Some(case) => case,
                None => state
                    .table
                    .flag_business(
                        namespaced,
                        &post.author_identity,
                        &post.body,
                        &member,
                        business_ref.clone(),
                        Some(&record.anchor_place),
                        trustee_for(&state, &record.anchor_place),
                        now,
                    )
                    .map_err(bad_request)?,
            };
            case_json = json!(case);
            state
                .table
                .record_mark(&member, namespaced, Mark::Flag, now)
                .map_err(bad_request)?
        }
        Mark::Quarantine => {
            let category = match request.category.as_deref() {
                None => HuntCategory::ChildSafety,
                Some(value) => HuntCategory::parse(value).ok_or_else(|| {
                    api_error(
                        StatusCode::BAD_REQUEST,
                        "The Hunt rides in three lanes: child_safety, imminent_violence, clearly_illegal",
                    )
                })?,
            };
            let standing = state
                .table
                .cases()
                .map_err(server_error)?
                .into_iter()
                .find(|case| {
                    case.message_id == namespaced
                        && case.status == crate::table::CaseStatus::Open
                        && case.kind == crate::table::CaseKind::Hunt
                });
            match standing {
                Some(case) => {
                    case_json = json!(case);
                    state
                        .table
                        .record_mark(&member, namespaced, Mark::Quarantine, now)
                        .map_err(bad_request)?
                }
                None => {
                    let duty = state.accounts.hunt_duty(&member);
                    let hunt = state
                        .table
                        .flag_business_hunt(
                            namespaced,
                            &post.author_identity,
                            &post.body,
                            &member,
                            category,
                            duty,
                            business_ref.clone(),
                            Some(&record.anchor_place),
                            trustee_for(&state, &record.anchor_place),
                            now,
                        )
                        .map_err(bad_request)?;
                    if hunt.quarantined_now {
                        // The directory half of the quarantine:
                        // the comment's body leaves every read
                        // at once, and the posting account
                        // stands frozen until the review.
                        state
                            .directory
                            .hold_comment(&post_id)
                            .map_err(server_error)?;
                        state
                            .accounts
                            .set_frozen(&post.author_identity, hunt.case.id, &member, now)
                            .map_err(|_| {
                                api_error(
                                    StatusCode::INTERNAL_SERVER_ERROR,
                                    "The record could not be written.",
                                )
                            })?;
                    }
                    case_json = json!(hunt.case);
                    state
                        .table
                        .record_mark(&member, namespaced, Mark::Quarantine, now)
                        .map_err(bad_request)?
                }
            }
        }
        _ => state
            .table
            .apply_mark(&member, namespaced, mark, now)
            .map_err(bad_request)?,
    };
    Ok(Json(json!({
        "biz_id": biz_id,
        "post_id": post_id,
        "comment_no": comment_no,
        "message_id": namespaced,
        "mark": mark.as_str(),
        "placed": outcome.placed,
        "counts": outcome.counts,
        "collapsed": outcome.collapsed,
        "case": case_json,
    })))
}
