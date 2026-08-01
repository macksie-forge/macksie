use crate::{error::AppResult, identity, paths::state_dir};
use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit},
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

    let (salt, nonce, ciphertext, tag) = encrypt_with_password(&bundle_json, password)?;

    let created_at_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("System clock error: {e}"))?
        .as_secs();

    let backup = IdentityBackup {
        version: 1,
        created_at_unix,
        identity: identity.identity,
        salt,
        nonce,
        ciphertext,
        tag,
    };

    let backup_json = serde_json::to_string_pretty(&backup)
        .map_err(|e| format!("Could not serialize backup: {e}"))?;

    fs::write(output_path, format!("{backup_json}\n"))
        .map_err(|e| format!("Could not write {}: {e}", output_path.display()))?;

    Ok(backup)
}

/// Reads and decrypts a backup file, returning the plaintext bundle.
pub fn import_backup_file(
    backup_path: &Path,
    password: &str,
) -> AppResult<(IdentityBackup, BackupBundle)> {
    let text = fs::read_to_string(backup_path)
        .map_err(|e| format!("Could not read {}: {e}", backup_path.display()))?;

    let backup: IdentityBackup =
        serde_json::from_str(&text).map_err(|e| format!("Invalid backup file: {e}"))?;

    if backup.version != 1 {
        return Err(format!("Unsupported backup version {}", backup.version));
    }

    let bundle_json = decrypt_with_password(
        &backup.salt,
        &backup.nonce,
        &backup.ciphertext,
        &backup.tag,
        password,
    )?;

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

    fs::write(state.join("identity.json"), &bundle.identity_json)
        .map_err(|e| format!("Could not write identity.json: {e}"))?;
    fs::write(state.join("device.json"), &bundle.device_json)
        .map_err(|e| format!("Could not write device.json: {e}"))?;
    fs::write(&keys_path, &bundle.keys_json)
        .map_err(|e| format!("Could not write keys.json: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&keys_path, fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("Could not secure keys.json: {e}"))?;
    }

    Ok(())
}

fn read_state_file(path: &Path, label: &str) -> AppResult<String> {
    fs::read_to_string(path)
        .map_err(|e| format!("Could not read {label} at {}: {e}", path.display()))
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

        fs::write(
            state.join("device.json"),
            "{\"device_id\":\"00000000-0000-0000-0000-000000000001\",\"device_name\":\"megadesk\",\"device_type\":\"linux-desktop\"}\n",
        )
        .expect("write device");

        let backup_path = output_dir.path().join("test-backup.json");
        let password = "macksie-backup-password";

        let backup = export_backup(Some(state), password, &backup_path).expect("export");

        assert_eq!(backup.version, 1);
        assert_eq!(backup.identity, "maxwell.macksie.com");
        assert!(backup_path.exists());

        let (loaded_backup, bundle) = import_backup_file(&backup_path, password).expect("import");

        assert_eq!(loaded_backup.identity, "maxwell.macksie.com");
        assert!(bundle.identity_json.contains("maxwell.macksie.com"));
        assert!(bundle.keys_json.contains("ed25519"));
        assert!(bundle.device_json.contains("megadesk"));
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

        let keys_content = fs::read_to_string(state.join("keys.json")).expect("read keys");
        assert_eq!(keys_content, "{\"version\":1}");
    }
}
