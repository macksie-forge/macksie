use crate::{error::AppResult, paths::state_dir};
use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Signer, SigningKey};
use getrandom::{
    SysRng,
    rand_core::{Rng, UnwrapErr},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
};
use x25519_dalek::{X25519_BASEPOINT_BYTES, x25519};

#[derive(Debug, Deserialize, Serialize)]
struct StoredDeviceKey {
    version: u8,
    algorithm: String,
    private_key: String,
    #[serde(default)]
    exchange_private_key: Option<String>,
}

#[derive(Clone)]
pub struct DeviceKeys {
    signing_key: SigningKey,
    exchange_private: [u8; 32],
}

impl DeviceKeys {
    pub fn public_key_base64(&self) -> String {
        STANDARD.encode(self.signing_key.verifying_key().to_bytes())
    }

    pub fn sign_base64(&self, message: &[u8]) -> String {
        let signature: Signature = self.signing_key.sign(message);
        STANDARD.encode(signature.to_bytes())
    }

    pub fn exchange_public_key(&self) -> [u8; 32] {
        x25519(self.exchange_private, X25519_BASEPOINT_BYTES)
    }

    pub fn exchange_public_key_base64(&self) -> String {
        STANDARD.encode(self.exchange_public_key())
    }

    pub fn exchange_private_key_base64(&self) -> String {
        STANDARD.encode(self.exchange_private)
    }

    pub fn exchange_private(&self) -> &[u8; 32] {
        &self.exchange_private
    }
}

pub fn load_device_keys(base_dir: Option<&Path>) -> AppResult<DeviceKeys> {
    let path = state_dir(base_dir)?.join("keys.json");
    load_or_create_device_keys(&path)
}

