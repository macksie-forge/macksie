//! Compression and deduplication for the Macksie Protocol.
//!
//! Bandwidth and storage are precious — especially on mesh networks,
//! constrained devices, and when the internet is down. This module
//! provides:
//!
//! 1. **Delta encoding** — only transmit what changed since last sync.
//!    Instead of sending full state, send a compact diff.
//!
//! 2. **Bloom filters** — probabilistic "have you seen this?" checks.
//!    Before sending data, check if the recipient already has it.
//!    False positives are safe (we send redundant data), false
//!    negatives are impossible (we never skip data they need).
//!
//! 3. **Content-addressed deduplication** — identical content stored
//!    once, referenced by its BLAKE3 hash. Two nodes with the same
//!    file don't store it twice.
//!
//! 4. **Compact binary encoding** — length-prefixed binary format
//!    that's 60-80% smaller than JSON for structured data.

use crate::error::AppResult;
use blake3;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

// ─── Bloom Filter ────────────────────────────────────────────────────

/// A probabilistic set membership test. Used to check "does the other
/// node already have this envelope/message/grant?" before sending it.
///
/// Parameters:
/// - 1024 bits (128 bytes) — fits in a single mesh packet
/// - 3 hash functions — optimal for ~100 items at ~1% false positive rate
/// - Hash function: BLAKE3 (fast, cryptographic, already a dependency)
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BloomFilter {
    bits: Vec<u8>,
    num_hashes: usize,
    count: usize,
}

impl BloomFilter {
    /// Create a new bloom filter with the given bit size.
    pub fn new(bit_size: usize, num_hashes: usize) -> Self {
        let byte_size = bit_size.div_ceil(8);
        Self {
            bits: vec![0u8; byte_size],
            num_hashes,
            count: 0,
        }
    }

    /// Default filter: 1024 bits, 3 hashes. Good for ~100 items.
    pub fn default_filter() -> Self {
        Self::new(1024, 3)
    }

    /// Insert an item into the filter.
    pub fn insert(&mut self, data: &[u8]) {
        let hashes = self.hash_positions(data);
        for pos in hashes {
            let byte_idx = pos / 8;
            let bit_idx = pos % 8;
            if byte_idx < self.bits.len() {
                self.bits[byte_idx] |= 1 << bit_idx;
            }
        }
        self.count += 1;
    }

    /// Check if an item might be in the filter.
    /// Returns `true` if possibly present, `false` if definitely absent.
    pub fn maybe_contains(&self, data: &[u8]) -> bool {
        let hashes = self.hash_positions(data);
        hashes.iter().all(|&pos| {
            let byte_idx = pos / 8;
            let bit_idx = pos % 8;
            byte_idx < self.bits.len() && (self.bits[byte_idx] & (1 << bit_idx)) != 0
        })
    }

    /// Merge another bloom filter into this one (union).
    /// Used when combining filters from multiple sync sessions.
    pub fn merge(&mut self, other: &BloomFilter) {
        for (i, byte) in other.bits.iter().enumerate() {
            if i < self.bits.len() {
                self.bits[i] |= byte;
            }
        }
    }

    /// Number of items inserted.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Estimated false positive rate.
    pub fn false_positive_rate(&self) -> f64 {
        let m = self.bits.len() * 8;
        let k = self.num_hashes as f64;
        let n = self.count as f64;
        (1.0 - (-k * n / m as f64).exp()).powf(k)
    }

