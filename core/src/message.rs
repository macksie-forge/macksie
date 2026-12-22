use crate::{error::AppResult, pairing::TrustedDevice, paths::state_dir};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const MAX_MESSAGE_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SignedMessageRequest {
    pub protocol_version: u8,
    pub message_id: String,
    pub identity: String,
    pub sender_device_id: String,
    pub body: String,
    #[serde(default = "default_content_type")]
    pub content_type: String,
    pub sent_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StoredMessage {
    pub protocol_version: u8,
    pub message_id: String,
    pub identity: String,
    pub sender_device_id: String,
    pub body: String,
    #[serde(default = "default_content_type")]
    pub content_type: String,
    pub sent_at_unix: u64,
    pub accepted_at_unix: u64,
    pub signature: String,
}

fn default_content_type() -> String {
    "text/plain".to_string()
}

#[derive(Default, Deserialize, Serialize)]
struct MessageFile {
    messages: Vec<StoredMessage>,
}

#[derive(Serialize)]
struct MessageProof<'a> {
    protocol_version: u8,
    message_id: &'a str,
    identity: &'a str,
    sender_device_id: &'a str,
    body: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    content_type: Option<&'a str>,
    sent_at_unix: u64,
}

pub struct MessageStore {
    path: PathBuf,
    messages: Mutex<Vec<StoredMessage>>,
}

impl Clone for MessageStore {
    fn clone(&self) -> Self {
        let messages = self
            .messages
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default();
        Self {
            path: self.path.clone(),
            messages: Mutex::new(messages),
        }
    }
}

pub fn load_message_store(base_dir: Option<&Path>) -> AppResult<MessageStore> {
    let path = state_dir(base_dir)?.join("messages.json");

    MessageStore::load_from_path(path)
}

