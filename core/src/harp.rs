//! Harp — the audio module from the medieval vision (music, podcasts, and
//! "radio" as an always-on queue), per docs/HARP_TREASURY_V1.md's build
//! order step 1 continuation. A `SignedTrack` is the audio content object;
//! it references a `core::value::ValueBlock` by ID rather than owning one,
//! so the same value-split primitive that will back Portrait tips and Faire
//! purchases also backs Harp without duplicating attribution logic here.
//!
//! Deliberately narrow: no audio storage/streaming, no playback state — this
//! is the signed metadata object and a queue ordering only, same scope
//! discipline as `value.rs`/`plaza.rs`.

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

pub const HARP_PROTOCOL_VERSION: u8 = 1;
const MAX_TITLE_BYTES: usize = 256;
const MAX_AUDIO_REF_BYTES: usize = 1024;

// Audio has always been the free speech zone. Ask the Podfather.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    Music,
    Podcast,
    /// A station: the queue it belongs to is meant to just always be "on" —
    /// no per-track selection required by the listener.
    Radio,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SignedTrack {
    pub protocol_version: u8,
    pub track_id: String,
    pub title: String,
    /// Opaque reference to where the audio bytes live (a Vault file ID, a
    /// URL, etc.) — Harp does not store or stream audio itself.
    pub audio_ref: String,
    pub kind: TrackKind,
    pub duration_seconds: u32,
    pub creator_identity: String,
    /// References a `value::ValueBlock` by ID; not embedded, so the value
    /// block keeps one canonical signed copy even if it's later reused
    /// across multiple tracks (e.g. an album with one shared split).
    pub value_block_id: Option<String>,
    pub created_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct TrackProof<'a> {
    protocol_version: u8,
    track_id: &'a str,
    title: &'a str,
    audio_ref: &'a str,
    kind: &'a TrackKind,
    duration_seconds: u32,
    creator_identity: &'a str,
    value_block_id: Option<&'a str>,
    created_at_unix: u64,
}

impl SignedTrack {
    #[allow(clippy::too_many_arguments)]
    pub fn signed(
        title: String,
        audio_ref: String,
        kind: TrackKind,
        duration_seconds: u32,
        creator_identity: String,
        value_block_id: Option<String>,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        require_label(&title, "Track title", MAX_TITLE_BYTES)?;
        require_label(&audio_ref, "Audio reference", MAX_AUDIO_REF_BYTES)?;
        if duration_seconds == 0 {
            return Err("Track duration must be greater than zero seconds".to_string());
        }

        let mut track = Self {
            protocol_version: HARP_PROTOCOL_VERSION,
            track_id: Uuid::new_v4().to_string(),
            title,
            audio_ref,
            kind,
            duration_seconds,
            creator_identity,
            value_block_id,
            created_at_unix,
            signature: String::new(),
        };
        track.signature = keys.sign_base64(&track.proof_bytes()?);
        Ok(track)
    }

    pub fn verify(&self, creator_public_key_base64: &str) -> AppResult<()> {
        verify_signature(
            creator_public_key_base64,
            &self.signature,
            &self.proof_bytes()?,
            "Track",
        )
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&TrackProof {
            protocol_version: self.protocol_version,
            track_id: &self.track_id,
            title: &self.title,
            audio_ref: &self.audio_ref,
            kind: &self.kind,
            duration_seconds: self.duration_seconds,
            creator_identity: &self.creator_identity,
            value_block_id: self.value_block_id.as_deref(),
            created_at_unix: self.created_at_unix,
        })
        .map_err(|error| format!("Could not serialize track proof: {error}"))
    }
}

/// A queue owner's ordered list of tracks — a "radio" station is just a
/// queue whose owner keeps appending, per the vision's "always on" framing.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Queue {
    pub owner_identity: String,
    pub track_ids: Vec<String>,
}

fn require_label(value: &str, label: &str, max_bytes: usize) -> AppResult<()> {
    if value.trim().is_empty() || value.len() > max_bytes {
        return Err(format!(
            "{label} must contain between 1 and {max_bytes} bytes"
        ));
    }
    Ok(())
}

