//! Talk — direct messages between the members of the world.
//!
//! The two-person test world holds exactly two accounts, so the
//! conversation is the pair: a member sends to the other member,
//! and listing shows everything the pair has said, oldest first,
//! with a `since` cursor (the last message id seen) for polling.
//! The sender is never a claim in a request — the routes resolve
//! it from the accounts session (see `routes::messages`) — and the
//! store below is only the record: who from, who to, the words,
//! and when.
//!
//! Persistence mirrors `seeds.rs`: one JSON file in the state dir
//! (`talk-messages.json`), a `Mutex`-guarded in-memory copy, mode
//! 0600, rewritten whole on each send — the right size for two
//! people talking.
//!
//! Deliberately NOT here (v1): voice and video, media attachments,
//! group conversations, read receipts, editing, deletion. The
//! record is append-only.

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

pub const MESSAGES_PROTOCOL_VERSION: u8 = 1;

/// The most words one message may carry: 4 KiB of UTF-8. A message
/// is a letter, not a document — longer texts belong to Mail and
/// the commons.
pub const MAX_MESSAGE_BODY_BYTES: usize = 4 * 1024;

const MAX_NAME_BYTES: usize = 128;

/// One message between two members. `id` is the store's own
/// sequence (1, 2, 3, …): it orders the conversation and doubles
/// as the polling cursor — a reader asks for everything after the
/// last id it saw.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct DirectMessage {
    pub id: u64,
    pub from: String,
    pub to: String,
    pub body: String,
    pub sent_at_unix: u64,
}

#[derive(Default, Deserialize, Serialize)]
struct MessagesFile {
    /// The next id to hand out. Zero only in a file that predates
    /// the counter; `send` treats it as 1.
    next_id: u64,
    items: Vec<DirectMessage>,
}

/// File-backed store for the pair's messages. Mirrors `SeedStore`'s
/// persistence pattern (one JSON file, `Mutex`-guarded in-memory
/// copy, 0600).
pub struct MessageStore {
    path: PathBuf,
    file: Mutex<MessagesFile>,
}

pub fn load_message_store(base_dir: Option<&Path>) -> AppResult<MessageStore> {
    let path = crate::paths::state_dir(base_dir)?.join("talk-messages.json");
    MessageStore::load_from_path(path)
}

impl MessageStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let file = load_json::<MessagesFile>(&path)?;
        Ok(Self {
            path,
            file: Mutex::new(file),
        })
    }

    fn save(&self, file: &MessagesFile) -> AppResult<()> {
        save_json(&self.path, file)
    }

    /// Record a message from `from` to `to`. The store's rules are
    /// the shape of the thing itself: a member does not write to
    /// themselves, and a message carries some words but not a
    /// document's worth. Whether `to` is a real account is the
    /// routes' check (they hold the accounts store), exactly as
    /// planting checks the invitee there.
    pub fn send(
        &self,
        from: &str,
        to: &str,
        body: &str,
        sent_at_unix: u64,
    ) -> AppResult<DirectMessage> {
        require_name(from, "Sender")?;
        require_name(to, "Recipient")?;
        if from == to {
            return Err("A member does not send messages to themselves".to_string());
        }
        require_text(body, "Message", MAX_MESSAGE_BODY_BYTES)?;

        let mut file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        let id = if file.next_id == 0 { 1 } else { file.next_id };
        let message = DirectMessage {
            id,
            from: from.to_string(),
            to: to.to_string(),
            body: body.to_string(),
            sent_at_unix,
        };
        file.items.push(message.clone());
        file.next_id = id + 1;
        self.save(&file)?;
        Ok(message)
    }

    /// The conversation as `member` sees it: every message the
    /// member sent or received with an id after `since`, oldest
    /// first. In the two-member world that is the whole pair
    /// conversation; a name outside it sees nothing.
    pub fn list_for(&self, member: &str, since: u64) -> AppResult<Vec<DirectMessage>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        Ok(file
            .items
            .iter()
            .filter(|message| {
                message.id > since && (message.from == member || message.to == member)
            })
            .cloned()
            .collect())
    }

    /// The newest message id in the store (0 when the pair has
    /// never spoken) — the cursor a caught-up reader holds.
    pub fn latest_id(&self) -> AppResult<u64> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        Ok(file.items.last().map(|message| message.id).unwrap_or(0))
    }
}

