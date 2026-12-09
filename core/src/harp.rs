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

/// A member's named playlist of music tracks (Run #4): the per-owner
/// queue stays the always-on list; a playlist is a named, ordered list
/// the member builds on purpose. Ownership is per member and every
/// lookup is scoped to the owner, so another member's playlist is
/// indistinguishable from one that does not exist.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Playlist {
    pub playlist_id: String,
    pub owner_identity: String,
    pub name: String,
    pub track_ids: Vec<String>,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
}

#[derive(Default, Deserialize, Serialize)]
struct PlaylistFile {
    items: Vec<Playlist>,
}

/// The editable fields of a member's own track. `None` leaves a field
/// as it stands; `value_block_id: Some(None)` clears the block.
#[derive(Clone, Debug, Default)]
pub struct TrackUpdate {
    pub title: Option<String>,
    pub audio_ref: Option<String>,
    pub kind: Option<TrackKind>,
    pub duration_seconds: Option<u32>,
    pub value_block_id: Option<Option<String>>,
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
    podcasts_path: PathBuf,
    playlists_path: PathBuf,
    downloads_dir: PathBuf,
    tracks: Mutex<Vec<SignedTrack>>,
    queues: Mutex<Vec<Queue>>,
    podcasts: Mutex<PodcastFile>,
    playlists: Mutex<Vec<Playlist>>,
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
        // Podcast state rests beside the tracks file, so every existing
        // construction site (production loader, server test state) gains
        // it without a signature change.
        let state_dir = tracks_path
            .parent()
            .map(|parent| parent.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        let podcasts_path = state_dir.join("harp_podcasts.json");
        let playlists_path = state_dir.join("harp_playlists.json");
        let downloads_dir = state_dir.join("harp_downloads");
        let podcasts = load_json::<PodcastFile>(&podcasts_path)?;
        let playlists = load_json::<PlaylistFile>(&playlists_path)?.items;
        Ok(Self {
            tracks_path,
            queues_path,
            podcasts_path,
            playlists_path,
            downloads_dir,
            tracks: Mutex::new(tracks),
            queues: Mutex::new(queues),
            podcasts: Mutex::new(podcasts),
            playlists: Mutex::new(playlists),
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

    // -- Track delete / update (own tracks only) -------------------------

    /// Update one of the creator's own tracks and re-sign it: every
    /// editable field is inside the signed proof, so an edit without a
    /// fresh signature would leave a track that no longer verifies.
    /// A track owned by someone else answers exactly like a missing
    /// track ("Track not found") — no oracle.
    pub fn update_track(
        &self,
        track_id: &str,
        creator_identity: &str,
        update: TrackUpdate,
        keys: &DeviceKeys,
    ) -> AppResult<SignedTrack> {
        let mut tracks = self
            .tracks
            .lock()
            .map_err(|_| "Tracks lock failed".to_string())?;
        // Every offered field is validated BEFORE anything is
        // mutated: a refused edit must leave the stored track
        // exactly as it stood, in memory as on disk — mutating
        // field by field would strand a half-edited track whose
        // signature no longer matches its contents the moment a
        // later, unrelated save wrote the catalog out.
        if let Some(title) = &update.title {
            require_label(title, "Track title", MAX_TITLE_BYTES)?;
        }
        if let Some(audio_ref) = &update.audio_ref {
            require_label(audio_ref, "Audio reference", MAX_AUDIO_REF_BYTES)?;
        }
        if let Some(duration_seconds) = update.duration_seconds
            && duration_seconds == 0
        {
            return Err("Track duration must be greater than zero seconds".to_string());
        }
        let track = tracks
            .iter_mut()
            .find(|t| t.track_id == track_id && t.creator_identity == creator_identity)
            .ok_or_else(|| "Track not found".to_string())?;
        if let Some(title) = &update.title {
            track.title = title.clone();
        }
        if let Some(audio_ref) = &update.audio_ref {
            track.audio_ref = audio_ref.clone();
        }
        if let Some(kind) = update.kind {
            track.kind = kind;
        }
        if let Some(duration_seconds) = update.duration_seconds {
            track.duration_seconds = duration_seconds;
        }
        if let Some(value_block_id) = update.value_block_id {
            track.value_block_id = value_block_id;
        }
        track.signature = keys.sign_base64(&track.proof_bytes()?);
        let updated = track.clone();
        save_json(
            &self.tracks_path,
            &TrackFile {
                items: tracks.clone(),
            },
        )?;
        Ok(updated)
    }

    /// Delete one of the creator's own tracks, together with every
    /// reference to it: queue entries, playlist entries, and the
    /// member's playback state for that track. Another member's track
    /// answers "Track not found", same as a missing one.
    pub fn delete_track(&self, track_id: &str, creator_identity: &str) -> AppResult<()> {
        {
            let mut tracks = self
                .tracks
                .lock()
                .map_err(|_| "Tracks lock failed".to_string())?;
            let before = tracks.len();
            tracks.retain(|t| !(t.track_id == track_id && t.creator_identity == creator_identity));
            if tracks.len() == before {
                return Err("Track not found".to_string());
            }
            save_json(
                &self.tracks_path,
                &TrackFile {
                    items: tracks.clone(),
                },
            )?;
        }
        {
            let mut queues = self
                .queues
                .lock()
                .map_err(|_| "Queues lock failed".to_string())?;
            for queue in queues.iter_mut() {
                queue.track_ids.retain(|id| id != track_id);
            }
            save_json(
                &self.queues_path,
                &QueueFile {
                    items: queues.clone(),
                },
            )?;
        }
        {
            let mut playlists = self
                .playlists
                .lock()
                .map_err(|_| "Playlists lock failed".to_string())?;
            for playlist in playlists.iter_mut() {
                playlist.track_ids.retain(|id| id != track_id);
            }
            save_json(
                &self.playlists_path,
                &PlaylistFile {
                    items: playlists.clone(),
                },
            )?;
        }
        self.with_podcasts(|podcasts| {
            podcasts
                .playback
                .retain(|state| state.episode_key != track_id);
            Ok(())
        })?;
        Ok(())
    }

    // -- Named playlists ---------------------------------------------------

    fn save_playlists(&self, playlists: &[Playlist]) -> AppResult<()> {
        save_json(
            &self.playlists_path,
            &PlaylistFile {
                items: playlists.to_vec(),
            },
        )
    }

    pub fn create_playlist(
        &self,
        owner_identity: &str,
        name: &str,
        now_unix: u64,
    ) -> AppResult<Playlist> {
        require_label(name, "Playlist name", MAX_TITLE_BYTES)?;
        let playlist = Playlist {
            playlist_id: Uuid::new_v4().to_string(),
            owner_identity: owner_identity.to_string(),
            name: name.to_string(),
            track_ids: Vec::new(),
            created_at_unix: now_unix,
            updated_at_unix: now_unix,
        };
        let mut playlists = self
            .playlists
            .lock()
            .map_err(|_| "Playlists lock failed".to_string())?;
        playlists.push(playlist.clone());
        self.save_playlists(&playlists)?;
        Ok(playlist)
    }

    pub fn playlists_for(&self, owner_identity: &str) -> AppResult<Vec<Playlist>> {
        let playlists = self
            .playlists
            .lock()
            .map_err(|_| "Playlists lock failed".to_string())?;
        Ok(playlists
            .iter()
            .filter(|p| p.owner_identity == owner_identity)
            .cloned()
            .collect())
    }

    /// One of the owner's own playlists; another member's playlist is
    /// `None` here, exactly like a missing one.
    pub fn playlist_for(
        &self,
        owner_identity: &str,
        playlist_id: &str,
    ) -> AppResult<Option<Playlist>> {
        let playlists = self
            .playlists
            .lock()
            .map_err(|_| "Playlists lock failed".to_string())?;
        Ok(playlists
            .iter()
            .find(|p| p.owner_identity == owner_identity && p.playlist_id == playlist_id)
            .cloned())
    }

    pub fn rename_playlist(
        &self,
        owner_identity: &str,
        playlist_id: &str,
        name: &str,
        now_unix: u64,
    ) -> AppResult<Playlist> {
        require_label(name, "Playlist name", MAX_TITLE_BYTES)?;
        let mut playlists = self
            .playlists
            .lock()
            .map_err(|_| "Playlists lock failed".to_string())?;
        let playlist = playlists
            .iter_mut()
            .find(|p| p.owner_identity == owner_identity && p.playlist_id == playlist_id)
            .ok_or_else(|| "Playlist not found".to_string())?;
        playlist.name = name.to_string();
        playlist.updated_at_unix = now_unix;
        let renamed = playlist.clone();
        self.save_playlists(&playlists)?;
        Ok(renamed)
    }

    pub fn delete_playlist(&self, owner_identity: &str, playlist_id: &str) -> AppResult<()> {
        let mut playlists = self
            .playlists
            .lock()
            .map_err(|_| "Playlists lock failed".to_string())?;
        let before = playlists.len();
        playlists.retain(|p| !(p.owner_identity == owner_identity && p.playlist_id == playlist_id));
        if playlists.len() == before {
            return Err("Playlist not found".to_string());
        }
        self.save_playlists(&playlists)?;
        Ok(())
    }

    pub fn add_track_to_playlist(
        &self,
        owner_identity: &str,
        playlist_id: &str,
        track_id: &str,
        now_unix: u64,
    ) -> AppResult<Playlist> {
        {
            let tracks = self
                .tracks
                .lock()
                .map_err(|_| "Tracks lock failed".to_string())?;
            if !tracks.iter().any(|t| t.track_id == track_id) {
                return Err("Track not found".to_string());
            }
        }
        let mut playlists = self
            .playlists
            .lock()
            .map_err(|_| "Playlists lock failed".to_string())?;
        let playlist = playlists
            .iter_mut()
            .find(|p| p.owner_identity == owner_identity && p.playlist_id == playlist_id)
            .ok_or_else(|| "Playlist not found".to_string())?;
        playlist.track_ids.push(track_id.to_string());
        playlist.updated_at_unix = now_unix;
        let updated = playlist.clone();
        self.save_playlists(&playlists)?;
        Ok(updated)
    }

    pub fn remove_track_from_playlist(
        &self,
        owner_identity: &str,
        playlist_id: &str,
        track_id: &str,
        now_unix: u64,
    ) -> AppResult<Playlist> {
        let mut playlists = self
            .playlists
            .lock()
            .map_err(|_| "Playlists lock failed".to_string())?;
        let playlist = playlists
            .iter_mut()
            .find(|p| p.owner_identity == owner_identity && p.playlist_id == playlist_id)
            .ok_or_else(|| "Playlist not found".to_string())?;
        if let Some(position) = playlist.track_ids.iter().position(|id| id == track_id) {
            playlist.track_ids.remove(position);
        } else {
            return Err("Track not in playlist".to_string());
        }
        playlist.updated_at_unix = now_unix;
        let updated = playlist.clone();
        self.save_playlists(&playlists)?;
        Ok(updated)
    }

    /// Replace a playlist's order. The new order must name exactly the
    /// tracks the playlist already holds (a true reorder, duplicates
    /// counted) — adding or removing tracks has its own roads.
    pub fn reorder_playlist(
        &self,
        owner_identity: &str,
        playlist_id: &str,
        track_ids: Vec<String>,
        now_unix: u64,
    ) -> AppResult<Playlist> {
        let mut playlists = self
            .playlists
            .lock()
            .map_err(|_| "Playlists lock failed".to_string())?;
        let playlist = playlists
            .iter_mut()
            .find(|p| p.owner_identity == owner_identity && p.playlist_id == playlist_id)
            .ok_or_else(|| "Playlist not found".to_string())?;
        let mut current = playlist.track_ids.clone();
        let mut wanted = track_ids.clone();
        current.sort();
        wanted.sort();
        if current != wanted {
            return Err(
                "A reorder must name exactly the tracks already in the playlist".to_string(),
            );
        }
        playlist.track_ids = track_ids;
        playlist.updated_at_unix = now_unix;
        let updated = playlist.clone();
        self.save_playlists(&playlists)?;
        Ok(updated)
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

// ---------------------------------------------------------------------------
// Harp podcasts (Run #3, 2026-12-03): saved shows, per-episode playback
// state, an episode play queue, episode downloads into the member's own
// storage, and member-created shows with a generated RSS feed. All of it
// rests in one more state file beside the tracks/queues files, following
// the same 0600 JSON discipline as the rest of Harp.
// ---------------------------------------------------------------------------

/// Daily download ceiling per member, mirroring the kingdom's trickle
/// pacing (the backup trickle's 10 GiB/day default). Downloads are the
/// member pulling their own listening in — they are never exempt from
/// pacing, and the cap is checked before a download starts.
pub const MAX_DAILY_DOWNLOAD_BYTES: u64 = 10 * 1024 * 1024 * 1024;
/// One episode larger than this is not downloaded by Harp at all.
pub const MAX_EPISODE_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;

/// Product limits for a member's podcast shelf (run #9, lane E).
/// These are product limits, not technical ones: they keep one
/// member's Harp from growing without bound on a personal node.
/// 500 followed (saved) shows is far past any real listening
/// habit — people follow dozens; 50 hosted (created) shows is
/// generous for a member-run publisher; and 1,000 episodes per
/// show holds about three years of a daily show or twenty
/// years of a weekly one. At a cap the answer is a clean
/// refusal, never a silent drop.
pub const MAX_SAVED_SHOWS_PER_MEMBER: usize = 500;
pub const MAX_CREATED_SHOWS_PER_MEMBER: usize = 50;
pub const MAX_EPISODES_PER_SHOW: usize = 1000;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedShow {
    pub owner_identity: String,
    pub feed_id: u64,
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub feed_url: String,
    pub saved_at_unix: u64,
}

/// Server-side playback state for one playable thing, keyed by a stable
/// string: `pi:{feed_id}:{episode_id}` for Podcast Index episodes, or a
/// Harp `track_id` for music — so music resume and podcast resume are the
/// same mechanism and every client syncs from the same record.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PlaybackState {
    pub owner_identity: String,
    pub episode_key: String,
    pub position_seconds: u64,
    #[serde(default)]
    pub duration_seconds: u64,
    #[serde(default)]
    pub finished: bool,
    /// Playback speed × 1000 (1000 = 1.0×, 1500 = 1.5×). One record per
    /// episode keeps the member's last-used speed with the position.
    #[serde(default = "default_speed_milli")]
    pub speed_milli: u32,
    pub updated_at_unix: u64,
}

fn default_speed_milli() -> u32 {
    1000
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct EpisodeQueue {
    pub owner_identity: String,
    pub episode_keys: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadState {
    Queued,
    Downloading,
    Done,
    Failed,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct DownloadRecord {
    pub download_id: String,
    pub owner_identity: String,
    pub episode_key: String,
    pub title: String,
    pub enclosure_url: String,
    pub state: DownloadState,
    #[serde(default)]
    pub bytes_downloaded: u64,
    #[serde(default)]
    pub bytes_total: Option<u64>,
    /// File name inside Harp's download directory (never a full path in
    /// API output the member did not ask for — the route serves bytes).
    #[serde(default)]
    pub local_file: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
}

/// A podcast the member creates in Harp. Signed with the Core's device key
/// like a track, so the show's authorship is provable from the record.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CreatedShow {
    pub protocol_version: u8,
    pub show_id: String,
    pub title: String,
    pub description: String,
    pub author: String,
    pub language: String,
    #[serde(default)]
    pub categories: Vec<String>,
    /// Vault file id of the artwork, uploaded through the ordinary Vault
    /// image path (which is where the house EXIF rules live) — Harp never
    /// accepts raw artwork bytes itself.
    #[serde(default)]
    pub artwork_file_id: Option<String>,
    pub creator_identity: String,
    pub created_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct ShowProof<'a> {
    protocol_version: u8,
    show_id: &'a str,
    title: &'a str,
    description: &'a str,
    author: &'a str,
    language: &'a str,
    categories: &'a [String],
    artwork_file_id: Option<&'a str>,
    creator_identity: &'a str,
    created_at_unix: u64,
}

impl CreatedShow {
    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&ShowProof {
            protocol_version: self.protocol_version,
            show_id: &self.show_id,
            title: &self.title,
            description: &self.description,
            author: &self.author,
            language: &self.language,
            categories: &self.categories,
            artwork_file_id: self.artwork_file_id.as_deref(),
            creator_identity: &self.creator_identity,
            created_at_unix: self.created_at_unix,
        })
        .map_err(|error| format!("Could not serialize show proof: {error}"))
    }

    pub fn verify(&self, creator_public_key_base64: &str) -> AppResult<()> {
        verify_signature(
            creator_public_key_base64,
            &self.signature,
            &self.proof_bytes()?,
            "Show",
        )
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CreatedEpisode {
    pub episode_id: String,
    pub show_id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// Vault file id holding the audio (uploaded through the Vault, whose
    /// storage rules the episode inherits).
    pub audio_file_id: String,
    pub audio_content_type: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub duration_seconds: u64,
    pub published_at_unix: u64,
}

#[derive(Default, Deserialize, Serialize)]
struct PodcastFile {
    #[serde(default)]
    saved_shows: Vec<SavedShow>,
    #[serde(default)]
    playback: Vec<PlaybackState>,
    #[serde(default)]
    episode_queues: Vec<EpisodeQueue>,
    #[serde(default)]
    downloads: Vec<DownloadRecord>,
    #[serde(default)]
    created_shows: Vec<CreatedShow>,
    #[serde(default)]
    created_episodes: Vec<CreatedEpisode>,
}

impl HarpStore {
    pub fn downloads_dir(&self) -> PathBuf {
        self.downloads_dir.clone()
    }

    fn save_podcasts(&self, podcasts: &PodcastFile) -> AppResult<()> {
        save_json(&self.podcasts_path, podcasts)
    }

    fn with_podcasts<T>(&self, f: impl FnOnce(&mut PodcastFile) -> AppResult<T>) -> AppResult<T> {
        let mut podcasts = self
            .podcasts
            .lock()
            .map_err(|_| "Podcasts lock failed".to_string())?;
        let result = f(&mut podcasts)?;
        self.save_podcasts(&podcasts)?;
        Ok(result)
    }

    // -- Saved shows -------------------------------------------------------

    pub fn save_show(&self, show: SavedShow) -> AppResult<SavedShow> {
        require_label(&show.title, "Show title", MAX_TITLE_BYTES)?;
        self.with_podcasts(|podcasts| {
            // The per-member saved-shows cap (run #9): re-saving
            // a show the member already follows replaces it and
            // never counts against the cap; a new show at the
            // cap refuses cleanly.
            let already = podcasts.saved_shows.iter().any(|existing| {
                existing.owner_identity == show.owner_identity && existing.feed_id == show.feed_id
            });
            if !already
                && podcasts
                    .saved_shows
                    .iter()
                    .filter(|existing| existing.owner_identity == show.owner_identity)
                    .count()
                    >= MAX_SAVED_SHOWS_PER_MEMBER
            {
                return Err(format!(
                    "Harp holds at most {MAX_SAVED_SHOWS_PER_MEMBER} saved shows per member."
                ));
            }
            podcasts.saved_shows.retain(|existing| {
                !(existing.owner_identity == show.owner_identity
                    && existing.feed_id == show.feed_id)
            });
            podcasts.saved_shows.push(show.clone());
            Ok(show.clone())
        })
    }

    pub fn unsave_show(&self, owner_identity: &str, feed_id: u64) -> AppResult<bool> {
        self.with_podcasts(|podcasts| {
            let before = podcasts.saved_shows.len();
            podcasts.saved_shows.retain(|existing| {
                !(existing.owner_identity == owner_identity && existing.feed_id == feed_id)
            });
            Ok(podcasts.saved_shows.len() != before)
        })
    }

    pub fn saved_shows_for(&self, owner_identity: &str) -> AppResult<Vec<SavedShow>> {
        let podcasts = self
            .podcasts
            .lock()
            .map_err(|_| "Podcasts lock failed".to_string())?;
        Ok(podcasts
            .saved_shows
            .iter()
            .filter(|show| show.owner_identity == owner_identity)
            .cloned()
            .collect())
    }

    // -- Playback state ------------------------------------------------------

    pub fn set_playback(&self, state: PlaybackState) -> AppResult<PlaybackState> {
        if state.episode_key.trim().is_empty() || state.episode_key.len() > 512 {
            return Err("Episode key must contain between 1 and 512 bytes".to_string());
        }
        if state.speed_milli == 0 || state.speed_milli > 4000 {
            return Err("Playback speed must be between 0.25x and 4x".to_string());
        }
        if state.duration_seconds > 0 && state.position_seconds > state.duration_seconds {
            return Err("Playback position is past the end of the episode".to_string());
        }
        self.with_podcasts(|podcasts| {
            podcasts.playback.retain(|existing| {
                !(existing.owner_identity == state.owner_identity
                    && existing.episode_key == state.episode_key)
            });
            podcasts.playback.push(state.clone());
            Ok(state.clone())
        })
    }

    pub fn playback_for(
        &self,
        owner_identity: &str,
        episode_key: &str,
    ) -> AppResult<Option<PlaybackState>> {
        let podcasts = self
            .podcasts
            .lock()
            .map_err(|_| "Podcasts lock failed".to_string())?;
        Ok(podcasts
            .playback
            .iter()
            .find(|state| {
                state.owner_identity == owner_identity && state.episode_key == episode_key
            })
            .cloned())
    }

    pub fn list_playback(&self, owner_identity: &str) -> AppResult<Vec<PlaybackState>> {
        let podcasts = self
            .podcasts
            .lock()
            .map_err(|_| "Podcasts lock failed".to_string())?;
        Ok(podcasts
            .playback
            .iter()
            .filter(|state| state.owner_identity == owner_identity)
            .cloned()
            .collect())
    }

    // -- Episode queue -------------------------------------------------------

    pub fn episode_queue_for(&self, owner_identity: &str) -> AppResult<EpisodeQueue> {
        let podcasts = self
            .podcasts
            .lock()
            .map_err(|_| "Podcasts lock failed".to_string())?;
        Ok(podcasts
            .episode_queues
            .iter()
            .find(|queue| queue.owner_identity == owner_identity)
            .cloned()
            .unwrap_or_else(|| EpisodeQueue {
                owner_identity: owner_identity.to_string(),
                episode_keys: Vec::new(),
            }))
    }

    pub fn set_episode_queue(
        &self,
        owner_identity: &str,
        episode_keys: Vec<String>,
    ) -> AppResult<EpisodeQueue> {
        if episode_keys.len() > 500 {
            return Err("A play queue holds at most 500 episodes".to_string());
        }
        self.with_podcasts(|podcasts| {
            let queue = EpisodeQueue {
                owner_identity: owner_identity.to_string(),
                episode_keys,
            };
            podcasts
                .episode_queues
                .retain(|existing| existing.owner_identity != owner_identity);
            podcasts.episode_queues.push(queue.clone());
            Ok(queue)
        })
    }

    // -- Downloads -----------------------------------------------------------

    /// Bytes this owner has pulled in since `day_start_unix`, counting
    /// finished downloads and the known sizes of in-flight ones — the
    /// trickle-cap accounting the download route checks before starting.
    pub fn downloaded_bytes_since(
        &self,
        owner_identity: &str,
        day_start_unix: u64,
    ) -> AppResult<u64> {
        let podcasts = self
            .podcasts
            .lock()
            .map_err(|_| "Podcasts lock failed".to_string())?;
        Ok(podcasts
            .downloads
            .iter()
            .filter(|record| {
                record.owner_identity == owner_identity
                    && record.created_at_unix >= day_start_unix
                    && record.state != DownloadState::Failed
            })
            .map(|record| {
                record
                    .bytes_total
                    .unwrap_or(record.bytes_downloaded)
                    .max(record.bytes_downloaded)
            })
            .sum())
    }

    pub fn create_download(
        &self,
        owner_identity: &str,
        episode_key: &str,
        title: &str,
        enclosure_url: &str,
        now_unix: u64,
    ) -> AppResult<DownloadRecord> {
        require_label(title, "Episode title", MAX_TITLE_BYTES)?;
        if !enclosure_url.starts_with("https://") || enclosure_url.len() > 2048 {
            return Err("Episode audio must be an https URL".to_string());
        }
        self.with_podcasts(|podcasts| {
            if let Some(existing) = podcasts.downloads.iter().find(|record| {
                record.owner_identity == owner_identity
                    && record.episode_key == episode_key
                    && record.state != DownloadState::Failed
            }) {
                return Ok(existing.clone());
            }
            let record = DownloadRecord {
                download_id: Uuid::new_v4().to_string(),
                owner_identity: owner_identity.to_string(),
                episode_key: episode_key.to_string(),
                title: title.to_string(),
                enclosure_url: enclosure_url.to_string(),
                state: DownloadState::Queued,
                bytes_downloaded: 0,
                bytes_total: None,
                local_file: None,
                error: None,
                created_at_unix: now_unix,
                updated_at_unix: now_unix,
            };
            podcasts.downloads.push(record.clone());
            Ok(record)
        })
    }

    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn update_download(
        &self,
        download_id: &str,
        state: DownloadState,
        bytes_downloaded: u64,
        bytes_total: Option<u64>,
        local_file: Option<String>,
        error: Option<String>,
        now_unix: u64,
    ) -> AppResult<DownloadRecord> {
        self.with_podcasts(|podcasts| {
            let record = podcasts
                .downloads
                .iter_mut()
                .find(|record| record.download_id == download_id)
                .ok_or_else(|| "Download not found".to_string())?;
            record.state = state;
            record.bytes_downloaded = bytes_downloaded;
            if bytes_total.is_some() {
                record.bytes_total = bytes_total;
            }
            if local_file.is_some() {
                record.local_file = local_file;
            }
            record.error = error;
            record.updated_at_unix = now_unix;
            Ok(record.clone())
        })
    }

    pub fn downloads_for(&self, owner_identity: &str) -> AppResult<Vec<DownloadRecord>> {
        let podcasts = self
            .podcasts
            .lock()
            .map_err(|_| "Podcasts lock failed".to_string())?;
        Ok(podcasts
            .downloads
            .iter()
            .filter(|record| record.owner_identity == owner_identity)
            .cloned()
            .collect())
    }

    pub fn download_by_id(&self, download_id: &str) -> AppResult<Option<DownloadRecord>> {
        let podcasts = self
            .podcasts
            .lock()
            .map_err(|_| "Podcasts lock failed".to_string())?;
        Ok(podcasts
            .downloads
            .iter()
            .find(|record| record.download_id == download_id)
            .cloned())
    }

    // -- Created shows ---------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn create_show(
        &self,
        title: String,
        description: String,
        author: String,
        language: String,
        categories: Vec<String>,
        artwork_file_id: Option<String>,
        creator_identity: &str,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<CreatedShow> {
        require_label(&title, "Show title", MAX_TITLE_BYTES)?;
        require_label(&author, "Show author", MAX_TITLE_BYTES)?;
        if description.trim().is_empty() || description.len() > 4000 {
            return Err("Show description must contain between 1 and 4000 bytes".to_string());
        }
        if language.trim().is_empty() || language.len() > 35 {
            return Err("Show language must be a language tag like en or en-us".to_string());
        }
        if categories.len() > 10 {
            return Err("A show has at most 10 categories".to_string());
        }
        if categories.iter().any(|category| category.len() > 100) {
            return Err("A show category is at most 100 letters".to_string());
        }
        let mut show = CreatedShow {
            protocol_version: HARP_PROTOCOL_VERSION,
            show_id: Uuid::new_v4().to_string(),
            title,
            description,
            author,
            language,
            categories,
            artwork_file_id,
            creator_identity: creator_identity.to_string(),
            created_at_unix,
            signature: String::new(),
        };
        show.signature = keys.sign_base64(&show.proof_bytes()?);
        let created = show.clone();
        self.with_podcasts(|podcasts| {
            // The per-member hosted-shows cap (run #9).
            if podcasts
                .created_shows
                .iter()
                .filter(|existing| existing.creator_identity == creator_identity)
                .count()
                >= MAX_CREATED_SHOWS_PER_MEMBER
            {
                return Err(format!(
                    "Harp holds at most {MAX_CREATED_SHOWS_PER_MEMBER} shows per member."
                ));
            }
            podcasts.created_shows.push(show);
            Ok(created.clone())
        })
    }

    pub fn created_shows_for(&self, owner_identity: &str) -> AppResult<Vec<CreatedShow>> {
        let podcasts = self
            .podcasts
            .lock()
            .map_err(|_| "Podcasts lock failed".to_string())?;
        Ok(podcasts
            .created_shows
            .iter()
            .filter(|show| show.creator_identity == owner_identity)
            .cloned()
            .collect())
    }

    pub fn created_show(&self, show_id: &str) -> AppResult<Option<CreatedShow>> {
        let podcasts = self
            .podcasts
            .lock()
            .map_err(|_| "Podcasts lock failed".to_string())?;
        Ok(podcasts
            .created_shows
            .iter()
            .find(|show| show.show_id == show_id)
            .cloned())
    }

    pub fn add_created_episode(&self, episode: CreatedEpisode) -> AppResult<CreatedEpisode> {
        require_label(&episode.title, "Episode title", MAX_TITLE_BYTES)?;
        if episode.description.len() > 4000 {
            return Err("Episode description must be at most 4000 bytes".to_string());
        }
        if episode.size_bytes == 0 {
            return Err("Episode audio must not be empty".to_string());
        }
        self.with_podcasts(|podcasts| {
            if !podcasts
                .created_shows
                .iter()
                .any(|show| show.show_id == episode.show_id)
            {
                return Err("Show not found".to_string());
            }
            // The per-show episode cap (run #9).
            if podcasts
                .created_episodes
                .iter()
                .filter(|existing| existing.show_id == episode.show_id)
                .count()
                >= MAX_EPISODES_PER_SHOW
            {
                return Err(format!(
                    "A Harp show holds at most {MAX_EPISODES_PER_SHOW} episodes."
                ));
            }
            podcasts.created_episodes.push(episode.clone());
            Ok(episode.clone())
        })
    }

    pub fn created_episodes_for(&self, show_id: &str) -> AppResult<Vec<CreatedEpisode>> {
        let podcasts = self
            .podcasts
            .lock()
            .map_err(|_| "Podcasts lock failed".to_string())?;
        let mut episodes: Vec<CreatedEpisode> = podcasts
            .created_episodes
            .iter()
            .filter(|episode| episode.show_id == show_id)
            .cloned()
            .collect();
        episodes.sort_by_key(|episode| std::cmp::Reverse(episode.published_at_unix));
        Ok(episodes)
    }
}

// -- RSS feed generation ------------------------------------------------------

fn xml_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

/// RFC 2822 date for a unix timestamp (RSS `pubDate`), computed without a
/// date crate: civil-from-days after Howard Hinnant's algorithm.
pub fn rfc2822_date(unix: u64) -> String {
    const WEEKDAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = (unix / 86_400) as i64;
    let secs = unix % 86_400;
    let weekday = WEEKDAYS[(days.rem_euclid(7)) as usize];
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!(
        "{weekday}, {day:02} {} {year} {:02}:{:02}:{:02} GMT",
        MONTHS[(month - 1) as usize],
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

/// Render a created show as a standard podcast RSS 2.0 feed with the
/// Podcast Index namespace basics. `base_url` is this Core's own reachable
/// base (public address when configured, else the local URL); enclosure
/// URLs point back at this Core's episode-audio road, so the feed is
/// hosted from the member's own Macksie space at a stable URL.
pub fn render_podcast_feed(
    show: &CreatedShow,
    episodes: &[CreatedEpisode],
    base_url: &str,
) -> String {
    let base = base_url.trim_end_matches('/');
    let feed_url = format!("{base}/api/v1/harp/shows/{}/feed.xml", show.show_id);
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<rss version=\"2.0\" xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" xmlns:podcast=\"https://podcastindex.org/namespace/1.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\">\n<channel>\n");
    out.push_str(&format!("<title>{}</title>\n", xml_escape(&show.title)));
    out.push_str(&format!("<link>{}</link>\n", xml_escape(base)));
    out.push_str(&format!(
        "<description>{}</description>\n",
        xml_escape(&show.description)
    ));
    out.push_str(&format!(
        "<language>{}</language>\n",
        xml_escape(&show.language)
    ));
    out.push_str(&format!(
        "<itunes:author>{}</itunes:author>\n",
        xml_escape(&show.author)
    ));
    out.push_str(&format!(
        "<atom:link href=\"{}\" rel=\"self\" type=\"application/rss+xml\"/>\n",
        xml_escape(&feed_url)
    ));
    out.push_str(&format!(
        "<podcast:guid>{}</podcast:guid>\n",
        xml_escape(&show.show_id)
    ));
    if let Some(artwork) = &show.artwork_file_id {
        let image_url = format!("{base}/api/v1/files/{artwork}/content");
        out.push_str(&format!(
            "<itunes:image href=\"{}\"/>\n",
            xml_escape(&image_url)
        ));
    }
    for category in &show.categories {
        out.push_str(&format!(
            "<itunes:category text=\"{}\"/>\n",
            xml_escape(category)
        ));
    }
    for episode in episodes {
        let enclosure_url = format!(
            "{base}/api/v1/harp/shows/{}/episodes/{}/audio",
            show.show_id, episode.episode_id
        );
        out.push_str("<item>\n");
        out.push_str(&format!("<title>{}</title>\n", xml_escape(&episode.title)));
        out.push_str(&format!(
            "<description>{}</description>\n",
            xml_escape(&episode.description)
        ));
        out.push_str(&format!(
            "<guid isPermaLink=\"false\">{}</guid>\n",
            xml_escape(&episode.episode_id)
        ));
        out.push_str(&format!(
            "<pubDate>{}</pubDate>\n",
            rfc2822_date(episode.published_at_unix)
        ));
        if episode.duration_seconds > 0 {
            out.push_str(&format!(
                "<itunes:duration>{}</itunes:duration>\n",
                episode.duration_seconds
            ));
        }
        out.push_str(&format!(
            "<enclosure url=\"{}\" length=\"{}\" type=\"{}\"/>\n",
            xml_escape(&enclosure_url),
            episode.size_bytes,
            xml_escape(&episode.audio_content_type)
        ));
        out.push_str("</item>\n");
    }
    out.push_str("</channel>\n</rss>\n");
    out
}

#[cfg(test)]
mod podcast_tests {
    use super::*;
    use crate::crypto::load_or_create_device_keys;
    use tempfile::tempdir;

    fn test_store() -> (tempfile::TempDir, HarpStore) {
        let directory = tempdir().expect("temporary directory");
        let store = HarpStore::load_from_paths(
            directory.path().join("tracks.json"),
            directory.path().join("queues.json"),
        )
        .expect("harp store");
        (directory, store)
    }

    fn keys(name: &str) -> DeviceKeys {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join(format!("{name}-keys.json"));
        load_or_create_device_keys(&path).expect("create keys")
    }

    #[test]
    fn saved_shows_round_trip_and_unsave() {
        let (_dir, store) = test_store();
        store
            .save_show(SavedShow {
                owner_identity: "knight.macksie.com".into(),
                feed_id: 42,
                title: "A Show".into(),
                author: "Someone".into(),
                description: String::new(),
                image: None,
                feed_url: "https://example.com/feed.xml".into(),
                saved_at_unix: 10,
            })
            .expect("save");
        // Saving again replaces rather than duplicates.
        store
            .save_show(SavedShow {
                owner_identity: "knight.macksie.com".into(),
                feed_id: 42,
                title: "A Show (new art)".into(),
                author: "Someone".into(),
                description: String::new(),
                image: None,
                feed_url: "https://example.com/feed.xml".into(),
                saved_at_unix: 11,
            })
            .expect("re-save");
        let saved = store.saved_shows_for("knight.macksie.com").expect("list");
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].title, "A Show (new art)");
        assert!(store.unsave_show("knight.macksie.com", 42).expect("unsave"));
        assert!(
            store
                .saved_shows_for("knight.macksie.com")
                .expect("list")
                .is_empty()
        );
        assert!(
            !store
                .unsave_show("knight.macksie.com", 42)
                .expect("unsave again")
        );
    }

    #[test]
    fn playback_state_validates_and_resumes() {
        let (_dir, store) = test_store();
        let state = PlaybackState {
            owner_identity: "knight".into(),
            episode_key: "pi:42:7".into(),
            position_seconds: 300,
            duration_seconds: 1800,
            finished: false,
            speed_milli: 1500,
            updated_at_unix: 99,
        };
        store.set_playback(state).expect("set");
        let loaded = store
            .playback_for("knight", "pi:42:7")
            .expect("get")
            .expect("present");
        assert_eq!(loaded.position_seconds, 300);
        assert_eq!(loaded.speed_milli, 1500);
        let mut past_end = loaded.clone();
        past_end.position_seconds = 9999;
        assert!(store.set_playback(past_end).is_err());
        let mut bad_speed = loaded;
        bad_speed.speed_milli = 9000;
        assert!(store.set_playback(bad_speed).is_err());
    }

    #[test]
    fn episode_queue_replaces_and_caps() {
        let (_dir, store) = test_store();
        store
            .set_episode_queue("knight", vec!["pi:1:1".into(), "pi:1:2".into()])
            .expect("set queue");
        assert_eq!(
            store
                .episode_queue_for("knight")
                .expect("queue")
                .episode_keys
                .len(),
            2
        );
        store
            .set_episode_queue("knight", vec!["pi:9:9".into()])
            .expect("replace");
        assert_eq!(
            store
                .episode_queue_for("knight")
                .expect("queue")
                .episode_keys,
            vec!["pi:9:9".to_string()]
        );
        let huge: Vec<String> = (0..501).map(|i| i.to_string()).collect();
        assert!(store.set_episode_queue("knight", huge).is_err());
    }

    #[test]
    fn downloads_dedupe_and_daily_cap_accounting() {
        let (_dir, store) = test_store();
        let first = store
            .create_download(
                "knight",
                "pi:42:7",
                "Episode 7",
                "https://example.com/ep7.mp3",
                1000,
            )
            .expect("create");
        let again = store
            .create_download(
                "knight",
                "pi:42:7",
                "Episode 7",
                "https://example.com/ep7.mp3",
                1001,
            )
            .expect("dedupe");
        assert_eq!(first.download_id, again.download_id);
        assert!(
            store
                .create_download(
                    "knight",
                    "pi:42:8",
                    "Bad",
                    "http://insecure.example.com/x.mp3",
                    1000
                )
                .is_err()
        );
        store
            .update_download(
                &first.download_id,
                DownloadState::Done,
                5_000_000,
                Some(5_000_000),
                Some("file.mp3".into()),
                None,
                1002,
            )
            .expect("finish");
        assert_eq!(
            store.downloaded_bytes_since("knight", 0).expect("sum"),
            5_000_000
        );
        assert_eq!(
            store.downloaded_bytes_since("knight", 2000).expect("sum"),
            0
        );
    }

    #[test]
    fn created_show_signs_and_feed_is_well_formed_rss() {
        let (_dir, store) = test_store();
        let keys = keys("knight");
        let show = store
            .create_show(
                "Knight & Day <Podcast>".into(),
                "A show about building.".into(),
                "Knight".into(),
                "en".into(),
                vec!["Technology".into()],
                None,
                "knight.macksie.com",
                1_800_000_000,
                &keys,
            )
            .expect("create show");
        show.verify(&keys.public_key_base64())
            .expect("show verifies");
        let episode = CreatedEpisode {
            episode_id: "ep-1".into(),
            show_id: show.show_id.clone(),
            title: "First <Episode>".into(),
            description: "Hello & welcome".into(),
            audio_file_id: "file-abc".into(),
            audio_content_type: "audio/mpeg".into(),
            size_bytes: 123_456,
            duration_seconds: 600,
            published_at_unix: 1_800_000_000,
        };
        store.add_created_episode(episode).expect("add episode");
        let episodes = store.created_episodes_for(&show.show_id).expect("episodes");
        let feed = render_podcast_feed(&show, &episodes, "https://home.example.com/");
        // Structural validation: every required channel/item field, correct
        // enclosure, escaped text, podcast namespace present.
        for needle in [
            "<rss version=\"2.0\"",
            "xmlns:podcast=\"https://podcastindex.org/namespace/1.0\"",
            "<title>Knight &amp; Day &lt;Podcast&gt;</title>",
            "<language>en</language>",
            "<itunes:author>Knight</itunes:author>",
            "<podcast:guid>",
            "<title>First &lt;Episode&gt;</title>",
            "<pubDate>",
            "length=\"123456\"",
            "type=\"audio/mpeg\"",
            "/episodes/ep-1/audio",
        ] {
            assert!(feed.contains(needle), "feed is missing {needle}:\n{feed}");
        }
        assert!(!feed.contains("First <Episode>"), "unescaped title leaked");
        // Episodes for a missing show are refused.
        let orphan = CreatedEpisode {
            episode_id: "ep-x".into(),
            show_id: "no-such-show".into(),
            title: "Orphan".into(),
            description: String::new(),
            audio_file_id: "f".into(),
            audio_content_type: "audio/mpeg".into(),
            size_bytes: 10,
            duration_seconds: 0,
            published_at_unix: 0,
        };
        assert_eq!(
            store.add_created_episode(orphan).expect_err("orphan"),
            "Show not found"
        );
    }

    // ----- run #9, lane E: per-member caps at the boundary -----

    fn saved_show(owner: &str, feed_id: u64) -> SavedShow {
        SavedShow {
            owner_identity: owner.into(),
            feed_id,
            title: format!("Show {feed_id}"),
            author: "Someone".into(),
            description: String::new(),
            image: None,
            feed_url: format!("https://example.com/{feed_id}.xml"),
            saved_at_unix: 10,
        }
    }

    #[test]
    fn saved_shows_cap_boundary() {
        let (_dir, store) = test_store();
        // Cap - 1 and cap itself save fine.
        for feed_id in 1..=(MAX_SAVED_SHOWS_PER_MEMBER as u64) {
            store
                .save_show(saved_show("knight.macksie.com", feed_id))
                .unwrap_or_else(|error| panic!("save {feed_id} under the cap: {error}"));
        }
        assert_eq!(
            store
                .saved_shows_for("knight.macksie.com")
                .expect("list")
                .len(),
            MAX_SAVED_SHOWS_PER_MEMBER
        );
        // Cap + 1 refuses cleanly.
        let error = store
            .save_show(saved_show(
                "knight.macksie.com",
                MAX_SAVED_SHOWS_PER_MEMBER as u64 + 1,
            ))
            .expect_err("the show past the cap must refuse");
        assert!(error.contains("saved shows per member"), "{error}");
        // Re-saving a followed show at the cap still works: it
        // replaces, it does not grow.
        store
            .save_show(saved_show("knight.macksie.com", 1))
            .expect("re-save at the cap");
        assert_eq!(
            store
                .saved_shows_for("knight.macksie.com")
                .expect("list")
                .len(),
            MAX_SAVED_SHOWS_PER_MEMBER
        );
        // Another member's shelf is untouched by knight's cap.
        store
            .save_show(saved_show("dame.macksie.com", 1))
            .expect("another member saves");
    }

    #[test]
    fn created_shows_cap_boundary() {
        let (_dir, store) = test_store();
        let keys = keys("knight");
        for n in 1..=MAX_CREATED_SHOWS_PER_MEMBER {
            store
                .create_show(
                    format!("Show {n}"),
                    "A show.".into(),
                    "Knight".into(),
                    "en".into(),
                    vec![],
                    None,
                    "knight.macksie.com",
                    1_800_000_000,
                    &keys,
                )
                .unwrap_or_else(|error| panic!("create {n} under the cap: {error}"));
        }
        let error = store
            .create_show(
                "One Too Many".into(),
                "A show.".into(),
                "Knight".into(),
                "en".into(),
                vec![],
                None,
                "knight.macksie.com",
                1_800_000_000,
                &keys,
            )
            .expect_err("the show past the cap must refuse");
        assert!(error.contains("shows per member"), "{error}");
        assert_eq!(
            store
                .created_shows_for("knight.macksie.com")
                .expect("list")
                .len(),
            MAX_CREATED_SHOWS_PER_MEMBER
        );
    }

    #[test]
    fn episodes_per_show_cap_boundary() {
        let (_dir, store) = test_store();
        let keys = keys("knight");
        let make_show = |store: &HarpStore, title: &str| {
            store
                .create_show(
                    title.into(),
                    "A show.".into(),
                    "Knight".into(),
                    "en".into(),
                    vec![],
                    None,
                    "knight.macksie.com",
                    1_800_000_000,
                    &keys,
                )
                .expect("create show")
        };
        let show = make_show(&store, "Daily");
        let other = make_show(&store, "Weekly");
        let episode = |show_id: &str, n: usize| CreatedEpisode {
            episode_id: format!("ep-{n}"),
            show_id: show_id.into(),
            title: format!("Episode {n}"),
            description: String::new(),
            audio_file_id: "file-x".into(),
            audio_content_type: "audio/mpeg".into(),
            size_bytes: 10,
            duration_seconds: 0,
            published_at_unix: 0,
        };
        for n in 1..=MAX_EPISODES_PER_SHOW {
            store
                .add_created_episode(episode(&show.show_id, n))
                .unwrap_or_else(|error| panic!("episode {n} under the cap: {error}"));
        }
        let error = store
            .add_created_episode(episode(&show.show_id, MAX_EPISODES_PER_SHOW + 1))
            .expect_err("the episode past the cap must refuse");
        assert!(error.contains("episodes"), "{error}");
        assert_eq!(
            store
                .created_episodes_for(&show.show_id)
                .expect("episodes")
                .len(),
            MAX_EPISODES_PER_SHOW
        );
        // Another show's shelf is untouched by this show's cap.
        store
            .add_created_episode(episode(&other.show_id, 1))
            .expect("another show takes an episode");
    }

    #[test]
    fn rfc2822_dates_are_correct() {
        // 1970-01-01 was a Thursday; 2027-01-15 (unix 1799985600) is a Friday.
        assert_eq!(rfc2822_date(0), "Thu, 01 Jan 1970 00:00:00 GMT");
        assert_eq!(rfc2822_date(1_799_985_600), "Fri, 15 Jan 2027 04:00:00 GMT");
    }

    #[test]
    fn podcast_state_persists_across_reload() {
        let directory = tempdir().expect("temporary directory");
        let tracks = directory.path().join("tracks.json");
        let queues = directory.path().join("queues.json");
        {
            let store = HarpStore::load_from_paths(tracks.clone(), queues.clone()).expect("store");
            store
                .set_playback(PlaybackState {
                    owner_identity: "knight".into(),
                    episode_key: "track-1".into(),
                    position_seconds: 42,
                    duration_seconds: 200,
                    finished: false,
                    speed_milli: 1000,
                    updated_at_unix: 5,
                })
                .expect("set playback");
        }
        let reloaded = HarpStore::load_from_paths(tracks, queues).expect("reload");
        assert_eq!(
            reloaded
                .playback_for("knight", "track-1")
                .expect("get")
                .expect("present")
                .position_seconds,
            42
        );
    }
}

// ---------------------------------------------------------------------------
// Named playlists + track delete/update (Run #4, Lane 2)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod playlist_tests {
    use super::*;
    use crate::crypto::load_or_create_device_keys;
    use tempfile::tempdir;

    fn store_with_tracks() -> (
        tempfile::TempDir,
        HarpStore,
        DeviceKeys,
        SignedTrack,
        SignedTrack,
    ) {
        let directory = tempdir().expect("temporary directory");
        let keys =
            load_or_create_device_keys(&directory.path().join("keys.json")).expect("device keys");
        let store = HarpStore::load_from_paths(
            directory.path().join("tracks.json"),
            directory.path().join("queues.json"),
        )
        .expect("harp store");
        let a = store
            .create_track(
                "Song A".into(),
                "vault:a".into(),
                TrackKind::Music,
                100,
                "knight.macksie.local",
                None,
                1_800_000_000,
                &keys,
            )
            .expect("track a");
        let b = store
            .create_track(
                "Song B".into(),
                "vault:b".into(),
                TrackKind::Music,
                120,
                "knight.macksie.local",
                None,
                1_800_000_001,
                &keys,
            )
            .expect("track b");
        (directory, store, keys, a, b)
    }

    #[test]
    fn playlists_create_list_rename_delete_and_persist() {
        let (directory, store, _keys, a, b) = store_with_tracks();
        let playlist = store
            .create_playlist("knight.macksie.local", "Evening", 10)
            .expect("create playlist");
        store
            .add_track_to_playlist(
                "knight.macksie.local",
                &playlist.playlist_id,
                &a.track_id,
                11,
            )
            .expect("add a");
        let with_both = store
            .add_track_to_playlist(
                "knight.macksie.local",
                &playlist.playlist_id,
                &b.track_id,
                12,
            )
            .expect("add b");
        assert_eq!(
            with_both.track_ids,
            vec![a.track_id.clone(), b.track_id.clone()]
        );

        let reordered = store
            .reorder_playlist(
                "knight.macksie.local",
                &playlist.playlist_id,
                vec![b.track_id.clone(), a.track_id.clone()],
                13,
            )
            .expect("reorder");
        assert_eq!(
            reordered.track_ids,
            vec![b.track_id.clone(), a.track_id.clone()]
        );
        assert!(
            store
                .reorder_playlist(
                    "knight.macksie.local",
                    &playlist.playlist_id,
                    vec![a.track_id.clone()],
                    13,
                )
                .is_err()
        );

        let removed = store
            .remove_track_from_playlist(
                "knight.macksie.local",
                &playlist.playlist_id,
                &b.track_id,
                14,
            )
            .expect("remove b");
        assert_eq!(removed.track_ids, vec![a.track_id.clone()]);

        let renamed = store
            .rename_playlist("knight.macksie.local", &playlist.playlist_id, "Night", 15)
            .expect("rename");
        assert_eq!(renamed.name, "Night");
        assert_eq!(
            store
                .playlists_for("knight.macksie.local")
                .expect("list")
                .len(),
            1
        );

        let tracks_path = directory.path().join("tracks.json");
        let queues_path = directory.path().join("queues.json");
        let reloaded = HarpStore::load_from_paths(tracks_path, queues_path).expect("reload");
        assert_eq!(
            reloaded
                .playlist_for("knight.macksie.local", &playlist.playlist_id)
                .expect("get")
                .expect("present")
                .name,
            "Night"
        );

        store
            .delete_playlist("knight.macksie.local", &playlist.playlist_id)
            .expect("delete playlist");
        assert!(
            store
                .playlists_for("knight.macksie.local")
                .expect("list")
                .is_empty()
        );
    }

    #[test]
    fn playlists_are_invisible_to_other_members() {
        let (_dir, store, _keys, a, _b) = store_with_tracks();
        let playlist = store
            .create_playlist("knight.macksie.local", "Mine", 10)
            .expect("create");
        let other = "someone-else.macksie.local";
        assert!(store.playlists_for(other).expect("list").is_empty());
        assert!(
            store
                .playlist_for(other, &playlist.playlist_id)
                .expect("get")
                .is_none()
        );
        assert_eq!(
            store
                .rename_playlist(other, &playlist.playlist_id, "Stolen", 11)
                .expect_err("rename by other must fail"),
            "Playlist not found"
        );
        assert_eq!(
            store
                .delete_playlist(other, &playlist.playlist_id)
                .expect_err("delete by other must fail"),
            "Playlist not found"
        );
        assert_eq!(
            store
                .add_track_to_playlist(other, &playlist.playlist_id, &a.track_id, 11)
                .expect_err("add by other must fail"),
            "Playlist not found"
        );
        assert_eq!(
            store
                .add_track_to_playlist(
                    "knight.macksie.local",
                    &playlist.playlist_id,
                    "no-such-track",
                    11,
                )
                .expect_err("unknown track must fail"),
            "Track not found"
        );
    }

    #[test]
    fn track_update_resigns_and_delete_cleans_every_reference() {
        let (_dir, store, keys, a, _b) = store_with_tracks();
        let updated = store
            .update_track(
                &a.track_id,
                "knight.macksie.local",
                TrackUpdate {
                    title: Some("Song A (remaster)".into()),
                    duration_seconds: Some(101),
                    ..Default::default()
                },
                &keys,
            )
            .expect("update");
        assert_eq!(updated.title, "Song A (remaster)");
        updated
            .verify(&keys.public_key_base64())
            .expect("updated track still verifies");
        assert_eq!(
            store
                .update_track(
                    &a.track_id,
                    "someone-else.macksie.local",
                    TrackUpdate {
                        title: Some("Hijack".into()),
                        ..Default::default()
                    },
                    &keys,
                )
                .expect_err("update by other must fail"),
            "Track not found"
        );

        store
            .append_to_queue("knight.macksie.local", &a.track_id)
            .expect("queue a");
        let playlist = store
            .create_playlist("knight.macksie.local", "P", 20)
            .expect("playlist");
        store
            .add_track_to_playlist(
                "knight.macksie.local",
                &playlist.playlist_id,
                &a.track_id,
                21,
            )
            .expect("playlist add");
        store
            .set_playback(PlaybackState {
                owner_identity: "knight.macksie.local".into(),
                episode_key: a.track_id.clone(),
                position_seconds: 30,
                duration_seconds: 100,
                finished: false,
                speed_milli: 1000,
                updated_at_unix: 22,
            })
            .expect("playback");

        store
            .delete_track(&a.track_id, "knight.macksie.local")
            .expect("delete");
        assert_eq!(store.list_tracks().expect("list").len(), 1);
        assert!(
            store
                .queue_for("knight.macksie.local")
                .expect("queue")
                .track_ids
                .is_empty()
        );
        assert!(
            store
                .playlist_for("knight.macksie.local", &playlist.playlist_id)
                .expect("get")
                .expect("present")
                .track_ids
                .is_empty()
        );
        assert!(
            store
                .playback_for("knight.macksie.local", &a.track_id)
                .expect("playback get")
                .is_none()
        );
        assert_eq!(
            store
                .delete_track(&a.track_id, "knight.macksie.local")
                .expect_err("second delete must fail"),
            "Track not found"
        );
    }
    #[test]
    fn a_refused_track_update_leaves_the_track_exactly_as_it_stood() {
        // Regression (run #4 hardening): update_track used to
        // mutate fields one by one, validating as it went — a
        // refusal partway (a good title, then a bad audio_ref)
        // left the in-memory track half-edited under its OLD
        // signature, and the next unrelated save wrote the
        // corrupted catalog to disk.
        let (_directory, store, keys, created, _other) = store_with_tracks();

        let refused = store.update_track(
            &created.track_id,
            "knight.macksie.local",
            TrackUpdate {
                title: Some("Changed".to_string()),
                audio_ref: Some(String::new()),
                ..Default::default()
            },
            &keys,
        );
        assert!(refused.is_err(), "an empty audio_ref must refuse");

        let refused_zero = store.update_track(
            &created.track_id,
            "knight.macksie.local",
            TrackUpdate {
                title: Some("Changed".to_string()),
                duration_seconds: Some(0),
                ..Default::default()
            },
            &keys,
        );
        assert!(refused_zero.is_err(), "a zero duration must refuse");

        let standing = store
            .list_tracks()
            .expect("list")
            .into_iter()
            .find(|t| t.track_id == created.track_id)
            .expect("the track stands");
        assert_eq!(
            standing.title, "Song A",
            "no field may move on a refused edit"
        );
        assert_eq!(standing.audio_ref, "vault:a");
        assert_eq!(standing.duration_seconds, 100);
        assert_eq!(
            standing.signature, created.signature,
            "the signature is untouched"
        );
        standing
            .verify(&keys.public_key_base64())
            .expect("the track still verifies against its signature");
    }
}
