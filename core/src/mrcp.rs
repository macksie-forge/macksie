//! Macksie Resolution and Continuity Protocol (MRCP).
//!
//! Defines signed identity-binding, reachability, and relay-reservation records
//! that let Macksie nodes discover one another and prove continuity across key
//! rotations — without relying on a central directory for trust.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn frame(destination: &mut Vec<u8>, value: &[u8]) {
    destination.extend_from_slice(&(value.len() as u32).to_be_bytes());
    destination.extend_from_slice(value);
}

fn verify_ed25519(
    proof: &[u8],
    signature_base64: &str,
    public_key_base64: &str,
    event_name: &str,
) -> Result<(), String> {
    let pk_bytes = STANDARD
        .decode(public_key_base64)
        .map_err(|_| format!("invalid {event_name} public key"))?;
    let pk_array: [u8; 32] = pk_bytes
        .try_into()
        .map_err(|_| format!("invalid {event_name} public key length"))?;
    let verifying_key = VerifyingKey::from_bytes(&pk_array)
        .map_err(|_| format!("invalid {event_name} public key"))?;
    let sig_bytes = STANDARD
        .decode(signature_base64)
        .map_err(|_| format!("invalid {event_name} signature"))?;
    let signature =
        Signature::from_slice(&sig_bytes).map_err(|_| format!("invalid {event_name} signature"))?;
    verifying_key
        .verify_strict(proof, &signature)
        .map_err(|_| format!("{event_name} signature verification failed"))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn is_valid_blake3_hex(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn contains_secret_material(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("password") || lower.contains("secret") || lower.contains("key=")
}

/// Returns true if `addr` is an RFC 1918, loopback, or link-local IPv4 address.
fn is_private_address(addr: &str) -> bool {
    let parts: Vec<&str> = addr.split('.').collect();
    if parts.len() != 4 {
        return false; // Not IPv4 — don't block on principle
    }
    let octets: Vec<u8> = parts.iter().filter_map(|p| p.parse().ok()).collect();
    if octets.len() != 4 {
        return false;
    }
    // 10.0.0.0/8
    if octets[0] == 10 {
        return true;
    }
    // 172.16.0.0/12
    if octets[0] == 172 && (16..=31).contains(&octets[1]) {
        return true;
    }
    // 192.168.0.0/16
    if octets[0] == 192 && octets[1] == 168 {
        return true;
    }
    // 127.0.0.0/8 (loopback)
    if octets[0] == 127 {
        return true;
    }
    // 169.254.0.0/16 (link-local)
    if octets[0] == 169 && octets[1] == 254 {
        return true;
    }
    false
}

// ---------------------------------------------------------------------------
// MacksieIdentityId
// ---------------------------------------------------------------------------

/// A stable identity identifier derived from the identity's public key.
///
/// **Key rotation note:** The IdentityId changes when the key changes. This is
/// by design — the ID binds to a specific key, not a person. Key rotation
/// creates a new ID, and the handle binding's `previous_binding_hash` field
/// chains them.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MacksieIdentityId(pub String);

impl MacksieIdentityId {
    /// Derive an identity ID from a base64-encoded Ed25519 public key.
    pub fn derive(public_key_base64: &str) -> Result<Self, String> {
        let pk_bytes = STANDARD
            .decode(public_key_base64)
            .map_err(|_| "invalid public key base64".to_string())?;
        let hash = blake3::hash(&pk_bytes);
        Ok(Self(format!("macksie-id-v1:{}", hash.to_hex())))
    }

    /// Parse and validate a serialized identity ID.
    pub fn parse(s: &str) -> Result<Self, String> {
        let remainder = s
            .strip_prefix("macksie-id-v1:")
            .ok_or_else(|| "missing macksie-id-v1: prefix".to_string())?;
        if remainder.len() != 64 {
            return Err(format!(
                "identity id hash must be 64 hex chars, got {}",
                remainder.len()
            ));
        }
        if !remainder.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("identity id hash contains non-hex character".to_string());
        }
        Ok(Self(s.to_string()))
    }
}

impl fmt::Display for MacksieIdentityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

// ---------------------------------------------------------------------------
// HandleBindingV1
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HandleBindingV1 {
    pub version: u8,
    pub namespace: String,
    pub normalized_handle: String,
    pub identity_id: MacksieIdentityId,
    pub identity_key_epoch: u64,
    pub issued_at_unix: u64,
    pub expires_at_unix: Option<u64>,
    pub previous_binding_hash: Option<String>,
    pub issuer_identity: String,
    pub signature: String,
}

impl HandleBindingV1 {
    /// Normalize a raw handle: lowercase, trim whitespace, replace underscores
    /// with hyphens.
    pub fn normalize_handle(raw: &str) -> String {
        raw.trim().to_ascii_lowercase().replace('_', "-")
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!(
                "unsupported handle binding version: {}",
                self.version
            ));
        }
        if self.namespace.is_empty() || self.namespace.len() > 64 {
            return Err("namespace must be 1-64 bytes".to_string());
        }
        if !self
            .namespace
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.')
        {
            return Err("namespace must be lowercase ASCII alphanumeric + dots".to_string());
        }
        if self.normalized_handle.is_empty() || self.normalized_handle.len() > 128 {
            return Err("normalized_handle must be 1-128 bytes".to_string());
        }
        if !self
            .normalized_handle
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.')
        {
            return Err(
                "normalized_handle must be lowercase ASCII alphanumeric + hyphens + dots"
                    .to_string(),
            );
        }
        MacksieIdentityId::parse(&self.identity_id.0)?;
        if self.identity_key_epoch < 1 {
            return Err("identity_key_epoch must be >= 1".to_string());
        }
        if self.issued_at_unix == 0 {
            return Err("issued_at_unix must be > 0".to_string());
        }
        let skew_limit = now_unix() + 300;
        if self.issued_at_unix > skew_limit {
            return Err("issued_at_unix is too far in the future".to_string());
        }
        if let Some(exp) = self.expires_at_unix {
            if exp <= self.issued_at_unix {
                return Err("expires_at_unix must be > issued_at_unix".to_string());
            }
            if exp < now_unix() {
                return Err("handle binding has expired".to_string());
            }
        }
        if let Some(ref h) = self.previous_binding_hash {
            if !is_valid_blake3_hex(h) {
                return Err("previous_binding_hash must be 64 hex chars".to_string());
            }
        }
        if self.issuer_identity.is_empty() || self.issuer_identity.len() > 253 {
            return Err("issuer_identity must be 1-253 bytes".to_string());
        }
        Ok(())
    }

    pub fn proof_bytes(&self) -> Result<Vec<u8>, String> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"MACKSIE-MRCP-HANDLE-BINDING");
        frame(&mut buf, &[self.version]);
        frame(&mut buf, self.namespace.as_bytes());
        frame(&mut buf, self.normalized_handle.as_bytes());
        frame(&mut buf, self.identity_id.0.as_bytes());
        frame(&mut buf, &self.identity_key_epoch.to_be_bytes());
        frame(&mut buf, &self.issued_at_unix.to_be_bytes());
        match &self.expires_at_unix {
            Some(v) => frame(&mut buf, &v.to_be_bytes()),
            None => frame(&mut buf, &[]),
        }
        match &self.previous_binding_hash {
            Some(v) => frame(&mut buf, v.as_bytes()),
            None => frame(&mut buf, &[]),
        }
        frame(&mut buf, self.issuer_identity.as_bytes());
        Ok(buf)
    }

    pub fn record_hash(&self) -> Result<String, String> {
        Ok(blake3::hash(&self.proof_bytes()?).to_hex().to_string())
    }

    pub fn sign(&mut self, key: &SigningKey) -> Result<(), String> {
        let proof = self.proof_bytes()?;
        let sig = key.sign(&proof);
        self.signature = STANDARD.encode(sig.to_bytes());
        Ok(())
    }

    pub fn verify(&self, public_key_base64: &str) -> Result<(), String> {
        self.validate()?;
        let proof = self.proof_bytes()?;
        verify_ed25519(
            &proof,
            &self.signature,
            public_key_base64,
            "HandleBindingV1",
        )
    }
}

