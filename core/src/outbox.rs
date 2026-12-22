//! Outbox: a persistent queue of signed Kin events waiting for an offline
//! peer's Core.
//!
//! Grants, revocations, and relationship events are self-authenticating
//! (Ed25519 over length-framed proof bytes — see `kin.rs`), so a queued copy
//! can be retried or pulled by the recipient without any further signing.
//! The outbox's job is honest state: an event is [`OutboxStatus::Pending`]
//! until a peer's Core accepts it, [`OutboxStatus::Delivered`] after that,
//! and [`OutboxStore::delivery_status`] is exposed to the UI so "waiting for
//! Scarlett" is never shown as "synced".

use crate::{
    error::AppResult,
    kin::{
        Grant, KIN_PROTOCOL_VERSION, RelationshipEnding, RelationshipProposal,
        RelationshipResponse, Revocation, frame, verify_ed25519,
    },
    paths::state_dir,
    server::AppState,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// How often the background flusher retries undelivered events. Deliberately
/// modest — a few small signed requests a minute, never a hammer — because
/// the recipient's own reconnection pull ([`pull_pending_kin_events`]) is
/// the primary catch-up path.
const OUTBOX_FLUSH_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboxEventKind {
    Grant,
    Revocation,
    RelationshipProposal,
    RelationshipResponse,
    RelationshipEnding,
}

impl OutboxEventKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Grant => "grant",
            Self::Revocation => "revocation",
            Self::RelationshipProposal => "relationship_proposal",
            Self::RelationshipResponse => "relationship_response",
            Self::RelationshipEnding => "relationship_ending",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboxStatus {
    Pending,
    Delivered,
}

/// One undelivered signed Kin event. The payload is the event itself —
/// self-authenticating, so no extra envelope signature is needed on top of
/// it, and a recipient who pulls or receives it re-verifies it locally
/// before accepting.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct OutboxEntry {
    pub entry_id: String,
    pub kind: OutboxEventKind,
    pub audience_identity: String,
    pub payload: serde_json::Value,
    pub created_at_unix: u64,
    pub status: OutboxStatus,
    pub attempts: u64,
    pub last_attempt_unix: Option<u64>,
    pub delivered_at_unix: Option<u64>,
    pub last_error: Option<String>,
}

/// Honest delivery state for the UI: how many events are still waiting on an
/// offline peer, how many have reached it, and what the most recent failure
/// was. This is what makes "Waiting for Scarlett" honest.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct OutboxDeliveryStatus {
    pub pending: u64,
    pub delivered: u64,
    pub pending_entries: Vec<OutboxEntry>,
}

pub struct OutboxStore {
    path: PathBuf,
    entries: Mutex<Vec<OutboxEntry>>,
}

#[derive(Default, Deserialize, Serialize)]
struct OutboxFile {
    entries: Vec<OutboxEntry>,
}

pub fn load_outbox_store(base_dir: Option<&Path>) -> AppResult<OutboxStore> {
    let path = state_dir(base_dir)?.join("outbox.json");

    OutboxStore::load_from_path(path)
}

