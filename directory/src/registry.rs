use crate::error::AppResult;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    env, fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

const REGISTRATION_FRESHNESS_SECONDS: u64 = 300;
const MAX_IDENTITY_BYTES: usize = 253;
const MAX_DEVICE_ID_BYTES: usize = 128;
const MAX_ADDRESS_BYTES: usize = 2048;
const MAX_ENTRIES_DEFAULT: usize = 100_000;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DirectoryRegistration {
    pub protocol_version: u8,
    pub identity: String,
    /// Which of this identity's devices is registering. Trust-on-first-use
    /// is scoped to (identity, device_id), not identity alone — this is
    /// what allows one identity to have multiple live devices/Cores at
    /// once, each with its own signing key.
    pub device_id: String,
    pub address: String,
    pub public_key: String,
    pub registered_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DirectoryEntry {
    pub identity: String,
    pub device_id: String,
    pub address: String,
    pub public_key: String,
    pub last_seen_unix: u64,
}

#[derive(Default, Deserialize, Serialize)]
struct DirectoryFile {
    entries: Vec<DirectoryEntry>,
}

#[derive(Serialize)]
struct RegistrationProof<'a> {
    protocol_version: u8,
    identity: &'a str,
    device_id: &'a str,
    address: &'a str,
    public_key: &'a str,
    registered_at_unix: u64,
}

pub struct Directory {
    path: PathBuf,
    entries: Mutex<HashMap<(String, String), DirectoryEntry>>,
}

pub fn load_directory() -> AppResult<Directory> {
    let home = env::var("HOME").map_err(|error| format!("HOME is unavailable: {error}"))?;

    let path = PathBuf::from(home)
        .join(".config")
        .join("macksie")
        .join("directory.json");

    Directory::load_from_path(path)
}

impl Directory {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let entries = load_entries(&path)?;

        Ok(Self {
            path,
            entries: Mutex::new(
                entries
                    .into_iter()
                    .map(|entry| ((entry.identity.clone(), entry.device_id.clone()), entry))
                    .collect(),
            ),
        })
    }

    /// Registers or refreshes one of an identity's devices. The first
    /// registration for a given (identity, device_id) establishes
    /// (trust-on-first-use) which public key owns it; later registrations
    /// for that same device must be signed by that same key, so a stranger
    /// cannot hijack it. A *different* device_id under the same identity is
    /// free to register its own independent key — this is what lets one
    /// identity have several live devices/Cores at once.
    pub fn register(&self, request: DirectoryRegistration) -> AppResult<DirectoryEntry> {
        if request.protocol_version != 1 {
            return Err("Unsupported directory protocol version".to_string());
        }

        if request.identity.trim().is_empty() {
            return Err("identity must not be empty".to_string());
        }

        if request.identity.len() > MAX_IDENTITY_BYTES {
            return Err(format!(
                "identity must be at most {MAX_IDENTITY_BYTES} bytes"
            ));
        }

        if request.device_id.trim().is_empty() {
            return Err("device_id must not be empty".to_string());
        }

        if request.device_id.len() > MAX_DEVICE_ID_BYTES {
            return Err(format!(
                "device_id must be at most {MAX_DEVICE_ID_BYTES} bytes"
            ));
        }

        if request.address.trim().is_empty() {
            return Err("address must not be empty".to_string());
        }

        if request.address.len() > MAX_ADDRESS_BYTES {
            return Err(format!("address must be at most {MAX_ADDRESS_BYTES} bytes"));
        }

        if !(request.address.starts_with("http://") || request.address.starts_with("https://")) {
            return Err("address must be an http(s) URL".to_string());
        }

        let now = now_unix()?;
        let skew = now.abs_diff(request.registered_at_unix);

        if skew > REGISTRATION_FRESHNESS_SECONDS {
            return Err("registered_at_unix is too far from the server clock".to_string());
        }

        let mut entries = self
            .entries
            .lock()
            .map_err(|_| "Directory state lock failed".to_string())?;

        let key = (request.identity.clone(), request.device_id.clone());

        let max_entries: usize = env::var("DIRECTORY_MAX_ENTRIES")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(MAX_ENTRIES_DEFAULT);

        if !entries.contains_key(&key) && entries.len() >= max_entries {
            return Err(format!("directory is full (max {max_entries} devices)"));
        }

        let signing_public_key = match entries.get(&key) {
            Some(existing) if existing.public_key != request.public_key => {
                return Err(
                    "this device is already registered with a different public key".to_string(),
                );
            }
            Some(existing) => existing.public_key.clone(),
            None => request.public_key.clone(),
        };

        verify_registration(&request, &signing_public_key)?;

        let entry = DirectoryEntry {
            identity: request.identity.clone(),
            device_id: request.device_id,
            address: request.address,
            public_key: request.public_key,
            last_seen_unix: now,
        };

        entries.insert(key, entry.clone());

        let snapshot: Vec<DirectoryEntry> = entries.values().cloned().collect();
        save_entries(&self.path, &snapshot)?;

        Ok(entry)
    }

    /// Returns the identity's most recently seen device — used for
    /// cross-identity federation delivery, where any one reachable device
    /// is a reasonable delivery target.
    pub fn lookup(&self, identity: &str) -> AppResult<Option<DirectoryEntry>> {
        let entries = self
            .entries
            .lock()
            .map_err(|_| "Directory state lock failed".to_string())?;

        Ok(entries
            .values()
            .filter(|entry| entry.identity == identity)
            .max_by_key(|entry| entry.last_seen_unix)
            .cloned())
    }

    /// Returns every currently-registered device for an identity — used for
    /// same-identity multi-device sync, where each of a person's own
    /// devices needs to know about all the others.
    pub fn list_devices(&self, identity: &str) -> AppResult<Vec<DirectoryEntry>> {
        let entries = self
            .entries
            .lock()
            .map_err(|_| "Directory state lock failed".to_string())?;

        Ok(entries
            .values()
            .filter(|entry| entry.identity == identity)
            .cloned()
            .collect())
    }
}

