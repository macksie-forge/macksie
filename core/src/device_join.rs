//! Device joins (LOG IN ONCE, completion item (g)): a new
//! device asks to join an account, and an already-registered
//! device grants it — the shelved c7764a5 law, ported fresh
//! to the accounts door: a new device joins only on a grant
//! from an already-registered device, the grant's signature
//! verified against the granter's LIVE registered key, never
//! a key carried in the request.
//!
//! The flow: the new device (no session — it has none) opens
//! a join and receives a short `user_code` to be read aloud
//! or typed on the approving device, plus a `poll_secret`
//! only it holds. The approving member signs the join with
//! their device key (see
//! `crate::accounts::device_join_signed_bytes`). The new
//! device polls; on approval the poll carries its session
//! exactly once.
//!
//! State rests in `device-joins.json` in the state
//! directory (0600, tmp+rename, the nav-requests precedent:
//! the file is the shared truth). Pending joins expire
//! after 10 minutes. An approved join's session tokens rest
//! in the record only until the first poll delivers them.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const DEVICE_JOINS_FILE: &str = "device-joins.json";
pub const JOIN_TTL_SECONDS: u64 = 10 * 60;
/// Failed grant attempts one join will bear before it dies:
/// the Klaus shape, small — a spoken code is not a lottery.
pub const JOIN_MAX_ATTEMPTS: u32 = 5;
/// How many joins may stand waiting at once on one house.
pub const JOIN_PENDING_MAX: usize = 20;

/// The big-type-friendly alphabet: no 0/O, no 1/I/L.
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct JoinRecord {
    pub join_id: String,
    pub user_code: String,
    /// SHA-256 hex of the poll secret; the secret itself is
    /// shown to the joining device exactly once, at creation.
    pub poll_secret_hash: String,
    pub device_pubkey: String,
    pub class: String,
    pub name: String,
    pub created_at: u64,
    pub expires_at: u64,
    /// pending | approved | denied (expiry is read-time).
    pub status: String,
    #[serde(default)]
    pub attempts: u32,
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub device_id: Option<String>,
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub session_family_id: Option<String>,
    #[serde(default)]
    pub access_expires_at_ms: u64,
    #[serde(default)]
    pub refresh_expires_at_ms: u64,
    #[serde(default)]
    pub delivered: bool,
}

impl JoinRecord {
    pub fn expired(&self, now: u64) -> bool {
        now >= self.expires_at
    }
    /// The status the wire speaks: expiry folds into it.
    pub fn wire_status(&self, now: u64) -> &'static str {
        if self.status == "pending" && self.expired(now) {
            "expired"
        } else {
            match self.status.as_str() {
                "approved" => "approved",
                "denied" => "denied",
                _ => "pending",
            }
        }
    }
}

pub struct CreatedJoin {
    pub join_id: String,
    pub user_code: String,
    pub poll_secret: String,
    pub expires_at: u64,
}

pub struct PollOutcome {
    pub status: String,
    pub account: Option<String>,
    pub device_id: Option<String>,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub session_family_id: Option<String>,
    pub access_expires_at_ms: u64,
    pub refresh_expires_at_ms: u64,
}

pub struct DeviceJoinStore {
    path: Option<PathBuf>,
    inner: Mutex<Vec<JoinRecord>>,
    /// Creation timestamps for the flood gate (in memory only):
    /// the pending cap alone lets a stranger keep every slot
    /// filled forever by re-creating as joins expire.
    creations: Mutex<std::collections::VecDeque<u64>>,
}

/// At most this many joins may be created inside the window —
/// a house's real joining pace is a handful a day.
pub const JOIN_CREATE_MAX: usize = 10;
pub const JOIN_CREATE_WINDOW_SECONDS: u64 = 10 * 60;

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn random_bytes(count: usize) -> Result<Vec<u8>, String> {
    let mut bytes = vec![0_u8; count];
    getrandom::fill(&mut bytes).map_err(|error| format!("Could not draw randomness: {error}"))?;
    Ok(bytes)
}

fn user_code() -> Result<String, String> {
    let bytes = random_bytes(8)?;
    Ok(bytes
        .iter()
        .map(|byte| CODE_ALPHABET[(*byte as usize) % CODE_ALPHABET.len()] as char)
        .collect())
}

