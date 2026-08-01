use crate::{
    crypto::DeviceKeys,
    error::AppResult,
    kin::{Grant, RelationshipEnding, RelationshipProposal, RelationshipResponse, Revocation},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const MAX_FEDERATED_MESSAGE_BYTES: usize = 64 * 1024;

#[derive(Debug, Deserialize)]
struct DirectoryEntry {
    address: String,
    public_key: String,
}

/// One of this identity's own devices, as seen by the Directory — used for
/// same-identity multi-device sync (see `sync.rs`), distinct from the
/// single-address `resolve` used for cross-identity federation delivery.
#[derive(Clone, Debug, Deserialize)]
pub struct SiblingDevice {
    pub device_id: String,
    pub address: String,
    pub public_key: String,
}

/// A request from a locally-trusted device, asking its own Core to relay
/// a message outward to another identity. Verified against the device's
/// already-trusted public key (see `pairing.rs`) — distinct from the
/// Core-to-Core signing used for the `FederatedMessage` itself.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RelaySendRequest {
    pub protocol_version: u8,
    pub message_id: String,
    pub sender_device_id: String,
    pub to_identity: String,
    pub body: String,
    pub sent_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct RelaySendProof<'a> {
    protocol_version: u8,
    message_id: &'a str,
    sender_device_id: &'a str,
    to_identity: &'a str,
    body: &'a str,
    sent_at_unix: u64,
}

impl RelaySendRequest {
    pub fn verify(&self, device_public_key_base64: &str) -> AppResult<()> {
        let public_key_data = STANDARD
            .decode(device_public_key_base64)
            .map_err(|error| format!("Invalid device public key encoding: {error}"))?;

        let public_key_bytes: [u8; 32] = public_key_data
            .try_into()
            .map_err(|_| "Device public key must contain 32 bytes".to_string())?;

        let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
            .map_err(|error| format!("Invalid device Ed25519 key: {error}"))?;

        let signature_data = STANDARD
            .decode(&self.signature)
            .map_err(|error| format!("Invalid signature encoding: {error}"))?;

        let signature = Signature::from_slice(&signature_data)
            .map_err(|error| format!("Invalid signature: {error}"))?;

        let proof = serde_json::to_vec(&RelaySendProof {
            protocol_version: self.protocol_version,
            message_id: &self.message_id,
            sender_device_id: &self.sender_device_id,
            to_identity: &self.to_identity,
            body: &self.body,
            sent_at_unix: self.sent_at_unix,
        })
        .map_err(|error| format!("Could not serialize relay proof: {error}"))?;

        verifying_key
            .verify_strict(&proof, &signature)
            .map_err(|_| "Relay request signature verification failed".to_string())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FederatedMessage {
    pub protocol_version: u8,
    pub message_id: String,
    pub from_identity: String,
    pub to_identity: String,
    pub body: String,
    #[serde(default = "default_content_type")]
    pub content_type: String,
    pub sent_at_unix: u64,
    pub signature: String,
}

fn default_content_type() -> String {
    "text/plain".to_string()
}

#[derive(Serialize)]
struct FederatedMessageProof<'a> {
    protocol_version: u8,
    message_id: &'a str,
    from_identity: &'a str,
    to_identity: &'a str,
    body: &'a str,
    content_type: Option<&'a str>,
    sent_at_unix: u64,
}

#[derive(Clone)]
pub struct FederationClient {
    directory_url: String,
    http: reqwest::Client,
}

impl FederationClient {
    pub fn new(directory_url: String) -> Self {
        Self {
            directory_url: directory_url.trim_end_matches('/').to_string(),
            http: reqwest::Client::new(),
        }
    }

    /// Looks up an identity's current address and public key via the
    /// Macksie Directory. Returns Ok(None) if the identity has never
    /// registered (distinct from a network/transport error).
    pub async fn resolve(&self, identity: &str) -> AppResult<Option<(String, String)>> {
        let url = format!("{}/api/v1/directory/{identity}", self.directory_url);

        let response = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|error| format!("Could not reach the directory: {error}"))?;

        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }

        if !response.status().is_success() {
            return Err(format!(
                "Directory lookup failed: HTTP {}",
                response.status()
            ));
        }

        let entry: DirectoryEntry = response
            .json()
            .await
            .map_err(|error| format!("Invalid directory response: {error}"))?;

