//! Vault object encryption: per-object AES-256-GCM with wrapped CEKs.
//!
//! Every private Vault object is encrypted before hitting the disk.
//! The content-encryption key (CEK) is generated fresh per object
//! from the OS CSPRNG, then wrapped for each authorized recipient
//! using X25519 ECDH + SHA-256 key derivation + AES-256-GCM.
//!
//! See `docs/ENCRYPTED_VAULT_DESIGN.md` for the full architecture.

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use getrandom::{SysRng, rand_core::{Rng, UnwrapErr}};
use sha2::{Digest, Sha256};
use x25519_dalek::x25519;
use zeroize::Zeroizing;

/// Magic bytes identifying an encrypted Macksie Vault object.
const MAGIC: &[u8; 8] = b"MACKVO1\x00";

/// Current format version.
const FORMAT_VERSION: u8 = 0x01;

/// Size of a 256-bit content-encryption key.
const CEK_BYTES: usize = 32;

/// Size of a 96-bit AES-GCM nonce.
const NONCE_BYTES: usize = 12;

/// Size of the AES-256-GCM authentication tag.
const TAG_BYTES: usize = 16;

/// Overhead added to each encrypted object: magic(8) + version(1) +
/// nonce(12) + tag(16) + ciphertext_len(8) = 45 bytes.
pub const OBJECT_OVERHEAD: usize = 8 + 1 + NONCE_BYTES + TAG_BYTES + 8;

/// Key derivation info string for CEK wrapping.
const KEY_WRAP_INFO: &[u8] = b"macksie-vault-key-wrap-v1";

// ---------------------------------------------------------------------------
// Content-encryption key (CEK)
// ---------------------------------------------------------------------------

/// A 256-bit content-encryption key for one Vault object. Generated
/// fresh per object from the OS CSPRNG. Zeroized on drop.
#[derive(Clone)]
pub struct ContentEncryptionKey {
    key: Zeroizing<[u8; CEK_BYTES]>,
}

impl std::fmt::Debug for ContentEncryptionKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContentEncryptionKey")
            .field("key", &"[redacted]")
            .finish()
    }
}

impl ContentEncryptionKey {
    /// Generates a new random CEK from the OS CSPRNG.
    pub fn generate() -> Self {
        let mut key = Zeroizing::new([0u8; CEK_BYTES]);
        UnwrapErr(SysRng).fill_bytes(&mut *key);
        Self { key }
    }

    /// Reconstructs a CEK from raw bytes (e.g. after unwrapping).
    pub fn from_bytes(bytes: &[u8; CEK_BYTES]) -> Self {
        Self {
            key: Zeroizing::new(*bytes),
        }
    }

    /// Raw key bytes — for wrapping or direct use.
    pub fn as_bytes(&self) -> &[u8; CEK_BYTES] {
        &self.key
    }
}

// ---------------------------------------------------------------------------
// Encrypt / decrypt
// ---------------------------------------------------------------------------

/// Encrypts plaintext bytes with AES-256-GCM, producing a self-contained
/// object that includes the nonce and tag.
///
/// The `associated_data` binds the ciphertext to its metadata (file_id,
/// visibility, content_hash) — swapping bytes between two objects fails
/// verification.
pub fn encrypt_object(
    cek: &ContentEncryptionKey,
    plaintext: &[u8],
    associated_data: &[u8],
) -> Result<Vec<u8>, String> {
    let cipher = Aes256Gcm::new_from_slice(cek.as_bytes())
        .map_err(|e| format!("AES-256-GCM key init: {e}"))?;

    let mut nonce_bytes = [0u8; NONCE_BYTES];
    UnwrapErr(SysRng).fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let payload = Payload {
        msg: plaintext,
        aad: associated_data,
    };

    let ciphertext_and_tag = cipher
        .encrypt(nonce, payload)
        .map_err(|e| format!("AES-256-GCM encrypt: {e}"))?;

    // Split ciphertext and tag (tag is the last 16 bytes).
    let tag_start = ciphertext_and_tag.len() - TAG_BYTES;
    let ciphertext = &ciphertext_and_tag[..tag_start];
    let tag = &ciphertext_and_tag[tag_start..];

    // Build the object: magic || version || nonce || tag || len || ciphertext
    let mut object = Vec::with_capacity(OBJECT_OVERHEAD + ciphertext.len());
    object.extend_from_slice(MAGIC);
    object.push(FORMAT_VERSION);
    object.extend_from_slice(&nonce_bytes);
    object.extend_from_slice(tag);
    object.extend_from_slice(&(ciphertext.len() as u64).to_le_bytes());
    object.extend_from_slice(ciphertext);

    Ok(object)
}

