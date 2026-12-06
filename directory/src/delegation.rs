use crate::error::AppResult;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const MAX_DELEGATION_SECONDS: u64 = 90 * 24 * 60 * 60;
const ALLOWED_PURPOSES: [&str; 5] = [
    "beacon.sign",
    "directory.list-siblings",
    "directory.register",
    "federation.sign",
    "kin.sign",
];

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DeviceDelegationV1 {
    pub protocol_version: u8,
    pub delegation_id: String,
    pub identity: String,
    pub device_id: String,
    pub device_signing_public_key_base64: String,
    pub key_epoch: u64,
    pub purposes: Vec<String>,
    pub not_before_unix: u64,
    pub expires_at_unix: u64,
    pub issued_at_unix: u64,
    pub root_signature_base64: String,
}

#[derive(Serialize)]
struct DeviceDelegationProofV1<'a> {
    protocol_version: u8,
    delegation_id: &'a str,
    identity: &'a str,
    device_id: &'a str,
    device_signing_public_key_base64: &'a str,
    key_epoch: u64,
    purposes: &'a [String],
    not_before_unix: u64,
    expires_at_unix: u64,
    issued_at_unix: u64,
}

pub fn delegation_proof(delegation: &DeviceDelegationV1) -> AppResult<Vec<u8>> {
    serde_json::to_vec(&DeviceDelegationProofV1 {
        protocol_version: delegation.protocol_version,
        delegation_id: &delegation.delegation_id,
        identity: &delegation.identity,
        device_id: &delegation.device_id,
        device_signing_public_key_base64: &delegation.device_signing_public_key_base64,
        key_epoch: delegation.key_epoch,
        purposes: &delegation.purposes,
        not_before_unix: delegation.not_before_unix,
        expires_at_unix: delegation.expires_at_unix,
        issued_at_unix: delegation.issued_at_unix,
    })
    .map_err(|error| format!("Could not serialize device-delegation proof: {error}"))
}

pub fn verify_device_delegation(
    delegation: &DeviceDelegationV1,
    root_public_key_base64: &str,
    now_unix: u64,
    required_purposes: &[&str],
) -> AppResult<()> {
    if delegation.protocol_version != 1 {
        return Err("unsupported device-delegation protocol version".to_string());
    }
    crate::registry::validate_identity(&delegation.identity)?;
    crate::registry::validate_device_id(&delegation.device_id)?;
    validate_uuid(&delegation.delegation_id)?;
    crate::registry::validate_public_key(
        &delegation.device_signing_public_key_base64,
        &delegation.identity,
    )?;
    if delegation.key_epoch == 0 {
        return Err("device-delegation key_epoch must be positive".to_string());
    }
    validate_purposes(&delegation.purposes, required_purposes)?;
    if delegation.not_before_unix >= delegation.expires_at_unix {
        return Err("device-delegation validity interval is empty".to_string());
    }
    if delegation.expires_at_unix - delegation.not_before_unix > MAX_DELEGATION_SECONDS {
        return Err("device delegation exceeds the 90-day validity limit".to_string());
    }
    if delegation.issued_at_unix < delegation.not_before_unix
        || delegation.issued_at_unix >= delegation.expires_at_unix
    {
        return Err(
            "device-delegation issued_at_unix is outside its validity interval".to_string(),
        );
    }
    if now_unix < delegation.not_before_unix {
        return Err("device delegation is not valid yet".to_string());
    }
    if now_unix >= delegation.expires_at_unix {
        return Err("device delegation has expired".to_string());
    }

    let root_key = decode_verifying_key(root_public_key_base64, "identity root")?;
    let signature_data = STANDARD
        .decode(&delegation.root_signature_base64)
        .map_err(|error| format!("Invalid root signature encoding: {error}"))?;
    let signature = Signature::from_slice(&signature_data)
        .map_err(|error| format!("Invalid root signature: {error}"))?;
    root_key
        .verify_strict(&delegation_proof(delegation)?, &signature)
        .map_err(|_| "device-delegation root signature verification failed".to_string())
}

fn validate_uuid(value: &str) -> AppResult<()> {
    let parsed =
        Uuid::parse_str(value).map_err(|_| "delegation_id must be a canonical UUID".to_string())?;
    if parsed.hyphenated().to_string() != value {
        return Err("delegation_id must be a canonical lowercase UUID".to_string());
    }
    Ok(())
}

