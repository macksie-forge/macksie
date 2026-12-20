//! Guild collaboration records.
//!
//! Guild is deliberately a small signed metadata module: guild identity,
//! membership claims, and tasks. A displayed role is not Core authority.
//! Cross-device or cross-identity action authority must still be expressed as
//! an exact Kin grant; this store never upgrades a label into global privilege.

use crate::{
    crypto::DeviceKeys,
    error::AppResult,
    paths::{state_dir, write_private_file},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const GUILD_PROTOCOL_VERSION: u8 = 1;
const MAX_NAME_BYTES: usize = 128;
const MAX_TEXT_BYTES: usize = 8 * 1024;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuildRole {
    Founder,
    Steward,
    Member,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuildTaskState {
    Open,
    InProgress,
    Complete,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct GuildRecord {
    pub protocol_version: u8,
    pub guild_id: String,
    pub name: String,
    pub purpose: String,
    pub founder_identity: String,
    pub created_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct GuildMembership {
    pub membership_id: String,
    pub guild_id: String,
    pub identity: String,
    pub role: GuildRole,
    pub added_by_identity: String,
    pub created_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct GuildTask {
    pub task_id: String,
    pub guild_id: String,
    pub title: String,
    pub detail: String,
    pub assignee_identity: Option<String>,
    pub state: GuildTaskState,
    pub created_by_identity: String,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NewGuildTask {
    pub title: String,
    pub detail: String,
    pub assignee_identity: Option<String>,
}

impl GuildRecord {
    pub fn verify(&self, founder_public_key_base64: &str) -> AppResult<()> {
        verify_signature(
            &guild_proof(self)?,
            &self.signature,
            founder_public_key_base64,
            "Guild record",
        )
    }
}

impl GuildMembership {
    pub fn verify(&self, manager_public_key_base64: &str) -> AppResult<()> {
        verify_signature(
            &membership_proof(self)?,
            &self.signature,
            manager_public_key_base64,
            "Guild membership",
        )
    }
}

impl GuildTask {
    pub fn verify(&self, author_public_key_base64: &str) -> AppResult<()> {
        verify_signature(
            &task_proof(self)?,
            &self.signature,
            author_public_key_base64,
            "Guild task",
        )
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct GuildFile {
    guilds: Vec<GuildRecord>,
    memberships: Vec<GuildMembership>,
    tasks: Vec<GuildTask>,
}

pub struct GuildStore {
    path: PathBuf,
    state: Mutex<GuildFile>,
}

pub fn load_guild_store(base_dir: Option<&Path>) -> AppResult<GuildStore> {
    GuildStore::load_from_path(state_dir(base_dir)?.join("guild.json"))
}

impl GuildStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let state = if path.exists() {
            serde_json::from_str(
                &crate::state_seal::read_to_string(&path)
                    .map_err(|error| format!("Could not read {}: {error}", path.display()))?,
            )
            .map_err(|error| format!("Invalid Guild state {}: {error}", path.display()))?
        } else {
            GuildFile::default()
        };
        Ok(Self {
            path,
            state: Mutex::new(state),
        })
    }

    pub fn guilds(&self) -> AppResult<Vec<GuildRecord>> {
        Ok(self.lock()?.guilds.clone())
    }
    pub fn memberships(&self, guild_id: &str) -> AppResult<Vec<GuildMembership>> {
        Ok(self
            .lock()?
            .memberships
            .iter()
            .filter(|item| item.guild_id == guild_id)
            .cloned()
            .collect())
    }
    pub fn tasks(&self, guild_id: &str) -> AppResult<Vec<GuildTask>> {
        Ok(self
            .lock()?
            .tasks
            .iter()
            .filter(|item| item.guild_id == guild_id)
            .cloned()
            .collect())
    }

    pub fn create_guild(
        &self,
        name: String,
        purpose: String,
        founder: &str,
        now: u64,
        keys: &DeviceKeys,
    ) -> AppResult<GuildRecord> {
        validate_text(&name, "Guild name", MAX_NAME_BYTES)?;
        validate_text(&purpose, "Guild purpose", MAX_TEXT_BYTES)?;
        validate_identity(founder)?;
        let mut state = self.lock()?;
        let guild_id = Uuid::new_v4().to_string();
        let mut guild = GuildRecord {
            protocol_version: GUILD_PROTOCOL_VERSION,
            guild_id: guild_id.clone(),
            name,
            purpose,
            founder_identity: founder.to_string(),
            created_at_unix: now,
            signature: String::new(),
        };
        guild.signature = keys.sign_base64(&guild_proof(&guild)?);
        let mut founder_membership = GuildMembership {
            membership_id: Uuid::new_v4().to_string(),
            guild_id,
            identity: founder.to_string(),
            role: GuildRole::Founder,
            added_by_identity: founder.to_string(),
            created_at_unix: now,
            signature: String::new(),
        };
        founder_membership.signature = sign_membership(&founder_membership, keys)?;
        state.guilds.push(guild.clone());
        state.memberships.push(founder_membership);
        self.persist(&state)?;
        Ok(guild)
    }

    pub fn add_member(
        &self,
        guild_id: &str,
        identity: String,
        role: GuildRole,
        actor: &str,
        now: u64,
        keys: &DeviceKeys,
    ) -> AppResult<GuildMembership> {
        validate_identity(&identity)?;
        let mut state = self.lock()?;
        require_manager(&state, guild_id, actor)?;
        if matches!(role, GuildRole::Founder) {
            return Err("Founder role cannot be assigned".to_string());
        }
        if state
            .memberships
            .iter()
            .any(|item| item.guild_id == guild_id && item.identity == identity)
        {
            return Err("Identity is already a Guild member".to_string());
        }
        let mut membership = GuildMembership {
            membership_id: Uuid::new_v4().to_string(),
            guild_id: guild_id.to_string(),
            identity,
            role,
            added_by_identity: actor.to_string(),
            created_at_unix: now,
            signature: String::new(),
        };
        membership.signature = sign_membership(&membership, keys)?;
        state.memberships.push(membership.clone());
        self.persist(&state)?;
        Ok(membership)
    }

    pub fn create_task(
        &self,
        guild_id: &str,
        request: NewGuildTask,
        actor: &str,
        now: u64,
        keys: &DeviceKeys,
    ) -> AppResult<GuildTask> {
        validate_text(&request.title, "Task title", MAX_NAME_BYTES)?;
        if request.detail.len() > MAX_TEXT_BYTES {
            return Err(format!("Task detail exceeds {MAX_TEXT_BYTES} bytes"));
        }
        let mut state = self.lock()?;
        require_member(&state, guild_id, actor)?;
        if let Some(assignee) = &request.assignee_identity {
            require_member(&state, guild_id, assignee)?;
        }
        let mut task = GuildTask {
            task_id: Uuid::new_v4().to_string(),
            guild_id: guild_id.to_string(),
            title: request.title,
            detail: request.detail,
            assignee_identity: request.assignee_identity,
            state: GuildTaskState::Open,
            created_by_identity: actor.to_string(),
            created_at_unix: now,
            updated_at_unix: now,
            signature: String::new(),
        };
        task.signature = sign_task(&task, keys)?;
        state.tasks.push(task.clone());
        self.persist(&state)?;
        Ok(task)
    }

    pub fn update_task(
        &self,
        task_id: &str,
        next: GuildTaskState,
        actor: &str,
        now: u64,
        keys: &DeviceKeys,
    ) -> AppResult<GuildTask> {
        let mut state = self.lock()?;
        let index = state
            .tasks
            .iter()
            .position(|task| task.task_id == task_id)
            .ok_or_else(|| "Unknown Guild task".to_string())?;
        require_member(&state, &state.tasks[index].guild_id, actor)?;
        state.tasks[index].state = next;
        state.tasks[index].updated_at_unix = now;
        state.tasks[index].signature = sign_task(&state.tasks[index], keys)?;
        let updated = state.tasks[index].clone();
        self.persist(&state)?;
        Ok(updated)
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, GuildFile>> {
        self.state
            .lock()
            .map_err(|_| "Guild store lock failed".to_string())
    }
    fn persist(&self, state: &GuildFile) -> AppResult<()> {
        write_private_file(
            &self.path,
            format!(
                "{}\n",
                serde_json::to_string_pretty(state)
                    .map_err(|error| format!("Could not serialize Guild state: {error}"))?
            ),
        )
    }
}

fn require_member(state: &GuildFile, guild_id: &str, identity: &str) -> AppResult<()> {
    if !state.guilds.iter().any(|guild| guild.guild_id == guild_id) {
        return Err("Unknown Guild".to_string());
    }
    state
        .memberships
        .iter()
        .any(|item| item.guild_id == guild_id && item.identity == identity)
        .then_some(())
        .ok_or_else(|| "Guild action requires membership".to_string())
}

fn require_manager(state: &GuildFile, guild_id: &str, identity: &str) -> AppResult<()> {
    let membership = state
        .memberships
        .iter()
        .find(|item| item.guild_id == guild_id && item.identity == identity)
        .ok_or_else(|| "Guild action requires membership".to_string())?;
    matches!(membership.role, GuildRole::Founder | GuildRole::Steward)
        .then_some(())
        .ok_or_else(|| "Guild action requires a scoped founder or steward role".to_string())
}

fn sign_membership(item: &GuildMembership, keys: &DeviceKeys) -> AppResult<String> {
    Ok(keys.sign_base64(&membership_proof(item)?))
}

fn guild_proof(item: &GuildRecord) -> AppResult<Vec<u8>> {
    serde_json::to_vec(&(
        item.protocol_version,
        &item.guild_id,
        &item.name,
        &item.purpose,
        &item.founder_identity,
        item.created_at_unix,
    ))
    .map_err(|error| error.to_string())
}

fn membership_proof(item: &GuildMembership) -> AppResult<Vec<u8>> {
    serde_json::to_vec(&(
        GUILD_PROTOCOL_VERSION,
        &item.membership_id,
        &item.guild_id,
        &item.identity,
        &item.role,
        &item.added_by_identity,
        item.created_at_unix,
    ))
    .map_err(|error| error.to_string())
}

fn sign_task(item: &GuildTask, keys: &DeviceKeys) -> AppResult<String> {
    Ok(keys.sign_base64(&task_proof(item)?))
}

fn task_proof(item: &GuildTask) -> AppResult<Vec<u8>> {
    serde_json::to_vec(&(
        GUILD_PROTOCOL_VERSION,
        &item.task_id,
        &item.guild_id,
        &item.title,
        &item.detail,
        &item.assignee_identity,
        &item.state,
        &item.created_by_identity,
        item.created_at_unix,
        item.updated_at_unix,
    ))
    .map_err(|error| error.to_string())
}

fn verify_signature(
    proof: &[u8],
    signature_base64: &str,
    public_key_base64: &str,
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

fn validate_text(value: &str, label: &str, max: usize) -> AppResult<()> {
    if value.trim().is_empty() || value.len() > max {
        return Err(format!("{label} must contain 1 to {max} bytes"));
    }
    Ok(())
}

fn validate_identity(value: &str) -> AppResult<()> {
    if value.trim().is_empty() || value.len() > 256 || !value.contains('.') {
        return Err("Guild identity must be a portable identity address".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::load_or_create_device_keys;
    use tempfile::tempdir;

    #[test]
    fn guild_roles_are_scoped_and_tasks_require_membership() {
        let directory = tempdir().unwrap();
        let keys = load_or_create_device_keys(&directory.path().join("keys.json")).unwrap();
        let store = GuildStore::load_from_path(directory.path().join("guild.json")).unwrap();
        let guild = store
            .create_guild(
                "Workshop".into(),
                "Build together".into(),
                "maxwell.macksie.com",
                1,
                &keys,
            )
            .unwrap();
        guild.verify(&keys.public_key_base64()).unwrap();
        assert!(
            store
                .create_task(
                    &guild.guild_id,
                    NewGuildTask {
                        title: "Intrude".into(),
                        detail: "".into(),
                        assignee_identity: None,
                    },
                    "stranger.macksie.com",
                    2,
                    &keys
                )
                .is_err()
        );
        let membership = store
            .add_member(
                &guild.guild_id,
                "maker.macksie.com".into(),
                GuildRole::Member,
                "maxwell.macksie.com",
                2,
                &keys,
            )
            .unwrap();
        membership.verify(&keys.public_key_base64()).unwrap();
        let task = store
            .create_task(
                &guild.guild_id,
                NewGuildTask {
                    title: "Prototype".into(),
                    detail: "Test it".into(),
                    assignee_identity: Some("maker.macksie.com".into()),
                },
                "maker.macksie.com",
                3,
                &keys,
            )
            .unwrap();
        assert_eq!(task.state, GuildTaskState::Open);
        task.verify(&keys.public_key_base64()).unwrap();
        let mut tampered_task = task.clone();
        tampered_task.title = "Quietly changed".into();
        assert!(tampered_task.verify(&keys.public_key_base64()).is_err());
        assert!(
            store
                .add_member(
                    &guild.guild_id,
                    "other.macksie.com".into(),
                    GuildRole::Member,
                    "maker.macksie.com",
                    4,
                    &keys
                )
                .is_err()
        );
    }

    #[test]
    fn guild_state_persists_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempdir().unwrap();
        let keys = load_or_create_device_keys(&directory.path().join("keys.json")).unwrap();
        let path = directory.path().join("guild.json");
        let store = GuildStore::load_from_path(path.clone()).unwrap();
        store
            .create_guild(
                "Keepers".into(),
                "Care for shared work".into(),
                "maxwell.macksie.com",
                1,
                &keys,
            )
            .unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            GuildStore::load_from_path(path)
                .unwrap()
                .guilds()
                .unwrap()
                .len(),
            1
        );
    }
}
