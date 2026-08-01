//! Object replication for the Kin continuity ledger.
//!
//! Pipeline per `docs/KIN_CONTINUITY_LEDGER_V1.md`:
//!
//! ```text
//! plaintext
//!   -> compress (versioned, bounded codec)
//!   -> encrypt with a fresh per-object key
//!   -> erasure-code ciphertext (2-of-3 for the three-peer drill)
//!   -> distribute opaque fragments to peers
//! ```
//!
//! Storage peers receive manifests and opaque fragments only. The per-object
//! key never leaves the owner. Storage, content access, and recovery stay
//! three separate permissions.
//!
//! This is the first-prototype implementation: real AES-256-GCM and real
//! BLAKE3 commitments, with a deliberately simple versioned RLE codec and a
//! XOR 2-of-3 erasure code. Production erasure coding and compression
//! libraries require separate review before integration (owner: P7).

use crate::continuity::{CONTINUITY_PROTOCOL_VERSION, ErasureParameters, ResourceManifest};
use crate::error::AppResult;
use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit},
};
use getrandom::{
    SysRng,
    rand_core::{Rng, UnwrapErr},
};
use serde::{Deserialize, Serialize};

/// An opaque ciphertext fragment as stored on a storage peer. Never contains
/// the object key.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpaqueFragment {
    pub index: usize,
    /// BLAKE3 commitment over the fragment bytes, matching the manifest.
    pub commitment: String,
    pub data: Vec<u8>,
}

/// The owner's sealed copy of an object. Holds the key; never distributed to
/// storage peers.
#[derive(Debug, Clone)]
pub struct SealedObject {
    pub resource_id: String,
    pub version_event_id: String,
    pub object_key: [u8; 32],
    pub nonce: [u8; 12],
    pub ciphertext: Vec<u8>,
    pub original_length: usize,
    pub manifest: ResourceManifest,
}