fn validate_purposes(purposes: &[String], required: &[&str]) -> AppResult<()> {
    if purposes.is_empty() {
        return Err("device delegation must contain at least one purpose".to_string());
    }
    if !purposes.windows(2).all(|pair| pair[0] < pair[1]) {
        return Err("device-delegation purposes must be sorted and unique".to_string());
    }
    if purposes
        .iter()
        .any(|purpose| !ALLOWED_PURPOSES.contains(&purpose.as_str()))
    {
        return Err("device delegation contains an unknown purpose".to_string());
    }
    if required
        .iter()
        .any(|required| !purposes.iter().any(|purpose| purpose == required))
    {
        return Err("device delegation lacks a required purpose".to_string());
    }
    Ok(())
}

fn decode_verifying_key(value: &str, label: &str) -> AppResult<VerifyingKey> {
    let decoded = STANDARD
        .decode(value)
        .map_err(|error| format!("Invalid {label} public key encoding: {error}"))?;
    let bytes: [u8; 32] = decoded
        .try_into()
        .map_err(|_| format!("{label} public key must contain exactly 32 bytes"))?;
    VerifyingKey::from_bytes(&bytes)
        .map_err(|error| format!("Invalid {label} Ed25519 key: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn signed_delegation(root: &SigningKey) -> DeviceDelegationV1 {
        let device = SigningKey::from_bytes(&[9_u8; 32]);
        let mut delegation = DeviceDelegationV1 {
            protocol_version: 1,
            delegation_id: "2b7ee580-c110-43df-8e0d-a6b8e8816432".to_string(),
            identity: "maxwell.macksie.com".to_string(),
            device_id: "phone-main".to_string(),
            device_signing_public_key_base64: STANDARD.encode(device.verifying_key().to_bytes()),
            key_epoch: 1,
            purposes: vec![
                "directory.list-siblings".to_string(),
                "directory.register".to_string(),
                "federation.sign".to_string(),
                "kin.sign".to_string(),
            ],
            not_before_unix: 1_785_580_000,
            expires_at_unix: 1_786_000_000,
            issued_at_unix: 1_785_580_000,
            root_signature_base64: String::new(),
        };
        delegation.root_signature_base64 = STANDARD.encode(
            root.sign(&delegation_proof(&delegation).expect("delegation proof"))
                .to_bytes(),
        );
        delegation
    }

    #[test]
    fn root_signed_bounded_delegation_verifies() {
        let root = SigningKey::from_bytes(&[7_u8; 32]);
        verify_device_delegation(
            &signed_delegation(&root),
            &STANDARD.encode(root.verifying_key().to_bytes()),
            1_785_600_000,
            &["directory.register", "directory.list-siblings"],
        )
        .expect("valid delegation");
    }

    #[test]
    fn tampering_foreign_root_and_invalid_bounds_fail_closed() {
        let root = SigningKey::from_bytes(&[7_u8; 32]);
        let mut delegation = signed_delegation(&root);
        delegation.device_id = "tampered-device".to_string();
        assert!(
            verify_device_delegation(
                &delegation,
                &STANDARD.encode(root.verifying_key().to_bytes()),
                1_785_600_000,
                &["directory.register"],
            )
            .unwrap_err()
            .contains("signature verification failed")
        );

        let delegation = signed_delegation(&root);
        let foreign_root = SigningKey::from_bytes(&[8_u8; 32]);
        assert!(
            verify_device_delegation(
                &delegation,
                &STANDARD.encode(foreign_root.verifying_key().to_bytes()),
                1_785_600_000,
                &["directory.register"],
            )
            .is_err()
        );
        assert!(
            verify_device_delegation(
                &delegation,
                &STANDARD.encode(root.verifying_key().to_bytes()),
                delegation.expires_at_unix,
                &["directory.register"],
            )
            .unwrap_err()
            .contains("expired")
        );
    }

    #[test]
    fn purposes_are_canonical_bounded_and_operation_specific() {
        let root = SigningKey::from_bytes(&[7_u8; 32]);
        let root_public = STANDARD.encode(root.verifying_key().to_bytes());
        let mut delegation = signed_delegation(&root);
        delegation.purposes.swap(0, 1);
        assert!(
            verify_device_delegation(
                &delegation,
                &root_public,
                1_785_600_000,
                &["directory.register"],
            )
            .unwrap_err()
            .contains("sorted and unique")
        );

        let delegation = signed_delegation(&root);
        assert!(
            verify_device_delegation(&delegation, &root_public, 1_785_600_000, &["beacon.sign"],)
                .unwrap_err()
                .contains("required purpose")
        );
    }
}
