//! Signed value blocks and value events — the shared attribution/payment-split
//! primitive described in `docs/HARP_TREASURY_V1.md`.
//!
//! Core only validates split arithmetic, signatures, and bounds. It never
//! custodies funds and never talks to a payment rail directly — that is a
//! later, separately reviewed Treasury adapter. A `ValueEvent` here only
//! records that a payment claim was made against a specific signed
//! `ValueBlock`; it does not itself move money.

use crate::{crypto::DeviceKeys, error::AppResult, paths::write_private_file_atomic};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const VALUE_PROTOCOL_VERSION: u8 = 2;
pub const MAX_COLLABORATORS: usize = 16;
pub const MAX_CONTENT_ID_BYTES: usize = 256;
const MAX_VALUE_BLOCKS: usize = 10_000;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueBlockVisibility {
    #[default]
    Private,
    Public,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Collaborator {
    pub identity: String,
    pub split_percent: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ValueBlock {
    pub protocol_version: u8,
    pub block_id: String,
    pub content_id: String,
    pub creator_identity: String,
    #[serde(default)]
    pub creator_public_key: String,
    pub collaborators: Vec<Collaborator>,
    pub suggested_amount_msat: Option<u64>,
    #[serde(default)]
    pub visibility: ValueBlockVisibility,
    pub created_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct ValueBlockProof<'a> {
    protocol_version: u8,
    block_id: &'a str,
    content_id: &'a str,
    creator_identity: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    creator_public_key: Option<&'a str>,
    collaborators: &'a [Collaborator],
    suggested_amount_msat: Option<u64>,
    created_at_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    visibility: Option<ValueBlockVisibility>,
}

impl ValueBlock {
    pub fn signed(
        content_id: String,
        creator_identity: String,
        collaborators: Vec<Collaborator>,
        suggested_amount_msat: Option<u64>,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        Self::signed_with_visibility(
            content_id,
            creator_identity,
            collaborators,
            suggested_amount_msat,
            ValueBlockVisibility::Private,
            created_at_unix,
            keys,
        )
    }

    pub fn signed_with_visibility(
        content_id: String,
        creator_identity: String,
        collaborators: Vec<Collaborator>,
        suggested_amount_msat: Option<u64>,
        visibility: ValueBlockVisibility,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        let mut block = Self {
            protocol_version: VALUE_PROTOCOL_VERSION,
            block_id: Uuid::new_v4().to_string(),
            content_id,
            creator_identity,
            creator_public_key: keys.public_key_base64(),
            collaborators,
            suggested_amount_msat,
            visibility,
            created_at_unix,
            signature: String::new(),
        };
        block.validate()?;
        block.signature = keys.sign_base64(&block.proof_bytes()?);
        Ok(block)
    }

    pub fn validate(&self) -> AppResult<()> {
        if self.protocol_version != 1 && self.protocol_version != VALUE_PROTOCOL_VERSION {
            return Err("Unsupported value-block protocol version".to_string());
        }
        Uuid::parse_str(&self.block_id)
            .map_err(|error| format!("Invalid value block ID: {error}"))?;
        require_label(&self.content_id, "Content ID", MAX_CONTENT_ID_BYTES)?;
        require_label(&self.creator_identity, "Creator identity", 256)?;

        if self.collaborators.len() > MAX_COLLABORATORS {
            return Err(format!(
                "Value block may not name more than {MAX_COLLABORATORS} collaborators"
            ));
        }

        let mut seen = std::collections::HashSet::new();
        let mut collaborator_total = 0.0_f64;
        for collaborator in &self.collaborators {
            require_label(&collaborator.identity, "Collaborator identity", 256)?;
            if collaborator.identity == self.creator_identity {
                return Err("Creator must not also be listed as a collaborator".to_string());
            }
            if !seen.insert(collaborator.identity.clone()) {
                return Err(format!(
                    "Collaborator {} listed more than once",
                    collaborator.identity
                ));
            }
            if !(0.0..=100.0).contains(&collaborator.split_percent) {
                return Err("Collaborator split_percent must be between 0 and 100".to_string());
            }
            collaborator_total += collaborator.split_percent;
        }

        // Creator implicitly takes the remainder; collaborators alone must not
        // exceed 100% (leaving the creator with a negative share would mean
        // this block claims to pay out more than the payment it describes).
        if collaborator_total > 100.0 + f64::EPSILON {
            return Err("Collaborator splits must not sum to more than 100%".to_string());
        }

        Ok(())
    }

    /// The creator's implicit share once collaborators are paid.
    pub fn creator_share_percent(&self) -> f64 {
        100.0
            - self
                .collaborators
                .iter()
                .map(|c| c.split_percent)
                .sum::<f64>()
    }

    pub fn verify(&self, creator_public_key_base64: &str) -> AppResult<()> {
        self.validate()?;
        verify_signature(
            creator_public_key_base64,
            &self.signature,
            &self.proof_bytes()?,
            "Value block",
        )
    }

    pub fn verify_embedded_key(&self) -> AppResult<()> {
        if self.creator_public_key.is_empty() {
            return Err("Value block does not carry a creator device key".to_string());
        }
        self.verify(&self.creator_public_key)
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&ValueBlockProof {
            protocol_version: self.protocol_version,
            block_id: &self.block_id,
            content_id: &self.content_id,
            creator_identity: &self.creator_identity,
            creator_public_key: (self.protocol_version >= 2).then_some(&self.creator_public_key),
            collaborators: &self.collaborators,
            suggested_amount_msat: self.suggested_amount_msat,
            created_at_unix: self.created_at_unix,
            visibility: (self.protocol_version >= 2).then_some(self.visibility),
        })
        .map_err(|error| format!("Could not serialize value block proof: {error}"))
    }

    /// Split `amount_msat` across collaborators (floor division) with any
    /// remainder — including the creator's implicit share — going to the
    /// creator, so the parts always sum exactly to the whole.
    pub fn split(&self, amount_msat: u64) -> Vec<(String, u64)> {
        let mut remaining = amount_msat;
        let mut parts = Vec::with_capacity(self.collaborators.len() + 1);
        for collaborator in &self.collaborators {
            let share =
                ((amount_msat as f64) * (collaborator.split_percent / 100.0)).floor() as u64;
            let share = share.min(remaining);
            remaining -= share;
            parts.push((collaborator.identity.clone(), share));
        }
        parts.push((self.creator_identity.clone(), remaining));
        parts
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ValueEvent {
    pub protocol_version: u8,
    pub event_id: String,
    pub block_id: String,
    pub payer_identity: String,
    pub amount_msat: u64,
    pub rail: PaymentRail,
    pub payment_reference: String,
    pub occurred_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentRail {
    Lightning,
}

#[derive(Serialize)]
struct ValueEventProof<'a> {
    protocol_version: u8,
    event_id: &'a str,
    block_id: &'a str,
    payer_identity: &'a str,
    amount_msat: u64,
    rail: &'a PaymentRail,
    payment_reference: &'a str,
    occurred_at_unix: u64,
}

impl ValueEvent {
    #[allow(clippy::too_many_arguments)]
    pub fn signed(
        block: &ValueBlock,
        payer_identity: String,
        amount_msat: u64,
        rail: PaymentRail,
        payment_reference: String,
        occurred_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        if amount_msat == 0 {
            return Err("Value event amount must be greater than zero".to_string());
        }
        require_label(&payment_reference, "Payment reference", 256)?;

        let mut event = Self {
            protocol_version: VALUE_PROTOCOL_VERSION,
            event_id: Uuid::new_v4().to_string(),
            block_id: block.block_id.clone(),
            payer_identity,
            amount_msat,
            rail,
            payment_reference,
            occurred_at_unix,
            signature: String::new(),
        };
        event.signature = keys.sign_base64(&event.proof_bytes()?);
        Ok(event)
    }

    pub fn verify(&self, payer_public_key_base64: &str) -> AppResult<()> {
        if self.protocol_version != 1 && self.protocol_version != VALUE_PROTOCOL_VERSION {
            return Err("Unsupported value-event protocol version".to_string());
        }
        verify_signature(
            payer_public_key_base64,
            &self.signature,
            &self.proof_bytes()?,
            "Value event",
        )
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&ValueEventProof {
            protocol_version: self.protocol_version,
            event_id: &self.event_id,
            block_id: &self.block_id,
            payer_identity: &self.payer_identity,
            amount_msat: self.amount_msat,
            rail: &self.rail,
            payment_reference: &self.payment_reference,
            occurred_at_unix: self.occurred_at_unix,
        })
        .map_err(|error| format!("Could not serialize value event proof: {error}"))
    }
}

#[derive(Default, Deserialize, Serialize)]
struct ValueBlockFile {
    #[serde(default)]
    blocks: Vec<ValueBlock>,
}

pub fn load_value_store(base_dir: Option<&Path>) -> AppResult<ValueStore> {
    let path = crate::paths::state_dir(base_dir)?.join("value-blocks.json");
    ValueStore::load_from_path(path)
}

/// Persistent local catalog of creator-authored value manifests. The Core
/// stores terms and attribution only; it does not store payment credentials
/// or claim that a payment settled.
pub struct ValueStore {
    path: PathBuf,
    blocks: Mutex<Vec<ValueBlock>>,
}

impl ValueStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let blocks = if path.exists() {
            let text = crate::state_seal::read_to_string(&path)
                .map_err(|error| format!("Could not read value-block catalog: {error}"))?;
            serde_json::from_str::<ValueBlockFile>(&text)
                .map_err(|error| format!("Invalid value-block catalog: {error}"))?
                .blocks
        } else {
            Vec::new()
        };
        if blocks.len() > MAX_VALUE_BLOCKS {
            return Err(format!(
                "Value-block catalog exceeds {MAX_VALUE_BLOCKS} entries"
            ));
        }
        for block in &blocks {
            block.validate()?;
            if block.protocol_version >= 2 {
                block.verify_embedded_key()?;
            }
        }
        Ok(Self {
            path,
            blocks: Mutex::new(blocks),
        })
    }

    pub fn list(&self) -> AppResult<Vec<ValueBlock>> {
        let blocks = self
            .blocks
            .lock()
            .map_err(|error| format!("Value catalog lock poisoned: {error}"))?;
        Ok(blocks.clone())
    }

    pub fn list_public(&self) -> AppResult<Vec<ValueBlock>> {
        Ok(self
            .list()?
            .into_iter()
            .filter(|block| block.visibility == ValueBlockVisibility::Public)
            .collect())
    }

    pub fn get(&self, block_id: &str) -> AppResult<ValueBlock> {
        self.blocks
            .lock()
            .map_err(|error| format!("Value catalog lock poisoned: {error}"))?
            .iter()
            .find(|block| block.block_id == block_id)
            .cloned()
            .ok_or_else(|| "Value block not found".to_string())
    }

    pub fn add(&self, block: ValueBlock, owner_identity: &str) -> AppResult<ValueBlock> {
        block.validate()?;
        block.verify_embedded_key()?;
        if block.creator_identity != owner_identity {
            return Err("A Core can only publish value terms for its own identity".to_string());
        }
        let mut blocks = self
            .blocks
            .lock()
            .map_err(|error| format!("Value catalog lock poisoned: {error}"))?;
        if blocks.len() >= MAX_VALUE_BLOCKS {
            return Err(format!("Value catalog limit is {MAX_VALUE_BLOCKS} entries"));
        }
        if blocks.iter().any(|item| item.block_id == block.block_id) {
            return Err("Value block ID already exists".to_string());
        }
        let mut next = blocks.clone();
        next.push(block.clone());
        let bytes = serde_json::to_vec_pretty(&ValueBlockFile {
            blocks: next.clone(),
        })
        .map_err(|error| format!("Could not serialize value-block catalog: {error}"))?;
        write_private_file_atomic(&self.path, bytes)?;
        *blocks = next;
        Ok(block)
    }
}

