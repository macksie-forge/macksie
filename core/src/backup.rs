use crate::{
    error::AppResult,
    identity,
    paths::{state_dir, write_private_file},
};
use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use getrandom::{
    SysRng,
    rand_core::{Rng, UnwrapErr},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const KDF_ROUNDS: u32 = 100_000;
const BACKUP_V2_AAD: &str = "macksie-identity-backup-v2";

/// On-disk format for an encrypted identity backup.
#[derive(Debug, Deserialize, Serialize)]
pub struct IdentityBackup {
    pub version: u8,
    pub created_at_unix: u64,
    pub identity: String,
    pub salt: String,
    pub nonce: String,
    pub ciphertext: String,
    pub tag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kdf: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_kib: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iterations: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parallelism: Option<u32>,
}

/// The three plaintext files bundled into a backup.
#[derive(Debug, Deserialize, Serialize)]
pub struct BackupBundle {
    pub identity_json: String,
    pub keys_json: String,
    pub device_json: String,
}

/// Creates a password-encrypted backup of identity, device keys, and device
/// metadata. Returns the parsed backup struct (also written to `output_path`).
pub fn export_backup(
    base_dir: Option<&Path>,
    password: &str,
    output_path: &Path,
) -> AppResult<IdentityBackup> {
    let state = state_dir(base_dir)?;

    let identity_json = read_state_file(&state.join("identity.json"), "identity.json")?;
    let keys_json = read_state_file(&state.join("keys.json"), "keys.json")?;
    let device_json = read_state_file(&state.join("device.json"), "device.json")?;

    let identity: identity::Identity = serde_json::from_str(&identity_json)
        .map_err(|e| format!("Could not parse identity.json: {e}"))?;

    let bundle = BackupBundle {
        identity_json,
        keys_json,
        device_json,
    };

    let bundle_json = serde_json::to_string(&bundle)
        .map_err(|e| format!("Could not serialize backup bundle: {e}"))?;

    let created_at_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("System clock error: {e}"))?
        .as_secs();
    let (salt, nonce, ciphertext, tag) =
        encrypt_v2(&bundle_json, password, &identity.identity, created_at_unix)?;

    let backup = IdentityBackup {
        version: 2,
        created_at_unix,
        identity: identity.identity,
        salt,
        nonce,
        ciphertext,
        tag,
        kdf: Some("argon2id-v1".to_string()),
        memory_kib: Some(crate::key_derivation::MEMORY_KIB),
        iterations: Some(crate::key_derivation::ITERATIONS),
        parallelism: Some(crate::key_derivation::PARALLELISM),
    };

    let backup_json = serde_json::to_string_pretty(&backup)
        .map_err(|e| format!("Could not serialize backup: {e}"))?;

    write_private_file(output_path, format!("{backup_json}\n"))?;

    Ok(backup)
}

/// Reads and decrypts a backup file, returning the plaintext bundle.
pub fn import_backup_file(
    backup_path: &Path,
    password: &str,
) -> AppResult<(IdentityBackup, BackupBundle)> {
    let text = crate::state_seal::read_to_string(backup_path)
        .map_err(|e| format!("Could not read {}: {e}", backup_path.display()))?;

    let backup: IdentityBackup =
        serde_json::from_str(&text).map_err(|e| format!("Invalid backup file: {e}"))?;

    let bundle_json = match backup.version {
        1 => decrypt_with_password(
            &backup.salt,
            &backup.nonce,
            &backup.ciphertext,
            &backup.tag,
            password,
        )?,
        2 => decrypt_v2(&backup, password)?,
        version => return Err(format!("Unsupported backup version {version}")),
    };

    let bundle: BackupBundle = serde_json::from_str(&bundle_json)
        .map_err(|e| format!("Backup contents corrupted after decryption: {e}"))?;

    Ok((backup, bundle))
}

/// Restores the three state files from a decrypted bundle. Refuses to
/// overwrite an existing `keys.json` unless `allow_overwrite` is true.
pub fn restore_from_backup(
    base_dir: Option<&Path>,
    bundle: &BackupBundle,
    allow_overwrite: bool,
) -> AppResult<()> {
    let state = state_dir(base_dir)?;
    fs::create_dir_all(&state).map_err(|e| format!("Could not create {}: {e}", state.display()))?;

    let keys_path = state.join("keys.json");
    if keys_path.exists() && !allow_overwrite {
        return Err(format!(
            "keys.json already exists at {}. Pass --force to overwrite (this destroys the current device signing key).",
            keys_path.display()
        ));
    }

    write_private_file(&state.join("identity.json"), &bundle.identity_json)?;
    write_private_file(&state.join("device.json"), &bundle.device_json)?;
    write_private_file(&keys_path, &bundle.keys_json)?;

    Ok(())
}

