//! MRCP Resolver — persistent local cache of verified MRCP records.
//!
//! Stores handle bindings, reachability records, and relay reservations,
//! providing handle resolution, reachability lookup, and record management.
//! State is held in a `Mutex` and persisted to `mrcp-cache.json` on every
//! write.

use crate::{
    error::AppResult,
    mrcp::{
        HandleBindingV1, MacksieIdentityId, ReachabilityRecordV1, RelayReservationV1,
        reachability_supersedes,
    },
    paths::{state_dir, write_private_file},
};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn normalize_handle(handle: &str) -> String {
    handle.trim().to_lowercase().replace('_', "-")
}

// ---------------------------------------------------------------------------
// Cache
// ---------------------------------------------------------------------------

#[derive(Clone, Default, Deserialize, Serialize)]
struct MrcpCache {
    #[serde(default)]
    handle_bindings: Vec<HandleBindingV1>,
    #[serde(default)]
    reachability_records: Vec<ReachabilityRecordV1>,
    #[serde(default)]
    relay_reservations: Vec<RelayReservationV1>,
}

// ---------------------------------------------------------------------------
// Resolver
// ---------------------------------------------------------------------------

pub struct MrcpResolver {
    path: PathBuf,
    state: Mutex<MrcpCache>,
}

pub fn load_mrcp_resolver(base_dir: Option<&Path>) -> AppResult<MrcpResolver> {
    MrcpResolver::load_from_path(state_dir(base_dir)?.join("mrcp-cache.json"))
}

