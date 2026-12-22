use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload},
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
    io::{Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
};
use x25519_dalek::{X25519_BASEPOINT_BYTES, x25519};
use zeroize::{Zeroize, Zeroizing};

const KEY_FILE_AAD: &[u8] = b"macksie-device-keys-v2";
const KEY_FILE_V3_AAD: &[u8] = b"macksie-device-keys-v3";
const KEY_WRAP_V3_AAD_PREFIX: &str = "macksie-device-key-wrap-v3";
const KEY_PASSPHRASE_ENV: &str = "MACKSIE_KEY_PASSPHRASE";
const ARGON2_MEMORY_KIB: u32 = crate::key_derivation::MEMORY_KIB;
const ARGON2_ITERATIONS: u32 = crate::key_derivation::ITERATIONS;
const ARGON2_PARALLELISM: u32 = crate::key_derivation::PARALLELISM;

#[derive(Debug, Deserialize, Serialize)]
struct StoredDeviceKey {
    version: u8,
    algorithm: String,
    private_key: String,
    #[serde(default)]
    exchange_private_key: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
struct EncryptedDeviceKey {
    version: u8,
    cipher: String,
    kdf: String,
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
    salt: String,
    nonce: String,
    ciphertext: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct KeyWrapSlot {
    id: String,
    kind: String,
    kdf: String,
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
    salt: String,
    nonce: String,
    wrapped_key: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct EncryptedDeviceKeyV3 {
    version: u8,
    cipher: String,
    payload_nonce: String,
    ciphertext: String,
    slots: Vec<KeyWrapSlot>,
}

#[derive(Clone, Copy)]
enum SecretKind {
    Platform,
    Recovery,
    Any,
}

impl SecretKind {
    fn wire_name(self) -> Option<&'static str> {
        match self {
            Self::Platform => Some("platform"),
            Self::Recovery => Some("recovery"),
            Self::Any => None,
        }
    }
}

#[derive(Clone, Debug)]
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
    let (passphrase, kind) = match std::env::var(KEY_PASSPHRASE_ENV) {
        Ok(secret) => (Some(Zeroizing::new(secret)), SecretKind::Any),
        Err(_) => {
            let secret = crate::platform_secret::lookup(base_dir)?;
            if secret.is_none() && key_file_is_encrypted(&path)? {
                return Err(locked_key_message());
            }
            (secret, SecretKind::Platform)
        }
    };
    load_or_create_device_keys_for_kind(&path, passphrase.as_deref().map(String::as_str), kind)
}

fn key_file_is_encrypted(path: &Path) -> AppResult<bool> {
    if !path.exists() {
        return Ok(false);
    }
    // Both supported serializers emit `version` first. Reading only this
    // bounded prefix avoids pulling legacy plaintext private keys into an
    // extra inspection buffer merely to choose a secret provider.
    let mut prefix = String::new();
    fs::File::open(path)
        .map_err(|error| format!("Could not inspect {}: {error}", path.display()))?
        .take(128)
        .read_to_string(&mut prefix)
        .map_err(|error| format!("Could not inspect {}: {error}", path.display()))?;
    Ok([2, 3].into_iter().any(|version| {
        prefix.contains(&format!("\"version\": {version}"))
            || prefix.contains(&format!("\"version\":{version}"))
    }))
}

/// Explicitly provisions the Linux credential store and protects this Core's
/// key file. Existing encrypted keys are verified; plaintext keys are
/// atomically migrated; a missing key file is created encrypted.
pub fn protect_device_keys_with_platform_store(base_dir: Option<&Path>) -> AppResult<()> {
    let secret = platform_wrapping_secret(base_dir)?;
    let path = state_dir(base_dir)?.join("keys.json");
    if path.exists() {
        let text = crate::state_seal::read_to_string(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|error| format!("Invalid key file {}: {error}", path.display()))?;
        match value.get("version").and_then(serde_json::Value::as_u64) {
            Some(3) => {
                load_or_create_device_keys_for_kind(
                    &path,
                    Some(secret.as_str()),
                    SecretKind::Platform,
                )?;
                return Ok(());
            }
            Some(2) => {
                let encrypted: EncryptedDeviceKey = serde_json::from_value(value)
                    .map_err(|error| format!("Invalid encrypted key file: {error}"))?;
                let mut stored = decrypt_stored_key(&encrypted, secret.as_str())?;
                if stored.exchange_private_key.is_none() {
                    let mut rng = UnwrapErr(SysRng);
                    let mut key = [0u8; 32];
                    rng.fill_bytes(&mut key);
                    stored.exchange_private_key = Some(STANDARD.encode(key));
                }
                let migrated = encrypt_stored_key_v3(&stored, secret.as_str(), None)?;
                return write_encrypted_v3(&path, &migrated);
            }
            _ => {}
        }
        encrypt_device_key_file(&path, secret.as_str())?;
        return Ok(());
    }
    load_or_create_device_keys_with_passphrase(&path, Some(secret.as_str()))?;
    Ok(())
}

/// Adds or replaces an independent recovery wrapping slot. The recovery
/// secret can unlock a restored key file without exporting the platform's
/// hardware/keyring secret.
pub fn enable_device_key_recovery(base_dir: Option<&Path>, recovery_secret: &str) -> AppResult<()> {
    let platform_secret = platform_wrapping_secret(base_dir)?;
    enable_device_key_recovery_with_secret(base_dir, platform_secret.as_str(), recovery_secret)
}

pub fn enable_device_key_recovery_with_secret(
    base_dir: Option<&Path>,
    platform_secret: &str,
    recovery_secret: &str,
) -> AppResult<()> {
    validate_recovery_secret(recovery_secret)?;
    let path = state_dir(base_dir)?.join("keys.json");
    if !path.exists() {
        load_or_create_device_keys_for_kind(&path, Some(platform_secret), SecretKind::Platform)?;
    }
    let value: serde_json::Value = serde_json::from_str(
        &crate::state_seal::read_to_string(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?,
    )
    .map_err(|error| format!("Invalid key file {}: {error}", path.display()))?;
    let encrypted = match value.get("version").and_then(serde_json::Value::as_u64) {
        Some(3) => {
            let mut encrypted: EncryptedDeviceKeyV3 = serde_json::from_value(value)
                .map_err(|error| format!("Invalid encrypted key file: {error}"))?;
            validate_key_slots(&encrypted.slots)?;
            let data_key = unwrap_slot_kind(&encrypted.slots, platform_secret, "platform")?;
            encrypted.slots.retain(|slot| slot.kind != "recovery");
            encrypted.slots.push(wrap_data_key(
                &data_key,
                recovery_secret,
                "recovery-v1",
                "recovery",
            )?);
            encrypted
        }
        Some(2) => {
            let legacy: EncryptedDeviceKey = serde_json::from_value(value)
                .map_err(|error| format!("Invalid encrypted key file: {error}"))?;
            let mut stored = decrypt_stored_key(&legacy, platform_secret)?;
            if stored.exchange_private_key.is_none() {
                let mut rng = UnwrapErr(SysRng);
                let mut key = [0u8; 32];
                rng.fill_bytes(&mut key);
                stored.exchange_private_key = Some(STANDARD.encode(key));
            }
            encrypt_stored_key_v3(&stored, platform_secret, Some(recovery_secret))?
        }
        _ => {
            let stored: StoredDeviceKey = serde_json::from_value(value)
                .map_err(|error| format!("Invalid plaintext key file: {error}"))?;
            encrypt_stored_key_v3(&stored, platform_secret, Some(recovery_secret))?
        }
    };
    write_encrypted_v3(&path, &encrypted)
}

/// Rebinds a restored v3 key file to this host's credential store using its
/// independent recovery secret. Signing and exchange keys are unchanged.
pub fn recover_device_keys_to_platform_store(
    base_dir: Option<&Path>,
    recovery_secret: &str,
) -> AppResult<()> {
    let platform_secret = platform_wrapping_secret(base_dir)?;
    recover_device_keys_with_secret(base_dir, platform_secret.as_str(), recovery_secret)
}

fn platform_wrapping_secret(base_dir: Option<&Path>) -> AppResult<Zeroizing<String>> {
    if let Ok(secret) = std::env::var(KEY_PASSPHRASE_ENV) {
        if secret.is_empty() {
            return Err(format!("{KEY_PASSPHRASE_ENV} must not be empty"));
        }
        return Ok(Zeroizing::new(secret));
    }
    crate::platform_secret::provision(base_dir)
}

pub fn recover_device_keys_with_secret(
    base_dir: Option<&Path>,
    platform_secret: &str,
    recovery_secret: &str,
) -> AppResult<()> {
    validate_recovery_secret(recovery_secret)?;
    let path = state_dir(base_dir)?.join("keys.json");
    let value: serde_json::Value = serde_json::from_str(
        &crate::state_seal::read_to_string(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?,
    )
    .map_err(|error| format!("Invalid key file {}: {error}", path.display()))?;
    let mut encrypted: EncryptedDeviceKeyV3 = serde_json::from_value(value)
        .map_err(|_| "Recovery requires a v3 multi-slot key file".to_string())?;
    validate_key_slots(&encrypted.slots)?;
    decrypt_stored_key_v3(&encrypted, recovery_secret, SecretKind::Recovery)?;
    let data_key = unwrap_slot_kind(&encrypted.slots, recovery_secret, "recovery")?;
    encrypted.slots.retain(|slot| slot.kind != "platform");
    encrypted.slots.insert(
        0,
        wrap_data_key(&data_key, platform_secret, "platform-v1", "platform")?,
    );
    write_encrypted_v3(&path, &encrypted)
}

fn validate_recovery_secret(secret: &str) -> AppResult<()> {
    if secret.chars().count() < 12 {
        return Err("Recovery passphrase must contain at least 12 characters".to_string());
    }
    if secret.len() > 1024 {
        return Err("Recovery passphrase is too long".to_string());
    }
    Ok(())
}

/// Loads device keys with a secret supplied by an embedding host. The host
/// remains responsible for protecting the secret (for example, Android
/// Keystore); Core uses it only to unwrap `keys.json` in memory.
pub fn load_device_keys_with_secret(
    base_dir: Option<&Path>,
    passphrase: &str,
) -> AppResult<DeviceKeys> {
    let path = state_dir(base_dir)?.join("keys.json");
    load_or_create_device_keys_for_kind(&path, Some(passphrase), SecretKind::Platform)
}

#[cfg(test)]
pub(crate) fn load_or_create_device_keys(path: &Path) -> AppResult<DeviceKeys> {
    load_or_create_device_keys_with_passphrase(path, None)
}

fn load_or_create_device_keys_with_passphrase(
    path: &Path,
    passphrase: Option<&str>,
) -> AppResult<DeviceKeys> {
    load_or_create_device_keys_for_kind(path, passphrase, SecretKind::Platform)
}

fn load_or_create_device_keys_for_kind(
    path: &Path,
    passphrase: Option<&str>,
    secret_kind: SecretKind,
) -> AppResult<DeviceKeys> {
    if path.exists() {
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Could not secure {}: {error}", path.display()))?;

        let text = crate::state_seal::read_to_string(path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|error| format!("Invalid key file {}: {error}", path.display()))?;
        let version = value.get("version").and_then(serde_json::Value::as_u64);
        if version == Some(3) {
            let encrypted: EncryptedDeviceKeyV3 =
                serde_json::from_value(value).map_err(|error| {
                    format!("Invalid encrypted key file {}: {error}", path.display())
                })?;
            let passphrase = passphrase.ok_or_else(locked_key_message)?;
            let stored = decrypt_stored_key_v3(&encrypted, passphrase, secret_kind)?;
            return device_keys_from_stored(stored, Some(path));
        }
        if version == Some(2) {
            let encrypted: EncryptedDeviceKey = serde_json::from_value(value).map_err(|error| {
                format!("Invalid encrypted key file {}: {error}", path.display())
            })?;
            let passphrase = passphrase.ok_or_else(locked_key_message)?;
            let stored = decrypt_stored_key(&encrypted, passphrase)?;
            return device_keys_from_stored(stored, Some(path));
        }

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

        if let Some(passphrase) = passphrase {
            let complete = StoredDeviceKey {
                version: 1,
                algorithm: "ed25519".to_string(),
                private_key: private_key_str,
                exchange_private_key: Some(STANDARD.encode(exchange_private)),
            };
            let encrypted = encrypt_stored_key_v3(&complete, passphrase, None)?;
            write_encrypted_v3(path, &encrypted)?;
        } else if needs_save {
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

    let text = if let Some(passphrase) = passphrase {
        let encrypted = encrypt_stored_key_v3(&stored, passphrase, None)?;
        serde_json::to_string_pretty(&encrypted)
            .map_err(|error| format!("Could not serialize encrypted device key: {error}"))?
    } else {
        serde_json::to_string_pretty(&stored)
            .map_err(|error| format!("Could not serialize device key: {error}"))?
    };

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

fn device_keys_from_stored(stored: StoredDeviceKey, path: Option<&Path>) -> AppResult<DeviceKeys> {
    if stored.version != 1 || stored.algorithm != "ed25519" {
        return Err("Unsupported decrypted key payload".to_string());
    }
    let private_key_str = stored.private_key.clone();
    let mut signing: Vec<u8> = STANDARD
        .decode(&private_key_str)
        .map_err(|error| format!("Invalid private key encoding: {error}"))?;
    let signing_bytes: [u8; 32] = signing
        .as_slice()
        .try_into()
        .map_err(|_| "Private key must contain exactly 32 bytes".to_string())?;
    signing.zeroize();
    let exchange_private: [u8; 32] = match stored.exchange_private_key {
        Some(enc) => {
            let mut exchange: Vec<u8> = STANDARD
                .decode(enc)
                .map_err(|error| format!("Invalid exchange key encoding: {error}"))?;
            let bytes: [u8; 32] = exchange
                .as_slice()
                .try_into()
                .map_err(|_| "Exchange key must contain exactly 32 bytes".to_string())?;
            exchange.zeroize();
            bytes
        }
        None => {
            let path = path
                .ok_or_else(|| "Encrypted key payload is missing the exchange key".to_string())?;
            let mut rng = UnwrapErr(SysRng);
            let mut key = [0u8; 32];
            rng.fill_bytes(&mut key);
            let mut stored = stored;
            stored.exchange_private_key = Some(STANDARD.encode(key));
            let text = serde_json::to_string_pretty(&stored)
                .map_err(|error| format!("Could not serialize device key: {error}"))?;
            let mut file = OpenOptions::new()
                .write(true)
                .truncate(true)
                .open(path)
                .map_err(|error| format!("Could not open {}: {error}", path.display()))?;
            file.write_all(format!("{text}\n").as_bytes())
                .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
            key
        }
    };
    Ok(DeviceKeys {
        signing_key: SigningKey::from_bytes(&signing_bytes),
        exchange_private,
    })
}

fn derive_wrapping_key(
    passphrase: &str,
    salt: &[u8],
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
) -> AppResult<Zeroizing<[u8; 32]>> {
    crate::key_derivation::derive_argon2id(passphrase, salt, memory_kib, iterations, parallelism)
}

fn locked_key_message() -> String {
    format!(
        "Device keys are locked; unlock the platform credential store or provide {KEY_PASSPHRASE_ENV} through a process secret provider"
    )
}

fn encrypt_stored_key_v3(
    stored: &StoredDeviceKey,
    platform_secret: &str,
    recovery_secret: Option<&str>,
) -> AppResult<EncryptedDeviceKeyV3> {
    if stored.version != 1 || stored.algorithm != "ed25519" {
        return Err("Unsupported plaintext device-key format".to_string());
    }
    let mut rng = UnwrapErr(SysRng);
    let mut data_key = Zeroizing::new([0_u8; 32]);
    let mut payload_nonce = [0_u8; 12];
    rng.fill_bytes(data_key.as_mut());
    rng.fill_bytes(&mut payload_nonce);
    let cipher = Aes256Gcm::new_from_slice(data_key.as_ref())
        .map_err(|error| format!("Could not initialize device-key encryption: {error}"))?;
    let plaintext = Zeroizing::new(
        serde_json::to_vec(stored)
            .map_err(|error| format!("Could not serialize device keys: {error}"))?,
    );
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&payload_nonce),
            Payload {
                msg: plaintext.as_slice(),
                aad: KEY_FILE_V3_AAD,
            },
        )
        .map_err(|_| "Device-key encryption failed".to_string())?;
    let mut slots = vec![wrap_data_key(
        &data_key,
        platform_secret,
        "platform-v1",
        "platform",
    )?];
    if let Some(recovery_secret) = recovery_secret {
        slots.push(wrap_data_key(
            &data_key,
            recovery_secret,
            "recovery-v1",
            "recovery",
        )?);
    }
    Ok(EncryptedDeviceKeyV3 {
        version: 3,
        cipher: "aes-256-gcm".to_string(),
        payload_nonce: STANDARD.encode(payload_nonce),
        ciphertext: STANDARD.encode(ciphertext),
        slots,
    })
}

fn wrap_data_key(
    data_key: &[u8; 32],
    secret: &str,
    id: &str,
    kind: &str,
) -> AppResult<KeyWrapSlot> {
    let mut rng = UnwrapErr(SysRng);
    let mut salt = [0_u8; 16];
    let mut nonce = [0_u8; 12];
    rng.fill_bytes(&mut salt);
    rng.fill_bytes(&mut nonce);
    let wrapping_key = derive_wrapping_key(
        secret,
        &salt,
        ARGON2_MEMORY_KIB,
        ARGON2_ITERATIONS,
        ARGON2_PARALLELISM,
    )?;
    let cipher = Aes256Gcm::new_from_slice(wrapping_key.as_ref())
        .map_err(|error| format!("Could not initialize key-slot wrapping: {error}"))?;
    let aad = format!("{KEY_WRAP_V3_AAD_PREFIX}\nid:{id}\nkind:{kind}");
    let wrapped_key = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: data_key,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| "Device-key slot wrapping failed".to_string())?;
    Ok(KeyWrapSlot {
        id: id.to_string(),
        kind: kind.to_string(),
        kdf: "argon2id-v1".to_string(),
        memory_kib: ARGON2_MEMORY_KIB,
        iterations: ARGON2_ITERATIONS,
        parallelism: ARGON2_PARALLELISM,
        salt: STANDARD.encode(salt),
        nonce: STANDARD.encode(nonce),
        wrapped_key: STANDARD.encode(wrapped_key),
    })
}

fn validate_key_slots(slots: &[KeyWrapSlot]) -> AppResult<()> {
    if slots.is_empty() || slots.len() > 4 {
        return Err("Encrypted device keys require one to four wrapping slots".to_string());
    }
    let mut ids = std::collections::HashSet::new();
    let mut kinds = std::collections::HashSet::new();
    for slot in slots {
        if !ids.insert(slot.id.as_str()) || !kinds.insert(slot.kind.as_str()) {
            return Err("Encrypted device-key wrapping slots must be unique".to_string());
        }
        if !matches!(slot.kind.as_str(), "platform" | "recovery") || slot.kdf != "argon2id-v1" {
            return Err("Unsupported device-key wrapping slot".to_string());
        }
        if slot.memory_kib != ARGON2_MEMORY_KIB
            || slot.iterations != ARGON2_ITERATIONS
            || slot.parallelism != ARGON2_PARALLELISM
        {
            return Err("Unsupported Argon2id parameters".to_string());
        }
        let salt = STANDARD
            .decode(&slot.salt)
            .map_err(|error| format!("Invalid key-slot salt encoding: {error}"))?;
        let nonce = STANDARD
            .decode(&slot.nonce)
            .map_err(|error| format!("Invalid key-slot nonce encoding: {error}"))?;
        let wrapped = STANDARD
            .decode(&slot.wrapped_key)
            .map_err(|error| format!("Invalid wrapped-key encoding: {error}"))?;
        if salt.len() != 16 || nonce.len() != 12 || wrapped.len() != 48 {
            return Err("Invalid device-key wrapping slot lengths".to_string());
        }
    }
    Ok(())
}

fn unwrap_data_key(slot: &KeyWrapSlot, secret: &str) -> AppResult<Zeroizing<[u8; 32]>> {
    let salt = STANDARD
        .decode(&slot.salt)
        .map_err(|_| locked_key_message())?;
    let nonce = STANDARD
        .decode(&slot.nonce)
        .map_err(|_| locked_key_message())?;
    let wrapped = STANDARD
        .decode(&slot.wrapped_key)
        .map_err(|_| locked_key_message())?;
    let wrapping_key = derive_wrapping_key(
        secret,
        &salt,
        slot.memory_kib,
        slot.iterations,
        slot.parallelism,
    )?;
    let cipher = Aes256Gcm::new_from_slice(wrapping_key.as_ref())
        .map_err(|error| format!("Could not initialize key-slot unwrapping: {error}"))?;
    let aad = format!(
        "{KEY_WRAP_V3_AAD_PREFIX}\nid:{}\nkind:{}",
        slot.id, slot.kind
    );
    let mut plaintext = Zeroizing::new(
        cipher
            .decrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: &wrapped,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| locked_key_message())?,
    );
    let key: [u8; 32] = plaintext
        .as_slice()
        .try_into()
        .map_err(|_| "Invalid unwrapped device data-key length".to_string())?;
    plaintext.zeroize();
    Ok(Zeroizing::new(key))
}

fn unwrap_slot_kind(
    slots: &[KeyWrapSlot],
    secret: &str,
    kind: &str,
) -> AppResult<Zeroizing<[u8; 32]>> {
    let slot = slots
        .iter()
        .find(|slot| slot.kind == kind)
        .ok_or_else(|| format!("Device keys have no {kind} wrapping slot"))?;
    unwrap_data_key(slot, secret)
}

fn write_encrypted_v3(path: &Path, encrypted: &EncryptedDeviceKeyV3) -> AppResult<()> {
    let serialized = serde_json::to_string_pretty(encrypted)
        .map_err(|error| format!("Could not serialize encrypted device keys: {error}"))?;
    write_private_file_atomic(path, format!("{serialized}\n"))
}

fn decrypt_stored_key_v3(
    encrypted: &EncryptedDeviceKeyV3,
    secret: &str,
    secret_kind: SecretKind,
) -> AppResult<StoredDeviceKey> {
    if encrypted.version != 3 || encrypted.cipher != "aes-256-gcm" {
        return Err("Unsupported encrypted device-key format".to_string());
    }
    validate_key_slots(&encrypted.slots)?;
    let desired = secret_kind.wire_name();
    let mut data_key = None;
    for slot in encrypted
        .slots
        .iter()
        .filter(|slot| desired.is_none_or(|kind| slot.kind == kind))
    {
        if let Ok(key) = unwrap_data_key(slot, secret) {
            data_key = Some(key);
            break;
        }
    }
    let data_key = data_key.ok_or_else(locked_key_message)?;
    let nonce = STANDARD
        .decode(&encrypted.payload_nonce)
        .map_err(|error| format!("Invalid device-key payload nonce: {error}"))?;
    let ciphertext = STANDARD
        .decode(&encrypted.ciphertext)
        .map_err(|error| format!("Invalid device-key payload encoding: {error}"))?;
    if nonce.len() != 12 {
        return Err("Invalid device-key payload nonce length".to_string());
    }
    let cipher = Aes256Gcm::new_from_slice(data_key.as_ref())
        .map_err(|error| format!("Could not initialize device-key decryption: {error}"))?;
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: &ciphertext,
                    aad: KEY_FILE_V3_AAD,
                },
            )
            .map_err(|_| "Device-key payload was tampered".to_string())?,
    );
    serde_json::from_slice(plaintext.as_slice())
        .map_err(|error| format!("Decrypted device-key payload is invalid: {error}"))
}

