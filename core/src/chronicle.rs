//! Chronicle — persistent signed event history.
//!
//! Records personal memories and application events published by local Ward
//! clients or game clients through the Bridge protocol. Each event is signed
//! by the Keep and persisted to `chronicle.json` in the state directory.
//!
//! This store is the canonical persistence path for Bridge Chronicle
//! events. The continuity ledger (`continuity.rs`) defines the lower-level
//! protocol event format; this store holds the higher-level application
//! events that games and the desktop shell produce and consume.

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

/// A Chronicle event — the canonical persistent record of something that
/// happened in the Macksie world. Signed by the Keep on publish.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ChronicleEvent {
    pub event_id: String,
    pub event_type: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub participants: Vec<String>,
    pub occurred_at_unix: u64,
    pub published_at_unix: u64,
    pub publisher_identity: String,
    pub publisher_device: String,
    pub visibility: ChronicleVisibility,
    pub payload_hash: String,
    pub keep_signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChronicleVisibility {
    Private,
    Friends,
    Guild,
    Public,
}

/// Filter for querying Chronicle events.
#[derive(Default)]
pub struct ChronicleFilter {
    pub event_type: Option<String>,
    pub identity: Option<String>,
    pub since_unix: Option<u64>,
    pub limit: usize,
}

// ---------------------------------------------------------------------------
// On-disk format
// ---------------------------------------------------------------------------

#[derive(Clone, Default, Deserialize, Serialize)]
struct ChronicleFile {
    #[serde(default)]
    events: Vec<ChronicleEvent>,
    #[serde(default)]
    deleted_event_ids: Vec<String>,
}

// ---------------------------------------------------------------------------
// Store
// ---------------------------------------------------------------------------

pub struct ChronicleStore {
    path: PathBuf,
    state: Mutex<ChronicleFile>,
}

pub fn load_chronicle_store(base_dir: Option<&Path>) -> AppResult<ChronicleStore> {
    ChronicleStore::load_from_path(state_dir(base_dir)?.join("chronicle.json"))
}

