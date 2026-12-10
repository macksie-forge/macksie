//! The public Library shelf, read from the entrance (app-gaps
//! brief 5, Branch A).
//!
//! The founding shelf of public-domain works lives on the porch
//! (macksie.com's entrance), which serves it as JSON at
//! `GET /api/v1/library`. The Core stores none of it: this is a
//! small cached reader in the `ScrollWaiting` shape — a
//! five-minute cache, the last good rows when the entrance is
//! down, and an empty shelf when no entrance is configured.

use serde::Serialize;
use std::sync::Mutex;

/// How long a fetched shelf stands before the reader asks the
/// entrance again (seconds).
pub const SHELF_TTL: u64 = 300;

#[derive(Clone, Debug, Default, Serialize)]
pub struct ShelfRow {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub author: String,
    pub year: Option<i64>,
    pub license: String,
    pub source: String,
    pub source_name: String,
}

#[derive(Default)]
struct ShelfCache {
    fetched_at: u64,
    rows: Vec<ShelfRow>,
}

pub struct PublicShelf {
    cache: Mutex<ShelfCache>,
    client: reqwest::Client,
}

impl Default for PublicShelf {
    fn default() -> Self {
        Self {
            cache: Mutex::new(ShelfCache::default()),
            client: reqwest::Client::new(),
        }
    }
}

impl PublicShelf {
    pub fn new() -> Self {
        Self::default()
    }

    /// The shelf as the entrance last told it. Refreshes from
    /// `{base}/api/v1/library` when the cache is older than
    /// [`SHELF_TTL`]; a failed refresh keeps the last good rows
    /// answering, and an unconfigured house reads an empty shelf.
    pub async fn shelf(&self, base: Option<&str>, now: u64) -> Vec<ShelfRow> {
        let Some(base) = base else {
            return Vec::new();
        };
        let stale = {
            let cache = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            cache.fetched_at == 0 || now.saturating_sub(cache.fetched_at) > SHELF_TTL
        };
        if stale {
            let url = format!("{}/api/v1/library", base.trim_end_matches('/'));
            if let Ok(response) = self.client.get(url).send().await
                && response.status().is_success()
                && let Ok(value) = response.json::<serde_json::Value>().await
                && let Some(shelf) = value.get("shelf").and_then(|shelf| shelf.as_array())
            {
                let rows: Vec<ShelfRow> = shelf
                    .iter()
                    .filter_map(|row| {
                        let title = row.get("title")?.as_str()?.to_string();
                        Some(ShelfRow {
                            id: row
                                .get("id")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string(),
                            kind: row
                                .get("kind")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string(),
                            title,
                            author: row
                                .get("author")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string(),
                            year: row.get("year").and_then(|v| v.as_i64()),
                            license: row
                                .get("license")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string(),
                            source: row
                                .get("source")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string(),
                            source_name: row
                                .get("sourceName")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string(),
                        })
                    })
                    .collect();
                let mut cache = self
                    .cache
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                cache.rows = rows;
                cache.fetched_at = now;
            }
        }
        self.cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .rows
            .clone()
    }
}