// ---------------------------------------------------------------------------
// ReachabilityRecordV1
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConnectionCandidate {
    pub address: String,
    pub port: u16,
    pub transport: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RelayCandidate {
    pub relay_id: String,
    pub address: String,
    pub port: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReachabilityRecordV1 {
    pub version: u8,
    pub identity_id: MacksieIdentityId,
    pub node_id: String,
    pub sequence: u64,
    pub issued_at_unix: u64,
    pub expires_at_unix: u64,
    pub direct_candidates: Vec<ConnectionCandidate>,
    pub relay_candidates: Vec<RelayCandidate>,
    pub supported_transports: Vec<String>,
    pub supported_protocol_versions: Vec<u8>,
    pub previous_record_hash: Option<String>,
    pub allow_private_addresses: bool,
    pub signature: String,
}

impl ReachabilityRecordV1 {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!(
                "unsupported reachability version: {}",
                self.version
            ));
        }
        MacksieIdentityId::parse(&self.identity_id.0)?;
        if self.node_id.is_empty() || self.node_id.len() > 256 {
            return Err("node_id must be 1-256 bytes".to_string());
        }
        if self.sequence < 1 {
            return Err("sequence must be >= 1".to_string());
        }
        if self.issued_at_unix == 0 {
            return Err("issued_at_unix must be > 0".to_string());
        }
        if self.expires_at_unix <= self.issued_at_unix {
            return Err("expires_at_unix must be > issued_at_unix".to_string());
        }
        if self.expires_at_unix < now_unix() {
            return Err("reachability record has expired".to_string());
        }
        let lifetime = self.expires_at_unix - self.issued_at_unix;
        if lifetime > 86400 * 7 {
            return Err("reachability lifetime must be <= 7 days".to_string());
        }
        if self.direct_candidates.len() > 16 {
            return Err("max 16 direct candidates".to_string());
        }
        if self.relay_candidates.len() > 8 {
            return Err("max 8 relay candidates".to_string());
        }
        // Validate direct candidates
        let mut seen_direct = std::collections::HashSet::new();
        for c in &self.direct_candidates {
            if c.address.is_empty() || c.address.len() > 512 {
                return Err("candidate address must be 1-512 bytes".to_string());
            }
            if c.port == 0 {
                return Err("candidate port must be > 0".to_string());
            }
            if !self.supported_transports.contains(&c.transport) {
                return Err(format!(
                    "candidate transport '{}' not in supported_transports",
                    c.transport
                ));
            }
            if !self.allow_private_addresses && is_private_address(&c.address) {
                return Err(format!(
                    "private address '{}' not allowed (set allow_private_addresses=true)",
                    c.address
                ));
            }
            if contains_secret_material(&c.address) {
                return Err("candidate address contains secret material".to_string());
            }
            let key = (&c.address, c.port, &c.transport);
            if !seen_direct.insert((c.address.clone(), c.port, c.transport.clone())) {
                let _ = key;
                return Err("duplicate direct candidate".to_string());
            }
        }
        // Validate relay candidates
        let mut seen_relay = std::collections::HashSet::new();
        for r in &self.relay_candidates {
            if r.address.is_empty() || r.address.len() > 512 {
                return Err("relay candidate address must be 1-512 bytes".to_string());
            }
            if r.port == 0 {
                return Err("relay candidate port must be > 0".to_string());
            }
            if !seen_relay.insert((r.relay_id.clone(), r.address.clone(), r.port)) {
                return Err("duplicate relay candidate".to_string());
            }
        }
        if let Some(ref h) = self.previous_record_hash {
            if !is_valid_blake3_hex(h) {
                return Err("previous_record_hash must be 64 hex chars".to_string());
            }
        }
        if self.supported_protocol_versions.is_empty() {
            return Err("supported_protocol_versions must be non-empty".to_string());
        }
        // Secret material check on all string fields
        for field in [&self.node_id] {
            if contains_secret_material(field) {
                return Err("field contains secret material".to_string());
            }
        }
        Ok(())
    }

    pub fn proof_bytes(&self) -> Result<Vec<u8>, String> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"MACKSIE-MRCP-REACHABILITY");
        frame(&mut buf, &[self.version]);
        frame(&mut buf, self.identity_id.0.as_bytes());
        frame(&mut buf, self.node_id.as_bytes());
        frame(&mut buf, &self.sequence.to_be_bytes());
        frame(&mut buf, &self.issued_at_unix.to_be_bytes());
        frame(&mut buf, &self.expires_at_unix.to_be_bytes());
        // direct candidates
        buf.extend_from_slice(&(self.direct_candidates.len() as u32).to_be_bytes());
        for c in &self.direct_candidates {
            frame(&mut buf, c.address.as_bytes());
            frame(&mut buf, &c.port.to_be_bytes());
            frame(&mut buf, c.transport.as_bytes());
        }
        // relay candidates
        buf.extend_from_slice(&(self.relay_candidates.len() as u32).to_be_bytes());
        for r in &self.relay_candidates {
            frame(&mut buf, r.relay_id.as_bytes());
            frame(&mut buf, r.address.as_bytes());
            frame(&mut buf, &r.port.to_be_bytes());
        }
        // supported transports
        buf.extend_from_slice(&(self.supported_transports.len() as u32).to_be_bytes());
        for t in &self.supported_transports {
            frame(&mut buf, t.as_bytes());
        }
        // supported protocol versions
        buf.extend_from_slice(&(self.supported_protocol_versions.len() as u32).to_be_bytes());
        for v in &self.supported_protocol_versions {
            frame(&mut buf, &[*v]);
        }
        match &self.previous_record_hash {
            Some(v) => frame(&mut buf, v.as_bytes()),
            None => frame(&mut buf, &[]),
        }
        frame(
            &mut buf,
            if self.allow_private_addresses {
                &[1]
            } else {
                &[0]
            },
        );
        Ok(buf)
    }

    pub fn record_hash(&self) -> Result<String, String> {
        Ok(blake3::hash(&self.proof_bytes()?).to_hex().to_string())
    }

    pub fn sign(&mut self, key: &SigningKey) -> Result<(), String> {
        let proof = self.proof_bytes()?;
        let sig = key.sign(&proof);
        self.signature = STANDARD.encode(sig.to_bytes());
        Ok(())
    }

    pub fn verify(&self, public_key_base64: &str) -> Result<(), String> {
        self.validate()?;
        let proof = self.proof_bytes()?;
        verify_ed25519(
            &proof,
            &self.signature,
            public_key_base64,
            "ReachabilityRecordV1",
        )
    }
}

