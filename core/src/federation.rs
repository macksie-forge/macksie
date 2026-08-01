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
    identity: String,
    address: String,
    public_key: String,
    #[serde(default)]
    tls_certificate_sha256: Option<String>,
    last_seen_unix: u64,
}

#[derive(Serialize)]
struct DeviceListRequest {
    protocol_version: u8,
    identity: String,
    requesting_device_id: String,
    requested_at_unix: u64,
    signature: String,
}

#[derive(Serialize)]
struct DeviceListProofV1<'a> {
    protocol_version: u8,
    identity: &'a str,
    requesting_device_id: &'a str,
    requested_at_unix: u64,
}

fn device_list_proof(
    identity: &str,
    requesting_device_id: &str,
    requested_at_unix: u64,
) -> AppResult<Vec<u8>> {
    serde_json::to_vec(&DeviceListProofV1 {
        protocol_version: 1,
        identity,
        requesting_device_id,
        requested_at_unix,
    })
    .map_err(|error| format!("Could not serialize device-list proof: {error}"))
}

/// One of this identity's own devices, as seen by the Directory — used for
/// same-identity multi-device sync (see `sync.rs`), distinct from the
/// single-address `resolve` used for cross-identity federation delivery.
#[derive(Clone, Debug, Deserialize)]
pub struct SiblingDevice {
    pub identity: String,
    pub device_id: String,
    pub address: String,
    pub public_key: String,
    #[serde(default)]
    pub tls_certificate_sha256: Option<String>,
    pub last_seen_unix: u64,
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
            http: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("redirect-free reqwest client configuration is valid"),
        }
    }

    /// Looks up an identity's current address and public key via the
    /// Macksie Directory. Returns Ok(None) if the identity has never
    /// registered (distinct from a network/transport error).
    pub async fn resolve(&self, identity: &str) -> AppResult<Option<(String, String)>> {
        Ok(self
            .resolve_transport(identity)
            .await?
            .map(|(address, public_key, _)| (address, public_key)))
    }

    /// Resolves the address, signing key, and identity-signed TLS certificate
    /// pin. The wire field remains optional so an obsolete or nonconforming
    /// Directory response is parsed and then rejected by pinned peer delivery.
    pub async fn resolve_transport(
        &self,
        identity: &str,
    ) -> AppResult<Option<(String, String, Option<String>)>> {
        crate::identity::validate_identity_name(identity)?;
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

        validate_directory_entry(identity, &entry.identity, entry.last_seen_unix)?;

        Ok(Some((
            entry.address,
            entry.public_key,
            entry.tls_certificate_sha256,
        )))
    }

    /// Every currently-registered device for an identity (per the
    /// Directory) — used to find this identity's *other* devices for
    /// multi-device sync.
    pub async fn list_siblings(
        &self,
        identity: &str,
        requesting_device_id: &str,
        keys: &DeviceKeys,
    ) -> AppResult<Vec<SiblingDevice>> {
        crate::identity::validate_identity_name(identity)?;
        let requested_at_unix = now_unix()?;
        let proof = device_list_proof(identity, requesting_device_id, requested_at_unix)?;
        let request = DeviceListRequest {
            protocol_version: 1,
            identity: identity.to_string(),
            requesting_device_id: requesting_device_id.to_string(),
            requested_at_unix,
            signature: keys.sign_base64(&proof),
        };
        let url = format!("{}/api/v1/directory/{identity}/devices", self.directory_url);

        let response = self
            .http
            .post(&url)
            .json(&request)
            .send()
            .await
            .map_err(|error| format!("Could not reach the directory: {error}"))?;

        if !response.status().is_success() {
            return Err(format!(
                "Directory device list failed: HTTP {}",
                response.status()
            ));
        }

        let siblings: Vec<SiblingDevice> = response
            .json()
            .await
            .map_err(|error| format!("Invalid directory response: {error}"))?;
        for sibling in &siblings {
            validate_directory_entry(identity, &sibling.identity, sibling.last_seen_unix)?;
        }
        Ok(siblings)
    }

    /// Registers this device's current address with the Directory under
    /// `identity`, signed with this device's own key. Must be called again
    /// periodically (see `lib.rs`) so lookups reflect whether it's online.
    /// Production Directory trust is identity-wide. Until Kin carries an
    /// explicit signed device-key delegation, sibling Cores must restore the
    /// same identity signing key; a new device ID cannot establish a new key.
    pub async fn register_transport(
        &self,
        identity: &str,
        device_id: &str,
        address: &str,
        tls_certificate_sha256: Option<&str>,
        keys: &DeviceKeys,
    ) -> AppResult<()> {
        crate::identity::validate_identity_name(identity)?;
        let registered_at_unix = now_unix()?;
        let public_key = keys.public_key_base64();
        let protocol_version = if tls_certificate_sha256.is_some() {
            2
        } else {
            1
        };
        let proof = registration_proof(
            protocol_version,
            identity,
            device_id,
            address,
            &public_key,
            tls_certificate_sha256,
            registered_at_unix,
        )?;

        let request = RegistrationRequest {
            protocol_version,
            identity: identity.to_string(),
            device_id: device_id.to_string(),
            address: address.to_string(),
            public_key,
            tls_certificate_sha256: tls_certificate_sha256.map(str::to_string),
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
        let Some((address, _public_key, certificate_sha256)) =
            self.resolve_transport(to_identity).await?
        else {
            return Err(format!(
                "{to_identity} is not registered with the directory"
            ));
        };
        let client =
            crate::tls::client_for_peer(&self.http, &address, certificate_sha256.as_deref())?;
        deliver_to_address(&client, &address, from_identity, to_identity, body, keys).await
    }
}

