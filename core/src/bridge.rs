//! Macksie Bridge — the adapter layer between games and the Keep.
//!
//! Games communicate with the Keep through a common envelope format
//! carrying typed payloads. The Keep issues time-limited session grants
//! that authorize games to call Bridge endpoints on behalf of a player.
//!
//! See `macksie-games/bridge/spec/` for the canonical protocol specification.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub const BRIDGE_VERSION: u32 = 0;
const SESSION_TTL_SECONDS: u64 = 7200;
const FRESHNESS_WINDOW_SECONDS: u64 = 60;

/// A game that connects to the Keep through the Bridge.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BridgeGame {
    Kingdom,
    Kart,
    Forge,
    Roads,
    Flight,
    Legends,
}

/// The common envelope wrapping every Bridge message.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BridgeEnvelope<T> {
    pub bridge_version: u32,
    #[serde(rename = "type")]
    pub message_type: String,
    pub session_id: Option<String>,
    pub game: BridgeGame,
    pub issued_at_unix: u64,
    pub payload: T,
}

// ---------------------------------------------------------------------------
// Session types
// ---------------------------------------------------------------------------

/// A game's request to open a Bridge session.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SessionRequest {
    pub identity: String,
    pub device_id: String,
    pub device_fingerprint: String,
    pub requested_at_unix: u64,
    pub signature: String,
}

/// The Keep's signed session grant.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SessionGrant {
    pub session_id: String,
    pub identity: String,
    pub device_id: String,
    pub granted_capabilities: Vec<String>,
    pub expires_at_unix: u64,
    pub issued_at_unix: u64,
    pub keep_signature: String,
}

/// An active Bridge session tracked by the Keep.
#[derive(Clone, Debug)]
pub struct BridgeSession {
    pub session_id: String,
    pub identity: String,
    pub device_id: String,
    pub game: BridgeGame,
    pub granted_capabilities: Vec<String>,
    pub expires_at_unix: u64,
    pub issued_at_unix: u64,
}

// ---------------------------------------------------------------------------
// Portrait types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PortraitReadRequest {
    pub identity: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PortraitRecord {
    pub identity: String,
    pub display_name: String,
    pub avatar_hash: String,
    pub crest_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pronouns: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bio: Option<String>,
    pub updated_at_unix: u64,
    pub keep_signature: String,
}

// ---------------------------------------------------------------------------
// Chronicle types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ChroniclePublish {
    pub event_type: String,
    pub event_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub participants: Vec<String>,
    pub occurred_at_unix: u64,
    pub payload_hash: String,
    #[serde(default = "default_visibility")]
    pub visibility: ChronicleVisibility,
    pub signature: String,
}

