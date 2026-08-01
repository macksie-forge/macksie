//! Melee: netplay session announcements (public-facing name "Macksie
//! Arcade" — see the modules list in the vision doc). Core never hosts or
//! relays netplay traffic itself, and never touches ROMs — it only lets one
//! of an identity's own trusted devices announce "I'm hosting a netplay
//! session for game X at address Y" so that identity's other devices can
//! find it without manually sharing an IP. The actual netplay connection
//! (e.g. a RetroArch instance) is direct between players' own emulators;
//! each player supplies their own ROM locally.
//!
//! Earlier vision notes described an "Arcade betting feature" and this
//! comment used to point at it. **That direction is withdrawn** — see
//! `docs/ARCADE_V1.md`. Real-money wagering is not being built: no wager
//! escrow, no automated settlement, no payouts derived from match results.
//! Bitcoin's place in Arcade is voluntary tips and server funding, kept
//! structurally separate from outcomes.
//!
//! This module is session discovery, and is the foundation the Arcade room
//! and presence layer extends.

use crate::error::AppResult;
use crate::paths::state_dir;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

/// An unrefreshed session is treated as abandoned and stops being listed
/// after this long — announcing again (e.g. the client re-announces every
/// few minutes while hosting) keeps it alive.
const SESSION_TTL_SECONDS: u64 = 60 * 60;
const REQUEST_FRESHNESS_SECONDS: u64 = 5 * 60;
const MAX_GAME_TITLE_LEN: usize = 120;
const MAX_ADDRESS_LEN: usize = 256;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct MeleeSession {
    pub session_id: String,
    pub host_device_id: String,
    pub game_title: String,
    pub netplay_address: String,
    pub announced_at_unix: u64,
}

/// A signed request from one of this identity's own trusted devices,
/// announcing (or refreshing) the netplay session it's hosting — same
/// signed-LAN-request shape as Vault's `FileListRequest`/`FileUploadRequest`
/// in `files.rs`.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AnnounceSessionRequest {
    pub protocol_version: u8,
    pub device_id: String,
    pub game_title: String,
    pub netplay_address: String,
    pub announced_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct AnnounceSessionProof<'a> {
    protocol_version: u8,
    device_id: &'a str,
    game_title: &'a str,
    netplay_address: &'a str,
    announced_at_unix: u64,
}

impl AnnounceSessionRequest {
    pub fn verify(&self, device_public_key_base64: &str) -> AppResult<()> {
        if self.protocol_version != 1 {
            return Err("Unsupported melee protocol version".to_string());
        }

        let proof = serde_json::to_vec(&AnnounceSessionProof {
            protocol_version: self.protocol_version,
            device_id: &self.device_id,
            game_title: &self.game_title,
            netplay_address: &self.netplay_address,
            announced_at_unix: self.announced_at_unix,
        })
        .map_err(|error| format!("Could not serialize melee session proof: {error}"))?;

        verify_signature(&proof, &self.signature, device_public_key_base64)
    }
}

/// A signed request from one of this identity's own trusted devices, asking
/// for the currently active netplay sessions — same shape as
/// `AnnounceSessionRequest` but with no session fields to sign over.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ListSessionsRequest {
    pub protocol_version: u8,
    pub device_id: String,
    pub requested_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct ListSessionsProof<'a> {
    protocol_version: u8,
    device_id: &'a str,
    requested_at_unix: u64,
}

impl ListSessionsRequest {
    pub fn verify(&self, device_public_key_base64: &str) -> AppResult<()> {
        if self.protocol_version != 1 {
            return Err("Unsupported melee protocol version".to_string());
        }

        let proof = serde_json::to_vec(&ListSessionsProof {
            protocol_version: self.protocol_version,
            device_id: &self.device_id,
            requested_at_unix: self.requested_at_unix,
        })
        .map_err(|error| format!("Could not serialize melee list proof: {error}"))?;

        verify_signature(&proof, &self.signature, device_public_key_base64)
    }
}

fn verify_signature(
    proof: &[u8],
    signature_base64: &str,
    public_key_base64: &str,
) -> AppResult<()> {
    let public_key_data = STANDARD
        .decode(public_key_base64)
        .map_err(|error| format!("Invalid device public key encoding: {error}"))?;

    let public_key_bytes: [u8; 32] = public_key_data
        .try_into()
        .map_err(|_| "Device public key must contain 32 bytes".to_string())?;

    let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
        .map_err(|error| format!("Invalid device Ed25519 key: {error}"))?;

    let signature_data = STANDARD
        .decode(signature_base64)
        .map_err(|error| format!("Invalid signature encoding: {error}"))?;

    let signature = Signature::from_slice(&signature_data)
        .map_err(|error| format!("Invalid signature: {error}"))?;

    verifying_key
        .verify_strict(proof, &signature)
        .map_err(|_| "Melee request signature verification failed".to_string())
}