#[cfg(test)]
fn encrypt_stored_key(stored: &StoredDeviceKey, passphrase: &str) -> AppResult<EncryptedDeviceKey> {
    if stored.version != 1 || stored.algorithm != "ed25519" {
        return Err("Unsupported plaintext device-key format".to_string());
    }
    let mut rng = UnwrapErr(SysRng);
    let mut salt = [0_u8; 16];
    let mut nonce_bytes = [0_u8; 12];
    rng.fill_bytes(&mut salt);
    rng.fill_bytes(&mut nonce_bytes);
    let key = derive_wrapping_key(
        passphrase,
        &salt,
        ARGON2_MEMORY_KIB,
        ARGON2_ITERATIONS,
        ARGON2_PARALLELISM,
    )?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|error| format!("Could not initialize key wrapper: {error}"))?;
    let mut plaintext = Zeroizing::new(
        serde_json::to_vec(stored)
            .map_err(|error| format!("Could not serialize device keys: {error}"))?,
    );
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: plaintext.as_slice(),
                aad: KEY_FILE_AAD,
            },
        )
        .map_err(|_| "Device-key encryption failed".to_string())?;
    plaintext.zeroize();
    Ok(EncryptedDeviceKey {
        version: 2,
        cipher: "aes-256-gcm".to_string(),
        kdf: "argon2id-v1".to_string(),
        memory_kib: ARGON2_MEMORY_KIB,
        iterations: ARGON2_ITERATIONS,
        parallelism: ARGON2_PARALLELISM,
        salt: STANDARD.encode(salt),
        nonce: STANDARD.encode(nonce_bytes),
        ciphertext: STANDARD.encode(ciphertext),
    })
}

