//! Notification system — local-first, works without internet.
//! Events from any Ward (messages, posts, relationships, blocks) land here
//! and are surfaced through a single `/api/v1/notifications` endpoint.
//!
//! Each notification carries an `owner`: the member identity it
//! belongs to. Member roads answer only the caller's own entries;
//! the node's local roads answer the node's own identity plus
//! legacy ownerless entries (owner = "", written before owners
//! stood). An id owned by another member answers exactly like an
//! id that does not stand — no oracle.

use crate::{error::AppResult, paths::state_dir};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

/// The most notifications kept per owner. Older entries of the
/// same owner are pruned first when a push passes the cap.
pub const NOTIFICATIONS_PER_OWNER_CAP: usize = 300;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Notification {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub owner: String,
    pub source_identity: String,
    pub summary: String,
    pub payload: Value,
    pub created_at_unix: u64,
    pub read: bool,
    /// Exactly-once key for event producers (run #8): when a
    /// producer pushes with `push_once`, an existing entry for
    /// the same owner carrying the same key is returned instead
    /// of a second entry being written — so a retried or
    /// concurrent send of the same underlying event notifies
    /// once. Absent on entries written before keys stood, and
    /// on plain `push` entries (reminders and other one-shot
    /// writes keep their fire-once semantics upstream).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dedupe_key: Option<String>,
}

pub fn no_such_notification() -> String {
    "That notification is no longer there. It may have been removed already.".to_string()
}

#[derive(Default, Deserialize, Serialize)]
struct NotificationFile {
    items: Vec<Notification>,
}

pub struct NotificationStore {
    path: PathBuf,
    items: Mutex<Vec<Notification>>,
}

pub fn load_notification_store(base_dir: Option<&Path>) -> AppResult<NotificationStore> {
    let path = state_dir(base_dir)?.join("notifications.json");
    NotificationStore::load_from_path(path)
}

fn normalize_owner(owner: &str) -> String {
    owner.trim().to_lowercase()
}

