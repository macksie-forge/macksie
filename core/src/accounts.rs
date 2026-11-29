//! App accounts: activation, passwords, and sessions (RESEARCH-REFRESH §4).
//!
//! This is the server half of the phone app's door. The model, from the
//! brief:
//!
//! - The founder seeds an account (`macksie-core accounts seed <name>`).
//!   There is no public signup; the account exists before its owner ever
//!   touches it, in the `Pending` state.
//! - The founder hands the owner a **single-use activation code** (32
//!   CSPRNG bytes, stored only as its SHA-256, 72 h expiry). The code
//!   redeems only at activation: presenting it burns it and mints a
//!   short-lived activation ticket; completing with that ticket sets the
//!   first real password (Argon2id, ≥12 chars + blocklist), records the
//!   backup email, registers the device's EC public key, and marks the
//!   account active. The code never works as a login password, and it
//!   never yields a session on its own — the session issued at the end of
//!   activation belongs to the password set in that same step, exactly as
//!   if the owner had immediately logged in with it.
//! - The **tongue** (PLAN.md §5): the first question of the entry
//!   ritual — "How do you speak?" — asked in the antechamber before
//!   the three gifts. One of the seven codes in [`TONGUES`] (six real
//!   languages + Selwa, the invented one), set by the member on their
//!   own account while entering; `None` until they answer. It rides
//!   the account record and is reported by `GET /api/v1/accounts/me`.
//! - Sessions are opaque server-side tokens, not JWTs: a 15-minute access
//!   token and a refresh token in a family with a 30-day absolute / 7-day
//!   idle life. Only SHA-256 hashes are stored. Every refresh burns the
//!   presented token and issues a successor in the same family; presenting
//!   a burned token is treated as theft and revokes the whole family.
//! - Refresh is sender-constrained to the device key registered at
//!   activation: the server issues a nonce and the device must sign it
//!   (ECDSA P-256 over SHA-256) before the exchange is honored, so a
//!   copied refresh token is useless off-device.
//! - Failed credential attempts are throttled per account (the Klaus
//!   machinery of brief §2.3, in basic form): 5 failures start an
//!   exponential delay capped at 1 h, 10 lock the account for 1 h, 20
//!   disable it until the founder re-arms it (`accounts rearm <name>`).
//!
//! State lives in one JSON snapshot (`accounts.json`, mode 0600, atomic
//! replace) in the Core state directory — the same storage pattern as the
//! Kin ledger. An append-only audit trail rides inside the snapshot
//! (brief §4.3): event, account, actor, timestamp, outcome.

use crate::{error::AppResult, paths};
use argon2::{
    Algorithm, Argon2, Params, PasswordHash, PasswordHasher, PasswordVerifier, Version,
    password_hash::SaltString,
};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD},
};
use getrandom::fill;
use ring::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

pub const ACCOUNTS_FILE: &str = "accounts.json";

/// The bridge word's home: a mode-600 file beside `accounts.json`,
/// written only by the founder CLI (`accounts bridge-secret`, the
/// word on stdin) and read fresh at every claim verification — the
/// mail credentials pattern. The word itself never rests in the
/// snapshot, and it is never logged.
pub const BRIDGE_SECRET_FILE: &str = "bridge-secret";

/// The shortest bridge word the Core will accept. The word seals
/// every Granted Bridge claim; a short word would make the seal
/// guessable, and the whole point of the claim is that possession
/// of it cannot be forged.
const BRIDGE_WORD_MIN_CHARS: usize = 16;

const ACCESS_TTL_SECONDS: u64 = 15 * 60;
const REFRESH_ABSOLUTE_SECONDS: u64 = 30 * 24 * 60 * 60;
const REFRESH_IDLE_SECONDS: u64 = 7 * 24 * 60 * 60;
const CODE_TTL_SECONDS: u64 = 72 * 60 * 60;

/// How many members one member may invite, ever. Growth is slow
/// and between friends (PLAN.md): three invites per member is the
/// founder's figure (2026-11-28, superseding the original two).
/// Counted by the `invited_by` record; the founder's own CLI
/// seeding is not an invite and never counts. Founding accounts
/// (knight and dame) are not counted against this cap at all —
/// their giving has no number.
pub const MAX_MEMBER_INVITES: usize = 3;
const TICKET_TTL_SECONDS: u64 = 15 * 60;
const CHALLENGE_TTL_SECONDS: u64 = 120;
const TOKEN_BYTES: usize = 32;
const AUDIT_CAP: usize = 1_000;

// Klaus throttling (brief §2.3), basic form.
const FREE_FAILURES: u32 = 5;
const LOCK_FAILURES: u32 = 10;
const DISABLE_FAILURES: u32 = 20;
const LOCK_SECONDS: u64 = 60 * 60;
const MAX_DELAY_SECONDS: u64 = 60 * 60;

// Argon2id password hashing at the OWASP minimum parameters (brief §2.3).
const ARGON_MEMORY_KIB: u32 = 19_456;
const ARGON_ITERATIONS: u32 = 2;
const ARGON_PARALLELISM: u32 = 1;

const PASSWORD_MIN_CHARS: usize = 12;
const PASSWORD_MAX_CHARS: usize = 128;

/// The seven tongues of the kingdom (PLAN.md §5): six real languages
/// and Selwa, the invented one, always last. The codes are the wire
/// shape; the app holds each tongue's own name for itself.
pub const TONGUES: [&str; 7] = ["en", "es", "fr", "de", "pt", "ja", "selwa"];

/// Whether a code names one of the seven tongues.
pub fn is_tongue(code: &str) -> bool {
    TONGUES.contains(&code)
}

/// Words no password may be, however capitalized (brief §4.2: a bundled
/// common-password list plus the context words — the service name, the
/// gate word, the test world's account names). Mirrors the app's local
/// `PasswordPolicy` list; this server copy is the authoritative one.
const PASSWORD_BLOCKLIST: &[&str] = &[
    "password",
    "password123",
    "123456789012",
    "qwertyuiop12",
    "letmein12345",
    "macksie",
    "macksie.com",
    "klaus",
    "knight",
    "dame",
    "butterfly",
];

/// Why an accounts operation failed. `Rejected` is deliberately generic:
/// the caller must not learn which part of the credential was wrong.
#[derive(Debug)]
pub enum AccountsError {
    /// Unknown name, wrong secret, expired/burned token — one face for all.
    Rejected,
    /// Too many failures; wait this long before trying again.
    Throttled { retry_after_seconds: u64 },
    /// Disabled after repeated failures until the founder re-arms it.
    Disabled,
    /// The request itself is malformed (password policy, email shape,
    /// device key). Safe to show the owner verbatim: it leaks nothing
    /// about any other account.
    Policy(String),
    /// Server-side failure (storage, hashing). The message is for logs.
    Internal(String),
}

pub type AccountsResult<T> = Result<T, AccountsError>;

impl From<String> for AccountsError {
    fn from(message: String) -> Self {
        AccountsError::Internal(message)
    }
}

/// A freshly issued session, as the app consumes it. Token values are
/// plaintext exactly once — here, on their way to the owner; at rest the
/// store keeps only their SHA-256 hashes.
#[derive(Clone, Debug)]
/// What a successful invite hands back: the invitee's name as
/// recorded, the single-use activation code (plaintext, shown
/// exactly once), and when the code dies.
pub struct IssuedInvite {
    pub invitee: String,
    pub code: String,
    pub expires_at: u64,
}

pub struct IssuedSession {
    pub account_name: String,
    pub access_token: String,
    pub refresh_token: String,
    pub family_id: String,
    pub access_expires_at_ms: u64,
    pub refresh_expires_at_ms: u64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum AccountState {
    #[default]
    Pending,
    Active,
}

impl AccountState {
    fn label(self) -> &'static str {
        match self {
            AccountState::Pending => "pending",
            AccountState::Active => "active",
        }
    }
}

/// Per-account credential throttle (brief §2.3 in basic form).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct Throttle {
    failures: u32,
    next_allowed_at: u64,
    locked_until: u64,
    disabled: bool,
}

impl Throttle {
    /// The gate every credential attempt passes through first.
    fn check(&self, now: u64) -> AccountsResult<()> {
        if self.disabled {
            return Err(AccountsError::Disabled);
        }
        if now < self.locked_until {
            return Err(AccountsError::Throttled {
                retry_after_seconds: self.locked_until - now,
            });
        }
        if now < self.next_allowed_at {
            return Err(AccountsError::Throttled {
                retry_after_seconds: self.next_allowed_at - now,
            });
        }
        Ok(())
    }

    fn record_failure(&mut self, now: u64) {
        self.failures = self.failures.saturating_add(1);
        if self.failures >= DISABLE_FAILURES {
            self.disabled = true;
        } else if self.failures >= LOCK_FAILURES {
            self.locked_until = now.saturating_add(LOCK_SECONDS);
        } else if self.failures >= FREE_FAILURES {
            let exponent = self.failures - FREE_FAILURES;
            let delay = 1_u64
                .checked_shl(exponent)
                .unwrap_or(MAX_DELAY_SECONDS)
                .min(MAX_DELAY_SECONDS);
            self.next_allowed_at = now.saturating_add(delay);
        }
    }