fn validate_directory_entry(
    requested_identity: &str,
    returned_identity: &str,
    last_seen_unix: u64,
) -> AppResult<()> {
    if returned_identity != requested_identity {
        return Err("Directory returned an entry for a different identity".to_string());
    }
    const MAX_DIRECTORY_ENTRY_AGE_SECONDS: u64 = 20 * 60;
    let now = now_unix()?;
    if now.saturating_sub(last_seen_unix) > MAX_DIRECTORY_ENTRY_AGE_SECONDS
        || last_seen_unix > now.saturating_add(300)
    {
        return Err("Directory returned a stale or future-dated endpoint".to_string());
    }
    Ok(())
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
    deliver_to_address_with_content_type(
        http,
        address,
        from_identity,
        to_identity,
        body,
        "text/plain",
        keys,
    )
    .await
    .map(|_| ())
}

/// Delivers a signed message while binding its explicit media type into the
/// signature. Com uses this for E2EE envelopes so receivers never confuse
/// ciphertext with displayable text.
pub async fn deliver_to_address_with_content_type(
    http: &reqwest::Client,
    address: &str,
    from_identity: &str,
    to_identity: &str,
    body: &str,
    content_type: &str,
    keys: &DeviceKeys,
) -> AppResult<String> {
    let sent_at_unix = now_unix()?;
    let message_id = Uuid::new_v4().to_string();
    let proof_content_type = if content_type == "text/plain" {
        None
    } else {
        Some(content_type)
    };

    let proof = serde_json::to_vec(&FederatedMessageProof {
        protocol_version: 1,
        message_id: &message_id,
        from_identity,
        to_identity,
        body,
        content_type: proof_content_type,
        sent_at_unix,
    })
    .map_err(|error| format!("Could not serialize federation proof: {error}"))?;

    let message = FederatedMessage {
        protocol_version: 1,
        message_id: message_id.clone(),
        from_identity: from_identity.to_string(),
        to_identity: to_identity.to_string(),
        body: body.to_string(),
        content_type: content_type.to_string(),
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

    Ok(message_id)
}

/// Delivers an already-signed Kin grant to the audience identity's Core.
/// Unlike [`deliver_to_address`], a Kin [`Grant`] is self-authenticating
/// (see `kin.rs`'s `proof_bytes`/`signature`), so there is no extra signing
/// step here — this is a plain authenticated delivery.
pub async fn deliver_kin_grant(
    http: &reqwest::Client,
    address: &str,
    grant: &Grant,
) -> AppResult<()> {
    let url = format!(
        "{}/api/v1/federation/kin/grants",
        address.trim_end_matches('/')
    );

    let response = http.post(&url).json(grant).send().await.map_err(|error| {
        format!(
            "Could not reach {}'s Core: {error}",
            grant.audience_identity
        )
    })?;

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
    deliver_signed_event(http, address, "endings", ending, &ending.ended_by_identity).await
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
struct RegistrationProofV1<'a> {
    protocol_version: u8,
    identity: &'a str,
    device_id: &'a str,
    address: &'a str,
    public_key: &'a str,
    registered_at_unix: u64,
}

#[derive(Serialize)]
struct RegistrationProofV2<'a> {
    protocol_version: u8,
    identity: &'a str,
    device_id: &'a str,
    address: &'a str,
    public_key: &'a str,
    tls_certificate_sha256: &'a str,
    registered_at_unix: u64,
}