        Ok(Some((entry.address, entry.public_key)))
    }

    /// Every currently-registered device for an identity (per the
    /// Directory) — used to find this identity's *other* devices for
    /// multi-device sync.
    pub async fn list_siblings(&self, identity: &str) -> AppResult<Vec<SiblingDevice>> {
        let url = format!("{}/api/v1/directory/{identity}/devices", self.directory_url);

        let response = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|error| format!("Could not reach the directory: {error}"))?;

        if !response.status().is_success() {
            return Err(format!(
                "Directory device list failed: HTTP {}",
                response.status()
            ));
        }

        response
            .json()
            .await
            .map_err(|error| format!("Invalid directory response: {error}"))
    }

    /// Registers this device's current address with the Directory under
    /// `identity`, signed with this device's own key. Must be called again
    /// periodically (see `lib.rs`) so lookups reflect whether it's online.
    /// `device_id` scopes trust-on-first-use to this device specifically,
    /// so other devices of the same identity can register independently.
    pub async fn register(
        &self,
        identity: &str,
        device_id: &str,
        address: &str,
        keys: &DeviceKeys,
    ) -> AppResult<()> {
        let registered_at_unix = now_unix()?;
        let public_key = keys.public_key_base64();

        let proof = serde_json::to_vec(&RegistrationProof {
            protocol_version: 1,
            identity,
            device_id,
            address,
            public_key: &public_key,
            registered_at_unix,
        })
        .map_err(|error| format!("Could not serialize registration proof: {error}"))?;

        let request = RegistrationRequest {
            protocol_version: 1,
            identity: identity.to_string(),
            device_id: device_id.to_string(),
            address: address.to_string(),
            public_key,
            registered_at_unix,
            signature: keys.sign_base64(&proof),
        };

        let url = format!("{}/api/v1/directory/{identity}", self.directory_url);

        let response = self
            .http
            .put(&url)
            .json(&request)
            .send()
            .await
            .map_err(|error| format!("Could not reach the directory: {error}"))?;

        if !response.status().is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(format!("Directory registration failed: {text}"));
        }

        Ok(())
    }

    /// Signs and delivers a message directly to another identity's Core,
    /// resolving its address via the Directory first.
    pub async fn send(
        &self,
        from_identity: &str,
        to_identity: &str,
        body: &str,
        keys: &DeviceKeys,
    ) -> AppResult<()> {
        let Some((address, _public_key)) = self.resolve(to_identity).await? else {
            return Err(format!(
                "{to_identity} is not registered with the directory"
            ));
        };

        deliver_to_address(&self.http, &address, from_identity, to_identity, body, keys).await
    }
}

/// Signs and delivers a message directly to a known Core address — the
/// shared last mile for both Directory-resolved delivery
/// ([`FederationClient::send`]) and mesh-resolved delivery (see `mesh.rs`),
/// which skips the Directory lookup entirely in favor of an address learned
/// from a local network announcement.
pub async fn deliver_to_address(
    http: &reqwest::Client,
    address: &str,
    from_identity: &str,
    to_identity: &str,
    body: &str,
    keys: &DeviceKeys,
) -> AppResult<()> {
    let sent_at_unix = now_unix()?;
    let message_id = Uuid::new_v4().to_string();

    let proof = serde_json::to_vec(&FederatedMessageProof {
        protocol_version: 1,
        message_id: &message_id,
        from_identity,
        to_identity,
        body,
        content_type: None,
        sent_at_unix,
    })
    .map_err(|error| format!("Could not serialize federation proof: {error}"))?;

    let message = FederatedMessage {
        protocol_version: 1,
        message_id,
        from_identity: from_identity.to_string(),
        to_identity: to_identity.to_string(),
        body: body.to_string(),
        content_type: "text/plain".to_string(),
        sent_at_unix,
        signature: keys.sign_base64(&proof),
    };

    let url = format!(
        "{}/api/v1/federation/messages",
        address.trim_end_matches('/')
    );

    let response = http
        .post(&url)
        .json(&message)
        .send()
        .await
        .map_err(|error| format!("Could not reach {to_identity}'s Core: {error}"))?;

    if !response.status().is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(format!("{to_identity}'s Core rejected the message: {text}"));
    }

    Ok(())
}

/// Delivers an already-signed Kin grant to the audience identity's Core.
/// Unlike [`deliver_to_address`], a Kin [`Grant`] is self-authenticating
/// (see `kin.rs`'s `proof_bytes`/`signature`), so there is no extra signing
/// step here — this is a plain authenticated delivery.
pub async fn deliver_kin_grant(http: &reqwest::Client, address: &str, grant: &Grant) -> AppResult<()> {
    let url = format!(
        "{}/api/v1/federation/kin/grants",
        address.trim_end_matches('/')
    );

    let response = http
        .post(&url)
        .json(grant)
        .send()
        .await
        .map_err(|error| format!("Could not reach {}'s Core: {error}", grant.audience_identity))?;

    if !response.status().is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(format!(
            "{}'s Core rejected the grant: {text}",
            grant.audience_identity
        ));
    }

    Ok(())
}