    /// Serialize to compact bytes for transmission.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&(self.bits.len() as u16).to_be_bytes());
        bytes.extend_from_slice(&(self.num_hashes as u8).to_be_bytes());
        bytes.extend_from_slice(&(self.count as u32).to_be_bytes());
        bytes.extend_from_slice(&self.bits);
        bytes
    }

    /// Deserialize from bytes.
    pub fn from_bytes(data: &[u8]) -> AppResult<Self> {
        if data.len() < 7 {
            return Err("Bloom filter data too short".to_string());
        }
        let bit_bytes = u16::from_be_bytes([data[0], data[1]]) as usize;
        let num_hashes = data[2] as usize;
        let count = u32::from_be_bytes([data[3], data[4], data[5], data[6]]) as usize;

        if data.len() < 7 + bit_bytes {
            return Err("Bloom filter data truncated".to_string());
        }

        Ok(Self {
            bits: data[7..7 + bit_bytes].to_vec(),
            num_hashes,
            count,
        })
    }

    fn hash_positions(&self, data: &[u8]) -> Vec<usize> {
        let total_bits = self.bits.len() * 8;
        let mut positions = Vec::with_capacity(self.num_hashes);

        for i in 0..self.num_hashes {
            let mut hasher = blake3::Hasher::new();
            hasher.update(&(i as u32).to_be_bytes());
            hasher.update(data);
            let hash = hasher.finalize();
            let bytes = hash.as_bytes();
            let pos = u64::from_be_bytes([
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
            ]) as usize
                % total_bits;
            positions.push(pos);
        }

        positions
    }
}

// ─── Content-Addressed Storage ───────────────────────────────────────

/// A content-addressed store. Content is stored once, referenced by its
/// BLAKE3 hash. Two nodes with the same file don't store it twice.
/// When syncing, nodes exchange hashes first — only missing content
/// gets transmitted.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct ContentStore {
    /// Map from BLAKE3 hash → content bytes
    objects: HashMap<String, Vec<u8>>,
}

impl ContentStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Store content and return its hash.
    /// If the same content already exists, this is a no-op (dedup).
    pub fn store(&mut self, content: Vec<u8>) -> String {
        let hash = blake3::hash(&content).to_hex().to_string();
        self.objects.entry(hash.clone()).or_insert(content);
        hash
    }

    /// Retrieve content by hash.
    pub fn get(&self, hash: &str) -> Option<&[u8]> {
        self.objects.get(hash).map(|v| v.as_slice())
    }

    /// Check if content exists by hash.
    pub fn contains(&self, hash: &str) -> bool {
        self.objects.contains_key(hash)
    }

    /// Get all hashes (for sync — exchange hash lists, send only missing ones).
    pub fn hashes(&self) -> Vec<String> {
        self.objects.keys().cloned().collect()
    }

    /// Build a bloom filter of all stored hashes for quick pre-checks.
    pub fn bloom_filter(&self) -> BloomFilter {
        let mut filter =
            BloomFilter::new((self.objects.len().max(100) * 10).next_power_of_two(), 3);
        for hash in self.objects.keys() {
            filter.insert(hash.as_bytes());
        }
        filter
    }

    /// Total bytes stored.
    pub fn total_bytes(&self) -> usize {
        self.objects.values().map(|v| v.len()).sum()
    }

    /// Number of unique objects.
    pub fn object_count(&self) -> usize {
        self.objects.len()
    }

    /// Find hashes that exist in `other` but not in this store.
    /// These are the objects we need to request during sync.
    pub fn missing_from(&self, other_hashes: &[String]) -> Vec<String> {
        other_hashes
            .iter()
            .filter(|h| !self.objects.contains_key(h.as_str()))
            .cloned()
            .collect()
    }
}

// ─── Delta Encoding ──────────────────────────────────────────────────

/// A compact representation of changes since a given timestamp.
/// Instead of sending full state, send only what changed.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Delta {
    /// Timestamp this delta is relative to.
    pub since_unix: u64,

    /// Items added since `since_unix`.
    pub added: Vec<DeltaItem>,

    /// IDs of items removed since `since_unix`.
    pub removed: Vec<String>,

    /// Bloom filter of all current item IDs — lets the recipient
    /// verify they have everything without sending full lists.
    pub presence_filter: Vec<u8>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DeltaItem {
    pub id: String,
    pub kind: String,
    pub content_hash: String,
    pub created_at_unix: u64,
}