impl NotificationStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let items = if path.exists() {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
                .map_err(|e| format!("Could not secure {}: {e}", path.display()))?;
            let text = crate::state_seal::read_to_string(&path)
                .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
            serde_json::from_str::<NotificationFile>(&text)
                .map_err(|e| format!("Invalid {}: {e}", path.display()))?
                .items
        } else {
            Vec::new()
        };
        Ok(Self {
            path,
            items: Mutex::new(items),
        })
    }

    pub fn push(
        &self,
        owner: &str,
        kind: String,
        source_identity: String,
        summary: String,
        payload: Value,
        created_at_unix: u64,
    ) -> AppResult<Notification> {
        self.push_with_key(
            owner,
            kind,
            source_identity,
            summary,
            payload,
            created_at_unix,
            None,
        )
    }

    /// Push, unless an entry for this owner already carries
    /// `dedupe_key` — then that entry is returned unchanged and
    /// nothing is written. The check and the write hold the
    /// same lock, so concurrent producers of the same event
    /// still land exactly one entry.
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn push_once(
        &self,
        owner: &str,
        kind: String,
        source_identity: String,
        summary: String,
        payload: Value,
        created_at_unix: u64,
        dedupe_key: &str,
    ) -> AppResult<Notification> {
        self.push_with_key(
            owner,
            kind,
            source_identity,
            summary,
            payload,
            created_at_unix,
            Some(dedupe_key.to_string()),
        )
    }

    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    fn push_with_key(
        &self,
        owner: &str,
        kind: String,
        source_identity: String,
        summary: String,
        payload: Value,
        created_at_unix: u64,
        dedupe_key: Option<String>,
    ) -> AppResult<Notification> {
        let owner = normalize_owner(owner);
        let notification = Notification {
            id: Uuid::new_v4().to_string(),
            kind,
            owner: owner.clone(),
            source_identity,
            summary,
            payload,
            created_at_unix,
            read: false,
            dedupe_key,
        };
        let mut items = self.items.lock().map_err(|_| {
            "Something went wrong with your notifications. Please try again.".to_string()
        })?;
        if let Some(key) = &notification.dedupe_key
            && let Some(existing) = items.iter().find(|n| {
                n.owner == notification.owner && n.dedupe_key.as_deref() == Some(key.as_str())
            })
        {
            return Ok(existing.clone());
        }
        items.push(notification.clone());
        // Prune: keep at most the newest CAP entries per owner.
        let count = items.iter().filter(|n| n.owner == owner).count();
        if count > NOTIFICATIONS_PER_OWNER_CAP {
            let mut to_drop = count - NOTIFICATIONS_PER_OWNER_CAP;
            items.retain(|n| {
                if to_drop > 0 && n.owner == owner {
                    to_drop -= 1;
                    false
                } else {
                    true
                }
            });
        }
        self.save(&items)?;
        Ok(notification)
    }

    pub fn list(&self) -> AppResult<Vec<Notification>> {
        Ok(self
            .items
            .lock()
            .map_err(|_| {
                "Something went wrong with your notifications. Please try again.".to_string()
            })?
            .clone())
    }

    /// Caller's own notifications, newest first.
    pub fn list_for_owner(&self, owner: &str) -> AppResult<Vec<Notification>> {
        let owner = normalize_owner(owner);
        let mut out: Vec<Notification> = self
            .list()?
            .into_iter()
            .filter(|n| n.owner == owner)
            .collect();
        out.reverse();
        Ok(out)
    }

    /// Node-local reading: the node's own identity plus legacy ownerless.
    pub fn list_local(&self, node_identity: &str) -> AppResult<Vec<Notification>> {
        let node = normalize_owner(node_identity);
        Ok(self
            .list()?
            .into_iter()
            .filter(|n| n.owner == node || n.owner.is_empty())
            .collect())
    }

    fn visible_to(owner_field: &str, owner: &str, local: bool, node: &str) -> bool {
        if local {
            owner_field == node || owner_field.is_empty()
        } else {
            owner_field == owner
        }
    }

    pub fn mark_read(&self, id: &str) -> AppResult<Notification> {
        // Legacy unscoped mark-read (kept for compatibility).
        self.mark_read_scoped(id, "", false, "")
    }
    pub fn mark_read_for_owner(&self, id: &str, owner: &str) -> AppResult<Notification> {
        self.mark_read_scoped(id, &normalize_owner(owner), false, "")
    }
    pub fn mark_read_local(&self, id: &str, node_identity: &str) -> AppResult<Notification> {
        self.mark_read_scoped(id, "", true, &normalize_owner(node_identity))
    }
    fn mark_read_scoped(
        &self,
        id: &str,
        owner: &str,
        local: bool,
        node: &str,
    ) -> AppResult<Notification> {
        let mut items = self.items.lock().map_err(|_| {
            "Something went wrong with your notifications. Please try again.".to_string()
        })?;
        // Unscoped legacy path: owner=="" && !local means any (only used where caller already authorized as node).
        let notification = items
            .iter_mut()
            .find(|n| {
                n.id == id
                    && ((!local && owner.is_empty())
                        || Self::visible_to(&n.owner.clone(), owner, local, node))
            })
            .ok_or_else(no_such_notification)?;
        notification.read = true;
        let updated = notification.clone();
        let snapshot = items.clone();
        drop(items);
        self.save(&snapshot)?;
        Ok(updated)
    }

    pub fn dismiss_for_owner(&self, id: &str, owner: &str) -> AppResult<Notification> {
        let owner = normalize_owner(owner);
        self.dismiss_scoped(id, &owner, false, "")
    }
    pub fn dismiss_local(&self, id: &str, node_identity: &str) -> AppResult<Notification> {
        self.dismiss_scoped(id, "", true, &normalize_owner(node_identity))
    }
    fn dismiss_scoped(
        &self,
        id: &str,
        owner: &str,
        local: bool,
        node: &str,
    ) -> AppResult<Notification> {
        let mut items = self.items.lock().map_err(|_| {
            "Something went wrong with your notifications. Please try again.".to_string()
        })?;
        let pos = items
            .iter()
            .position(|n| n.id == id && Self::visible_to(&n.owner, owner, local, node))
            .ok_or_else(no_such_notification)?;
        let removed = items.remove(pos);
        let snapshot = items.clone();
        drop(items);
        self.save(&snapshot)?;
        Ok(removed)
    }

    fn save(&self, items: &[Notification]) -> AppResult<()> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| format!("Invalid path: {}", self.path.display()))?;
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
        let text = serde_json::to_string_pretty(&NotificationFile {
            items: items.to_vec(),
        })
        .map_err(|e| format!("Could not serialize: {e}"))?;
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&self.path)
            .map_err(|e| format!("Could not open {}: {e}", self.path.display()))?;
        file.write_all(&crate::state_seal::seal_for(
            &self.path,
            format!("{text}\n").as_bytes(),
        )?)
        .map_err(|e| format!("Could not write {}: {e}", self.path.display()))?;
        fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("Could not secure {}: {e}", self.path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;
    fn store() -> (tempfile::TempDir, NotificationStore) {
        let dir = tempdir().expect("tempdir");
        let s = NotificationStore::load_from_path(dir.path().join("notifications.json"))
            .expect("store");
        (dir, s)
    }
    fn push(s: &NotificationStore, owner: &str, summary: &str, at: u64) -> Notification {
        s.push(
            owner,
            "reminder".into(),
            owner.into(),
            summary.into(),
            json!({}),
            at,
        )
        .expect("push")
    }
    #[test]
    fn push_list_owner_scoping_and_newest_first() {
        let (_d, s) = store();
        push(&s, "knight", "one", 100);
        push(&s, "knight", "two", 101);
        push(&s, "dame", "hers", 102);
        let mine = s.list_for_owner("knight").expect("list");
        assert_eq!(mine.len(), 2);
        assert_eq!(mine[0].summary, "two");
        assert_eq!(mine[1].summary, "one");
        assert_eq!(mine[0].owner, "knight");
        assert_eq!(s.list_for_owner("dame").expect("list").len(), 1);
        assert!(s.list_for_owner("nobody").expect("list").is_empty());
    }
    #[test]
    fn legacy_ownerless_loads_and_is_local_only() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("notifications.json");
        std::fs::write(&path, r#"{"items":[{"id":"old1","kind":"note","source_identity":"x","summary":"legacy","payload":{},"created_at_unix":1,"read":false}]}"#).expect("write");
        let s = NotificationStore::load_from_path(path).expect("load");
        let all = s.list().expect("list");
        assert_eq!(all[0].owner, "");
        assert_eq!(s.list_local("knight").expect("local").len(), 1);
        assert!(s.list_for_owner("knight").expect("mine").is_empty());
        // local mark-read works for legacy, member mark-read does not
        assert!(s.mark_read_for_owner("old1", "knight").is_err());
        assert!(
            s.mark_read_local("old1", "knight")
                .expect("local read")
                .read
        );
    }
    #[test]
    fn read_and_dismiss_are_owner_scoped_no_oracle() {
        let (_d, s) = store();
        let n = push(&s, "knight", "mine", 100);
        let err = s.mark_read_for_owner(&n.id, "dame").unwrap_err();
        assert_eq!(
            err,
            "That notification is no longer there. It may have been removed already."
        );
        let err2 = s.mark_read_for_owner("no-such-id", "dame").unwrap_err();
        assert_eq!(err, err2);
        assert!(s.dismiss_for_owner(&n.id, "dame").is_err());
        assert_eq!(s.list_for_owner("knight").expect("list").len(), 1);
        let read = s.mark_read_for_owner(&n.id, "knight").expect("read");
        assert!(read.read);
        let gone = s.dismiss_for_owner(&n.id, "knight").expect("dismiss");
        assert_eq!(gone.id, n.id);
        assert!(s.list_for_owner("knight").expect("list").is_empty());
        assert!(s.dismiss_for_owner(&n.id, "knight").is_err());
    }
    #[test]
    fn push_once_is_exactly_once_per_owner_and_key() {
        let (_d, s) = store();
        let a = s
            .push_once(
                "knight",
                "talk".into(),
                "dame".into(),
                "New message from dame".into(),
                json!({}),
                100,
                "talk:msg-1",
            )
            .expect("first");
        let b = s
            .push_once(
                "knight",
                "talk".into(),
                "dame".into(),
                "New message from dame".into(),
                json!({}),
                101,
                "talk:msg-1",
            )
            .expect("retry");
        assert_eq!(a.id, b.id);
        assert_eq!(s.list_for_owner("knight").expect("list").len(), 1);
        // Same key, another owner: a separate entry (keys are per-owner).
        let c = s
            .push_once(
                "dame",
                "talk".into(),
                "knight".into(),
                "New message from knight".into(),
                json!({}),
                102,
                "talk:msg-1",
            )
            .expect("other owner");
        assert_ne!(a.id, c.id);
        // A different key is a different event.
        let e = s
            .push_once(
                "knight",
                "talk".into(),
                "dame".into(),
                "New message from dame".into(),
                json!({}),
                103,
                "talk:msg-2",
            )
            .expect("second event");
        assert_ne!(a.id, e.id);
        assert_eq!(s.list_for_owner("knight").expect("list").len(), 2);
        // Plain push never dedupes.
        push(&s, "knight", "again", 104);
        push(&s, "knight", "again", 105);
        assert_eq!(s.list_for_owner("knight").expect("list").len(), 4);
    }

    #[test]
    fn push_prunes_to_newest_300_per_owner() {
        let (_d, s) = store();
        for i in 0..305 {
            push(&s, "knight", &format!("n{i}"), 100 + i as u64);
        }
        push(&s, "dame", "hers", 999);
        let mine = s.list_for_owner("knight").expect("list");
        assert_eq!(mine.len(), 300);
        assert_eq!(mine[0].summary, "n304");
        assert_eq!(mine[299].summary, "n5");
        assert_eq!(s.list_for_owner("dame").expect("list").len(), 1);
    }
    #[test]
    fn local_scope_includes_node_and_legacy_not_others() {
        let (_d, s) = store();
        push(&s, "knight.macksie.local", "node own", 100);
        push(&s, "dame", "hers", 101);
        let local = s.list_local("knight.macksie.local").expect("local");
        assert_eq!(local.len(), 1);
        assert_eq!(local[0].summary, "node own");
    }
}