#[derive(Default, Deserialize, Serialize)]
struct MeleeSessionFile {
    sessions: Vec<MeleeSession>,
}

pub struct MeleeStore {
    path: PathBuf,
    /// One active session per host device — a device announcing again just
    /// replaces its own previous session, which is also how a device stops
    /// hosting one game and starts hosting another.
    sessions: Mutex<HashMap<String, MeleeSession>>,
    seen_requests: Mutex<HashMap<String, u64>>,
}

pub fn load_melee_store(base_dir: Option<&Path>) -> AppResult<MeleeStore> {
    let dir = state_dir(base_dir)?;

    MeleeStore::load_from_path(dir.join("melee_sessions.json"))
}

impl MeleeStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let sessions = load_sessions(&path)?;

        Ok(Self {
            path,
            sessions: Mutex::new(
                sessions
                    .into_iter()
                    .map(|session| (session.host_device_id.clone(), session))
                    .collect(),
            ),
            seen_requests: Mutex::new(HashMap::new()),
        })
    }

    /// Accept a signed LAN request exactly once and only near its signed
    /// time — same replay-protection shape as Vault's
    /// `FileStore::accept_signed_request`.
    pub fn accept_signed_request(&self, signature: &str, signed_at_unix: u64) -> AppResult<()> {
        let now = now_unix()?;
        if now.abs_diff(signed_at_unix) > REQUEST_FRESHNESS_SECONDS {
            return Err("Melee request timestamp is outside the allowed window".to_string());
        }

        let mut seen = self
            .seen_requests
            .lock()
            .map_err(|_| "Melee replay cache lock failed".to_string())?;
        seen.retain(|_, timestamp| now.abs_diff(*timestamp) <= REQUEST_FRESHNESS_SECONDS);

        if seen.contains_key(signature) {
            return Err("Melee request has already been used".to_string());
        }
        seen.insert(signature.to_string(), signed_at_unix);
        Ok(())
    }

    pub fn announce(
        &self,
        host_device_id: String,
        game_title: String,
        netplay_address: String,
        announced_at_unix: u64,
    ) -> AppResult<MeleeSession> {
        let game_title = game_title.trim().to_string();
        let netplay_address = netplay_address.trim().to_string();

        if game_title.is_empty() || game_title.chars().count() > MAX_GAME_TITLE_LEN {
            return Err(format!(
                "game_title must be 1-{MAX_GAME_TITLE_LEN} characters"
            ));
        }
        if netplay_address.is_empty() || netplay_address.chars().count() > MAX_ADDRESS_LEN {
            return Err(format!(
                "netplay_address must be 1-{MAX_ADDRESS_LEN} characters"
            ));
        }

        let session = MeleeSession {
            session_id: Uuid::new_v4().to_string(),
            host_device_id,
            game_title,
            netplay_address,
            announced_at_unix,
        };

        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Melee session lock failed".to_string())?;
        sessions.insert(session.host_device_id.clone(), session.clone());

        let snapshot: Vec<MeleeSession> = sessions.values().cloned().collect();
        save_sessions(&self.path, &snapshot)?;

        Ok(session)
    }

    /// Every session announced within the last hour — an older one is
    /// treated as abandoned (its host stopped re-announcing) and filtered
    /// out of the list, though it isn't deleted from disk until the next
    /// successful `announce` call rewrites the file.
    pub fn list_active(&self) -> AppResult<Vec<MeleeSession>> {
        let now = now_unix()?;
        let sessions = self
            .sessions
            .lock()
            .map_err(|_| "Melee session lock failed".to_string())?;

        Ok(sessions
            .values()
            .filter(|session| now.saturating_sub(session.announced_at_unix) <= SESSION_TTL_SECONDS)
            .cloned()
            .collect())
    }
}

fn load_sessions(path: &Path) -> AppResult<Vec<MeleeSession>> {
    if !path.exists() {
        return Ok(Vec::new());
    }

    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

    let file: MeleeSessionFile = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid melee session file {}: {error}", path.display()))?;

    Ok(file.sessions)
}

fn save_sessions(path: &Path, sessions: &[MeleeSession]) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid melee session path: {}", path.display()))?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text = serde_json::to_string_pretty(&MeleeSessionFile {
        sessions: sessions.to_vec(),
    })
    .map_err(|error| format!("Could not serialize melee sessions: {error}"))?;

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

