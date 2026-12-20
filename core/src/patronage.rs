//! Patronage campaigns: signed, owner-controlled fundraising pages. This
//! first slice manages campaign terms and updates; it does not accept money.

use crate::{crypto::DeviceKeys, error::AppResult, paths::write_private_file_atomic};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const PATRONAGE_PROTOCOL_VERSION: u8 = 1;
const MAX_CAMPAIGNS: usize = 1_000;
const MAX_UPDATES: usize = 500;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CampaignStatus {
    Draft,
    Open,
    Paused,
    Closed,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CampaignUpdate {
    pub update_id: String,
    pub title: String,
    pub body: String,
    pub author_identity: String,
    pub author_device_id: String,
    pub author_public_key: String,
    pub created_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Campaign {
    pub protocol_version: u8,
    pub campaign_id: String,
    pub title: String,
    pub description: String,
    pub goal_sats: Option<u64>,
    pub closes_at_unix: Option<u64>,
    pub refund_terms: String,
    pub creator_identity: String,
    pub creator_device_id: String,
    pub creator_public_key: String,
    pub status: CampaignStatus,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    pub revision: u32,
    pub updates: Vec<CampaignUpdate>,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CreateCampaignRequest {
    pub title: String,
    pub description: String,
    pub goal_sats: Option<u64>,
    pub closes_at_unix: Option<u64>,
    pub refund_terms: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CampaignUpdateRequest {
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SetCampaignStatusRequest {
    pub status: CampaignStatus,
}

#[derive(Serialize)]
struct CampaignProof<'a> {
    protocol_version: u8,
    campaign_id: &'a str,
    title: &'a str,
    description: &'a str,
    goal_sats: Option<u64>,
    closes_at_unix: Option<u64>,
    refund_terms: &'a str,
    creator_identity: &'a str,
    creator_device_id: &'a str,
    creator_public_key: &'a str,
    status: &'a CampaignStatus,
    created_at_unix: u64,
    updated_at_unix: u64,
    revision: u32,
    updates: &'a [CampaignUpdate],
}

#[derive(Serialize)]
struct UpdateProof<'a> {
    protocol_version: u8,
    update_id: &'a str,
    title: &'a str,
    body: &'a str,
    author_identity: &'a str,
    author_device_id: &'a str,
    author_public_key: &'a str,
    created_at_unix: u64,
}

impl CampaignUpdate {
    fn verify(&self) -> AppResult<()> {
        let proof = UpdateProof {
            protocol_version: PATRONAGE_PROTOCOL_VERSION,
            update_id: &self.update_id,
            title: &self.title,
            body: &self.body,
            author_identity: &self.author_identity,
            author_device_id: &self.author_device_id,
            author_public_key: &self.author_public_key,
            created_at_unix: self.created_at_unix,
        };
        verify_signature(
            &self.author_public_key,
            &self.signature,
            &serde_json::to_vec(&proof)
                .map_err(|error| format!("Could not serialize campaign update: {error}"))?,
        )
    }
}

impl Campaign {
    fn sign(&mut self, keys: &DeviceKeys) -> AppResult<()> {
        self.creator_public_key = keys.public_key_base64();
        self.signature.clear();
        self.signature = keys.sign_base64(&self.proof_bytes()?);
        Ok(())
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&CampaignProof {
            protocol_version: self.protocol_version,
            campaign_id: &self.campaign_id,
            title: &self.title,
            description: &self.description,
            goal_sats: self.goal_sats,
            closes_at_unix: self.closes_at_unix,
            refund_terms: &self.refund_terms,
            creator_identity: &self.creator_identity,
            creator_device_id: &self.creator_device_id,
            creator_public_key: &self.creator_public_key,
            status: &self.status,
            created_at_unix: self.created_at_unix,
            updated_at_unix: self.updated_at_unix,
            revision: self.revision,
            updates: &self.updates,
        })
        .map_err(|error| format!("Could not serialize campaign proof: {error}"))
    }

    pub fn verify(&self) -> AppResult<()> {
        if self.protocol_version != PATRONAGE_PROTOCOL_VERSION {
            return Err("Unsupported Patronage campaign version".to_string());
        }
        validate_campaign_text(&self.title, &self.description, &self.refund_terms)?;
        if self.updates.len() > MAX_UPDATES {
            return Err("Campaign update limit exceeded".to_string());
        }
        for update in &self.updates {
            update.verify()?;
        }
        verify_signature(
            &self.creator_public_key,
            &self.signature,
            &self.proof_bytes()?,
        )
    }
}

fn verify_signature(public_key: &str, signature: &str, proof: &[u8]) -> AppResult<()> {
    let key_bytes: [u8; 32] = STANDARD
        .decode(public_key)
        .map_err(|error| format!("Invalid Patronage public key: {error}"))?
        .try_into()
        .map_err(|_| "Patronage public key must contain 32 bytes".to_string())?;
    let key = VerifyingKey::from_bytes(&key_bytes)
        .map_err(|error| format!("Invalid Patronage public key: {error}"))?;
    let signature = Signature::from_slice(
        &STANDARD
            .decode(signature)
            .map_err(|error| format!("Invalid Patronage signature encoding: {error}"))?,
    )
    .map_err(|error| format!("Invalid Patronage signature: {error}"))?;
    key.verify_strict(proof, &signature)
        .map_err(|_| "Patronage signature verification failed".to_string())
}

fn validate_campaign_text(title: &str, description: &str, terms: &str) -> AppResult<()> {
    if title.trim().is_empty() || title.len() > 256 {
        return Err("Campaign title must contain 1 to 256 UTF-8 bytes".to_string());
    }
    if description.trim().is_empty() || description.len() > 64 * 1024 {
        return Err("Campaign description must contain 1 to 65536 UTF-8 bytes".to_string());
    }
    if terms.trim().is_empty() || terms.len() > 8 * 1024 {
        return Err("Refund terms must contain 1 to 8192 UTF-8 bytes".to_string());
    }
    Ok(())
}

#[derive(Default, Deserialize, Serialize)]
struct CampaignFile {
    #[serde(default)]
    campaigns: Vec<Campaign>,
}

pub struct PatronageStore {
    path: PathBuf,
    campaigns: Mutex<Vec<Campaign>>,
}

pub fn load_patronage_store(base_dir: Option<&Path>) -> AppResult<PatronageStore> {
    let path = crate::paths::state_dir(base_dir)?.join("patronage.json");
    PatronageStore::load_from_path(path)
}

impl PatronageStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let campaigns = if path.exists() {
            let text = crate::state_seal::read_to_string(&path).map_err(|error| {
                format!("Could not read Patronage state {}: {error}", path.display())
            })?;
            serde_json::from_str::<CampaignFile>(&text)
                .map_err(|error| format!("Invalid Patronage state {}: {error}", path.display()))?
                .campaigns
        } else {
            Vec::new()
        };
        if campaigns.len() > MAX_CAMPAIGNS {
            return Err("Patronage campaign limit exceeded".to_string());
        }
        for campaign in &campaigns {
            campaign.verify()?;
        }
        Ok(Self {
            path,
            campaigns: Mutex::new(campaigns),
        })
    }

    pub fn all(&self) -> AppResult<Vec<Campaign>> {
        Ok(self.lock()?.clone())
    }

    pub fn open_campaigns(&self) -> AppResult<Vec<Campaign>> {
        Ok(self
            .lock()?
            .iter()
            .filter(|campaign| campaign.status == CampaignStatus::Open)
            .cloned()
            .collect())
    }

    pub fn get(&self, campaign_id: &str) -> AppResult<Campaign> {
        self.lock()?
            .iter()
            .find(|campaign| campaign.campaign_id == campaign_id)
            .cloned()
            .ok_or_else(|| "Patronage campaign not found".to_string())
    }

    pub fn create(
        &self,
        request: CreateCampaignRequest,
        identity: &str,
        device_id: &str,
        now: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Campaign> {
        validate_campaign_text(&request.title, &request.description, &request.refund_terms)?;
        if request
            .closes_at_unix
            .is_some_and(|deadline| deadline <= now)
        {
            return Err("Campaign deadline must be in the future".to_string());
        }
        let mut campaign = Campaign {
            protocol_version: PATRONAGE_PROTOCOL_VERSION,
            campaign_id: Uuid::new_v4().to_string(),
            title: request.title,
            description: request.description,
            goal_sats: request.goal_sats,
            closes_at_unix: request.closes_at_unix,
            refund_terms: request.refund_terms,
            creator_identity: identity.to_string(),
            creator_device_id: device_id.to_string(),
            creator_public_key: keys.public_key_base64(),
            status: CampaignStatus::Draft,
            created_at_unix: now,
            updated_at_unix: now,
            revision: 1,
            updates: Vec::new(),
            signature: String::new(),
        };
        campaign.sign(keys)?;
        self.insert(campaign)
    }

    pub fn update_draft(
        &self,
        campaign_id: &str,
        request: CreateCampaignRequest,
        identity: &str,
        device_id: &str,
        now: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Campaign> {
        validate_campaign_text(&request.title, &request.description, &request.refund_terms)?;
        if request
            .closes_at_unix
            .is_some_and(|deadline| deadline <= now)
        {
            return Err("Campaign deadline must be in the future".to_string());
        }
        let mut campaigns = self.lock()?;
        let index = campaigns
            .iter()
            .position(|campaign| campaign.campaign_id == campaign_id)
            .ok_or_else(|| "Patronage campaign not found".to_string())?;
        let mut campaign = campaigns[index].clone();
        self.ensure_owner(&campaign, identity)?;
        if campaign.status != CampaignStatus::Draft {
            return Err("Only draft campaigns can be edited".to_string());
        }
        campaign.title = request.title;
        campaign.description = request.description;
        campaign.goal_sats = request.goal_sats;
        campaign.closes_at_unix = request.closes_at_unix;
        campaign.refund_terms = request.refund_terms;
        campaign.creator_device_id = device_id.to_string();
        campaign.updated_at_unix = now;
        campaign.revision += 1;
        campaign.sign(keys)?;
        self.replace(&mut campaigns, index, campaign)
    }

    pub fn set_status(
        &self,
        campaign_id: &str,
        status: CampaignStatus,
        identity: &str,
        device_id: &str,
        now: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Campaign> {
        let mut campaigns = self.lock()?;
        let index = campaigns
            .iter()
            .position(|campaign| campaign.campaign_id == campaign_id)
            .ok_or_else(|| "Patronage campaign not found".to_string())?;
        let mut campaign = campaigns[index].clone();
        self.ensure_owner(&campaign, identity)?;
        let allowed = matches!(
            (&campaign.status, &status),
            (CampaignStatus::Draft, CampaignStatus::Open)
                | (
                    CampaignStatus::Open,
                    CampaignStatus::Paused | CampaignStatus::Closed
                )
                | (
                    CampaignStatus::Paused,
                    CampaignStatus::Open | CampaignStatus::Closed
                )
        );
        if !allowed {
            return Err("Unsupported Patronage campaign status transition".to_string());
        }
        if status == CampaignStatus::Open
            && campaign
                .closes_at_unix
                .is_some_and(|deadline| deadline <= now)
        {
            return Err("Campaign deadline has passed".to_string());
        }
        campaign.status = status;
        campaign.creator_device_id = device_id.to_string();
        campaign.updated_at_unix = now;
        campaign.revision += 1;
        campaign.sign(keys)?;
        self.replace(&mut campaigns, index, campaign)
    }

    pub fn add_update(
        &self,
        campaign_id: &str,
        request: CampaignUpdateRequest,
        identity: &str,
        device_id: &str,
        now: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Campaign> {
        if request.title.trim().is_empty()
            || request.title.len() > 256
            || request.body.trim().is_empty()
            || request.body.len() > 32 * 1024
        {
            return Err(
                "Campaign updates require a title and body within the size limits".to_string(),
            );
        }
        let mut campaigns = self.lock()?;
        let index = campaigns
            .iter()
            .position(|campaign| campaign.campaign_id == campaign_id)
            .ok_or_else(|| "Patronage campaign not found".to_string())?;
        let mut campaign = campaigns[index].clone();
        self.ensure_owner(&campaign, identity)?;
        if !matches!(
            campaign.status,
            CampaignStatus::Open | CampaignStatus::Paused
        ) {
            return Err("Updates are available only for open or paused campaigns".to_string());
        }
        if campaign.updates.len() >= MAX_UPDATES {
            return Err("Campaign update limit reached".to_string());
        }
        let mut update = CampaignUpdate {
            update_id: Uuid::new_v4().to_string(),
            title: request.title,
            body: request.body,
            author_identity: identity.to_string(),
            author_device_id: device_id.to_string(),
            author_public_key: keys.public_key_base64(),
            created_at_unix: now,
            signature: String::new(),
        };
        let proof = UpdateProof {
            protocol_version: PATRONAGE_PROTOCOL_VERSION,
            update_id: &update.update_id,
            title: &update.title,
            body: &update.body,
            author_identity: &update.author_identity,
            author_device_id: &update.author_device_id,
            author_public_key: &update.author_public_key,
            created_at_unix: now,
        };
        update.signature = keys.sign_base64(
            &serde_json::to_vec(&proof)
                .map_err(|error| format!("Could not serialize campaign update: {error}"))?,
        );
        campaign.updates.push(update);
        campaign.creator_device_id = device_id.to_string();
        campaign.updated_at_unix = now;
        campaign.revision += 1;
        campaign.sign(keys)?;
        self.replace(&mut campaigns, index, campaign)
    }

    fn insert(&self, campaign: Campaign) -> AppResult<Campaign> {
        let mut campaigns = self.lock()?;
        if campaigns.len() >= MAX_CAMPAIGNS {
            return Err("Patronage campaign limit reached".to_string());
        }
        let mut next = campaigns.clone();
        next.push(campaign.clone());
        self.persist(&next)?;
        *campaigns = next;
        Ok(campaign)
    }

    fn replace(
        &self,
        campaigns: &mut Vec<Campaign>,
        index: usize,
        campaign: Campaign,
    ) -> AppResult<Campaign> {
        let mut next = campaigns.clone();
        next[index] = campaign.clone();
        self.persist(&next)?;
        *campaigns = next;
        Ok(campaign)
    }

    fn ensure_owner(&self, campaign: &Campaign, identity: &str) -> AppResult<()> {
        if campaign.creator_identity != identity {
            return Err("This Core cannot change another creator's campaign".to_string());
        }
        Ok(())
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, Vec<Campaign>>> {
        self.campaigns
            .lock()
            .map_err(|_| "Patronage store lock failed".to_string())
    }

    fn persist(&self, campaigns: &[Campaign]) -> AppResult<()> {
        let bytes = serde_json::to_vec_pretty(&CampaignFile {
            campaigns: campaigns.to_vec(),
        })
        .map_err(|error| format!("Could not serialize Patronage campaigns: {error}"))?;
        write_private_file_atomic(&self.path, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn store_pause_for_deadline(path: &Path, id: &str, keys: &DeviceKeys) {
        PatronageStore::load_from_path(path.to_path_buf())
            .unwrap()
            .set_status(id, CampaignStatus::Paused, "maker", "device", 4, keys)
            .unwrap();
    }

    #[test]
    fn campaign_updates_survive_reload_and_tampering_is_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("patronage.json");
        let keys =
            crate::crypto::load_or_create_device_keys(&directory.path().join("keys.json")).unwrap();
        let store = PatronageStore::load_from_path(path.clone()).unwrap();
        let draft = store
            .create(
                CreateCampaignRequest {
                    title: "Garden".into(),
                    description: "A shared garden".into(),
                    goal_sats: Some(1000),
                    closes_at_unix: Some(100),
                    refund_terms: "No payments collected".into(),
                },
                "maker",
                "device",
                1,
                &keys,
            )
            .unwrap();
        assert!(
            store
                .set_status(
                    &draft.campaign_id,
                    CampaignStatus::Open,
                    "stranger",
                    "device",
                    2,
                    &keys
                )
                .is_err()
        );
        store
            .set_status(
                &draft.campaign_id,
                CampaignStatus::Open,
                "maker",
                "device",
                2,
                &keys,
            )
            .unwrap();
        let updated = store
            .add_update(
                &draft.campaign_id,
                CampaignUpdateRequest {
                    title: "Progress".into(),
                    body: "Seeds planted".into(),
                },
                "maker",
                "device",
                3,
                &keys,
            )
            .unwrap();
        updated.verify().unwrap();
        drop(store);
        let restored = PatronageStore::load_from_path(path.clone())
            .unwrap()
            .get(&draft.campaign_id)
            .unwrap();
        assert_eq!(restored, updated);
        let mut tampered = restored;
        tampered.updates[0].body = "Altered".into();
        assert!(tampered.verify().is_err());
        store_pause_for_deadline(&path, &draft.campaign_id, &keys);
        assert!(
            PatronageStore::load_from_path(path)
                .unwrap()
                .set_status(
                    &draft.campaign_id,
                    CampaignStatus::Open,
                    "maker",
                    "device",
                    101,
                    &keys
                )
                .is_err()
        );
    }
}