fn default_visibility() -> ChronicleVisibility {
    ChronicleVisibility::Private
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChronicleVisibility {
    Private,
    Friends,
    Guild,
    Public,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ChronicleReadRequest {
    pub identity: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since_unix: Option<u64>,
    #[serde(default = "default_chronicle_limit")]
    pub limit: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

fn default_chronicle_limit() -> u32 {
    50
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ChronicleEntry {
    pub event_id: String,
    pub event_type: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub participants: Vec<String>,
    pub occurred_at_unix: u64,
    pub visibility: ChronicleVisibility,
    pub keep_signature: String,
}

// ---------------------------------------------------------------------------
// Vault types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct VaultSaveRequest {
    pub file_name: String,
    pub content_type: String,
    pub content_base64: String,
    pub content_hash: String,
    #[serde(default = "default_vault_visibility")]
    pub visibility: VaultVisibility,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overwrite_file_id: Option<String>,
    /// When `true`, the file is marked for the Manor wall display.
    #[serde(default)]
    pub gallery_worthy: bool,
    pub uploaded_at_unix: u64,
    pub signature: String,
}

fn default_vault_visibility() -> VaultVisibility {
    VaultVisibility::Private
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VaultVisibility {
    Private,
    Public,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct VaultSaveResponse {
    pub file_id: String,
    pub content_hash: String,
    pub uploaded_at_unix: u64,
    pub keep_signature: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct VaultLoadRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visibility: Option<VaultVisibility>,
    #[serde(default = "default_vault_limit")]
    pub limit: u32,
}

fn default_vault_limit() -> u32 {
    50
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct VaultFileRecord {
    pub file_id: String,
    pub file_name: String,
    pub content_type: String,
    pub size_bytes: u64,
    pub visibility: VaultVisibility,
    /// `true` when the file is marked for the Manor wall display.
    #[serde(default)]
    pub gallery_worthy: bool,
    pub uploaded_at_unix: u64,
}

/// Request payload for the `/vault/gallery` endpoint — returns only
/// files tagged as gallery-worthy.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct VaultGalleryRequest {
    #[serde(default = "default_vault_limit")]
    pub limit: u32,
}

// ---------------------------------------------------------------------------
// Guild types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GuildReadRequest {
    pub identity: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GuildRecord {
    pub guild_id: String,
    pub name: String,
    pub purpose: String,
    pub role: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TemporaryPartyRequest {
    pub action: PartyAction,
    pub party_id: String,
    pub members: Vec<PartyMember>,
    pub requested_at_unix: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PartyAction {
    Create,
    Dissolve,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PartyMember {
    pub identity: String,
    pub device_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TemporaryPartyResponse {
    pub action: String,
    pub party_id: String,
    pub guild_party_id: String,
    pub members: Vec<PartyMemberStatus>,
    pub expires_at_unix: u64,
    pub issued_at_unix: u64,
    pub keep_signature: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PartyMemberStatus {
    pub identity: String,
    pub device_id: String,
    pub accepted: bool,
}

// ---------------------------------------------------------------------------
// Additional Bridge contracts (some Ward integrations remain incomplete)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BeaconListRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game: Option<BridgeGame>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BeaconServerEntry {
    pub server_id: String,
    pub name: String,
    pub address: String,
    pub port: u16,
    pub player_count: u32,
    pub max_players: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SanctuaryPolicy {
    pub public_voice: bool,
    pub friend_voice: bool,
    pub direct_messages: bool,
    pub payments: bool,
    pub public_servers: bool,
    pub user_generated_scripts: bool,
    pub keep_signature: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TreasuryRequest {
    pub recipient_identity: String,
    pub amount_sats: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memo: Option<String>,
    pub requested_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TreasuryReceipt {
    pub payment_id: String,
    pub recipient_identity: String,
    pub amount_sats: u64,
    pub status: String,
    pub issued_at_unix: u64,
    pub keep_signature: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SentinelReport {
    pub target_identity: String,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    pub reported_at_unix: u64,
    pub signature: String,
}

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum BridgeError {
    InvalidEnvelope(String),
    InvalidSignature,
    SessionNotFound,
    SessionExpired,
    CapabilityDenied(String),
    DeviceUnknown(String),
    StaleTimestamp,
    Internal(String),
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidEnvelope(msg) => write!(f, "invalid envelope: {msg}"),
            Self::InvalidSignature => write!(f, "invalid signature"),
            Self::SessionNotFound => write!(f, "session not found"),
            Self::SessionExpired => write!(f, "session expired"),
            Self::CapabilityDenied(cap) => write!(f, "capability denied: {cap}"),
            Self::DeviceUnknown(id) => write!(f, "unknown device: {id}"),
            Self::StaleTimestamp => write!(f, "request timestamp outside freshness window"),
            Self::Internal(msg) => write!(f, "internal error: {msg}"),
        }
    }
}

// ---------------------------------------------------------------------------
// Bridge session store
// ---------------------------------------------------------------------------

/// In-memory store for active Bridge sessions.
///
/// Sessions are issued when a game authenticates via `bridge/session/request`
/// and validated on every subsequent Bridge call. Expired sessions are
/// pruned lazily on access.
pub struct BridgeSessionStore {
    sessions: Mutex<HashMap<String, BridgeSession>>,
}

impl BridgeSessionStore {
    pub fn new() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
        }
    }

    /// Issue a new session grant. Returns the session ID and grant payload.
    pub fn issue_session(
        &self,
        identity: String,
        device_id: String,
        game: BridgeGame,
        capabilities: Vec<String>,
    ) -> (String, SessionGrant) {
        let now = now_unix();
        let session_id = Uuid::new_v4().to_string();
        let expires_at = now + SESSION_TTL_SECONDS;

        let session = BridgeSession {
            session_id: session_id.clone(),
            identity: identity.clone(),
            device_id: device_id.clone(),
            game,
            granted_capabilities: capabilities.clone(),
            expires_at_unix: expires_at,
            issued_at_unix: now,
        };

        self.sessions
            .lock()
            .expect("bridge session mutex")
            .insert(session_id.clone(), session);

        let grant = SessionGrant {
            session_id: session_id.clone(),
            identity,
            device_id,
            granted_capabilities: capabilities,
            expires_at_unix: expires_at,
            issued_at_unix: now,
            keep_signature: String::new(),
        };

        (session_id, grant)
    }

    /// Validate a session ID and check that it has the required capability.
    pub fn validate_session(
        &self,
        session_id: &str,
        required_capability: &str,
    ) -> Result<BridgeSession, BridgeError> {
        let sessions = self.sessions.lock().expect("bridge session mutex");
        let session = sessions
            .get(session_id)
            .ok_or(BridgeError::SessionNotFound)?;

        let now = now_unix();
        if session.expires_at_unix < now {
            return Err(BridgeError::SessionExpired);
        }

        if !session
            .granted_capabilities
            .iter()
            .any(|c| c == required_capability)
        {
            return Err(BridgeError::CapabilityDenied(
                required_capability.to_string(),
            ));
        }

        Ok(session.clone())
    }

    /// Remove a session (e.g. on game exit).
    pub fn revoke_session(&self, session_id: &str) {
        self.sessions
            .lock()
            .expect("bridge session mutex")
            .remove(session_id);
    }

    /// Prune all expired sessions.
    pub fn prune_expired(&self) {
        let now = now_unix();
        self.sessions
            .lock()
            .expect("bridge session mutex")
            .retain(|_, s| s.expires_at_unix >= now);
    }

    /// Verify a session request signature against a known device public key.
    pub fn verify_session_request(
        request: &SessionRequest,
        device_public_key_base64: &str,
    ) -> Result<(), BridgeError> {
        let now = now_unix();
        if request.requested_at_unix + FRESHNESS_WINDOW_SECONDS < now
            || request.requested_at_unix > now + FRESHNESS_WINDOW_SECONDS
        {
            return Err(BridgeError::StaleTimestamp);
        }

        let proof = serde_json::json!({
            "identity": request.identity,
            "device_id": request.device_id,
            "device_fingerprint": request.device_fingerprint,
            "requested_at_unix": request.requested_at_unix,
        });

        let proof_bytes = serde_json::to_vec(&proof)
            .map_err(|e| BridgeError::Internal(format!("proof serialization: {e}")))?;

        verify_signature(device_public_key_base64, &proof_bytes, &request.signature)
    }

    /// Verify a session ID is valid (exists and not expired) without
    /// checking a specific capability. Used for read-only lookups.
    pub fn check_session(&self, session_id: &str) -> Result<BridgeSession, BridgeError> {
        let sessions = self.sessions.lock().expect("bridge session mutex");
        let session = sessions
            .get(session_id)
            .ok_or(BridgeError::SessionNotFound)?;

        let now = now_unix();
        if session.expires_at_unix < now {
            return Err(BridgeError::SessionExpired);
        }

        Ok(session.clone())
    }
}

impl Default for BridgeSessionStore {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Crypto helpers
// ---------------------------------------------------------------------------

/// Verify an Ed25519 signature (base64-encoded) against a public key
/// (base64-encoded) and a message.
pub fn verify_signature(
    public_key_base64: &str,
    message: &[u8],
    signature_base64: &str,
) -> Result<(), BridgeError> {
    let pk_bytes = STANDARD
        .decode(public_key_base64)
        .map_err(|_| BridgeError::InvalidSignature)?;
    let pk_array: [u8; 32] = pk_bytes
        .try_into()
        .map_err(|_| BridgeError::InvalidSignature)?;
    let verifying_key =
        VerifyingKey::from_bytes(&pk_array).map_err(|_| BridgeError::InvalidSignature)?;

    let sig_bytes = STANDARD
        .decode(signature_base64)
        .map_err(|_| BridgeError::InvalidSignature)?;
    let signature = Signature::from_slice(&sig_bytes).map_err(|_| BridgeError::InvalidSignature)?;

    use ed25519_dalek::Verifier;
    verifying_key
        .verify(message, &signature)
        .map_err(|_| BridgeError::InvalidSignature)
}

/// Build canonical JSON bytes for signing. Uses serde_json's default
/// serialization which produces deterministic output for the same input.
pub fn canonical_json<T: Serialize>(value: &T) -> Result<Vec<u8>, BridgeError> {
    serde_json::to_vec(value).map_err(|e| BridgeError::Internal(format!("json: {e}")))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_lifecycle() {
        let store = BridgeSessionStore::new();

        let (session_id, grant) = store.issue_session(
            "alice@macksie.com".into(),
            "device-1".into(),
            BridgeGame::Kingdom,
            vec!["portrait.read".into(), "chronicle.publish".into()],
        );

        assert!(!session_id.is_empty());
        assert_eq!(grant.identity, "alice@macksie.com");
        assert_eq!(grant.granted_capabilities.len(), 2);
        assert!(grant.expires_at_unix > grant.issued_at_unix);

        let session = store
            .validate_session(&session_id, "portrait.read")
            .expect("valid session");
        assert_eq!(session.identity, "alice@macksie.com");

        let denied = store.validate_session(&session_id, "vault.save");
        assert!(matches!(denied, Err(BridgeError::CapabilityDenied(_))));

        store.revoke_session(&session_id);
        let gone = store.validate_session(&session_id, "portrait.read");
        assert!(matches!(gone, Err(BridgeError::SessionNotFound)));
    }

    #[test]
    fn prune_expired_sessions() {
        let store = BridgeSessionStore::new();

        let (id1, _) = store.issue_session(
            "a@macksie.com".into(),
            "d1".into(),
            BridgeGame::Kingdom,
            vec!["portrait.read".into()],
        );
        let (id2, _) = store.issue_session(
            "b@macksie.com".into(),
            "d2".into(),
            BridgeGame::Kart,
            vec!["portrait.read".into()],
        );

        // Manually expire session 1.
        {
            let mut sessions = store.sessions.lock().unwrap();
            if let Some(s) = sessions.get_mut(&id1) {
                s.expires_at_unix = 0;
            }
        }

        store.prune_expired();

        assert!(matches!(
            store.check_session(&id1),
            Err(BridgeError::SessionNotFound)
        ));
        assert!(store.check_session(&id2).is_ok());
    }

    #[test]
    fn envelope_serialization_round_trip() {
        let envelope = BridgeEnvelope {
            bridge_version: BRIDGE_VERSION,
            message_type: "bridge/session/request".into(),
            session_id: None,
            game: BridgeGame::Kingdom,
            issued_at_unix: 1719900000,
            payload: SessionRequest {
                identity: "maxwell@macksie.com".into(),
                device_id: "megadesk-4f8a1b".into(),
                device_fingerprint: "sha256:abc123".into(),
                requested_at_unix: 1719900001,
                signature: "AAAA".into(),
            },
        };

        let json = serde_json::to_string(&envelope).expect("serialize");
        let decoded: BridgeEnvelope<SessionRequest> =
            serde_json::from_str(&json).expect("deserialize");

        assert_eq!(decoded.bridge_version, BRIDGE_VERSION);
        assert_eq!(decoded.message_type, "bridge/session/request");
        assert_eq!(decoded.payload.identity, "maxwell@macksie.com");
        assert_eq!(decoded.game, BridgeGame::Kingdom);
    }

    #[test]
    fn bridge_game_serialization() {
        assert_eq!(
            serde_json::to_string(&BridgeGame::Kingdom).unwrap(),
            "\"kingdom\""
        );
        assert_eq!(
            serde_json::to_string(&BridgeGame::Kart).unwrap(),
            "\"kart\""
        );
        assert_eq!(
            serde_json::to_string(&BridgeGame::Forge).unwrap(),
            "\"forge\""
        );
    }
}
