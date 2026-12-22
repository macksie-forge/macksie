//! Chronicle Calendar — signed calendar events as a Macksie Protocol Ward.
//!
//! Events, tasks, bills, reminders, and deadlines. Every event is signed
//! with the creator's Ed25519 key. Events can sync between Macksie nodes
//! via the reconcile protocol. This is the calendar that the whole network
//! shares — not a local-only feature.

use crate::{crypto::DeviceKeys, error::AppResult};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub const CALENDAR_PROTOCOL_VERSION: u8 = 1;
const MAX_TITLE_BYTES: usize = 256;
const MAX_NOTES_BYTES: usize = 4 * 1024;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Event,
    Task,
    Bill,
    Reminder,
    Deadline,
}

impl EventKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Event => "event",
            Self::Task => "task",
            Self::Bill => "bill",
            Self::Reminder => "reminder",
            Self::Deadline => "deadline",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SignedCalendarEvent {
    pub protocol_version: u8,
    pub event_id: String,
    pub identity: String,
    pub device_id: String,
    pub title: String,
    pub date: String,
    pub time: String,
    pub kind: EventKind,
    pub amount_cents: i64,
    pub recurring: String,
    pub notes: String,
    pub done: bool,
    pub created_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct EventProof<'a> {
    protocol_version: u8,
    event_id: &'a str,
    identity: &'a str,
    device_id: &'a str,
    title: &'a str,
    date: &'a str,
    time: &'a str,
    kind: &'a str,
    amount_cents: i64,
    recurring: &'a str,
    done: bool,
    created_at_unix: u64,
}

impl SignedCalendarEvent {
    #[allow(clippy::too_many_arguments)]
    pub fn sign(
        identity: String,
        device_id: String,
        title: String,
        date: String,
        time: String,
        kind: EventKind,
        amount_cents: i64,
        recurring: String,
        notes: String,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        if title.trim().is_empty() || title.len() > MAX_TITLE_BYTES {
            return Err(format!("Title must be 1-{MAX_TITLE_BYTES} bytes"));
        }
        if notes.len() > MAX_NOTES_BYTES {
            return Err(format!("Notes exceed {MAX_NOTES_BYTES} byte limit"));
        }

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .map_err(|e| format!("Clock error: {e}"))?;

        let mut event = Self {
            protocol_version: CALENDAR_PROTOCOL_VERSION,
            event_id: Uuid::new_v4().to_string(),
            identity,
            device_id,
            title,
            date,
            time,
            kind,
            amount_cents,
            recurring,
            notes,
            done: false,
            created_at_unix: now,
            signature: "pending".to_string(),
        };

        let proof = event.proof_bytes()?;
        event.signature = keys.sign_base64(&proof);
        Ok(event)
    }

    pub fn verify(&self, public_key_base64: &str) -> AppResult<()> {
        let proof = self.proof_bytes()?;

        let key_bytes: [u8; 32] = STANDARD
            .decode(public_key_base64)
            .map_err(|e| format!("Invalid public key: {e}"))?
            .try_into()
            .map_err(|_| "Public key must be 32 bytes".to_string())?;

        let verifying_key = VerifyingKey::from_bytes(&key_bytes)
            .map_err(|e| format!("Invalid Ed25519 key: {e}"))?;

        let sig_bytes = STANDARD
            .decode(&self.signature)
            .map_err(|e| format!("Invalid signature encoding: {e}"))?;

        let signature =
            Signature::from_slice(&sig_bytes).map_err(|e| format!("Invalid signature: {e}"))?;

        verifying_key
            .verify_strict(&proof, &signature)
            .map_err(|_| "Calendar event signature verification failed".to_string())
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        let proof = EventProof {
            protocol_version: self.protocol_version,
            event_id: &self.event_id,
            identity: &self.identity,
            device_id: &self.device_id,
            title: &self.title,
            date: &self.date,
            time: &self.time,
            kind: self.kind.as_str(),
            amount_cents: self.amount_cents,
            recurring: &self.recurring,
            done: self.done,
            created_at_unix: self.created_at_unix,
        };

        serde_json::to_vec(&proof).map_err(|e| format!("Could not serialize event proof: {e}"))
    }
}

#[derive(Default, Deserialize, Serialize)]
struct CalendarFile {
    items: Vec<SignedCalendarEvent>,
}