impl ChronicleStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let state = if path.exists() {
            serde_json::from_str(
                &std::fs::read_to_string(&path)
                    .map_err(|error| format!("Could not read {}: {error}", path.display()))?,
            )
            .map_err(|error| format!("Invalid Chronicle state {}: {error}", path.display()))?
        } else {
            ChronicleFile::default()
        };
        Ok(Self {
            path,
            state: Mutex::new(state),
        })
    }

    /// Publish a new event. Persists to disk before returning.
    pub fn publish(&self, event: ChronicleEvent) -> AppResult<ChronicleEvent> {
        let mut state = self.lock()?;
        if state.deleted_event_ids.contains(&event.event_id) {
            return Err("Chronicle event was deleted and cannot be restored".to_string());
        }
        if let Some(existing) = state
            .events
            .iter()
            .find(|existing| existing.event_id == event.event_id)
        {
            return if existing == &event {
                Ok(existing.clone())
            } else {
                Err("Chronicle event ID already exists with different content".to_string())
            };
        }
        let mut next = state.clone();
        next.events.push(event.clone());
        self.persist(&next)?;
        *state = next;
        Ok(event)
    }

    /// Permanently remove an event from this Core and retain a tombstone so a
    /// retry with the same event ID cannot silently restore it.
    pub fn delete(&self, event_id: &str) -> AppResult<()> {
        let mut state = self.lock()?;
        let mut next = state.clone();
        let before = next.events.len();
        next.events.retain(|event| event.event_id != event_id);
        if next.events.len() == before {
            return Err("Chronicle event not found".to_string());
        }
        if !next
            .deleted_event_ids
            .iter()
            .any(|deleted| deleted == event_id)
        {
            next.deleted_event_ids.push(event_id.to_string());
        }
        self.persist(&next)?;
        *state = next;
        Ok(())
    }

    /// Owner export includes deletion tombstones to prevent same-ID
    /// resurrection if imported into another Chronicle-aware service.
    pub fn export(&self, identity: &str) -> AppResult<(Vec<ChronicleEvent>, Vec<String>)> {
        let state = self.lock()?;
        let mut events: Vec<_> = state
            .events
            .iter()
            .filter(|event| event.publisher_identity == identity)
            .cloned()
            .collect();
        events.sort_by(|a, b| b.occurred_at_unix.cmp(&a.occurred_at_unix));
        let mut deleted_event_ids = state.deleted_event_ids.clone();
        deleted_event_ids.sort();
        Ok((events, deleted_event_ids))
    }

    /// List events matching the filter, newest first.
    pub fn events(&self, filter: &ChronicleFilter) -> AppResult<Vec<ChronicleEvent>> {
        let state = self.lock()?;
        let mut results: Vec<ChronicleEvent> = state
            .events
            .iter()
            .filter(|e| {
                if let Some(ref event_type) = filter.event_type {
                    if &e.event_type != event_type {
                        return false;
                    }
                }
                if let Some(ref identity) = filter.identity {
                    if &e.publisher_identity != identity {
                        return false;
                    }
                }
                if let Some(since) = filter.since_unix {
                    if e.occurred_at_unix < since {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect();

        // Newest first.
        results.sort_by(|a, b| b.occurred_at_unix.cmp(&a.occurred_at_unix));

        if filter.limit > 0 {
            results.truncate(filter.limit);
        }

        Ok(results)
    }

    /// Total number of persisted events.
    pub fn count(&self) -> AppResult<usize> {
        Ok(self.lock()?.events.len())
    }

    // -- internals ---------------------------------------------------------

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, ChronicleFile>> {
        self.state
            .lock()
            .map_err(|_| "Chronicle store lock failed".to_string())
    }

    fn persist(&self, state: &ChronicleFile) -> AppResult<()> {
        let encoded = serde_json::to_vec_pretty(state)
            .map_err(|error| format!("Could not serialize Chronicle state: {error}"))?;
        write_private_file_atomic(&self.path, [encoded.as_slice(), b"\n"].concat())
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn test_store() -> (ChronicleStore, TempDir) {
        let dir = TempDir::new().expect("temp dir");
        let path = dir.path().join("chronicle.json");
        let store = ChronicleStore::load_from_path(path).expect("load store");
        (store, dir)
    }

    fn sample_event(id: &str, event_type: &str, title: &str, ts: u64) -> ChronicleEvent {
        ChronicleEvent {
            event_id: id.into(),
            event_type: event_type.into(),
            title: title.into(),
            description: None,
            tags: vec![],
            participants: vec![],
            occurred_at_unix: ts,
            published_at_unix: ts,
            publisher_identity: "maxwell@macksie.com".into(),
            publisher_device: "megadesk".into(),
            visibility: ChronicleVisibility::Private,
            payload_hash: "sha256:abc".into(),
            keep_signature: "sig".into(),
        }
    }

    #[test]
    fn publish_and_read_round_trip() {
        let (store, _dir) = test_store();

        let event = sample_event("evt-1", "game.match", "Won the match", 1000);
        let stored = store.publish(event.clone()).expect("publish");
        assert_eq!(stored.event_id, "evt-1");

        let events = store.events(&ChronicleFilter::default()).expect("list");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event_id, "evt-1");
        assert_eq!(events[0].title, "Won the match");
    }

    #[test]
    fn persistence_across_reload() {
        let dir = TempDir::new().expect("temp dir");
        let path = dir.path().join("chronicle.json");

        // Write an event with the first store instance.
        {
            let store = ChronicleStore::load_from_path(path.clone()).expect("load");
            store
                .publish(sample_event("evt-1", "game.match", "Won", 1000))
                .expect("publish");
            store
                .publish(sample_event(
                    "evt-2",
                    "social.friend",
                    "Added Scarlett",
                    2000,
                ))
                .expect("publish");
            assert_eq!(store.count().unwrap(), 2);
        }

        // Reload from the same path — events must survive.
        {
            let store = ChronicleStore::load_from_path(path).expect("reload");
            assert_eq!(store.count().unwrap(), 2);

            let events = store.events(&ChronicleFilter::default()).expect("list");
            assert_eq!(events.len(), 2);
            // Newest first.
            assert_eq!(events[0].event_id, "evt-2");
            assert_eq!(events[1].event_id, "evt-1");
        }
    }

    #[test]
    fn filter_by_event_type() {
        let (store, _dir) = test_store();
        store
            .publish(sample_event("e1", "game.match", "Won", 1000))
            .unwrap();
        store
            .publish(sample_event("e2", "social.friend", "Added friend", 2000))
            .unwrap();
        store
            .publish(sample_event("e3", "game.match", "Lost", 3000))
            .unwrap();

        let matches = store
            .events(&ChronicleFilter {
                event_type: Some("game.match".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(matches.len(), 2);
        assert!(matches.iter().all(|e| e.event_type == "game.match"));
    }

    #[test]
    fn filter_by_since() {
        let (store, _dir) = test_store();
        store
            .publish(sample_event("e1", "game.match", "Old", 500))
            .unwrap();
        store
            .publish(sample_event("e2", "game.match", "New", 2000))
            .unwrap();

        let recent = store
            .events(&ChronicleFilter {
                since_unix: Some(1000),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].event_id, "e2");
    }

    #[test]
    fn filter_by_limit() {
        let (store, _dir) = test_store();
        for i in 0..10 {
            store
                .publish(sample_event(
                    &format!("e{i}"),
                    "game.match",
                    &format!("Match {i}"),
                    i * 100,
                ))
                .unwrap();
        }

        let limited = store
            .events(&ChronicleFilter {
                limit: 3,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(limited.len(), 3);
        // Newest first: e9 (900), e8 (800), e7 (700).
        assert_eq!(limited[0].event_id, "e9");
    }

    #[test]
    fn empty_store_returns_empty() {
        let (store, _dir) = test_store();
        let events = store.events(&ChronicleFilter::default()).unwrap();
        assert!(events.is_empty());
        assert_eq!(store.count().unwrap(), 0);
    }
}
