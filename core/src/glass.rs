//! Kin Glass: signed, portable explanations of authorization decisions.
//!
//! A boolean is not an adequate security interface. Glass receipts bind the
//! exact request, decision, evidence identifier, limitations, evaluator, and
//! time into one signed object every Macksie surface can present identically.

use crate::{
    crypto::DeviceKeys,
    error::AppResult,
    kin::{AuthorizationRequest, Decision, Denial},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

pub const KIN_GLASS_VERSION: u8 = 1;
const GLASS_DOMAIN: &[u8] = b"MACKSIE-KIN-GLASS-V1";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GlassOutcome {
    Allowed,
    Denied,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct KinGlassReceipt {
    pub version: u8,
    pub receipt_id: String,
    pub evaluator_identity: String,
    pub evaluator_device_id: String,
    pub audience_identity: String,
    pub audience_device_id: String,
    pub capability: String,
    pub resource_id: String,
    pub evaluated_at_unix: u64,
    pub outcome: GlassOutcome,
    pub reason_code: String,
    pub evidence_id: Option<String>,
    pub summary: String,
    pub limitations: Vec<String>,
    pub signature: String,
}

#[derive(Serialize)]
struct GlassProof<'a> {
    version: u8,
    evaluator_identity: &'a str,
    evaluator_device_id: &'a str,
    audience_identity: &'a str,
    audience_device_id: &'a str,
    capability: &'a str,
    resource_id: &'a str,
    evaluated_at_unix: u64,
    outcome: &'a GlassOutcome,
    reason_code: &'a str,
    evidence_id: &'a Option<String>,
    summary: &'a str,
    limitations: &'a [String],
}

impl KinGlassReceipt {
    pub fn issue(
        request: &AuthorizationRequest<'_>,
        decision: &Decision,
        evaluator_identity: &str,
        evaluator_device_id: &str,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        let (outcome, reason_code, evidence_id, summary) = explain(decision);
        let mut receipt = Self {
            version: KIN_GLASS_VERSION,
            receipt_id: String::new(),
            evaluator_identity: evaluator_identity.to_string(),
            evaluator_device_id: evaluator_device_id.to_string(),
            audience_identity: request.audience_identity.to_string(),
            audience_device_id: request.audience_device_id.to_string(),
            capability: request.capability.as_str().to_string(),
            resource_id: request.resource_id.to_string(),
            evaluated_at_unix: request.at_unix,
            outcome,
            reason_code,
            evidence_id,
            summary,
            limitations: vec![
                "This receipt proves one authorization decision at one time.".to_string(),
                "Revocation prevents future access; it cannot erase plaintext already received."
                    .to_string(),
                "Storage, content access, restoration, and recovery remain separate permissions."
                    .to_string(),
            ],
            signature: String::new(),
        };

        let proof = receipt.proof_bytes()?;
        receipt.receipt_id = blake3::hash(&proof).to_hex().to_string();
        receipt.signature = keys.sign_base64(&receipt.bound_proof(&proof));
        Ok(receipt)
    }

    pub fn verify(&self, evaluator_public_key_base64: &str) -> AppResult<()> {
        if self.version != KIN_GLASS_VERSION {
            return Err("Unsupported Kin Glass receipt version".to_string());
        }
        let proof = self.proof_bytes()?;
        let expected_id = blake3::hash(&proof).to_hex().to_string();
        if self.receipt_id != expected_id {
            return Err("Kin Glass receipt ID does not match its contents".to_string());
        }

        let key_bytes: [u8; 32] = STANDARD
            .decode(evaluator_public_key_base64)
            .map_err(|error| format!("Invalid Glass public key encoding: {error}"))?
            .try_into()
            .map_err(|_| "Glass public key must be 32 bytes".to_string())?;
        let verifying_key = VerifyingKey::from_bytes(&key_bytes)
            .map_err(|error| format!("Invalid Glass public key: {error}"))?;
        let signature = Signature::from_slice(
            &STANDARD
                .decode(&self.signature)
                .map_err(|error| format!("Invalid Glass signature encoding: {error}"))?,
        )
        .map_err(|error| format!("Invalid Glass signature: {error}"))?;
        verifying_key
            .verify(&self.bound_proof(&proof), &signature)
            .map_err(|_| "Kin Glass signature verification failed".to_string())
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&GlassProof {
            version: self.version,
            evaluator_identity: &self.evaluator_identity,
            evaluator_device_id: &self.evaluator_device_id,
            audience_identity: &self.audience_identity,
            audience_device_id: &self.audience_device_id,
            capability: &self.capability,
            resource_id: &self.resource_id,
            evaluated_at_unix: self.evaluated_at_unix,
            outcome: &self.outcome,
            reason_code: &self.reason_code,
            evidence_id: &self.evidence_id,
            summary: &self.summary,
            limitations: &self.limitations,
        })
        .map_err(|error| format!("Could not serialize Kin Glass proof: {error}"))
    }

    fn bound_proof(&self, proof: &[u8]) -> Vec<u8> {
        let mut bound =
            Vec::with_capacity(GLASS_DOMAIN.len() + self.receipt_id.len() + proof.len());
        bound.extend_from_slice(GLASS_DOMAIN);
        bound.extend_from_slice(self.receipt_id.as_bytes());
        bound.extend_from_slice(proof);
        bound
    }
}