    fn record_success(&mut self) {
        self.failures = 0;
        self.next_allowed_at = 0;
        self.locked_until = 0;
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Account {
    name: String,
    state: AccountState,
    /// Argon2id PHC string; `None` until activation sets the first one.
    password_hash: Option<String>,
    backup_email: Option<String>,
    /// Base64 X.509 SubjectPublicKeyInfo of the device EC key, as the app
    /// sent it at activation. Refresh signatures verify against this.
    device_pubkey: Option<String>,
    /// The member's answer to "How do you speak?" — one of [`TONGUES`],
    /// `None` until the entry ritual's first question is answered.
    #[serde(default)]
    tongue: Option<String>,
    /// Who invited this member — the invite tree is the backup
    /// tree, so the invitation is structural, not decoration.
    /// `None` for founder-seeded accounts, and for every account
    /// written before invites existed.
    #[serde(default)]
    invited_by: Option<String>,
    /// A founding account — knight, dame. Founding members hold
    /// unnumbered invites; everyone else is counted against
    /// [`MAX_MEMBER_INVITES`]. Set only by the founder CLI
    /// (`accounts founding <name>`); `false` for every account
    /// written before founding existed.
    #[serde(default)]
    founding: bool,
    /// Hunt duty — the member holds the Hunt's fast lane (see
    /// HUNT.md and `crate::table`): their 🔥 Quarantine mark
    /// takes words out of view at once, under their own name,
    /// for a panel to review after the fact. A named, listed,
    /// revocable duty, set only by the founder CLI
    /// (`accounts hunt-duty <name>` / `accounts hunt-duty-off
    /// <name>`); `false` for every account written before the
    /// Hunt stood up.
    #[serde(default)]
    hunt_duty: bool,
    /// The member's wake secret: the seed of the unguessable ntfy
    /// topic their phone subscribes to for Talk wakes (see
    /// `crate::wake`). Drawn on first need and stable thereafter;
    /// revealed only to the member's own session, through
    /// `/api/v1/accounts/me`. `None` until first drawn, and in
    /// every account written before wakes existed.
    #[serde(default)]
    wake_secret: Option<String>,
    /// The road this member walked in on, when they came through
    /// the Granted Bridge: a troll of standing whose knock the
    /// Round Table granted, whose claim this Core redeemed at (or
    /// after) their activation. Their mask, their standing at the
    /// grant, and who granted them ride here as a founding note —
    /// earned reputation carries; it is never re-earned. `None`
    /// for every account that came by any other road, and for
    /// every account written before the bridge existed.
    #[serde(default)]
    carried: Option<CarriedRecord>,
    /// ONE-BUTTERFLY: the member's own arrangement of the butterfly —
    /// space number -> the module (named by its canonical space
    /// number) that lives there. Empty is the canonical butterfly.
    /// Spaces 22 (Du's post) and 33 (the centre) never move; the
    /// store refuses any map that tries. Absent in every account
    /// written before the butterfly learned to be tended.
    #[serde(default)]
    layout: std::collections::BTreeMap<u32, String>,
    /// Launcher completion (APP-OPENING-AND-LAUNCHER Slice C, built
    /// as Phase 2 of the completion program): the member's pinned
    /// phone apps — butterfly space -> the installed app's package
    /// name. A pin veils the space's module face on the member's
    /// own grid (tap launches the app); the layout underneath is
    /// untouched, and unpinning unveils it. Spaces 22 (Du's post)
    /// and 33 (the centre) never carry a pin; the store refuses
    /// any map that tries. Absent in every account written before
    /// pins existed.
    #[serde(default)]
    pins: std::collections::BTreeMap<u32, String>,
    /// The member's Channels keeping (completion item (b)): their
    /// bring-your-own IPTV source + favourite channels, kept on
    /// their OWN Core — the member's machine, the member's record —
    /// so one login carries their channels to every surface they
    /// own. The public entrance never stores a member's codes: the
    /// codes reach it only in POST bodies, exactly as on the
    /// website; what rests here rests at home. Absent in every
    /// account written before this existed.
    #[serde(default)]
    iptv: Option<IptvKeeping>,
    created_at: u64,
    #[serde(default)]
    throttle: Throttle,
}

/// The Channels source shape, kept to the entrance's own bounds
/// (iptv.js cleanSource): an xtream source is a plain http/https
/// server address (never carrying credentials inside it) + a
/// username + a password, each bounded; an m3u source is one
/// bounded http/https address. Anything else — a pasted playlist,
/// another kind, an over-long field — is refused in the website's
/// own words. The answer is the source rebuilt from exactly its
/// kind's fields.
fn validate_iptv_source(source: &serde_json::Value) -> AccountsResult<serde_json::Value> {
    let refuse = || AccountsError::Policy("that source could not be read".to_string());
    let object = source.as_object().ok_or_else(refuse)?;
    let kind = object.get("kind").and_then(|v| v.as_str()).ok_or_else(refuse)?;
    let field = |key: &str| object.get(key).and_then(|v| v.as_str()).ok_or_else(refuse);
    let address = |raw: &str, max: usize| -> AccountsResult<String> {
        let trimmed = raw.trim().trim_end_matches('/');
        if trimmed.is_empty() || trimmed.len() > max {
            return Err(refuse());
        }
        let rest = trimmed
            .strip_prefix("http://")
            .or_else(|| trimmed.strip_prefix("https://"))
            .ok_or_else(refuse)?;
        let authority = rest.split('/').next().unwrap_or("");
        if authority.is_empty() || authority.contains('@') {
            return Err(refuse());
        }
        Ok(trimmed.to_string())
    };
    match kind {
        "xtream" => {
            let server = address(field("server")?, 300)?;
            let username = field("username")?;
            let password = field("password")?;
            if username.is_empty() || username.len() > 120 || password.is_empty() || password.len() > 200 {
                return Err(refuse());
            }
            Ok(serde_json::json!({
                "kind": "xtream",
                "server": server,
                "username": username,
                "password": password,
            }))
        }
        "m3u" => {
            let url = address(field("url")?, 1000)?;
            Ok(serde_json::json!({"kind": "m3u", "url": url}))
        }
        _ => Err(refuse()),
    }
}

/// A member's Channels keeping: one source, in the entrance's own
/// cleanSource shape (kind xtream: server/username/password; kind
/// m3u: url — a pasted playlist's text is never kept here, only on
/// the device that pasted it, as on the website), and the member's
/// favourite channel keys (source-shaped: live/<id>, vod/<id>,
/// series/<id>, or an m3u address).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct IptvKeeping {
    #[serde(default)]
    pub source: Option<serde_json::Value>,
    #[serde(default)]
    pub favorites: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ActivationCode {
    account: String,
    code_hash: String,
    issued_at: u64,
    expires_at: u64,
    consumed_at: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ActivationTicket {
    account: String,
    ticket_hash: String,
    expires_at: u64,
    consumed_at: Option<u64>,
}

/// What a redeemed troll carries through the door (the Granted
/// Bridge): the claim's own record of who they were under the
/// bridge — mask, standing at the grant, the founder who granted
/// — frozen at redemption. A founding note on the account, not a
/// rank: a redeemed troll is a full member like any other, with a
/// member's three invites and no founding mark.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CarriedRecord {
    pub claim_id: String,
    pub troll_id: String,
    pub mask: String,
    pub standing: u64,
    pub granted_by: String,
    pub granted_at: u64,
    pub redeemed_at: u64,
}

/// A claim this Core has spent. The spent set is the bridge's
/// double-spend wall: redemption checks it inside the same lock
/// and the same save that records the spend, so one claim can
/// never open two doors — not across accounts, not across
/// restarts, not by racing two completions.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct SpentClaim {
    claim_id: String,
    account: String,
    redeemed_at: u64,
}

/// The sealed payload of a bridge claim, as the entrance mints it
/// at a grant. The wire shape is
/// `mkc1.<base64url(payload)>.<base64url(seal)>`, where the seal
/// is HMAC-SHA256 over the literal `mkc1.<base64url(payload)>`
/// under the bridge word both houses hold. The Core verifies the
/// seal, the version, and the expiry; the spent set does the rest.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct ClaimPayload {
    v: u32,
    id: String,
    tid: String,
    mask: String,
    standing: u64,
    by: String,
    at: u64,
    exp: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct SessionFamily {
    family_id: String,
    account: String,
    created_at: u64,
    last_used_at: u64,
    absolute_expires_at: u64,
    revoked_at: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct RefreshTokenRecord {
    token_hash: String,
    family_id: String,
    issued_at: u64,
    burned_at: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct AccessTokenRecord {
    token_hash: String,
    family_id: String,
    account: String,
    expires_at: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct RefreshChallenge {
    refresh_token_hash: String,
    nonce_hash: String,
    expires_at: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct AuditEntry {
    at: u64,
    event: String,
    account: String,
    actor: String,
    outcome: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct AccountsData {
    #[serde(default)]
    accounts: Vec<Account>,
    #[serde(default)]
    codes: Vec<ActivationCode>,
    #[serde(default)]
    tickets: Vec<ActivationTicket>,
    #[serde(default)]
    families: Vec<SessionFamily>,
    #[serde(default)]
    refresh_tokens: Vec<RefreshTokenRecord>,
    #[serde(default)]
    access_tokens: Vec<AccessTokenRecord>,
    #[serde(default)]
    challenges: Vec<RefreshChallenge>,
    #[serde(default)]
    audit: Vec<AuditEntry>,
    /// The backup tree, recorded: member name -> the member who
    /// holds their sealed backup — their inviter, by the founding
    /// rule that the invite tree is the backup tree. Written
    /// automatically when an invited account completes activation;
    /// the founder can also record a pair deliberately (the
    /// founding pair knight<->dame predates the invite path —
    /// knight seeded dame by hand — so theirs is set through the
    /// founder CLI and audited like every other founder act).
    #[serde(default)]
    backup_holders: std::collections::BTreeMap<String, String>,
    /// Claims this Core has spent (the Granted Bridge). See
    /// [`SpentClaim`].
    #[serde(default)]
    spent_claims: Vec<SpentClaim>,
}

impl AccountsData {
    fn account(&self, name: &str) -> Option<&Account> {
        self.accounts.iter().find(|account| account.name == name)
    }

    fn account_mut(&mut self, name: &str) -> Option<&mut Account> {
        self.accounts.iter_mut().find(|account| account.name == name)
    }

    /// How many invites `name` has given, counted from the
    /// `invited_by` record — the single counting rule the invite
    /// path enforces and the count read reports, so the two can
    /// never disagree.
    fn invites_given(&self, name: &str) -> usize {
        self.accounts
            .iter()
            .filter(|account| account.invited_by.as_deref() == Some(name))
            .count()
    }

    fn family(&self, family_id: &str) -> Option<&SessionFamily> {
        self.families
            .iter()
            .find(|family| family.family_id == family_id)
    }

    fn audit(&mut self, now: u64, event: &str, account: &str, actor: &str, outcome: &str) {
        self.audit.push(AuditEntry {
            at: now,
            event: event.to_string(),
            account: account.to_string(),
            actor: actor.to_string(),
            outcome: outcome.to_string(),
        });
        if self.audit.len() > AUDIT_CAP {
            let excess = self.audit.len() - AUDIT_CAP;
            self.audit.drain(..excess);
        }
    }

    /// Drops records that can never be honored again, so the snapshot
    /// does not grow on dead challenges and access tokens forever.
    fn prune(&mut self, now: u64) {
        self.access_tokens.retain(|token| token.expires_at > now);
        self.challenges.retain(|challenge| challenge.expires_at > now);
    }
}

/// The accounts store: one Mutex-guarded snapshot, written through to
/// disk on every mutation (the Kin ledger's pattern).
pub struct AccountsStore {
    path: PathBuf,
    inner: Mutex<AccountsData>,
    /// A real Argon2id hash of a throwaway password, verified against
    /// when the named account does not exist (or has no password yet),
    /// so login timing does not leak which accounts are real.
    dummy_hash: String,
}

pub fn load_accounts_store(base_dir: Option<&Path>) -> AppResult<AccountsStore> {
    let dir = paths::state_dir(base_dir)?;
    fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    let path = dir.join(ACCOUNTS_FILE);
    let data = if path.exists() {
        let bytes = fs::read(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        serde_json::from_slice::<AccountsData>(&bytes)
            .map_err(|error| format!("Could not parse {}: {error}", path.display()))?
    } else {
        AccountsData::default()
    };
    let dummy_hash = hash_password("macksie-timing-equalizer-not-a-credential")
        .map_err(|error| format!("Could not prepare timing equalizer: {error}"))?;
    Ok(AccountsStore {
        path,
        inner: Mutex::new(data),
        dummy_hash,
    })
}

impl AccountsStore {
    fn save(&self, data: &AccountsData) -> AppResult<()> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| format!("Invalid accounts store path: {}", self.path.display()))?;
        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
        let bytes = serde_json::to_vec_pretty(data)
            .map_err(|error| format!("Could not serialize accounts store: {error}"))?;
        let temporary = self.path.with_extension("json.tmp");
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|error| format!("Could not open {}: {error}", temporary.display()))?;
        file.write_all(&bytes)
            .and_then(|_| file.write_all(b"\n"))
            .and_then(|_| file.sync_all())
            .map_err(|error| format!("Could not write {}: {error}", temporary.display()))?;
        fs::rename(&temporary, &self.path)
            .map_err(|error| format!("Could not replace {}: {error}", self.path.display()))?;
        fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Could not secure {}: {error}", self.path.display()))
    }

    // ---- Founder administration (the `accounts` CLI) ----

    /// Creates a `Pending` account. Returns false if the name is taken.
    pub fn seed_account(&self, name: &str, now: u64) -> AppResult<bool> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        if data.account(&name).is_some() {
            return Ok(false);
        }
        data.accounts.push(Account {
            name: name.clone(),
            state: AccountState::Pending,
            password_hash: None,
            backup_email: None,
            device_pubkey: None,
            tongue: None,
            invited_by: None,
            founding: false,
            hunt_duty: false,
            wake_secret: None,
            carried: None,
            layout: std::collections::BTreeMap::new(),
            pins: std::collections::BTreeMap::new(),
            iptv: None,
            created_at: now,
            throttle: Throttle::default(),
        });
        data.audit(now, "account.seeded", &name, "founder", "created");
        self.save(&data)?;
        Ok(true)
    }

    /// Marks an existing account as a founding account — knight,
    /// dame. Founding members hold unnumbered invites. Deliberate
    /// and narrow: one named account per invocation, set only from
    /// the founder CLI. Returns `true` when the mark was newly
    /// made; `false` when the account was already founding, in
    /// which case nothing changed and nothing was audited.
    pub fn mark_founding(&self, name: &str, now: u64) -> AppResult<bool> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data
            .account_mut(&name)
            .ok_or_else(|| format!("No account named '{name}'"))?;
        if account.founding {
            return Ok(false);
        }
        account.founding = true;
        data.audit(now, "account.founding", &name, "founder", "marked");
        self.save(&data)?;
        Ok(true)
    }

    /// The recorded backup holder for `name` — the member whose
    /// Core holds their sealed backup — if one is on record.
    pub fn backup_holder(&self, name: &str) -> Option<String> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.backup_holders.get(&name).cloned()
    }

    /// Founder verb: record who holds `member`'s sealed backup.
    /// Deliberate and narrow, like `mark_founding`: both names
    /// must be real accounts, nobody holds their own backup, and
    /// a changed record is audited. Returns `true` when the
    /// record changed; `false` when it already said exactly
    /// this, in which case nothing changed and nothing was
    /// audited.
    pub fn set_backup_holder(&self, member: &str, holder: &str, now: u64) -> AppResult<bool> {
        let member = normalize_name(member);
        let holder = normalize_name(holder);
        if member == holder {
            return Err("A member cannot hold their own backup.".to_string());
        }
        let mut data = self.inner.lock().expect("accounts store lock");
        if data.account(&member).is_none() {
            return Err(format!("No account named '{member}'"));
        }
        if data.account(&holder).is_none() {
            return Err(format!("No account named '{holder}'"));
        }
        if data.backup_holders.get(&member).map(String::as_str) == Some(holder.as_str()) {
            return Ok(false);
        }
        data.backup_holders.insert(member.clone(), holder.clone());
        let outcome = format!("held by {holder}");
        data.audit(now, "backup.holder_set", &member, "founder", &outcome);
        self.save(&data)?;
        Ok(true)
    }

    /// Whether an account is a founding account — the Table's
    /// way of knowing who is told when the Hunt rides.
    pub fn is_founding(&self, name: &str) -> bool {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name).map(|account| account.founding).unwrap_or(false)
    }