impl OutboxStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let entries = if path.exists() {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
                .map_err(|error| format!("Could not secure {}: {error}", path.display()))?;
            let bytes = crate::state_seal::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            let file: OutboxFile = serde_json::from_slice(&bytes)
                .map_err(|error| format!("Invalid outbox store {}: {error}", path.display()))?;
            file.entries
        } else {
            Vec::new()
        };

        Ok(Self {
            path,
            entries: Mutex::new(entries),
        })
    }

    /// Queues a signed Kin event for delivery to `audience_identity` and
    /// returns the entry. The event is assumed already verified before this
    /// is called (the same caller that built and signed it).
    pub fn enqueue(
        &self,
        kind: OutboxEventKind,
        audience_identity: &str,
        payload: serde_json::Value,
    ) -> Result<OutboxEntry, String> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| "Outbox lock failed".to_string())?;
        let entry = OutboxEntry {
            entry_id: uuid::Uuid::new_v4().to_string(),
            kind,
            audience_identity: audience_identity.to_string(),
            payload,
            created_at_unix: now_unix()?,
            status: OutboxStatus::Pending,
            attempts: 0,
            last_attempt_unix: None,
            delivered_at_unix: None,
            last_error: None,
        };
        guard.push(entry.clone());
        self.persist(&guard)?;
        Ok(entry)
    }

    pub fn mark_delivered(&self, entry_id: &str) -> Result<(), String> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| "Outbox lock failed".to_string())?;
        let Some(entry) = guard.iter_mut().find(|e| e.entry_id == entry_id) else {
            return Err(format!("Unknown outbox entry {entry_id}"));
        };
        entry.status = OutboxStatus::Delivered;
        entry.delivered_at_unix = Some(now_unix()?);
        entry.last_error = None;
        self.persist(&guard)?;
        Ok(())
    }

    /// Records a failed delivery attempt — bumps the attempt counter, stores
    /// the error for honest status display, leaves the entry Pending.
    pub fn mark_failed(&self, entry_id: &str, error: &str) -> Result<(), String> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| "Outbox lock failed".to_string())?;
        let Some(entry) = guard.iter_mut().find(|e| e.entry_id == entry_id) else {
            return Err(format!("Unknown outbox entry {entry_id}"));
        };
        entry.attempts = entry.attempts.saturating_add(1);
        entry.last_attempt_unix = Some(now_unix()?);
        entry.last_error = Some(error.to_string());
        self.persist(&guard)?;
        Ok(())
    }

    /// Everything still waiting on a peer, oldest first.
    pub fn pending(&self) -> Result<Vec<OutboxEntry>, String> {
        let guard = self
            .entries
            .lock()
            .map_err(|_| "Outbox lock failed".to_string())?;
        let mut entries: Vec<OutboxEntry> = guard
            .iter()
            .filter(|e| e.status == OutboxStatus::Pending)
            .cloned()
            .collect();
        entries.sort_by_key(|e| e.created_at_unix);
        Ok(entries)
    }

    /// Everything a given identity hasn't received yet, since `since_unix` —
    /// what a reconnecting peer asks for on the pull endpoint.
    pub fn pending_for_audience(
        &self,
        identity: &str,
        since_unix: u64,
    ) -> Result<Vec<OutboxEntry>, String> {
        let guard = self
            .entries
            .lock()
            .map_err(|_| "Outbox lock failed".to_string())?;
        let mut entries: Vec<OutboxEntry> = guard
            .iter()
            .filter(|e| {
                e.status == OutboxStatus::Pending
                    && e.audience_identity == identity
                    && e.created_at_unix > since_unix
            })
            .cloned()
            .collect();
        entries.sort_by_key(|e| e.created_at_unix);
        Ok(entries)
    }

    /// Honest delivery state, keyed to the UI labels in `KIN_APP_V1.md`.
    pub fn delivery_status(&self) -> Result<OutboxDeliveryStatus, String> {
        let guard = self
            .entries
            .lock()
            .map_err(|_| "Outbox lock failed".to_string())?;
        let mut pending_entries = Vec::new();
        let mut delivered = 0u64;
        for entry in guard.iter() {
            match entry.status {
                OutboxStatus::Pending => pending_entries.push(entry.clone()),
                OutboxStatus::Delivered => delivered = delivered.saturating_add(1),
            }
        }
        pending_entries.sort_by_key(|e| e.created_at_unix);
        Ok(OutboxDeliveryStatus {
            pending: pending_entries.len() as u64,
            delivered,
            pending_entries,
        })
    }

    fn persist(&self, entries: &[OutboxEntry]) -> Result<(), String> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| format!("Invalid outbox store path: {}", self.path.display()))?;
        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
        let bytes = serde_json::to_vec_pretty(&OutboxFile {
            entries: entries.to_vec(),
        })
        .map_err(|error| format!("Could not serialize outbox store: {error}"))?;
        // The trailing newline goes inside the sealed box (sealed at rest, state_seal).
        let bytes = {
            let mut plain = bytes;
            plain.push(b'\n');
            crate::state_seal::seal_for(&self.path, &plain)?
        };
        let temporary = self.path.with_extension("json.tmp");
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|error| format!("Could not open {}: {error}", temporary.display()))?;
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|error| format!("Could not write {}: {error}", temporary.display()))?;
        fs::rename(&temporary, &self.path)
            .map_err(|error| format!("Could not replace {}: {error}", self.path.display()))?;
        fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Could not secure {}: {error}", self.path.display()))
    }
}

/// Resolves where a peer's Core currently lives: the local mesh table first,
/// then the Directory — the same order `issue_kin_grant` already used, and
/// the basis for every outbox delivery attempt.
pub(crate) struct ResolvedPeer {
    address: String,
    tls_certificate_sha256: Option<String>,
}