fn read_state_file(path: &Path, label: &str) -> AppResult<String> {
    crate::state_seal::read_to_string(path)
        .map_err(|e| format!("Could not read {label} at {}: {e}", path.display()))
}

fn encrypt_v2(
    plaintext: &str,
    password: &str,
    identity: &str,
    created_at_unix: u64,
) -> AppResult<(String, String, String, String)> {
    let mut rng = UnwrapErr(SysRng);
    let mut salt = [0_u8; 16];
    let mut nonce_bytes = [0_u8; 12];
    rng.fill_bytes(&mut salt);
    rng.fill_bytes(&mut nonce_bytes);
    let key = crate::key_derivation::derive_argon2id(
        password,
        &salt,
        crate::key_derivation::MEMORY_KIB,
        crate::key_derivation::ITERATIONS,
        crate::key_derivation::PARALLELISM,
    )?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|error| format!("Could not initialize backup encryption: {error}"))?;
    let ciphertext_with_tag = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: plaintext.as_bytes(),
                aad: backup_v2_aad(identity, created_at_unix).as_bytes(),
            },
        )
        .map_err(|_| "Backup encryption failed".to_string())?;
    let tag_start = ciphertext_with_tag
        .len()
        .checked_sub(16)
        .ok_or_else(|| "Backup encryption returned no authentication tag".to_string())?;
    let (ciphertext, tag) = ciphertext_with_tag.split_at(tag_start);
    Ok((
        STANDARD.encode(salt),
        STANDARD.encode(nonce_bytes),
        STANDARD.encode(ciphertext),
        STANDARD.encode(tag),
    ))
}

fn decrypt_v2(backup: &IdentityBackup, password: &str) -> AppResult<String> {
    if backup.kdf.as_deref() != Some("argon2id-v1") {
        return Err("Unsupported backup KDF".to_string());
    }
    let memory_kib = backup
        .memory_kib
        .ok_or_else(|| "Backup is missing Argon2id memory cost".to_string())?;
    let iterations = backup
        .iterations
        .ok_or_else(|| "Backup is missing Argon2id iteration cost".to_string())?;
    let parallelism = backup
        .parallelism
        .ok_or_else(|| "Backup is missing Argon2id parallelism".to_string())?;
    let salt = STANDARD
        .decode(&backup.salt)
        .map_err(|error| format!("Invalid backup salt encoding: {error}"))?;
    let nonce = STANDARD
        .decode(&backup.nonce)
        .map_err(|error| format!("Invalid backup nonce encoding: {error}"))?;
    if salt.len() != 16 || nonce.len() != 12 {
        return Err("Invalid v2 backup salt or nonce length".to_string());
    }
    let mut ciphertext = STANDARD
        .decode(&backup.ciphertext)
        .map_err(|error| format!("Invalid backup ciphertext encoding: {error}"))?;
    let tag = STANDARD
        .decode(&backup.tag)
        .map_err(|error| format!("Invalid backup tag encoding: {error}"))?;
    if tag.len() != 16 {
        return Err("Invalid v2 backup authentication tag length".to_string());
    }
    ciphertext.extend_from_slice(&tag);
    let key = crate::key_derivation::derive_argon2id(
        password,
        &salt,
        memory_kib,
        iterations,
        parallelism,
    )?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|error| format!("Could not initialize backup decryption: {error}"))?;
    let plaintext = cipher
        .decrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: &ciphertext,
                aad: backup_v2_aad(&backup.identity, backup.created_at_unix).as_bytes(),
            },
        )
        .map_err(|_| "Backup decryption failed: wrong password or tampered file".to_string())?;
    String::from_utf8(plaintext)
        .map_err(|error| format!("Backup plaintext is not valid UTF-8: {error}"))
}

fn backup_v2_aad(identity: &str, created_at_unix: u64) -> String {
    format!("{BACKUP_V2_AAD}\nidentity:{identity}\ncreated:{created_at_unix}")
}

fn derive_key(salt: &[u8], password: &str) -> Vec<u8> {
    let mut hasher = Sha256::new();
    hasher.update(salt);
    hasher.update(password.as_bytes());
    let mut key = hasher.finalize().to_vec();

    for _ in 0..KDF_ROUNDS {
        let mut round = Sha256::new();
        round.update(&key);
        key = round.finalize().to_vec();
    }

    key
}