    /// Every founding account's name, in the order the
    /// accounts were made — the founders the Hunt notifies.
    pub fn founding_members(&self) -> Vec<String> {
        let data = self.inner.lock().expect("accounts store lock");
        data.accounts
            .iter()
            .filter(|account| account.founding)
            .map(|account| account.name.clone())
            .collect()
    }

    /// Grant or lift Hunt duty on an existing account — the
    /// roster made real (HUNT.md). Deliberate and narrow like
    /// `mark_founding`: one named account per invocation, set
    /// only from the founder CLI, audited either way. Returns
    /// `true` when the duty changed; `false` when it already
    /// stood as asked, in which case nothing was audited.
    pub fn set_hunt_duty(&self, name: &str, on: bool, now: u64) -> AppResult<bool> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data
            .account_mut(&name)
            .ok_or_else(|| format!("No account named '{name}'"))?;
        if account.hunt_duty == on {
            return Ok(false);
        }
        account.hunt_duty = on;
        data.audit(
            now,
            "account.hunt_duty",
            &name,
            "founder",
            if on { "granted" } else { "lifted" },
        );
        self.save(&data)?;
        Ok(true)
    }

    /// Whether the member holds Hunt duty — the 🔥 mark's
    /// weight depends on it (see `crate::table`).
    pub fn hunt_duty(&self, name: &str) -> bool {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name).map(|account| account.hunt_duty).unwrap_or(false)
    }

    /// Issues a fresh activation code for an existing account, replacing
    /// any unconsumed one. The plaintext is returned exactly once, for
    /// the founder to hand over; only its SHA-256 is kept.
    pub fn issue_code(&self, name: &str, now: u64) -> AppResult<String> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        if data.account(&name).is_none() {
            return Err(format!("No account named '{name}'"));
        }
        data.codes
            .retain(|code| code.account != name || code.consumed_at.is_some());
        let code = random_token()?;
        data.codes.push(ActivationCode {
            account: name.clone(),
            code_hash: sha256_hex(code.as_bytes()),
            issued_at: now,
            expires_at: now.saturating_add(CODE_TTL_SECONDS),
            consumed_at: None,
        });
        data.audit(now, "activation.code_issued", &name, "founder", "issued");
        self.save(&data)?;
        Ok(code)
    }

    // ---- Member invites (the growth engine) ----

    /// A member invites a new member. The inviter must be an ACTIVE
    /// account — a pending account has not finished walking through
    /// the door itself — and the invitee's name must be well-formed
    /// and unspoken-for. Each member holds exactly
    /// [`MAX_MEMBER_INVITES`] invites, counted by `invited_by`;
    /// a founding member's giving is unnumbered and is never
    /// refused for count.
    ///
    /// On success the invitee exists as `Pending` with `invited_by`
    /// set, a standard single-use activation code has been issued
    /// (SHA-256 at rest, the usual 72 hours), and its plaintext is
    /// returned exactly once — to the inviter, whose hand carries
    /// it to the invitee, the same hand-off as the founder CLI
    /// print. The audit records `account.invited` with the inviter
    /// as actor.
    pub fn issue_invite(
        &self,
        inviter: &str,
        invitee: &str,
        now: u64,
    ) -> Result<IssuedInvite, AccountsError> {
        let inviter = normalize_name(inviter);
        let invitee = normalize_name(invitee);
        validate_invitee_name(&invitee)?;
        let mut data = self.inner.lock().expect("accounts store lock");
        let inviter_account = data.account(&inviter).ok_or(AccountsError::Rejected)?;
        if inviter_account.state != AccountState::Active {
            return Err(AccountsError::Policy(
                "Only a member who has entered may invite.".to_string(),
            ));
        }
        if data.account(&invitee).is_some() {
            return Err(AccountsError::Policy(format!(
                "The name '{invitee}' is already spoken for."
            )));
        }
        let given = data.invites_given(&inviter);
        if !inviter_account.founding && given >= MAX_MEMBER_INVITES {
            return Err(AccountsError::Policy(
                "All three of your invites are already given.".to_string(),
            ));
        }
        data.accounts.push(Account {
            name: invitee.clone(),
            state: AccountState::Pending,
            password_hash: None,
            backup_email: None,
            device_pubkey: None,
            tongue: None,
            invited_by: Some(inviter.clone()),
            founding: false,
            hunt_duty: false,
            wake_secret: None,
            carried: None,
            layout: std::collections::BTreeMap::new(),
            pins: std::collections::BTreeMap::new(),
            iptv: None,
            created_at: now,
            throttle: Throttle::default(),
        });
        let code = random_token().map_err(AccountsError::Internal)?;
        data.codes
            .retain(|existing| existing.account != invitee || existing.consumed_at.is_some());
        data.codes.push(ActivationCode {
            account: invitee.clone(),
            code_hash: sha256_hex(code.as_bytes()),
            issued_at: now,
            expires_at: now.saturating_add(CODE_TTL_SECONDS),
            consumed_at: None,
        });
        data.audit(now, "account.invited", &invitee, &inviter, "invited");
        data.audit(now, "activation.code_issued", &invitee, &inviter, "issued");
        self.save(&data).map_err(AccountsError::Internal)?;
        Ok(IssuedInvite {
            invitee,
            code,
            expires_at: now.saturating_add(CODE_TTL_SECONDS),
        })
    }

    /// How much of the member's giving is spent and how much
    /// remains: `Some((used, left))`, or `None` if the account does
    /// not exist. `left` is itself `None` for a founding member —
    /// their giving has no number, so there is no remainder to
    /// speak of. Counted from the same `invited_by` record
    /// [`AccountsStore::issue_invite`] enforces, against the same
    /// [`MAX_MEMBER_INVITES`] cap — what a member is told is exactly
    /// what an invite would find. The founder's CLI seeding carries
    /// no inviter and spends nothing of anyone's giving.
    pub fn invite_counts(&self, name: &str) -> Option<(usize, Option<usize>)> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        let account = data.account(&name)?;
        let used = data.invites_given(&name);
        let left = if account.founding {
            None
        } else {
            Some(MAX_MEMBER_INVITES.saturating_sub(used))
        };
        Some((used, left))
    }

    /// The member's invite circle: their inviter and everyone
    /// they have invited — the invite tree's immediate
    /// neighbourhood, in the order the accounts were made. This
    /// is the whole of who may see the member's shared location
    /// (see `crate::location`): the tree that carried them in,
    /// and the people they carried. `None` when the name is not
    /// an account.
    pub fn invite_circle(&self, name: &str) -> Option<Vec<String>> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        let account = data.account(&name)?;
        let mut circle: Vec<String> = Vec::new();
        if let Some(inviter) = &account.invited_by {
            circle.push(inviter.clone());
        }
        for other in &data.accounts {
            if other.invited_by.as_deref() == Some(name.as_str()) && other.name != name {
                circle.push(other.name.clone());
            }
        }
        Some(circle)
    }

    /// Founder-assisted reset (brief §4.3): every session dies, the
    /// password is wiped, the account returns to `Pending`, and a fresh
    /// activation code is issued.
    pub fn reset_account(&self, name: &str, now: u64) -> AppResult<String> {
        let name = normalize_name(name);
        {
            let mut data = self.inner.lock().expect("accounts store lock");
            let account = data
                .account_mut(&name)
                .ok_or_else(|| format!("No account named '{name}'"))?;
            account.password_hash = None;
            account.state = AccountState::Pending;
            account.throttle = Throttle::default();
            for family in data
                .families
                .iter_mut()
                .filter(|family| family.account == name && family.revoked_at.is_none())
            {
                family.revoked_at = Some(now);
            }
            data.audit(now, "account.reset", &name, "founder", "sessions revoked");
            self.save(&data)?;
        }
        self.issue_code(&name, now)
    }

    /// Clears the failure throttle, including a disable.
    pub fn rearm(&self, name: &str, now: u64) -> AppResult<()> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data
            .account_mut(&name)
            .ok_or_else(|| format!("No account named '{name}'"))?;
        account.throttle = Throttle::default();
        data.audit(now, "account.rearmed", &name, "founder", "throttle cleared");
        self.save(&data)
    }

    /// Revokes every live session family for the account.
    pub fn revoke_all_families(&self, name: &str, now: u64) -> AppResult<()> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        if data.account(&name).is_none() {
            return Err(format!("No account named '{name}'"));
        }
        for family in data
            .families
            .iter_mut()
            .filter(|family| family.account == name && family.revoked_at.is_none())
        {
            family.revoked_at = Some(now);
        }
        data.audit(now, "sessions.revoked_all", &name, "founder", "revoked");
        self.save(&data)
    }

    /// (name, state, has_password) for every account, for the CLI list.
    pub fn list_accounts(&self) -> Vec<(String, &'static str, bool)> {
        let data = self.inner.lock().expect("accounts store lock");
        data.accounts
            .iter()
            .map(|account| {
                (
                    account.name.clone(),
                    account.state.label(),
                    account.password_hash.is_some(),
                )
            })
            .collect()
    }

    // ---- The wake (push/wake for Talk) ----

    /// The member's wake secret, drawn on first need and stable
    /// thereafter: `None` only if the account does not exist. The
    /// first caller (in practice `/api/v1/accounts/me`, or the
    /// Talk send path knocking for the recipient) draws the secret
    /// and persists it beside the account, so the topic the phone
    /// derives today is the topic the Core knocks on tomorrow.
    /// Drawing is idempotent — once drawn, this only ever reads.
    pub fn wake_secret(&self, name: &str) -> Option<String> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        if data.account(&name)?.wake_secret.is_none() {
            let secret = random_token().ok()?;
            data.account_mut(&name)?.wake_secret = Some(secret);
            self.save(&data).ok()?;
        }
        data.account(&name).and_then(|account| account.wake_secret.clone())
    }

    // ---- The tongue (the entry ritual's first question) ----

    /// The member's chosen tongue: `None` if the account does not
    /// exist, `Some(None)` while "How do you speak?" is still
    /// unanswered, `Some(Some(code))` once it is.
    pub fn tongue(&self, name: &str) -> Option<Option<String>> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name).map(|account| account.tongue.clone())
    }

    /// Records the member's own answer to "How do you speak?". The
    /// code must be one of [`TONGUES`]; anything else is a policy
    /// refusal naming the seven, safe to show the owner verbatim.
    pub fn set_tongue(&self, name: &str, tongue: &str, now: u64) -> AccountsResult<()> {
        let name = normalize_name(name);
        let tongue = tongue.trim().to_ascii_lowercase();
        if !is_tongue(&tongue) {
            return Err(AccountsError::Policy(format!(
                "Unknown tongue '{tongue}'; the tongues are {}",
                TONGUES.join(", ")
            )));
        }
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.tongue = Some(tongue);
        data.audit(now, "account.tongue_set", &name, &name, "set");
        self.save(&data)?;
        Ok(())
    }

    // ---- The door itself ----

    /// Step 1 of activation: present a name + activation code. On success
    /// the code is burned and a 15-minute activation ticket is returned.
    /// The ticket — never the code — is what step 2 presents.
    pub fn begin_activation(
        &self,
        name: &str,
        code: &str,
        now: u64,
    ) -> AccountsResult<String> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let Some(account) = data.account(&name) else {
            return Err(AccountsError::Rejected);
        };
        account.throttle.check(now)?;

        let code_hash = sha256_hex(code.trim().as_bytes());
        let valid = data.codes.iter().any(|record| {
            record.account == name
                && record.code_hash == code_hash
                && record.consumed_at.is_none()
                && record.expires_at > now
        });
        if !valid {
            if let Some(account) = data.account_mut(&name) {
                account.throttle.record_failure(now);
            }
            data.audit(now, "activation.rejected", &name, "self", "bad code");
            self.save(&data).map_err(AccountsError::from)?;
            return Err(AccountsError::Rejected);
        }

        for record in data
            .codes
            .iter_mut()
            .filter(|record| record.account == name && record.consumed_at.is_none())
        {
            record.consumed_at = Some(now);
        }
        if let Some(account) = data.account_mut(&name) {
            account.throttle.record_success();
        }
        let ticket = random_token().map_err(AccountsError::from)?;
        data.tickets.push(ActivationTicket {
            account: name.clone(),
            ticket_hash: sha256_hex(ticket.as_bytes()),
            expires_at: now.saturating_add(TICKET_TTL_SECONDS),
            consumed_at: None,
        });
        data.audit(now, "activation.code_redeemed", &name, "self", "ticket issued");
        data.prune(now);
        self.save(&data).map_err(AccountsError::from)?;
        Ok(ticket)
    }

    /// Step 2 of activation: with the ticket, set the first password,
    /// record the backup email, register the device key. Issues the first
    /// session — the password just set is what it belongs to.
    ///
    /// A Granted Bridge claim may ride along (`claim`): when one is
    /// presented it is verified and spent in this same save, and the
    /// account carries the troll-road record from its first moment.
    /// A claim that does not hold refuses the completion whole —
    /// before the ticket is consumed — so the presenter can retry
    /// without it.
    pub fn complete_activation(
        &self,
        ticket: &str,
        password: &str,
        backup_email: &str,
        device_pubkey: &str,
        claim: Option<&str>,
        now: u64,
    ) -> AccountsResult<IssuedSession> {
        let ticket_hash = sha256_hex(ticket.trim().as_bytes());
        let mut data = self.inner.lock().expect("accounts store lock");
        let Some(record) = data
            .tickets
            .iter()
            .find(|record| record.ticket_hash == ticket_hash && record.consumed_at.is_none())
        else {
            return Err(AccountsError::Rejected);
        };
        if record.expires_at <= now {
            return Err(AccountsError::Rejected);
        }
        let name = record.account.clone();

        check_password_policy(password, &name).map_err(AccountsError::Policy)?;
        let email = backup_email.trim().to_string();
        if !looks_like_email(&email) {
            return Err(AccountsError::Policy(
                "That email address does not read true.".to_string(),
            ));
        }
        let pubkey = device_pubkey.trim().to_string();
        if decode_b64_lenient(&pubkey).is_none_or(|bytes| bytes.len() < 32) {
            return Err(AccountsError::Policy(
                "That device key does not read true.".to_string(),
            ));
        }
        let password_hash = hash_password(password).map_err(AccountsError::from)?;

        // A presented claim is verified, and its spend pre-checked,
        // BEFORE anything is consumed or written: a claim that does
        // not hold refuses the completion whole, and the ticket
        // survives for a retry without it. The spend itself lands
        // below, in this same save, through the same wall
        // `redeem_claim` uses.
        let claim_payload = match claim {
            Some(token) if !token.trim().is_empty() => Some(self.verify_claim(token, now)?),
            _ => None,
        };
        if let Some(payload) = &claim_payload {
            if data
                .spent_claims
                .iter()
                .any(|spent| spent.claim_id == payload.id)
            {
                return Err(AccountsError::Policy(
                    "That claim has already been spent.".to_string(),
                ));
            }
            if data
                .account(&name)
                .is_some_and(|account| account.carried.is_some())
            {
                return Err(AccountsError::Policy(
                    "This member already carries a road behind them.".to_string(),
                ));
            }
        }

        for record in data
            .tickets
            .iter_mut()
            .filter(|record| record.ticket_hash == ticket_hash)
        {
            record.consumed_at = Some(now);
        }
        let account = data
            .account_mut(&name)
            .ok_or(AccountsError::Rejected)?;
        account.password_hash = Some(password_hash);
        account.backup_email = Some(email);
        account.device_pubkey = Some(pubkey);
        account.state = AccountState::Active;
        let invited_by = account.invited_by.clone();
        data.audit(now, "activation.completed", &name, "self", "account active");
        if let Some(payload) = &claim_payload {
            let carried = Self::spend_claim(&mut data, &name, payload, now)?;
            if let Some(account) = data.account_mut(&name) {
                account.carried = Some(carried);
            }
            data.audit(now, "claim.redeemed", &name, "self", "at activation");
        }
        if let Some(inviter) = invited_by {
            // The invite tree is the backup tree: the moment an
            // invited account stands up, its inviter is on record
            // as the holder of its sealed backup. A record already
            // made deliberately is never overwritten by this wire.
            if !data.backup_holders.contains_key(&name) {
                data.backup_holders
                    .insert(name.clone(), inviter.clone());
                data.audit(
                    now,
                    "backup.holder_recorded",
                    &name,
                    &inviter,
                    "inviter holds",
                );
            }
        }
        let session = issue_session(&mut data, &name, None, now)?;
        data.prune(now);
        self.save(&data).map_err(AccountsError::from)?;
        Ok(session)
    }

    // ---- The Granted Bridge (claims from the troll road) ----

    /// Where the bridge word rests: beside the snapshot.
    fn bridge_secret_path(&self) -> PathBuf {
        self.path.with_file_name(BRIDGE_SECRET_FILE)
    }

    /// Whether the founder has set the bridge word on this Core.
    pub fn bridge_word_set(&self) -> bool {
        self.bridge_secret().is_some()
    }

    /// Sets the bridge word (founder CLI only, the word on stdin —
    /// the mail pattern). Written mode 600 by atomic replace,
    /// never logged, never part of the snapshot.
    pub fn set_bridge_word(&self, word: &str) -> AppResult<()> {
        let word = word.trim();
        if word.chars().count() < BRIDGE_WORD_MIN_CHARS {
            return Err(format!(
                "The bridge word wants at least {BRIDGE_WORD_MIN_CHARS} characters; a shorter word would make every claim seal guessable."
            ));
        }
        let path = self.bridge_secret_path();
        let temporary = path.with_extension("tmp");
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|error| format!("Could not open {}: {error}", temporary.display()))?;
        file.write_all(word.as_bytes())
            .and_then(|_| file.write_all(b"\n"))
            .and_then(|_| file.sync_all())
            .map_err(|error| format!("Could not write {}: {error}", temporary.display()))?;
        fs::rename(&temporary, &path)
            .map_err(|error| format!("Could not replace {}: {error}", path.display()))?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Could not secure {}: {error}", path.display()))
    }

    /// The bridge word, read fresh at every verification (the mail
    /// credentials pattern: a founder change takes effect without
    /// a restart). `None` when unset, empty, or unreadable.
    fn bridge_secret(&self) -> Option<String> {
        let word = fs::read_to_string(self.bridge_secret_path()).ok()?;
        let word = word.trim().to_string();
        if word.is_empty() { None } else { Some(word) }
    }

    /// Reads a presented claim: shape, seal, version, expiry — in
    /// that order, with one vague face for everything except the
    /// two failures the presenter can act on (the bridge word is
    /// not set here; the claim has faded). Does NOT spend:
    /// spending happens inside the caller's lock, in the same
    /// save as the record it buys.
    fn verify_claim(&self, token: &str, now: u64) -> AccountsResult<ClaimPayload> {
        let secret = self.bridge_secret().ok_or_else(|| {
            AccountsError::Policy(
                "The bridge word is not set on this Core, so no claim can be read here yet."
                    .to_string(),
            )
        })?;
        let refused = || AccountsError::Policy("That claim does not read true.".to_string());
        let mut parts = token.trim().split('.');
        let prefix = parts.next();
        let body = parts.next();
        let seal = parts.next();
        if prefix != Some("mkc1") || body.is_none() || seal.is_none() || parts.next().is_some() {
            return Err(refused());
        }
        let body = body.expect("checked above");
        let seal = seal.expect("checked above");
        let seal_bytes = URL_SAFE_NO_PAD.decode(seal).map_err(|_| refused())?;
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());
        ring::hmac::verify(&key, format!("mkc1.{body}").as_bytes(), &seal_bytes)
            .map_err(|_| refused())?;
        let payload_bytes = URL_SAFE_NO_PAD.decode(body).map_err(|_| refused())?;
        let payload: ClaimPayload =
            serde_json::from_slice(&payload_bytes).map_err(|_| refused())?;
        if payload.v != 1 || payload.id.is_empty() || payload.mask.is_empty() {
            return Err(refused());
        }
        if payload.exp <= now {
            // An expired claim refuses exactly as a forged one
            // does: the door is no oracle for which claims were
            // ever real. The troll's own bridge page shows the
            // claim's 33 days, so the holder loses nothing by it.
            return Err(refused());
        }
        Ok(payload)
    }

    /// Spends a verified claim into the locked snapshot: the
    /// double-spend wall and the one-road-per-member rule, checked
    /// against the very data the caller is about to save. On
    /// success the spent record is pushed and the carried record
    /// returned for the caller to lay on the account.
    fn spend_claim(
        data: &mut AccountsData,
        account_name: &str,
        payload: &ClaimPayload,
        now: u64,
    ) -> AccountsResult<CarriedRecord> {
        if data
            .spent_claims
            .iter()
            .any(|spent| spent.claim_id == payload.id)
        {
            return Err(AccountsError::Policy(
                "That claim has already been spent.".to_string(),
            ));
        }
        let account = data.account(account_name).ok_or(AccountsError::Rejected)?;
        if account.carried.is_some() {
            return Err(AccountsError::Policy(
                "This member already carries a road behind them.".to_string(),
            ));
        }
        let carried = CarriedRecord {
            claim_id: payload.id.clone(),
            troll_id: payload.tid.clone(),
            mask: payload.mask.clone(),
            standing: payload.standing,
            granted_by: payload.by.clone(),
            granted_at: payload.at,
            redeemed_at: now,
        };
        data.spent_claims.push(SpentClaim {
            claim_id: payload.id.clone(),
            account: account_name.to_string(),
            redeemed_at: now,
        });
        Ok(carried)
    }

    /// Lays a claim on an account that has already entered — the
    /// founder's-hand path (`accounts claim-redeem`) and the app's
    /// post-entry claim door share this one road. The member must
    /// be active; the claim must verify, be unspent, and be the
    /// account's first.
    pub fn redeem_claim(
        &self,
        name: &str,
        token: &str,
        now: u64,
    ) -> AccountsResult<CarriedRecord> {
        let name = normalize_name(name);
        let payload = self.verify_claim(token, now)?;
        let mut data = self.inner.lock().expect("accounts store lock");
        let Some(account) = data.account(&name) else {
            return Err(AccountsError::Rejected);
        };
        if !matches!(account.state, AccountState::Active) {
            return Err(AccountsError::Policy(
                "Only a member who has entered can lay a claim on their account.".to_string(),
            ));
        }
        let carried = Self::spend_claim(&mut data, &name, &payload, now)?;
        if let Some(account) = data.account_mut(&name) {
            account.carried = Some(carried.clone());
        }
        data.audit(now, "claim.redeemed", &name, "self", "after entry");
        self.save(&data).map_err(AccountsError::from)?;
        Ok(carried)
    }

    // ---- The butterfly layout (ONE-BUTTERFLY) ----

    /// The member's butterfly layout (empty = canonical).
    pub fn layout(&self, name: &str) -> std::collections::BTreeMap<u32, String> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name)
            .map(|account| account.layout.clone())
            .unwrap_or_default()
    }

    /// Set the member's whole layout at once. The map is validated
    /// whole before anything is written: spaces and modules must be
    /// 1..=33, and neither 22 nor 33 may move or be moved onto.
    pub fn set_layout(
        &self,
        name: &str,
        layout: std::collections::BTreeMap<u32, String>,
        now: u64,
    ) -> AccountsResult<std::collections::BTreeMap<u32, String>> {
        for (space, module) in &layout {
            let module_space: u32 = module
                .parse()
                .map_err(|_| AccountsError::Policy(format!("unknown module {module}")))?;
            if !(1..=33).contains(space) || !(1..=33).contains(&module_space) {
                return Err(AccountsError::Policy(
                    "the butterfly has 33 spaces".to_string(),
                ));
            }
            if (*space == 22 || *space == 33 || module_space == 22 || module_space == 33)
                && *space != module_space
            {
                return Err(AccountsError::Policy(
                    "spaces 22 and 33 never move".to_string(),
                ));
            }
        }
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.layout = layout.clone();
        data.audit(now, "account.layout_set", &name, &name, "set");
        self.save(&data)?;
        Ok(layout)
    }

    // ---- Pinned phone apps (launcher Slice C) ----

    /// The member's pinned phone apps (empty = none pinned).
    pub fn pins(&self, name: &str) -> std::collections::BTreeMap<u32, String> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name)
            .map(|account| account.pins.clone())
            .unwrap_or_default()
    }

    /// Set the member's whole pin map at once. Validated whole
    /// before anything is written, like the layout: a pin stands
    /// on a space of the wings (1..=32) but never on 22 (Du's
    /// post) or 33 (the centre), and what it names must read as
    /// an app's package name.
    pub fn set_pins(
        &self,
        name: &str,
        pins: std::collections::BTreeMap<u32, String>,
        now: u64,
    ) -> AccountsResult<std::collections::BTreeMap<u32, String>> {
        for (space, package) in &pins {
            if !(1..=32).contains(space) || *space == 22 {
                return Err(AccountsError::Policy(
                    "a pin never stands on the centre or on Du's post".to_string(),
                ));
            }
            let name_like = !package.is_empty()
                && package.len() <= 256
                && !package.starts_with('.')
                && !package.ends_with('.')
                && package
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
            if !name_like {
                return Err(AccountsError::Policy(format!(
                    "that is not an app's name: {package}"
                )));
            }
        }
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.pins = pins.clone();
        data.audit(now, "account.pins_set", &name, &name, "set");
        self.save(&data)?;
        Ok(pins)
    }

    // ---- The member's Channels keeping (completion item (b)) ----

    /// The member's Channels keeping, if they have set one down.
    pub fn iptv(&self, name: &str) -> Option<IptvKeeping> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name).and_then(|account| account.iptv.clone())
    }

    /// Set the member's whole Channels keeping at once (None puts
    /// it down entirely). Validated whole before anything is
    /// written, like the pins: the source must read as the
    /// entrance's own source shape — the same bounds cleanSource
    /// keeps on the website's road — and the favourites must be a
    /// bounded list of bounded keys. The stored source is rebuilt
    /// from exactly its kind's fields, nothing else rides along.
    pub fn set_iptv(
        &self,
        name: &str,
        keeping: Option<IptvKeeping>,
        now: u64,
    ) -> AccountsResult<Option<IptvKeeping>> {
        let keeping = match keeping {
            None => None,
            Some(mut keeping) => {
                if let Some(source) = &keeping.source {
                    keeping.source = Some(validate_iptv_source(source)?);
                }
                if keeping.favorites.len() > 512 {
                    return Err(AccountsError::Policy(
                        "too many favourites to keep".to_string(),
                    ));
                }
                let mut seen = std::collections::BTreeSet::new();
                keeping.favorites.retain(|key| {
                    !key.is_empty() && key.len() <= 300 && seen.insert(key.clone())
                });
                Some(keeping)
            }
        };
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.iptv = keeping.clone();
        let detail = if keeping.is_some() { "set" } else { "cleared" };
        data.audit(now, "account.iptv_set", &name, &name, detail);
        self.save(&data)?;
        Ok(keeping)
    }

    /// The centre's backup jewel: who holds this member's copy, whom
    /// this member holds for, and the last member-backup run recorded
    /// beside the accounts file (absent until the first run lands).
    pub fn backup_jewel(&self, name: &str) -> serde_json::Value {
        let name = normalize_name(name);
        let (held_by, holds_for) = {
            let data = self.inner.lock().expect("accounts store lock");
            (
                data.backup_holders.get(&name).cloned(),
                data.backup_holders
                    .iter()
                    .find(|(_, holder)| **holder == name)
                    .map(|(member, _)| member.clone()),
            )
        };
        let last_run = self
            .path
            .parent()
            .map(|dir| dir.join("backup-last-run.json"))
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .map(|note| {
                serde_json::json!({
                    "snapshot_id": note.get("snapshot_id").cloned().unwrap_or(serde_json::Value::Null),
                    "complete": note.get("complete").cloned().unwrap_or(serde_json::json!(false)),
                    "files": note.get("files").cloned().unwrap_or(serde_json::json!(0)),
                })
            });
        serde_json::json!({
            "held_by": held_by,
            "holds_for": holds_for,
            "last_run": last_run,
        })
    }

    /// The road a member carries, if any.
    pub fn carried(&self, name: &str) -> Option<CarriedRecord> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name)
            .and_then(|account| account.carried.clone())
    }

    /// Every claim this Core has spent: (claim id, account, when),
    /// for the founder CLI — the court's other half of the ledger.
    pub fn spent_claims(&self) -> Vec<(String, String, u64)> {
        let data = self.inner.lock().expect("accounts store lock");
        data.spent_claims
            .iter()
            .map(|spent| {
                (
                    spent.claim_id.clone(),
                    spent.account.clone(),
                    spent.redeemed_at,
                )
            })
            .collect()
    }

    /// Password login. Issues a fresh session family.
    pub fn login(&self, name: &str, password: &str, now: u64) -> AccountsResult<IssuedSession> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let stored_hash = data
            .account(&name)
            .filter(|account| account.state == AccountState::Active)
            .and_then(|account| account.password_hash.clone());
        if let Some(account) = data.account(&name) {
            account.throttle.check(now)?;
        }
        let verified = verify_password(password, stored_hash.as_deref().unwrap_or(&self.dummy_hash));
        if stored_hash.is_none() || !verified {
            if let Some(account) = data.account_mut(&name) {
                account.throttle.record_failure(now);
            }
            data.audit(now, "login.rejected", &name, "self", "bad credentials");
            self.save(&data).map_err(AccountsError::from)?;
            return Err(AccountsError::Rejected);
        }
        if let Some(account) = data.account_mut(&name) {
            account.throttle.record_success();
        }
        data.audit(now, "login.success", &name, "self", "session issued");
        let session = issue_session(&mut data, &name, None, now)?;
        data.prune(now);
        self.save(&data).map_err(AccountsError::from)?;
        Ok(session)
    }

    /// Refresh, step 1: present the refresh token, receive a nonce to
    /// sign with the device key. A burned token presented here is reuse —
    /// the family dies on the spot.
    pub fn refresh_challenge(&self, refresh_token: &str, now: u64) -> AccountsResult<String> {
        let mut data = self.inner.lock().expect("accounts store lock");
        let token_hash = sha256_hex(refresh_token.trim().as_bytes());
        let (family_id, account_name) =
            self.check_refresh_token(&mut data, &token_hash, now, "challenge")?;
        let _ = (family_id, account_name);
        let nonce = random_token().map_err(AccountsError::from)?;
        let nonce_bytes = decode_b64_lenient(&nonce).ok_or(AccountsError::Internal(
            "nonce did not round-trip".to_string(),
        ))?;
        data.challenges.retain(|c| c.refresh_token_hash != token_hash);
        data.challenges.push(RefreshChallenge {
            refresh_token_hash: token_hash,
            nonce_hash: sha256_hex(&nonce_bytes),
            expires_at: now.saturating_add(CHALLENGE_TTL_SECONDS),
        });
        data.prune(now);
        self.save(&data).map_err(AccountsError::from)?;
        Ok(nonce)
    }

    /// Refresh, step 2: present the token again with the device key's
    /// signature over the nonce. On success the presented token burns
    /// and its successor is issued in the same family.
    pub fn refresh(
        &self,
        refresh_token: &str,
        nonce: &str,
        signature: &str,
        now: u64,
    ) -> AccountsResult<IssuedSession> {
        let mut data = self.inner.lock().expect("accounts store lock");
        let token_hash = sha256_hex(refresh_token.trim().as_bytes());
        let (family_id, account_name) =
            self.check_refresh_token(&mut data, &token_hash, now, "refresh")?;

        // One challenge, one shot: it is consumed whatever happens next.
        let challenge = data
            .challenges
            .iter()
            .find(|c| c.refresh_token_hash == token_hash)
            .cloned();
        data.challenges.retain(|c| c.refresh_token_hash != token_hash);
        let Some(challenge) = challenge else {
            return Err(AccountsError::Rejected);
        };
        if challenge.expires_at <= now {
            return Err(AccountsError::Rejected);
        }
        let nonce_bytes = decode_b64_lenient(nonce).ok_or(AccountsError::Rejected)?;
        if sha256_hex(&nonce_bytes) != challenge.nonce_hash {
            return Err(AccountsError::Rejected);
        }
        let signature_bytes = decode_b64_lenient(signature).ok_or(AccountsError::Rejected)?;
        let pubkey = data
            .account(&account_name)
            .and_then(|account| account.device_pubkey.clone())
            .ok_or(AccountsError::Rejected)?;
        if !verify_device_signature(&pubkey, &nonce_bytes, &signature_bytes) {
            data.audit(
                now,
                "refresh.bad_signature",
                &account_name,
                "self",
                "signature rejected",
            );
            self.save(&data).map_err(AccountsError::from)?;
            return Err(AccountsError::Rejected);
        }

        if let Some(record) = data
            .refresh_tokens
            .iter_mut()
            .find(|record| record.token_hash == token_hash)
        {
            record.burned_at = Some(now);
        }
        if let Some(family) = data
            .families
            .iter_mut()
            .find(|family| family.family_id == family_id)
        {
            family.last_used_at = now;
        }
        data.audit(now, "refresh.rotated", &account_name, "self", "rotated");
        let session = issue_session(&mut data, &account_name, Some(&family_id), now)?;
        data.prune(now);
        self.save(&data).map_err(AccountsError::from)?;
        Ok(session)
    }

    /// Logout: revoke the family the presented refresh token belongs to.
    /// Idempotent and quiet — an unknown token is not an oracle.
    pub fn logout(&self, refresh_token: &str, now: u64) -> AccountsResult<()> {
        let mut data = self.inner.lock().expect("accounts store lock");
        let token_hash = sha256_hex(refresh_token.trim().as_bytes());
        if let Some(record) = data
            .refresh_tokens
            .iter()
            .find(|record| record.token_hash == token_hash)
            .cloned()
        {
            if let Some(family) = data
                .families
                .iter_mut()
                .find(|family| family.family_id == record.family_id)
            {
                if family.revoked_at.is_none() {
                    family.revoked_at = Some(now);
                    let account = family.account.clone();
                    data.audit(now, "logout", &account, "self", "family revoked");
                }
            }
        }
        self.save(&data).map_err(AccountsError::from)?;
        Ok(())
    }

    /// Validates an access token for the routes that take one.
    /// Returns (account name, family id).
    pub fn authenticate_access(&self, access_token: &str, now: u64) -> Option<(String, String)> {
        let data = self.inner.lock().expect("accounts store lock");
        let token_hash = sha256_hex(access_token.trim().as_bytes());
        let record = data
            .access_tokens
            .iter()
            .find(|record| record.token_hash == token_hash && record.expires_at > now)?;
        let family = data.family(&record.family_id)?;
        if family.revoked_at.is_some() || family.absolute_expires_at <= now {
            return None;
        }
        Some((record.account.clone(), record.family_id.clone()))
    }

    /// Shared refresh-token gate for both refresh steps. A burned token
    /// is reuse (probable theft): the whole family is revoked before the
    /// rejection is returned.
    fn check_refresh_token(
        &self,
        data: &mut AccountsData,
        token_hash: &str,
        now: u64,
        step: &str,
    ) -> AccountsResult<(String, String)> {
        let Some(record) = data
            .refresh_tokens
            .iter()
            .find(|record| record.token_hash == token_hash)
            .cloned()
        else {
            return Err(AccountsError::Rejected);
        };
        let family = data
            .family(&record.family_id)
            .cloned()
            .ok_or(AccountsError::Rejected)?;
        if record.burned_at.is_some() {
            if let Some(family) = data
                .families
                .iter_mut()
                .find(|f| f.family_id == record.family_id)
            {
                family.revoked_at = Some(now);
            }
            data.audit(
                now,
                "refresh.reuse_detected",
                &family.account,
                "system",
                &format!("burned token presented at {step}; family revoked"),
            );
            self.save(data).map_err(AccountsError::from)?;
            return Err(AccountsError::Rejected);
        }
        if family.revoked_at.is_some() || family.absolute_expires_at <= now {
            return Err(AccountsError::Rejected);
        }
        if now > family.last_used_at.saturating_add(REFRESH_IDLE_SECONDS) {
            if let Some(family) = data
                .families
                .iter_mut()
                .find(|f| f.family_id == record.family_id)
            {
                family.revoked_at = Some(now);
            }
            data.audit(
                now,
                "refresh.idle_expired",
                &family.account,
                "system",
                "family revoked",
            );
            self.save(data).map_err(AccountsError::from)?;
            return Err(AccountsError::Rejected);
        }
        Ok((record.family_id, family.account))
    }
}

