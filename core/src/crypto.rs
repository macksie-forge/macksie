use crate::error::AppResult;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::SigningKey;
use getrandom::{SysRng, rand_core::UnwrapErr};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

#[derive(Debug, Deserialize, Serialize)]
struct StoredDeviceKey {
    version: u8,
    algorithm: String,
    private_key: String,
}

pub struct DeviceKeys {
    signing_key: SigningKey,
}

impl DeviceKeys {
    pub fn public_key_base64(&self) -> String {
        STANDARD.encode(self.signing_key.verifying_key().to_bytes())
    }
}

pub fn load_device_keys() -> AppResult<DeviceKeys> {
    let home = env::var("HOME").map_err(|error| format!("HOME is unavailable: {error}"))?;

    let path = PathBuf::from(home)
        .join(".config")
        .join("macksie")
        .join("keys.json");

    load_or_create_device_keys(&path)
}

fn load_or_create_device_keys(path: &Path) -> AppResult<DeviceKeys> {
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

        let decoded = STANDARD
            .decode(stored.private_key)
            .map_err(|error| format!("Invalid private key encoding: {error}"))?;

        let private_bytes: [u8; 32] = decoded
            .try_into()
            .map_err(|_| "Private key must contain exactly 32 bytes".to_string())?;

        return Ok(DeviceKeys {
            signing_key: SigningKey::from_bytes(&private_bytes),
        });
    }

    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid key path: {}", path.display()))?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let mut random = UnwrapErr(SysRng);
    let signing_key = SigningKey::generate(&mut random);

    let stored = StoredDeviceKey {
        version: 1,
        algorithm: "ed25519".to_string(),
        private_key: STANDARD.encode(signing_key.to_bytes()),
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

    Ok(DeviceKeys { signing_key })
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
}
