//! Comments everywhere (Run #10, Lane C) — the shared comment
//! substrate every content surface that is not Ivy, the Plaza, or
//! the Directory speaks through.
//!
//! Ivy's comment pattern, generalized cleanly rather than copied a
//! sixth time: a comment is a signed record in the Plaza/Ivy shape
//! (same body bound, a flat thread with one level of replies —
//! `parent_comment_id` names a top-level comment on the same
//! target, never a reply), a demoted member's comment is born held
//! (the route lays that mark through `hold_comment`, in the same
//! breath, as the boards and Ivy roads do), held comments are
//! withheld from every reader but their author, and the target's
//! owner holds the release valve the Run #9 Ivy lane built:
//! the owner — and only the owner — lists the held comments on
//! their own target and places (publishes) or refuses (removes)
//! each one. A target that is not the member's own answers
//! "Unknown target", exactly as a target that does not exist, so
//! the held list never confirms another member's moderation state.
//!
//! The store is deliberately surface-blind: a comment names its
//! `surface` (a short stable word: `herald`, `harp`, `library-plaza`,
//! `work`, `forge`) and its `target_id` and `target_owner` as the
//! surface's own route resolved them. The route is the gate: it
//! decides the target stands public and who its owner is; this
//! store keeps the thread. Ivy, Plaza and Directory comments stay
//! in their own stores, untouched — their surfaces already speak.

use crate::{crypto::DeviceKeys, error::AppResult};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const COMMENTS_FILE: &str = "comments.json";
/// The Plaza comment bound, kept for every comment in the kingdom
/// (plaza.rs and ivy.rs speak the same sentence).
pub const MAX_COMMENT_BODY_BYTES: usize = 8 * 1024;

/// A signed comment on a content target, in the Ivy comment's
/// shape and bounds, generalized with the surface and the target
/// it stands on and the owner the surface's route resolved.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ThreadComment {
    pub comment_id: String,
    pub surface: String,
    pub target_id: String,
    pub target_owner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_comment_id: Option<String>,
    pub body: String,
    pub author_identity: String,
    pub created_at_unix: u64,
    /// A demoted member's comment is born held, like an Ivy
    /// comment: it stands in the record for its author and for
    /// the target's owner, and is withheld from every other
    /// reader until the owner places it.
    #[serde(default)]
    pub held: bool,
    pub signature: String,
}

#[derive(Serialize)]
struct CommentProof<'a> {
    comment_id: &'a str,
    surface: &'a str,
    target_id: &'a str,
    target_owner: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent_comment_id: Option<&'a str>,
    body: &'a str,
    author_identity: &'a str,
    created_at_unix: u64,
}

impl ThreadComment {
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    fn signed(
        surface: String,
        target_id: String,
        target_owner: String,
        parent_comment_id: Option<String>,
        body: String,
        author_identity: String,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        if body.trim().is_empty() || body.len() > MAX_COMMENT_BODY_BYTES {
            return Err(format!(
                "Comment body must be between 1 and {MAX_COMMENT_BODY_BYTES} bytes"
            ));
        }
        let mut comment = Self {
            comment_id: Uuid::new_v4().to_string(),
            surface,
            target_id,
            target_owner,
            parent_comment_id,
            body,
            author_identity,
            created_at_unix,
            held: false,
            signature: String::new(),
        };
        comment.signature = keys.sign_base64(&comment.proof_bytes()?);
        Ok(comment)
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&CommentProof {
            comment_id: &self.comment_id,
            surface: &self.surface,
            target_id: &self.target_id,
            target_owner: &self.target_owner,
            parent_comment_id: self.parent_comment_id.as_deref(),
            body: &self.body,
            author_identity: &self.author_identity,
            created_at_unix: self.created_at_unix,
        })
        .map_err(|error| format!("Could not serialize comment proof: {error}"))
    }

    pub fn verify_signature(&self, public_key_base64: &str) -> AppResult<()> {
        let key_bytes = STANDARD
            .decode(public_key_base64)
            .map_err(|error| format!("Invalid device key: {error}"))?;
        let key_array: &[u8; 32] = key_bytes
            .as_slice()
            .try_into()
            .map_err(|_| "Device key has wrong length".to_string())?;
        let verifying_key = VerifyingKey::from_bytes(key_array)
            .map_err(|error| format!("Invalid verifying key: {error}"))?;
        let sig_bytes = STANDARD
            .decode(&self.signature)
            .map_err(|error| format!("Invalid signature encoding: {error}"))?;
        let sig_array: &[u8; 64] = sig_bytes
            .as_slice()
            .try_into()
            .map_err(|_| "Signature has wrong length".to_string())?;
        let signature = Signature::from_bytes(sig_array);
        use ed25519_dalek::Verifier;
        verifying_key
            .verify(&self.proof_bytes()?, &signature)
            .map_err(|error| format!("Invalid comment signature: {error}"))
    }
}