/// Delivers an already-signed Kin revocation to the audience identity's
/// Core. `audience_identity` isn't carried on [`Revocation`] itself (only
/// the revoker is), so the caller — which already looked up the original
/// grant to find where to deliver — passes it through for error messages.
pub async fn deliver_kin_revocation(
    http: &reqwest::Client,
    address: &str,
    revocation: &Revocation,
    audience_identity: &str,
) -> AppResult<()> {
    let url = format!(
        "{}/api/v1/federation/kin/revocations",
        address.trim_end_matches('/')
    );

    let response = http
        .post(&url)
        .json(revocation)
        .send()
        .await
        .map_err(|error| format!("Could not reach {audience_identity}'s Core: {error}"))?;

    if !response.status().is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(format!(
            "{audience_identity}'s Core rejected the revocation: {text}"
        ));
    }

    Ok(())
}

/// Delivers an already-signed Kin relationship proposal to the recipient's
/// Core. Self-authenticating like [`deliver_kin_grant`] — the recipient
/// resolves the proposer's Directory key and verifies the signature there,
/// never from the request body.
pub async fn deliver_relationship_proposal(
    http: &reqwest::Client,
    address: &str,
    proposal: &RelationshipProposal,
) -> AppResult<()> {
    deliver_signed_event(
        http,
        address,
        "proposals",
        proposal,
        &proposal.recipient_identity,
    )
    .await
}

/// Delivers an already-signed Kin relationship response to the proposer's
/// Core.
pub async fn deliver_relationship_response(
    http: &reqwest::Client,
    address: &str,
    response: &RelationshipResponse,
) -> AppResult<()> {
    // The response itself doesn't carry the proposer; the relationship_id
    // does, and the receiving Core resolves the relationship before
    // accepting, so the audience name is only used in error messages here.
    deliver_signed_event(
        http,
        address,
        "responses",
        response,
        &response.responder_identity,
    )
    .await
}

/// Delivers an already-signed Kin relationship ending to the other party's
/// Core.
pub async fn deliver_relationship_ending(
    http: &reqwest::Client,
    address: &str,
    ending: &RelationshipEnding,
) -> AppResult<()> {
    deliver_signed_event(
        http,
        address,
        "endings",
        ending,
        &ending.ended_by_identity,
    )
    .await
}

/// Shared body of the relationship-event deliveries: POST the already-signed
/// event to the peer's Core and surface any rejection.
async fn deliver_signed_event<T: serde::Serialize>(
    http: &reqwest::Client,
    address: &str,
    endpoint_path: &str,
    event: &T,
    audience_identity: &str,
) -> AppResult<()> {
    let url = format!(
        "{}/api/v1/federation/kin/{endpoint_path}",
        address.trim_end_matches('/')
    );

    let response = http
        .post(&url)
        .json(event)
        .send()
        .await
        .map_err(|error| format!("Could not reach {audience_identity}'s Core: {error}"))?;

    if !response.status().is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(format!(
            "{audience_identity}'s Core rejected the Kin event: {text}"
        ));
    }

    Ok(())
}

