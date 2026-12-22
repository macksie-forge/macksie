//! The pass (no-login build, piece 2): the activation credential as
//! a file or link the app opens, so nobody types a long secret.
//!
//! A pass carries the same 32-byte secret the activation code
//! always was, and is redeemed through the same road
//! (`begin_activation`), so single use, expiry and the per-name
//! throttle are the ones already proven. Email may carry a pass,
//! but the file is the credential: nothing here lets an address or
//! an inbox open anything on its own.
//!
//! The short `XXXX-XXXX` code is the fallback for handing a seat
//! over by voice. It exists only when the giver asks for one.

use super::*;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

pub const PERSONA_PASS_TTL_SECONDS: u64 = 24 * 60 * 60;
pub const SHORT_CODE_TTL_SECONDS: u64 = 24 * 60 * 60;
/// Wrong tries that kill a short code. The pass file stays good.
pub const SHORT_CODE_MAX_TRIES: u32 = 5;
/// The device-join code's alphabet: no 0/O, 1/I/L.
const SHORT_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const SHORT_LENGTH: usize = 8;

/// What goes in the `.macksie-pass` file. Holds the secret, so it
/// is never logged and never derives `Debug`.
#[derive(Clone, Serialize)]
pub struct Pass {
    pub v: u32,
    /// `member`, or `persona` for a founding seat.
    pub kind: String,
    /// Public: safe to list and to log.
    pub pass_id: String,
    /// The door this seat lives behind, when one is configured.
    pub node: String,
    pub seat: String,
    pub secret: String,
    pub issued: u64,
    pub expires: u64,
    pub issuer: String,
}

impl Pass {
    /// The same bytes as a link. The secret rides in the fragment,
    /// which a browser never sends to a server.
    pub fn link(&self) -> String {
        let body = serde_json::to_vec(self).unwrap_or_default();
        format!("macksie://pass#{}", URL_SAFE_NO_PAD.encode(body))
    }
}

/// One row of the giver's list. No secret, no hash.
#[derive(Clone, Debug, Serialize)]
pub struct PassRow {
    pub pass_id: String,
    pub seat: String,
    /// `waiting`, `opened`, `used` or `expired`.
    pub status: &'static str,
    pub expires: u64,
}

fn new_pass_id() -> AppResult<String> {
    Ok(format!(
        "ps_{}",
        &sha256_hex(random_token()?.as_bytes())[..12]
    ))
}

impl ActivationCode {
    pub(super) fn new(
        account: &str,
        secret: &str,
        now: u64,
        ttl: u64,
    ) -> AppResult<ActivationCode> {
        Ok(ActivationCode {
            account: account.to_string(),
            code_hash: sha256_hex(secret.as_bytes()),
            issued_at: now,
            expires_at: now.saturating_add(ttl),
            consumed_at: None,
            pass_id: new_pass_id()?,
            short_hash: None,
            short_expires_at: 0,
            short_tries: 0,
        })
    }
}

