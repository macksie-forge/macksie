//! Passwords (in Vault, the Strongroom): the password manager (founder 2026-12-18: "build the safest most
//! intuitive self hosted password manager ever"). Design: docs/PASSWORDS.md.
//!
//! Zero knowledge. The house never sees a master password, a vault key or
//! a single secret. The device:
//!
//! 1. stretches the master password with Argon2id (salt and cost kept
//!    here, chosen by the device) into a master key, and splits it (HKDF)
//!    into a *wrapping key* that never leaves the device and an
//!    *unlock proof* it sends here;
//! 2. makes one random vault key, and stores it here twice, wrapped: once
//!    by the master's wrapping key and once by a printed recovery key;
//! 3. seals every item with the vault key (AES-256-GCM, fresh nonce) and
//!    stores only the sealed blob.
//!
//! The house keeps SHA-256(unlock proof) and compares in constant time.
//! A correct proof buys a 15-minute unlock token held only in memory.
//! Five wrong proofs in 15 minutes lock the vault for 15 minutes. Losing
//! both the master password and the recovery key loses the vault: nobody,
//! not even the house's owner, can open it. That is the point.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::Write as _,
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::Mutex,
};

pub const UNLOCK_SECONDS: u64 = 15 * 60;
pub const WRONG_LIMIT: usize = 5;
pub const WRONG_WINDOW: u64 = 15 * 60;
pub const MAX_ITEMS: usize = 5000;
pub const MAX_BLOB: usize = 64 * 1024;
const MAX_WRAPPED: usize = 512;