fn decrypt_stored_key(
    encrypted: &EncryptedDeviceKey,
    passphrase: &str,
) -> AppResult<StoredDeviceKey> {
    if encrypted.version != 2 || encrypted.cipher != "aes-256-gcm" || encrypted.kdf != "argon2id-v1"
    {
        return Err("Unsupported encrypted device-key format".to_string());
    }
    let salt = STANDARD
        .decode(&encrypted.salt)
        .map_err(|error| format!("Invalid key salt encoding: {error}"))?;
    let nonce = STANDARD
        .decode(&encrypted.nonce)
        .map_err(|error| format!("Invalid key nonce encoding: {error}"))?;
    if salt.len() != 16 || nonce.len() != 12 {
        return Err("Invalid encrypted device-key salt or nonce length".to_string());
    }
    let ciphertext = STANDARD
        .decode(&encrypted.ciphertext)
        .map_err(|error| format!("Invalid key ciphertext encoding: {error}"))?;
    let key = derive_wrapping_key(
        passphrase,
        &salt,
        encrypted.memory_kib,
        encrypted.iterations,
        encrypted.parallelism,
    )?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|error| format!("Could not initialize key wrapper: {error}"))?;
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: &ciphertext,
                    aad: KEY_FILE_AAD,
                },
            )
            .map_err(|_| {
                "Device keys remain locked: wrong passphrase or tampered file".to_string()
            })?,
    );
    serde_json::from_slice(plaintext.as_slice())
        .map_err(|error| format!("Decrypted device-key payload is invalid: {error}"))
}