/// Decrypts an encrypted Vault object. Verifies magic, version, and the
/// AES-256-GCM authentication tag (which also validates the associated
/// data binding).
pub fn decrypt_object(
    cek: &ContentEncryptionKey,
    object: &[u8],
    associated_data: &[u8],
) -> Result<Vec<u8>, String> {
    if object.len() < OBJECT_OVERHEAD {
        return Err("Object too small to be an encrypted Vault object".to_string());
    }

    // Verify magic.
    if &object[..8] != MAGIC {
        return Err("Not an encrypted Vault object (bad magic)".to_string());
    }

    // Verify version.
    if object[8] != FORMAT_VERSION {
        return Err(format!(
            "Unsupported Vault object version: {}",
            object[8]
        ));
    }

    let nonce_bytes = &object[9..9 + NONCE_BYTES];
    let tag = &object[9 + NONCE_BYTES..9 + NONCE_BYTES + TAG_BYTES];
    let ciphertext_len =
        u64::from_le_bytes(object[9 + NONCE_BYTES + TAG_BYTES..OBJECT_OVERHEAD].try_into().unwrap())
            as usize;

    if object.len() != OBJECT_OVERHEAD + ciphertext_len {
        return Err(format!(
            "Object size mismatch: expected {} ciphertext bytes, got {}",
            ciphertext_len,
            object.len() - OBJECT_OVERHEAD
        ));
    }

    let ciphertext = &object[OBJECT_OVERHEAD..];

    // Reconstruct ciphertext || tag for the AES-GCM API.
    let mut ciphertext_and_tag = Vec::with_capacity(ciphertext_len + TAG_BYTES);
    ciphertext_and_tag.extend_from_slice(ciphertext);
    ciphertext_and_tag.extend_from_slice(tag);

    let cipher = Aes256Gcm::new_from_slice(cek.as_bytes())
        .map_err(|e| format!("AES-256-GCM key init: {e}"))?;

    let nonce = Nonce::from_slice(nonce_bytes);
    let payload = Payload {
        msg: &ciphertext_and_tag,
        aad: associated_data,
    };

    cipher
        .decrypt(nonce, payload)
        .map_err(|_| "Vault object decryption failed — ciphertext tampered or wrong key".to_string())
}

/// Builds the associated data for a Vault object from its metadata.
/// This binds the ciphertext to the file_id, visibility, and content
/// hash so swapping bytes between objects fails verification.
pub fn build_associated_data(
    file_id: &str,
    visibility: &str,
    content_hash: &str,
) -> Vec<u8> {
    let mut aad = Vec::new();
    aad.extend_from_slice(b"macksie-vault-aad-v1:");
    aad.extend_from_slice(file_id.as_bytes());
    aad.push(b'|');
    aad.extend_from_slice(visibility.as_bytes());
    aad.push(b'|');
    aad.extend_from_slice(content_hash.as_bytes());
    aad
}

/// Returns `true` if a byte slice starts with the encrypted Vault
/// object magic. Used to detect whether a file on disk is already
/// encrypted (post-migration) or still plaintext.
pub fn is_encrypted_object(data: &[u8]) -> bool {
    data.len() >= 8 && &data[..8] == MAGIC
}

// ---------------------------------------------------------------------------
// Key wrapping (X25519 ECDH + SHA-256 + AES-256-GCM)
// ---------------------------------------------------------------------------