#[derive(Default, Deserialize, Serialize)]
struct CommentsFile {
    items: Vec<ThreadComment>,
}

pub struct CommentsStore {
    path: PathBuf,
    data: Mutex<CommentsFile>,
}

pub fn load_comments_store(base_dir: Option<&Path>) -> AppResult<CommentsStore> {
    let path = match base_dir {
        Some(dir) => dir.join(COMMENTS_FILE),
        None => PathBuf::from(COMMENTS_FILE),
    };
    CommentsStore::load_from_path(path)
}

impl CommentsStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data = load_json::<CommentsFile>(&path)?;
        Ok(Self {
            path,
            data: Mutex::new(data),
        })
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, CommentsFile>> {
        self.data
            .lock()
            .map_err(|error| format!("Lock poisoned: {error}"))
    }

    fn save(&self, data: &CommentsFile) -> AppResult<()> {
        save_json(&self.path, data)
    }

    /// Speak on a target. The route has already resolved the
    /// target and its owner; this store keeps the thread's own
    /// rules — the parent, when one is named, is a top-level
    /// comment on the same target.
    #[allow(clippy::too_many_arguments)]
    pub fn create_comment(
        &self,
        surface: &str,
        target_id: &str,
        target_owner: &str,
        parent_comment_id: Option<String>,
        body: String,
        author_identity: &str,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<ThreadComment> {
        {
            let data = self.lock()?;
            if let Some(parent_id) = &parent_comment_id {
                let parent = data
                    .items
                    .iter()
                    .find(|c| &c.comment_id == parent_id)
                    .ok_or_else(|| "Parent comment not found".to_string())?;
                if parent.surface != surface || parent.target_id != target_id {
                    return Err("Parent comment belongs to a different target".to_string());
                }
                if parent.parent_comment_id.is_some() {
                    return Err("Replies stand one level deep".to_string());
                }
            }
        }
        let comment = ThreadComment::signed(
            surface.to_string(),
            target_id.to_string(),
            target_owner.to_string(),
            parent_comment_id,
            body,
            author_identity.to_string(),
            created_at_unix,
            keys,
        )?;
        let mut data = self.lock()?;
        data.items.push(comment.clone());
        self.save(&data)?;
        Ok(comment)
    }

    /// Mark a comment held — the demotion birth-mark, laid by the
    /// route in the same breath that creates it.
    pub fn hold_comment(&self, comment_id: &str) -> AppResult<ThreadComment> {
        let mut data = self.lock()?;
        let comment = data
            .items
            .iter_mut()
            .find(|c| c.comment_id == comment_id)
            .ok_or_else(|| "Comment not found".to_string())?;
        comment.held = true;
        let comment = comment.clone();
        self.save(&data)?;
        Ok(comment)
    }

    /// A target's comments, oldest first (the order they were
    /// spoken). Held comments are withheld from every reader but
    /// their author — pass the reader's name as `viewer` to see
    /// your own held words.
    pub fn list_comments(
        &self,
        surface: &str,
        target_id: &str,
        viewer: Option<&str>,
    ) -> AppResult<Vec<ThreadComment>> {
        let data = self.lock()?;
        Ok(data
            .items
            .iter()
            .filter(|c| c.surface == surface && c.target_id == target_id)
            .filter(|c| !c.held || Some(c.author_identity.as_str()) == viewer)
            .cloned()
            .collect())
    }

    /// The held comments on one target, oldest first — the
    /// owner's release valve. Ownership is the route's gate (it
    /// resolved the target's owner and answers another member's
    /// target with a 404 before this call, exactly as Ivy's held
    /// list answers a clip that is not the member's own); this
    /// store only keeps the thread.
    pub fn list_held_comments_for_owner(
        &self,
        surface: &str,
        target_id: &str,
        _owner: &str,
    ) -> AppResult<Vec<ThreadComment>> {
        let data = self.lock()?;
        Ok(data
            .items
            .iter()
            .filter(|c| c.surface == surface && c.target_id == target_id && c.held)
            .cloned()
            .collect())
    }

    /// The owner places a held comment on their own target, or
    /// refuses it: placing lifts the hold and the comment stands
    /// for every reader; refusing removes the comment from the
    /// record whole. The same route ownership gate as the held
    /// list stands before this call.
    pub fn place_comment_by_owner(
        &self,
        surface: &str,
        target_id: &str,
        comment_id: &str,
        _owner: &str,
        place: bool,
    ) -> AppResult<ThreadComment> {
        let mut data = self.lock()?;
        let position = data
            .items
            .iter()
            .position(|c| {
                c.comment_id == comment_id
                    && c.surface == surface
                    && c.target_id == target_id
                    && c.held
            })
            .ok_or_else(|| "Comment not found".to_string())?;
        let comment = if place {
            let comment = &mut data.items[position];
            comment.held = false;
            comment.clone()
        } else {
            data.items.remove(position)
        };
        self.save(&data)?;
        Ok(comment)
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
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
    }
    let bytes = serde_json::to_vec_pretty(data)
        .map_err(|error| format!("Could not serialize comments: {error}"))?;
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
    use crate::crypto::DeviceKeys;

    fn keys(name: &str) -> DeviceKeys {
        let directory = tempfile::tempdir().expect("temporary directory");
        let path = directory.path().join(format!("{name}-keys.json"));
        crate::crypto::load_or_create_device_keys(&path).expect("create keys")
    }

    fn store() -> (tempfile::TempDir, CommentsStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = CommentsStore::load_from_path(dir.path().join("comments.json")).expect("store");
        (dir, store)
    }

    #[test]
    fn comments_thread_one_level_and_held_words_hide() {
        let (_dir, store) = store();
        let keys = keys("ada");
        let top = store
            .create_comment(
                "herald",
                "pub-1",
                "owner",
                None,
                "first words".into(),
                "ada",
                10,
                &keys,
            )
            .expect("top");
        let reply = store
            .create_comment(
                "herald",
                "pub-1",
                "owner",
                Some(top.comment_id.clone()),
                "a reply".into(),
                "bob",
                11,
                &keys,
            )
            .expect("reply");
        // A reply to a reply is refused: one level deep, as on Ivy.
        assert!(
            store
                .create_comment(
                    "herald",
                    "pub-1",
                    "owner",
                    Some(reply.comment_id.clone()),
                    "too deep".into(),
                    "ada",
                    12,
                    &keys,
                )
                .is_err()
        );
        // A parent on another target is refused.
        assert!(
            store
                .create_comment(
                    "herald",
                    "pub-2",
                    "owner",
                    Some(top.comment_id.clone()),
                    "wrong home".into(),
                    "ada",
                    12,
                    &keys,
                )
                .is_err()
        );
        // Held words hide from everyone but their author.
        store.hold_comment(&reply.comment_id).expect("hold");
        let public = store.list_comments("herald", "pub-1", None).expect("list");
        assert_eq!(public.len(), 1);
        let authors = store
            .list_comments("herald", "pub-1", Some("bob"))
            .expect("list as author");
        assert_eq!(authors.len(), 2);
        // The signature stands over the whole record.
        top.verify_signature(&keys.public_key_base64())
            .expect("verify");
    }

    #[test]
    fn owner_places_or_refuses_held_comments() {
        let (_dir, store) = store();
        let keys = keys("ada");
        let held = store
            .create_comment(
                "work",
                "post-1",
                "owner",
                None,
                "held words".into(),
                "masked",
                10,
                &keys,
            )
            .expect("comment");
        store.hold_comment(&held.comment_id).expect("hold");
        let listed = store
            .list_held_comments_for_owner("work", "post-1", "owner")
            .expect("held list");
        assert_eq!(listed.len(), 1);
        let placed = store
            .place_comment_by_owner("work", "post-1", &held.comment_id, "owner", true)
            .expect("place");
        assert!(!placed.held);
        assert_eq!(
            store
                .list_comments("work", "post-1", None)
                .expect("list")
                .len(),
            1
        );
        // Refusal removes the record whole.
        let held2 = store
            .create_comment(
                "work",
                "post-1",
                "owner",
                None,
                "refuse me".into(),
                "masked",
                11,
                &keys,
            )
            .expect("comment two");
        store.hold_comment(&held2.comment_id).expect("hold two");
        store
            .place_comment_by_owner("work", "post-1", &held2.comment_id, "owner", false)
            .expect("refuse");
        assert_eq!(
            store
                .list_comments("work", "post-1", Some("masked"))
                .expect("list")
                .len(),
            1
        );
    }

    #[test]
    fn old_records_without_held_still_load() {
        // A comment written before `held` existed carries no held
        // field; it loads standing.
        let text = r#"{"items":[{"comment_id":"c1","surface":"herald","target_id":"p1","target_owner":"owner","body":"old words","author_identity":"ada","created_at_unix":1,"signature":""}]}"#;
        let parsed: CommentsFile = serde_json::from_str(text).expect("parse");
        assert_eq!(parsed.items.len(), 1);
        assert!(!parsed.items[0].held);
        assert!(parsed.items[0].parent_comment_id.is_none());
    }
}
