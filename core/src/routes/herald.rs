//! Herald publishing routes. Drafts and editing are owner-only on the
//! authenticated loopback API. The LAN surface contains published records
//! only; exposing these routes to the public internet still requires the
//! personal-node connector and an explicit hostname policy.

use crate::{
    herald::{Publication, PublicationKind},
    server::AppState,
    server::util::{ApiResult, api_error, now_unix},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/api/v1/herald/publications",
            get(list_owner_publications).post(create_draft),
        )
        .route(
            "/api/v1/herald/publications/{publication_id}",
            get(get_owner_publication).put(update_draft),
        )
        .route(
            "/api/v1/herald/publications/{publication_id}/publish",
            post(publish),
        )
        .route(
            "/api/v1/herald/publications/{publication_id}/unpublish",
            post(unpublish),
        )
        .route("/api/v1/herald/export", get(export_owner_publications))
        .route("/api/v1/herald/feed.xml", get(rss_feed))
        .route("/api/v1/herald/feeds/{feed_id}", get(read_starter_feed))
        .with_state(state)
}

/// The unauthenticated LAN API exposes only records the owner explicitly
/// published. It never exposes drafts, even when a publication id is known.
pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/herald/publications", get(list_publications))
        .route(
            "/api/v1/herald/publications/{publication_id}",
            get(get_publication),
        )
        .route("/api/v1/herald/feed.xml", get(rss_feed))
        .route("/herald", get(public_page))
        .route("/herald/{publication_id}", get(public_publication_page))
        .with_state(state)
}

#[derive(Deserialize)]
struct PublicationRequest {
    kind: PublicationKind,
    title: String,
    #[serde(default)]
    summary: String,
    body: String,
}

/// The owner's own list (drafts and published alike), in the
/// same object shape as the public list (Run #14): the list
/// under `publications`, the tip line under `tip`.
async fn list_owner_publications(State(state): State<Arc<AppState>>) -> ApiResult<Value> {
    let publications = state
        .herald
        .all()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({
        "publications": publications,
        "tip": crate::bank::tip_json(state.bank.address().as_deref()),
    })))
}

/// The published list, with the tip line riding along
/// (Run #14): the shape is now an object — `publications`
/// (the same signed list as before) and `tip`, the Bank's one
/// address value or nulls while none is set.
async fn list_publications(State(state): State<Arc<AppState>>) -> ApiResult<Value> {
    let publications = state
        .herald
        .published()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({
        "publications": publications,
        "tip": crate::bank::tip_json(state.bank.address().as_deref()),
    })))
}

async fn get_owner_publication(
    State(state): State<Arc<AppState>>,
    Path(publication_id): Path<String>,
) -> ApiResult<Publication> {
    state
        .herald
        .get(&publication_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn get_publication(
    State(state): State<Arc<AppState>>,
    Path(publication_id): Path<String>,
) -> ApiResult<Publication> {
    let publication = state
        .herald
        .get(&publication_id)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))?;
    if publication.status != crate::herald::PublicationStatus::Published {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "Herald publication not found",
        ));
    }
    Ok(Json(publication))
}