impl SealedObject {
    /// Produces the opaque fragments for distribution. The key stays behind.
    pub fn fragments(&self) -> Vec<OpaqueFragment> {
        let chunks = erasure_encode_2_of_3(&self.ciphertext);
        chunks
            .into_iter()
            .enumerate()
            .map(|(index, data)| OpaqueFragment {
                index,
                commitment: blake3_hex(&data),
                data,
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Compression (versioned, bounded)
// ---------------------------------------------------------------------------

/// Simple run-length codec, versioned as "rle-v1". Bounded: encoded output
/// never exceeds input plus one marker byte per run. Decompression checks the
/// declared output length so a hostile blob cannot balloon memory.
pub fn compress(data: &[u8], algorithm: &str) -> AppResult<Vec<u8>> {
    match algorithm {
        "rle-v1" => Ok(rle_encode(data)),
        other => Err(format!("unknown compression algorithm '{other}'")),
    }
}

pub fn decompress(data: &[u8], expected_length: usize, algorithm: &str) -> AppResult<Vec<u8>> {
    match algorithm {
        "rle-v1" => rle_decode(data, expected_length),
        other => Err(format!("unknown compression algorithm '{other}'")),
    }
}

fn rle_encode(data: &[u8]) -> Vec<u8> {
    if data.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(data.len() + 1);
    let mut i = 0;
    while i < data.len() {
        let byte = data[i];
        let mut run = 1;
        while i + run < data.len() && run < 255 && data[i + run] == byte {
            run += 1;
        }
        if run >= 3 {
            out.push(byte);
            out.push(run as u8);
            i += run;
        } else {
            out.push(byte);
            out.push(0);
            i += 1;
        }
    }
    out
}

fn rle_decode(data: &[u8], expected_length: usize) -> AppResult<Vec<u8>> {
    let mut out = Vec::with_capacity(expected_length.min(1 << 20));
    let mut i = 0;
    while i + 1 < data.len() {
        let byte = data[i];
        let run = data[i + 1] as usize;
        i += 2;
        if run == 0 {
            out.push(byte);
        } else {
            out.extend(std::iter::repeat(byte).take(run));
        }
        if out.len() > expected_length {
            return Err(format!(
                "decompression exceeds declared length {expected_length}"
            ));
        }
    }
    if out.len() != expected_length {
        return Err(format!(
            "decompressed {} bytes, expected {expected_length}",
            out.len()
        ));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Erasure coding (XOR 2-of-3)
// ---------------------------------------------------------------------------

/// Splits `data` into two chunks and a parity chunk (chunk0 XOR chunk1, zero
/// padded). Any two of the three fragments reconstruct the original.
pub fn erasure_encode_2_of_3(data: &[u8]) -> Vec<Vec<u8>> {
    let half = data.len().div_ceil(2);
    let chunk0: Vec<u8> = data[..half.min(data.len())].to_vec();
    let chunk1: Vec<u8> = if half < data.len() {
        data[half..].to_vec()
    } else {
        Vec::new()
    };
    let mut parity = chunk0.clone();
    if parity.len() < chunk1.len() {
        parity.resize(chunk1.len(), 0);
    }
    for (p, c) in parity.iter_mut().zip(&chunk1) {
        *p ^= c;
    }
    vec![chunk0, chunk1, parity]
}

/// Reconstructs the original bytes from any two of three fragments produced
/// by [`erasure_encode_2_of_3`].
pub fn erasure_decode_2_of_3(fragments: &[(usize, &[u8])]) -> AppResult<Vec<u8>> {
    if fragments.len() < 2 {
        return Err("need at least two fragments".into());
    }
    let has = |idx: usize| -> Option<&[u8]> {
        fragments.iter().find(|(i, _)| *i == idx).map(|(_, d)| *d)
    };
    let c0 = has(0);
    let c1 = has(1);
    let p = has(2);

    match (c0, c1, p) {
        (Some(a), Some(b), _) => {
            let mut out = a.to_vec();
            out.extend_from_slice(b);
            Ok(out)
        }
        (Some(a), None, Some(parity)) => {
            let mut b = parity.to_vec();
            for (bp, ap) in b.iter_mut().zip(a) {
                *bp ^= ap;
            }
            b.truncate(a.len());
            let mut out = a.to_vec();
            out.extend_from_slice(&b);
            Ok(out)
        }
        (None, Some(b), Some(parity)) => {
            let mut a = parity.to_vec();
            for (ap, bp) in a.iter_mut().zip(b) {
                *ap ^= bp;
            }
            a.truncate(b.len());
            let mut out = a;
            out.extend_from_slice(b);
            Ok(out)
        }
        _ => Err("fragments must cover at least two distinct shards".into()),
    }
}

// ---------------------------------------------------------------------------
// Sealing / reconstructing
// ---------------------------------------------------------------------------

/// Compresses, encrypts with a fresh per-object key, and prepares the opaque
/// fragments for distribution. The returned [`SealedObject`] holds the key;
/// its [`SealedObject::fragments`] carry only opaque ciphertext.
pub fn seal_object(
    plaintext: &[u8],
    resource_id: &str,
    version_event_id: &str,
    key_epoch: u64,
    compression_algorithm: &str,
) -> AppResult<SealedObject> {
    let compressed = compress(plaintext, compression_algorithm)?;

    let mut rng = UnwrapErr(SysRng);
    let mut object_key = [0u8; 32];
    rng.fill_bytes(&mut object_key);
    let mut nonce = [0u8; 12];
    rng.fill_bytes(&mut nonce);

    let cipher = Aes256Gcm::new_from_slice(&object_key)
        .map_err(|e| format!("AES-256-GCM init failed: {e}"))?;
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce), compressed.as_slice())
        .map_err(|e| format!("object encryption failed: {e}"))?;

    let chunks = erasure_encode_2_of_3(&ciphertext);
    let fragment_commitments: Vec<String> = chunks.iter().map(|c| blake3_hex(c)).collect();

    let manifest = ResourceManifest {
        protocol_version: CONTINUITY_PROTOCOL_VERSION,
        resource_id: resource_id.to_string(),
        version_event_id: version_event_id.to_string(),
        ciphertext_object_id: blake3_hex(&ciphertext),
        ciphertext_length: ciphertext.len() as u64,
        chunking_algorithm: "xor-2of3-v1".to_string(),
        compression_algorithm: compression_algorithm.to_string(),
        encryption_suite: "aes-256-gcm-v1".to_string(),
        key_epoch,
        erasure_parameters: ErasureParameters {
            required: 2,
            total: 3,
        },
        fragment_commitments,
        previous_version_event_id: None,
        retention_class: "default".to_string(),
    };

    Ok(SealedObject {
        resource_id: resource_id.to_string(),
        version_event_id: version_event_id.to_string(),
        object_key,
        nonce,
        ciphertext,
        original_length: plaintext.len(),
        manifest,
    })
}

/// Verifies fragment commitments against the manifest and reconstructs the
/// original plaintext from any two of three fragments.
pub fn reconstruct_object(
    sealed: &SealedObject,
    fragments: &[OpaqueFragment],
) -> AppResult<Vec<u8>> {
    if fragments.len() < 2 {
        return Err("need at least two fragments to reconstruct".into());
    }
    let mut by_index: std::collections::BTreeMap<usize, &OpaqueFragment> =
        std::collections::BTreeMap::new();
    for fragment in fragments {
        if fragment.index >= sealed.manifest.fragment_commitments.len() {
            return Err(format!("fragment index {} out of range", fragment.index));
        }
        if fragment.commitment != sealed.manifest.fragment_commitments[fragment.index] {
            return Err(format!(
                "fragment {} commitment mismatch — refusing to accept unverified data",
                fragment.index
            ));
        }
        by_index.insert(fragment.index, fragment);
    }
    let pairs: Vec<(usize, &[u8])> = by_index
        .iter()
        .take(2)
        .map(|(i, f)| (*i, f.data.as_slice()))
        .collect();

    let ciphertext = erasure_decode_2_of_3(&pairs)?;
    if blake3_hex(&ciphertext) != sealed.manifest.ciphertext_object_id {
        return Err("reconstructed ciphertext does not match the manifest".into());
    }

    let cipher = Aes256Gcm::new_from_slice(&sealed.object_key)
        .map_err(|e| format!("AES-256-GCM init failed: {e}"))?;
    let compressed = cipher
        .decrypt(Nonce::from_slice(&sealed.nonce), ciphertext.as_slice())
        .map_err(|_| "object decryption failed (authenticated tag mismatch)".to_string())?;
    decompress(
        &compressed,
        sealed.original_length,
        &sealed.manifest.compression_algorithm,
    )
}

// ---------------------------------------------------------------------------
// Possession proofs
// ---------------------------------------------------------------------------

/// A storage peer proves it holds a fragment without revealing the object:
/// it returns the BLAKE3 commitment, which matches the manifest. The owner
/// can cross-check the commitment without seeing any other peer's data.
pub fn possession_proof(fragment: &OpaqueFragment) -> String {
    blake3_hex(&fragment.data)
}

pub fn blake3_hex(data: &[u8]) -> String {
    blake3::hash(data).to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_roundtrip_preserves_bytes() {
        for plaintext in [
            b"".to_vec(),
            b"abc".to_vec(),
            b"aaaa".to_vec(),
            b"aaabbbaaaccc".to_vec(),
            vec![0u8; 300],
            (0..255u8).collect::<Vec<u8>>(),
        ] {
            let encoded = compress(&plaintext, "rle-v1").unwrap();
            let decoded = decompress(&encoded, plaintext.len(), "rle-v1").unwrap();
            assert_eq!(decoded, plaintext);
        }
    }

    #[test]
    fn erasure_any_two_of_three_reconstructs() {
        let data = b"the quick brown fox jumps over the lazy dog".repeat(4);
        let chunks = erasure_encode_2_of_3(&data);
        assert_eq!(chunks.len(), 3);

        for a in 0..3 {
            for b in (a + 1)..3 {
                let pairs = vec![(a, chunks[a].as_slice()), (b, chunks[b].as_slice())];
                let restored = erasure_decode_2_of_3(&pairs).unwrap();
                assert_eq!(restored, data, "shards {a}+{b} must reconstruct");
            }
        }
    }

    #[test]
    fn seal_and_reconstruct_full_cycle() {
        let plaintext = b"private family photo bytes: ".repeat(16);
        let sealed = seal_object(
            &plaintext,
            "album/family-photo",
            "ev-1",
            1,
            "rle-v1",
        )
        .unwrap();
        let fragments = sealed.fragments();
        assert_eq!(fragments.len(), 3);
        assert_eq!(sealed.manifest.fragment_commitments.len(), 3);
        for fragment in &fragments {
            assert_eq!(
                fragment.commitment,
                sealed.manifest.fragment_commitments[fragment.index]
            );
        }

        let restored = reconstruct_object(&sealed, &fragments[..2]).unwrap();
        assert_eq!(restored, plaintext);
    }

    #[test]
    fn storage_fragment_never_contains_the_key() {
        let plaintext = b"secret object";
        let sealed = seal_object(plaintext, "album/family-photo", "ev-1", 1, "rle-v1")
            .unwrap();
        let key_bytes: &[u8] = &sealed.object_key;
        for fragment in sealed.fragments() {
            assert!(
                !fragment.data.windows(8).any(|w| key_bytes.windows(8).any(|k| k == w)),
                "fragment data must not contain key material"
            );
        }
    }

    #[test]
    fn possession_proof_matches_commitment() {
        let plaintext = b"redundant but durable";
        let sealed = seal_object(plaintext, "album/family-photo", "ev-1", 1, "rle-v1")
            .unwrap();
        let fragment = sealed.fragments().remove(0);
        assert_eq!(possession_proof(&fragment), fragment.commitment);
    }
}