pub(crate) fn load_or_create_device_keys(path: &Path) -> AppResult<DeviceKeys> {
    if path.exists() {
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Could not secure {}: {error}", path.display()))?;

        let text = fs::read_to_string(path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

        let stored: StoredDeviceKey = serde_json::from_str(&text)
            .map_err(|error| format!("Invalid key file {}: {error}", path.display()))?;

        if stored.version != 1 || stored.algorithm != "ed25519" {
            return Err(format!("Unsupported key format in {}", path.display()));
        }

        let private_key_str = stored.private_key.clone();

        let decoded = STANDARD
            .decode(&stored.private_key)
            .map_err(|error| format!("Invalid private key encoding: {error}"))?;

        let signing_bytes: [u8; 32] = decoded
            .try_into()
            .map_err(|_| "Private key must contain exactly 32 bytes".to_string())?;
        let exchange_private: [u8; 32];
        let needs_save: bool;

        if let Some(enc) = &stored.exchange_private_key {
            let decoded = STANDARD
                .decode(enc)
                .map_err(|error| format!("Invalid exchange key encoding: {error}"))?;
            let bytes: [u8; 32] = decoded
                .try_into()
                .map_err(|_| "Exchange key must contain exactly 32 bytes".to_string())?;
            exchange_private = bytes;
            needs_save = false;
        } else {
            let mut rng = UnwrapErr(SysRng);
            let mut key = [0u8; 32];
            rng.fill_bytes(&mut key);
            exchange_private = key;
            needs_save = true;
        };

        if needs_save {
            let new_stored = StoredDeviceKey {
                version: 1,
                algorithm: "ed25519".to_string(),
                private_key: private_key_str,
                exchange_private_key: Some(STANDARD.encode(exchange_private)),
            };
            let text = serde_json::to_string_pretty(&new_stored)
                .map_err(|error| format!("Could not serialize device key: {error}"))?;
            let mut file = OpenOptions::new()
                .write(true)
                .truncate(true)
                .open(path)
                .map_err(|error| format!("Could not open {}: {error}", path.display()))?;
            file.write_all(format!("{text}\n").as_bytes())
                .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
        }

        return Ok(DeviceKeys {
            signing_key: SigningKey::from_bytes(&signing_bytes),
            exchange_private,
        });
    }

    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid key path: {}", path.display()))?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let mut rng = UnwrapErr(SysRng);
    let signing_key = SigningKey::generate(&mut rng);
    let mut exchange_private = [0u8; 32];
    rng.fill_bytes(&mut exchange_private);

    let stored = StoredDeviceKey {
        version: 1,
        algorithm: "ed25519".to_string(),
        private_key: STANDARD.encode(signing_key.to_bytes()),
        exchange_private_key: Some(STANDARD.encode(exchange_private)),
    };

    let text = serde_json::to_string_pretty(&stored)
        .map_err(|error| format!("Could not serialize device key: {error}"))?;

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not create {}: {error}", path.display()))?;

    file.write_all(format!("{text}\n").as_bytes())
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

    println!("Created permanent device signing key: {}", path.display());

    Ok(DeviceKeys {
        signing_key,
        exchange_private,
    })
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EncryptedPayload {
    pub protocol_version: u8,
    pub ephemeral_public_key: String,
    pub nonce: String,
    pub ciphertext: String,
    pub tag: String,
}

pub fn encrypt_e2ee(
    plaintext: &str,
    recipient_exchange_public_key_base64: &str,
) -> AppResult<EncryptedPayload> {
    let recipient_pub_bytes = STANDARD
        .decode(recipient_exchange_public_key_base64)
        .map_err(|e| format!("Invalid recipient public key: {e}"))?;
    let recipient_pub: [u8; 32] = recipient_pub_bytes
        .try_into()
        .map_err(|_| "Recipient public key must be 32 bytes".to_string())?;

    let mut rng = UnwrapErr(SysRng);
    let mut ephemeral_private = [0u8; 32];
    rng.fill_bytes(&mut ephemeral_private);
    let ephemeral_public = x25519(ephemeral_private, X25519_BASEPOINT_BYTES);

    let shared_secret = x25519(ephemeral_private, recipient_pub);

    let mut hasher = Sha256::new();
    hasher.update(b"macksie-e2ee-v1");
    hasher.update(shared_secret);
    hasher.update(ephemeral_public);
    let aes_key = hasher.finalize();

    let ephemeral_pub_b64 = STANDARD.encode(ephemeral_public);

    let cipher = Aes256Gcm::new_from_slice(&aes_key)
        .map_err(|e| format!("AES-256-GCM key init failed: {e}"))?;

    let mut nonce_bytes = [0u8; 12];
    rng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let plaintext_bytes = plaintext.as_bytes();
    let ciphertext_with_tag = cipher
        .encrypt(nonce, plaintext_bytes)
        .map_err(|e| format!("AES-256-GCM encryption failed: {e}"))?;

    let tag_start = ciphertext_with_tag.len().saturating_sub(16);
    let (ciphertext, tag) = ciphertext_with_tag.split_at(tag_start);

    Ok(EncryptedPayload {
        protocol_version: 1,
        ephemeral_public_key: ephemeral_pub_b64,
        nonce: STANDARD.encode(nonce_bytes),
        ciphertext: STANDARD.encode(ciphertext),
        tag: STANDARD.encode(tag),
    })
}

pub fn decrypt_e2ee(
    payload: &EncryptedPayload,
    own_exchange_private_key: &[u8; 32],
) -> AppResult<String> {
    let ephemeral_pub_bytes = STANDARD
        .decode(&payload.ephemeral_public_key)
        .map_err(|e| format!("Invalid ephemeral public key: {e}"))?;
    let ephemeral_pub: [u8; 32] = ephemeral_pub_bytes
        .try_into()
        .map_err(|_| "Ephemeral public key must be 32 bytes".to_string())?;

    let shared_secret = x25519(*own_exchange_private_key, ephemeral_pub);

    let mut hasher = Sha256::new();
    hasher.update(b"macksie-e2ee-v1");
    hasher.update(shared_secret);
    hasher.update(ephemeral_pub);
    let aes_key = hasher.finalize();

    let cipher = Aes256Gcm::new_from_slice(&aes_key)
        .map_err(|e| format!("AES-256-GCM key init failed: {e}"))?;

    let nonce_bytes = STANDARD
        .decode(&payload.nonce)
        .map_err(|e| format!("Invalid nonce: {e}"))?;
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext_bytes = STANDARD
        .decode(&payload.ciphertext)
        .map_err(|e| format!("Invalid ciphertext: {e}"))?;
    let tag_bytes = STANDARD
        .decode(&payload.tag)
        .map_err(|e| format!("Invalid tag: {e}"))?;

    let mut ciphertext_with_tag = ciphertext_bytes;
    ciphertext_with_tag.extend_from_slice(&tag_bytes);

    let plaintext_bytes = cipher
        .decrypt(nonce, ciphertext_with_tag.as_ref())
        .map_err(|_| "AES-256-GCM decryption failed or authentication tag mismatch".to_string())?;

    String::from_utf8(plaintext_bytes)
        .map_err(|e| format!("Decrypted payload is not valid UTF-8: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn creates_and_reloads_same_public_key() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("macksie/keys.json");

        let created = load_or_create_device_keys(&path).expect("create key");
        let loaded = load_or_create_device_keys(&path).expect("reload key");

        assert_eq!(created.public_key_base64(), loaded.public_key_base64());
    }

    #[test]
    fn creates_and_reloads_same_exchange_key() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("macksie/keys.json");

        let created = load_or_create_device_keys(&path).expect("create key");
        let loaded = load_or_create_device_keys(&path).expect("reload key");

        assert_eq!(
            created.exchange_public_key_base64(),
            loaded.exchange_public_key_base64()
        );
    }

    #[test]
    fn signs_message_verifiable_with_its_own_public_key() {
        use ed25519_dalek::{Signature, VerifyingKey};

        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");
        let keys = load_or_create_device_keys(&path).expect("create key");

        let message = b"hello macksie";
        let signature_base64 = keys.sign_base64(message);

        let public_key_bytes: [u8; 32] = STANDARD
            .decode(keys.public_key_base64())
            .expect("decode public key")
            .try_into()
            .expect("32 bytes");

        let verifying_key = VerifyingKey::from_bytes(&public_key_bytes).expect("verifying key");

        let signature_bytes = STANDARD.decode(signature_base64).expect("decode signature");

        let signature = Signature::from_slice(&signature_bytes).expect("signature");

        verifying_key
            .verify_strict(message, &signature)
            .expect("signature verifies");
    }

    #[test]
    fn key_file_is_owner_only() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");

        load_or_create_device_keys(&path).expect("create key");

        let mode = fs::metadata(&path)
            .expect("key metadata")
            .permissions()
            .mode()
            & 0o777;

        assert_eq!(mode, 0o600);
    }

    #[test]
    fn corrupted_key_file_returns_error() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");

        fs::write(&path, "{broken json").expect("write broken key");

        let error = match load_or_create_device_keys(&path) {
            Err(error) => error,
            Ok(_) => panic!("Expected corrupted key file to fail"),
        };

        assert!(error.contains("Invalid key file"));
    }

    #[test]
    fn encrypt_decrypt_roundtrip() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");
        let keys = load_or_create_device_keys(&path).expect("create key");

        let plaintext = "Hello from Macksie E2EE!";
        let pub_key_b64 = keys.exchange_public_key_base64();

        let encrypted = encrypt_e2ee(plaintext, &pub_key_b64).expect("encrypt");
        assert_eq!(encrypted.protocol_version, 1);
        assert!(!encrypted.ephemeral_public_key.is_empty());
        assert!(!encrypted.nonce.is_empty());
        assert!(!encrypted.ciphertext.is_empty());
        assert!(!encrypted.tag.is_empty());

        let decrypted = decrypt_e2ee(&encrypted, &keys.exchange_private).expect("decrypt");
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn tampered_ciphertext_fails_authentication() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");
        let keys = load_or_create_device_keys(&path).expect("create key");

        let plaintext = "secret message";
        let pub_key_b64 = keys.exchange_public_key_base64();

        let mut encrypted = encrypt_e2ee(plaintext, &pub_key_b64).expect("encrypt");

        let mut corrupted = STANDARD.decode(&encrypted.ciphertext).expect("decode");
        corrupted[0] ^= 0x01;
        encrypted.ciphertext = STANDARD.encode(corrupted);

        let error = decrypt_e2ee(&encrypted, &keys.exchange_private).expect_err("must fail");
        assert!(error.contains("authentication") || error.contains("decryption"));
    }

    #[test]
    fn wrong_recipient_key_fails_to_decrypt() {
        let dir_a = tempdir().expect("tempdir a");
        let dir_b = tempdir().expect("tempdir b");
        let alice = load_or_create_device_keys(&dir_a.path().join("keys.json")).expect("alice");
        let bob = load_or_create_device_keys(&dir_b.path().join("keys.json")).expect("bob");

        let encrypted =
            encrypt_e2ee("for bob", &bob.exchange_public_key_base64()).expect("encrypt");

        let error = decrypt_e2ee(&encrypted, &alice.exchange_private).expect_err("must fail");
        assert!(error.contains("authentication") || error.contains("decryption"));
    }
}
