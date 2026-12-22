//! The savable troll (no-login build, founder order 2026-12-12):
//! the app works with no login, and saving the account takes a name
//! and a password and nothing else.
//!
//! The one data rule that keeps a save from losing anything: an
//! account's `name` is its permanent key, and every store files a
//! member's things under it. A troll's key is `troll:<mask>`.
//! Saving never renames a row; it adds `saved_name`, the name the
//! person signs in with and sees. Nothing moves, so nothing can be
//! left behind, and the mask stays the face of anything shown
//! under the key (the registration plan's masked default).

use super::*;

/// New trolls one Core will make in a rolling day. The road is only
/// open to the machine itself (see `routes::accounts`), so this is
/// the per-source cap of the registration plan (5.1).
pub const MAX_NEW_TROLLS_PER_DAY: usize = 9;

/// Unsaved trolls one Core will hold at once.
pub const MAX_UNSAVED_TROLLS: usize = 99;

/// Standing entry challenges kept at once; the oldest fall first.
const MAX_TROLL_CHALLENGES: usize = 32;

const DAY_SECONDS: u64 = 24 * 60 * 60;

const MASKS: [&str; 16] = [
    "bramble", "ember", "pebble", "thistle", "moth", "acorn", "fern", "lantern", "newt", "quill",
    "rook", "sorrel", "tansy", "willow", "yarrow", "burdock",
];

/// Names nobody may take by saving: the founders' seats and the
/// house's own words. Seats arrive by pass, never by a save.
const RESERVED_NAMES: &[&str] = &[
    "knight", "dame", "maxwell", "macksie", "muse", "admin", "founder", "keeper", "system",
    "troll", "klaus",
];

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct TrollChallenge {
    pubkey_hash: String,
    nonce_hash: String,
    expires_at: u64,
}

impl AccountsData {
    /// The permanent key behind a spoken name: an account's own
    /// key, or the key of the account saved under that name.
    pub(super) fn key_for(&self, name: &str) -> String {
        if self.account(name).is_some() {
            return name.to_string();
        }
        self.accounts
            .iter()
            .find(|account| account.saved_name.as_deref() == Some(name))
            .map(|account| account.name.clone())
            .unwrap_or_else(|| name.to_string())
    }

    /// Whether a name is spoken for, as a key or as a saved name.
    pub(super) fn name_taken(&self, name: &str) -> bool {
        self.accounts
            .iter()
            .any(|account| account.name == name || account.saved_name.as_deref() == Some(name))
    }
}

fn check_saved_name(name: &str) -> AccountsResult<()> {
    let length = name.chars().count();
    if !(2..=24).contains(&length)
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(AccountsError::Policy(
            "A name is 2 to 24 letters or numbers, with no spaces.".to_string(),
        ));
    }
    if RESERVED_NAMES.contains(&name) {
        return Err(AccountsError::Policy(
            "That name is spoken for. Choose another.".to_string(),
        ));
    }
    Ok(())
}

impl AccountsStore {
    /// Step 1 of walking in as a troll: a nonce for this device
    /// key to sign. Nothing about any account is told.
    pub fn troll_challenge(&self, device_pubkey: &str, now: u64) -> AccountsResult<String> {
        let pubkey = device_pubkey.trim();
        if decode_b64_lenient(pubkey).is_none_or(|bytes| bytes.len() < 32 || bytes.len() > 256) {
            return Err(AccountsError::Policy(
                "That device key does not read true.".to_string(),
            ));
        }
        let nonce = random_token().map_err(AccountsError::from)?;
        let nonce_bytes = decode_b64_lenient(&nonce).ok_or(AccountsError::Internal(
            "nonce did not round-trip".to_string(),
        ))?;
        let pubkey_hash = sha256_hex(pubkey.as_bytes());
        let mut data = self.inner.lock().expect("accounts store lock");
        data.troll_challenges
            .retain(|c| c.expires_at > now && c.pubkey_hash != pubkey_hash);
        data.troll_challenges.push(TrollChallenge {
            pubkey_hash,
            nonce_hash: sha256_hex(&nonce_bytes),
            expires_at: now.saturating_add(CHALLENGE_TTL_SECONDS),
        });
        let excess = data
            .troll_challenges
            .len()
            .saturating_sub(MAX_TROLL_CHALLENGES);
        data.troll_challenges.drain(..excess);
        self.save(&data).map_err(AccountsError::from)?;
        Ok(nonce)
    }