pub struct CalendarStore {
    path: PathBuf,
    events: Mutex<Vec<SignedCalendarEvent>>,
}

pub fn load_calendar_store(base_dir: Option<&Path>) -> AppResult<CalendarStore> {
    let path = crate::paths::state_dir(base_dir)?.join("calendar.json");
    CalendarStore::load_from_path(path)
}

impl CalendarStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let events = if path.exists() {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
                .map_err(|e| format!("Could not secure {}: {e}", path.display()))?;
            let text = crate::state_seal::read_to_string(&path)
                .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
            serde_json::from_str::<CalendarFile>(&text)
                .map_err(|e| format!("Invalid {}: {e}", path.display()))?
                .items
        } else {
            Vec::new()
        };

        Ok(Self {
            path,
            events: Mutex::new(events),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &self,
        identity: &str,
        device_id: &str,
        title: String,
        date: String,
        time: String,
        kind: EventKind,
        amount_cents: i64,
        recurring: String,
        notes: String,
        keys: &DeviceKeys,
    ) -> AppResult<SignedCalendarEvent> {
        let event = SignedCalendarEvent::sign(
            identity.to_string(),
            device_id.to_string(),
            title,
            date,
            time,
            kind,
            amount_cents,
            recurring,
            notes,
            keys,
        )?;

        let mut events = self
            .events
            .lock()
            .map_err(|_| "Calendar lock failed".to_string())?;
        events.push(event.clone());
        self.save(&events)?;
        Ok(event)
    }

    pub fn complete(&self, event_id: &str, keys: &DeviceKeys) -> AppResult<SignedCalendarEvent> {
        let mut events = self
            .events
            .lock()
            .map_err(|_| "Calendar lock failed".to_string())?;

        let event = events
            .iter_mut()
            .find(|e| e.event_id == event_id)
            .ok_or_else(|| "Event not found".to_string())?;

        event.done = true;

        // Re-sign with done=true
        let proof = event.proof_bytes()?;
        event.signature = keys.sign_base64(&proof);

        let updated = event.clone();
        let snapshot = events.clone();
        drop(events);
        self.save(&snapshot)?;
        Ok(updated)
    }

    pub fn remove(&self, event_id: &str) -> AppResult<()> {
        let mut events = self
            .events
            .lock()
            .map_err(|_| "Calendar lock failed".to_string())?;

        let before = events.len();
        events.retain(|e| e.event_id != event_id);

        if events.len() == before {
            return Err("Event not found".to_string());
        }

        self.save(&events)
    }

    pub fn list(&self) -> AppResult<Vec<SignedCalendarEvent>> {
        Ok(self
            .events
            .lock()
            .map_err(|_| "Calendar lock failed".to_string())?
            .clone())
    }

    pub fn pending(&self) -> AppResult<Vec<SignedCalendarEvent>> {
        Ok(self
            .events
            .lock()
            .map_err(|_| "Calendar lock failed".to_string())?
            .iter()
            .filter(|e| !e.done)
            .cloned()
            .collect())
    }

    pub fn bills(&self) -> AppResult<Vec<SignedCalendarEvent>> {
        Ok(self
            .events
            .lock()
            .map_err(|_| "Calendar lock failed".to_string())?
            .iter()
            .filter(|e| e.kind == EventKind::Bill && !e.done)
            .cloned()
            .collect())
    }

    pub fn since(&self, since_unix: u64) -> AppResult<Vec<SignedCalendarEvent>> {
        Ok(self
            .events
            .lock()
            .map_err(|_| "Calendar lock failed".to_string())?
            .iter()
            .filter(|e| e.created_at_unix > since_unix)
            .cloned()
            .collect())
    }

    fn save(&self, events: &[SignedCalendarEvent]) -> AppResult<()> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| format!("Invalid path: {}", self.path.display()))?;
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;

        let text = serde_json::to_string_pretty(&CalendarFile {
            items: events.to_vec(),
        })
        .map_err(|e| format!("Could not serialize: {e}"))?;

        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&self.path)
            .map_err(|e| format!("Could not open {}: {e}", self.path.display()))?;

        file.write_all(&crate::state_seal::seal_for(
            &self.path,
            format!("{text}\n").as_bytes(),
        )?)
        .map_err(|e| format!("Could not write {}: {e}", self.path.display()))?;

        fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("Could not secure {}: {e}", self.path.display()))
    }
}