fn now_unix() -> AppResult<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| format!("System clock is invalid: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use tempfile::tempdir;

    fn generate_key() -> SigningKey {
        use getrandom::{SysRng, rand_core::UnwrapErr};
        let mut random = UnwrapErr(SysRng);
        SigningKey::generate(&mut random)
    }

    #[test]
    fn announce_then_list_returns_the_session() {
        let dir = tempdir().expect("tempdir");
        let store =
            MeleeStore::load_from_path(dir.path().join("melee_sessions.json")).expect("load store");
        let now = now_unix().expect("now");

        let session = store
            .announce(
                "host-1".to_string(),
                "Mario Kart".to_string(),
                "100.64.0.1:55435".to_string(),
                now,
            )
            .expect("announce session");

        let active = store.list_active().expect("list active");
        assert_eq!(active, vec![session]);
    }

    #[test]
    fn re_announcing_the_same_device_replaces_its_session() {
        let dir = tempdir().expect("tempdir");
        let store =
            MeleeStore::load_from_path(dir.path().join("melee_sessions.json")).expect("load store");
        let now = now_unix().expect("now");

        store
            .announce(
                "host-1".to_string(),
                "Mario Kart".to_string(),
                "100.64.0.1:1".to_string(),
                now,
            )
            .expect("first announce");
        store
            .announce(
                "host-1".to_string(),
                "F-Zero".to_string(),
                "100.64.0.1:2".to_string(),
                now,
            )
            .expect("second announce");

        let active = store.list_active().expect("list active");
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].game_title, "F-Zero");
    }

    #[test]
    fn expired_sessions_are_not_listed() {
        let dir = tempdir().expect("tempdir");
        let store =
            MeleeStore::load_from_path(dir.path().join("melee_sessions.json")).expect("load store");

        store
            .announce(
                "host-1".to_string(),
                "Mario Kart".to_string(),
                "100.64.0.1:1".to_string(),
                0,
            )
            .expect("announce session");

        let active = store.list_active().expect("list active");
        assert!(active.is_empty());
    }

    #[test]
    fn rejects_blank_or_oversized_fields() {
        let dir = tempdir().expect("tempdir");
        let store =
            MeleeStore::load_from_path(dir.path().join("melee_sessions.json")).expect("load store");

        assert!(
            store
                .announce(
                    "host-1".to_string(),
                    "  ".to_string(),
                    "addr".to_string(),
                    1
                )
                .is_err()
        );
        assert!(
            store
                .announce(
                    "host-1".to_string(),
                    "Mario Kart".to_string(),
                    "x".repeat(MAX_ADDRESS_LEN + 1),
                    1,
                )
                .is_err()
        );
    }

    #[test]
    fn signed_announce_request_round_trips() {
        let key = generate_key();
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());

        let mut request = AnnounceSessionRequest {
            protocol_version: 1,
            device_id: "phone".to_string(),
            game_title: "Mario Kart".to_string(),
            netplay_address: "100.64.0.1:55435".to_string(),
            announced_at_unix: 1,
            signature: String::new(),
        };

        let proof = serde_json::to_vec(&AnnounceSessionProof {
            protocol_version: request.protocol_version,
            device_id: &request.device_id,
            game_title: &request.game_title,
            netplay_address: &request.netplay_address,
            announced_at_unix: request.announced_at_unix,
        })
        .expect("serialize proof");

        let signature: Signature = key.sign(&proof);
        request.signature = STANDARD.encode(signature.to_bytes());

        request
            .verify(&public_key)
            .expect("valid signature must verify");
    }

    #[test]
    fn signed_announce_request_rejects_tampering() {
        let key = generate_key();
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());

        let mut request = AnnounceSessionRequest {
            protocol_version: 1,
            device_id: "phone".to_string(),
            game_title: "Mario Kart".to_string(),
            netplay_address: "100.64.0.1:55435".to_string(),
            announced_at_unix: 1,
            signature: String::new(),
        };

        let proof = serde_json::to_vec(&AnnounceSessionProof {
            protocol_version: request.protocol_version,
            device_id: &request.device_id,
            game_title: &request.game_title,
            netplay_address: &request.netplay_address,
            announced_at_unix: request.announced_at_unix,
        })
        .expect("serialize proof");

        let signature: Signature = key.sign(&proof);
        request.signature = STANDARD.encode(signature.to_bytes());
        request.netplay_address = "attacker-controlled:1".to_string();

        let error = request
            .verify(&public_key)
            .expect_err("tampered request must fail");
        assert!(error.contains("signature verification failed"));
    }

    #[test]
    fn replayed_signature_is_rejected() {
        let dir = tempdir().expect("tempdir");
        let store =
            MeleeStore::load_from_path(dir.path().join("melee_sessions.json")).expect("load store");

        let now = now_unix().expect("now");
        store
            .accept_signed_request("sig-1", now)
            .expect("first use accepted");

        let error = store
            .accept_signed_request("sig-1", now)
            .expect_err("replay must be rejected");
        assert!(error.contains("already been used"));
    }
}
