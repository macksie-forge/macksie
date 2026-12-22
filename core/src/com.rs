use crate::{
    crypto::{DeviceKeys, EncryptedPayload},
    error::AppResult,
    message::MessageStore,
    paths::state_dir,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PublishKeyRequest {
    pub identity: String,
    pub exchange_public_key_base64: String,
    pub device_id: String,
    pub device_name: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SignedKeyPublication {
    pub publication_id: String,
    pub identity: String,
    pub exchange_public_key_base64: String,
    pub device_id: String,
    pub device_name: String,
    pub published_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct KeyLookupResponse {
    pub identity: String,
    pub exchange_public_key_base64: String,
    pub device_id: String,
    pub device_name: String,
    pub published_at_unix: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EncryptRequest {
    pub recipient_identity: String,
    pub plaintext: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ComSendRequest {
    pub recipient_identity: String,
    pub plaintext: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ComSendResponse {
    pub message_id: String,
    pub encrypted_payload: EncryptedPayload,
    pub delivered: bool,
    pub via: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DecryptRequest {
    pub encrypted_payload: EncryptedPayload,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DecryptResponse {
    pub plaintext: String,
}

#[derive(Serialize)]
struct KeyPublicationProof {
    protocol_version: u8,
    publication_id: String,
    identity: String,
    exchange_public_key_base64: String,
    device_id: String,
    device_name: String,
    published_at_unix: u64,
}

#[derive(Default, Deserialize, Serialize)]
struct KeyPublicationFile {
    items: Vec<SignedKeyPublication>,
}

pub struct KeyExchangeStore {
    path: PathBuf,
    publications: Mutex<HashMap<String, SignedKeyPublication>>,
}

impl KeyExchangeStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let publications = if path.exists() {
            let text = crate::state_seal::read_to_string(&path)
                .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
            let file: KeyPublicationFile = serde_json::from_str(&text)
                .map_err(|e| format!("Invalid key publications file: {e}"))?;
            file.items
                .into_iter()
                .map(|p| (p.identity.clone(), p))
                .collect()
        } else {
            HashMap::new()
        };
        Ok(Self {
            path,
            publications: Mutex::new(publications),
        })
    }

    pub fn publish(
        &self,
        request: PublishKeyRequest,
        keys: &DeviceKeys,
    ) -> AppResult<SignedKeyPublication> {
        let now = now_unix()?;
        let publication_id = Uuid::new_v4().to_string();

        let proof = KeyPublicationProof {
            protocol_version: 1,
            publication_id: publication_id.clone(),
            identity: request.identity.clone(),
            exchange_public_key_base64: request.exchange_public_key_base64.clone(),
            device_id: request.device_id.clone(),
            device_name: request.device_name.clone(),
            published_at_unix: now,
        };

        let proof_bytes =
            serde_json::to_vec(&proof).map_err(|e| format!("Serialization error: {e}"))?;

        let signature = keys.sign_base64(&proof_bytes);

        let publication = SignedKeyPublication {
            publication_id,
            identity: request.identity,
            exchange_public_key_base64: request.exchange_public_key_base64,
            device_id: request.device_id,
            device_name: request.device_name,
            published_at_unix: now,
            signature,
        };

        let mut publications = self
            .publications
            .lock()
            .map_err(|_| "Key exchange lock failed".to_string())?;
        publications.insert(publication.identity.clone(), publication.clone());
        save_publications(&self.path, &publications)?;

        Ok(publication)
    }

    pub fn lookup(&self, identity: &str) -> AppResult<KeyLookupResponse> {
        let publications = self
            .publications
            .lock()
            .map_err(|_| "Key exchange lock failed".to_string())?;

        let pub_entry = publications
            .get(identity)
            .ok_or_else(|| format!("No key publication found for {identity}"))?;

        Ok(KeyLookupResponse {
            identity: pub_entry.identity.clone(),
            exchange_public_key_base64: pub_entry.exchange_public_key_base64.clone(),
            device_id: pub_entry.device_id.clone(),
            device_name: pub_entry.device_name.clone(),
            published_at_unix: pub_entry.published_at_unix,
        })
    }

    pub fn list(&self) -> AppResult<Vec<SignedKeyPublication>> {
        let publications = self
            .publications
            .lock()
            .map_err(|_| "Key exchange lock failed".to_string())?;
        Ok(publications.values().cloned().collect())
    }

    /// Lists only the key publication for the named identity (if any).
    /// Used by the restricted list endpoint so a local caller can
    /// retrieve its own publication without enumerating every peer
    /// known to this node.
    pub fn list_for_identity(&self, identity: &str) -> AppResult<Vec<SignedKeyPublication>> {
        let publications = self
            .publications
            .lock()
            .map_err(|_| "Key exchange lock failed".to_string())?;
        Ok(publications.get(identity).cloned().into_iter().collect())
    }

    pub fn encrypt_for_identity(
        &self,
        identity: &str,
        plaintext: &str,
    ) -> AppResult<EncryptedPayload> {
        let pub_entry = self.lookup(identity)?;
        crate::crypto::encrypt_e2ee(plaintext, &pub_entry.exchange_public_key_base64)
    }

    pub fn encrypt_and_store(
        &self,
        identity: &str,
        plaintext: &str,
        sender_device_id: &str,
        own_identity: &str,
        messages: &MessageStore,
    ) -> AppResult<(uuid::Uuid, EncryptedPayload)> {
        let payload = self.encrypt_for_identity(identity, plaintext)?;
        let payload_json = serde_json::to_string(&payload)
            .map_err(|e| format!("Failed to serialize encrypted payload: {e}"))?;
        let message_id = uuid::Uuid::new_v4();
        messages.store_unsigned(
            message_id,
            own_identity,
            sender_device_id,
            &payload_json,
            "application/vnd.macksie.e2ee",
        )?;
        Ok((message_id, payload))
    }
}

pub fn load_key_exchange_store(base_dir: Option<&Path>) -> AppResult<KeyExchangeStore> {
    let dir = state_dir(base_dir)?;
    KeyExchangeStore::load_from_path(dir.join("key_exchange.json"))
}

fn save_publications(
    path: &Path,
    publications: &HashMap<String, SignedKeyPublication>,
) -> AppResult<()> {
    let items: Vec<SignedKeyPublication> = publications.values().cloned().collect();
    let file = KeyPublicationFile { items };

    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid path: {}", path.display()))?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text = serde_json::to_string_pretty(&file)
        .map_err(|error| format!("Could not serialize: {error}"))?;

    let mut f = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))?;

    f.write_all(&crate::state_seal::seal_for(
        path,
        format!("{text}\n").as_bytes(),
    )?)
    .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure {}: {error}", path.display()))
}

fn now_unix() -> AppResult<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|error| format!("System clock is invalid: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn test_exchange() -> (tempfile::TempDir, KeyExchangeStore) {
        let dir = tempdir().expect("temporary dir");
        let store = KeyExchangeStore::load_from_path(dir.path().join("key_exchange.json"))
            .expect("key exchange store");
        (dir, store)
    }

    fn test_keys() -> DeviceKeys {
        let dir = tempdir().expect("temporary dir");
        crate::crypto::load_or_create_device_keys(&dir.path().join("keys.json"))
            .expect("device keys")
    }

    #[test]
    fn exchange_store_starts_empty() {
        let (_dir, store) = test_exchange();
        assert!(store.list().expect("list").is_empty());
    }

    #[test]
    fn publish_and_lookup() {
        let (_dir, store) = test_exchange();
        let keys = test_keys();
        let exchange_pub = keys.exchange_public_key_base64();

        store
            .publish(
                PublishKeyRequest {
                    identity: "maxwell.macksie.com".to_string(),
                    exchange_public_key_base64: exchange_pub.clone(),
                    device_id: "desktop-01".to_string(),
                    device_name: "Megadesk".to_string(),
                },
                &keys,
            )
            .expect("publish key");

        let lookup = store.lookup("maxwell.macksie.com").expect("lookup key");

        assert_eq!(lookup.exchange_public_key_base64, exchange_pub);
        assert_eq!(lookup.device_name, "Megadesk");
    }

    #[test]
    fn republish_updates_key() {
        let (_dir, store) = test_exchange();
        let keys = test_keys();
        let original_pub = keys.exchange_public_key_base64();

        store
            .publish(
                PublishKeyRequest {
                    identity: "maxwell.macksie.com".to_string(),
                    exchange_public_key_base64: original_pub.clone(),
                    device_id: "desktop-01".to_string(),
                    device_name: "Megadesk".to_string(),
                },
                &keys,
            )
            .expect("first publish");

        let keys2 = test_keys();
        let new_pub = keys2.exchange_public_key_base64();

        store
            .publish(
                PublishKeyRequest {
                    identity: "maxwell.macksie.com".to_string(),
                    exchange_public_key_base64: new_pub.clone(),
                    device_id: "desktop-02".to_string(),
                    device_name: "Laptop".to_string(),
                },
                &keys2,
            )
            .expect("republish");

        let lookup = store
            .lookup("maxwell.macksie.com")
            .expect("lookup after republish");

        assert_eq!(lookup.exchange_public_key_base64, new_pub);
        assert_eq!(lookup.device_name, "Laptop");
    }

    #[test]
    fn lookup_unknown_identity_fails() {
        let (_dir, store) = test_exchange();
        let error = store
            .lookup("nonexistent.macksie.com")
            .expect_err("must fail");
        assert!(error.contains("No key publication found"));
    }

    #[test]
    fn persists_across_reload() {
        let dir = tempdir().expect("temporary dir");
        let path = dir.path().join("key_exchange.json");
        let keys = test_keys();

        let pub_key = keys.exchange_public_key_base64();

        KeyExchangeStore::load_from_path(path.clone())
            .expect("store")
            .publish(
                PublishKeyRequest {
                    identity: "alice.macksie.com".to_string(),
                    exchange_public_key_base64: pub_key.clone(),
                    device_id: "phone-01".to_string(),
                    device_name: "Pixel".to_string(),
                },
                &keys,
            )
            .expect("publish");

        let reloaded = KeyExchangeStore::load_from_path(path)
            .expect("reload")
            .lookup("alice.macksie.com")
            .expect("lookup");

        assert_eq!(reloaded.exchange_public_key_base64, pub_key);
        assert_eq!(reloaded.device_name, "Pixel");
    }
}