fn verify_registration(request: &DirectoryRegistration, public_key_base64: &str) -> AppResult<()> {
    let public_key_data = STANDARD
        .decode(public_key_base64)
        .map_err(|error| format!("Invalid public key encoding: {error}"))?;

    let public_key_bytes: [u8; 32] = public_key_data
        .try_into()
        .map_err(|_| "Public key must contain exactly 32 bytes".to_string())?;

    let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
        .map_err(|error| format!("Invalid Ed25519 public key: {error}"))?;

    let signature_data = STANDARD
        .decode(&request.signature)
        .map_err(|error| format!("Invalid signature encoding: {error}"))?;

    let signature = Signature::from_slice(&signature_data)
        .map_err(|error| format!("Invalid Ed25519 signature: {error}"))?;

    let proof = serde_json::to_vec(&RegistrationProof {
        protocol_version: request.protocol_version,
        identity: &request.identity,
        device_id: &request.device_id,
        address: &request.address,
        public_key: &request.public_key,
        registered_at_unix: request.registered_at_unix,
    })
    .map_err(|error| format!("Could not serialize registration proof: {error}"))?;

    verifying_key
        .verify_strict(&proof, &signature)
        .map_err(|_| "Registration signature verification failed".to_string())
}

fn load_entries(path: &Path) -> AppResult<Vec<DirectoryEntry>> {
    if !path.exists() {
        return Ok(Vec::new());
    }

    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

    let file: DirectoryFile = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid directory file {}: {error}", path.display()))?;

    Ok(file.entries)
}

fn save_entries(path: &Path, entries: &[DirectoryEntry]) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid directory path: {}", path.display()))?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text = serde_json::to_string_pretty(&DirectoryFile {
        entries: entries.to_vec(),
    })
    .map_err(|error| format!("Could not serialize directory: {error}"))?;

    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))?;

    file.write_all(format!("{text}\n").as_bytes())
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure {}: {error}", path.display()))
}