async fn create_draft(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PublicationRequest>,
) -> ApiResult<Publication> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .herald
        .create_draft(
            request.kind,
            request.title,
            request.summary,
            request.body,
            &state.shelf_publisher_identity,
            &state.device.device_id.to_string(),
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn update_draft(
    State(state): State<Arc<AppState>>,
    Path(publication_id): Path<String>,
    Json(request): Json<PublicationRequest>,
) -> ApiResult<Publication> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .herald
        .update_draft(
            &publication_id,
            request.kind,
            request.title,
            request.summary,
            request.body,
            &state.shelf_publisher_identity,
            &state.device.device_id.to_string(),
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(herald_error)
}

async fn publish(
    State(state): State<Arc<AppState>>,
    Path(publication_id): Path<String>,
) -> ApiResult<Publication> {
    set_publication_state(state, publication_id, true).await
}

async fn unpublish(
    State(state): State<Arc<AppState>>,
    Path(publication_id): Path<String>,
) -> ApiResult<Publication> {
    set_publication_state(state, publication_id, false).await
}

async fn set_publication_state(
    state: Arc<AppState>,
    publication_id: String,
    published: bool,
) -> ApiResult<Publication> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .herald
        .set_published(
            &publication_id,
            published,
            &state.shelf_publisher_identity,
            &state.device.device_id.to_string(),
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(herald_error)
}

/// The export keeps the bare list shape it has always had —
/// it is a data export, not a face payload, so no tip rides it.
async fn export_owner_publications(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<Publication>> {
    state
        .herald
        .all()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn rss_feed(State(state): State<Arc<AppState>>) -> Response {
    let publications = match state.herald.published() {
        Ok(publications) => publications,
        Err(error) => {
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, error).into_response();
        }
    };
    let title = xml_text(&format!("{} — Herald", state.identity.display_name));
    let author = xml_text(&state.shelf_publisher_identity);
    let items = publications
        .iter()
        .map(|publication| {
            let title = xml_text(&publication.title);
            let summary = xml_text(if publication.summary.is_empty() {
                &publication.body
            } else {
                &publication.summary
            });
            let id = xml_text(&publication.publication_id);
            format!(
                "<item><title>{title}</title><description>{summary}</description><guid isPermaLink=\"false\">{id}</guid></item>"
            )
        })
        .collect::<String>();
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><rss version=\"2.0\"><channel><title>{title}</title><description>Published work by {author}</description>{items}</channel></rss>"
    );
    (
        [(header::CONTENT_TYPE, "application/rss+xml; charset=utf-8")],
        body,
    )
        .into_response()
}

// ---- The read-only page (LAN only) ----
//
// Plain server-rendered HTML over the same published-only roads: no
// script, no drafts, and every stored word escaped as text.

const PAGE_SCOPE_WORDS: &str =
    "Published on this computer. This page is visible on this network only.";
const PAGE_COMMENT_WORDS: &str = "Comments are for members, in the app.";
const PAGE_STYLE: &str = "body{margin:0 auto;max-width:44rem;padding:1.5rem;background:#FAF8FD;color:#1D1B22;font:1.05rem/1.6 system-ui,sans-serif}h1,h2,a{color:#5E2B97}.scope{background:#EFE7F8;border-radius:10px;padding:.7rem 1rem}.meta{color:#5C5866;font-size:.9rem}article{border-top:1px solid #DDD0EC;padding:.5rem 0}h1,h2,p{overflow-wrap:anywhere}p{white-space:pre-wrap}";

fn page_response(status: StatusCode, title: &str, content: &str) -> Response {
    let body = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><link rel=\"alternate\" type=\"application/rss+xml\" href=\"/api/v1/herald/feed.xml\"><style>{PAGE_STYLE}</style></head><body><p class=\"scope\">{PAGE_SCOPE_WORDS}</p>{content}<hr><p class=\"meta\">{PAGE_COMMENT_WORDS} <a href=\"/api/v1/herald/feed.xml\">RSS feed</a></p></body></html>",
        xml_text(title)
    );
    (
        status,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; style-src 'unsafe-inline'",
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

/// Kind, date and author, plus the signature line when the record's
/// signature checks out. A node's key, not a verified person.
fn page_meta(publication: &Publication) -> String {
    let kind = match publication.kind {
        PublicationKind::Article => "Article",
        PublicationKind::Newsletter => "Newsletter",
        PublicationKind::Book => "Book",
    };
    let date = publication
        .published_at_unix
        .map(|at| format!(" · {}", crate::bank::date_string(at)))
        .unwrap_or_default();
    let author = xml_text(&publication.author_identity);
    let signed = if publication.verify().is_ok() {
        format!("Signed by {author} with this node's key")
    } else {
        format!("By {author}")
    };
    format!("<p class=\"meta\">{kind}{date} · {signed}</p>")
}

async fn public_page(State(state): State<Arc<AppState>>) -> Response {
    let mut publications = match state.herald.published() {
        Ok(publications) => publications,
        Err(_) => {
            return page_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Herald",
                "<h1>Herald</h1><p>The publications could not be read.</p>",
            );
        }
    };
    // Newest first, and nothing else: no ranking.
    publications.sort_by(|a, b| b.published_at_unix.cmp(&a.published_at_unix));
    let mut content = "<h1>Herald</h1>".to_string();
    if publications.is_empty() {
        content.push_str("<p>Nothing has been published yet.</p>");
    }
    for publication in &publications {
        content.push_str(&format!(
            "<article><h2><a href=\"/herald/{}\">{}</a></h2>{}<p>{}</p></article>",
            xml_text(&publication.publication_id),
            xml_text(&publication.title),
            page_meta(publication),
            xml_text(&publication.summary),
        ));
    }
    page_response(StatusCode::OK, "Herald", &content)
}

async fn public_publication_page(
    State(state): State<Arc<AppState>>,
    Path(publication_id): Path<String>,
) -> Response {
    // The same published-only rule as the public detail road: a draft
    // answers exactly as a publication that does not exist.
    let publication = match get_publication(State(state), Path(publication_id)).await {
        Ok(Json(publication)) => publication,
        Err(_) => {
            return page_response(
                StatusCode::NOT_FOUND,
                "Herald",
                "<p><a href=\"/herald\">All publications</a></p><p>That publication is not here.</p>",
            );
        }
    };
    let paragraphs = publication
        .body
        .replace("\r\n", "\n")
        .split("\n\n")
        .filter(|paragraph| !paragraph.trim().is_empty())
        .map(|paragraph| format!("<p>{}</p>", xml_text(paragraph)))
        .collect::<String>();
    let content = format!(
        "<p><a href=\"/herald\">All publications</a></p><h1>{}</h1>{}{paragraphs}",
        xml_text(&publication.title),
        page_meta(&publication),
    );
    page_response(StatusCode::OK, &publication.title, &content)
}

/// Fetches only the reviewed built-in RSS sources. This deliberately accepts
/// a short stable ID instead of an arbitrary URL, keeping the reader away
/// from localhost/private-network SSRF targets. Items remain publisher-owned;
/// the Core returns their original feed document for local display.
async fn read_starter_feed(
    Path(feed_id): Path<String>,
) -> Result<Response, crate::server::util::ApiError> {
    let url = match feed_id.as_str() {
        "bbc-world" => "https://feeds.bbci.co.uk/news/world/rss.xml",
        "bbc-top" => "https://feeds.bbci.co.uk/news/rss.xml",
        "guardian-world" => "https://www.theguardian.com/world/rss",
        "guardian-tech" => "https://www.theguardian.com/technology/rss",
        _ => {
            return Err(api_error(
                StatusCode::NOT_FOUND,
                "Unknown built-in RSS feed",
            ));
        }
    };
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|error| {
            api_error(
                StatusCode::BAD_GATEWAY,
                format!("Could not initialize RSS reader: {error}"),
            )
        })?;
    let mut response = client
        .get(url)
        .header("User-Agent", "Macksie-Herald/0.1 (RSS reader)")
        .send()
        .await
        .map_err(|error| {
            api_error(
                StatusCode::BAD_GATEWAY,
                format!("RSS source is unavailable: {error}"),
            )
        })?;
    if !response.status().is_success() {
        return Err(api_error(
            StatusCode::BAD_GATEWAY,
            format!("RSS source returned {}", response.status()),
        ));
    }
    const MAX_RSS_BYTES: usize = 2 * 1024 * 1024;
    if response
        .content_length()
        .is_some_and(|size| size > MAX_RSS_BYTES as u64)
    {
        return Err(api_error(
            StatusCode::BAD_GATEWAY,
            "RSS source exceeded the 2 MiB limit",
        ));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| {
        api_error(
            StatusCode::BAD_GATEWAY,
            format!("Could not read RSS source: {error}"),
        )
    })? {
        if body.len().saturating_add(chunk.len()) > MAX_RSS_BYTES {
            return Err(api_error(
                StatusCode::BAD_GATEWAY,
                "RSS source exceeded the 2 MiB limit",
            ));
        }
        body.extend_from_slice(&chunk);
    }
    let text = String::from_utf8(body)
        .map_err(|_| api_error(StatusCode::BAD_GATEWAY, "RSS source was not UTF-8 XML"))?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/rss+xml; charset=utf-8"),
            (header::CACHE_CONTROL, "private, max-age=300"),
        ],
        text,
    )
        .into_response())
}

fn xml_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// A Herald write's error shaped for the road: a draft or
/// publication that does not stand is a 404 — the same answer
/// the publication read road gives — and every other plain
/// refusal is a 400. Before this mapping, editing or
/// (un)publishing a ghost answered 400 while reading it
/// answered 404 (Lane A 500-sweep, 2026-12-03).
fn herald_error(error: String) -> (StatusCode, Json<serde_json::Value>) {
    match error.as_str() {
        "Herald draft not found" | "Herald publication not found" => {
            api_error(StatusCode::NOT_FOUND, error)
        }
        _ => api_error(StatusCode::BAD_REQUEST, error),
    }
}