/// Wraps a CEK for a specific recipient using X25519 ECDH to derive
/// a shared secret, SHA-256 to derive a wrapping key, and AES-256-GCM
/// to encrypt the CEK.
///
/// Returns `(wrapped_cek_base64, wrapping_nonce_base64)`.
pub fn wrap_cek_for_recipient(
    cek: &ContentEncryptionKey,
    device_exchange_private: &[u8; 32],
    recipient_exchange_public: &[u8; 32],
    file_id: &str,
) -> Result<(String, String), String> {
    let shared_secret = x25519(*device_exchange_private, *recipient_exchange_public);

    // Derive wrapping key: SHA-256(shared_secret || file_id || info)
    let wrapping_key = derive_wrapping_key(&shared_secret, file_id);

    let cipher = Aes256Gcm::new_from_slice(&wrapping_key)
        .map_err(|e| format!("Wrapping key init: {e}"))?;

    let mut nonce_bytes = [0u8; NONCE_BYTES];
    UnwrapErr(SysRng).fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let wrapped = cipher
        .encrypt(nonce, cek.as_bytes().as_ref())
        .map_err(|e| format!("CEK wrapping failed: {e}"))?;

    Ok((
        STANDARD.encode(wrapped),
        STANDARD.encode(nonce_bytes),
    ))
}

/// Unwraps a CEK that was wrapped for this device. Reverses the ECDH
/// + key derivation + AES-256-GCM wrapping.
pub fn unwrap_cek(
    wrapped_cek_base64: &str,
    wrapping_nonce_base64: &str,
    device_exchange_private: &[u8; 32],
    sender_exchange_public: &[u8; 32],
    file_id: &str,
) -> Result<ContentEncryptionKey, String> {
    let wrapped = STANDARD
        .decode(wrapped_cek_base64)
        .map_err(|e| format!("Invalid wrapped CEK encoding: {e}"))?;

    let nonce_bytes = STANDARD
        .decode(wrapping_nonce_base64)
        .map_err(|e| format!("Invalid wrapping nonce encoding: {e}"))?;

    let shared_secret = x25519(*device_exchange_private, *sender_exchange_public);
    let wrapping_key = derive_wrapping_key(&shared_secret, file_id);

    let cipher = Aes256Gcm::new_from_slice(&wrapping_key)
        .map_err(|e| format!("Wrapping key init: {e}"))?;

    let nonce = Nonce::from_slice(&nonce_bytes);

    let cek_bytes = cipher
        .decrypt(nonce, wrapped.as_ref())
        .map_err(|_| "CEK unwrapping failed — wrong key or tampered".to_string())?;

    if cek_bytes.len() != CEK_BYTES {
        return Err(format!(
            "Unwrapped CEK has wrong size: {} bytes (expected {})",
            cek_bytes.len(),
            CEK_BYTES
        ));
    }

    let mut key = [0u8; CEK_BYTES];
    key.copy_from_slice(&cek_bytes);
    Ok(ContentEncryptionKey::from_bytes(&key))
}

/// Wraps a CEK with the vault master key (VMK) for recovery purposes.
/// Uses direct AES-256-GCM (no ECDH — the VMK is already a symmetric key).
pub fn wrap_cek_with_vmk(
    cek: &ContentEncryptionKey,
    vmk: &[u8; 32],
) -> Result<(String, String), String> {
    let cipher = Aes256Gcm::new_from_slice(vmk)
        .map_err(|e| format!("VMK wrapping key init: {e}"))?;

    let mut nonce_bytes = [0u8; NONCE_BYTES];
    UnwrapErr(SysRng).fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let wrapped = cipher
        .encrypt(nonce, cek.as_bytes().as_ref())
        .map_err(|e| format!("VMK CEK wrapping failed: {e}"))?;

    Ok((
        STANDARD.encode(wrapped),
        STANDARD.encode(nonce_bytes),
    ))
}

/// Unwraps a CEK using the vault master key.
pub fn unwrap_cek_with_vmk(
    wrapped_cek_base64: &str,
    wrapping_nonce_base64: &str,
    vmk: &[u8; 32],
) -> Result<ContentEncryptionKey, String> {
    let wrapped = STANDARD
        .decode(wrapped_cek_base64)
        .map_err(|e| format!("Invalid VMK-wrapped CEK encoding: {e}"))?;

    let nonce_bytes = STANDARD
        .decode(wrapping_nonce_base64)
        .map_err(|e| format!("Invalid VMK wrapping nonce encoding: {e}"))?;

    let cipher = Aes256Gcm::new_from_slice(vmk)
        .map_err(|e| format!("VMK unwrapping key init: {e}"))?;

    let nonce = Nonce::from_slice(&nonce_bytes);

    let cek_bytes = cipher
        .decrypt(nonce, wrapped.as_ref())
        .map_err(|_| "VMK CEK unwrapping failed — wrong VMK or tampered".to_string())?;

    if cek_bytes.len() != CEK_BYTES {
        return Err(format!(
            "VMK-unwrapped CEK has wrong size: {} bytes",
            cek_bytes.len()
        ));
    }

    let mut key = [0u8; CEK_BYTES];
    key.copy_from_slice(&cek_bytes);
    Ok(ContentEncryptionKey::from_bytes(&key))
}

