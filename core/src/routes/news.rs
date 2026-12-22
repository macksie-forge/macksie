//! The Herald's news roads (news.rs): read the news, browse every feed,
//! read one story here, add any site. Reading is public, like a
//! newsstand; adding a feed to the house's list needs a saved account.

use crate::server::AppState;
use crate::server::util::{ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/news", get(read))
        .route("/api/v1/news/directory", get(directory))
        .route("/api/v1/news/article", get(article))
        .route("/api/v1/news/feeds", post(add_feed))
        .with_state(state)
}

/// Soapbox pieces Proclaimed on this Core, as stories beside the news.
fn soapbox(state: &AppState) -> Vec<crate::news::Item> {
    let Ok(published) = state.herald.published() else {
        return Vec::new();
    };
    published
        .into_iter()
        .take(40)
        .map(|p| crate::news::Item {
            title: p.title.clone(),
            link: format!("/herald/{}", p.publication_id),
            summary: p.summary.chars().take(280).collect(),
            image: String::new(),
            published_unix: p.published_at_unix.unwrap_or(p.updated_at_unix),
            feed_id: "soapbox".to_string(),
            source: "The Soapbox".to_string(),
        })
        .collect()
}

async fn read(
    State(state): State<Arc<AppState>>,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let get = |k: &str| query.get(k).map(String::as_str).unwrap_or("");
    let ids: Vec<String> = get("feeds")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 16 && s.chars().all(|c| c.is_ascii_alphanumeric()))
        .take(200)
        .map(str::to_string)
        .collect();
    let topic = get("topic");
    let ids = if ids.is_empty() && !topic.is_empty() {
        let country = get("country");
        state
            .news_desk
            .directory()
            .into_iter()
            .filter(|f| {
                f.topic.eq_ignore_ascii_case(topic)
                    && (country.is_empty() || f.country.eq_ignore_ascii_case(country))
            })
            .map(|f| f.id)
            .collect()
    } else {
        ids
    };
    let with_soapbox = get("soapbox") != "0";
    let extra = if with_soapbox {
        soapbox(&state)
    } else {
        Vec::new()
    };
    let only_soapbox = get("feeds") == "soapbox";
    let page = get("page").parse::<usize>().unwrap_or(1);
    let result = if only_soapbox {
        let stories = crate::news::group_stories(extra);
        crate::news::NewsPage {
            pages: 1,
            page: 1,
            feeds_read: 0,
            feeds_failed: Vec::new(),
            stories,
        }
    } else {
        state.news_desk.read(&ids, get("q"), extra, page, now).await
    };
    Ok(Json(json!(result)))
}

async fn directory(
    State(state): State<Arc<AppState>>,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let get = |k: &str| query.get(k).map(String::as_str).unwrap_or("");
    let all = state.news_desk.directory();
    let mut topics: BTreeMap<String, usize> = BTreeMap::new();
    let mut countries: BTreeMap<String, usize> = BTreeMap::new();
    for f in &all {
        *topics.entry(f.topic.clone()).or_default() += 1;
        if !f.country.is_empty() {
            *countries.entry(f.country.clone()).or_default() += 1;
        }
    }
    let q = get("q").trim().to_lowercase();
    let topic = get("topic");
    let country = get("country");
    let feeds: Vec<_> = all
        .into_iter()
        .filter(|f| topic.is_empty() || f.topic.eq_ignore_ascii_case(topic))
        .filter(|f| country.is_empty() || f.country.eq_ignore_ascii_case(country))
        .filter(|f| {
            q.is_empty()
                || format!("{} {} {}", f.title, f.about, f.url)
                    .to_lowercase()
                    .contains(&q)
        })
        .take(5000)
        .collect();
    Ok(Json(json!({
        "feeds": feeds,
        "topics": topics,
        "countries": countries,
        "defaults": state.news_desk.defaults().into_iter().map(|f| f.id).collect::<Vec<_>>(),
    })))
}

async fn article(
    State(state): State<Arc<AppState>>,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let link = query.get("url").map(String::as_str).unwrap_or("");
    let article = state
        .news_desk
        .article(link)
        .await
        .map_err(|e| api_error(StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(json!(article)))
}

#[derive(Deserialize)]
struct AddFeed {
    address: String,
    #[serde(default)]
    topic: String,
}

async fn add_feed(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AddFeed>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    // A member session must be a saved account; the house key (the
    // desktop's own) passes the auth layer and stands for the owner.
    if let Some(token) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    {
        if let Some((member, _)) = state.accounts.authenticate_access(token, now) {
            if state.accounts.is_troll_state(&member) {
                return Err(api_error(
                    StatusCode::FORBIDDEN,
                    "Save your account to add a feed for everyone.",
                ));
            }
        }
    }
    let feed = state
        .news_desk
        .add(&request.address, &request.topic)
        .await
        .map_err(|e| api_error(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(json!({ "feed": feed })))
}