impl Delta {
    /// Build a delta from a set of items, comparing against a known
    /// set of IDs the recipient already has.
    pub fn build(since_unix: u64, items: &[DeltaItem], known_ids: &HashSet<String>) -> Self {
        let added: Vec<DeltaItem> = items
            .iter()
            .filter(|item| item.created_at_unix > since_unix && !known_ids.contains(&item.id))
            .cloned()
            .collect();

        // Build presence bloom filter
        let mut bloom = BloomFilter::new((items.len().max(100) * 10).next_power_of_two(), 3);
        for item in items {
            bloom.insert(item.id.as_bytes());
        }

        Self {
            since_unix,
            added,
            removed: Vec::new(), // Removals tracked separately
            presence_filter: bloom.to_bytes(),
        }
    }

    /// Estimate the bandwidth savings vs sending full state.
    pub fn savings_ratio(&self, full_state_items: usize) -> f64 {
        if full_state_items == 0 {
            return 0.0;
        }
        1.0 - (self.added.len() as f64 / full_state_items as f64)
    }

    /// Serialize to compact bytes.
    pub fn to_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(self).map_err(|e| format!("Could not serialize delta: {e}"))
    }

    /// Deserialize from bytes.
    pub fn from_bytes(data: &[u8]) -> AppResult<Self> {
        serde_json::from_slice(data).map_err(|e| format!("Could not deserialize delta: {e}"))
    }
}

// ─── Compact Envelope Format ─────────────────────────────────────────

/// A more compact binary encoding for MacksieEnvelope, designed for
/// bandwidth-constrained transports (BLE, mesh UDP, serial).
///
/// Format:
///   [1 byte]  protocol version
///   [1 byte]  message type index
///   [32 bytes] envelope_id (first 32 bytes of UUID hash)
///   [32 bytes] sender identity hash
///   [8 bytes]  sent_at_unix (big-endian u64)
///   [1 byte]  ttl
///   [2 bytes] payload length (big-endian u16)
///   [N bytes] payload (JSON or binary)
///   [64 bytes] Ed25519 signature
///
/// Overhead: 141 bytes fixed + payload. Compare to ~300+ bytes for
/// equivalent JSON envelope (before payload).
pub const COMPACT_HEADER_SIZE: usize = 141;

#[allow(clippy::too_many_arguments)]
pub fn encode_compact(
    protocol: u8,
    message_type_idx: u8,
    envelope_id_hash: &[u8; 32],
    sender_hash: &[u8; 32],
    sent_at_unix: u64,
    ttl: u8,
    payload: &[u8],
    signature: &[u8; 64],
) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(COMPACT_HEADER_SIZE + payload.len());
    bytes.push(protocol);
    bytes.push(message_type_idx);
    bytes.extend_from_slice(envelope_id_hash);
    bytes.extend_from_slice(sender_hash);
    bytes.extend_from_slice(&sent_at_unix.to_be_bytes());
    bytes.push(ttl);
    bytes.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    bytes.extend_from_slice(payload);
    bytes.extend_from_slice(signature);
    bytes
}