pub fn load_device_join_store(state_dir: Option<&Path>) -> DeviceJoinStore {
    let Some(dir) = state_dir else {
        return DeviceJoinStore {
            path: None,
            inner: Mutex::new(Vec::new()),
            creations: Mutex::new(std::collections::VecDeque::new()),
        };
    };
    let path = dir.join(DEVICE_JOINS_FILE);
    let joins = if path.is_file() {
        match crate::state_seal::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Vec<JoinRecord>>(&text) {
                Ok(joins) => joins,
                Err(error) => {
                    eprintln!(
                        "device-join: {} would not parse ({error}) — the bench starts empty",
                        path.display()
                    );
                    Vec::new()
                }
            },
            Err(error) => {
                eprintln!("device-join: could not read {} ({error})", path.display());
                Vec::new()
            }
        }
    } else {
        Vec::new()
    };
    DeviceJoinStore {
        path: Some(path),
        inner: Mutex::new(joins),
        creations: Mutex::new(std::collections::VecDeque::new()),
    }
}

impl DeviceJoinStore {
    /// The file is the shared truth (nav-requests precedent):
    /// reads refresh from it, writes refresh before landing.
    fn refresh(&self, joins: &mut Vec<JoinRecord>) {
        let Some(path) = &self.path else { return };
        if let Ok(text) = crate::state_seal::read_to_string(path)
            && let Ok(parsed) = serde_json::from_str::<Vec<JoinRecord>>(&text)
        {
            *joins = parsed;
        }
    }

