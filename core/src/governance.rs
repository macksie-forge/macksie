use crate::{crypto::DeviceKeys, error::AppResult, paths::state_dir};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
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

const MAX_BODY_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CreateBallotRequest {
    pub title: String,
    pub body: String,
    pub choices: Vec<String>,
    pub closes_in_seconds: u64,
    pub secret: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SignedBallot {
    pub ballot_id: String,
    pub title: String,
    pub body: String,
    pub choices: Vec<String>,
    pub author_identity: String,
    pub author_device_id: String,
    pub secret: bool,
    pub created_at_unix: u64,
    pub closes_at_unix: u64,
    pub signature: String,
    pub status: BallotStatus,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BallotStatus {
    Open,
    Closed,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CastVoteRequest {
    pub ballot_id: String,
    pub choice: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SignedVote {
    pub vote_id: String,
    pub ballot_id: String,
    pub voter_identity: String,
    pub voter_device_id: String,
    pub choice_hash: String,
    pub cast_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BallotResult {
    pub ballot_id: String,
    pub title: String,
    pub total_votes: usize,
    pub choices: HashMap<String, usize>,
    pub outcome: Option<String>,
    pub status: BallotStatus,
}

#[derive(Serialize)]
struct BallotProof {
    protocol_version: u8,
    ballot_id: String,
    title: String,
    body: String,
    choices: Vec<String>,
    author_identity: String,
    author_device_id: String,
    secret: bool,
    created_at_unix: u64,
    closes_at_unix: u64,
}

#[derive(Serialize)]
struct VoteProof {
    protocol_version: u8,
    vote_id: String,
    ballot_id: String,
    voter_identity: String,
    voter_device_id: String,
    choice_hash: String,
    cast_at_unix: u64,
}

// ===== Block / Unblock =====

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CreateBlockRequest {
    pub blocked_identity: String,
    pub action: BlockAction,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BlockAction {
    Block,
    Unblock,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SignedBlockEvent {
    pub event_id: String,
    pub blocker_identity: String,
    pub blocked_identity: String,
    pub action: BlockAction,
    pub created_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BlockCountResponse {
    pub identity: String,
    pub active_block_count: usize,
    pub has_active_block: bool,
}

#[derive(Serialize)]
struct BlockEventProof {
    protocol_version: u8,
    event_id: String,
    blocker_identity: String,
    blocked_identity: String,
    action: BlockAction,
    created_at_unix: u64,
}

// ===== Room Charters =====

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Officer {
    pub title: String,
    pub identity: String,
    pub permissions: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CreateCharterRequest {
    pub room_name: String,
    pub purpose: String,
    pub membership_boundary: String,
    pub permitted_content: String,
    pub crown_identity: String,
    pub officers: Vec<Officer>,
    pub moderation_powers: Vec<String>,
    pub voting_rules: String,
    pub appeal_procedure: String,
    pub amendment_rules: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RoomCharter {
    pub charter_id: String,
    pub room_name: String,
    pub purpose: String,
    pub membership_boundary: String,
    pub permitted_content: String,
    pub crown_identity: String,
    pub officers: Vec<Officer>,
    pub moderation_powers: Vec<String>,
    pub voting_rules: String,
    pub appeal_procedure: String,
    pub amendment_rules: String,
    pub created_at_unix: u64,
    pub amended_at_unix: u64,
    pub signature: String,
}

// ===== Moderation =====

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ModerationActionType {
    Warning,
    SlowMode,
    Mute,
    Ban,
    Quarantine,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CreateModerationRequest {
    pub jurisdiction: String,
    pub charter_version: u64,
    pub target_identity: String,
    pub action: ModerationActionType,
    pub duration_seconds: Option<u64>,
    pub rule: String,
    pub public_explanation: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AppealResult {
    Upheld,
    Overturned,
    Expired,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ModerationEvent {
    pub event_id: String,
    pub jurisdiction: String,
    pub charter_version: u64,
    pub target_identity: String,
    pub action: ModerationActionType,
    pub duration_seconds: Option<u64>,
    pub rule: String,
    pub public_explanation: String,
    pub issued_by_identity: String,
    pub issued_by_title: String,
    pub issued_at_unix: u64,
    pub appeal_deadline_unix: u64,
    pub appeal_result: Option<AppealResult>,
    pub signature: String,
}

// ===== Appeals =====

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SubmitAppealRequest {
    pub event_id: String,
    pub statement: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AppealReviewRequest {
    pub result: AppealResult,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SignedAppeal {
    pub appeal_id: String,
    pub event_id: String,
    pub appellant_identity: String,
    #[serde(default)]
    pub appellant_device_id: String,
    #[serde(default)]
    pub appellant_public_key: String,
    pub statement: String,
    pub submitted_at_unix: u64,
    #[serde(default)]
    pub signature_version: u8,
    pub result: Option<AppealResult>,
    pub reviewed_by_identity: Option<String>,
    #[serde(default)]
    pub reviewed_by_title: Option<String>,
    #[serde(default)]
    pub review_device_id: Option<String>,
    #[serde(default)]
    pub review_public_key: Option<String>,
    pub reviewed_at_unix: Option<u64>,
    #[serde(default)]
    pub review_signature: Option<String>,
    pub signature: String,
}

#[derive(Serialize)]
struct AppealReviewProof<'a> {
    protocol_version: u8,
    appeal_id: &'a str,
    event_id: &'a str,
    result: &'a AppealResult,
    reviewer_identity: &'a str,
    reviewer_title: &'a str,
    reviewer_device_id: &'a str,
    reviewer_public_key: &'a str,
    reviewed_at_unix: u64,
}

#[derive(Serialize)]
struct AppealSubmissionProof<'a> {
    protocol_version: u8,
    appeal_id: &'a str,
    event_id: &'a str,
    appellant_identity: &'a str,
    appellant_device_id: &'a str,
    appellant_public_key: &'a str,
    statement: &'a str,
    submitted_at_unix: u64,
}

impl SignedAppeal {
    /// Verify the signed filing and, when present, its signed local review.
    /// The embedded keys prove record integrity only; identity certification
    /// and authority checks belong to the node's trust and governance layers.
    pub fn verify(&self) -> AppResult<()> {
        if self.signature_version == 2 {
            let submission_proof = AppealSubmissionProof {
                protocol_version: self.signature_version,
                appeal_id: &self.appeal_id,
                event_id: &self.event_id,
                appellant_identity: &self.appellant_identity,
                appellant_device_id: &self.appellant_device_id,
                appellant_public_key: &self.appellant_public_key,
                statement: &self.statement,
                submitted_at_unix: self.submitted_at_unix,
            };
            verify_appeal_proof(
                &self.appellant_public_key,
                &self.signature,
                &serde_json::to_vec(&submission_proof)
                    .map_err(|error| format!("Appeal serialization error: {error}"))?,
            )?;
        }

        if let Some(result) = &self.result {
            let reviewer_identity = self
                .reviewed_by_identity
                .as_deref()
                .ok_or_else(|| "Appeal review is missing reviewer identity".to_string())?;
            let reviewer_title = self
                .reviewed_by_title
                .as_deref()
                .ok_or_else(|| "Appeal review is missing reviewer title".to_string())?;
            let reviewer_device_id = self
                .review_device_id
                .as_deref()
                .ok_or_else(|| "Appeal review is missing reviewer device".to_string())?;
            let reviewer_public_key = self
                .review_public_key
                .as_deref()
                .ok_or_else(|| "Appeal review is missing reviewer key".to_string())?;
            let reviewed_at_unix = self
                .reviewed_at_unix
                .ok_or_else(|| "Appeal review is missing review time".to_string())?;
            let Some(review_signature) = self.review_signature.as_deref() else {
                if self.signature_version == 2 {
                    return Err("Appeal review is missing signature".to_string());
                }
                return Ok(());
            };
            let review_proof = AppealReviewProof {
                protocol_version: 1,
                appeal_id: &self.appeal_id,
                event_id: &self.event_id,
                result,
                reviewer_identity,
                reviewer_title,
                reviewer_device_id,
                reviewer_public_key,
                reviewed_at_unix,
            };
            verify_appeal_proof(
                reviewer_public_key,
                review_signature,
                &serde_json::to_vec(&review_proof)
                    .map_err(|error| format!("Appeal review serialization error: {error}"))?,
            )?;
        } else if self.signature_version == 2
            && (self.reviewed_by_identity.is_some()
                || self.reviewed_by_title.is_some()
                || self.review_device_id.is_some()
                || self.review_public_key.is_some()
                || self.reviewed_at_unix.is_some()
                || self.review_signature.is_some())
        {
            return Err("Unreviewed appeal contains review metadata".to_string());
        }
        Ok(())
    }
}

fn verify_appeal_proof(public_key: &str, signature: &str, proof: &[u8]) -> AppResult<()> {
    let key_bytes: [u8; 32] = STANDARD
        .decode(public_key)
        .map_err(|error| format!("Invalid appeal public key: {error}"))?
        .try_into()
        .map_err(|_| "Appeal public key must contain 32 bytes".to_string())?;
    let verifying_key = VerifyingKey::from_bytes(&key_bytes)
        .map_err(|error| format!("Invalid appeal public key: {error}"))?;
    let signature = Signature::from_slice(
        &STANDARD
            .decode(signature)
            .map_err(|error| format!("Invalid appeal signature encoding: {error}"))?,
    )
    .map_err(|error| format!("Invalid appeal signature: {error}"))?;
    verifying_key
        .verify_strict(proof, &signature)
        .map_err(|_| "Appeal signature verification failed".to_string())
}

#[derive(Default, Deserialize, Serialize)]
struct BallotFile {
    items: Vec<SignedBallot>,
}

#[derive(Default, Deserialize, Serialize)]
struct VoteFile {
    items: Vec<SignedVote>,
}

fn sha256(input: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(input);
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

pub struct GovernanceStore {
    ballots_path: PathBuf,
    votes_path: PathBuf,
    ballots: Mutex<Vec<SignedBallot>>,
    votes: Mutex<Vec<SignedVote>>,
}

pub fn load_governance_store(base_dir: Option<&Path>) -> AppResult<GovernanceStore> {
    let dir = state_dir(base_dir)?;
    GovernanceStore::load_from_paths(dir.join("ballots.json"), dir.join("votes.json"))
}

pub fn load_block_store(base_dir: Option<&Path>) -> AppResult<BlockStore> {
    let dir = state_dir(base_dir)?;
    BlockStore::load_from_path(dir.join("blocks.json"))
}

pub fn load_charter_store(base_dir: Option<&Path>) -> AppResult<CharterStore> {
    let dir = state_dir(base_dir)?;
    CharterStore::load_from_path(dir.join("charters.json"))
}

pub fn load_moderation_store(base_dir: Option<&Path>) -> AppResult<ModerationStore> {
    let dir = state_dir(base_dir)?;
    ModerationStore::load_from_path(dir.join("moderation.json"))
}

pub fn load_appeal_store(base_dir: Option<&Path>) -> AppResult<AppealStore> {
    let dir = state_dir(base_dir)?;
    AppealStore::load_from_path(dir.join("appeals.json"))
}

impl GovernanceStore {
    pub fn load_from_paths(ballots_path: PathBuf, votes_path: PathBuf) -> AppResult<Self> {
        let ballots = load_ballots(&ballots_path)?;
        let votes = load_votes(&votes_path)?;

        Ok(Self {
            ballots_path,
            votes_path,
            ballots: Mutex::new(ballots),
            votes: Mutex::new(votes),
        })
    }

    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let dir = path.parent().ok_or_else(|| "Invalid path".to_string())?;
        Self::load_from_paths(dir.join("ballots.json"), dir.join("votes.json"))
    }

    pub fn list(&self) -> AppResult<Vec<SignedBallot>> {
        let ballots = self
            .ballots
            .lock()
            .map_err(|_| "Ballots lock failed".to_string())?;
        Ok(ballots.clone())
    }

    pub fn create(
        &self,
        request: CreateBallotRequest,
        identity: &str,
        device_id: &str,
        keys: &DeviceKeys,
    ) -> AppResult<SignedBallot> {
        if request.title.trim().is_empty() {
            return Err("Ballot title must not be empty".to_string());
        }
        if request.body.len() > MAX_BODY_BYTES {
            return Err("Ballot body exceeds 64 KiB limit".to_string());
        }
        if request.choices.len() < 2 {
            return Err("Ballot must have at least 2 choices".to_string());
        }
        if request.choices.iter().any(|c| c.trim().is_empty()) {
            return Err("Choices must not be empty".to_string());
        }
        if request.secret {
            // A secret ballot here would hash each choice with no nonce, so
            // any observer can recover it by hashing every candidate choice
            // and matching (trivial for a small option set like yes/no).
            // Refuse rather than ship a "secret" mode that isn't secret —
            // see docs/VOTING_PROTOCOL_V1.md for the encrypted-commitment
            // design this needs before it can be offered.
            return Err(
                "Secret ballots are not yet implemented safely (flagged in council.txt \
                 by Codex) — only public ballots are supported in v1. \
                 See docs/VOTING_PROTOCOL_V1.md."
                    .to_string(),
            );
        }
        if request.closes_in_seconds < 60 {
            return Err("Voting period must be at least 60 seconds".to_string());
        }

        let now = now_unix()?;
        let ballot_id = Uuid::new_v4().to_string();

        let proof = BallotProof {
            protocol_version: 1,
            ballot_id: ballot_id.clone(),
            title: request.title.clone(),
            body: request.body.clone(),
            choices: request.choices.clone(),
            author_identity: identity.to_string(),
            author_device_id: device_id.to_string(),
            secret: request.secret,
            created_at_unix: now,
            closes_at_unix: now + request.closes_in_seconds,
        };

        let proof_bytes =
            serde_json::to_vec(&proof).map_err(|e| format!("Serialization error: {e}"))?;

        let signature = keys.sign_base64(&proof_bytes);

        let ballot = SignedBallot {
            ballot_id,
            title: request.title,
            body: request.body,
            choices: request.choices,
            author_identity: identity.to_string(),
            author_device_id: device_id.to_string(),
            secret: request.secret,
            created_at_unix: now,
            closes_at_unix: now + request.closes_in_seconds,
            signature,
            status: BallotStatus::Open,
        };

        let mut ballots = self
            .ballots
            .lock()
            .map_err(|_| "Ballots lock failed".to_string())?;
        ballots.push(ballot.clone());
        save_ballots(&self.ballots_path, &ballots)?;

        Ok(ballot)
    }

    pub fn cast(
        &self,
        request: CastVoteRequest,
        identity: &str,
        device_id: &str,
        keys: &DeviceKeys,
    ) -> AppResult<SignedVote> {
        if request.choice.trim().is_empty() {
            return Err("Vote choice must not be empty".to_string());
        }

        let now = now_unix()?;

        let mut ballots = self
            .ballots
            .lock()
            .map_err(|_| "Ballots lock failed".to_string())?;

        let ballot = ballots
            .iter_mut()
            .find(|b| b.ballot_id == request.ballot_id)
            .ok_or_else(|| "Ballot not found".to_string())?;

        if now >= ballot.closes_at_unix {
            ballot.status = BallotStatus::Closed;
            return Err("Ballot has closed".to_string());
        }

        if !ballot.choices.contains(&request.choice) {
            return Err("Invalid choice for this ballot".to_string());
        }

        let choice_hash = if ballot.secret {
            sha256(request.choice.as_bytes())
        } else {
            request.choice.clone()
        };

        let vote_id = Uuid::new_v4().to_string();

        let proof = VoteProof {
            protocol_version: 1,
            vote_id: vote_id.clone(),
            ballot_id: request.ballot_id.clone(),
            voter_identity: identity.to_string(),
            voter_device_id: device_id.to_string(),
            choice_hash: choice_hash.clone(),
            cast_at_unix: now,
        };

        let proof_bytes =
            serde_json::to_vec(&proof).map_err(|e| format!("Serialization error: {e}"))?;

        let signature = keys.sign_base64(&proof_bytes);

        let vote = SignedVote {
            vote_id,
            ballot_id: request.ballot_id,
            voter_identity: identity.to_string(),
            voter_device_id: device_id.to_string(),
            choice_hash,
            cast_at_unix: now,
            signature,
        };

        let mut votes = self
            .votes
            .lock()
            .map_err(|_| "Votes lock failed".to_string())?;

        if votes
            .iter()
            .any(|v| v.ballot_id == vote.ballot_id && v.voter_identity == vote.voter_identity)
        {
            return Err("Already voted on this ballot".to_string());
        }

        votes.push(vote.clone());
        save_votes(&self.votes_path, &votes)?;

        Ok(vote)
    }

    pub fn result(&self, ballot_id: &str) -> AppResult<BallotResult> {
        let ballots = self
            .ballots
            .lock()
            .map_err(|_| "Ballots lock failed".to_string())?;

        let ballot = ballots
            .iter()
            .find(|b| b.ballot_id == ballot_id)
            .ok_or_else(|| "Ballot not found".to_string())?
            .clone();

        drop(ballots);

        let votes = self
            .votes
            .lock()
            .map_err(|_| "Votes lock failed".to_string())?;

        let relevant: Vec<&SignedVote> =
            votes.iter().filter(|v| v.ballot_id == ballot_id).collect();

        let mut choices: HashMap<String, usize> = HashMap::new();

        if ballot.secret {
            for vote in &relevant {
                let revealed = ballot
                    .choices
                    .iter()
                    .find(|c| sha256(c.as_bytes()) == vote.choice_hash)
                    .cloned()
                    .unwrap_or_else(|| vote.choice_hash.clone());
                *choices.entry(revealed).or_default() += 1;
            }
        } else {
            for vote in &relevant {
                *choices.entry(vote.choice_hash.clone()).or_default() += 1;
            }
        }

        let total_votes = relevant.len();
        let outcome = if total_votes > 0 {
            choices
                .iter()
                .max_by_key(|(_, count)| *count)
                .map(|(choice, _)| choice.clone())
        } else {
            None
        };

        let status = if ballot.closes_at_unix <= now_unix().unwrap_or(0) {
            BallotStatus::Closed
        } else {
            BallotStatus::Open
        };

        Ok(BallotResult {
            ballot_id: ballot_id.to_string(),
            title: ballot.title,
            total_votes,
            choices,
            outcome,
            status,
        })
    }
}

// ===== BlockStore =====

pub struct BlockStore {
    path: PathBuf,
    events: Mutex<Vec<SignedBlockEvent>>,
}

impl BlockStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let events = if path.exists() {
            let text = fs::read_to_string(&path)
                .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
            let file: BlockFile =
                serde_json::from_str(&text).map_err(|e| format!("Invalid blocks file: {e}"))?;
            file.items
        } else {
            Vec::new()
        };
        Ok(Self {
            path,
            events: Mutex::new(events),
        })
    }

    pub fn block(
        &self,
        blocked_identity: &str,
        identity: &str,
        _device_id: &str,
        keys: &DeviceKeys,
    ) -> AppResult<SignedBlockEvent> {
        if blocked_identity == identity {
            return Err("Cannot block yourself".to_string());
        }
        let now = now_unix()?;
        let event_id = Uuid::new_v4().to_string();

        let proof = BlockEventProof {
            protocol_version: 1,
            event_id: event_id.clone(),
            blocker_identity: identity.to_string(),
            blocked_identity: blocked_identity.to_string(),
            action: BlockAction::Block,
            created_at_unix: now,
        };

        let proof_bytes =
            serde_json::to_vec(&proof).map_err(|e| format!("Serialization error: {e}"))?;
        let signature = keys.sign_base64(&proof_bytes);

        let event = SignedBlockEvent {
            event_id,
            blocker_identity: identity.to_string(),
            blocked_identity: blocked_identity.to_string(),
            action: BlockAction::Block,
            created_at_unix: now,
            signature,
        };

        let mut events = self
            .events
            .lock()
            .map_err(|_| "Block events lock failed".to_string())?;
        events.push(event.clone());
        save_blocks(&self.path, &events)?;
        Ok(event)
    }

    pub fn unblock(
        &self,
        blocked_identity: &str,
        identity: &str,
        _device_id: &str,
        keys: &DeviceKeys,
    ) -> AppResult<SignedBlockEvent> {
        let now = now_unix()?;
        let event_id = Uuid::new_v4().to_string();

        let proof = BlockEventProof {
            protocol_version: 1,
            event_id: event_id.clone(),
            blocker_identity: identity.to_string(),
            blocked_identity: blocked_identity.to_string(),
            action: BlockAction::Unblock,
            created_at_unix: now,
        };

        let proof_bytes =
            serde_json::to_vec(&proof).map_err(|e| format!("Serialization error: {e}"))?;
        let signature = keys.sign_base64(&proof_bytes);

        let event = SignedBlockEvent {
            event_id,
            blocker_identity: identity.to_string(),
            blocked_identity: blocked_identity.to_string(),
            action: BlockAction::Unblock,
            created_at_unix: now,
            signature,
        };

        let mut events = self
            .events
            .lock()
            .map_err(|_| "Block events lock failed".to_string())?;
        events.push(event.clone());
        save_blocks(&self.path, &events)?;
        Ok(event)
    }

    pub fn block_count(&self, identity: &str) -> AppResult<BlockCountResponse> {
        let events = self
            .events
            .lock()
            .map_err(|_| "Block events lock failed".to_string())?;

        let other_events: Vec<&SignedBlockEvent> = events
            .iter()
            .filter(|e| e.blocked_identity == identity && e.blocker_identity != identity)
            .collect();

        let mut active: HashMap<&str, &SignedBlockEvent> = HashMap::new();
        for event in &other_events {
            match event.action {
                BlockAction::Block => {
                    active.insert(&event.blocker_identity, event);
                }
                BlockAction::Unblock => {
                    active.remove(event.blocker_identity.as_str());
                }
            }
        }
        let active_block_count = active.len();

        Ok(BlockCountResponse {
            identity: identity.to_string(),
            active_block_count,
            has_active_block: active.contains_key(identity),
        })
    }

    pub fn list(&self) -> AppResult<Vec<SignedBlockEvent>> {
        let events = self
            .events
            .lock()
            .map_err(|_| "Block events lock failed".to_string())?;
        Ok(events.clone())
    }
}

// ===== CharterStore =====

pub struct CharterStore {
    path: PathBuf,
    charters: Mutex<Vec<RoomCharter>>,
}

impl CharterStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let charters = if path.exists() {
            let text = fs::read_to_string(&path)
                .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
            let file: CharterFile =
                serde_json::from_str(&text).map_err(|e| format!("Invalid charters file: {e}"))?;
            file.items
        } else {
            Vec::new()
        };
        Ok(Self {
            path,
            charters: Mutex::new(charters),
        })
    }

    pub fn create(
        &self,
        request: CreateCharterRequest,
        _identity: &str,
        keys: &DeviceKeys,
    ) -> AppResult<RoomCharter> {
        let now = now_unix()?;
        let charter_id = Uuid::new_v4().to_string();

        let charter = RoomCharter {
            charter_id: charter_id.clone(),
            room_name: request.room_name,
            purpose: request.purpose,
            membership_boundary: request.membership_boundary,
            permitted_content: request.permitted_content,
            crown_identity: request.crown_identity,
            officers: request.officers,
            moderation_powers: request.moderation_powers,
            voting_rules: request.voting_rules,
            appeal_procedure: request.appeal_procedure,
            amendment_rules: request.amendment_rules,
            created_at_unix: now,
            amended_at_unix: now,
            signature: String::new(),
        };

        let charter_bytes =
            serde_json::to_vec(&charter).map_err(|e| format!("Serialization error: {e}"))?;
        let signature = keys.sign_base64(&charter_bytes);

        let signed = RoomCharter {
            signature,
            ..charter
        };

        let mut charters = self
            .charters
            .lock()
            .map_err(|_| "Charters lock failed".to_string())?;
        charters.push(signed.clone());
        save_charters(&self.path, &charters)?;
        Ok(signed)
    }

    pub fn list(&self) -> AppResult<Vec<RoomCharter>> {
        let charters = self
            .charters
            .lock()
            .map_err(|_| "Charters lock failed".to_string())?;
        Ok(charters.clone())
    }

    pub fn get(&self, charter_id: &str) -> AppResult<RoomCharter> {
        let charters = self
            .charters
            .lock()
            .map_err(|_| "Charters lock failed".to_string())?;
        charters
            .iter()
            .find(|c| c.charter_id == charter_id)
            .cloned()
            .ok_or_else(|| "Charter not found".to_string())
    }
}

// ===== ModerationStore =====

pub struct ModerationStore {
    path: PathBuf,
    events: Mutex<Vec<ModerationEvent>>,
}

impl ModerationStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let events = if path.exists() {
            let text = fs::read_to_string(&path)
                .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
            let file: ModerationFile =
                serde_json::from_str(&text).map_err(|e| format!("Invalid moderation file: {e}"))?;
            file.items
        } else {
            Vec::new()
        };
        Ok(Self {
            path,
            events: Mutex::new(events),
        })
    }

    pub fn create(
        &self,
        request: CreateModerationRequest,
        identity: &str,
        title: &str,
        keys: &DeviceKeys,
    ) -> AppResult<ModerationEvent> {
        let now = now_unix()?;
        let event_id = Uuid::new_v4().to_string();
        let appeal_deadline = now + (7 * 86400);

        let event = ModerationEvent {
            event_id,
            jurisdiction: request.jurisdiction,
            charter_version: request.charter_version,
            target_identity: request.target_identity,
            action: request.action,
            duration_seconds: request.duration_seconds,
            rule: request.rule,
            public_explanation: request.public_explanation,
            issued_by_identity: identity.to_string(),
            issued_by_title: title.to_string(),
            issued_at_unix: now,
            appeal_deadline_unix: appeal_deadline,
            appeal_result: None,
            signature: String::new(),
        };

        let event_bytes =
            serde_json::to_vec(&event).map_err(|e| format!("Serialization error: {e}"))?;
        let signature = keys.sign_base64(&event_bytes);

        let signed = ModerationEvent { signature, ..event };

        let mut events = self
            .events
            .lock()
            .map_err(|_| "Moderation lock failed".to_string())?;
        events.push(signed.clone());
        save_moderation(&self.path, &events)?;
        Ok(signed)
    }

    pub fn list(&self) -> AppResult<Vec<ModerationEvent>> {
        let events = self
            .events
            .lock()
            .map_err(|_| "Moderation lock failed".to_string())?;
        Ok(events.clone())
    }

    pub fn for_identity(&self, identity: &str) -> AppResult<Vec<ModerationEvent>> {
        let events = self
            .events
            .lock()
            .map_err(|_| "Moderation lock failed".to_string())?;
        Ok(events
            .iter()
            .filter(|e| e.target_identity == identity)
            .cloned()
            .collect())
    }
}

// ===== AppealStore =====

pub struct AppealStore {
    path: PathBuf,
    appeals: Mutex<Vec<SignedAppeal>>,
}

impl AppealStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let appeals = if path.exists() {
            let text = fs::read_to_string(&path)
                .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
            let file: AppealFile =
                serde_json::from_str(&text).map_err(|e| format!("Invalid appeals file: {e}"))?;
            file.items
        } else {
            Vec::new()
        };
        for appeal in &appeals {
            if appeal.signature_version == 2 || appeal.review_signature.is_some() {
                appeal.verify()?;
            }
        }
        Ok(Self {
            path,
            appeals: Mutex::new(appeals),
        })
    }

    pub fn submit(
        &self,
        request: SubmitAppealRequest,
        identity: &str,
        device_id: &str,
        keys: &DeviceKeys,
    ) -> AppResult<SignedAppeal> {
        if request.event_id.trim().is_empty() {
            return Err("A moderation event ID is required".to_string());
        }
        if request.statement.trim().is_empty() || request.statement.len() > 16 * 1024 {
            return Err("Appeal statements must contain 1 to 16384 UTF-8 bytes".to_string());
        }
        let now = now_unix()?;
        let appeal_id = Uuid::new_v4().to_string();

        let appeal = SignedAppeal {
            appeal_id,
            event_id: request.event_id,
            appellant_identity: identity.to_string(),
            appellant_device_id: device_id.to_string(),
            appellant_public_key: keys.public_key_base64(),
            statement: request.statement,
            submitted_at_unix: now,
            signature_version: 2,
            result: None,
            reviewed_by_identity: None,
            reviewed_by_title: None,
            review_device_id: None,
            review_public_key: None,
            reviewed_at_unix: None,
            review_signature: None,
            signature: String::new(),
        };

        let proof = AppealSubmissionProof {
            protocol_version: 2,
            appeal_id: &appeal.appeal_id,
            event_id: &appeal.event_id,
            appellant_identity: &appeal.appellant_identity,
            appellant_device_id: &appeal.appellant_device_id,
            appellant_public_key: &appeal.appellant_public_key,
            statement: &appeal.statement,
            submitted_at_unix: appeal.submitted_at_unix,
        };
        let proof_bytes = serde_json::to_vec(&proof)
            .map_err(|error| format!("Appeal serialization error: {error}"))?;
        let signature = keys.sign_base64(&proof_bytes);

        let signed = SignedAppeal {
            signature,
            ..appeal
        };

        let mut appeals = self
            .appeals
            .lock()
            .map_err(|_| "Appeals lock failed".to_string())?;
        if appeals.iter().any(|existing| {
            existing.event_id == signed.event_id
                && existing.appellant_identity == signed.appellant_identity
        }) {
            return Err("An appeal has already been filed for this notice".to_string());
        }
        appeals.push(signed.clone());
        save_appeals(&self.path, &appeals)?;
        Ok(signed)
    }

    pub fn review(
        &self,
        appeal_id: &str,
        request: AppealReviewRequest,
        reviewer_identity: &str,
        reviewer_title: &str,
        reviewer_device_id: &str,
        keys: &DeviceKeys,
    ) -> AppResult<SignedAppeal> {
        let now = now_unix()?;
        let mut appeals = self
            .appeals
            .lock()
            .map_err(|_| "Appeals lock failed".to_string())?;

        let index = appeals
            .iter()
            .position(|a| a.appeal_id == appeal_id)
            .ok_or_else(|| "Appeal not found".to_string())?;

        if appeals[index].result.is_some() {
            return Err("Appeal already reviewed".to_string());
        }

        let mut reviewed = appeals[index].clone();
        reviewed.result = Some(request.result.clone());
        reviewed.reviewed_by_identity = Some(reviewer_identity.to_string());
        reviewed.reviewed_by_title = Some(reviewer_title.to_string());
        reviewed.review_device_id = Some(reviewer_device_id.to_string());
        let reviewer_public_key = keys.public_key_base64();
        reviewed.review_public_key = Some(reviewer_public_key.clone());
        reviewed.reviewed_at_unix = Some(now);
        let proof = AppealReviewProof {
            protocol_version: 1,
            appeal_id: &reviewed.appeal_id,
            event_id: &reviewed.event_id,
            result: &request.result,
            reviewer_identity,
            reviewer_title,
            reviewer_device_id,
            reviewer_public_key: &reviewer_public_key,
            reviewed_at_unix: now,
        };
        let proof_bytes = serde_json::to_vec(&proof)
            .map_err(|error| format!("Appeal review serialization error: {error}"))?;
        reviewed.review_signature = Some(keys.sign_base64(&proof_bytes));

        let mut next = appeals.clone();
        next[index] = reviewed.clone();
        save_appeals(&self.path, &next)?;
        *appeals = next;
        Ok(reviewed)
    }

    pub fn list(&self) -> AppResult<Vec<SignedAppeal>> {
        let appeals = self
            .appeals
            .lock()
            .map_err(|_| "Appeals lock failed".to_string())?;
        Ok(appeals.clone())
    }

    pub fn get(&self, appeal_id: &str) -> AppResult<SignedAppeal> {
        let appeals = self
            .appeals
            .lock()
            .map_err(|_| "Appeals lock failed".to_string())?;
        appeals
            .iter()
            .find(|a| a.appeal_id == appeal_id)
            .cloned()
            .ok_or_else(|| "Appeal not found".to_string())
    }
}

fn load_ballots(path: &Path) -> AppResult<Vec<SignedBallot>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    let file: BallotFile = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid ballots file {}: {error}", path.display()))?;
    Ok(file.items)
}

fn load_votes(path: &Path) -> AppResult<Vec<SignedVote>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    let file: VoteFile = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid votes file {}: {error}", path.display()))?;
    Ok(file.items)
}

fn save_ballots(path: &Path, items: &[SignedBallot]) -> AppResult<()> {
    save_json(
        path,
        &BallotFile {
            items: items.to_vec(),
        },
    )
}

fn save_votes(path: &Path, items: &[SignedVote]) -> AppResult<()> {
    save_json(
        path,
        &VoteFile {
            items: items.to_vec(),
        },
    )
}

fn save_json<T: Serialize>(path: &Path, data: &T) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid path: {}", path.display()))?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text = serde_json::to_string_pretty(data)
        .map_err(|error| format!("Could not serialize: {error}"))?;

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

#[derive(Default, Deserialize, Serialize)]
struct BlockFile {
    items: Vec<SignedBlockEvent>,
}

#[derive(Default, Deserialize, Serialize)]
struct CharterFile {
    items: Vec<RoomCharter>,
}

#[derive(Default, Deserialize, Serialize)]
struct ModerationFile {
    items: Vec<ModerationEvent>,
}

#[derive(Default, Deserialize, Serialize)]
struct AppealFile {
    items: Vec<SignedAppeal>,
}

fn save_blocks(path: &Path, items: &[SignedBlockEvent]) -> AppResult<()> {
    save_json(
        path,
        &BlockFile {
            items: items.to_vec(),
        },
    )
}

fn save_charters(path: &Path, items: &[RoomCharter]) -> AppResult<()> {
    save_json(
        path,
        &CharterFile {
            items: items.to_vec(),
        },
    )
}

fn save_moderation(path: &Path, items: &[ModerationEvent]) -> AppResult<()> {
    save_json(
        path,
        &ModerationFile {
            items: items.to_vec(),
        },
    )
}

fn save_appeals(path: &Path, items: &[SignedAppeal]) -> AppResult<()> {
    save_json(
        path,
        &AppealFile {
            items: items.to_vec(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn test_store() -> (tempfile::TempDir, GovernanceStore) {
        let directory = tempdir().expect("temporary directory");
        let store = GovernanceStore::load_from_paths(
            directory.path().join("ballots.json"),
            directory.path().join("votes.json"),
        )
        .expect("governance store");
        (directory, store)
    }

    fn test_keys() -> DeviceKeys {
        let dir = tempdir().expect("temporary dir");
        crate::crypto::load_or_create_device_keys(&dir.path().join("keys.json"))
            .expect("device keys")
    }

    #[test]
    fn lists_empty() {
        let (_dir, store) = test_store();
        assert!(store.list().expect("list").is_empty());
    }

    #[test]
    fn creates_and_lists_ballot() {
        let (_dir, store) = test_store();
        let keys = test_keys();

        let ballot = store
            .create(
                CreateBallotRequest {
                    title: "Test Vote".to_string(),
                    body: "Should we?".to_string(),
                    choices: vec!["yes".to_string(), "no".to_string()],
                    closes_in_seconds: 86400,
                    secret: false,
                },
                "maxwell.macksie.com",
                "desktop",
                &keys,
            )
            .expect("create ballot");

        assert_eq!(ballot.title, "Test Vote");
        assert_eq!(ballot.status, BallotStatus::Open);
        assert!(!ballot.signature.is_empty());

        let list = store.list().expect("list");
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn casts_and_tallies_vote() {
        let (_dir, store) = test_store();
        let keys = test_keys();

        let ballot = store
            .create(
                CreateBallotRequest {
                    title: "Pick one".to_string(),
                    body: "Choose".to_string(),
                    choices: vec!["a".to_string(), "b".to_string()],
                    closes_in_seconds: 86400,
                    secret: false,
                },
                "maxwell.macksie.com",
                "desktop",
                &keys,
            )
            .expect("create ballot");

        store
            .cast(
                CastVoteRequest {
                    ballot_id: ballot.ballot_id.clone(),
                    choice: "a".to_string(),
                },
                "maxwell.macksie.com",
                "phone",
                &keys,
            )
            .expect("cast vote");

        let result = store.result(&ballot.ballot_id).expect("get result");

        assert_eq!(result.total_votes, 1);
        assert_eq!(result.outcome, Some("a".to_string()));
    }

    #[test]
    fn rejects_secret_ballot_until_commitments_exist() {
        // See docs/VOTING_PROTOCOL_V1.md: sha256(choice) with no nonce is
        // trivially reversible for a small option set, so v1 must refuse
        // secret=true rather than silently mislead voters.
        let (_dir, store) = test_store();
        let keys = test_keys();

        let error = store
            .create(
                CreateBallotRequest {
                    title: "Secret".to_string(),
                    body: "Shh".to_string(),
                    choices: vec!["x".to_string(), "y".to_string()],
                    closes_in_seconds: 86400,
                    secret: true,
                },
                "maxwell.macksie.com",
                "desktop",
                &keys,
            )
            .expect_err("secret ballots must be rejected in v1");

        assert!(error.contains("not yet implemented safely"));
    }

    #[test]
    fn rejects_double_vote() {
        let (_dir, store) = test_store();
        let keys = test_keys();

        let ballot = store
            .create(
                CreateBallotRequest {
                    title: "One vote".to_string(),
                    body: "Vote once".to_string(),
                    choices: vec!["yes".to_string(), "no".to_string()],
                    closes_in_seconds: 86400,
                    secret: false,
                },
                "maxwell.macksie.com",
                "desktop",
                &keys,
            )
            .expect("create ballot");

        store
            .cast(
                CastVoteRequest {
                    ballot_id: ballot.ballot_id.clone(),
                    choice: "yes".to_string(),
                },
                "maxwell.macksie.com",
                "phone",
                &keys,
            )
            .expect("first vote");

        let error = store
            .cast(
                CastVoteRequest {
                    ballot_id: ballot.ballot_id.clone(),
                    choice: "no".to_string(),
                },
                "maxwell.macksie.com",
                "phone",
                &keys,
            )
            .expect_err("second vote must fail");

        assert!(error.contains("Already voted"));
    }

    #[test]
    fn rejects_invalid_choice() {
        let (_dir, store) = test_store();
        let keys = test_keys();

        let ballot = store
            .create(
                CreateBallotRequest {
                    title: "Limited".to_string(),
                    body: "Choices matter".to_string(),
                    choices: vec!["a".to_string(), "b".to_string()],
                    closes_in_seconds: 86400,
                    secret: false,
                },
                "maxwell.macksie.com",
                "desktop",
                &keys,
            )
            .expect("create ballot");

        let error = store
            .cast(
                CastVoteRequest {
                    ballot_id: ballot.ballot_id.clone(),
                    choice: "c".to_string(),
                },
                "maxwell.macksie.com",
                "phone",
                &keys,
            )
            .expect_err("invalid choice must fail");

        assert!(error.contains("Invalid choice"));
    }

    #[test]
    fn persists_across_reload() {
        let directory = tempdir().expect("temporary dir");
        let ballots_path = directory.path().join("ballots.json");
        let votes_path = directory.path().join("votes.json");
        let keys = test_keys();

        let ballot = GovernanceStore::load_from_paths(ballots_path.clone(), votes_path.clone())
            .expect("store")
            .create(
                CreateBallotRequest {
                    title: "Persist".to_string(),
                    body: "Will it?".to_string(),
                    choices: vec!["yes".to_string(), "no".to_string()],
                    closes_in_seconds: 86400,
                    secret: false,
                },
                "maxwell.macksie.com",
                "desktop",
                &keys,
            )
            .expect("create ballot");

        let reloaded = GovernanceStore::load_from_paths(ballots_path, votes_path)
            .expect("reload")
            .list()
            .expect("list");

        assert_eq!(reloaded.len(), 1);
        assert_eq!(reloaded[0].ballot_id, ballot.ballot_id);
    }

    #[test]
    fn requires_minimum_voting_period() {
        let (_dir, store) = test_store();
        let keys = test_keys();

        let error = store
            .create(
                CreateBallotRequest {
                    title: "Fast".to_string(),
                    body: "Too fast".to_string(),
                    choices: vec!["yes".to_string(), "no".to_string()],
                    closes_in_seconds: 30,
                    secret: false,
                },
                "maxwell.macksie.com",
                "desktop",
                &keys,
            )
            .expect_err("too short must fail");

        assert!(error.contains("at least 60 seconds"));
    }

    #[test]
    fn requires_two_choices() {
        let (_dir, store) = test_store();
        let keys = test_keys();

        let error = store
            .create(
                CreateBallotRequest {
                    title: "Single".to_string(),
                    body: "Only one".to_string(),
                    choices: vec!["only".to_string()],
                    closes_in_seconds: 86400,
                    secret: false,
                },
                "maxwell.macksie.com",
                "desktop",
                &keys,
            )
            .expect_err("one choice must fail");

        assert!(error.contains("at least 2"));
    }

    // ===== BlockStore tests =====

    fn block_store() -> (tempfile::TempDir, BlockStore) {
        let dir = tempdir().expect("temporary dir");
        let store =
            BlockStore::load_from_path(dir.path().join("blocks.json")).expect("block store");
        (dir, store)
    }

    #[test]
    fn block_store_starts_empty() {
        let (_dir, store) = block_store();
        assert!(store.list().expect("list").is_empty());
    }

    #[test]
    fn block_and_count() {
        let (_dir, store) = block_store();
        let keys = test_keys();

        store
            .block(
                "scarlett.macksie.com",
                "maxwell.macksie.com",
                "desktop",
                &keys,
            )
            .expect("block");

        let count = store
            .block_count("scarlett.macksie.com")
            .expect("block count");
        assert_eq!(count.active_block_count, 1);
        assert!(!count.has_active_block);
    }

    #[test]
    fn unblock_removes_count() {
        let (_dir, store) = block_store();
        let keys = test_keys();

        store
            .block(
                "scarlett.macksie.com",
                "maxwell.macksie.com",
                "desktop",
                &keys,
            )
            .expect("block");

        store
            .unblock(
                "scarlett.macksie.com",
                "maxwell.macksie.com",
                "desktop",
                &keys,
            )
            .expect("unblock");

        let count = store
            .block_count("scarlett.macksie.com")
            .expect("block count");
        assert_eq!(count.active_block_count, 0);
    }

    #[test]
    fn cannot_block_self() {
        let (_dir, store) = block_store();
        let keys = test_keys();

        let error = store
            .block(
                "maxwell.macksie.com",
                "maxwell.macksie.com",
                "desktop",
                &keys,
            )
            .expect_err("self-block must fail");

        assert!(error.contains("Cannot block yourself"));
    }

    #[test]
    fn distinct_blockers_count_separately() {
        let (_dir, store) = block_store();
        let keys = test_keys();

        store
            .block("alice.macksie.com", "maxwell.macksie.com", "desktop", &keys)
            .expect("maxwell blocks alice");
        store
            .block("alice.macksie.com", "bob.macksie.com", "phone", &keys)
            .expect("bob blocks alice");

        let count = store.block_count("alice.macksie.com").expect("block count");
        assert_eq!(count.active_block_count, 2);
    }

    #[test]
    fn repeated_block_by_same_counts_once() {
        let (_dir, store) = block_store();
        let keys = test_keys();

        store
            .block("alice.macksie.com", "maxwell.macksie.com", "desktop", &keys)
            .expect("first block");

        // unblock via another device
        let keys2 = test_keys();
        store
            .unblock("alice.macksie.com", "maxwell.macksie.com", "phone", &keys2)
            .expect("unblock");

        // block again
        store
            .block("alice.macksie.com", "maxwell.macksie.com", "desktop", &keys)
            .expect("second block");

        let count = store.block_count("alice.macksie.com").expect("block count");
        assert_eq!(count.active_block_count, 1);
    }

    #[test]
    fn block_unblock_cycle_does_not_inflate_count() {
        let (_dir, store) = block_store();
        let keys = test_keys();

        store
            .block("alice.macksie.com", "maxwell.macksie.com", "desktop", &keys)
            .expect("block");
        store
            .unblock("alice.macksie.com", "maxwell.macksie.com", "desktop", &keys)
            .expect("unblock");
        store
            .block("alice.macksie.com", "maxwell.macksie.com", "desktop", &keys)
            .expect("block");
        store
            .unblock("alice.macksie.com", "maxwell.macksie.com", "desktop", &keys)
            .expect("unblock");

        let count = store.block_count("alice.macksie.com").expect("block count");
        assert_eq!(count.active_block_count, 0);
    }

    // ===== CharterStore tests =====

    fn charter_store() -> (tempfile::TempDir, CharterStore) {
        let dir = tempdir().expect("temporary dir");
        let store =
            CharterStore::load_from_path(dir.path().join("charters.json")).expect("charter store");
        (dir, store)
    }

    #[test]
    fn charter_store_starts_empty() {
        let (_dir, store) = charter_store();
        assert!(store.list().expect("list").is_empty());
    }

    #[test]
    fn creates_and_retrieves_charter() {
        let (_dir, store) = charter_store();
        let keys = test_keys();

        let charter = store
            .create(
                CreateCharterRequest {
                    room_name: "town-square".to_string(),
                    purpose: "General discussion".to_string(),
                    membership_boundary: "Open to all".to_string(),
                    permitted_content: "Civil discourse".to_string(),
                    crown_identity: "maxwell.macksie.com".to_string(),
                    officers: vec![],
                    moderation_powers: vec!["mute".to_string(), "ban".to_string()],
                    voting_rules: "Simple majority".to_string(),
                    appeal_procedure: "Appeal to Crown within 7 days".to_string(),
                    amendment_rules: "Two-thirds vote".to_string(),
                },
                "maxwell.macksie.com",
                &keys,
            )
            .expect("create charter");

        assert_eq!(charter.room_name, "town-square");
        assert!(!charter.signature.is_empty());

        let list = store.list().expect("list");
        assert_eq!(list.len(), 1);

        let fetched = store.get(&charter.charter_id).expect("get charter");
        assert_eq!(fetched.charter_id, charter.charter_id);
    }

    #[test]
    fn charter_get_not_found() {
        let (_dir, store) = charter_store();
        let error = store.get("nonexistent").expect_err("must fail");
        assert!(error.contains("not found"));
    }

    // ===== ModerationStore tests =====

    fn moderation_store() -> (tempfile::TempDir, ModerationStore) {
        let dir = tempdir().expect("temporary dir");
        let store = ModerationStore::load_from_path(dir.path().join("moderation.json"))
            .expect("moderation store");
        (dir, store)
    }

    #[test]
    fn moderation_store_starts_empty() {
        let (_dir, store) = moderation_store();
        assert!(store.list().expect("list").is_empty());
    }

    #[test]
    fn creates_moderation_event() {
        let (_dir, store) = moderation_store();
        let keys = test_keys();

        let event = store
            .create(
                CreateModerationRequest {
                    jurisdiction: "town-square".to_string(),
                    charter_version: 1,
                    target_identity: "spammer.macksie.com".to_string(),
                    action: ModerationActionType::Mute,
                    duration_seconds: Some(3600),
                    rule: "No spam".to_string(),
                    public_explanation: "Posted commercial links".to_string(),
                },
                "maxwell.macksie.com",
                "Knight",
                &keys,
            )
            .expect("create moderation event");

        assert_eq!(event.action, ModerationActionType::Mute);
        assert_eq!(event.issued_by_title, "Knight");
        assert!(event.appeal_deadline_unix > event.issued_at_unix);
        assert!(!event.signature.is_empty());

        let list = store.list().expect("list");
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn moderation_filter_by_identity() {
        let (_dir, store) = moderation_store();
        let keys = test_keys();

        store
            .create(
                CreateModerationRequest {
                    jurisdiction: "town-square".to_string(),
                    charter_version: 1,
                    target_identity: "spammer.macksie.com".to_string(),
                    action: ModerationActionType::Warning,
                    duration_seconds: None,
                    rule: "No spam".to_string(),
                    public_explanation: "Posted commercial links".to_string(),
                },
                "maxwell.macksie.com",
                "Knight",
                &keys,
            )
            .expect("warning");

        store
            .create(
                CreateModerationRequest {
                    jurisdiction: "town-square".to_string(),
                    charter_version: 1,
                    target_identity: "troublemaker.macksie.com".to_string(),
                    action: ModerationActionType::Ban,
                    duration_seconds: Some(86400),
                    rule: "Harassment".to_string(),
                    public_explanation: "Repeated harassment".to_string(),
                },
                "maxwell.macksie.com",
                "Knight",
                &keys,
            )
            .expect("ban");

        let for_spammer = store.for_identity("spammer.macksie.com").expect("filter");
        assert_eq!(for_spammer.len(), 1);
        assert_eq!(for_spammer[0].action, ModerationActionType::Warning);

        let for_trouble = store
            .for_identity("troublemaker.macksie.com")
            .expect("filter");
        assert_eq!(for_trouble.len(), 1);
        assert_eq!(for_trouble[0].action, ModerationActionType::Ban);
    }

    // ===== AppealStore tests =====

    fn appeal_store() -> (tempfile::TempDir, AppealStore) {
        let dir = tempdir().expect("temporary dir");
        let store =
            AppealStore::load_from_path(dir.path().join("appeals.json")).expect("appeal store");
        (dir, store)
    }

    #[test]
    fn appeal_store_starts_empty() {
        let (_dir, store) = appeal_store();
        assert!(store.list().expect("list").is_empty());
    }

    #[test]
    fn submit_and_review_appeal() {
        let (_dir, store) = appeal_store();
        let keys = test_keys();

        let appeal = store
            .submit(
                SubmitAppealRequest {
                    event_id: "event-123".to_string(),
                    statement: "I did not spam".to_string(),
                },
                "spammer.macksie.com",
                "appeal-device",
                &keys,
            )
            .expect("submit appeal");

        assert_eq!(appeal.event_id, "event-123");
        assert_eq!(appeal.result, None);
        assert!(!appeal.signature.is_empty());

        let reviewed = store
            .review(
                &appeal.appeal_id,
                AppealReviewRequest {
                    result: AppealResult::Overturned,
                },
                "maxwell.macksie.com",
                "Local Court reviewer",
                "test-device",
                &keys,
            )
            .expect("review appeal");

        assert_eq!(reviewed.result, Some(AppealResult::Overturned));
        assert_eq!(
            reviewed.reviewed_by_identity,
            Some("maxwell.macksie.com".to_string())
        );
    }

    #[test]
    fn cannot_review_twice() {
        let (_dir, store) = appeal_store();
        let keys = test_keys();

        let appeal = store
            .submit(
                SubmitAppealRequest {
                    event_id: "event-456".to_string(),
                    statement: "Appeal".to_string(),
                },
                "alice.macksie.com",
                "appeal-device",
                &keys,
            )
            .expect("submit");

        store
            .review(
                &appeal.appeal_id,
                AppealReviewRequest {
                    result: AppealResult::Upheld,
                },
                "maxwell.macksie.com",
                "Local Court reviewer",
                "test-device",
                &keys,
            )
            .expect("first review");

        let error = store
            .review(
                &appeal.appeal_id,
                AppealReviewRequest {
                    result: AppealResult::Overturned,
                },
                "maxwell.macksie.com",
                "Local Court reviewer",
                "test-device",
                &keys,
            )
            .expect_err("second review must fail");

        assert!(error.contains("already reviewed"));
    }

    #[test]
    fn appeal_not_found() {
        let (_dir, store) = appeal_store();
        let error = store.get("nonexistent").expect_err("must fail");
        assert!(error.contains("not found"));
    }

    #[test]
    fn appeal_persists_across_reload() {
        let dir = tempdir().expect("temporary dir");
        let path = dir.path().join("appeals.json");
        let keys = test_keys();

        let appeal = AppealStore::load_from_path(path.clone())
            .expect("store")
            .submit(
                SubmitAppealRequest {
                    event_id: "event-789".to_string(),
                    statement: "Persist test".to_string(),
                },
                "alice.macksie.com",
                "appeal-device",
                &keys,
            )
            .expect("submit");

        let reloaded = AppealStore::load_from_path(path)
            .expect("reload")
            .list()
            .expect("list");

        assert_eq!(reloaded.len(), 1);
        assert_eq!(reloaded[0].appeal_id, appeal.appeal_id);
    }
}