fn now_unix() -> AppResult<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| format!("System clock is invalid: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use getrandom::{SysRng, rand_core::UnwrapErr};
    use tempfile::tempdir;

    fn signed_registration(
        signing_key: &SigningKey,
        identity: &str,
        device_id: &str,
        address: &str,
        registered_at_unix: u64,
    ) -> DirectoryRegistration {
        let public_key = STANDARD.encode(signing_key.verifying_key().to_bytes());

        let mut request = DirectoryRegistration {
            protocol_version: 1,
            identity: identity.to_string(),
            device_id: device_id.to_string(),
            address: address.to_string(),
            public_key,
            registered_at_unix,
            signature: String::new(),
        };

        let proof = serde_json::to_vec(&RegistrationProof {
            protocol_version: request.protocol_version,
            identity: &request.identity,
            device_id: &request.device_id,
            address: &request.address,
            public_key: &request.public_key,
            registered_at_unix: request.registered_at_unix,
        })
        .expect("serialize proof");

        let signature: Signature = signing_key.sign(&proof);
        request.signature = STANDARD.encode(signature.to_bytes());

        request
    }

    fn generate_key() -> SigningKey {
        let mut random = UnwrapErr(SysRng);
        SigningKey::generate(&mut random)
    }

    #[test]
    fn registers_and_looks_up_identity() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");

        let key = generate_key();
        let now = now_unix().expect("now");
        let request = signed_registration(
            &key,
            "maxwell.macksie.com",
            "phone",
            "http://1.2.3.4:7331",
            now,
        );

        let entry = store.register(request).expect("register identity");

        assert_eq!(entry.address, "http://1.2.3.4:7331");

        let looked_up = store
            .lookup("maxwell.macksie.com")
            .expect("lookup")
            .expect("entry present");

        assert_eq!(looked_up, entry);
    }

    #[test]
    fn one_identity_can_register_multiple_devices() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");

        let now = now_unix().expect("now");

        let phone_key = generate_key();
        let phone = signed_registration(
            &phone_key,
            "maxwell.macksie.com",
            "phone",
            "http://1.2.3.4:7331",
            now,
        );
        store.register(phone).expect("register phone");

        let desktop_key = generate_key();
        let desktop = signed_registration(
            &desktop_key,
            "maxwell.macksie.com",
            "desktop",
            "http://5.6.7.8:7331",
            now,
        );
        store.register(desktop).expect("register desktop");

        let devices = store
            .list_devices("maxwell.macksie.com")
            .expect("list devices");

        assert_eq!(devices.len(), 2);
        assert!(devices.iter().any(|entry| entry.device_id == "phone"));
        assert!(devices.iter().any(|entry| entry.device_id == "desktop"));
    }

    #[test]
    fn unknown_identity_returns_none() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");

        assert!(
            store
                .lookup("nobody.macksie.com")
                .expect("lookup")
                .is_none()
        );
    }

    #[test]
    fn rejects_tampered_registration() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");

        let key = generate_key();
        let now = now_unix().expect("now");
        let mut request = signed_registration(
            &key,
            "maxwell.macksie.com",
            "phone",
            "http://1.2.3.4:7331",
            now,
        );
        request.address = "http://evil.example:1".to_string();

        let error = store
            .register(request)
            .expect_err("tampered request must fail");
        assert!(error.contains("signature verification failed"));
    }

    #[test]
    fn rejects_key_change_for_existing_device() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");

        let key = generate_key();
        let now = now_unix().expect("now");
        let first = signed_registration(
            &key,
            "maxwell.macksie.com",
            "phone",
            "http://1.2.3.4:7331",
            now,
        );
        store.register(first).expect("first registration");

        let other_key = generate_key();
        let second = signed_registration(
            &other_key,
            "maxwell.macksie.com",
            "phone",
            "http://5.6.7.8:7331",
            now,
        );

        let error = store
            .register(second)
            .expect_err("key change must be rejected");

        assert!(error.contains("different public key"));
    }

    #[test]
    fn rejects_stale_registration_timestamp() {
        let directory = tempdir().expect("temporary directory");
        let store = Directory::load_from_path(directory.path().join("directory.json"))
            .expect("load directory");

        let key = generate_key();
        let request = signed_registration(
            &key,
            "maxwell.macksie.com",
            "phone",
            "http://1.2.3.4:7331",
            1,
        );

        let error = store
            .register(request)
            .expect_err("stale timestamp must be rejected");

        assert!(error.contains("too far from the server clock"));
    }

    #[test]
    fn persists_across_reload() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("directory.json");

        let key = generate_key();
        let now = now_unix().expect("now");
        let request = signed_registration(
            &key,
            "maxwell.macksie.com",
            "phone",
            "http://1.2.3.4:7331",
            now,
        );

        Directory::load_from_path(path.clone())
            .expect("load directory")
            .register(request)
            .expect("register identity");

        let reloaded = Directory::load_from_path(path)
            .expect("reload directory")
            .lookup("maxwell.macksie.com")
            .expect("lookup")
            .expect("entry present");

        assert_eq!(reloaded.address, "http://1.2.3.4:7331");
    }
}