    fn save(&self, joins: &[JoinRecord]) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let text = serde_json::to_string_pretty(joins)
            .map_err(|error| format!("The join list would not write: {error}"))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)
            .map_err(|error| format!("The join list would not write: {error}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp, path)
            .map_err(|error| format!("The join list would not land: {error}"))?;
        Ok(())
    }

    /// A new device asks to join. The pubkey must read as a
    /// device key (base64, at least 32 bytes decoded — the
    /// activation shape); class and name are bounded labels.
    pub fn create(
        &self,
        device_pubkey: &str,
        class: &str,
        name: &str,
        now: u64,
    ) -> Result<CreatedJoin, String> {
        use base64::Engine as _;
        let key = device_pubkey.trim();
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(key)
            .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(key))
            .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(key))
            .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(key));
        if decoded.map(|bytes| bytes.len() < 32).unwrap_or(true) {
            return Err("That device key does not read true.".to_string());
        }
        if !matches!(class, "phone" | "desktop" | "tv" | "other") {
            return Err("A device class is phone, desktop, tv, or other.".to_string());
        }
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 {
            return Err("A device is named in at most 60 letters.".to_string());
        }
        {
            let mut creations = self.creations.lock().expect("device join creations lock");
            while let Some(front) = creations.front() {
                if now.saturating_sub(*front) >= JOIN_CREATE_WINDOW_SECONDS {
                    creations.pop_front();
                } else {
                    break;
                }
            }
            if creations.len() >= JOIN_CREATE_MAX {
                return Err(
                    "Too many devices have asked to join just now — wait a few minutes and try again."
                        .to_string(),
                );
            }
            creations.push_back(now);
        }
        let mut joins = self.inner.lock().expect("device join lock");
        self.refresh(&mut joins);
        let standing = joins
            .iter()
            .filter(|join| join.status == "pending" && !join.expired(now))
            .count();
        if standing >= JOIN_PENDING_MAX {
            return Err(
                "Too many devices are waiting to join — let some expire and try again.".to_string(),
            );
        }
        // Codes must be unambiguous among standing joins.
        let mut code = user_code()?;
        while joins
            .iter()
            .any(|join| join.user_code == code && join.status == "pending" && !join.expired(now))
        {
            code = user_code()?;
        }
        let poll_secret = {
            let bytes = random_bytes(32)?;
            base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, &bytes)
        };
        let join_id = uuid::Uuid::new_v4().to_string();
        let record = JoinRecord {
            join_id: join_id.clone(),
            user_code: code.clone(),
            poll_secret_hash: sha256_hex(poll_secret.as_bytes()),
            device_pubkey: key.to_string(),
            class: class.to_string(),
            name: name.to_string(),
            created_at: now,
            expires_at: now.saturating_add(JOIN_TTL_SECONDS),
            status: "pending".to_string(),
            attempts: 0,
            account: None,
            device_id: None,
            access_token: None,
            refresh_token: None,
            session_family_id: None,
            access_expires_at_ms: 0,
            refresh_expires_at_ms: 0,
            delivered: false,
        };
        joins.push(record);
        self.save(&joins)?;
        Ok(CreatedJoin {
            join_id,
            user_code: code,
            poll_secret,
            expires_at: now.saturating_add(JOIN_TTL_SECONDS),
        })
    }

    /// The waiting joins, newest first — the approving
    /// member's bench. A join names no account (the new
    /// device does not know one); the spoken code is the
    /// binding, and the grant binds it to the granter's
    /// account.
    pub fn pending(&self, now: u64) -> Vec<JoinRecord> {
        let mut joins = self.inner.lock().expect("device join lock");
        self.refresh(&mut joins);
        let mut pending: Vec<JoinRecord> = joins
            .iter()
            .filter(|join| join.status == "pending" && !join.expired(now))
            .cloned()
            .collect();
        pending.sort_by_key(|join| std::cmp::Reverse(join.created_at));
        pending
    }

    /// Finds a standing join by its spoken code.
    pub fn find_by_code(&self, user_code: &str, now: u64) -> Option<JoinRecord> {
        let mut joins = self.inner.lock().expect("device join lock");
        self.refresh(&mut joins);
        joins
            .iter()
            .find(|join| {
                join.user_code == user_code.trim().to_ascii_uppercase()
                    && join.status == "pending"
                    && !join.expired(now)
            })
            .cloned()
    }

    /// Counts a failed grant against the join; at the cap
    /// the join dies (its wire status becomes denied).
    pub fn record_attempt(&self, join_id: &str) -> Result<u32, String> {
        let mut joins = self.inner.lock().expect("device join lock");
        self.refresh(&mut joins);
        let Some(join) = joins.iter_mut().find(|join| join.join_id == join_id) else {
            return Ok(0);
        };
        join.attempts = join.attempts.saturating_add(1);
        let attempts = join.attempts;
        if attempts >= JOIN_MAX_ATTEMPTS {
            join.status = "denied".to_string();
        }
        self.save(&joins)?;
        Ok(attempts)
    }

    pub fn mark_denied(&self, join_id: &str) -> Result<(), String> {
        let mut joins = self.inner.lock().expect("device join lock");
        self.refresh(&mut joins);
        if let Some(join) = joins.iter_mut().find(|join| join.join_id == join_id)
            && join.status == "pending"
        {
            join.status = "denied".to_string();
        }
        self.save(&joins)
    }

    /// Lands an approval: the account and device it joined,
    /// and the session the first poll will deliver once.
    #[allow(clippy::too_many_arguments)]
    pub fn mark_approved(
        &self,
        join_id: &str,
        account: &str,
        device_id: &str,
        access_token: &str,
        refresh_token: &str,
        session_family_id: &str,
        access_expires_at_ms: u64,
        refresh_expires_at_ms: u64,
    ) -> Result<(), String> {
        let mut joins = self.inner.lock().expect("device join lock");
        self.refresh(&mut joins);
        let Some(join) = joins.iter_mut().find(|join| join.join_id == join_id) else {
            return Err("That join is no longer standing.".to_string());
        };
        join.status = "approved".to_string();
        join.account = Some(account.to_string());
        join.device_id = Some(device_id.to_string());
        join.access_token = Some(access_token.to_string());
        join.refresh_token = Some(refresh_token.to_string());
        join.session_family_id = Some(session_family_id.to_string());
        join.access_expires_at_ms = access_expires_at_ms;
        join.refresh_expires_at_ms = refresh_expires_at_ms;
        self.save(&joins)
    }

    /// The joining device asks how its join stands. The poll
    /// secret is the only credential — a wrong secret reads
    /// as no join at all. An approved session is delivered
    /// exactly once; the tokens are wiped in the same save.
    pub fn poll(&self, join_id: &str, poll_secret: &str, now: u64) -> Option<PollOutcome> {
        let mut joins = self.inner.lock().expect("device join lock");
        self.refresh(&mut joins);
        let join = joins.iter_mut().find(|join| join.join_id == join_id)?;
        if join.poll_secret_hash != sha256_hex(poll_secret.trim().as_bytes()) {
            return None;
        }
        let status = join.wire_status(now).to_string();
        let mut outcome = PollOutcome {
            status,
            account: join.account.clone(),
            device_id: join.device_id.clone(),
            access_token: None,
            refresh_token: None,
            session_family_id: None,
            access_expires_at_ms: 0,
            refresh_expires_at_ms: 0,
        };
        if join.status == "approved" && !join.delivered {
            outcome.access_token = join.access_token.take();
            outcome.refresh_token = join.refresh_token.take();
            outcome.session_family_id = join.session_family_id.clone();
            outcome.access_expires_at_ms = join.access_expires_at_ms;
            outcome.refresh_expires_at_ms = join.refresh_expires_at_ms;
            join.delivered = true;
            let _ = self.save(&joins);
        }
        Some(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store() -> (tempfile::TempDir, DeviceJoinStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = load_device_join_store(Some(dir.path()));
        (dir, store)
    }

    const KEY: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";

    #[test]
    fn join_creation_is_flood_gated() {
        // Phase 6: the pending cap alone let a stranger keep every
        // slot filled by re-creating as joins expire. Creation is
        // now windowed as well.
        let (_dir, store) = temp_store();
        let now = 20_000;
        for i in 0..JOIN_CREATE_MAX {
            store
                .create(KEY, "tv", &format!("TV {i}"), now)
                .expect("create within the window");
            // Answer each so the pending cap never binds: this
            // test is about the creation window, not the cap.
            let pending = store.pending(now);
            store.mark_denied(&pending[0].join_id).expect("deny");
        }
        let refused = store.create(KEY, "tv", "One too many", now);
        assert!(refused.is_err(), "the window refuses the flood");
        assert!(
            store
                .create(KEY, "tv", "Later TV", now + JOIN_CREATE_WINDOW_SECONDS + 1)
                .is_ok(),
            "the window opens again"
        );
    }

    #[test]
    fn join_lifecycle_and_single_delivery() {
        let (_dir, store) = temp_store();
        let now = 10_000;
        let created = store.create(KEY, "tv", "Lounge TV", now).expect("create");
        assert_eq!(created.user_code.len(), 8);
        assert!(
            created
                .user_code
                .chars()
                .all(|c| CODE_ALPHABET.contains(&(c as u8)))
        );
        let pending = store.pending(now);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].class, "tv");
        let outcome = store
            .poll(&created.join_id, &created.poll_secret, now)
            .expect("poll");
        assert_eq!(outcome.status, "pending");
        store
            .mark_approved(
                &created.join_id,
                "dame",
                "dev-abc",
                "acc",
                "ref",
                "fam",
                1,
                2,
            )
            .expect("approve");
        let outcome = store
            .poll(&created.join_id, &created.poll_secret, now)
            .expect("poll approved");
        assert_eq!(outcome.status, "approved");
        assert_eq!(outcome.access_token.as_deref(), Some("acc"));
        // Exactly once: the second poll carries no session.
        let outcome = store
            .poll(&created.join_id, &created.poll_secret, now)
            .expect("poll again");
        assert_eq!(outcome.status, "approved");
        assert!(outcome.access_token.is_none());
        // A wrong secret reads as no join at all.
        assert!(store.poll(&created.join_id, "wrong", now).is_none());
    }

    #[test]
    fn joins_expire_after_ten_minutes() {
        let (_dir, store) = temp_store();
        let now = 10_000;
        let created = store.create(KEY, "phone", "Phone", now).expect("create");
        assert!(store.find_by_code(&created.user_code, now).is_some());
        let later = now + JOIN_TTL_SECONDS + 1;
        assert!(store.find_by_code(&created.user_code, later).is_none());
        let outcome = store
            .poll(&created.join_id, &created.poll_secret, later)
            .expect("poll");
        assert_eq!(outcome.status, "expired");
        assert!(store.pending(later).is_empty());
    }

    #[test]
    fn failed_grants_kill_the_join_at_the_cap() {
        let (_dir, store) = temp_store();
        let now = 10_000;
        let created = store.create(KEY, "phone", "Phone", now).expect("create");
        for _ in 0..JOIN_MAX_ATTEMPTS {
            store.record_attempt(&created.join_id).expect("attempt");
        }
        assert!(store.find_by_code(&created.user_code, now).is_none());
        let outcome = store
            .poll(&created.join_id, &created.poll_secret, now)
            .expect("poll");
        assert_eq!(outcome.status, "denied");
    }
}