fn explain(decision: &Decision) -> (GlassOutcome, String, Option<String>, String) {
    match decision {
        Decision::Allowed { grant_id } => (
            GlassOutcome::Allowed,
            "matching_grant".to_string(),
            Some(grant_id.clone()),
            "Allowed by an exact, currently valid Kin grant.".to_string(),
        ),
        Decision::Denied(denial) => {
            let (code, summary) = match denial {
                Denial::NoMatchingGrant => {
                    ("no_matching_grant", "No exact grant covers this action.")
                }
                Denial::NotYetValid => ("not_yet_valid", "The matching grant is not valid yet."),
                Denial::Expired => ("expired", "The matching grant has expired."),
                Denial::Revoked => ("revoked", "Future access was revoked by the grant issuer."),
                Denial::WrongDevice => {
                    ("wrong_device", "The grant does not authorize this device.")
                }
                Denial::UnsupportedConstraints => (
                    "unsupported_constraints",
                    "Core cannot safely evaluate every signed constraint, so it failed closed.",
                ),
            };
            (
                GlassOutcome::Denied,
                code.to_string(),
                None,
                summary.to_string(),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{crypto::load_or_create_device_keys, kin::Capability};
    use tempfile::tempdir;

    fn request() -> AuthorizationRequest<'static> {
        AuthorizationRequest {
            audience_identity: "scarlett.macksie.com",
            audience_device_id: "scarlett-phone",
            capability: Capability::PicAlbumRead,
            resource_id: "pic.album/family-test",
            at_unix: 1_785_563_200,
        }
    }

    #[test]
    fn allowed_receipt_is_signed_portable_and_specific() {
        let directory = tempdir().unwrap();
        let keys = load_or_create_device_keys(&directory.path().join("keys.json")).unwrap();
        let receipt = KinGlassReceipt::issue(
            &request(),
            &Decision::Allowed {
                grant_id: "grant-1".into(),
            },
            "maxwell.macksie.com",
            "maxwell-desktop",
            &keys,
        )
        .unwrap();

        assert_eq!(receipt.outcome, GlassOutcome::Allowed);
        assert_eq!(receipt.evidence_id.as_deref(), Some("grant-1"));
        assert_eq!(receipt.capability, "pic.album.read");
        receipt.verify(&keys.public_key_base64()).unwrap();
    }

    #[test]
    fn tampering_and_wrong_keys_fail_verification() {
        let directory = tempdir().unwrap();
        let keys = load_or_create_device_keys(&directory.path().join("keys.json")).unwrap();
        let other = load_or_create_device_keys(&directory.path().join("other.json")).unwrap();
        let mut receipt = KinGlassReceipt::issue(
            &request(),
            &Decision::Denied(Denial::Revoked),
            "maxwell.macksie.com",
            "maxwell-desktop",
            &keys,
        )
        .unwrap();

        assert!(receipt.verify(&other.public_key_base64()).is_err());
        receipt.resource_id = "pic.album/something-else".to_string();
        assert!(receipt.verify(&keys.public_key_base64()).is_err());
    }

    #[test]
    fn every_denial_has_plain_language_and_fail_closed_limits() {
        let directory = tempdir().unwrap();
        let keys = load_or_create_device_keys(&directory.path().join("keys.json")).unwrap();
        for denial in [
            Denial::NoMatchingGrant,
            Denial::NotYetValid,
            Denial::Expired,
            Denial::Revoked,
            Denial::WrongDevice,
            Denial::UnsupportedConstraints,
        ] {
            let receipt = KinGlassReceipt::issue(
                &request(),
                &Decision::Denied(denial),
                "maxwell.macksie.com",
                "maxwell-desktop",
                &keys,
            )
            .unwrap();
            assert!(!receipt.summary.is_empty());
            assert_eq!(receipt.limitations.len(), 3);
            receipt.verify(&keys.public_key_base64()).unwrap();
        }
    }
}