impl MrcpResolver {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let state = if path.exists() {
            serde_json::from_str(
                &std::fs::read_to_string(&path)
                    .map_err(|e| format!("Could not read {}: {e}", path.display()))?,
            )
            .map_err(|e| format!("Invalid MRCP cache {}: {e}", path.display()))?
        } else {
            MrcpCache::default()
        };
        Ok(Self {
            path,
            state: Mutex::new(state),
        })
    }

    // -- Handle bindings --------------------------------------------------

    /// Verify and store a handle binding. Replaces an existing binding for the
    /// same namespace + normalized_handle only if the new one has a later
    /// `issued_at_unix`.
    pub fn store_handle_binding(
        &self,
        binding: HandleBindingV1,
        public_key_base64: &str,
    ) -> AppResult<()> {
        binding
            .verify(public_key_base64)
            .map_err(|e| format!("handle binding verification failed: {e}"))?;

        let mut state = self.lock()?;
        let ns = &binding.namespace;
        let nh = &binding.normalized_handle;

        if let Some(existing) = state
            .handle_bindings
            .iter_mut()
            .find(|b| b.namespace == *ns && b.normalized_handle == *nh)
        {
            if binding.issued_at_unix > existing.issued_at_unix {
                *existing = binding;
            }
            // else: older or equal — keep existing
        } else {
            state.handle_bindings.push(binding);
        }
        self.persist(&state)?;
        Ok(())
    }

    /// Resolve a handle to an identity. Returns `None` if no binding found or
    /// if the binding has expired.
    pub fn resolve_handle(
        &self,
        namespace: &str,
        handle: &str,
    ) -> AppResult<Option<MacksieIdentityId>> {
        let state = self.lock()?;
        let nh = normalize_handle(handle);
        let now = now_unix();

        for b in &state.handle_bindings {
            if b.namespace == namespace && b.normalized_handle == nh {
                if let Some(exp) = b.expires_at_unix {
                    if exp <= now {
                        return Ok(None);
                    }
                }
                return Ok(Some(b.identity_id.clone()));
            }
        }
        Ok(None)
    }

    /// Return all bindings for this handle, ordered by `issued_at_unix`
    /// ascending (key-rotation chain).
    pub fn resolve_handle_chain(
        &self,
        namespace: &str,
        handle: &str,
    ) -> AppResult<Vec<HandleBindingV1>> {
        let state = self.lock()?;
        let nh = normalize_handle(handle);

        let mut chain: Vec<HandleBindingV1> = state
            .handle_bindings
            .iter()
            .filter(|b| b.namespace == namespace && b.normalized_handle == nh)
            .cloned()
            .collect();
        chain.sort_by_key(|b| b.issued_at_unix);
        Ok(chain)
    }

    /// List all stored handle bindings.
    pub fn list_handle_bindings(&self) -> AppResult<Vec<HandleBindingV1>> {
        Ok(self.lock()?.handle_bindings.clone())
    }

    // -- Reachability -----------------------------------------------------

    /// Verify and store a reachability record. Returns `Ok(true)` if stored,
    /// `Ok(false)` if the record is a replay (lower or equal sequence with same
    /// hash), or `Err` on conflict (same sequence, different content).
    pub fn store_reachability(
        &self,
        record: ReachabilityRecordV1,
        public_key_base64: &str,
    ) -> AppResult<bool> {
        record
            .verify(public_key_base64)
            .map_err(|e| format!("reachability verification failed: {e}"))?;

        let mut state = self.lock()?;
        let id = &record.identity_id;
        let nid = &record.node_id;

        if let Some(pos) = state
            .reachability_records
            .iter()
            .position(|r| r.identity_id == *id && r.node_id == *nid)
        {
            let existing = &state.reachability_records[pos];
            match reachability_supersedes(&record, existing) {
                Ok(true) => {
                    state.reachability_records[pos] = record;
                    self.persist(&state)?;
                    Ok(true)
                }
                Ok(false) => Ok(false), // replay or identical
                Err(e) => Err(e),       // conflict
            }
        } else {
            state.reachability_records.push(record);
            self.persist(&state)?;
            Ok(true)
        }
    }

    /// Return all non-expired reachability records for an identity.
    pub fn resolve_reachability(
        &self,
        identity_id: &MacksieIdentityId,
    ) -> AppResult<Vec<ReachabilityRecordV1>> {
        let state = self.lock()?;
        let now = now_unix();
        Ok(state
            .reachability_records
            .iter()
            .filter(|r| r.identity_id == *identity_id && r.expires_at_unix > now)
            .cloned()
            .collect())
    }

    /// List all stored reachability records (including expired).
    pub fn list_reachability(&self) -> AppResult<Vec<ReachabilityRecordV1>> {
        Ok(self.lock()?.reachability_records.clone())
    }

    // -- Relay reservations -----------------------------------------------

    /// Verify and store a relay reservation. Replaces an existing reservation
    /// with the same `reservation_id` only if the new one has a later
    /// `issued_at_unix`.
    pub fn store_relay_reservation(
        &self,
        reservation: RelayReservationV1,
        public_key_base64: &str,
    ) -> AppResult<()> {
        reservation
            .verify(public_key_base64)
            .map_err(|e| format!("relay reservation verification failed: {e}"))?;

        let mut state = self.lock()?;
        let rid = &reservation.reservation_id;

        if let Some(existing) = state
            .relay_reservations
            .iter_mut()
            .find(|r| r.reservation_id == *rid)
        {
            if reservation.issued_at_unix > existing.issued_at_unix {
                *existing = reservation;
            }
        } else {
            state.relay_reservations.push(reservation);
        }
        self.persist(&state)?;
        Ok(())
    }

    /// List all stored relay reservations.
    pub fn list_relay_reservations(&self) -> AppResult<Vec<RelayReservationV1>> {
        Ok(self.lock()?.relay_reservations.clone())
    }

    // -- Maintenance ------------------------------------------------------

    /// Remove all expired records. Returns count of purged records. Persists
    /// only if something was actually removed.
    pub fn purge_expired(&self) -> AppResult<usize> {
        let mut state = self.lock()?;
        let now = now_unix();
        let before = state.handle_bindings.len()
            + state.reachability_records.len()
            + state.relay_reservations.len();

        state
            .handle_bindings
            .retain(|b| b.expires_at_unix.map_or(true, |exp| exp > now));
        state
            .reachability_records
            .retain(|r| r.expires_at_unix > now);
        state.relay_reservations.retain(|r| r.expires_at_unix > now);

        let after = state.handle_bindings.len()
            + state.reachability_records.len()
            + state.relay_reservations.len();
        let purged = before - after;

        if purged > 0 {
            self.persist(&state)?;
        }
        Ok(purged)
    }

    // -- internals --------------------------------------------------------

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, MrcpCache>> {
        self.state
            .lock()
            .map_err(|_| "MRCP resolver lock failed".to_string())
    }

    fn persist(&self, state: &MrcpCache) -> AppResult<()> {
        write_private_file(
            &self.path,
            format!(
                "{}\n",
                serde_json::to_string_pretty(state).unwrap_or_default()
            ),
        )
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mrcp::ConnectionCandidate;
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use ed25519_dalek::SigningKey;

    // -- helpers ----------------------------------------------------------

    fn test_key() -> SigningKey {
        SigningKey::from_bytes(&[10; 32])
    }

    fn test_public_key() -> String {
        STANDARD.encode(test_key().verifying_key().to_bytes())
    }

    fn test_identity_id() -> MacksieIdentityId {
        MacksieIdentityId::derive(&test_public_key()).unwrap()
    }

    fn test_handle_binding(
        ns: &str,
        handle: &str,
        issued_at: u64,
        expires_at: Option<u64>,
        epoch: u64,
    ) -> HandleBindingV1 {
        let mut b = HandleBindingV1 {
            version: 1,
            namespace: ns.to_string(),
            normalized_handle: HandleBindingV1::normalize_handle(handle),
            identity_id: test_identity_id(),
            identity_key_epoch: epoch,
            issued_at_unix: issued_at,
            expires_at_unix: expires_at,
            previous_binding_hash: None,
            issuer_identity: "test-issuer@macksie.com".to_string(),
            signature: String::new(),
        };
        b.sign(&test_key()).unwrap();
        b
    }

    fn test_reachability(
        node_id: &str,
        seq: u64,
        issued_at: u64,
        expires_at: u64,
    ) -> ReachabilityRecordV1 {
        let mut r = ReachabilityRecordV1 {
            version: 1,
            identity_id: test_identity_id(),
            node_id: node_id.to_string(),
            sequence: seq,
            issued_at_unix: issued_at,
            expires_at_unix: expires_at,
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
        };
        r.sign(&test_key()).unwrap();
        r
    }

    fn test_relay_reservation(
        reservation_id: &str,
        issued_at: u64,
        expires_at: u64,
    ) -> RelayReservationV1 {
        let mut r = RelayReservationV1 {
            version: 1,
            relay_id: "relay-uuid-0001".to_string(),
            identity_id: test_identity_id(),
            node_id: "node-uuid-0001".to_string(),
            reservation_id: reservation_id.to_string(),
            issued_at_unix: issued_at,
            expires_at_unix: expires_at,
            transport: "tcp".to_string(),
            relay_signature: String::new(),
        };
        r.sign(&test_key()).unwrap();
        r
    }

    fn tmp_path(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mrcp-resolver-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&dir);
        dir
    }

    // -- handle binding tests ---------------------------------------------

    #[test]
    fn resolver_store_and_resolve_handle() {
        let path = tmp_path("store-resolve");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        let pk = test_public_key();
        let now = now_unix();
        let binding = test_handle_binding("macksie.com", "alice", now, Some(now + 86400), 1);
        resolver.store_handle_binding(binding, &pk).unwrap();

        let result = resolver.resolve_handle("macksie.com", "alice").unwrap();
        assert_eq!(result, Some(test_identity_id()));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn resolver_normalize_handle_on_resolve() {
        let path = tmp_path("normalize");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        let pk = test_public_key();
        let now = now_unix();
        let binding = test_handle_binding("macksie.com", "my-handle", now, Some(now + 86400), 1);
        resolver.store_handle_binding(binding, &pk).unwrap();

        // "My_Handle" normalizes to "my-handle"
        let result = resolver.resolve_handle("macksie.com", "My_Handle").unwrap();
        assert_eq!(result, Some(test_identity_id()));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn resolver_expired_binding_not_resolved() {
        let path = tmp_path("expired");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        // issued_at=1, expires_at=2 — long expired
        let binding = test_handle_binding("macksie.com", "ghost", 1, Some(2), 1);
        // store directly without going through verify (which rejects expired)
        {
            let mut state = resolver.lock().unwrap();
            state.handle_bindings.push(binding);
            resolver.persist(&state).unwrap();
        }

        let result = resolver.resolve_handle("macksie.com", "ghost").unwrap();
        assert_eq!(result, None);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn resolver_newer_binding_replaces_older() {
        let path = tmp_path("newer");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        let pk = test_public_key();
        let now = now_unix();

        let older = test_handle_binding("macksie.com", "bob", now, Some(now + 86400), 1);
        resolver.store_handle_binding(older, &pk).unwrap();

        let newer = test_handle_binding("macksie.com", "bob", now + 100, Some(now + 86400), 2);
        resolver.store_handle_binding(newer, &pk).unwrap();

        let bindings = resolver.list_handle_bindings().unwrap();
        assert_eq!(bindings.len(), 1);
        assert_eq!(bindings[0].identity_key_epoch, 2);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn resolver_handle_chain() {
        let path = tmp_path("chain");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        let pk = test_public_key();
        let now = now_unix();

        // Two bindings with different epochs — store directly to bypass replace logic
        let b1 = test_handle_binding("macksie.com", "carol", now, Some(now + 86400), 1);
        let b2 = test_handle_binding("macksie.com", "carol", now + 100, Some(now + 86400), 2);

        {
            let mut state = resolver.lock().unwrap();
            state.handle_bindings.push(b1);
            state.handle_bindings.push(b2);
            resolver.persist(&state).unwrap();
        }

        let chain = resolver
            .resolve_handle_chain("macksie.com", "carol")
            .unwrap();
        assert_eq!(chain.len(), 2);
        assert!(chain[0].issued_at_unix <= chain[1].issued_at_unix);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn resolver_unknown_handle_returns_none() {
        let path = tmp_path("unknown");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        let result = resolver
            .resolve_handle("macksie.com", "nonexistent")
            .unwrap();
        assert_eq!(result, None);
        let _ = std::fs::remove_file(&path);
    }

    // -- reachability tests -----------------------------------------------

    #[test]
    fn resolver_store_and_resolve_reachability() {
        let path = tmp_path("reach-store");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        let pk = test_public_key();
        let now = now_unix();
        let rec = test_reachability("node-1", 1, now, now + 3600);
        let stored = resolver.store_reachability(rec, &pk).unwrap();
        assert!(stored);

        let results = resolver.resolve_reachability(&test_identity_id()).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].node_id, "node-1");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn resolver_newer_sequence_supersedes() {
        let path = tmp_path("reach-newer");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        let pk = test_public_key();
        let now = now_unix();

        let r1 = test_reachability("node-1", 1, now, now + 3600);
        resolver.store_reachability(r1, &pk).unwrap();

        let r2 = test_reachability("node-1", 2, now + 10, now + 3600);
        let stored = resolver.store_reachability(r2, &pk).unwrap();
        assert!(stored);

        let results = resolver.resolve_reachability(&test_identity_id()).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].sequence, 2);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn resolver_replay_rejected() {
        let path = tmp_path("reach-replay");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        let pk = test_public_key();
        let now = now_unix();

        let r2 = test_reachability("node-1", 2, now, now + 3600);
        resolver.store_reachability(r2, &pk).unwrap();

        let r1 = test_reachability("node-1", 1, now, now + 3600);
        let stored = resolver.store_reachability(r1, &pk).unwrap();
        assert!(!stored);

        let results = resolver.resolve_reachability(&test_identity_id()).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].sequence, 2);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn resolver_conflict_detected() {
        let path = tmp_path("reach-conflict");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        let pk = test_public_key();
        let now = now_unix();

        let r1a = test_reachability("node-1", 1, now, now + 3600);
        resolver.store_reachability(r1a, &pk).unwrap();

        // Same sequence, different content (different port)
        let mut r1b = test_reachability("node-1", 1, now, now + 3600);
        r1b.direct_candidates[0].port = 9999;
        r1b.sign(&test_key()).unwrap();

        let result = resolver.store_reachability(r1b, &pk);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("conflict"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn resolver_expired_reachability_filtered() {
        let path = tmp_path("reach-expired");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        let now = now_unix();

        // Store directly (bypass verify which rejects expired)
        let rec = test_reachability("node-1", 1, now - 7200, now - 3600);
        {
            let mut state = resolver.lock().unwrap();
            state.reachability_records.push(rec);
            resolver.persist(&state).unwrap();
        }

        let results = resolver.resolve_reachability(&test_identity_id()).unwrap();
        assert!(results.is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn resolver_multiple_nodes() {
        let path = tmp_path("reach-multi");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        let pk = test_public_key();
        let now = now_unix();

        let r1 = test_reachability("node-1", 1, now, now + 3600);
        let r2 = test_reachability("node-2", 1, now, now + 3600);
        resolver.store_reachability(r1, &pk).unwrap();
        resolver.store_reachability(r2, &pk).unwrap();

        let results = resolver.resolve_reachability(&test_identity_id()).unwrap();
        assert_eq!(results.len(), 2);
        let _ = std::fs::remove_file(&path);
    }

    // -- relay reservation tests ------------------------------------------

    #[test]
    fn resolver_store_and_list_relay_reservation() {
        let path = tmp_path("relay-store");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        let pk = test_public_key();
        let now = now_unix();

        let res = test_relay_reservation("res-001", now, now + 3600);
        resolver.store_relay_reservation(res, &pk).unwrap();

        let list = resolver.list_relay_reservations().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].reservation_id, "res-001");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn resolver_expired_reservation_purged() {
        let path = tmp_path("relay-purge");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();

        // Store directly (bypass verify which rejects expired)
        let res = test_relay_reservation("res-expired", 1, 2);
        {
            let mut state = resolver.lock().unwrap();
            state.relay_reservations.push(res);
            resolver.persist(&state).unwrap();
        }

        let purged = resolver.purge_expired().unwrap();
        assert_eq!(purged, 1);
        assert!(resolver.list_relay_reservations().unwrap().is_empty());
        let _ = std::fs::remove_file(&path);
    }

    // -- persistence test -------------------------------------------------

    #[test]
    fn resolver_persists_across_reload() {
        let path = tmp_path("persist");
        let pk = test_public_key();
        let now = now_unix();

        {
            let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
            let binding = test_handle_binding("macksie.com", "dave", now, Some(now + 86400), 1);
            resolver.store_handle_binding(binding, &pk).unwrap();

            let rec = test_reachability("node-1", 1, now, now + 3600);
            resolver.store_reachability(rec, &pk).unwrap();
        }

        // Reload
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        assert_eq!(resolver.list_handle_bindings().unwrap().len(), 1);
        assert_eq!(resolver.list_reachability().unwrap().len(), 1);

        let result = resolver.resolve_handle("macksie.com", "dave").unwrap();
        assert_eq!(result, Some(test_identity_id()));
        let _ = std::fs::remove_file(&path);
    }

    // -- purge test -------------------------------------------------------

    #[test]
    fn resolver_purge_expired_returns_count() {
        let path = tmp_path("purge-count");
        let resolver = MrcpResolver::load_from_path(path.clone()).unwrap();
        let now = now_unix();

        // 2 expired bindings
        let b1 = test_handle_binding("macksie.com", "exp1", 1, Some(2), 1);
        let b2 = test_handle_binding("macksie.com", "exp2", 1, Some(3), 1);
        // 1 valid binding
        let b3 = test_handle_binding("macksie.com", "valid", now, Some(now + 86400), 1);

        {
            let mut state = resolver.lock().unwrap();
            state.handle_bindings.push(b1);
            state.handle_bindings.push(b2);
            state.handle_bindings.push(b3);
            resolver.persist(&state).unwrap();
        }

        let purged = resolver.purge_expired().unwrap();
        assert_eq!(purged, 2);

        let remaining = resolver.list_handle_bindings().unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].normalized_handle, "valid");
        let _ = std::fs::remove_file(&path);
    }
}
