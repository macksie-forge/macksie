//! Signed, bounded envelopes for voluntary AI compute sharing.
//!
//! Core authenticates consent and job metadata. It deliberately does not run
//! models, fetch payloads, execute tools, or grant filesystem access. Those
//! responsibilities belong to an optional, sandboxed compute adapter.

use crate::{crypto::DeviceKeys, error::AppResult};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const COMPUTE_PROTOCOL_VERSION: u8 = 1;
pub const MAX_OFFER_LIFETIME_SECONDS: u64 = 24 * 60 * 60;
pub const MAX_JOB_LIFETIME_SECONDS: u64 = 60 * 60;
pub const MAX_INPUT_BYTES: u64 = 1024 * 1024;
pub const MAX_OUTPUT_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_MODELS_PER_OFFER: usize = 16;
pub const MAX_PARALLEL_JOBS: u8 = 8;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ComputeAudience {
    OwnDevices,
    TrustedRelationships,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ComputeLimits {
    pub max_input_bytes: u64,
    pub max_output_bytes: u64,
    pub max_runtime_seconds: u32,
    pub max_parallel_jobs: u8,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ComputeOffer {
    pub protocol_version: u8,
    pub offer_id: String,
    pub provider_identity: String,
    pub provider_device_id: String,
    pub adapter: String,
    pub models: Vec<String>,
    pub audience: ComputeAudience,
    pub limits: ComputeLimits,
    pub issued_at_unix: u64,
    pub expires_at_unix: u64,
    pub nonce: String,
    pub signature: String,
}

#[derive(Serialize)]
struct ComputeOfferProof<'a> {
    protocol_version: u8,
    offer_id: &'a str,
    provider_identity: &'a str,
    provider_device_id: &'a str,
    adapter: &'a str,
    models: &'a [String],
    audience: &'a ComputeAudience,
    limits: &'a ComputeLimits,
    issued_at_unix: u64,
    expires_at_unix: u64,
    nonce: &'a str,
}

impl ComputeOffer {
    #[allow(clippy::too_many_arguments)]
    pub fn signed(
        provider_identity: String,
        provider_device_id: String,
        adapter: String,
        models: Vec<String>,
        audience: ComputeAudience,
        limits: ComputeLimits,
        issued_at_unix: u64,
        expires_at_unix: u64,
        nonce: String,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        let mut offer = Self {
            protocol_version: COMPUTE_PROTOCOL_VERSION,
            offer_id: Uuid::new_v4().to_string(),
            provider_identity,
            provider_device_id,
            adapter,
            models,
            audience,
            limits,
            issued_at_unix,
            expires_at_unix,
            nonce,
            signature: String::new(),
        };
        offer.validate(issued_at_unix)?;
        offer.signature = keys.sign_base64(&offer.proof_bytes()?);
        Ok(offer)
    }

    pub fn validate(&self, now_unix: u64) -> AppResult<()> {
        require_version_and_uuid(self.protocol_version, &self.offer_id, "offer")?;
        Uuid::parse_str(&self.provider_device_id)
            .map_err(|error| format!("Invalid provider device ID: {error}"))?;
        require_label(&self.provider_identity, "Provider identity")?;
        require_label(&self.adapter, "Compute adapter")?;
        require_label(&self.nonce, "Offer nonce")?;

        if self.models.is_empty() || self.models.len() > MAX_MODELS_PER_OFFER {
            return Err(format!(
                "Compute offer must name between 1 and {MAX_MODELS_PER_OFFER} models"
            ));
        }
        for model in &self.models {
            require_label(model, "Model")?;
        }
        validate_limits(&self.limits)?;
        validate_window(
            self.issued_at_unix,
            self.expires_at_unix,
            now_unix,
            MAX_OFFER_LIFETIME_SECONDS,
            "Compute offer",
        )
    }

    pub fn verify(&self, provider_public_key_base64: &str, now_unix: u64) -> AppResult<()> {
        self.validate(now_unix)?;
        verify_signature(
            provider_public_key_base64,
            &self.signature,
            &self.proof_bytes()?,
            "Compute offer",
        )
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&ComputeOfferProof {
            protocol_version: self.protocol_version,
            offer_id: &self.offer_id,
            provider_identity: &self.provider_identity,
            provider_device_id: &self.provider_device_id,
            adapter: &self.adapter,
            models: &self.models,
            audience: &self.audience,
            limits: &self.limits,
            issued_at_unix: self.issued_at_unix,
            expires_at_unix: self.expires_at_unix,
            nonce: &self.nonce,
        })
        .map_err(|error| format!("Could not serialize compute offer proof: {error}"))
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ComputeJobRequest {
    pub protocol_version: u8,
    pub job_id: String,
    pub offer_id: String,
    pub requester_identity: String,
    pub requester_device_id: String,
    pub model: String,
    /// BLAKE3 digest of the separately encrypted input attachment.
    pub encrypted_input_digest: String,
    pub input_bytes: u64,
    pub max_output_bytes: u64,
    pub max_runtime_seconds: u32,
    pub created_at_unix: u64,
    pub expires_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct ComputeJobProof<'a> {
    protocol_version: u8,
    job_id: &'a str,
    offer_id: &'a str,
    requester_identity: &'a str,
    requester_device_id: &'a str,
    model: &'a str,
    encrypted_input_digest: &'a str,
    input_bytes: u64,
    max_output_bytes: u64,
    max_runtime_seconds: u32,
    created_at_unix: u64,
    expires_at_unix: u64,
}

impl ComputeJobRequest {
    #[allow(clippy::too_many_arguments)]
    pub fn signed(
        offer: &ComputeOffer,
        requester_identity: String,
        requester_device_id: String,
        model: String,
        encrypted_input_digest: String,
        input_bytes: u64,
        max_output_bytes: u64,
        max_runtime_seconds: u32,
        created_at_unix: u64,
        expires_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        let mut job = Self {
            protocol_version: COMPUTE_PROTOCOL_VERSION,
            job_id: Uuid::new_v4().to_string(),
            offer_id: offer.offer_id.clone(),
            requester_identity,
            requester_device_id,
            model,
            encrypted_input_digest,
            input_bytes,
            max_output_bytes,
            max_runtime_seconds,
            created_at_unix,
            expires_at_unix,
            signature: String::new(),
        };
        job.validate_against(offer, created_at_unix)?;
        job.signature = keys.sign_base64(&job.proof_bytes()?);
        Ok(job)
    }

    pub fn validate_against(&self, offer: &ComputeOffer, now_unix: u64) -> AppResult<()> {
        require_version_and_uuid(self.protocol_version, &self.job_id, "job")?;
        Uuid::parse_str(&self.offer_id)
            .map_err(|error| format!("Invalid compute offer ID: {error}"))?;
        Uuid::parse_str(&self.requester_device_id)
            .map_err(|error| format!("Invalid requester device ID: {error}"))?;
        require_label(&self.requester_identity, "Requester identity")?;
        require_label(&self.model, "Requested model")?;
        require_blake3_digest(&self.encrypted_input_digest)?;

        if self.offer_id != offer.offer_id {
            return Err("Compute job does not reference this offer".to_string());
        }
        if !offer.models.iter().any(|model| model == &self.model) {
            return Err("Requested model is not included in the compute offer".to_string());
        }
        if self.input_bytes == 0 || self.input_bytes > offer.limits.max_input_bytes {
            return Err("Compute job input exceeds the offered limit".to_string());
        }
        if self.max_output_bytes == 0 || self.max_output_bytes > offer.limits.max_output_bytes {
            return Err("Compute job output exceeds the offered limit".to_string());
        }
        if self.max_runtime_seconds == 0
            || self.max_runtime_seconds > offer.limits.max_runtime_seconds
        {
            return Err("Compute job runtime exceeds the offered limit".to_string());
        }
        if self.expires_at_unix > offer.expires_at_unix {
            return Err("Compute job cannot outlive its offer".to_string());
        }
        validate_window(
            self.created_at_unix,
            self.expires_at_unix,
            now_unix,
            MAX_JOB_LIFETIME_SECONDS,
            "Compute job",
        )
    }

    pub fn verify(
        &self,
        offer: &ComputeOffer,
        requester_public_key_base64: &str,
        now_unix: u64,
    ) -> AppResult<()> {
        self.validate_against(offer, now_unix)?;
        verify_signature(
            requester_public_key_base64,
            &self.signature,
            &self.proof_bytes()?,
            "Compute job",
        )
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&ComputeJobProof {
            protocol_version: self.protocol_version,
            job_id: &self.job_id,
            offer_id: &self.offer_id,
            requester_identity: &self.requester_identity,
            requester_device_id: &self.requester_device_id,
            model: &self.model,
            encrypted_input_digest: &self.encrypted_input_digest,
            input_bytes: self.input_bytes,
            max_output_bytes: self.max_output_bytes,
            max_runtime_seconds: self.max_runtime_seconds,
            created_at_unix: self.created_at_unix,
            expires_at_unix: self.expires_at_unix,
        })
        .map_err(|error| format!("Could not serialize compute job proof: {error}"))
    }
}

fn validate_limits(limits: &ComputeLimits) -> AppResult<()> {
    if limits.max_input_bytes == 0 || limits.max_input_bytes > MAX_INPUT_BYTES {
        return Err("Compute input limit is outside the protocol bounds".to_string());
    }
    if limits.max_output_bytes == 0 || limits.max_output_bytes > MAX_OUTPUT_BYTES {
        return Err("Compute output limit is outside the protocol bounds".to_string());
    }
    if limits.max_runtime_seconds == 0
        || u64::from(limits.max_runtime_seconds) > MAX_JOB_LIFETIME_SECONDS
    {
        return Err("Compute runtime limit is outside the protocol bounds".to_string());
    }
    if limits.max_parallel_jobs == 0 || limits.max_parallel_jobs > MAX_PARALLEL_JOBS {
        return Err("Compute parallel-job limit is outside the protocol bounds".to_string());
    }
    Ok(())
}

fn validate_window(
    issued: u64,
    expires: u64,
    now: u64,
    max_lifetime: u64,
    label: &str,
) -> AppResult<()> {
    if expires <= issued || expires.saturating_sub(issued) > max_lifetime {
        return Err(format!("{label} expiry is outside the allowed window"));
    }
    if now < issued || now >= expires {
        return Err(format!("{label} is not currently valid"));
    }
    Ok(())
}

fn require_version_and_uuid(version: u8, id: &str, label: &str) -> AppResult<()> {
    if version != COMPUTE_PROTOCOL_VERSION {
        return Err("Unsupported compute protocol version".to_string());
    }
    Uuid::parse_str(id).map_err(|error| format!("Invalid compute {label} ID: {error}"))?;
    Ok(())
}

fn require_label(value: &str, label: &str) -> AppResult<()> {
    if value.trim().is_empty() || value.len() > 128 {
        return Err(format!("{label} must contain between 1 and 128 bytes"));
    }
    Ok(())
}

fn require_blake3_digest(value: &str) -> AppResult<()> {
    if value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("Encrypted input digest must be a 32-byte BLAKE3 hex digest".to_string());
    }
    Ok(())
}