/// Mints an access + refresh pair. With `family_id: None` a new family
/// opens (login / activation); with `Some`, the pair continues that
/// family and inherits its absolute expiry (rotation).
fn issue_session(
    data: &mut AccountsData,
    account_name: &str,
    family_id: Option<&str>,
    now: u64,
) -> AccountsResult<IssuedSession> {
    let (family_id, absolute_expires_at) = match family_id {
        Some(existing) => {
            let family = data
                .family(existing)
                .ok_or(AccountsError::Rejected)?;
            (existing.to_string(), family.absolute_expires_at)
        }
        None => {
            let family_id = uuid::Uuid::new_v4().to_string();
            let absolute_expires_at = now.saturating_add(REFRESH_ABSOLUTE_SECONDS);
            data.families.push(SessionFamily {
                family_id: family_id.clone(),
                account: account_name.to_string(),
                created_at: now,
                last_used_at: now,
                absolute_expires_at,
                revoked_at: None,
            });
            (family_id, absolute_expires_at)
        }
    };
    let access_token = random_token().map_err(AccountsError::from)?;
    let refresh_token = random_token().map_err(AccountsError::from)?;
    let access_expires_at = now.saturating_add(ACCESS_TTL_SECONDS);
    data.access_tokens.push(AccessTokenRecord {
        token_hash: sha256_hex(access_token.as_bytes()),
        family_id: family_id.clone(),
        account: account_name.to_string(),
        expires_at: access_expires_at,
    });
    data.refresh_tokens.push(RefreshTokenRecord {
        token_hash: sha256_hex(refresh_token.as_bytes()),
        family_id: family_id.clone(),
        issued_at: now,
        burned_at: None,
    });
    Ok(IssuedSession {
        account_name: account_name.to_string(),
        access_token,
        refresh_token,
        family_id,
        access_expires_at_ms: access_expires_at.saturating_mul(1_000),
        refresh_expires_at_ms: absolute_expires_at.saturating_mul(1_000),
    })
}