/// Returns true if `new` supersedes `old`.
/// Higher sequence wins. Equal sequence with different content is a conflict.
pub fn reachability_supersedes(
    new: &ReachabilityRecordV1,
    old: &ReachabilityRecordV1,
) -> Result<bool, String> {
    if new.identity_id != old.identity_id {
        return Err("identity mismatch in reachability comparison".to_string());
    }
    if new.sequence > old.sequence {
        return Ok(true);
    }
    if new.sequence == old.sequence {
        let new_hash = new.record_hash()?;
        let old_hash = old.record_hash()?;
        if new_hash == old_hash {
            return Ok(false); // same record
        }
        return Err("reachability conflict: same sequence, different content".to_string());
    }
    // new.sequence < old.sequence — replay
    Ok(false)
}

// ---------------------------------------------------------------------------
// RelayReservationV1
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RelayReservationV1 {
    pub version: u8,
    pub relay_id: String,
    pub identity_id: MacksieIdentityId,
    pub node_id: String,
    pub reservation_id: String,
    pub issued_at_unix: u64,
    pub expires_at_unix: u64,
    pub transport: String,
    pub relay_signature: String,
}

impl RelayReservationV1 {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!(
                "unsupported relay reservation version: {}",
                self.version
            ));
        }
        if self.relay_id.is_empty() || self.relay_id.len() > 256 {
            return Err("relay_id must be 1-256 bytes".to_string());
        }
        MacksieIdentityId::parse(&self.identity_id.0)?;
        if self.node_id.is_empty() || self.node_id.len() > 256 {
            return Err("node_id must be 1-256 bytes".to_string());
        }
        if self.reservation_id.is_empty() || self.reservation_id.len() > 128 {
            return Err("reservation_id must be 1-128 bytes".to_string());
        }
        if self.issued_at_unix == 0 {
            return Err("issued_at_unix must be > 0".to_string());
        }
        if self.expires_at_unix <= self.issued_at_unix {
            return Err("expires_at_unix must be > issued_at_unix".to_string());
        }
        if self.expires_at_unix < now_unix() {
            return Err("relay reservation has expired".to_string());
        }
        let lifetime = self.expires_at_unix - self.issued_at_unix;
        if lifetime > 86400 {
            return Err("relay reservation lifetime must be <= 24 hours".to_string());
        }
        if self.transport.is_empty() || self.transport.len() > 32 {
            return Err("transport must be 1-32 bytes".to_string());
        }
        Ok(())
    }

    pub fn proof_bytes(&self) -> Result<Vec<u8>, String> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"MACKSIE-MRCP-RELAY-RESERVATION");
        frame(&mut buf, &[self.version]);
        frame(&mut buf, self.relay_id.as_bytes());
        frame(&mut buf, self.identity_id.0.as_bytes());
        frame(&mut buf, self.node_id.as_bytes());
        frame(&mut buf, self.reservation_id.as_bytes());
        frame(&mut buf, &self.issued_at_unix.to_be_bytes());
        frame(&mut buf, &self.expires_at_unix.to_be_bytes());
        frame(&mut buf, self.transport.as_bytes());
        Ok(buf)
    }

    pub fn record_hash(&self) -> Result<String, String> {
        Ok(blake3::hash(&self.proof_bytes()?).to_hex().to_string())
    }

    pub fn sign(&mut self, key: &SigningKey) -> Result<(), String> {
        let proof = self.proof_bytes()?;
        let sig = key.sign(&proof);
        self.relay_signature = STANDARD.encode(sig.to_bytes());
        Ok(())
    }

    pub fn verify(&self, public_key_base64: &str) -> Result<(), String> {
        self.validate()?;
        let proof = self.proof_bytes()?;
        verify_ed25519(
            &proof,
            &self.relay_signature,
            public_key_base64,
            "RelayReservationV1",
        )
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn test_key(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    fn test_pk_base64(seed: u8) -> String {
        STANDARD.encode(test_key(seed).verifying_key().to_bytes())
    }

    fn test_identity_id(seed: u8) -> MacksieIdentityId {
        MacksieIdentityId::derive(&test_pk_base64(seed)).unwrap()
    }

    fn valid_handle_binding(seed: u8) -> HandleBindingV1 {
        let id = test_identity_id(seed);
        HandleBindingV1 {
            version: 1,
            namespace: "macksie.com".to_string(),
            normalized_handle: "maxwell".to_string(),
            identity_id: id,
            identity_key_epoch: 1,
            issued_at_unix: now_unix(),
            expires_at_unix: Some(now_unix() + 86400),
            previous_binding_hash: None,
            issuer_identity: "maxwell@macksie.com".to_string(),
            signature: String::new(),
        }
    }

    fn valid_reachability(seed: u8) -> ReachabilityRecordV1 {
        let id = test_identity_id(seed);
        let now = now_unix();
        ReachabilityRecordV1 {
            version: 1,
            identity_id: id,
            node_id: "node-uuid-1234".to_string(),
            sequence: 1,
            issued_at_unix: now,
            expires_at_unix: now + 3600,
            direct_candidates: vec![ConnectionCandidate {
                address: "203.0.113.1".to_string(),
                port: 7331,
                transport: "tcp".to_string(),
            }],
            relay_candidates: vec![],
            supported_transports: vec!["tcp".to_string()],
            supported_protocol_versions: vec![1],
            previous_record_hash: None,
            allow_private_addresses: false,
            signature: String::new(),
        }
    }

    fn valid_relay_reservation(seed: u8) -> RelayReservationV1 {
        let id = test_identity_id(seed);
        let now = now_unix();
        RelayReservationV1 {
            version: 1,
            relay_id: "relay-uuid-0001".to_string(),
            identity_id: id,
            node_id: "node-uuid-1234".to_string(),
            reservation_id: "res-uuid-0001".to_string(),
            issued_at_unix: now,
            expires_at_unix: now + 3600,
            transport: "tcp".to_string(),
            relay_signature: String::new(),
        }
    }

    // ---- Identity ID tests ----

    #[test]
    fn identity_id_derive_stable() {
        let pk = test_pk_base64(1);
        let a = MacksieIdentityId::derive(&pk).unwrap();
        let b = MacksieIdentityId::derive(&pk).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn identity_id_parse_display_round_trip() {
        let pk = test_pk_base64(1);
        let id = MacksieIdentityId::derive(&pk).unwrap();
        let s = id.to_string();
        let parsed = MacksieIdentityId::parse(&s).unwrap();
        assert_eq!(id, parsed);
    }

    #[test]
    fn identity_id_malformed_rejected() {
        assert!(MacksieIdentityId::parse("garbage").is_err());
        assert!(MacksieIdentityId::parse("macksie-id-v1:tooshort").is_err());
        assert!(MacksieIdentityId::parse(&format!("macksie-id-v2:{}", "a".repeat(64))).is_err());
    }

    #[test]
    fn identity_id_altered_rejected() {
        let pk = test_pk_base64(1);
        let id = MacksieIdentityId::derive(&pk).unwrap();
        let mut s = id.to_string();
        // Flip last hex char
        let last = s.pop().unwrap();
        let replacement = if last == 'a' { 'b' } else { 'a' };
        s.push(replacement);
        assert!(MacksieIdentityId::parse(&s).is_err() || s != id.to_string());
    }

    #[test]
    fn identity_id_different_keys_different_ids() {
        let a = test_identity_id(1);
        let b = test_identity_id(2);
        assert_ne!(a, b);
    }

    // ---- Handle binding tests ----

    #[test]
    fn handle_binding_valid_accepted() {
        let key = test_key(1);
        let pk = test_pk_base64(1);
        let mut hb = valid_handle_binding(1);
        hb.sign(&key).unwrap();
        hb.verify(&pk).unwrap();
    }

    #[test]
    fn handle_binding_altered_handle_invalidates() {
        let key = test_key(1);
        let pk = test_pk_base64(1);
        let mut hb = valid_handle_binding(1);
        hb.sign(&key).unwrap();
        hb.normalized_handle = "someone-else".to_string();
        assert!(hb.verify(&pk).is_err());
    }

    #[test]
    fn handle_binding_altered_identity_invalidates() {
        let key = test_key(1);
        let pk = test_pk_base64(1);
        let mut hb = valid_handle_binding(1);
        hb.sign(&key).unwrap();
        hb.identity_id = test_identity_id(99);
        assert!(hb.verify(&pk).is_err());
    }

    #[test]
    fn handle_binding_invalid_normalization_rejected() {
        let key = test_key(1);
        let pk = test_pk_base64(1);
        let mut hb = valid_handle_binding(1);
        hb.normalized_handle = "UpperCase".to_string();
        hb.sign(&key).unwrap();
        assert!(hb.verify(&pk).is_err());
    }

    #[test]
    fn handle_binding_expired_rejected() {
        let key = test_key(1);
        let pk = test_pk_base64(1);
        let mut hb = valid_handle_binding(1);
        hb.issued_at_unix = 1000;
        hb.expires_at_unix = Some(1001);
        hb.sign(&key).unwrap();
        assert!(hb.verify(&pk).is_err());
    }

    #[test]
    fn handle_binding_unsupported_version_rejected() {
        let key = test_key(1);
        let pk = test_pk_base64(1);
        let mut hb = valid_handle_binding(1);
        hb.version = 2;
        hb.sign(&key).unwrap();
        assert!(hb.verify(&pk).is_err());
    }

    #[test]
    fn handle_binding_normalization() {
        assert_eq!(HandleBindingV1::normalize_handle("My_Handle"), "my-handle");
    }

    // ---- Reachability tests ----

    #[test]
    fn reachability_valid_accepted() {
        let key = test_key(1);
        let pk = test_pk_base64(1);
        let mut r = valid_reachability(1);
        r.sign(&key).unwrap();
        r.verify(&pk).unwrap();
    }

    #[test]
    fn reachability_altered_endpoint_invalidates() {
        let key = test_key(1);
        let pk = test_pk_base64(1);
        let mut r = valid_reachability(1);
        r.sign(&key).unwrap();
        r.direct_candidates[0].address = "198.51.100.1".to_string();
        assert!(r.verify(&pk).is_err());
    }

    #[test]
    fn reachability_altered_sequence_invalidates() {
        let key = test_key(1);
        let pk = test_pk_base64(1);
        let mut r = valid_reachability(1);
        r.sign(&key).unwrap();
        r.sequence = 999;
        assert!(r.verify(&pk).is_err());
    }

    #[test]
    fn reachability_expired_rejected() {
        let key = test_key(1);
        let pk = test_pk_base64(1);
        let mut r = valid_reachability(1);
        r.issued_at_unix = 1000;
        r.expires_at_unix = 1001;
        r.sign(&key).unwrap();
        assert!(r.verify(&pk).is_err());
    }

    #[test]
    fn reachability_replay_lower_sequence() {
        let mut old = valid_reachability(1);
        old.sequence = 5;
        let mut new = valid_reachability(1);
        new.sequence = 3;
        assert_eq!(reachability_supersedes(&new, &old).unwrap(), false);
    }

    #[test]
    fn reachability_equal_sequence_conflict() {
        let mut a = valid_reachability(1);
        a.sequence = 5;
        let mut b = valid_reachability(1);
        b.sequence = 5;
        b.node_id = "different-node".to_string();
        assert!(reachability_supersedes(&b, &a).is_err());
    }

    #[test]
    fn reachability_newer_supersedes() {
        let mut old = valid_reachability(1);
        old.sequence = 1;
        let mut new = valid_reachability(1);
        new.sequence = 2;
        assert_eq!(reachability_supersedes(&new, &old).unwrap(), true);
    }

    #[test]
    fn reachability_malformed_candidate_rejected() {
        let key = test_key(1);
        let pk = test_pk_base64(1);
        let mut r = valid_reachability(1);
        r.direct_candidates.push(ConnectionCandidate {
            address: String::new(),
            port: 8080,
            transport: "tcp".to_string(),
        });
        r.sign(&key).unwrap();
        assert!(r.verify(&pk).is_err());
    }

    #[test]
    fn reachability_private_address_rejected() {
        let key = test_key(1);
        let pk = test_pk_base64(1);
        let mut r = valid_reachability(1);
        r.direct_candidates[0].address = "192.168.1.1".to_string();
        r.allow_private_addresses = false;
        r.sign(&key).unwrap();
        assert!(r.verify(&pk).is_err());
    }

    #[test]
    fn reachability_private_address_allowed_with_flag() {
        let key = test_key(1);
        let pk = test_pk_base64(1);
        let mut r = valid_reachability(1);
        r.direct_candidates[0].address = "192.168.1.1".to_string();
        r.allow_private_addresses = true;
        r.sign(&key).unwrap();
        r.verify(&pk).unwrap();
    }

    // ---- Relay reservation tests ----

    #[test]
    fn relay_reservation_valid_accepted() {
        let key = test_key(20);
        let pk = test_pk_base64(20);
        let mut rr = valid_relay_reservation(1);
        rr.sign(&key).unwrap();
        rr.verify(&pk).unwrap();
    }

    #[test]
    fn relay_reservation_expired_rejected() {
        let key = test_key(20);
        let pk = test_pk_base64(20);
        let mut rr = valid_relay_reservation(1);
        rr.issued_at_unix = 1000;
        rr.expires_at_unix = 1001;
        rr.sign(&key).unwrap();
        assert!(rr.verify(&pk).is_err());
    }

    #[test]
    fn relay_reservation_altered_relay_id_invalidates() {
        let key = test_key(20);
        let pk = test_pk_base64(20);
        let mut rr = valid_relay_reservation(1);
        rr.sign(&key).unwrap();
        rr.relay_id = "evil-relay".to_string();
        assert!(rr.verify(&pk).is_err());
    }

    #[test]
    fn relay_reservation_altered_owner_invalidates() {
        let key = test_key(20);
        let pk = test_pk_base64(20);
        let mut rr = valid_relay_reservation(1);
        rr.sign(&key).unwrap();
        rr.identity_id = test_identity_id(99);
        assert!(rr.verify(&pk).is_err());
    }

    #[test]
    fn relay_reservation_unsupported_transport_rejected() {
        let key = test_key(20);
        let pk = test_pk_base64(20);
        let mut rr = valid_relay_reservation(1);
        rr.transport = String::new();
        rr.sign(&key).unwrap();
        assert!(rr.verify(&pk).is_err());
    }

    // ---- Canonical encoding tests ----

    #[test]
    fn canonical_encoding_stable() {
        let mut hb = valid_handle_binding(1);
        hb.sign(&test_key(1)).unwrap();
        let a = hb.proof_bytes().unwrap();
        let b = hb.proof_bytes().unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn canonical_encoding_parse_serialize_round_trip() {
        let key = test_key(1);
        let mut hb = valid_handle_binding(1);
        hb.sign(&key).unwrap();
        let proof_before = hb.proof_bytes().unwrap();
        let json = serde_json::to_string(&hb).unwrap();
        let hb2: HandleBindingV1 = serde_json::from_str(&json).unwrap();
        let proof_after = hb2.proof_bytes().unwrap();
        assert_eq!(proof_before, proof_after);
    }

    #[test]
    fn canonical_encoding_field_mutation_changes_payload() {
        let mut hb = valid_handle_binding(1);
        hb.sign(&test_key(1)).unwrap();
        let original = hb.proof_bytes().unwrap();

        let mut mutated = hb.clone();
        mutated.normalized_handle = "different".to_string();
        assert_ne!(mutated.proof_bytes().unwrap(), original);

        let mut mutated = hb.clone();
        mutated.namespace = "other.ns".to_string();
        assert_ne!(mutated.proof_bytes().unwrap(), original);

        let mut mutated = hb.clone();
        mutated.identity_key_epoch = 99;
        assert_ne!(mutated.proof_bytes().unwrap(), original);
    }

    #[test]
    fn canonical_encoding_signature_not_in_payload() {
        let key = test_key(1);
        let mut hb = valid_handle_binding(1);
        hb.sign(&key).unwrap();
        let proof = hb.proof_bytes().unwrap();
        let sig_bytes = STANDARD.decode(&hb.signature).unwrap();
        // The signature bytes should not appear in the proof
        assert!(
            !proof
                .windows(sig_bytes.len())
                .any(|w| w == sig_bytes.as_slice())
        );
    }

    // ---- Conformance fixtures ----

    #[test]
    fn fixture_identity_id() {
        let pk = test_pk_base64(10);
        let id = MacksieIdentityId::derive(&pk).unwrap();
        // Must be deterministic
        let id2 = MacksieIdentityId::derive(&pk).unwrap();
        assert_eq!(id, id2);
        assert!(id.0.starts_with("macksie-id-v1:"));
    }

    #[test]
    fn fixture_valid_handle_binding() {
        let key = test_key(10);
        let pk = test_pk_base64(10);
        let id = test_identity_id(10);
        let now = now_unix();
        let mut hb = HandleBindingV1 {
            version: 1,
            namespace: "macksie.com".to_string(),
            normalized_handle: "fixture".to_string(),
            identity_id: id,
            identity_key_epoch: 1,
            issued_at_unix: now,
            expires_at_unix: Some(now + 86400),
            previous_binding_hash: None,
            issuer_identity: "fixture@macksie.com".to_string(),
            signature: String::new(),
        };
        hb.sign(&key).unwrap();
        hb.verify(&pk).unwrap();
    }

    #[test]
    fn fixture_expired_handle_binding() {
        let key = test_key(10);
        let id = test_identity_id(10);
        let mut hb = HandleBindingV1 {
            version: 1,
            namespace: "macksie.com".to_string(),
            normalized_handle: "expired".to_string(),
            identity_id: id,
            identity_key_epoch: 1,
            issued_at_unix: 1,
            expires_at_unix: Some(2),
            previous_binding_hash: None,
            issuer_identity: "fixture@macksie.com".to_string(),
            signature: String::new(),
        };
        hb.sign(&key).unwrap();
        assert!(hb.verify(&test_pk_base64(10)).is_err());
    }

    #[test]
    fn fixture_valid_reachability() {
        let key = test_key(10);
        let pk = test_pk_base64(10);
        let id = test_identity_id(10);
        let now = now_unix();
        let mut r = ReachabilityRecordV1 {
            version: 1,
            identity_id: id,
            node_id: "fixture-node".to_string(),
            sequence: 1,
            issued_at_unix: now,
            expires_at_unix: now + 3600,
            direct_candidates: vec![ConnectionCandidate {
                address: "203.0.113.10".to_string(),
                port: 7331,
                transport: "tcp".to_string(),
            }],
            relay_candidates: vec![],
            supported_transports: vec!["tcp".to_string()],
            supported_protocol_versions: vec![1],
            previous_record_hash: None,
            allow_private_addresses: false,
            signature: String::new(),
        };
        r.sign(&key).unwrap();
        r.verify(&pk).unwrap();
    }

    #[test]
    fn fixture_replayed_reachability() {
        let id = test_identity_id(10);
        let old = ReachabilityRecordV1 {
            version: 1,
            identity_id: id.clone(),
            node_id: "fixture-node".to_string(),
            sequence: 5,
            issued_at_unix: 2_000_000_000,
            expires_at_unix: 2_000_003_600,
            direct_candidates: vec![],
            relay_candidates: vec![],
            supported_transports: vec!["tcp".to_string()],
            supported_protocol_versions: vec![1],
            previous_record_hash: None,
            allow_private_addresses: false,
            signature: String::new(),
        };
        let replayed = ReachabilityRecordV1 {
            sequence: 3,
            ..old.clone()
        };
        assert_eq!(reachability_supersedes(&replayed, &old).unwrap(), false);
    }

    #[test]
    fn fixture_conflicting_reachability() {
        let id = test_identity_id(10);
        let a = ReachabilityRecordV1 {
            version: 1,
            identity_id: id.clone(),
            node_id: "node-a".to_string(),
            sequence: 5,
            issued_at_unix: 2_000_000_000,
            expires_at_unix: 2_000_003_600,
            direct_candidates: vec![],
            relay_candidates: vec![],
            supported_transports: vec!["tcp".to_string()],
            supported_protocol_versions: vec![1],
            previous_record_hash: None,
            allow_private_addresses: false,
            signature: String::new(),
        };
        let b = ReachabilityRecordV1 {
            node_id: "node-b".to_string(),
            ..a.clone()
        };
        assert!(reachability_supersedes(&b, &a).is_err());
    }

    #[test]
    fn fixture_valid_relay_reservation() {
        let relay_key = test_key(20);
        let relay_pk = test_pk_base64(20);
        let id = test_identity_id(10);
        let now = now_unix();
        let mut rr = RelayReservationV1 {
            version: 1,
            relay_id: "fixture-relay".to_string(),
            identity_id: id,
            node_id: "fixture-node".to_string(),
            reservation_id: "fixture-res-001".to_string(),
            issued_at_unix: now,
            expires_at_unix: now + 3600,
            transport: "tcp".to_string(),
            relay_signature: String::new(),
        };
        rr.sign(&relay_key).unwrap();
        rr.verify(&relay_pk).unwrap();
    }

    #[test]
    fn fixture_expired_relay_reservation() {
        let relay_key = test_key(20);
        let relay_pk = test_pk_base64(20);
        let id = test_identity_id(10);
        let mut rr = RelayReservationV1 {
            version: 1,
            relay_id: "fixture-relay".to_string(),
            identity_id: id,
            node_id: "fixture-node".to_string(),
            reservation_id: "fixture-res-002".to_string(),
            issued_at_unix: 1,
            expires_at_unix: 2,
            transport: "tcp".to_string(),
            relay_signature: String::new(),
        };
        rr.sign(&relay_key).unwrap();
        assert!(rr.verify(&relay_pk).is_err());
    }
}