#[allow(clippy::type_complexity)]
pub fn decode_compact(
    data: &[u8],
) -> AppResult<(u8, u8, [u8; 32], [u8; 32], u64, u8, &[u8], [u8; 64])> {
    if data.len() < COMPACT_HEADER_SIZE {
        return Err("Compact envelope too short".to_string());
    }

    let protocol = data[0];
    let message_type_idx = data[1];

    let mut envelope_id_hash = [0u8; 32];
    envelope_id_hash.copy_from_slice(&data[2..34]);

    let mut sender_hash = [0u8; 32];
    sender_hash.copy_from_slice(&data[34..66]);

    let sent_at_unix = u64::from_be_bytes([
        data[66], data[67], data[68], data[69], data[70], data[71], data[72], data[73],
    ]);

    let ttl = data[74];
    let payload_len = u16::from_be_bytes([data[75], data[76]]) as usize;

    if data.len() < 77 + payload_len + 64 {
        return Err("Compact envelope payload truncated".to_string());
    }

    let payload = &data[77..77 + payload_len];

    let mut signature = [0u8; 64];
    signature.copy_from_slice(&data[77 + payload_len..77 + payload_len + 64]);

    Ok((
        protocol,
        message_type_idx,
        envelope_id_hash,
        sender_hash,
        sent_at_unix,
        ttl,
        payload,
        signature,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bloom_filter_insert_and_check() {
        let mut filter = BloomFilter::default_filter();

        filter.insert(b"hello");
        filter.insert(b"world");
        filter.insert(b"macksie");

        assert!(filter.maybe_contains(b"hello"));
        assert!(filter.maybe_contains(b"world"));
        assert!(filter.maybe_contains(b"macksie"));
        // Very unlikely to be a false positive with only 3 items in 1024 bits
        assert!(!filter.maybe_contains(b"not_inserted"));
    }

    #[test]
    fn bloom_filter_merge() {
        let mut a = BloomFilter::default_filter();
        let mut b = BloomFilter::default_filter();

        a.insert(b"alpha");
        b.insert(b"beta");

        a.merge(&b);

        assert!(a.maybe_contains(b"alpha"));
        assert!(a.maybe_contains(b"beta"));
    }

    #[test]
    fn bloom_filter_roundtrip() {
        let mut filter = BloomFilter::default_filter();
        filter.insert(b"test");
        filter.insert(b"data");

        let bytes = filter.to_bytes();
        let restored = BloomFilter::from_bytes(&bytes).expect("deserialize");

        assert!(restored.maybe_contains(b"test"));
        assert!(restored.maybe_contains(b"data"));
        assert_eq!(restored.count(), 2);
    }

    #[test]
    fn content_store_dedup() {
        let mut store = ContentStore::new();

        let hash1 = store.store(b"same content".to_vec());
        let hash2 = store.store(b"same content".to_vec());
        let hash3 = store.store(b"different".to_vec());

        assert_eq!(hash1, hash2); // Same content = same hash
        assert_ne!(hash1, hash3);
        assert_eq!(store.object_count(), 2); // Only 2 unique objects
    }

    #[test]
    fn content_store_missing_from() {
        let mut local = ContentStore::new();
        let mut remote = ContentStore::new();

        local.store(b"have this".to_vec());
        remote.store(b"have this".to_vec());
        let missing_hash = remote.store(b"don't have this".to_vec());

        let missing = local.missing_from(&remote.hashes());
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0], missing_hash);
    }

    #[test]
    fn compact_encode_decode() {
        let envelope_id = [1u8; 32];
        let sender = [2u8; 32];
        let payload = b"test payload";
        let signature = [3u8; 64];

        let encoded = encode_compact(
            1,
            0,
            &envelope_id,
            &sender,
            1800000000,
            7,
            payload,
            &signature,
        );

        assert_eq!(encoded.len(), COMPACT_HEADER_SIZE + payload.len());

        let (proto, msg_type, eid, snd, ts, ttl, pay, sig) =
            decode_compact(&encoded).expect("decode");
        assert_eq!(proto, 1);
        assert_eq!(msg_type, 0);
        assert_eq!(eid, envelope_id);
        assert_eq!(snd, sender);
        assert_eq!(ts, 1800000000);
        assert_eq!(ttl, 7);
        assert_eq!(pay, payload);
        assert_eq!(sig, signature);
    }

    #[test]
    fn delta_builds_correctly() {
        let items = vec![
            DeltaItem {
                id: "a".to_string(),
                kind: "message".to_string(),
                content_hash: "h1".to_string(),
                created_at_unix: 100,
            },
            DeltaItem {
                id: "b".to_string(),
                kind: "grant".to_string(),
                content_hash: "h2".to_string(),
                created_at_unix: 200,
            },
            DeltaItem {
                id: "c".to_string(),
                kind: "message".to_string(),
                content_hash: "h3".to_string(),
                created_at_unix: 300,
            },
        ];

        let known: HashSet<String> = ["a".to_string()].into_iter().collect();
        let delta = Delta::build(150, &items, &known);

        // Only b and c are after 150 AND not in known
        assert_eq!(delta.added.len(), 2);
        assert_eq!(delta.added[0].id, "b");
        assert_eq!(delta.added[1].id, "c");
    }
}
