//! Notification system — local-first, works without internet.
//! Events from any Ward (messages, posts, relationships, blocks) land here
//! and are surfaced through a single `/api/v1/notifications` endpoint.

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

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Notification {
    pub id: String,
    pub kind: String,
    pub source_identity: String,
    pub summary: String,
    pub payload: Value,
    pub created_at_unix: u64,
    pub read: bool,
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

impl NotificationStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let items = if path.exists() {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
                .map_err(|e| format!("Could not secure {}: {e}", path.display()))?;
            let text = fs::read_to_string(&path)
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
        kind: String,
        source_identity: String,
        summary: String,
        payload: Value,
        created_at_unix: u64,
    ) -> AppResult<Notification> {
        let notification = Notification {
            id: Uuid::new_v4().to_string(),
            kind,
            source_identity,
            summary,
            payload,
            created_at_unix,
            read: false,
        };
        let mut items = self
            .items
            .lock()
            .map_err(|_| "Notification lock failed".to_string())?;
        items.push(notification.clone());
        self.save(&items)?;
        Ok(notification)
    }

    pub fn list(&self) -> AppResult<Vec<Notification>> {
        Ok(self
            .items
            .lock()
            .map_err(|_| "Notification lock failed".to_string())?
            .clone())
    }

    pub fn mark_read(&self, id: &str) -> AppResult<Notification> {
        let mut items = self
            .items
            .lock()
            .map_err(|_| "Notification lock failed".to_string())?;
        let notification = items
            .iter_mut()
            .find(|n| n.id == id)
            .ok_or_else(|| "Notification not found".to_string())?;
        notification.read = true;
        let updated = notification.clone();
        let snapshot = items.clone();
        drop(items);
        self.save(&snapshot)?;
        Ok(updated)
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
        file.write_all(format!("{text}\n").as_bytes())
            .map_err(|e| format!("Could not write {}: {e}", self.path.display()))?;
        fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("Could not secure {}: {e}", self.path.display()))
    }
}