pub fn encrypt_device_key_file(path: &Path, passphrase: &str) -> AppResult<()> {
    let text = crate::state_seal::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid key file {}: {error}", path.display()))?;
    if matches!(
        value.get("version").and_then(serde_json::Value::as_u64),
        Some(2) | Some(3)
    ) {
        return Err("Device key file is already encrypted".to_string());
    }
    let mut stored: StoredDeviceKey = serde_json::from_value(value)
        .map_err(|error| format!("Invalid plaintext key file: {error}"))?;
    if stored.exchange_private_key.is_none() {
        let mut rng = UnwrapErr(SysRng);
        let mut key = [0u8; 32];
        rng.fill_bytes(&mut key);
        stored.exchange_private_key = Some(STANDARD.encode(key));
        let text = serde_json::to_string_pretty(&stored)
            .map_err(|error| format!("Could not serialize device key: {error}"))?;
        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(path)
            .map_err(|error| format!("Could not open {}: {error}", path.display()))?;
        file.write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
    }
    let encrypted = encrypt_stored_key_v3(&stored, passphrase, None)?;
    write_encrypted_v3(path, &encrypted)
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
    fn key_format_probe_distinguishes_locked_and_legacy_files() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");
        fs::write(&path, "{\"version\":1,\"private_key\":\"not-inspected\"}").unwrap();
        assert!(!key_file_is_encrypted(&path).unwrap());
        fs::write(&path, "{\"version\":2,\"ciphertext\":\"opaque\"}").unwrap();
        assert!(key_file_is_encrypted(&path).unwrap());
    }

    #[test]
    fn explicit_migration_encrypts_keys_without_changing_identity() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");
        let original = load_or_create_device_keys(&path).expect("create plaintext keys");
        let original_public = original.public_key_base64();
        let original_exchange = original.exchange_public_key_base64();

        encrypt_device_key_file(&path, "correct horse battery staple").expect("encrypt keys");

        let encrypted_text =
            crate::state_seal::read_to_string(&path).expect("read encrypted key file");
        let encrypted: EncryptedDeviceKeyV3 =
            serde_json::from_str(&encrypted_text).expect("encrypted key document");
        assert_eq!(encrypted.version, 3);
        assert_eq!(encrypted.slots.len(), 1);
        assert!(!encrypted_text.contains("private_key"));
        assert!(!encrypted_text.contains("exchange_private_key"));
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );

        let locked = match load_or_create_device_keys_with_passphrase(&path, None) {
            Err(error) => error,
            Ok(_) => panic!("encrypted keys require a secret"),
        };
        assert!(locked.contains("locked"));

        let loaded =
            load_or_create_device_keys_with_passphrase(&path, Some("correct horse battery staple"))
                .expect("unlock keys");
        assert_eq!(loaded.public_key_base64(), original_public);
        assert_eq!(loaded.exchange_public_key_base64(), original_exchange);
    }

    #[test]
    fn encrypted_key_creation_honors_the_supplied_secret() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");

        let created = load_or_create_device_keys_with_passphrase(&path, Some("creation secret"))
            .expect("create encrypted keys");
        let document: serde_json::Value =
            serde_json::from_str(&crate::state_seal::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(document["version"], 3);
        assert!(document.get("private_key").is_none());

        let loaded = load_or_create_device_keys_with_passphrase(&path, Some("creation secret"))
            .expect("reload encrypted keys");
        assert_eq!(created.public_key_base64(), loaded.public_key_base64());
    }

    #[test]
    fn host_credential_migrates_legacy_plaintext_without_rotating_identity() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");
        let legacy = load_or_create_device_keys_with_passphrase(&path, None)
            .expect("create legacy plaintext keys");
        let signing = legacy.public_key_base64();
        let exchange = legacy.exchange_public_key_base64();

        let migrated =
            load_or_create_device_keys_with_passphrase(&path, Some("systemd host credential"))
                .expect("migrate with host credential");
        let document: serde_json::Value =
            serde_json::from_str(&crate::state_seal::read_to_string(&path).unwrap()).unwrap();

        assert_eq!(document["version"], 3);
        assert!(document.get("private_key").is_none());
        assert_eq!(migrated.public_key_base64(), signing);
        assert_eq!(migrated.exchange_public_key_base64(), exchange);
    }

    #[test]
    fn wrong_secret_and_tampering_leave_keys_locked() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");
        load_or_create_device_keys_with_passphrase(&path, Some("right secret"))
            .expect("create encrypted keys");

        let wrong = match load_or_create_device_keys_with_passphrase(&path, Some("wrong secret")) {
            Err(error) => error,
            Ok(_) => panic!("wrong secret must fail"),
        };
        assert!(wrong.contains("locked"));

        let mut encrypted: EncryptedDeviceKeyV3 =
            serde_json::from_str(&crate::state_seal::read_to_string(&path).unwrap()).unwrap();
        let mut ciphertext = STANDARD.decode(&encrypted.ciphertext).unwrap();
        ciphertext[0] ^= 1;
        encrypted.ciphertext = STANDARD.encode(ciphertext);
        write_private_file_atomic(&path, serde_json::to_vec(&encrypted).unwrap()).unwrap();

        let tampered = match load_or_create_device_keys_with_passphrase(&path, Some("right secret"))
        {
            Err(error) => error,
            Ok(_) => panic!("tampered keys must fail"),
        };
        assert!(tampered.contains("tampered"));
    }

    #[test]
    fn rejects_changed_kdf_cost_before_unlocking() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");
        load_or_create_device_keys_with_passphrase(&path, Some("right secret"))
            .expect("create encrypted keys");
        let mut encrypted: EncryptedDeviceKeyV3 =
            serde_json::from_str(&crate::state_seal::read_to_string(&path).unwrap()).unwrap();
        encrypted.slots[0].memory_kib = u32::MAX;
        write_private_file_atomic(&path, serde_json::to_vec(&encrypted).unwrap()).unwrap();

        let error = match load_or_create_device_keys_with_passphrase(&path, Some("right secret")) {
            Err(error) => error,
            Ok(_) => panic!("unbounded KDF cost must fail"),
        };
        assert!(error.contains("Unsupported Argon2id parameters"));
    }

    #[test]
    fn v3_platform_and_recovery_slots_unlock_the_same_identity() {
        let directory = tempdir().unwrap();
        let plaintext_path = directory.path().join("plaintext.json");
        let encrypted_path = directory.path().join("encrypted.json");
        let original = load_or_create_device_keys(&plaintext_path).unwrap();
        let stored: StoredDeviceKey =
            serde_json::from_str(&crate::state_seal::read_to_string(&plaintext_path).unwrap())
                .unwrap();
        let encrypted =
            encrypt_stored_key_v3(&stored, "platform secret", Some("recovery words")).unwrap();
        write_encrypted_v3(&encrypted_path, &encrypted).unwrap();

        let platform = load_or_create_device_keys_for_kind(
            &encrypted_path,
            Some("platform secret"),
            SecretKind::Platform,
        )
        .unwrap();
        let recovery = load_or_create_device_keys_for_kind(
            &encrypted_path,
            Some("recovery words"),
            SecretKind::Recovery,
        )
        .unwrap();
        assert_eq!(platform.public_key_base64(), original.public_key_base64());
        assert_eq!(recovery.public_key_base64(), original.public_key_base64());
        assert_eq!(
            recovery.exchange_public_key_base64(),
            original.exchange_public_key_base64()
        );
    }

    #[test]
    fn recovery_rebinds_only_the_platform_slot() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("keys.json");
        let stored = StoredDeviceKey {
            version: 1,
            algorithm: "ed25519".to_string(),
            private_key: STANDARD.encode([7_u8; 32]),
            exchange_private_key: Some(STANDARD.encode([9_u8; 32])),
        };
        let mut encrypted =
            encrypt_stored_key_v3(&stored, "old platform", Some("recovery words")).unwrap();
        let payload_before = encrypted.ciphertext.clone();
        let data_key = unwrap_slot_kind(&encrypted.slots, "recovery words", "recovery").unwrap();
        encrypted.slots.retain(|slot| slot.kind != "platform");
        encrypted.slots.insert(
            0,
            wrap_data_key(&data_key, "new platform", "platform-v1", "platform").unwrap(),
        );
        write_encrypted_v3(&path, &encrypted).unwrap();

        assert_eq!(encrypted.ciphertext, payload_before);
        assert!(
            load_or_create_device_keys_for_kind(&path, Some("old platform"), SecretKind::Platform)
                .is_err()
        );
        assert!(
            load_or_create_device_keys_for_kind(&path, Some("new platform"), SecretKind::Platform)
                .is_ok()
        );
        assert!(
            load_or_create_device_keys_for_kind(
                &path,
                Some("recovery words"),
                SecretKind::Recovery
            )
            .is_ok()
        );
    }

    #[test]
    fn public_recovery_workflow_preserves_identity_across_platforms() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("keys.json");
        let original = load_or_create_device_keys_for_kind(
            &path,
            Some("first platform"),
            SecretKind::Platform,
        )
        .unwrap();

        enable_device_key_recovery_with_secret(
            Some(directory.path()),
            "first platform",
            "twelve recovery words",
        )
        .unwrap();
        recover_device_keys_with_secret(
            Some(directory.path()),
            "second platform",
            "twelve recovery words",
        )
        .unwrap();

        assert!(
            load_or_create_device_keys_for_kind(
                &path,
                Some("first platform"),
                SecretKind::Platform
            )
            .is_err()
        );
        let rebound = load_or_create_device_keys_for_kind(
            &path,
            Some("second platform"),
            SecretKind::Platform,
        )
        .unwrap();
        assert_eq!(rebound.public_key_base64(), original.public_key_base64());
        assert_eq!(
            rebound.exchange_public_key_base64(),
            original.exchange_public_key_base64()
        );
    }

    #[test]
    fn legacy_v2_encrypted_keys_remain_readable() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("keys.json");
        let stored = StoredDeviceKey {
            version: 1,
            algorithm: "ed25519".to_string(),
            private_key: STANDARD.encode([3_u8; 32]),
            exchange_private_key: Some(STANDARD.encode([4_u8; 32])),
        };
        let encrypted = encrypt_stored_key(&stored, "legacy secret").unwrap();
        write_private_file_atomic(&path, serde_json::to_vec(&encrypted).unwrap()).unwrap();
        let loaded =
            load_or_create_device_keys_with_passphrase(&path, Some("legacy secret")).unwrap();
        assert_eq!(
            loaded.public_key_base64(),
            STANDARD.encode(
                SigningKey::from_bytes(&[3_u8; 32])
                    .verifying_key()
                    .to_bytes()
            )
        );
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

    /// Regression test for the exchange-key migration (see
    /// docs/KEY_ENVELOPE_INVESTIGATION.md, 2026-08-02). The loader has
    /// two code paths:
    ///
    ///   * The v1/v2 plaintext path (`load_or_create_device_keys_for_kind`
    ///     around line 380) auto-generates a fresh 32-byte exchange key
    ///     when `exchange_private_key` is `None`, writes the completed
    ///     payload back to disk, and returns a valid `DeviceKeys`. This
    ///     is the migration path: an older file without an exchange key
    ///     is silently upgraded on first read.
    ///
    ///   * The v3 decrypted path (`device_keys_from_stored` at line
    ///     478) is stricter: a decrypted payload without an exchange
    ///     key fails closed with "Encrypted key payload is missing
    ///     the exchange key". This is the fail-closed path.
    ///
    /// This test constructs a v1 plaintext payload without an
    /// exchange key and asserts that the v1 path auto-generates one
    /// and persists it. A companion test exercises the v3 fail-closed
    /// path.
    #[test]
    fn v1_payload_without_exchange_key_is_auto_migrated_and_persisted() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");

        // A v1-format payload with the signing key but no
        // exchange_private_key. The signing key is 32 random bytes
        // base64-encoded (32 bytes → 44 chars with padding).
        let v1_payload = serde_json::json!({
            "version": 1,
            "algorithm": "ed25519",
            "private_key": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="
        });
        fs::write(&path, v1_payload.to_string()).expect("write v1 payload");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("secure file");

        // First load: the v1 path auto-generates an exchange key,
        // writes the completed payload back to disk, and returns a
        // valid DeviceKeys with both keys populated.
        let first = load_or_create_device_keys(&path).expect("v1 payload must auto-migrate");
        assert!(!first.exchange_public_key_base64().is_empty());

        // The on-disk file now has the exchange_private_key populated.
        let read_back: serde_json::Value =
            serde_json::from_str(&crate::state_seal::read_to_string(&path).expect("read back"))
                .expect("parse on-disk JSON");
        assert!(
            read_back.get("exchange_private_key").is_some(),
            "v1 auto-migration must persist the generated exchange key"
        );

        // Second load: the completed file loads cleanly and yields the
        // same exchange public key as the first load (the generated
        // key was preserved, not regenerated).
        let second = load_or_create_device_keys(&path).expect("reload");
        assert_eq!(
            first.exchange_public_key_base64(),
            second.exchange_public_key_base64(),
            "reload must yield the same exchange key that was auto-generated"
        );
        assert_eq!(
            first.public_key_base64(),
            second.public_key_base64(),
            "reload must yield the same signing key"
        );
    }

    /// Companion to the regression test above: the v3 decrypted path
    /// is strict. A decrypted StoredDeviceKey without an exchange key
    /// fails closed with the specific message the Home app reported.
    ///
    /// We cannot easily construct a v3 encrypted payload without the
    /// passphrase machinery, so this test exercises
    /// `device_keys_from_stored` directly — that is the function that
    /// produces the fail-closed error on the v3 path.
    #[test]
    fn device_keys_from_stored_fails_closed_when_exchange_key_is_missing() {
        let stored = StoredDeviceKey {
            version: 1,
            algorithm: "ed25519".to_string(),
            private_key: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".to_string(),
            exchange_private_key: None,
        };

        let error = device_keys_from_stored(stored, None)
            .expect_err("must fail closed when exchange key is missing and no path given");
        assert_eq!(
            error, "Encrypted key payload is missing the exchange key",
            "the v3 fail-closed message is the specific one the Home app reported; \
             changing this message without updating the regression test \
             means the Home-app bug could regress silently"
        );
    }

    /// Regression test: a v3 encrypted payload whose inner
    /// StoredDeviceKey lacks the exchange key is auto-healed on
    /// load. The signing identity is preserved; only the missing
    /// exchange key is generated fresh and persisted.
    #[test]
    fn v3_payload_without_exchange_key_is_auto_migrated_and_persisted() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");

        // Create a v3 encrypted file whose inner StoredDeviceKey
        // has no exchange_private_key. We do this by writing a
        // plaintext StoredDeviceKey without the exchange key, then
        // encrypting it to v3 with a known passphrase.
        let plaintext = StoredDeviceKey {
            version: 1,
            algorithm: "ed25519".to_string(),
            private_key: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".to_string(),
            exchange_private_key: None,
        };
        let encrypted = encrypt_stored_key_v3(&plaintext, "test-passphrase", None)
            .expect("encrypt v3 without exchange key");
        let text = serde_json::to_string_pretty(&encrypted).expect("serialize encrypted v3");
        fs::write(&path, text).expect("write v3 payload without exchange key");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("secure file");

        // Decrypt the v3 file to get the inner StoredDeviceKey, then
        // pass it to device_keys_from_stored with the path. The
        // function should detect the missing exchange key, generate a
        // fresh one, persist it as plaintext v1, and return valid DeviceKeys.
        let encrypted_value: serde_json::Value = serde_json::from_str(
            &crate::state_seal::read_to_string(&path).expect("read v3 payload"),
        )
        .expect("parse v3 payload as JSON");
        let encrypted_v3: EncryptedDeviceKeyV3 =
            serde_json::from_value(encrypted_value).expect("parse as EncryptedDeviceKeyV3");
        let passphrase = "test-passphrase";
        let stored = decrypt_stored_key_v3(&encrypted_v3, passphrase, SecretKind::Platform)
            .expect("decrypt v3 payload");

        let first = device_keys_from_stored(stored, Some(&path))
            .expect("v3 payload must auto-migrate when path is provided");
        assert!(!first.exchange_public_key_base64().is_empty());

        // After auto-migration the file is rewritten as a plaintext
        // v1 StoredDeviceKey (not re-encrypted). Verify the exchange
        // key is present in the on-disk plaintext.
        let read_back: serde_json::Value =
            serde_json::from_str(&crate::state_seal::read_to_string(&path).expect("read back"))
                .expect("parse on-disk JSON");
        assert!(
            read_back.get("exchange_private_key").is_some(),
            "v3 auto-migration must persist the generated exchange key"
        );

        // Second load: the completed file is now a plaintext v1
        // StoredDeviceKey. Read and parse it directly, then pass it
        // to device_keys_from_stored again.
        let stored2: StoredDeviceKey = serde_json::from_str(
            &crate::state_seal::read_to_string(&path).expect("read plaintext v1 again"),
        )
        .expect("parse plaintext v1 StoredDeviceKey again");

        let second =
            device_keys_from_stored(stored2, Some(&path)).expect("reload plaintext v1 payload");
        assert_eq!(
            first.exchange_public_key_base64(),
            second.exchange_public_key_base64(),
            "reload must yield the same exchange key that was auto-generated"
        );
        assert_eq!(
            first.public_key_base64(),
            second.public_key_base64(),
            "reload must yield the same signing key"
        );
    }

    /// Regression test: `encrypt_device_key_file` fills in a missing
    /// exchange key on a legacy v1 plaintext file before encrypting to
    /// v3. This is the fix for the bug where `encrypt_device_key_file`
    /// would encrypt a v1 payload without an exchange key, producing a
    /// v3 file that fails closed on the next load.
    #[test]
    fn encrypt_device_key_file_fills_missing_exchange_key() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");

        // A v1 plaintext payload with the signing key but no
        // exchange_private_key — the exact format that existed before
        // commit 2dbe054.
        let v1_payload = serde_json::json!({
            "version": 1,
            "algorithm": "ed25519",
            "private_key": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="
        });
        fs::write(&path, v1_payload.to_string()).expect("write v1 payload");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("secure file");

        // Encrypt the file. The fix ensures the missing exchange key
        // is generated and persisted before encryption.
        encrypt_device_key_file(&path, "test-passphrase")
            .expect("encrypt should fill missing exchange key");

        // The resulting v3 file must load successfully and contain a
        // valid exchange public key.
        let keys = load_or_create_device_keys_with_passphrase(&path, Some("test-passphrase"))
            .expect("encrypted file must load after fill");
        assert!(!keys.exchange_public_key_base64().is_empty());

        // Reload: the same exchange key is preserved.
        let reloaded = load_or_create_device_keys_with_passphrase(&path, Some("test-passphrase"))
            .expect("reload encrypted file");
        assert_eq!(
            keys.exchange_public_key_base64(),
            reloaded.exchange_public_key_base64(),
            "reload must yield the same exchange key that was auto-generated"
        );
    }

    /// A fresh state directory (the path a new install takes) writes
    /// BOTH the signing key and the exchange key. The auto-migration
    /// above only matters for pre-existing files; fresh state has
    /// always produced a payload with both keys.
    #[test]
    fn fresh_state_directory_writes_both_signing_and_exchange_keys() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("keys.json");

        let keys = load_or_create_device_keys(&path).expect("create fresh keys");

        // Fresh keys have both a signing public key and an exchange
        // public key; neither is empty.
        assert!(!keys.public_key_base64().is_empty());
        assert!(!keys.exchange_public_key_base64().is_empty());

        // A reload yields the same keys.
        let reloaded = load_or_create_device_keys(&path).expect("reload");
        assert_eq!(
            reloaded.public_key_base64(),
            keys.public_key_base64(),
            "reload must yield the same signing public key"
        );
        assert_eq!(
            reloaded.exchange_public_key_base64(),
            keys.exchange_public_key_base64(),
            "reload must yield the same exchange public key"
        );
    }
}
