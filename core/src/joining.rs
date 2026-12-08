//! Joining — the first-comment step (Run #10, Lane C).
//!
//! A member who joins from this run on is invited — as a real step
//! in the joining sequence, after the door opens — to leave a
//! first comment on the commons surface the joining flow lands on
//! (the first post of the first board their seeds founded). This
//! store is the step's whole memory: a record is written only when
//! an activation completes through the accounts door
//! (`mark_new_join`, called by the activation route and nowhere
//! else), and it is cleared only when that member's first comment
//! actually posts through the normal Plaza comment road.
//!
//! The hard rules live in what this store never does:
//! - No record, no step: a member with no record here — every
//!   member who joined before this run, and every member whose
//!   activation did not pass through the door in this run's code —
//!   is never asked, never gated, never retro-blocked. Signing in
//!   (`login`) writes nothing here.
//! - `accounts.json` is never touched by this store; the step's
//!   state lives in its own file beside it.

use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const JOINING_FILE: &str = "joining.json";

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct JoiningRecord {
    pub member: String,
    pub marked_at_unix: u64,
    /// The Plaza comment the step was completed with, once it has
    /// been. `None` is the step still standing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_comment_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at_unix: Option<u64>,
}

#[derive(Default, Deserialize, Serialize)]
struct JoiningFile {
    items: Vec<JoiningRecord>,
}

pub struct JoiningStore {
    path: PathBuf,
    data: Mutex<JoiningFile>,
}

pub fn load_joining_store(base_dir: Option<&Path>) -> AppResult<JoiningStore> {
    let path = match base_dir {
        Some(dir) => dir.join(JOINING_FILE),
        None => PathBuf::from(JOINING_FILE),
    };
    JoiningStore::load_from_path(path)
}

impl JoiningStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data = load_json::<JoiningFile>(&path)?;
        Ok(Self {
            path,
            data: Mutex::new(data),
        })
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, JoiningFile>> {
        self.data
            .lock()
            .map_err(|error| format!("Lock poisoned: {error}"))
    }

    fn save(&self, data: &JoiningFile) -> AppResult<()> {
        save_json(&self.path, data)
    }

    /// Mark a brand-new join: called by the activation door on a
    /// completed activation, and nowhere else. Idempotent — a
    /// second mark for the same member changes nothing, and a
    /// completed step is never re-opened.
    pub fn mark_new_join(&self, member: &str, now: u64) -> AppResult<JoiningRecord> {
        let mut data = self.lock()?;
        if let Some(record) = data.items.iter().find(|r| r.member == member) {
            return Ok(record.clone());
        }
        let record = JoiningRecord {
            member: member.to_string(),
            marked_at_unix: now,
            first_comment_id: None,
            completed_at_unix: None,
        };
        data.items.push(record.clone());
        self.save(&data)?;
        Ok(record)
    }

    /// The member's record, when one stands. No record is the
    /// ordinary state of every member who joined before this run.
    pub fn record_for(&self, member: &str) -> AppResult<Option<JoiningRecord>> {
        let data = self.lock()?;
        Ok(data.items.iter().find(|r| r.member == member).cloned())
    }

    /// Whether the first-comment step still stands for this
    /// member: a record exists and no first comment has posted.
    pub fn step_pending(&self, member: &str) -> AppResult<bool> {
        Ok(self
            .record_for(member)?
            .is_some_and(|record| record.first_comment_id.is_none()))
    }

    /// Clear the step with the comment that completed it. A member
    /// with no record answers an error — the step was never theirs
    /// to complete, and completing it must not invent a record for
    /// an existing member.
    pub fn complete_step(
        &self,
        member: &str,
        comment_id: &str,
        now: u64,
    ) -> AppResult<JoiningRecord> {
        let mut data = self.lock()?;
        let record = data
            .items
            .iter_mut()
            .find(|r| r.member == member)
            .ok_or_else(|| "No first-comment step stands for this member".to_string())?;
        if record.first_comment_id.is_none() {
            record.first_comment_id = Some(comment_id.to_string());
            record.completed_at_unix = Some(now);
        }
        let record = record.clone();
        self.save(&data)?;
        Ok(record)
    }
}

fn load_json<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> AppResult<T> {
    if !path.exists() {
        return Ok(T::default());
    }
    let bytes =
        fs::read(path).map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    if bytes.is_empty() {
        return Ok(T::default());
    }
    serde_json::from_slice(&bytes)
        .map_err(|error| format!("Could not parse {}: {error}", path.display()))
}

fn save_json<T: Serialize>(path: &Path, data: &T) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
        }
    }
    let bytes = serde_json::to_vec_pretty(data)
        .map_err(|error| format!("Could not serialize joining: {error}"))?;
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options
        .open(path)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))?;
    #[cfg(unix)]
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not set permissions on {}: {error}", path.display()))?;
    file.write_all(&bytes)
        .map_err(|error| format!("Could not write {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, JoiningStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = JoiningStore::load_from_path(dir.path().join("joining.json")).expect("store");
        (dir, store)
    }

    #[test]
    fn only_marked_members_stand_the_step_and_completion_clears_it() {
        let (_dir, store) = store();
        // An unmarked member (everyone who joined before this run)
        // has no step and cannot complete one.
        assert!(!store.step_pending("oldtimer").expect("pending"));
        assert!(store.complete_step("oldtimer", "c1", 10).is_err());
        store.mark_new_join("newcomer", 10).expect("mark");
        assert!(store.step_pending("newcomer").expect("pending"));
        // Marking again never re-opens or duplicates.
        store.mark_new_join("newcomer", 11).expect("remark");
        let done = store.complete_step("newcomer", "c9", 12).expect("complete");
        assert_eq!(done.first_comment_id.as_deref(), Some("c9"));
        assert!(!store.step_pending("newcomer").expect("pending"));
        store
            .mark_new_join("newcomer", 13)
            .expect("remark after done");
        assert!(!store.step_pending("newcomer").expect("still done"));
    }
}