fn verify_signature(
    public_key_base64: &str,
    signature_base64: &str,
    proof: &[u8],
    label: &str,
) -> AppResult<()> {
    let public_key_bytes: [u8; 32] = STANDARD
        .decode(public_key_base64)
        .map_err(|error| format!("Invalid public key encoding: {error}"))?
        .try_into()
        .map_err(|_| "Public key must contain 32 bytes".to_string())?;
    let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
        .map_err(|error| format!("Invalid Ed25519 key: {error}"))?;
    let signature = Signature::from_slice(
        &STANDARD
            .decode(signature_base64)
            .map_err(|error| format!("Invalid signature encoding: {error}"))?,
    )
    .map_err(|error| format!("Invalid signature: {error}"))?;

    verifying_key
        .verify_strict(proof, &signature)
        .map_err(|_| format!("{label} signature verification failed"))
}

#[derive(Default, Deserialize, Serialize)]
struct TrackFile {
    items: Vec<SignedTrack>,
}

#[derive(Default, Deserialize, Serialize)]
struct QueueFile {
    items: Vec<Queue>,
}

pub struct HarpStore {
    tracks_path: PathBuf,
    queues_path: PathBuf,
    tracks: Mutex<Vec<SignedTrack>>,
    queues: Mutex<Vec<Queue>>,
}

/// Opens Harp's two state files in the Core state directory, mirroring
/// `melee::load_melee_store`. Tracks and queues are kept in separate files
/// because a queue is cheap, frequently rewritten ordering data while the
/// track catalog is the signed content itself.
pub fn load_harp_store(base_dir: Option<&Path>) -> AppResult<HarpStore> {
    let dir = crate::paths::state_dir(base_dir)?;

    HarpStore::load_from_paths(dir.join("harp_tracks.json"), dir.join("harp_queues.json"))
}