/// Verifies a federated message was actually signed by `sender_public_key`.
/// Called by the server after resolving the sender's public key via the
/// Directory (see `server.rs`'s federation inbox handler).
pub fn verify_federated_message(
    message: &FederatedMessage,
    sender_public_key_base64: &str,
) -> AppResult<()> {
    if message.protocol_version != 1 {
        return Err("Unsupported federation protocol version".to_string());
    }

    if message.body.trim().is_empty() {
        return Err("Message body cannot be empty".to_string());
    }

    if message.body.len() > MAX_FEDERATED_MESSAGE_BYTES {
        return Err("Message exceeds the 64 KiB limit".to_string());
    }

    Uuid::parse_str(&message.message_id).map_err(|error| format!("Invalid message ID: {error}"))?;

    let public_key_data = STANDARD
        .decode(sender_public_key_base64)
        .map_err(|error| format!("Invalid sender public key encoding: {error}"))?;

    let public_key_bytes: [u8; 32] = public_key_data
        .try_into()
        .map_err(|_| "Sender public key must contain 32 bytes".to_string())?;

    let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
        .map_err(|error| format!("Invalid sender Ed25519 key: {error}"))?;

    let signature_data = STANDARD
        .decode(&message.signature)
        .map_err(|error| format!("Invalid message signature encoding: {error}"))?;

    let signature = Signature::from_slice(&signature_data)
        .map_err(|error| format!("Invalid message signature: {error}"))?;

    let content_type = if message.content_type == "text/plain" {
        None
    } else {
        Some(message.content_type.as_str())
    };
    let proof = serde_json::to_vec(&FederatedMessageProof {
        protocol_version: message.protocol_version,
        message_id: &message.message_id,
        from_identity: &message.from_identity,
        to_identity: &message.to_identity,
        body: &message.body,
        content_type,
        sent_at_unix: message.sent_at_unix,
    })
    .map_err(|error| format!("Could not serialize federation proof: {error}"))?;

    verifying_key
        .verify_strict(&proof, &signature)
        .map_err(|_| "Federated message signature verification failed".to_string())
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

#[derive(Serialize)]
struct RegistrationRequest {
    protocol_version: u8,
    identity: String,
    device_id: String,
    address: String,
    public_key: String,
    registered_at_unix: u64,
    signature: String,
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

    fn generate_key() -> SigningKey {
        let mut random = UnwrapErr(SysRng);
        SigningKey::generate(&mut random)
    }

    fn signed_message(signing_key: &SigningKey) -> FederatedMessage {
        let mut message = FederatedMessage {
            protocol_version: 1,
            message_id: Uuid::new_v4().to_string(),
            from_identity: "scarlett.macksie.com".to_string(),
            to_identity: "maxwell.macksie.com".to_string(),
            body: "hi dad".to_string(),
            content_type: "text/plain".to_string(),
            sent_at_unix: 1,
            signature: String::new(),
        };

        let proof = serde_json::to_vec(&FederatedMessageProof {
            protocol_version: message.protocol_version,
            message_id: &message.message_id,
            from_identity: &message.from_identity,
            to_identity: &message.to_identity,
            body: &message.body,
            content_type: None,
            sent_at_unix: message.sent_at_unix,
        })
        .expect("serialize proof");

        let signature: Signature = signing_key.sign(&proof);
        message.signature = STANDARD.encode(signature.to_bytes());

        message
    }

    #[test]
    fn verifies_correctly_signed_message() {
        let key = generate_key();
        let message = signed_message(&key);
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());

        verify_federated_message(&message, &public_key).expect("valid signature must verify");
    }

    #[test]
    fn rejects_tampered_message() {
        let key = generate_key();
        let mut message = signed_message(&key);
        message.body = "tampered".to_string();
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());

        let error = verify_federated_message(&message, &public_key)
            .expect_err("tampered message must fail");

        assert!(error.contains("signature verification failed"));
    }

    #[test]
    fn verifies_correctly_signed_relay_request() {
        let key = generate_key();

        let mut request = RelaySendRequest {
            protocol_version: 1,
            message_id: Uuid::new_v4().to_string(),
            sender_device_id: Uuid::new_v4().to_string(),
            to_identity: "scarlett.macksie.com".to_string(),
            body: "hi scarlett".to_string(),
            sent_at_unix: 1,
            signature: String::new(),
        };

        let proof = serde_json::to_vec(&RelaySendProof {
            protocol_version: request.protocol_version,
            message_id: &request.message_id,
            sender_device_id: &request.sender_device_id,
            to_identity: &request.to_identity,
            body: &request.body,
            sent_at_unix: request.sent_at_unix,
        })
        .expect("serialize proof");

        let signature: Signature = key.sign(&proof);
        request.signature = STANDARD.encode(signature.to_bytes());

        let public_key = STANDARD.encode(key.verifying_key().to_bytes());
        request
            .verify(&public_key)
            .expect("valid relay request must verify");
    }

    #[test]
    fn rejects_tampered_relay_request() {
        let key = generate_key();

        let mut request = RelaySendRequest {
            protocol_version: 1,
            message_id: Uuid::new_v4().to_string(),
            sender_device_id: Uuid::new_v4().to_string(),
            to_identity: "scarlett.macksie.com".to_string(),
            body: "hi scarlett".to_string(),
            sent_at_unix: 1,
            signature: String::new(),
        };

        let proof = serde_json::to_vec(&RelaySendProof {
            protocol_version: request.protocol_version,
            message_id: &request.message_id,
            sender_device_id: &request.sender_device_id,
            to_identity: &request.to_identity,
            body: &request.body,
            sent_at_unix: request.sent_at_unix,
        })
        .expect("serialize proof");

        let signature: Signature = key.sign(&proof);
        request.signature = STANDARD.encode(signature.to_bytes());
        request.body = "tampered".to_string();

        let public_key = STANDARD.encode(key.verifying_key().to_bytes());
        let error = request
            .verify(&public_key)
            .expect_err("tampered relay request must fail");

        assert!(error.contains("signature verification failed"));
    }

    #[test]
    fn rejects_wrong_public_key() {
        let key = generate_key();
        let message = signed_message(&key);
        let wrong_key = generate_key();
        let wrong_public_key = STANDARD.encode(wrong_key.verifying_key().to_bytes());

        let error =
            verify_federated_message(&message, &wrong_public_key).expect_err("wrong key must fail");

        assert!(error.contains("signature verification failed"));
    }
}