pub(crate) async fn resolve_peer_address(
    state: &AppState,
    identity: &str,
) -> Result<ResolvedPeer, String> {
    if let Some(peer) = state.mesh_peers.resolve(identity) {
        return Ok(ResolvedPeer {
            address: peer.address,
            tls_certificate_sha256: peer.tls_certificate_sha256,
        });
    }

    let federation = state.federation.as_ref().ok_or_else(|| {
        format!(
            "No nearby peer was found, and federation is not configured — cannot deliver to {identity}"
        )
    })?;

    let Some((address, _public_key, tls_certificate_sha256)) = federation
        .resolve_transport(identity)
        .await
        .map_err(|error| format!("Directory lookup for {identity} failed: {error}"))?
    else {
        return Err(format!("{identity} is not registered with the directory"));
    };
    Ok(ResolvedPeer {
        address,
        tls_certificate_sha256,
    })
}

/// Attempts to deliver one queued event to its audience's Core right now.
/// Returns Ok even when the peer already has the event (idempotent: the
/// receiving Core rejects a duplicate with "already exists", which the
/// flusher treats as delivered).
pub(crate) async fn deliver_entry(state: &AppState, entry: &OutboxEntry) -> Result<(), String> {
    let peer = resolve_peer_address(state, &entry.audience_identity).await?;
    let client = crate::tls::client_for_peer(
        &state.http,
        &peer.address,
        peer.tls_certificate_sha256.as_deref(),
    )?;

    let result = match entry.kind {
        OutboxEventKind::Grant => {
            let grant: Grant = deserialize_event("grant", &entry.payload)?;
            crate::federation::deliver_kin_grant(&client, &peer.address, &grant).await
        }
        OutboxEventKind::Revocation => {
            let revocation: Revocation = deserialize_event("revocation", &entry.payload)?;
            crate::federation::deliver_kin_revocation(
                &client,
                &peer.address,
                &revocation,
                &entry.audience_identity,
            )
            .await
        }
        OutboxEventKind::RelationshipProposal => {
            let proposal: RelationshipProposal =
                deserialize_event("relationship proposal", &entry.payload)?;
            crate::federation::deliver_relationship_proposal(&client, &peer.address, &proposal)
                .await
        }
        OutboxEventKind::RelationshipResponse => {
            let response: RelationshipResponse =
                deserialize_event("relationship response", &entry.payload)?;
            crate::federation::deliver_relationship_response(&client, &peer.address, &response)
                .await
        }
        OutboxEventKind::RelationshipEnding => {
            let ending: RelationshipEnding =
                deserialize_event("relationship ending", &entry.payload)?;
            crate::federation::deliver_relationship_ending(&client, &peer.address, &ending).await
        }
    };

    match result {
        Ok(()) => Ok(()),
        Err(error) if error.contains("already exists") => Ok(()),
        Err(error) => Err(error),
    }
}

fn deserialize_event<T: for<'de> serde::Deserialize<'de>>(
    name: &str,
    payload: &serde_json::Value,
) -> Result<T, String> {
    serde_json::from_value(payload.clone()).map_err(|error| {
        format!("Outbox {name} payload is not the signed event it was queued as: {error}")
    })
}

/// A peer's Core asks for every signed Kin event still queued for it. The
/// request is signed by the peer's own device key and verified against its
/// Directory key before any event leaves this Core.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct KinPullRequest {
    pub identity: String,
    pub device_id: String,
    pub since_unix: u64,
    pub proof_signature: String,
}

impl KinPullRequest {
    /// Signs a pull request with the local device key. The proof is
    /// length-framed exactly like every other Kin signature, so the verifier
    /// can never be fooled by ambiguous framing.
    pub fn sign(
        identity: &str,
        device_id: &str,
        since_unix: u64,
        keys: &crate::crypto::DeviceKeys,
    ) -> Result<Self, String> {
        Ok(Self {
            identity: identity.to_string(),
            device_id: device_id.to_string(),
            since_unix,
            proof_signature: keys.sign_base64(&pull_proof(identity, device_id, since_unix)?),
        })
    }

    /// Verifies the pull request against the requester's Directory key —
    /// never against any key carried in the request itself.
    pub fn verify(&self, public_key_base64: &str) -> Result<(), String> {
        verify_ed25519(
            &pull_proof(&self.identity, &self.device_id, self.since_unix)?,
            &self.proof_signature,
            public_key_base64,
            "pull proof",
        )
    }
}

/// The events a peer's Core holds for us. Each entry carries the signed
/// event itself, so acceptance re-verifies locally before touching the
/// ledger.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct KinPullResponse {
    pub entries: Vec<OutboxEntry>,
}

fn pull_proof(identity: &str, device_id: &str, since_unix: u64) -> Result<Vec<u8>, String> {
    let mut proof = Vec::new();
    proof.extend_from_slice(b"MACKSIE-KIN-PULL");
    frame(&mut proof, &[KIN_PROTOCOL_VERSION]);
    frame(&mut proof, identity.as_bytes());
    frame(&mut proof, device_id.as_bytes());
    frame(&mut proof, &since_unix.to_be_bytes());
    Ok(proof)
}