/// The device's chosen Argon2id cost, kept so every device derives the
/// same key. The house refuses costs too weak to matter.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Kdf {
    pub algorithm: String,
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
    pub salt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    /// The sealed item, base64 of nonce || ciphertext, opaque here.
    pub blob: String,
    pub updated_at_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Safe {
    kdf: Kdf,
    /// SHA-256 of the device's unlock proof, hex.
    proof_hash: String,
    /// The vault key wrapped by the master's wrapping key (base64).
    wrapped_by_master: String,
    /// The vault key wrapped by the recovery key (base64).
    wrapped_by_recovery: String,
    /// SHA-256 of the recovery proof, hex (so the recovery key can unlock too).
    recovery_hash: String,
    #[serde(default)]
    items: Vec<Item>,
    created_at_unix: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct Data {
    #[serde(default)]
    safes: BTreeMap<String, Safe>,
}

/// What a device sends to set a vault up (or to change the master).
#[derive(Debug, Clone, Deserialize)]
pub struct Setup {
    pub kdf: Kdf,
    pub proof: String,
    pub wrapped_by_master: String,
    pub wrapped_by_recovery: String,
    pub recovery_proof: String,
}

pub struct PasswordStore {
    path: Option<PathBuf>,
    data: Mutex<Data>,
    /// token -> (member, expires)
    unlocked: Mutex<HashMap<String, (String, u64)>>,
    /// member -> times of wrong proofs
    wrong: Mutex<HashMap<String, Vec<u64>>>,
}

fn hash_hex(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn token() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("randomness for vault tokens");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn norm(who: &str) -> String {
    who.trim().to_lowercase()
}

fn check_setup(s: &Setup) -> Result<(), String> {
    let k = &s.kdf;
    if k.algorithm != "argon2id" {
        return Err("The vault uses Argon2id.".to_string());
    }
    if k.memory_kib < 19 * 1024 || k.iterations < 2 || k.parallelism < 1 || k.parallelism > 16 {
        return Err("That key stretching is too weak for a vault.".to_string());
    }
    if k.memory_kib > 1024 * 1024 || k.iterations > 20 {
        return Err("That key stretching is too heavy for a phone to open.".to_string());
    }
    if k.salt.len() < 16 || k.salt.len() > 128 {
        return Err("The vault needs a proper salt.".to_string());
    }
    for (name, v) in [("proof", &s.proof), ("recovery proof", &s.recovery_proof)] {
        if v.len() < 32 || v.len() > 256 {
            return Err(format!("The {name} is not the right size."));
        }
    }
    for v in [&s.wrapped_by_master, &s.wrapped_by_recovery] {
        if v.is_empty() || v.len() > MAX_WRAPPED {
            return Err("The wrapped vault key is not the right size.".to_string());
        }
    }
    Ok(())
}

impl PasswordStore {
    pub fn load(path: Option<PathBuf>) -> Self {
        let data = path
            .as_ref()
            .and_then(|p| crate::state_seal::read(p).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            data: Mutex::new(data),
            unlocked: Mutex::new(HashMap::new()),
            wrong: Mutex::new(HashMap::new()),
        }
    }

    fn save(&self, data: &Data) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let bytes = serde_json::to_vec(data).map_err(|e| e.to_string())?;
        let bytes = crate::state_seal::seal_for(path, &bytes)?; // sealed at rest (state_seal)
        let temp = path.with_extension("json.tmp");
        let mut file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|e| format!("Could not save the vault: {e}"))?;
        file.write_all(&bytes)
            .map_err(|e| format!("Could not save the vault: {e}"))?;
        file.sync_all().ok();
        fs::rename(&temp, path).map_err(|e| format!("Could not save the vault: {e}"))
    }

    /// What a device needs before unlocking: whether a vault exists and
    /// its key stretching. Never anything secret.
    pub fn status(&self, who: &str) -> Option<Kdf> {
        let data = self.data.lock().expect("vault lock");
        data.safes.get(&norm(who)).map(|s| s.kdf.clone())
    }

    pub fn create(&self, who: &str, setup: &Setup, now: u64) -> Result<(), String> {
        check_setup(setup)?;
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The vault is busy.".to_string())?;
        let who = norm(who);
        if data.safes.contains_key(&who) {
            return Err(
                "You already have a vault. Unlock it, or change its master password from inside."
                    .to_string(),
            );
        }
        data.safes.insert(
            who,
            Safe {
                kdf: setup.kdf.clone(),
                proof_hash: hash_hex(&setup.proof),
                wrapped_by_master: setup.wrapped_by_master.clone(),
                wrapped_by_recovery: setup.wrapped_by_recovery.clone(),
                recovery_hash: hash_hex(&setup.recovery_proof),
                items: Vec::new(),
                created_at_unix: now,
            },
        );
        self.save(&data)
    }

    fn locked_out(&self, who: &str, now: u64) -> bool {
        let mut wrong = self.wrong.lock().expect("vault wrong lock");
        let times = wrong.entry(who.to_string()).or_default();
        times.retain(|t| now.saturating_sub(*t) < WRONG_WINDOW);
        times.len() >= WRONG_LIMIT
    }

    fn note_wrong(&self, who: &str, now: u64) {
        let mut wrong = self.wrong.lock().expect("vault wrong lock");
        wrong.entry(who.to_string()).or_default().push(now);
    }

    /// Unlock with the master's proof (or, with `recovery`, the recovery
    /// key's proof). Returns the unlock token and the wrapped vault key
    /// the device can open.
    pub fn unlock(
        &self,
        who: &str,
        proof: &str,
        recovery: bool,
        now: u64,
    ) -> Result<(String, String), String> {
        let who = norm(who);
        if self.locked_out(&who, now) {
            return Err("Too many wrong tries. The vault is locked for 15 minutes.".to_string());
        }
        let data = self
            .data
            .lock()
            .map_err(|_| "The vault is busy.".to_string())?;
        let safe = data
            .safes
            .get(&who)
            .ok_or("You have no vault yet.".to_string())?;
        let (expected, wrapped) = if recovery {
            (&safe.recovery_hash, &safe.wrapped_by_recovery)
        } else {
            (&safe.proof_hash, &safe.wrapped_by_master)
        };
        if !same(&hash_hex(proof), expected) {
            drop(data);
            self.note_wrong(&who, now);
            return Err("That is not the right password.".to_string());
        }
        let wrapped = wrapped.clone();
        drop(data);
        self.wrong.lock().expect("vault wrong lock").remove(&who);
        let t = token();
        let mut unlocked = self.unlocked.lock().expect("vault unlock lock");
        unlocked.retain(|_, (_, until)| *until > now);
        unlocked.insert(t.clone(), (who, now + UNLOCK_SECONDS));
        Ok((t, wrapped))
    }

    /// The member an unlock token belongs to, while it lasts. The token
    /// must also match the session's member, so a stolen token alone is
    /// not enough.
    pub fn check(&self, who: &str, token: &str, now: u64) -> Result<String, String> {
        let unlocked = self.unlocked.lock().expect("vault unlock lock");
        match unlocked.get(token) {
            Some((member, until)) if *until > now && *member == norm(who) => Ok(member.clone()),
            _ => Err("The vault is locked. Unlock it again.".to_string()),
        }
    }

    pub fn lock(&self, token: &str) {
        self.unlocked
            .lock()
            .expect("vault unlock lock")
            .remove(token);
    }

    pub fn items(&self, member: &str) -> Vec<Item> {
        let data = self.data.lock().expect("vault lock");
        data.safes
            .get(member)
            .map(|s| s.items.clone())
            .unwrap_or_default()
    }

    pub fn put(&self, member: &str, id: &str, blob: &str, now: u64) -> Result<Item, String> {
        if blob.is_empty() || blob.len() > MAX_BLOB {
            return Err("That item is too large for the vault.".to_string());
        }
        if id.is_empty()
            || id.len() > 64
            || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err("That is not a vault item name.".to_string());
        }
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The vault is busy.".to_string())?;
        let safe = data
            .safes
            .get_mut(member)
            .ok_or("You have no vault yet.".to_string())?;
        let item = Item {
            id: id.to_string(),
            blob: blob.to_string(),
            updated_at_unix: now,
        };
        if let Some(held) = safe.items.iter_mut().find(|i| i.id == id) {
            *held = item.clone();
        } else {
            if safe.items.len() >= MAX_ITEMS {
                return Err(format!("A vault holds up to {MAX_ITEMS} items."));
            }
            safe.items.push(item.clone());
        }
        self.save(&data)?;
        Ok(item)
    }

    pub fn remove(&self, member: &str, id: &str) -> Result<(), String> {
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The vault is busy.".to_string())?;
        let safe = data
            .safes
            .get_mut(member)
            .ok_or("You have no vault yet.".to_string())?;
        safe.items.retain(|i| i.id != id);
        self.save(&data)
    }

    /// Change the master password (or set a new one after recovery): the
    /// device rewraps the same vault key, so every item stays as it is.
    /// Every other unlock of this member ends.
    pub fn rekey(&self, member: &str, setup: &Setup) -> Result<(), String> {
        check_setup(setup)?;
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The vault is busy.".to_string())?;
        let safe = data
            .safes
            .get_mut(member)
            .ok_or("You have no vault yet.".to_string())?;
        safe.kdf = setup.kdf.clone();
        safe.proof_hash = hash_hex(&setup.proof);
        safe.wrapped_by_master = setup.wrapped_by_master.clone();
        safe.wrapped_by_recovery = setup.wrapped_by_recovery.clone();
        safe.recovery_hash = hash_hex(&setup.recovery_proof);
        self.save(&data)?;
        drop(data);
        self.unlocked
            .lock()
            .expect("vault unlock lock")
            .retain(|_, (m, _)| m != member);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(proof: &str) -> Setup {
        Setup {
            kdf: Kdf {
                algorithm: "argon2id".into(),
                memory_kib: 64 * 1024,
                iterations: 3,
                parallelism: 1,
                salt: "a".repeat(24),
            },
            proof: proof.repeat(40),
            wrapped_by_master: "wrapped-master".into(),
            wrapped_by_recovery: "wrapped-recovery".into(),
            recovery_proof: "r".repeat(48),
        }
    }

    #[test]
    fn a_vault_unlocks_only_with_its_proof_and_locks_after_five_wrong() {
        let v = PasswordStore::load(None);
        assert!(v.status("ann").is_none());
        v.create("Ann", &setup("p"), 1).unwrap();
        assert!(
            v.create("ann", &setup("q"), 2).is_err(),
            "one vault per member"
        );
        assert_eq!(v.status("ann").unwrap().memory_kib, 64 * 1024);
        let (t, wrapped) = v.unlock("ann", &"p".repeat(40), false, 10).unwrap();
        assert_eq!(wrapped, "wrapped-master");
        assert_eq!(v.check("ann", &t, 11).unwrap(), "ann");
        assert!(
            v.check("bob", &t, 11).is_err(),
            "a token is bound to its member"
        );
        assert!(
            v.check("ann", &t, 10 + UNLOCK_SECONDS + 1).is_err(),
            "unlocks expire"
        );
        let (_, by_recovery) = v.unlock("ann", &"r".repeat(48), true, 12).unwrap();
        assert_eq!(by_recovery, "wrapped-recovery");
        for i in 0..WRONG_LIMIT as u64 {
            assert!(v.unlock("ann", &"x".repeat(40), false, 20 + i).is_err());
        }
        assert!(
            v.unlock("ann", &"p".repeat(40), false, 30)
                .unwrap_err()
                .contains("locked"),
            "five wrong tries lock even the right password out"
        );
        assert!(
            v.unlock("ann", &"p".repeat(40), false, 30 + WRONG_WINDOW)
                .is_ok()
        );
    }

    #[test]
    fn items_are_opaque_bounded_and_survive_a_rekey() {
        let v = PasswordStore::load(None);
        let mut weak = setup("p");
        weak.kdf.memory_kib = 1024;
        assert!(
            v.create("ann", &weak, 1).is_err(),
            "weak stretching refused"
        );
        v.create("ann", &setup("p"), 1).unwrap();
        v.put("ann", "item-1", "sealed-blob", 2).unwrap();
        v.put("ann", "item-1", "sealed-blob-2", 3).unwrap();
        assert!(v.put("ann", "../etc", "x", 3).is_err());
        assert!(v.put("ann", "big", &"x".repeat(MAX_BLOB + 1), 3).is_err());
        assert_eq!(v.items("ann").len(), 1);
        assert_eq!(v.items("ann")[0].blob, "sealed-blob-2");
        let (t, _) = v.unlock("ann", &"p".repeat(40), false, 4).unwrap();
        v.rekey("ann", &setup("n")).unwrap();
        assert!(v.check("ann", &t, 5).is_err(), "a rekey ends old unlocks");
        assert!(v.unlock("ann", &"p".repeat(40), false, 6).is_err());
        assert!(v.unlock("ann", &"n".repeat(40), false, 7).is_ok());
        assert_eq!(v.items("ann").len(), 1, "items stay through a rekey");
        v.remove("ann", "item-1").unwrap();
        assert!(v.items("ann").is_empty());
    }
}