#[cfg(test)]
fn encrypt_with_password(
    plaintext: &str,
    password: &str,
) -> AppResult<(String, String, String, String)> {
    let mut rng = UnwrapErr(SysRng);

    let mut salt = [0u8; 32];
    rng.fill_bytes(&mut salt);

    let mut nonce_bytes = [0u8; 12];
    rng.fill_bytes(&mut nonce_bytes);

    let key_bytes = derive_key(&salt, password);

    let cipher = Aes256Gcm::new_from_slice(&key_bytes)
        .map_err(|e| format!("AES-256-GCM key init failed: {e}"))?;

    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext_with_tag = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .map_err(|e| format!("Backup encryption failed: {e}"))?;

    let tag_start = ciphertext_with_tag.len().saturating_sub(16);
    let (ciphertext, tag) = ciphertext_with_tag.split_at(tag_start);

    Ok((
        STANDARD.encode(salt),
        STANDARD.encode(nonce_bytes),
        STANDARD.encode(ciphertext),
        STANDARD.encode(tag),
    ))
}

fn decrypt_with_password(
    salt_b64: &str,
    nonce_b64: &str,
    ciphertext_b64: &str,
    tag_b64: &str,
    password: &str,
) -> AppResult<String> {
    let salt = STANDARD
        .decode(salt_b64)
        .map_err(|e| format!("Invalid salt encoding: {e}"))?;

    let nonce_bytes = STANDARD
        .decode(nonce_b64)
        .map_err(|e| format!("Invalid nonce encoding: {e}"))?;

    let mut ciphertext = STANDARD
        .decode(ciphertext_b64)
        .map_err(|e| format!("Invalid ciphertext encoding: {e}"))?;

    let tag = STANDARD
        .decode(tag_b64)
        .map_err(|e| format!("Invalid tag encoding: {e}"))?;

    let key_bytes = derive_key(&salt, password);

    let cipher = Aes256Gcm::new_from_slice(&key_bytes)
        .map_err(|e| format!("AES-256-GCM key init failed: {e}"))?;

    let nonce = Nonce::from_slice(&nonce_bytes);

    ciphertext.extend_from_slice(&tag);

    let plaintext = cipher
        .decrypt(nonce, ciphertext.as_ref())
        .map_err(|_| "Decryption failed — wrong password or corrupted backup".to_string())?;

    String::from_utf8(plaintext).map_err(|e| format!("Decrypted content is not valid UTF-8: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn encrypt_decrypt_roundtrip() {
        let plaintext = "secret macksie identity data";
        let password = "correct horse battery staple";

        let (salt, nonce, ciphertext, tag) =
            encrypt_with_password(plaintext, password).expect("encrypt");

        let decrypted =
            decrypt_with_password(&salt, &nonce, &ciphertext, &tag, password).expect("decrypt");

        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn wrong_password_fails() {
        let plaintext = "secret data";
        let (salt, nonce, ciphertext, tag) =
            encrypt_with_password(plaintext, "right-password").expect("encrypt");

        let error = decrypt_with_password(&salt, &nonce, &ciphertext, &tag, "wrong-password")
            .expect_err("should fail");

        assert!(
            error.contains("Decryption failed"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn export_and_import_roundtrip() {
        let state_dir = tempdir().expect("state dir");
        let output_dir = tempdir().expect("output dir");

        let state = state_dir.path();

        // Write the three state files that export_backup reads.
        fs::write(
            state.join("identity.json"),
            "{\"identity\":\"maxwell.macksie.com\",\"node_name\":\"megadesk\",\"display_name\":\"maxwell\"}\n",
        )
        .expect("write identity");

        fs::write(
            state.join("keys.json"),
            "{\"version\":1,\"algorithm\":\"ed25519\",\"private_key\":\"dGVzdA==\",\"exchange_private_key\":\"dGVzdA==\"}\n",
        )
        .expect("write keys");
        crate::crypto::encrypt_device_key_file(
            &state.join("keys.json"),
            "device-key-wrapping-secret",
        )
        .expect("wrap device keys before backup");
        let wrapped_keys =
            crate::state_seal::read_to_string(state.join("keys.json")).expect("read wrapped keys");

        fs::write(
            state.join("device.json"),
            "{\"device_id\":\"00000000-0000-0000-0000-000000000001\",\"device_name\":\"megadesk\",\"device_type\":\"linux-desktop\"}\n",
        )
        .expect("write device");

        let backup_path = output_dir.path().join("test-backup.json");
        let password = "macksie-backup-password";

        let backup = export_backup(Some(state), password, &backup_path).expect("export");

        assert_eq!(backup.version, 2);
        assert_eq!(backup.kdf.as_deref(), Some("argon2id-v1"));
        assert_eq!(backup.identity, "maxwell.macksie.com");
        assert!(backup_path.exists());

        let (loaded_backup, bundle) = import_backup_file(&backup_path, password).expect("import");

        assert_eq!(loaded_backup.identity, "maxwell.macksie.com");
        assert!(bundle.identity_json.contains("maxwell.macksie.com"));
        assert_eq!(bundle.keys_json, wrapped_keys);
        assert!(bundle.keys_json.contains("\"version\": 3"));
        assert!(!bundle.keys_json.contains("private_key"));
        assert!(bundle.device_json.contains("megadesk"));

        let wrong = import_backup_file(&backup_path, "wrong-password")
            .expect_err("v2 wrong password must fail");
        assert!(wrong.contains("wrong password or tampered"));

        let original_document = crate::state_seal::read_to_string(&backup_path).unwrap();
        let mut metadata_tamper: serde_json::Value =
            serde_json::from_str(&original_document).unwrap();
        metadata_tamper["identity"] = serde_json::json!("attacker.macksie.com");
        fs::write(&backup_path, serde_json::to_vec(&metadata_tamper).unwrap()).unwrap();
        let metadata_error =
            import_backup_file(&backup_path, password).expect_err("metadata tamper must fail");
        assert!(metadata_error.contains("wrong password or tampered"));

        let mut tampered: serde_json::Value = serde_json::from_str(&original_document).unwrap();
        tampered["memory_kib"] = serde_json::json!(u32::MAX);
        fs::write(&backup_path, serde_json::to_vec(&tampered).unwrap()).unwrap();
        let bounded = import_backup_file(&backup_path, password)
            .expect_err("attacker-controlled KDF cost must fail");
        assert!(bounded.contains("Unsupported Argon2id parameters"));
    }

    #[test]
    fn imports_legacy_v1_backup_without_weakening_new_exports() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("legacy.json");
        let bundle = BackupBundle {
            identity_json: "{\"identity\":\"maxwell.macksie.com\"}".to_string(),
            keys_json: "{\"version\":1}".to_string(),
            device_json: "{\"device_id\":\"legacy\"}".to_string(),
        };
        let plaintext = serde_json::to_string(&bundle).unwrap();
        let (salt, nonce, ciphertext, tag) =
            encrypt_with_password(&plaintext, "legacy-password").unwrap();
        let legacy = IdentityBackup {
            version: 1,
            created_at_unix: 1,
            identity: "maxwell.macksie.com".to_string(),
            salt,
            nonce,
            ciphertext,
            tag,
            kdf: None,
            memory_kib: None,
            iterations: None,
            parallelism: None,
        };
        fs::write(&path, serde_json::to_vec(&legacy).unwrap()).unwrap();

        let (_, imported) = import_backup_file(&path, "legacy-password").unwrap();
        assert_eq!(imported.identity_json, bundle.identity_json);
    }

    #[test]
    fn restore_writes_all_three_files() {
        use std::os::unix::fs::PermissionsExt;
        let state_dir = tempdir().expect("state dir");
        let state = state_dir.path();

        let bundle = BackupBundle {
            identity_json: "{\"identity\":\"test.macksie.com\",\"node_name\":\"node\",\"display_name\":\"test\"}".to_string(),
            keys_json: "{\"version\":1,\"algorithm\":\"ed25519\",\"private_key\":\"dGVzdA==\"}".to_string(),
            device_json: "{\"device_id\":\"00000000-0000-0000-0000-000000000001\",\"device_name\":\"node\",\"device_type\":\"linux-desktop\"}".to_string(),
        };

        restore_from_backup(Some(state), &bundle, false).expect("restore");

        assert!(state.join("identity.json").exists());
        assert!(state.join("keys.json").exists());
        assert!(state.join("device.json").exists());

        let keys_mode = fs::metadata(state.join("keys.json"))
            .expect("keys metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(keys_mode, 0o600);
    }

    #[test]
    fn restore_refuses_overwrite_without_force() {
        let state_dir = tempdir().expect("state dir");
        let state = state_dir.path();

        fs::write(state.join("keys.json"), "existing").expect("pre-existing keys");

        let bundle = BackupBundle {
            identity_json: "{}".to_string(),
            keys_json: "{}".to_string(),
            device_json: "{}".to_string(),
        };

        let error = restore_from_backup(Some(state), &bundle, false).expect_err("should refuse");
        assert!(error.contains("keys.json already exists"));
    }

    #[test]
    fn restore_allows_overwrite_with_force() {
        let state_dir = tempdir().expect("state dir");
        let state = state_dir.path();

        fs::write(state.join("keys.json"), "existing").expect("pre-existing keys");

        let bundle = BackupBundle {
            identity_json: "{\"identity\":\"new\"}".to_string(),
            keys_json: "{\"version\":1}".to_string(),
            device_json: "{\"device_name\":\"new\"}".to_string(),
        };

        restore_from_backup(Some(state), &bundle, true).expect("force overwrite");

        let keys_content =
            crate::state_seal::read_to_string(state.join("keys.json")).expect("read keys");
        assert_eq!(keys_content, "{\"version\":1}");
    }
}