fn now_unix() -> Result<u64, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|error| format!("System clock is invalid: {error}"))
}

/// The background flusher: every [`OUTBOX_FLUSH_INTERVAL`], retry every
/// event still waiting on a peer. The peer's reconnection pull is the
/// primary catch-up path; this push keeps the queue moving for peers that
/// never call it back. Runs indefinitely — cancelled implicitly when the
/// owning task is dropped, like the directory-registration loop.
pub(crate) fn spawn_outbox_flusher(state: Arc<AppState>) {
    tokio::spawn(async move {
        loop {
            let pending = match state.outbox.pending() {
                Ok(entries) => entries,
                Err(error) => {
                    eprintln!("Outbox flusher could not read pending events: {error}");
                    tokio::time::sleep(OUTBOX_FLUSH_INTERVAL).await;
                    continue;
                }
            };

            for entry in pending {
                match deliver_entry(&state, &entry).await {
                    Ok(()) => {
                        if let Err(error) = state.outbox.mark_delivered(&entry.entry_id) {
                            eprintln!(
                                "Outbox flusher could not mark {} delivered: {error}",
                                entry.entry_id
                            );
                        }
                    }
                    Err(error) => {
                        if let Err(mark_error) = state.outbox.mark_failed(&entry.entry_id, &error) {
                            eprintln!(
                                "Outbox flusher could not record failure for {}: {mark_error}",
                                entry.entry_id
                            );
                        }
                    }
                }
            }

            tokio::time::sleep(OUTBOX_FLUSH_INTERVAL).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn enqueue_persists_and_reloads_as_pending() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("outbox.json");
        let store = OutboxStore::load_from_path(path.clone()).expect("empty outbox");
        store
            .enqueue(
                OutboxEventKind::Grant,
                "scarlett.macksie.com",
                serde_json::json!({"grant": "payload"}),
            )
            .expect("enqueue grant");

        let reloaded = OutboxStore::load_from_path(path).expect("reloaded outbox");
        let pending = reloaded.pending().expect("pending entries");
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].audience_identity, "scarlett.macksie.com");
        assert_eq!(pending[0].status, OutboxStatus::Pending);
    }

    #[test]
    fn delivered_entries_exit_the_pending_queue() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("outbox.json");
        let store = OutboxStore::load_from_path(path).expect("empty outbox");
        let enqueued = store
            .enqueue(
                OutboxEventKind::Revocation,
                "scarlett.macksie.com",
                serde_json::json!({"revocation": "payload"}),
            )
            .expect("enqueue revocation");

        assert_eq!(store.pending().expect("pending").len(), 1);
        store
            .mark_delivered(&enqueued.entry_id)
            .expect("mark delivered");
        assert!(store.pending().expect("pending").is_empty());

        let status = store.delivery_status().expect("delivery status");
        assert_eq!(status.pending, 0);
        assert_eq!(status.delivered, 1);
    }

    #[test]
    fn failed_attempts_record_honest_state() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("outbox.json");
        let store = OutboxStore::load_from_path(path).expect("empty outbox");
        let enqueued = store
            .enqueue(
                OutboxEventKind::RelationshipProposal,
                "scarlett.macksie.com",
                serde_json::json!({"proposal": "payload"}),
            )
            .expect("enqueue proposal");

        store
            .mark_failed(&enqueued.entry_id, "Could not reach the peer")
            .expect("mark failed");

        let pending = store.pending().expect("pending");
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].attempts, 1);
        assert!(pending[0].last_error.as_deref().unwrap().contains("reach"));
    }

    #[test]
    fn pending_for_audience_returns_only_that_identity_since_the_cutoff() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("outbox.json");
        let store = OutboxStore::load_from_path(path).expect("empty outbox");

        store
            .enqueue(
                OutboxEventKind::Grant,
                "scarlett.macksie.com",
                serde_json::json!({"grant": "1"}),
            )
            .expect("enqueue");

        store
            .enqueue(
                OutboxEventKind::Grant,
                "trinity.macksie.com",
                serde_json::json!({"grant": "other"}),
            )
            .expect("enqueue other");

        let scarlett = store
            .pending_for_audience("scarlett.macksie.com", 0)
            .expect("scarlett's pending");
        assert_eq!(scarlett.len(), 1);
        assert_eq!(scarlett[0].audience_identity, "scarlett.macksie.com");

        let since_recent = store
            .pending_for_audience("scarlett.macksie.com", u64::MAX)
            .expect("nothing new since the far future");
        assert!(since_recent.is_empty());
    }
}