fn require_label(value: &str, label: &str, max_bytes: usize) -> AppResult<()> {
    if value.trim().is_empty() || value.len() > max_bytes {
        return Err(format!(
            "{label} must contain between 1 and {max_bytes} bytes"
        ));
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

    fn keys(name: &str) -> DeviceKeys {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join(format!("{name}-keys.json"));
        load_or_create_device_keys(&path).expect("create keys")
    }

    fn sample_block(keys: &DeviceKeys) -> ValueBlock {
        ValueBlock::signed(
            "harp:track:abc123".to_string(),
            "maxwell.macksie.com".to_string(),
            vec![Collaborator {
                identity: "scarlett.macksie.com".to_string(),
                split_percent: 30.0,
            }],
            Some(1000),
            1_800_000_000,
            keys,
        )
        .expect("signed value block")
    }

    #[test]
    fn signed_block_verifies_and_tampering_fails() {
        let keys = keys("creator");
        let block = sample_block(&keys);

        block
            .verify(&keys.public_key_base64())
            .expect("valid block verifies");

        let mut tampered = block.clone();
        tampered.suggested_amount_msat = Some(999_999);
        assert!(tampered.verify(&keys.public_key_base64()).is_err());
    }

    #[test]
    fn creator_share_is_the_remainder() {
        let keys = keys("creator");
        let block = sample_block(&keys);
        assert_eq!(block.creator_share_percent(), 70.0);
    }

    #[test]
    fn rejects_collaborator_splits_over_100_percent() {
        let keys = keys("creator");
        let error = ValueBlock::signed(
            "harp:track:abc123".to_string(),
            "maxwell.macksie.com".to_string(),
            vec![
                Collaborator {
                    identity: "scarlett.macksie.com".to_string(),
                    split_percent: 60.0,
                },
                Collaborator {
                    identity: "trinity.macksie.com".to_string(),
                    split_percent: 60.0,
                },
            ],
            None,
            1_800_000_000,
            &keys,
        )
        .expect_err("splits over 100% must be rejected");
        assert!(error.contains("100%"));
    }

    #[test]
    fn rejects_creator_listed_as_own_collaborator() {
        let keys = keys("creator");
        let error = ValueBlock::signed(
            "harp:track:abc123".to_string(),
            "maxwell.macksie.com".to_string(),
            vec![Collaborator {
                identity: "maxwell.macksie.com".to_string(),
                split_percent: 10.0,
            }],
            None,
            1_800_000_000,
            &keys,
        )
        .expect_err("creator must not double as collaborator");
        assert!(error.contains("also be listed"));
    }

    #[test]
    fn rejects_duplicate_collaborator() {
        let keys = keys("creator");
        let error = ValueBlock::signed(
            "harp:track:abc123".to_string(),
            "maxwell.macksie.com".to_string(),
            vec![
                Collaborator {
                    identity: "scarlett.macksie.com".to_string(),
                    split_percent: 10.0,
                },
                Collaborator {
                    identity: "scarlett.macksie.com".to_string(),
                    split_percent: 10.0,
                },
            ],
            None,
            1_800_000_000,
            &keys,
        )
        .expect_err("duplicate collaborator must be rejected");
        assert!(error.contains("more than once"));
    }

    #[test]
    fn split_distributes_whole_amount_with_remainder_to_creator() {
        let keys = keys("creator");
        let block = sample_block(&keys);

        let parts = block.split(1_000_000);
        let total: u64 = parts.iter().map(|(_, amount)| amount).sum();
        assert_eq!(total, 1_000_000);

        let scarlett_share = parts
            .iter()
            .find(|(identity, _)| identity == "scarlett.macksie.com")
            .map(|(_, amount)| *amount)
            .expect("scarlett share present");
        assert_eq!(scarlett_share, 300_000);
    }

    #[test]
    fn signed_event_verifies_and_tampering_fails() {
        let creator_keys = keys("creator");
        let payer_keys = keys("payer");
        let block = sample_block(&creator_keys);

        let event = ValueEvent::signed(
            &block,
            "listener.macksie.com".to_string(),
            5_000,
            PaymentRail::Lightning,
            "lnbc1_fake_preimage_for_test".to_string(),
            1_800_000_100,
            &payer_keys,
        )
        .expect("signed value event");

        event
            .verify(&payer_keys.public_key_base64())
            .expect("valid event verifies");

        let mut tampered = event.clone();
        tampered.amount_msat = 999_999;
        assert!(tampered.verify(&payer_keys.public_key_base64()).is_err());
    }

    #[test]
    fn rejects_zero_amount_event() {
        let creator_keys = keys("creator");
        let payer_keys = keys("payer");
        let block = sample_block(&creator_keys);

        let error = ValueEvent::signed(
            &block,
            "listener.macksie.com".to_string(),
            0,
            PaymentRail::Lightning,
            "lnbc1_fake_preimage_for_test".to_string(),
            1_800_000_100,
            &payer_keys,
        )
        .expect_err("zero-amount event must be rejected");
        assert!(error.contains("greater than zero"));
    }
}