    /// Step 2: the signed nonce becomes a session. One troll per
    /// device key: the same key walks back into the same troll,
    /// even if a member has since signed in on this computer, so
    /// what the troll made is never stranded. A key whose only
    /// account is a saved one or a member is refused, because
    /// after a save the password is the way in.
    pub fn troll_enter(
        &self,
        device_pubkey: &str,
        nonce: &str,
        signature: &str,
        now: u64,
    ) -> AccountsResult<IssuedSession> {
        let pubkey = device_pubkey.trim().to_string();
        let pubkey_hash = sha256_hex(pubkey.as_bytes());
        let nonce_bytes = decode_b64_lenient(nonce).ok_or(AccountsError::Rejected)?;
        let signature = decode_b64_lenient(signature).ok_or(AccountsError::Rejected)?;
        let nonce_hash = sha256_hex(&nonce_bytes);
        let mut data = self.inner.lock().expect("accounts store lock");
        let standing = data.troll_challenges.iter().position(|c| {
            c.pubkey_hash == pubkey_hash && c.nonce_hash == nonce_hash && c.expires_at > now
        });
        let Some(position) = standing else {
            return Err(AccountsError::Rejected);
        };
        // Spent whatever happens next.
        data.troll_challenges.remove(position);
        if !verify_device_signature(&pubkey, &nonce_bytes, &signature) {
            return Err(AccountsError::Rejected);
        }

        let device_id = device_id_for_key(&pubkey);
        let holds_key = |account: &Account| {
            all_devices(account)
                .iter()
                .any(|device| device.key == pubkey)
        };
        let troll = data
            .accounts
            .iter()
            .find(|account| account.troll && holds_key(account))
            .map(|account| (account.name.clone(), account.banned.is_some()));
        let name = match troll {
            Some((_, true)) => return Err(AccountsError::Rejected),
            Some((name, false)) => name,
            None => {
                if data.accounts.iter().any(holds_key) {
                    return Err(AccountsError::Forbidden(
                        "This computer already has a saved account. Sign in with your name and password."
                            .to_string(),
                    ));
                }
                Self::make_troll(&mut data, &pubkey, now)?
            }
        };
        let session = issue_session(&mut data, &name, None, Some(&device_id), now)?;
        data.prune(now);
        self.save(&data).map_err(AccountsError::from)?;
        Ok(session)
    }

    fn make_troll(data: &mut AccountsData, pubkey: &str, now: u64) -> AccountsResult<String> {
        let made_today: Vec<u64> = data
            .accounts
            .iter()
            .filter(|a| a.unseated && a.created_at.saturating_add(DAY_SECONDS) > now)
            .map(|a| a.created_at)
            .collect();
        if made_today.len() >= MAX_NEW_TROLLS_PER_DAY {
            let oldest = made_today.iter().copied().min().unwrap_or(now);
            return Err(AccountsError::Throttled {
                retry_after_seconds: oldest.saturating_add(DAY_SECONDS).saturating_sub(now),
            });
        }
        if data.accounts.iter().filter(|a| a.troll).count() >= MAX_UNSAVED_TROLLS {
            return Err(AccountsError::Forbidden(
                "This computer holds as many trolls as it can. Sign in to an account instead."
                    .to_string(),
            ));
        }
        let name = loop {
            let mut bytes = [0_u8; 4];
            fill(&mut bytes).map_err(|error| {
                AccountsError::Internal(format!("Could not draw randomness: {error}"))
            })?;
            let mask = MASKS[usize::from(bytes[0]) % MASKS.len()];
            let candidate = format!(
                "troll:{mask}-{:02x}{:02x}{:02x}",
                bytes[1], bytes[2], bytes[3]
            );
            if !data.name_taken(&candidate) {
                break candidate;
            }
        };
        let mut account = Account::blank(&name, now);
        account.state = AccountState::Active;
        account.troll = true;
        account.unseated = true;
        account.device_pubkey = Some(pubkey.to_string());
        account.devices = vec![DeviceRecord {
            id: device_id_for_key(pubkey),
            key: pubkey.to_string(),
            class: DeviceClass::Other,
            name: "First device".to_string(),
            added_at: now,
            added_by: "troll".to_string(),
            last_seen_at: now,
            revoked: false,
        }];
        data.accounts.push(account);
        data.audit(now, "troll.made", &name, "self", "troll account");
        Ok(name)
    }

    /// Save the troll: a name and a password, nothing else. The
    /// account key, and so everything filed under it, is unchanged.
    pub fn save_troll(
        &self,
        key: &str,
        new_name: &str,
        password: &str,
        now: u64,
    ) -> AccountsResult<String> {
        let new_name = normalize_name(new_name);
        check_saved_name(&new_name)?;
        check_password_policy(password, &new_name).map_err(AccountsError::Policy)?;
        let password_hash = hash_password(password).map_err(AccountsError::from)?;
        let mut data = self.inner.lock().expect("accounts store lock");
        if !data.account(key).is_some_and(|account| account.troll) {
            return Err(AccountsError::Policy(
                "This account is already saved.".to_string(),
            ));
        }
        if data.name_taken(&new_name) {
            return Err(AccountsError::Policy(format!(
                "The name '{new_name}' is already spoken for."
            )));
        }
        let account = data.account_mut(key).ok_or(AccountsError::Rejected)?;
        account.saved_name = Some(new_name.clone());
        account.password_hash = Some(password_hash);
        account.troll = false;
        data.audit(now, "troll.saved", key, "self", "name and password set");
        self.save(&data).map_err(AccountsError::from)?;
        Ok(new_name)
    }

    /// The name a person sees for an account key.
    pub fn display_name(&self, key: &str) -> String {
        let data = self.inner.lock().expect("accounts store lock");
        data.account(key)
            .and_then(|account| account.saved_name.clone())
            .unwrap_or_else(|| key.to_string())
    }

    /// Whether the account is a troll that has not been saved.
    pub fn is_unsaved_troll(&self, key: &str) -> bool {
        let data = self.inner.lock().expect("accounts store lock");
        data.account(key).is_some_and(|account| account.troll)
    }
}

#[cfg(test)]
#[path = "troll_tests.rs"]
mod tests;