impl MessageStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let messages = load_messages(&path)?;

        Ok(Self {
            path,
            messages: Mutex::new(messages),
        })
    }

    pub fn accept(
        &self,
        request: SignedMessageRequest,
        trusted_devices: &[TrustedDevice],
    ) -> AppResult<StoredMessage> {
        if request.protocol_version != 1 {
            return Err("Unsupported message protocol version".to_string());
        }

        if request.body.trim().is_empty() {
            return Err("Message body cannot be empty".to_string());
        }

        if request.body.len() > MAX_MESSAGE_BYTES {
            return Err("Message exceeds the 64 KiB limit".to_string());
        }

        Uuid::parse_str(&request.message_id)
            .map_err(|error| format!("Invalid message ID: {error}"))?;

        Uuid::parse_str(&request.sender_device_id)
            .map_err(|error| format!("Invalid sender device ID: {error}"))?;

        let trusted_device = trusted_devices
            .iter()
            .find(|device| device.device_id == request.sender_device_id)
            .ok_or_else(|| "Sender device is not trusted".to_string())?;

        if trusted_device.identity != request.identity {
            return Err("Sender identity does not match trusted device".to_string());
        }

        let public_key_data = STANDARD
            .decode(&trusted_device.public_key)
            .map_err(|error| format!("Invalid trusted public key: {error}"))?;

        let public_key_bytes: [u8; 32] = public_key_data
            .try_into()
            .map_err(|_| "Trusted public key must contain 32 bytes".to_string())?;

        let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
            .map_err(|error| format!("Invalid trusted Ed25519 key: {error}"))?;

        let signature_data = STANDARD
            .decode(&request.signature)
            .map_err(|error| format!("Invalid message signature encoding: {error}"))?;

        let signature = Signature::from_slice(&signature_data)
            .map_err(|error| format!("Invalid message signature: {error}"))?;

        let proof = message_proof_bytes(&request)?;

        verifying_key
            .verify_strict(&proof, &signature)
            .map_err(|_| "Message signature verification failed".to_string())?;

        let mut messages = self
            .messages
            .lock()
            .map_err(|_| "Message-store lock failed".to_string())?;

        if messages
            .iter()
            .any(|message| message.message_id == request.message_id)
        {
            return Err("Message ID already exists".to_string());
        }

        let content_type = request.content_type.clone();
        let stored = StoredMessage {
            protocol_version: request.protocol_version,
            message_id: request.message_id,
            identity: request.identity,
            sender_device_id: request.sender_device_id,
            body: request.body,
            content_type,
            sent_at_unix: request.sent_at_unix,
            accepted_at_unix: now_unix()?,
            signature: request.signature,
        };

        messages.push(stored.clone());
        save_messages(&self.path, &messages)?;

        Ok(stored)
    }

    /// Stores a message without signature verification — for local dashboard
    /// and Com E2EE helper routes that run on localhost only.
    pub fn store_unsigned(
        &self,
        message_id: Uuid,
        identity: &str,
        sender_device_id: &str,
        body: &str,
        content_type: &str,
    ) -> AppResult<StoredMessage> {
        if body.trim().is_empty() {
            return Err("Message body cannot be empty".to_string());
        }
        if body.len() > MAX_MESSAGE_BYTES {
            return Err("Message exceeds the 64 KiB limit".to_string());
        }
        let mut messages = self
            .messages
            .lock()
            .map_err(|_| "Message-store lock failed".to_string())?;
        let message_id_str = message_id.to_string();
        if messages.iter().any(|m| m.message_id == message_id_str) {
            return Err("Message ID already exists".to_string());
        }
        let stored = StoredMessage {
            protocol_version: 1,
            message_id: message_id_str,
            identity: identity.to_string(),
            sender_device_id: sender_device_id.to_string(),
            body: body.to_string(),
            content_type: content_type.to_string(),
            sent_at_unix: now_unix()?,
            accepted_at_unix: now_unix()?,
            signature: String::new(),
        };
        messages.push(stored.clone());
        save_messages(&self.path, &messages)?;
        Ok(stored)
    }

    /// Stores a message that arrived via cross-identity federation (see
    /// `federation.rs`), rather than from a locally-paired device. The
    /// caller is responsible for verifying the sender's signature first —
    /// this method only handles size limits and deduplication.
    pub fn accept_federated(
        &self,
        message_id: String,
        from_identity: String,
        body: String,
        content_type: String,
        sent_at_unix: u64,
        signature: String,
    ) -> AppResult<StoredMessage> {
        if body.trim().is_empty() {
            return Err("Message body cannot be empty".to_string());
        }

        if body.len() > MAX_MESSAGE_BYTES {
            return Err("Message exceeds the 64 KiB limit".to_string());
        }

        Uuid::parse_str(&message_id).map_err(|error| format!("Invalid message ID: {error}"))?;

        let mut messages = self
            .messages
            .lock()
            .map_err(|_| "Message-store lock failed".to_string())?;

        if messages
            .iter()
            .any(|message| message.message_id == message_id)
        {
            return Err("Message ID already exists".to_string());
        }

        let stored = StoredMessage {
            protocol_version: 1,
            message_id,
            identity: from_identity,
            sender_device_id: "federation".to_string(),
            body,
            content_type,
            sent_at_unix,
            accepted_at_unix: now_unix()?,
            signature,
        };

        messages.push(stored.clone());
        save_messages(&self.path, &messages)?;

        Ok(stored)
    }

    /// Stores a federated message the Keep already verified at the transport
    /// boundary. Used by the EventDelivery adapter (H-05 Stage E) — the
    /// Node stores, it does not re-verify.
    pub fn accept_federated_trusted(
        &self,
        incoming: macksie_node_api::StoredMessage,
    ) -> Result<StoredMessage, String> {
        let mut messages = self
            .messages
            .lock()
            .map_err(|_| "Message-store lock failed".to_string())?;

        if messages.iter().any(|m| m.message_id == incoming.message_id) {
            return Err("Message ID already exists".to_string());
        }

        let stored = StoredMessage {
            protocol_version: 1,
            message_id: incoming.message_id,
            identity: incoming.from_identity,
            sender_device_id: "federation".to_string(),
            body: incoming.body,
            content_type: incoming.content_type,
            sent_at_unix: incoming.sent_at_unix,
            accepted_at_unix: now_unix()?,
            signature: incoming.signature_base64,
        };

        messages.push(stored.clone());
        save_messages(&self.path, &messages)?;
        Ok(stored)
    }

    pub fn list(&self) -> AppResult<Vec<StoredMessage>> {
        let messages = self
            .messages
            .lock()
            .map_err(|_| "Message-store lock failed".to_string())?;

        Ok(messages.clone())
    }

    /// Messages accepted after `since_unix` — used to answer a sibling
    /// device's sync-pull request with only what it doesn't have yet.
    pub fn list_since(&self, since_unix: u64) -> AppResult<Vec<StoredMessage>> {
        let messages = self
            .messages
            .lock()
            .map_err(|_| "Message-store lock failed".to_string())?;

        Ok(messages
            .iter()
            .filter(|message| message.accepted_at_unix > since_unix)
            .cloned()
            .collect())
    }

    /// Merges messages pulled from a sibling device of the same identity
    /// into local storage. Messages are immutable and append-only once
    /// accepted, so merging is just deduplication by `message_id` — no
    /// conflict resolution is needed. Returns how many were newly added.
    pub fn merge(&self, incoming: Vec<StoredMessage>) -> AppResult<usize> {
        let mut messages = self
            .messages
            .lock()
            .map_err(|_| "Message-store lock failed".to_string())?;

        let mut added = 0;

        for message in incoming {
            let already_present = messages
                .iter()
                .any(|existing| existing.message_id == message.message_id);

            if !already_present {
                messages.push(message);
                added += 1;
            }
        }

        if added > 0 {
            save_messages(&self.path, &messages)?;
        }

        Ok(added)
    }
}

