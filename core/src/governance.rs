use crate::{crypto::DeviceKeys, error::AppResult, paths::state_dir};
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
        Self::load_from_paths(
            dir.join("ballots.json"),
            dir.join("votes.json"),
        )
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

        if votes.iter().any(|v| v.ballot_id == vote.ballot_id && v.voter_identity == vote.voter_identity) {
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

        let relevant: Vec<&SignedVote> = votes
            .iter()
            .filter(|v| v.ballot_id == ballot_id)
            .collect();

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
    save_json(path, &BallotFile {
        items: items.to_vec(),
    })
}

fn save_votes(path: &Path, items: &[SignedVote]) -> AppResult<()> {
    save_json(path, &VoteFile {
        items: items.to_vec(),
    })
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

        let result = store
            .result(&ballot.ballot_id)
            .expect("get result");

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
}