fn require_name(value: &str, label: &str) -> AppResult<()> {
    if value.trim().is_empty() {
        return Err(format!("{label} name is empty"));
    }
    if value.len() > MAX_NAME_BYTES {
        return Err(format!("{label} name exceeds {MAX_NAME_BYTES} bytes"));
    }
    Ok(())
}

fn require_text(value: &str, label: &str, max_bytes: usize) -> AppResult<()> {
    if value.trim().is_empty() {
        return Err(format!("{label} is empty"));
    }
    if value.len() > max_bytes {
        return Err(format!("{label} exceeds {max_bytes} bytes"));
    }
    Ok(())
}

fn load_json<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> AppResult<T> {
    if !path.exists() {
        return Ok(T::default());
    }
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|error| format!("Invalid file {}: {error}", path.display()))
}

fn save_json<T: Serialize>(path: &Path, data: &T) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid path: {}", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text =
        serde_json::to_string_pretty(data).map_err(|error| format!("Could not serialize: {error}"))?;

    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))?;

    file.write_all(format!("{text}\n").as_bytes())
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn store() -> (tempfile::TempDir, MessageStore) {
        let dir = tempdir().expect("tempdir");
        let store =
            MessageStore::load_from_path(dir.path().join("talk-messages.json")).expect("store");
        (dir, store)
    }

    #[test]
    fn send_and_list_in_order_with_cursor() {
        let (_dir, store) = store();
        let first = store.send("knight", "dame", "Good morrow.", 100).unwrap();
        let second = store
            .send("dame", "knight", "And to you, knight.", 200)
            .unwrap();
        let third = store.send("knight", "dame", "The door holds.", 300).unwrap();
        assert_eq!((first.id, second.id, third.id), (1, 2, 3));
        assert_eq!(store.latest_id().unwrap(), 3);

        // Both members see the whole pair conversation, oldest first.
        for member in ["knight", "dame"] {
            let all = store.list_for(member, 0).unwrap();
            assert_eq!(
                all.iter().map(|m| m.id).collect::<Vec<_>>(),
                vec![1, 2, 3],
                "{member} should see the whole conversation"
            );
        }

        // The cursor returns only what is newer than it.
        let newer = store.list_for("dame", first.id).unwrap();
        assert_eq!(
            newer.iter().map(|m| m.id).collect::<Vec<_>>(),
            vec![2, 3]
        );
        assert!(store.list_for("knight", third.id).unwrap().is_empty());

        // A name outside the pair has no conversation here.
        assert!(store.list_for("linz", 0).unwrap().is_empty());
    }

    #[test]
    fn send_refuses_self_empty_and_oversized() {
        let (_dir, store) = store();
        assert!(store.send("knight", "knight", "Hello?", 1).is_err());
        assert!(store.send("knight", "dame", "", 1).is_err());
        assert!(store.send("knight", "dame", "   ", 1).is_err());
        let oversized = "x".repeat(MAX_MESSAGE_BODY_BYTES + 1);
        assert!(store.send("knight", "dame", &oversized, 1).is_err());
        // Exactly at the cap is a message, not an error.
        let at_cap = "x".repeat(MAX_MESSAGE_BODY_BYTES);
        assert!(store.send("knight", "dame", &at_cap, 1).is_ok());
        // The refusals recorded nothing.
        assert_eq!(store.list_for("knight", 0).unwrap().len(), 1);
    }

    #[test]
    fn messages_survive_a_reload() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("talk-messages.json");
        {
            let store = MessageStore::load_from_path(path.clone()).expect("store");
            store.send("knight", "dame", "First words.", 42).unwrap();
            store.send("dame", "knight", "First answer.", 43).unwrap();
        }
        let reopened = MessageStore::load_from_path(path).expect("reopened store");
        let all = reopened.list_for("knight", 0).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].body, "First words.");
        assert_eq!(all[1].from, "dame");
        // The id sequence continues where the last life left it.
        let next = reopened.send("knight", "dame", "Again.", 44).unwrap();
        assert_eq!(next.id, 3);
    }
}