/// Generates a new random vault master key (VMK).
pub fn generate_vmk() -> [u8; 32] {
    let mut vmk = [0u8; 32];
    UnwrapErr(SysRng).fill_bytes(&mut vmk);
    vmk
}

/// Derives a 256-bit wrapping key from a shared secret and file_id
/// using SHA-256. This is a simple KDF — the shared secret provides
/// the entropy, the file_id provides domain separation.
fn derive_wrapping_key(shared_secret: &[u8; 32], file_id: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(shared_secret);
    hasher.update(b"|");
    hasher.update(file_id.as_bytes());
    hasher.update(b"|");
    hasher.update(KEY_WRAP_INFO);
    let result = hasher.finalize();
    let mut key = [0u8; 32];
    key.copy_from_slice(&result);
    key
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use x25519_dalek::X25519_BASEPOINT_BYTES;

    #[test]
    fn encrypt_decrypt_round_trip() {
        let cek = ContentEncryptionKey::generate();
        let plaintext = b"hello encrypted vault";
        let aad = build_associated_data("file-1", "private", "sha256:abc");

        let object = encrypt_object(&cek, plaintext, &aad).expect("encrypt");
        assert!(is_encrypted_object(&object));
        assert_eq!(object.len(), OBJECT_OVERHEAD + plaintext.len());

        let decrypted = decrypt_object(&cek, &object, &aad).expect("decrypt");
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn wrong_key_fails_decryption() {
        let cek = ContentEncryptionKey::generate();
        let wrong_cek = ContentEncryptionKey::generate();
        let plaintext = b"secret data";
        let aad = build_associated_data("file-1", "private", "sha256:abc");

        let object = encrypt_object(&cek, plaintext, &aad).expect("encrypt");
        let err = decrypt_object(&wrong_cek, &object, &aad).unwrap_err();
        assert!(err.contains("tampered or wrong key"));
    }

    #[test]
    fn swapped_associated_data_fails() {
        let cek = ContentEncryptionKey::generate();
        let plaintext = b"bound to metadata";
        let aad1 = build_associated_data("file-1", "private", "sha256:abc");
        let aad2 = build_associated_data("file-2", "private", "sha256:abc");

        let object = encrypt_object(&cek, plaintext, &aad1).expect("encrypt");
        let err = decrypt_object(&cek, &object, &aad2).unwrap_err();
        assert!(err.contains("tampered or wrong key"));
    }

    #[test]
    fn tampered_ciphertext_fails() {
        let cek = ContentEncryptionKey::generate();
        let plaintext = b"do not tamper";
        let aad = build_associated_data("file-1", "private", "sha256:abc");

        let mut object = encrypt_object(&cek, plaintext, &aad).expect("encrypt");
        // Flip a byte in the ciphertext region.
        let last = object.len() - 1;
        object[last] ^= 0xFF;

        let err = decrypt_object(&cek, &object, &aad).unwrap_err();
        assert!(err.contains("tampered or wrong key"));
    }

    #[test]
    fn plaintext_detection_works() {
        let cek = ContentEncryptionKey::generate();
        let plaintext = b"this is a plaintext file";
        let aad = build_associated_data("file-1", "private", "sha256:abc");

        let encrypted = encrypt_object(&cek, plaintext, &aad).expect("encrypt");
        assert!(is_encrypted_object(&encrypted));
        assert!(!is_encrypted_object(plaintext));
        assert!(!is_encrypted_object(&[]));
        assert!(!is_encrypted_object(b"MACKVO1")); // too short
    }

    #[test]
    fn cek_wrap_unwrap_round_trip() {
        let cek = ContentEncryptionKey::generate();

        // Simulate two devices with X25519 key pairs.
        let mut device_a_private = [0u8; 32];
        let mut device_b_private = [0u8; 32];
        UnwrapErr(SysRng).fill_bytes(&mut device_a_private);
        UnwrapErr(SysRng).fill_bytes(&mut device_b_private);

        // Clamp private keys for X25519 (clear low bits, set high bit).
        device_a_private[0] &= 248;
        device_a_private[31] &= 127;
        device_a_private[31] |= 64;
        device_b_private[0] &= 248;
        device_b_private[31] &= 127;
        device_b_private[31] |= 64;

        let device_a_public = x25519(device_a_private, X25519_BASEPOINT_BYTES);
        let device_b_public = x25519(device_b_private, X25519_BASEPOINT_BYTES);

        // Device A wraps CEK for device B.
        let (wrapped, nonce) = wrap_cek_for_recipient(
            &cek,
            &device_a_private,
            &device_b_public,
            "file-123",
        )
        .expect("wrap");

        // Device B unwraps the CEK.
        let unwrapped = unwrap_cek(
            &wrapped,
            &nonce,
            &device_b_private,
            &device_a_public,
            "file-123",
        )
        .expect("unwrap");

        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());
    }

    #[test]
    fn wrong_recipient_cannot_unwrap() {
        let cek = ContentEncryptionKey::generate();

        let mut a_private = [0u8; 32];
        let mut b_private = [0u8; 32];
        let mut c_private = [0u8; 32];
        UnwrapErr(SysRng).fill_bytes(&mut a_private);
        UnwrapErr(SysRng).fill_bytes(&mut b_private);
        UnwrapErr(SysRng).fill_bytes(&mut c_private);
        a_private[0] &= 248; a_private[31] &= 127; a_private[31] |= 64;
        b_private[0] &= 248; b_private[31] &= 127; b_private[31] |= 64;
        c_private[0] &= 248; c_private[31] &= 127; c_private[31] |= 64;

        let b_public = x25519(b_private, X25519_BASEPOINT_BYTES);
        let c_public = x25519(c_private, X25519_BASEPOINT_BYTES);

        let (wrapped, nonce) = wrap_cek_for_recipient(
            &cek,
            &a_private,
            &b_public,
            "file-123",
        )
        .expect("wrap for B");

        // Device C tries to unwrap — should fail.
        let a_public = x25519(a_private, X25519_BASEPOINT_BYTES);
        let err = unwrap_cek(
            &wrapped,
            &nonce,
            &c_private,
            &a_public,
            "file-123",
        )
        .unwrap_err();
        assert!(err.contains("wrong key or tampered"));
    }

    #[test]
    fn vmk_wrap_unwrap_round_trip() {
        let cek = ContentEncryptionKey::generate();
        let vmk = generate_vmk();

        let (wrapped, nonce) = wrap_cek_with_vmk(&cek, &vmk).expect("VMK wrap");
        let unwrapped = unwrap_cek_with_vmk(&wrapped, &nonce, &vmk).expect("VMK unwrap");

        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());
    }

    #[test]
    fn wrong_vmk_fails_unwrap() {
        let cek = ContentEncryptionKey::generate();
        let vmk = generate_vmk();
        let wrong_vmk = generate_vmk();

        let (wrapped, nonce) = wrap_cek_with_vmk(&cek, &vmk).expect("VMK wrap");
        let err = unwrap_cek_with_vmk(&wrapped, &nonce, &wrong_vmk).unwrap_err();
        assert!(err.contains("wrong VMK or tampered"));
    }

    #[test]
    fn empty_plaintext_encrypts_and_decrypts() {
        let cek = ContentEncryptionKey::generate();
        let aad = build_associated_data("empty-file", "private", "sha256:e3b0c44298");

        let object = encrypt_object(&cek, b"", &aad).expect("encrypt empty");
        assert!(is_encrypted_object(&object));
        assert_eq!(object.len(), OBJECT_OVERHEAD);

        let decrypted = decrypt_object(&cek, &object, &aad).expect("decrypt empty");
        assert!(decrypted.is_empty());
    }

    #[test]
    fn large_object_round_trip() {
        let cek = ContentEncryptionKey::generate();
        let plaintext = vec![0xABu8; 1024 * 1024]; // 1 MB
        let aad = build_associated_data("large-file", "private", "sha256:large");

        let object = encrypt_object(&cek, &plaintext, &aad).expect("encrypt large");
        let decrypted = decrypt_object(&cek, &object, &aad).expect("decrypt large");
        assert_eq!(decrypted.len(), plaintext.len());
        assert_eq!(decrypted, plaintext);
    }
}