/// A typed short code, forgiven its case, hyphen and spaces.
/// `None` for anything that is not one, long codes included.
pub(super) fn short_form(typed: &str) -> Option<String> {
    let folded: String = typed
        .chars()
        .filter(|c| *c != '-' && !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    (folded.len() == SHORT_LENGTH && folded.bytes().all(|b| SHORT_ALPHABET.contains(&b)))
        .then_some(folded)
}

/// The giver of a seat may act on its pass; so may the founder's
/// own hand on this machine (`caller` is `None`).
fn may_manage(account: &Account, caller: Option<&str>) -> bool {
    caller.is_none_or(|caller| account.invited_by.as_deref() == Some(caller))
}

impl AccountsData {
    fn pass_seat(&self, pass_id: &str, caller: Option<&str>) -> AccountsResult<String> {
        self.codes
            .iter()
            .find(|code| !code.pass_id.is_empty() && code.pass_id == pass_id)
            .and_then(|code| self.account(&code.account))
            .filter(|account| may_manage(account, caller))
            .map(|account| account.name.clone())
            .ok_or_else(|| AccountsError::Policy("There is no such pass.".to_string()))
    }

    /// A seat that has been entered is a live account: no pass for
    /// it can be made, remade or taken back.
    fn waiting_seat(&self, seat: &str) -> AccountsResult<&Account> {
        let account = self
            .account(seat)
            .ok_or_else(|| AccountsError::Policy(format!("No account named '{seat}'.")))?;
        if account.state != AccountState::Pending {
            return Err(AccountsError::Policy(
                "That seat has already been taken up. A pass cannot open it again.".to_string(),
            ));
        }
        Ok(account)
    }

    /// Kills every unfinished way into a seat: the code, its short
    /// form, and a ticket already drawn from it.
    fn close_ways_in(&mut self, seat: &str) {
        self.codes
            .retain(|code| code.account != seat || code.consumed_at.is_some());
        self.tickets
            .retain(|ticket| ticket.account != seat || ticket.consumed_at.is_some());
    }
}

impl AccountsStore {
    /// The pass for a secret just issued (by the invite or the
    /// family road), ready to put in a file.
    pub fn pass_for(&self, seat: &str, secret: &str, node: &str) -> Option<Pass> {
        let seat = normalize_name(seat);
        let hash = sha256_hex(secret.as_bytes());
        let data = self.inner.lock().expect("accounts store lock");
        let account = data.account(&seat)?;
        let code = data
            .codes
            .iter()
            .find(|code| code.account == seat && code.code_hash == hash)?;
        Some(Pass {
            v: 1,
            kind: if account.founding {
                "persona"
            } else {
                "member"
            }
            .to_string(),
            pass_id: code.pass_id.clone(),
            node: node.to_string(),
            seat: seat.clone(),
            secret: secret.to_string(),
            issued: code.issued_at,
            expires: code.expires_at,
            issuer: account
                .invited_by
                .as_deref()
                .map(|inviter| {
                    data.account(inviter)
                        .and_then(|inviter| inviter.saved_name.clone())
                        .unwrap_or_else(|| inviter.to_string())
                })
                .unwrap_or_else(|| "founder".to_string()),
        })
    }

    /// A fresh pass for a seat still waiting, replacing any earlier
    /// one. Also how a lost pass is sent again: the old file dies
    /// and no second invite is spent.
    pub fn issue_pass(
        &self,
        seat: &str,
        caller: Option<&str>,
        node: &str,
        now: u64,
    ) -> AccountsResult<Pass> {
        let seat = normalize_name(seat);
        let secret = random_token().map_err(AccountsError::from)?;
        {
            let mut data = self.inner.lock().expect("accounts store lock");
            let account = data.waiting_seat(&seat)?;
            if !may_manage(account, caller) {
                return Err(AccountsError::Policy(
                    "That seat is not yours to give.".to_string(),
                ));
            }
            let ttl = if account.founding {
                PERSONA_PASS_TTL_SECONDS
            } else {
                CODE_TTL_SECONDS
            };
            data.close_ways_in(&seat);
            data.codes
                .push(ActivationCode::new(&seat, &secret, now, ttl).map_err(AccountsError::from)?);
            data.audit(
                now,
                "pass.issued",
                &seat,
                caller.unwrap_or("founder"),
                "issued",
            );
            self.save(&data).map_err(AccountsError::from)?;
        }
        self.pass_for(&seat, &secret, node)
            .ok_or_else(|| AccountsError::Internal("the pass did not stand".to_string()))
    }

    /// Send again, by the pass in the giver's list.
    pub fn reissue_pass(
        &self,
        pass_id: &str,
        caller: Option<&str>,
        node: &str,
        now: u64,
    ) -> AccountsResult<Pass> {
        let seat = {
            let data = self.inner.lock().expect("accounts store lock");
            data.pass_seat(pass_id, caller)?
        };
        self.issue_pass(&seat, caller, node, now)
    }

    /// Take a pass back. A seat that only an invite made is removed
    /// with it, freeing the name and the invite; a founder-seeded or
    /// family seat stays, with no way in until a new pass.
    pub fn revoke_pass(&self, pass_id: &str, caller: Option<&str>, now: u64) -> AccountsResult<()> {
        let mut data = self.inner.lock().expect("accounts store lock");
        let seat = data.pass_seat(pass_id, caller)?;
        let account = data.waiting_seat(&seat)?;
        let only_an_invite = account.invited_by.is_some()
            && !account.founding
            && !account.family
            && account.devices.is_empty()
            && account.device_pubkey.is_none();
        data.close_ways_in(&seat);
        if only_an_invite {
            data.accounts.retain(|account| account.name != seat);
            data.codes.retain(|code| code.account != seat);
        }
        data.audit(
            now,
            "pass.taken_back",
            &seat,
            caller.unwrap_or("founder"),
            pass_id,
        );
        self.save(&data).map_err(AccountsError::from)?;
        Ok(())
    }

    /// The newest pass of each seat the caller gave (all of them
    /// for the founder).
    pub fn passes(&self, caller: Option<&str>, now: u64) -> Vec<PassRow> {
        let data = self.inner.lock().expect("accounts store lock");
        data.accounts
            .iter()
            .filter(|account| may_manage(account, caller))
            .filter_map(|account| {
                let code = data
                    .codes
                    .iter()
                    .rev()
                    .find(|code| code.account == account.name && !code.pass_id.is_empty())?;
                let ticket_live = data.tickets.iter().any(|ticket| {
                    ticket.account == account.name
                        && ticket.consumed_at.is_none()
                        && ticket.expires_at > now
                });
                let status = if account.state == AccountState::Active {
                    "used"
                } else if code.consumed_at.is_some() {
                    if ticket_live { "opened" } else { "expired" }
                } else if code.expires_at > now {
                    "waiting"
                } else {
                    "expired"
                };
                Some(PassRow {
                    pass_id: code.pass_id.clone(),
                    seat: account.name.clone(),
                    status,
                    expires: code.expires_at,
                })
            })
            .collect()
    }

    /// Add a short code to a waiting pass and answer it once, as
    /// `XXXX-XXXX`. Opening either one spends both.
    pub fn add_short_code(
        &self,
        pass_id: &str,
        caller: Option<&str>,
        now: u64,
    ) -> AccountsResult<String> {
        let mut bytes = [0_u8; SHORT_LENGTH];
        fill(&mut bytes).map_err(|error| {
            AccountsError::Internal(format!("Could not draw randomness: {error}"))
        })?;
        let short: String = bytes
            .iter()
            .map(|b| char::from(SHORT_ALPHABET[usize::from(*b) % SHORT_ALPHABET.len()]))
            .collect();
        let mut data = self.inner.lock().expect("accounts store lock");
        let seat = data.pass_seat(pass_id, caller)?;
        data.waiting_seat(&seat)?;
        let code = data
            .codes
            .iter_mut()
            .find(|code| {
                code.pass_id == pass_id && code.consumed_at.is_none() && code.expires_at > now
            })
            .ok_or_else(|| {
                AccountsError::Policy(
                    "That pass is spent or out of date. Send it again.".to_string(),
                )
            })?;
        code.short_hash = Some(sha256_hex(short.as_bytes()));
        code.short_expires_at = now
            .saturating_add(SHORT_CODE_TTL_SECONDS)
            .min(code.expires_at);
        code.short_tries = 0;
        data.audit(
            now,
            "pass.short_code",
            &seat,
            caller.unwrap_or("founder"),
            pass_id,
        );
        self.save(&data).map_err(AccountsError::from)?;
        Ok(format!("{}-{}", &short[..4], &short[4..]))
    }
}

#[cfg(test)]
#[path = "pass_tests.rs"]
mod tests;