fn message_proof_bytes(request: &SignedMessageRequest) -> AppResult<Vec<u8>> {
    let content_type = if request.content_type == "text/plain" {
        None
    } else {
        Some(request.content_type.as_str())
    };
    serde_json::to_vec(&MessageProof {
        protocol_version: request.protocol_version,
        message_id: &request.message_id,
        identity: &request.identity,
        sender_device_id: &request.sender_device_id,
        body: &request.body,
        content_type,
        sent_at_unix: request.sent_at_unix,
    })
    .map_err(|error| format!("Could not serialize message proof: {error}"))
}

fn load_messages(path: &Path) -> AppResult<Vec<StoredMessage>> {
    if !path.exists() {
        return Ok(Vec::new());
    }

    let text = crate::state_seal::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

    let file: MessageFile = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid message file {}: {error}", path.display()))?;

    Ok(file.messages)
}

fn save_messages(path: &Path, messages: &[StoredMessage]) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid message path: {}", path.display()))?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text = serde_json::to_string_pretty(&MessageFile {
        messages: messages.to_vec(),
    })
    .map_err(|error| format!("Could not serialize messages: {error}"))?;

    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))?;

    file.write_all(&crate::state_seal::seal_for(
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
        .map(|duration| duration.as_secs())
        .map_err(|error| format!("System clock is invalid: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use getrandom::{SysRng, rand_core::UnwrapErr};
    use tempfile::tempdir;

    fn signed_message() -> (SignedMessageRequest, TrustedDevice) {
        let mut random = UnwrapErr(SysRng);
        let signing_key = SigningKey::generate(&mut random);
        let device_id = Uuid::new_v4().to_string();

        let trusted = TrustedDevice {
            identity: "maxwell.macksie.com".to_string(),
            device_id: device_id.clone(),
            device_name: "macksie-client".to_string(),
            device_type: "linux-client".to_string(),
            public_key: STANDARD.encode(signing_key.verifying_key().to_bytes()),
            paired_at_unix: 1,
        };

        let mut request = SignedMessageRequest {
            protocol_version: 1,
            message_id: Uuid::new_v4().to_string(),
            identity: trusted.identity.clone(),
            sender_device_id: device_id,
            body: "Hello from Macksie.".to_string(),
            content_type: "text/plain".to_string(),
            sent_at_unix: 1,
            signature: String::new(),
        };

        let proof = message_proof_bytes(&request).expect("serialize message proof");

        let signature: Signature = signing_key.sign(&proof);
        request.signature = STANDARD.encode(signature.to_bytes());

        (request, trusted)
    }

    #[test]
    fn accepts_and_persists_signed_message() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("messages.json");
        let store = MessageStore::load_from_path(path.clone()).expect("message store");

        let (request, trusted) = signed_message();

        let stored = store
            .accept(request, &[trusted])
            .expect("accept signed message");

        let reloaded = MessageStore::load_from_path(path).expect("reload messages");

        assert_eq!(stored.body, "Hello from Macksie.");
        assert_eq!(reloaded.list().expect("message list"), vec![stored]);
    }

    #[test]
    fn rejects_tampered_message() {
        let directory = tempdir().expect("temporary directory");
        let store = MessageStore::load_from_path(directory.path().join("messages.json"))
            .expect("message store");

        let (mut request, trusted) = signed_message();
        request.body = "Tampered message".to_string();

        let error = store
            .accept(request, &[trusted])
            .expect_err("tampered message must fail");

        assert!(error.contains("signature verification failed"));
    }

    #[test]
    fn accepts_federated_message_tagged_with_origin_identity() {
        let directory = tempdir().expect("temporary directory");
        let store = MessageStore::load_from_path(directory.path().join("messages.json"))
            .expect("message store");

        let stored = store
            .accept_federated(
                Uuid::new_v4().to_string(),
                "scarlett.macksie.com".to_string(),
                "hi dad".to_string(),
                "text/plain".to_string(),
                1,
                "sig".to_string(),
            )
            .expect("accept federated message");

        assert_eq!(stored.identity, "scarlett.macksie.com");
        assert_eq!(stored.sender_device_id, "federation");
        assert_eq!(store.list().expect("list"), vec![stored]);
    }

    #[test]
    fn rejects_untrusted_sender() {
        let directory = tempdir().expect("temporary directory");
        let store = MessageStore::load_from_path(directory.path().join("messages.json"))
            .expect("message store");

        let (request, _) = signed_message();

        let error = store
            .accept(request, &[])
            .expect_err("untrusted sender must fail");

        assert!(error.contains("not trusted"));
    }

    #[test]
    fn merge_adds_only_new_messages_by_id() {
        let directory = tempdir().expect("temporary directory");
        let store = MessageStore::load_from_path(directory.path().join("messages.json"))
            .expect("message store");

        let (request, trusted) = signed_message();
        let existing = store
            .accept(request, &[trusted])
            .expect("accept signed message");

        let duplicate = existing.clone();

        let incoming_new = StoredMessage {
            protocol_version: 1,
            message_id: Uuid::new_v4().to_string(),
            identity: "scarlett.macksie.com".to_string(),
            sender_device_id: "federation".to_string(),
            body: "from another device".to_string(),
            content_type: "text/plain".to_string(),
            sent_at_unix: 2,
            accepted_at_unix: 2,
            signature: "sig".to_string(),
        };

        let added = store
            .merge(vec![duplicate, incoming_new.clone()])
            .expect("merge messages");

        assert_eq!(added, 1);

        let all = store.list().expect("list");
        assert_eq!(all.len(), 2);
        assert!(
            all.iter()
                .any(|message| message.message_id == incoming_new.message_id)
        );
    }

    #[test]
    fn list_since_excludes_already_seen_messages() {
        let directory = tempdir().expect("temporary directory");
        let store = MessageStore::load_from_path(directory.path().join("messages.json"))
            .expect("message store");

        let (request, trusted) = signed_message();
        let stored = store
            .accept(request, &[trusted])
            .expect("accept signed message");

        assert_eq!(
            store.list_since(0).expect("list since epoch"),
            vec![stored.clone()]
        );

        assert!(
            store
                .list_since(stored.accepted_at_unix)
                .expect("list since now")
                .is_empty()
        );
    }
}