fn verify_signature(
    public_key_base64: &str,
    signature_base64: &str,
    proof: &[u8],
    label: &str,
) -> AppResult<()> {
    let public_key_bytes: [u8; 32] = STANDARD
        .decode(public_key_base64)
        .map_err(|error| format!("Invalid public key encoding: {error}"))?
        .try_into()
        .map_err(|_| "Public key must contain 32 bytes".to_string())?;
    let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
        .map_err(|error| format!("Invalid Ed25519 key: {error}"))?;
    let signature = Signature::from_slice(
        &STANDARD
            .decode(signature_base64)
            .map_err(|error| format!("Invalid signature encoding: {error}"))?,
    )
    .map_err(|error| format!("Invalid signature: {error}"))?;

    verifying_key
        .verify_strict(proof, &signature)
        .map_err(|_| format!("{label} signature verification failed"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::load_or_create_device_keys;
    use tempfile::tempdir;

    const NOW: u64 = 2_000_000_000;

    fn keys(name: &str) -> DeviceKeys {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join(format!("{name}-keys.json"));
        load_or_create_device_keys(&path).expect("create keys")
    }

    fn offer(keys: &DeviceKeys) -> ComputeOffer {
        ComputeOffer::signed(
            "maxwell".to_string(),
            Uuid::new_v4().to_string(),
            "ollama".to_string(),
            vec!["qwen3-coder".to_string()],
            ComputeAudience::TrustedRelationships,
            ComputeLimits {
                max_input_bytes: 64 * 1024,
                max_output_bytes: 128 * 1024,
                max_runtime_seconds: 120,
                max_parallel_jobs: 1,
            },
            NOW,
            NOW + 600,
            Uuid::new_v4().to_string(),
            keys,
        )
        .expect("signed offer")
    }

    #[test]
    fn signed_offer_verifies_and_tampering_fails() {
        let provider = keys("provider");
        let mut signed = offer(&provider);
        signed
            .verify(&provider.public_key_base64(), NOW)
            .expect("offer verifies");

        signed.limits.max_parallel_jobs = 2;
        let error = signed
            .verify(&provider.public_key_base64(), NOW)
            .expect_err("tampering must fail");
        assert!(error.contains("signature verification failed"));
    }

    #[test]
    fn signed_job_is_bounded_by_offer_and_verifies() {
        let provider = keys("provider");
        let requester = keys("requester");
        let signed_offer = offer(&provider);
        let job = ComputeJobRequest::signed(
            &signed_offer,
            "scarlett".to_string(),
            Uuid::new_v4().to_string(),
            "qwen3-coder".to_string(),
            blake3::hash(b"ciphertext").to_hex().to_string(),
            1_024,
            4_096,
            30,
            NOW,
            NOW + 60,
            &requester,
        )
        .expect("signed job");

        job.verify(&signed_offer, &requester.public_key_base64(), NOW)
            .expect("job verifies");
    }

    #[test]
    fn job_rejects_unoffered_model_and_oversized_input() {
        let provider = keys("provider");
        let requester = keys("requester");
        let signed_offer = offer(&provider);

        let error = ComputeJobRequest::signed(
            &signed_offer,
            "scarlett".to_string(),
            Uuid::new_v4().to_string(),
            "unoffered-model".to_string(),
            blake3::hash(b"ciphertext").to_hex().to_string(),
            1_024,
            4_096,
            30,
            NOW,
            NOW + 60,
            &requester,
        )
        .expect_err("unoffered model must fail");
        assert!(error.contains("not included"));

        let error = ComputeJobRequest::signed(
            &signed_offer,
            "scarlett".to_string(),
            Uuid::new_v4().to_string(),
            "qwen3-coder".to_string(),
            blake3::hash(b"ciphertext").to_hex().to_string(),
            signed_offer.limits.max_input_bytes + 1,
            4_096,
            30,
            NOW,
            NOW + 60,
            &requester,
        )
        .expect_err("oversized input must fail");
        assert!(error.contains("input exceeds"));
    }

    #[test]
    fn expired_offer_is_rejected() {
        let provider = keys("provider");
        let signed = offer(&provider);
        let error = signed
            .verify(&provider.public_key_base64(), signed.expires_at_unix)
            .expect_err("expired offer must fail");
        assert!(error.contains("not currently valid"));
    }
}