impl HarpStore {
    pub fn load_from_paths(tracks_path: PathBuf, queues_path: PathBuf) -> AppResult<Self> {
        let tracks = load_json::<TrackFile>(&tracks_path)?.items;
        let queues = load_json::<QueueFile>(&queues_path)?.items;
        Ok(Self {
            tracks_path,
            queues_path,
            tracks: Mutex::new(tracks),
            queues: Mutex::new(queues),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_track(
        &self,
        title: String,
        audio_ref: String,
        kind: TrackKind,
        duration_seconds: u32,
        creator_identity: &str,
        value_block_id: Option<String>,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<SignedTrack> {
        let track = SignedTrack::signed(
            title,
            audio_ref,
            kind,
            duration_seconds,
            creator_identity.to_string(),
            value_block_id,
            created_at_unix,
            keys,
        )?;
        let mut tracks = self
            .tracks
            .lock()
            .map_err(|_| "Tracks lock failed".to_string())?;
        tracks.push(track.clone());
        save_json(
            &self.tracks_path,
            &TrackFile {
                items: tracks.clone(),
            },
        )?;
        Ok(track)
    }

    pub fn list_tracks(&self) -> AppResult<Vec<SignedTrack>> {
        Ok(self
            .tracks
            .lock()
            .map_err(|_| "Tracks lock failed".to_string())?
            .clone())
    }

    /// Append a track to `owner_identity`'s queue, creating it if this is
    /// the first track. Rejects unknown track IDs so a queue can't reference
    /// a track that was never created.
    pub fn append_to_queue(&self, owner_identity: &str, track_id: &str) -> AppResult<Queue> {
        {
            let tracks = self
                .tracks
                .lock()
                .map_err(|_| "Tracks lock failed".to_string())?;
            if !tracks.iter().any(|t| t.track_id == track_id) {
                return Err("Track not found".to_string());
            }
        }

        let mut queues = self
            .queues
            .lock()
            .map_err(|_| "Queues lock failed".to_string())?;
        let queue = match queues
            .iter_mut()
            .find(|q| q.owner_identity == owner_identity)
        {
            Some(existing) => {
                existing.track_ids.push(track_id.to_string());
                existing.clone()
            }
            None => {
                let created = Queue {
                    owner_identity: owner_identity.to_string(),
                    track_ids: vec![track_id.to_string()],
                };
                queues.push(created.clone());
                created
            }
        };
        save_json(
            &self.queues_path,
            &QueueFile {
                items: queues.clone(),
            },
        )?;
        Ok(queue)
    }

    pub fn queue_for(&self, owner_identity: &str) -> AppResult<Queue> {
        let queues = self
            .queues
            .lock()
            .map_err(|_| "Queues lock failed".to_string())?;
        Ok(queues
            .iter()
            .find(|q| q.owner_identity == owner_identity)
            .cloned()
            .unwrap_or_else(|| Queue {
                owner_identity: owner_identity.to_string(),
                track_ids: Vec::new(),
            }))
    }
}

fn load_json<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> AppResult<T> {
    if !path.exists() {
        return Ok(T::default());
    }
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("Invalid file {}: {error}", path.display()))
}

fn save_json<T: Serialize>(path: &Path, data: &T) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid path: {}", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text = serde_json::to_string_pretty(data)
        .map_err(|error| format!("Could not serialize: {error}"))?;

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
    use crate::crypto::load_or_create_device_keys;
    use tempfile::tempdir;

    fn keys(name: &str) -> DeviceKeys {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join(format!("{name}-keys.json"));
        load_or_create_device_keys(&path).expect("create keys")
    }

    fn test_store() -> (tempfile::TempDir, HarpStore) {
        let directory = tempdir().expect("temporary directory");
        let store = HarpStore::load_from_paths(
            directory.path().join("tracks.json"),
            directory.path().join("queues.json"),
        )
        .expect("harp store");
        (directory, store)
    }

    #[test]
    fn creates_and_verifies_track() {
        let (_dir, store) = test_store();
        let keys = keys("maxwell");

        let track = store
            .create_track(
                "Test Song".to_string(),
                "vault:file:abc".to_string(),
                TrackKind::Music,
                180,
                "maxwell.macksie.com",
                None,
                1_800_000_000,
                &keys,
            )
            .expect("create track");

        track.verify(&keys.public_key_base64()).expect("verifies");
        assert_eq!(store.list_tracks().expect("list").len(), 1);
    }

    #[test]
    fn rejects_zero_duration() {
        let (_dir, store) = test_store();
        let keys = keys("maxwell");

        let error = store
            .create_track(
                "Silent".to_string(),
                "vault:file:abc".to_string(),
                TrackKind::Music,
                0,
                "maxwell.macksie.com",
                None,
                1_800_000_000,
                &keys,
            )
            .expect_err("zero duration must be rejected");
        assert!(error.contains("greater than zero"));
    }

    #[test]
    fn queue_rejects_unknown_track_and_builds_radio_order() {
        let (_dir, store) = test_store();
        let keys = keys("maxwell");

        let missing_error = store
            .append_to_queue("maxwell.macksie.com", "nonexistent")
            .expect_err("must reject unknown track");
        assert_eq!(missing_error, "Track not found");

        let first = store
            .create_track(
                "Song A".to_string(),
                "vault:file:a".to_string(),
                TrackKind::Radio,
                200,
                "maxwell.macksie.com",
                None,
                1_800_000_000,
                &keys,
            )
            .expect("create track a");
        let second = store
            .create_track(
                "Song B".to_string(),
                "vault:file:b".to_string(),
                TrackKind::Radio,
                220,
                "maxwell.macksie.com",
                None,
                1_800_000_001,
                &keys,
            )
            .expect("create track b");

        store
            .append_to_queue("maxwell.macksie.com", &first.track_id)
            .expect("append a");
        store
            .append_to_queue("maxwell.macksie.com", &second.track_id)
            .expect("append b");

        let queue = store.queue_for("maxwell.macksie.com").expect("queue");
        assert_eq!(queue.track_ids, vec![first.track_id, second.track_id]);
    }

    #[test]
    fn persists_across_reload() {
        let directory = tempdir().expect("temporary directory");
        let tracks_path = directory.path().join("tracks.json");
        let queues_path = directory.path().join("queues.json");
        let keys = keys("maxwell");

        {
            let store = HarpStore::load_from_paths(tracks_path.clone(), queues_path.clone())
                .expect("harp store");
            let track = store
                .create_track(
                    "Song A".to_string(),
                    "vault:file:a".to_string(),
                    TrackKind::Podcast,
                    900,
                    "maxwell.macksie.com",
                    None,
                    1_800_000_000,
                    &keys,
                )
                .expect("create track");
            store
                .append_to_queue("maxwell.macksie.com", &track.track_id)
                .expect("append");
        }

        let reloaded = HarpStore::load_from_paths(tracks_path, queues_path).expect("reload store");
        assert_eq!(reloaded.list_tracks().expect("list").len(), 1);
        assert_eq!(
            reloaded
                .queue_for("maxwell.macksie.com")
                .expect("queue")
                .track_ids
                .len(),
            1
        );
    }
}