#[derive(Serialize)]
struct RegistrationRequest {
    protocol_version: u8,
    identity: String,
    device_id: String,
    address: String,
    public_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    tls_certificate_sha256: Option<String>,
    registered_at_unix: u64,
    signature: String,
}

fn registration_proof(
    protocol_version: u8,
    identity: &str,
    device_id: &str,
    address: &str,
    public_key: &str,
    tls_certificate_sha256: Option<&str>,
    registered_at_unix: u64,
) -> AppResult<Vec<u8>> {
    match (protocol_version, tls_certificate_sha256) {
        (1, None) => serde_json::to_vec(&RegistrationProofV1 {
            protocol_version,
            identity,
            device_id,
            address,
            public_key,
            registered_at_unix,
        }),
        (2, Some(fingerprint)) => serde_json::to_vec(&RegistrationProofV2 {
            protocol_version,
            identity,
            device_id,
            address,
            public_key,
            tls_certificate_sha256: fingerprint,
            registered_at_unix,
        }),
        _ => return Err("invalid Directory transport proof version".to_string()),
    }
    .map_err(|error| format!("Could not serialize registration proof: {error}"))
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

    #[test]
    fn directory_device_list_proof_matches_v1_interop_vector() {
        let proof = device_list_proof("maxwell.macksie.com", "phone-main", 1_785_583_200)
            .expect("device-list proof");
        assert_eq!(
            proof,
            br#"{"protocol_version":1,"identity":"maxwell.macksie.com","requesting_device_id":"phone-main","requested_at_unix":1785583200}"#,
        );
    }

    #[test]
    fn directory_v2_transport_proof_binds_certificate_pin_and_version() {
        let first = registration_proof(
            2,
            "maxwell.macksie.com",
            "megadesk",
            "https://192.0.2.10:7332",
            "identity-key",
            Some(&"ab".repeat(32)),
            42,
        )
        .expect("v2 proof");
        let changed_pin = registration_proof(
            2,
            "maxwell.macksie.com",
            "megadesk",
            "https://192.0.2.10:7332",
            "identity-key",
            Some(&"cd".repeat(32)),
            42,
        )
        .expect("changed v2 proof");

        assert_ne!(first, changed_pin);
        assert!(
            registration_proof(
                1,
                "maxwell.macksie.com",
                "megadesk",
                "https://192.0.2.10:7332",
                "identity-key",
                Some(&"ab".repeat(32)),
                42,
            )
            .is_err()
        );
        assert!(
            registration_proof(
                2,
                "maxwell.macksie.com",
                "megadesk",
                "https://192.0.2.10:7332",
                "identity-key",
                None,
                42,
            )
            .is_err()
        );
    }

    #[test]
    fn directory_response_is_bound_to_requested_identity_and_freshness() {
        let now = now_unix().expect("now");
        validate_directory_entry("maxwell.macksie.com", "maxwell.macksie.com", now)
            .expect("matching fresh entry");
        assert!(
            validate_directory_entry("maxwell.macksie.com", "mallory.macksie.com", now)
                .unwrap_err()
                .contains("different identity")
        );
        assert!(
            validate_directory_entry(
                "maxwell.macksie.com",
                "maxwell.macksie.com",
                now - 20 * 60 - 1,
            )
            .unwrap_err()
            .contains("stale")
        );
        assert!(
            validate_directory_entry("maxwell.macksie.com", "maxwell.macksie.com", now + 301,)
                .unwrap_err()
                .contains("future-dated")
        );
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
    fn encrypted_content_type_is_covered_by_the_signature() {
        let key = generate_key();
        let mut message = signed_message(&key);
        message.body = r#"{"ciphertext":"opaque"}"#.to_string();
        message.content_type = "application/vnd.macksie.e2ee".to_string();
        let proof = serde_json::to_vec(&FederatedMessageProof {
            protocol_version: message.protocol_version,
            message_id: &message.message_id,
            from_identity: &message.from_identity,
            to_identity: &message.to_identity,
            body: &message.body,
            content_type: Some(&message.content_type),
            sent_at_unix: message.sent_at_unix,
        })
        .expect("serialize encrypted proof");
        message.signature = STANDARD.encode(key.sign(&proof).to_bytes());
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());

        verify_federated_message(&message, &public_key).expect("encrypted message must verify");
        message.content_type = "text/plain".to_string();
        assert!(verify_federated_message(&message, &public_key).is_err());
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