/// Account names are case-insensitive and trimmed, everywhere, always —
/// the same normalization the app applies before sending.
fn normalize_name(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The shape of a name a member may give an invite to: after
/// normalization, non-empty, at most 64 bytes, and one word — no
/// whitespace or control characters inside it. (Founder seeding
/// via the CLI keeps its own counsel; this rule guards the
/// member-facing surface.)
fn validate_invitee_name(name: &str) -> Result<(), AccountsError> {
    if name.is_empty()
        || name.len() > 64
        || name.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(AccountsError::Policy(
            "A name is one word, and a short one.".to_string(),
        ));
    }
    Ok(())
}

/// 32 CSPRNG bytes, base64url — the one shape every secret in this
/// module (codes, tickets, tokens, nonces) takes.
fn random_token() -> AppResult<String> {
    let mut bytes = [0_u8; TOKEN_BYTES];
    fill(&mut bytes).map_err(|error| format!("Could not draw randomness: {error}"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn argon2() -> AppResult<Argon2<'static>> {
    let params = Params::new(ARGON_MEMORY_KIB, ARGON_ITERATIONS, ARGON_PARALLELISM, None)
        .map_err(|error| format!("Invalid Argon2id parameters: {error}"))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

fn hash_password(password: &str) -> AppResult<String> {
    let mut salt_bytes = [0_u8; 16];
    fill(&mut salt_bytes).map_err(|error| format!("Could not draw salt: {error}"))?;
    let salt = SaltString::encode_b64(&salt_bytes)
        .map_err(|error| format!("Could not encode salt: {error}"))?;
    let hash = argon2()?
        .hash_password(password.as_bytes(), &salt)
        .map_err(|error| format!("Argon2id hashing failed: {error}"))?;
    Ok(hash.to_string())
}

fn verify_password(password: &str, phc: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(phc) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

/// The one password rule (brief §4.2), enforced server-side; the app's
/// local copy of the same rule is a courtesy, this one is the wall.
/// Messages mirror the app's wording.
pub fn check_password_policy(candidate: &str, account_name: &str) -> Result<(), String> {
    let folded = candidate.to_lowercase();
    if candidate.chars().count() < PASSWORD_MIN_CHARS {
        return Err(format!("At least {PASSWORD_MIN_CHARS} characters."));
    }
    if candidate.chars().count() > PASSWORD_MAX_CHARS {
        return Err(format!("At most {PASSWORD_MAX_CHARS} characters."));
    }
    if PASSWORD_BLOCKLIST.contains(&folded.as_str()) {
        return Err("That word is too well known. Choose another.".to_string());
    }
    if folded == account_name {
        return Err("Not your own name. Choose another.".to_string());
    }
    Ok(())
}

/// Deliberately small RFC-5322-ish shape check — the same one the signup
/// queue uses; the backup mailbox's own provider bounces the truly
/// broken.
fn looks_like_email(candidate: &str) -> bool {
    let trimmed = candidate.trim();
    if trimmed.is_empty() || trimmed.len() > 320 || trimmed.contains(' ') {
        return false;
    }
    let Some((local, domain)) = trimmed.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// Base64 in any of the alphabets/paddings the app and CLI produce
/// (Android's default Base64 for the device key and signature,
/// base64url-no-pad for tokens and nonces). Strictness lives in the
/// hashes and signatures checked afterwards, not in the alphabet.
fn decode_b64_lenient(value: &str) -> Option<Vec<u8>> {
    let cleaned: String = value.chars().filter(|c| !c.is_whitespace()).collect();
    URL_SAFE_NO_PAD
        .decode(&cleaned)
        .or_else(|_| URL_SAFE.decode(&cleaned))
        .or_else(|_| STANDARD_NO_PAD.decode(&cleaned))
        .or_else(|_| STANDARD.decode(&cleaned))
        .ok()
}

/// Verifies an ECDSA P-256 / SHA-256 signature (ASN.1 DER, as Android's
/// `SHA256withECDSA` produces) against the device key the app
/// registered at activation. The app sends the X.509
/// SubjectPublicKeyInfo; ring's ECDSA verification wants the raw
/// uncompressed point, so the fixed 26-byte P-256 SPKI header is
/// stripped first (a bare 65-byte point is also accepted).
fn verify_device_signature(pubkey_b64: &str, message: &[u8], signature: &[u8]) -> bool {
    let Some(pubkey_bytes) = decode_b64_lenient(pubkey_b64) else {
        return false;
    };
    let Some(point) = ec_point_from_public_key(&pubkey_bytes) else {
        return false;
    };
    let key = UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, point);
    key.verify(message, signature).is_ok()
}

/// Extracts the 65-byte uncompressed EC point (0x04 || X || Y) from a
/// P-256 SubjectPublicKeyInfo, or returns a bare point unchanged.
fn ec_point_from_public_key(key: &[u8]) -> Option<&[u8]> {
    // 30 59 | 30 13 06 07 2a8648ce3d0201 06 08 2a8648ce3d030107 |
    // 03 42 00 -- everything before the point itself.
    const SPKI_P256_HEADER: [u8; 26] = [
        0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08,
        0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
    ];
    if key.len() == 65 && key[0] == 0x04 {
        return Some(key);
    }
    if key.len() == SPKI_P256_HEADER.len() + 65 && key[..26] == SPKI_P256_HEADER {
        return Some(&key[26..]);
    }
    None
}

/// Current Unix time in seconds; the store's clock, kept separate from
/// the routes' so the CLI and tests share it.
pub fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::{
        rand::SystemRandom,
        signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair},
    };

    // A throwaway P-256 keypair for the device-binding tests, generated
    // for this test suite only (openssl, 2026-11-28). PKCS8 for signing
    // with ring; SPKI is what the store registers as the device key.
    const TEST_PKCS8_B64: &str = "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg/H2+k0t1d9tmG8LocDQuHZWYmoDLElv2EwwPbiVH8lyhRANCAASkKYKVlAKKw0OR1wpBslgASon+JivFouppLqjf0IVAJjqFajuefGw0urLkPzJQXpxCiObmMuEz7nKI/F6FpdaL";
    const TEST_SPKI_B64: &str =
        "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";

    fn temp_store() -> (tempfile::TempDir, AccountsStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = load_accounts_store(Some(dir.path())).expect("store loads");
        (dir, store)
    }

    #[test]
    fn wake_secret_is_drawn_once_then_stable() {
        let (_dir, store) = temp_store();
        let now = 1_000;
        store.seed_account("dame", now).expect("seed");
        let first = store.wake_secret("dame").expect("drawn");
        assert!(!first.is_empty());
        let second = store.wake_secret("dame").expect("read back");
        assert_eq!(first, second, "the secret never redraws");
    }

    #[test]
    fn wake_secret_is_the_members_own_and_no_one_elses() {
        let (_dir, store) = temp_store();
        let now = 1_000;
        store.seed_account("dame", now).expect("seed dame");
        store.seed_account("knight", now).expect("seed knight");
        let dame = store.wake_secret("dame").expect("dame drawn");
        let knight = store.wake_secret("knight").expect("knight drawn");
        assert_ne!(dame, knight, "each member's topic seed is their own");
        assert_eq!(store.wake_secret("nobody"), None);
    }

    #[test]
    fn pins_stand_and_follow_the_member() {
        let (_dir, store) = temp_store();
        let now = 1_000;
        store.seed_account("dame", now).expect("seed");
        assert!(store.pins("dame").is_empty(), "no pins until tended");
        let mut pins = std::collections::BTreeMap::new();
        pins.insert(7u32, "com.example.maps".to_string());
        pins.insert(30u32, "org.example.messages".to_string());
        let saved = store.set_pins("dame", pins.clone(), now).expect("set");
        assert_eq!(saved, pins);
        assert_eq!(store.pins("dame"), pins);
        assert_eq!(store.pins("nobody"), Default::default());
    }

    #[test]
    fn pins_survive_a_store_reload() {
        let (dir, store) = temp_store();
        let now = 1_000;
        store.seed_account("dame", now).expect("seed");
        let mut pins = std::collections::BTreeMap::new();
        pins.insert(4u32, "com.example.camera".to_string());
        store.set_pins("dame", pins.clone(), now).expect("set");
        let reloaded = load_accounts_store(Some(dir.path())).expect("reload");
        assert_eq!(reloaded.pins("dame"), pins);
    }

    #[test]
    fn pins_refuse_the_centre_dus_post_and_non_names() {
        let (_dir, store) = temp_store();
        let now = 1_000;
        store.seed_account("dame", now).expect("seed");
        for (space, package) in [
            (33u32, "com.example.maps".to_string()),
            (22u32, "com.example.maps".to_string()),
            (0u32, "com.example.maps".to_string()),
            (7u32, "not a package".to_string()),
            (7u32, "".to_string()),
            (7u32, ".leading.dot".to_string()),
        ] {
            let mut pins = std::collections::BTreeMap::new();
            pins.insert(space, package);
            assert!(
                store.set_pins("dame", pins, now).is_err(),
                "space {space} must refuse"
            );
        }
        assert!(store.pins("dame").is_empty(), "a refused map writes nothing");
    }

    #[test]
    fn iptv_keeping_stands_and_follows_the_member() {
        let (_dir, store) = temp_store();
        let now = 1_000;
        store.seed_account("dame", now).expect("seed");
        assert!(store.iptv("dame").is_none(), "no keeping until set down");
        let keeping = IptvKeeping {
            source: Some(serde_json::json!({
                "kind": "xtream",
                "server": "http://tv.example:8080/",
                "username": "dame",
                "password": "a-long-provider-password",
                "extra": "must not ride along",
            })),
            favorites: vec!["live/101".to_string(), "vod/55".to_string(), "live/101".to_string()],
        };
        let saved = store.set_iptv("dame", Some(keeping), now).expect("set");
        let saved = saved.expect("kept");
        // The source is rebuilt from exactly its kind's fields, the
        // server's trailing slash trimmed, favourites deduped.
        assert_eq!(
            saved.source,
            Some(serde_json::json!({
                "kind": "xtream",
                "server": "http://tv.example:8080",
                "username": "dame",
                "password": "a-long-provider-password",
            }))
        );
        assert_eq!(saved.favorites, vec!["live/101".to_string(), "vod/55".to_string()]);
        assert_eq!(store.iptv("dame"), Some(saved));
        assert!(store.iptv("nobody").is_none());
        // Putting it down clears it whole.
        let cleared = store.set_iptv("dame", None, now).expect("clear");
        assert!(cleared.is_none());
        assert!(store.iptv("dame").is_none());
    }

    #[test]
    fn iptv_keeping_survives_a_store_reload() {
        let (dir, store) = temp_store();
        let now = 1_000;
        store.seed_account("dame", now).expect("seed");
        let keeping = IptvKeeping {
            source: Some(serde_json::json!({"kind": "m3u", "url": "https://tv.example/list.m3u"})),
            favorites: vec!["https://tv.example/stream/1".to_string()],
        };
        store.set_iptv("dame", Some(keeping.clone()), now).expect("set");
        let reloaded = load_accounts_store(Some(dir.path())).expect("reload");
        assert_eq!(reloaded.iptv("dame"), Some(keeping));
    }

    #[test]
    fn iptv_keeping_refuses_what_the_website_would_refuse() {
        let (_dir, store) = temp_store();
        let now = 1_000;
        store.seed_account("dame", now).expect("seed");
        let bad_sources = [
            serde_json::json!({"kind": "m3u-text", "text": "#EXTM3U"}),
            serde_json::json!({"kind": "xtream", "server": "http://user:pass@tv.example", "username": "d", "password": "p"}),
            serde_json::json!({"kind": "xtream", "server": "ftp://tv.example", "username": "d", "password": "p"}),
            serde_json::json!({"kind": "xtream", "server": "http://tv.example", "username": "d", "password": ""}),
            serde_json::json!({"kind": "m3u", "url": "not an address"}),
            serde_json::json!({"kind": "other"}),
        ];
        for source in bad_sources {
            let keeping = IptvKeeping { source: Some(source), favorites: vec![] };
            assert!(
                store.set_iptv("dame", Some(keeping), now).is_err(),
                "a source the website refuses is refused here"
            );
        }
        let many = IptvKeeping {
            source: None,
            favorites: (0..513).map(|i| format!("live/{i}")).collect(),
        };
        assert!(store.set_iptv("dame", Some(many), now).is_err(), "the favourites bound stands");
        assert!(store.iptv("dame").is_none(), "a refused keeping writes nothing");
    }

    #[test]
    fn wake_secret_survives_a_store_reload() {
        let (dir, store) = temp_store();
        let now = 1_000;
        store.seed_account("dame", now).expect("seed");
        let drawn = store.wake_secret("dame").expect("drawn");
        let reloaded = load_accounts_store(Some(dir.path())).expect("reload");
        assert_eq!(reloaded.wake_secret("dame"), Some(drawn));
    }

    fn sign(nonce_b64: &str) -> String {
        let pkcs8 = STANDARD.decode(TEST_PKCS8_B64).expect("pkcs8");
        let nonce = URL_SAFE_NO_PAD.decode(nonce_b64).expect("nonce");
        let rng = SystemRandom::new();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &pkcs8, &rng)
            .expect("keypair");
        let signature = pair.sign(&rng, &nonce).expect("sign");
        URL_SAFE_NO_PAD.encode(signature.as_ref())
    }

    fn activate_fully(store: &AccountsStore, now: u64) -> IssuedSession {
        store.seed_account("dame", now).expect("seed");
        let code = store.issue_code("dame", now).expect("code");
        let ticket = store.begin_activation("dame", &code, now).expect("ticket");
        store
            .complete_activation(
                &ticket,
                "a long and winding passphrase",
                "dame@example.com",
                TEST_SPKI_B64,
                None,
                now,
            )
            .expect("complete")
    }

    #[test]
    fn activation_code_is_single_use_and_never_a_password() {
        let (_dir, store) = temp_store();
        let now = 1_000_000;
        store.seed_account("dame", now).expect("seed");
        let code = store.issue_code("dame", now).expect("code");

        let ticket = store
            .begin_activation("dame", &code, now)
            .expect("first use redeems");
        // Second use of the same code: rejected.
        assert!(matches!(
            store.begin_activation("dame", &code, now),
            Err(AccountsError::Rejected)
        ));
        // The code is not a login password, before or after activation.
        assert!(matches!(
            store.login("dame", &code, now),
            Err(AccountsError::Rejected)
        ));
        let session = store
            .complete_activation(
                &ticket,
                "a long and winding passphrase",
                "dame@example.com",
                TEST_SPKI_B64,
                None,
                now,
            )
            .expect("completion");
        assert!(store.authenticate_access(&session.access_token, now).is_some());
        // The ticket is single-use too.
        assert!(matches!(
            store.complete_activation(
                &ticket,
                "a long and winding passphrase",
                "dame@example.com",
                TEST_SPKI_B64,
                None,
                now,
            ),
            Err(AccountsError::Rejected)
        ));
    }

    fn activate_named(store: &AccountsStore, name: &str, now: u64) -> IssuedSession {
        store.seed_account(name, now).expect("seed");
        let code = store.issue_code(name, now).expect("code");
        let ticket = store.begin_activation(name, &code, now).expect("ticket");
        store
            .complete_activation(
                &ticket,
                "a long and winding passphrase",
                &format!("{name}@example.com"),
                TEST_SPKI_B64,
                None,
                now,
            )
            .expect("complete")
    }

    #[test]
    fn a_member_invite_plants_a_pending_account_whose_code_opens_the_door() {
        let (_dir, store) = temp_store();
        let now = 3_000_000;
        activate_named(&store, "knight", now);

        let issued = store.issue_invite("knight", "Alyssa", now).expect("invite");
        assert_eq!(issued.invitee, "alyssa");
        {
            let data = store.inner.lock().expect("lock");
            let invitee = data.account("alyssa").expect("invitee exists");
            assert_eq!(invitee.state, AccountState::Pending);
            assert_eq!(invitee.invited_by.as_deref(), Some("knight"));
            assert!(data.audit.iter().any(|entry| {
                entry.event == "account.invited"
                    && entry.account == "alyssa"
                    && entry.actor == "knight"
            }));
        }
        // Her code opens the door like any other.
        assert!(store.begin_activation("alyssa", &issued.code, now).is_ok());
    }

    #[test]
    fn three_invites_is_the_whole_of_a_members_giving() {
        let (_dir, store) = temp_store();
        let now = 3_100_000;
        // The inviter himself was founder-seeded: that seeding is
        // not an invite and spends nothing of anyone's giving.
        activate_named(&store, "knight", now);
        store.issue_invite("knight", "one", now).expect("first");
        store.issue_invite("knight", "two", now).expect("second");
        store.issue_invite("knight", "three", now).expect("third");
        assert!(matches!(
            store.issue_invite("knight", "four", now),
            Err(AccountsError::Policy(_))
        ));
    }

    #[test]
    fn invite_counts_start_full_and_spend_with_each_invite() {
        let (_dir, store) = temp_store();
        let now = 3_150_000;
        activate_named(&store, "knight", now);
        assert_eq!(
            store.invite_counts("knight"),
            Some((0, Some(MAX_MEMBER_INVITES)))
        );
        store.issue_invite("knight", "one", now).expect("first");
        assert_eq!(store.invite_counts("knight"), Some((1, Some(2))));
        store.issue_invite("knight", "two", now).expect("second");
        assert_eq!(store.invite_counts("knight"), Some((2, Some(1))));
        store.issue_invite("knight", "three", now).expect("third");
        assert_eq!(store.invite_counts("knight"), Some((3, Some(0))));
        // A refused fourth invite spends nothing further.
        assert!(store.issue_invite("knight", "four", now).is_err());
        assert_eq!(store.invite_counts("knight"), Some((3, Some(0))));
        // The count is the inviter's own: the invitee has given none.
        assert_eq!(
            store.invite_counts("one"),
            Some((0, Some(MAX_MEMBER_INVITES)))
        );
    }

    #[test]
    fn founder_seeding_spends_nobodys_invites() {
        let (_dir, store) = temp_store();
        let now = 3_160_000;
        activate_named(&store, "knight", now);
        // The founder plants dame by CLI seed, as at the founding:
        // the seeding is not an invite, so it is counted for no one —
        // not as knight's giving, and dame's own giving is untouched.
        store.seed_account("dame", now).expect("seed");
        assert_eq!(
            store.invite_counts("knight"),
            Some((0, Some(MAX_MEMBER_INVITES)))
        );
        assert_eq!(
            store.invite_counts("dame"),
            Some((0, Some(MAX_MEMBER_INVITES)))
        );
    }

    #[test]
    fn invite_counts_for_a_stranger_are_none() {
        let (_dir, store) = temp_store();
        assert_eq!(store.invite_counts("ghost"), None);
    }

    #[test]
    fn a_founding_members_giving_has_no_number() {
        let (_dir, store) = temp_store();
        let now = 3_170_000;
        activate_named(&store, "knight", now);
        assert!(store.mark_founding("knight", now).expect("mark"));
        assert_eq!(store.invite_counts("knight"), Some((0, None)));
        // Past the member cap, and then some: no refusal for count.
        for name in ["one", "two", "three", "four", "five"] {
            store
                .issue_invite("knight", name, now)
                .expect("founding invite");
        }
        assert_eq!(store.invite_counts("knight"), Some((5, None)));
    }

    #[test]
    fn activation_records_the_inviter_as_backup_holder() {
        let (_dir, store) = temp_store();
        let now = 3_200_000;
        activate_named(&store, "knight", now);
        // A founder-seeded account has no inviter and no holder.
        assert_eq!(store.backup_holder("knight"), None);

        let issued = store.issue_invite("knight", "squire", now).expect("invite");
        let ticket = store
            .begin_activation("squire", &issued.code, now)
            .expect("ticket");
        store
            .complete_activation(
                &ticket,
                "a long and winding passphrase",
                "squire@example.com",
                TEST_SPKI_B64,
                None,
                now,
            )
            .expect("complete");
        assert_eq!(store.backup_holder("squire").as_deref(), Some("knight"));
        let data = store.inner.lock().expect("lock");
        assert!(data.audit.iter().any(|entry| {
            entry.event == "backup.holder_recorded"
                && entry.account == "squire"
                && entry.actor == "knight"
        }));
    }

    #[test]
    fn a_deliberate_holder_record_is_never_overwritten_by_activation() {
        let (_dir, store) = temp_store();
        let now = 3_300_000;
        activate_named(&store, "knight", now);
        activate_named(&store, "dame", now);
        let issued = store.issue_invite("knight", "squire", now).expect("invite");
        // The founder records dame as squire's holder before
        // squire ever activates; the automatic wire must not
        // replace a deliberate record.
        assert!(store.set_backup_holder("squire", "dame", now).expect("set"));
        let ticket = store
            .begin_activation("squire", &issued.code, now)
            .expect("ticket");
        store
            .complete_activation(
                &ticket,
                "a long and winding passphrase",
                "squire@example.com",
                TEST_SPKI_B64,
                None,
                now,
            )
            .expect("complete");
        assert_eq!(store.backup_holder("squire").as_deref(), Some("dame"));
    }

    #[test]
    fn set_backup_holder_is_deliberate_audited_and_validated() {
        let (_dir, store) = temp_store();
        let now = 3_400_000;
        activate_named(&store, "knight", now);
        activate_named(&store, "dame", now);
        assert!(store.set_backup_holder("dame", "knight", now).expect("set"));
        assert_eq!(store.backup_holder("dame").as_deref(), Some("knight"));
        // The same record again: no change, no second audit.
        assert!(!store.set_backup_holder("dame", "knight", now).expect("again"));
        // Nobody holds their own backup; ghosts hold nothing.
        assert!(store.set_backup_holder("dame", "dame", now).is_err());
        assert!(store.set_backup_holder("dame", "ghost", now).is_err());
        assert!(store.set_backup_holder("ghost", "knight", now).is_err());
        let data = store.inner.lock().expect("lock");
        let sets = data
            .audit
            .iter()
            .filter(|e| e.event == "backup.holder_set")
            .count();
        assert_eq!(sets, 1);
    }

    #[test]
    fn marking_founding_is_deliberate_and_audited() {
        let (_dir, store) = temp_store();
        let now = 3_180_000;
        store.seed_account("knight", now).expect("seed");
        assert!(store.mark_founding("knight", now).expect("first mark"));
        // A second mark changes nothing and claims nothing.
        assert!(!store.mark_founding("knight", now).expect("second mark"));
        assert!(store.mark_founding("ghost", now).is_err());
        let data = store.inner.lock().expect("lock");
        let marks: Vec<_> = data
            .audit
            .iter()
            .filter(|entry| entry.event == "account.founding")
            .collect();
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].account, "knight");
        assert_eq!(marks[0].actor, "founder");
    }

    #[test]
    fn only_the_entered_may_invite_and_names_must_be_free_and_well_formed() {
        let (_dir, store) = temp_store();
        let now = 3_200_000;
        store.seed_account("pending-pete", now).expect("seed");
        assert!(matches!(
            store.issue_invite("pending-pete", "newcomer", now),
            Err(AccountsError::Policy(_))
        ));
        assert!(matches!(
            store.issue_invite("ghost", "newcomer", now),
            Err(AccountsError::Rejected)
        ));
        activate_named(&store, "knight", now);
        for bad in ["", "  ", "two words", "knight"] {
            assert!(
                matches!(
                    store.issue_invite("knight", bad, now),
                    Err(AccountsError::Policy(_))
                ),
                "invite of {bad:?} should be refused by policy"
            );
        }
    }

    #[test]
    fn accounts_written_before_invites_load_without_an_inviter() {
        let account: Account = serde_json::from_str(
            r#"{"name":"old-timer","state":"pending","password_hash":null,
                "backup_email":null,"device_pubkey":null,"created_at":7}"#,
        )
        .expect("old account loads");
        assert_eq!(account.invited_by, None);
        assert!(!account.founding);
    }

    #[test]
    fn refresh_rotates_and_burned_token_reuse_kills_the_family() {
        let (_dir, store) = temp_store();
        let now = 2_000_000;
        let first = activate_fully(&store, now);

        let nonce = store
            .refresh_challenge(&first.refresh_token, now)
            .expect("challenge");
        let second = store
            .refresh(&first.refresh_token, &nonce, &sign(&nonce), now)
            .expect("refresh");
        assert_eq!(first.family_id, second.family_id);
        assert_ne!(first.refresh_token, second.refresh_token);

        // The successor works...
        let nonce = store
            .refresh_challenge(&second.refresh_token, now)
            .expect("challenge 2");
        let third = store
            .refresh(&second.refresh_token, &nonce, &sign(&nonce), now)
            .expect("refresh 2");

        // ...but replaying a burned token revokes the whole family,
        // including the freshest token.
        assert!(matches!(
            store.refresh_challenge(&first.refresh_token, now),
            Err(AccountsError::Rejected)
        ));
        assert!(matches!(
            store.refresh_challenge(&third.refresh_token, now),
            Err(AccountsError::Rejected)
        ));
        assert!(
            store
                .authenticate_access(&third.access_token, now)
                .is_none()
        );
    }

    #[test]
    fn refresh_requires_the_device_signature() {
        let (_dir, store) = temp_store();
        let now = 3_000_000;
        let session = activate_fully(&store, now);
        let nonce = store
            .refresh_challenge(&session.refresh_token, now)
            .expect("challenge");
        // A signature over the wrong bytes does not open the door, and
        // the challenge is spent: a fresh one must be requested.
        let wrong = sign("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
        assert!(matches!(
            store.refresh(&session.refresh_token, &nonce, &wrong, now),
            Err(AccountsError::Rejected)
        ));
        assert!(matches!(
            store.refresh(&session.refresh_token, &nonce, &sign(&nonce), now),
            Err(AccountsError::Rejected)
        ));
        let nonce = store
            .refresh_challenge(&session.refresh_token, now)
            .expect("fresh challenge");
        assert!(
            store
                .refresh(&session.refresh_token, &nonce, &sign(&nonce), now)
                .is_ok()
        );
    }

    #[test]
    fn login_throttle_locks_and_founder_rearm_restores() {
        let (_dir, store) = temp_store();
        let now = 4_000_000;
        let _ = activate_fully(&store, now);
        // Attempts spaced past every delay/lock window, so each one is a
        // fresh recorded failure: the tenth locks the account for 1 h.
        let mut last = now;
        for attempt in 0..LOCK_FAILURES {
            last = now + u64::from(attempt) * 4_000;
            assert!(matches!(
                store.login("dame", "wrong password entirely", last),
                Err(AccountsError::Rejected)
            ));
        }
        // Locked now: even the right password waits.
        assert!(matches!(
            store.login("dame", "a long and winding passphrase", last + 100),
            Err(AccountsError::Throttled { .. })
        ));
        store.rearm("dame", last + 101).expect("rearm");
        assert!(
            store
                .login("dame", "a long and winding passphrase", last + 101)
                .is_ok()
        );
    }

    #[test]
    fn device_signature_roundtrip() {
        let nonce = random_token().expect("nonce");
        let sig = sign(&nonce);
        let nonce_bytes = decode_b64_lenient(&nonce).expect("nonce bytes");
        let sig_bytes = decode_b64_lenient(&sig).expect("sig bytes");
        assert!(
            verify_device_signature(TEST_SPKI_B64, &nonce_bytes, &sig_bytes),
            "roundtrip failed: nonce={nonce} sig={sig}"
        );
    }

    #[test]
    fn password_policy_matches_the_brief() {
        assert!(check_password_policy("short", "dame").is_err());
        assert!(check_password_policy("klaus", "dame").is_err());
        assert!(check_password_policy("Klaus", "dame").is_err());
        assert!(check_password_policy("dame", "dame").is_err());
        assert!(check_password_policy("a long and winding passphrase", "dame").is_ok());
    }

    #[test]
    fn tongue_starts_unspoken_and_a_valid_code_sticks() {
        let (_dir, store) = temp_store();
        let now = 5_000_000;
        let _ = activate_fully(&store, now);
        // Unanswered until the member speaks: the account exists, the
        // tongue does not. A stranger's name has neither.
        assert_eq!(store.tongue("dame"), Some(None));
        assert_eq!(store.tongue("nobody"), None);
        store.set_tongue("dame", "es", now).expect("set tongue");
        assert_eq!(store.tongue("dame"), Some(Some("es".to_string())));
        // Every one of the seven is accepted, Selwa last and included.
        for code in TONGUES {
            store.set_tongue("dame", code, now).expect("set tongue");
            assert_eq!(store.tongue("dame"), Some(Some(code.to_string())));
        }
    }

    #[test]
    fn tongue_refuses_unknown_codes_and_leaves_other_members_alone() {
        let (dir, store) = temp_store();
        let now = 5_100_000;
        let _ = activate_fully(&store, now);
        store.seed_account("knight", now).expect("seed knight");
        assert!(matches!(
            store.set_tongue("dame", "klingon", now),
            Err(AccountsError::Policy(_))
        ));
        assert!(matches!(
            store.set_tongue("dame", "", now),
            Err(AccountsError::Policy(_))
        ));
        // A refused code writes nothing.
        assert_eq!(store.tongue("dame"), Some(None));
        store.set_tongue("dame", "selwa", now).expect("set tongue");
        // Dame's answer is hers alone.
        assert_eq!(store.tongue("knight"), Some(None));
        assert_eq!(store.tongue("dame"), Some(Some("selwa".to_string())));
        // And it survives a reload from disk.
        let reloaded = load_accounts_store(Some(dir.path())).expect("reload");
        assert_eq!(reloaded.tongue("dame"), Some(Some("selwa".to_string())));
    }
}
