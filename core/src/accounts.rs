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

mod pass;
pub use pass::{
    PERSONA_PASS_TTL_SECONDS, Pass, PassRow, SHORT_CODE_MAX_TRIES, SHORT_CODE_TTL_SECONDS,
};
mod troll;
pub use troll::{MAX_NEW_TROLLS_PER_DAY, MAX_UNSAVED_TROLLS};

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
const DISABLE_LOCK_SECONDS: u64 = 60 * 60;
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
    "maxwell",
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
    /// The member may not use this road at all — a family/kid-class
    /// account at a bond road or the Meet pass (MEET-COURTING-
    /// PROPOSAL §§2, 6: adults only, no exceptions). Not a malformed
    /// request but a closed door; the routes answer it 403.
    Forbidden(String),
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
    /// The name a person sees: the saved name, else the key.
    pub display_name: String,
    /// True while the account is an unsaved troll.
    pub troll: bool,
    /// The device this session rides (LOG IN ONCE, item (g)):
    /// the registered device whose key refresh signatures are
    /// verified against. `None` only for sessions minted before
    /// devices were recorded.
    pub device_id: Option<String>,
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
            // The old shape set `disabled = true` here — a permanent
            // lockout anyone on the internet could inflict on any
            // member by failing 20 logins. Remote failures now earn
            // a long, renewing lockout instead; `disabled` is set
            // only by a deliberate founder action, never by failures.
            self.locked_until = now.saturating_add(DISABLE_LOCK_SECONDS);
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
    /// The permanent key: every store files the member's things
    /// under it, so it is never renamed (see `accounts/troll.rs`).
    name: String,
    state: AccountState,
    /// An unsaved troll: no name or password chosen yet.
    #[serde(default)]
    troll: bool,
    /// Began as a troll and holds no seat from a pass: no invites.
    #[serde(default)]
    unseated: bool,
    /// The name chosen when a troll was saved.
    #[serde(default)]
    saved_name: Option<String>,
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
    /// The member's phone number keeping (Run #14; see
    /// [`PhoneRecord`]). Absent in every account written before
    /// phone numbers existed, and for every member who has not
    /// added one.
    #[serde(default)]
    phone: Option<PhoneRecord>,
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
    /// The member's shop keeping (PULSE.md §2, §6): one shop —
    /// a sign, a door, and the listings — kept on the member's
    /// own Core, exactly like the Channels keeping. The orders
    /// and announcements the shop gathers rest in the shops
    /// store (`crate::shop`); what rests here is the keeping
    /// itself. Absent in every account written before shops
    /// existed.
    #[serde(default)]
    shop: Option<ShopKeeping>,
    /// The shops this member's Pulse follows (PULSE.md §1, §6):
    /// member names, or a troll mask spoken as `troll:<mask>`.
    /// Following is the member's own act, set whole, revocable
    /// at any moment. Empty in every account written before the
    /// Pulse existed.
    #[serde(default)]
    pulse_follows: Vec<String>,
    /// The member's Meet photo (founder rule, 2026-11-30): the
    /// path, on this node's pictures shelf, of the one picture
    /// that stands as their photo in Meet. Served sharp only
    /// under the ladder in `crate::meet_photo` — to the member
    /// themselves always, to another member only once the pair
    /// has exchanged the threshold of Talk messages; before
    /// that, every road serves the server's mosaicked
    /// derivative and the sharp bytes never leave the Core.
    /// Absent in every account written before Meet photos
    /// stood, and for every member who has not chosen one.
    #[serde(default)]
    meet_photo: Option<String>,
    /// A formal warning standing on this member (MODERATION.md
    /// §2.5): a decided warning case at the Round Table, recorded
    /// here by the verdict's execution so the member's own face
    /// shows it plainly. Absent until a warning is decided, and
    /// in every account written before demotion existed.
    #[serde(default)]
    warning: Option<WarningMark>,
    /// The demotion mask standing on this member (MODERATION.md
    /// §2.5): a decided demotion case at the Round Table. The
    /// member keeps every feature; their public life is held
    /// for the Table's placement while it stands. Absent until
    /// a demotion is decided, and in every account written
    /// before demotion existed.
    #[serde(default)]
    demotion: Option<Demotion>,
    /// A freeze standing on this member (MODERATION.md): a
    /// decided Hunt case's execution, recorded here by the
    /// verdict's execution — the member's hand is stilled
    /// while it stands. Absent until a freeze is decided, and
    /// in every account written before freezes existed.
    #[serde(default)]
    frozen: Option<FrozenMark>,
    /// A ban standing on this member (MODERATION.md): a
    /// decided Hunt case's execution. A banned account
    /// authenticates as nothing at all. Absent until a ban is
    /// decided, and in every account written before bans
    /// existed.
    #[serde(default)]
    banned: Option<BanMark>,
    /// A family/kid-class account (MEET-COURTING-PROPOSAL §§1, 6:
    /// Meet is adults-only, and family accounts have no road into
    /// it or into a bond — refused at every bond road and at the
    /// pass). The account record carried no class mark before the
    /// bond; like every other mark on this record (founding, hunt
    /// duty) this one is set only by the founder's hand
    /// (`accounts family <name>`). `false` for every account
    /// written before the bond existed, and for every ordinary
    /// member.
    #[serde(default)]
    family: bool,
    /// The member's standing bond (MEET-COURTING-PROPOSAL §6):
    /// two keys, always — the matching record rests on the
    /// partner's account naming this member back, and it exists
    /// only because both said yes. Absent in every account
    /// written before the bond existed.
    #[serde(default)]
    bond: Option<Bond>,
    /// A bond ask standing open on this account (§6), mirrored on
    /// the other member's record pointing back. Absent when no
    /// ask stands, and in every account written before the bond.
    #[serde(default)]
    bond_ask: Option<StandingAsk>,
    /// This member's proposal history (§7): every proposal made
    /// inside their bonds, standing and answered alike, each
    /// record mirrored on the partner's account. Read by no one
    /// but the two of them, through their own bond standing.
    #[serde(default)]
    proposals: Vec<ProposalRecord>,
    /// The asks this member made that were refused (§6), with
    /// when: the 33-day re-asking wait reads from these. Private
    /// to this record; a refusal leaves nothing public.
    #[serde(default)]
    bond_ask_refusals: Vec<BondRefusal>,
    /// The member's registered devices (LOG IN ONCE, item (g)):
    /// every device that may hold a session for this account.
    /// Empty in every account written before devices existed —
    /// reads derive the one live device from `device_pubkey`
    /// (see `live_devices`), and the first genuine mutation
    /// materializes it here. Never written on load.
    #[serde(default)]
    devices: Vec<DeviceRecord>,
    /// The family link (KIDS-MODE.md §1.1, §10): a kid account
    /// is born linked to its parent(s), or it is not born. A
    /// LIST of parents from the first commit — two households
    /// are the founder's own family's shape (§9.3). Absent on
    /// every grown account and every account written before
    /// the link existed (the founding pair included).
    #[serde(default)]
    family_link: Option<FamilyLink>,
    /// When this member graduated out of the family version
    /// (KIDS-MODE.md §7): the link itself is gone by then —
    /// this stamp is all that remains of it on the record.
    #[serde(default)]
    graduated_at: Option<u64>,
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
    let kind = object
        .get("kind")
        .and_then(|v| v.as_str())
        .ok_or_else(refuse)?;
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
            if username.is_empty()
                || username.len() > 120
                || password.is_empty()
                || password.len() > 200
            {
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
/// A member's phone number keeping (Run #14): the number
/// itself, whether it stands verified, and — only while a
/// check is open — the SHA-256 of the code that was sent and
/// how many tries it has left. The full number is private by
/// nature: it is served only to the member's own session on
/// their own settings read (see `crate::phone`), and never
/// rides any list, search, or other member's payload.
pub struct PhoneRecord {
    /// The number as the member gave it, trimmed (E.164 shape,
    /// checked in `crate::phone` before it ever lands here).
    pub number: String,
    /// True once the member proved the number by answering
    /// the code that was sent to it.
    pub verified: bool,
    /// SHA-256 hex of the standing verification code; `None`
    /// when no check is open (never started, answered, or used
    /// up). The code itself is never stored.
    #[serde(default)]
    pub code_hash: Option<String>,
    /// Wrong-code tries against the standing code. At
    /// [`PHONE_CODE_MAX_ATTEMPTS`] the code is burned and the
    /// member must ask for a new one.
    #[serde(default)]
    pub attempts: u32,
    /// When the standing code was sent (unix seconds).
    #[serde(default)]
    pub sent_at: u64,
}

/// Wrong-code tries a single verification code survives
/// (Run #14): the fifth wrong answer burns the code.
pub const PHONE_CODE_MAX_ATTEMPTS: u32 = 5;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct IptvKeeping {
    #[serde(default)]
    pub source: Option<serde_json::Value>,
    #[serde(default)]
    pub favorites: Vec<String>,
}

/// What a listing is (PULSE.md §2): a made or held object, work
/// the seller does, or a print fulfilled by the seller's own
/// print shop.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ListingKind {
    Thing,
    Making,
    Print,
}

/// One offering on a shop's shelf (PULSE.md §2, §6). The price
/// is the seller's own, in cents — 0 is a gift and says so.
/// `printful` is the seller-private fulfillment note: it rests
/// on the keeper's own record, is stripped from every public
/// view of the shop, and reaches no buyer ever.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Listing {
    pub id: String,
    pub title: String,
    pub words: String,
    pub price_cents: u64,
    pub kind: ListingKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub printful: Option<String>,
}

/// A member's shop keeping (PULSE.md §2, §6): the sign over the
/// door, whether the door stands open, and the listings on the
/// shelf (at most 33).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ShopKeeping {
    pub sign: String,
    pub open: bool,
    #[serde(default)]
    pub listings: Vec<Listing>,
    /// How the seller likes to be paid, in their own words
    /// (app-gaps brief 6b): free text the buyer reads on the shop
    /// page and on their order once the seller has agreed. Never
    /// a payment path — Macksie holds no till and takes no cut.
    #[serde(default)]
    pub pay_words: Option<String>,
}

/// A formal warning standing on a member (MODERATION.md §2.5):
/// the case that spoke it, and when.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct WarningMark {
    pub case_id: u64,
    pub at: u64,
}

/// The demotion mask standing on a member (MODERATION.md §2.5):
/// the case that set it, the warning case it cited, and when.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Demotion {
    pub case_id: u64,
    pub warning_case_id: u64,
    pub at: u64,
}

/// A freeze standing on a member (MODERATION.md): the case
/// that set it, the hand that carried it out, and when.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct FrozenMark {
    pub case_id: u64,
    pub by: String,
    pub at: u64,
}

/// A ban standing on a member (MODERATION.md): the case that
/// spoke it, and when.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct BanMark {
    pub case_id: u64,
    pub at: u64,
}

/// What kind of screen a device is (LOG IN ONCE, item (g)).
/// The class is a label the joining device gives itself; it
/// carries no authority — the key is the authority.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceClass {
    Phone,
    Desktop,
    Tv,
    #[default]
    Other,
}

impl DeviceClass {
    pub fn parse(raw: &str) -> Option<DeviceClass> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "phone" => Some(DeviceClass::Phone),
            "desktop" => Some(DeviceClass::Desktop),
            "tv" => Some(DeviceClass::Tv),
            "other" => Some(DeviceClass::Other),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            DeviceClass::Phone => "phone",
            DeviceClass::Desktop => "desktop",
            DeviceClass::Tv => "tv",
            DeviceClass::Other => "other",
        }
    }
}

/// One registered device on an account (LOG IN ONCE, item (g)):
/// the EC public key a session family rides, in the same
/// base64 X.509 SPKI encoding activation registers. `added_by`
/// is "activation", "password", "cli", or the id of the device
/// that granted this one's join. A revoked device holds no
/// session and can grant nothing.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct DeviceRecord {
    pub id: String,
    pub key: String,
    #[serde(default)]
    pub class: DeviceClass,
    pub name: String,
    pub added_at: u64,
    pub added_by: String,
    #[serde(default)]
    pub last_seen_at: u64,
    #[serde(default)]
    pub revoked: bool,
}

/// One parent's link on a kid account (KIDS-MODE.md §9.3):
/// the parent, and when they attested the relationship —
/// the attestation IS the age assurance (§9.1), so it is
/// recorded, never assumed.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ParentLink {
    pub parent: String,
    pub attested_at: u64,
}

/// The family link on a kid account (KIDS-MODE.md §1.1):
/// born linked, plural parents from the first commit, one
/// named shop-parent (§6), and a graduation that takes two
/// hands — a linked parent sets it pending, the young member
/// accepts it (§7).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct FamilyLink {
    pub linked_parents: Vec<ParentLink>,
    pub birth_year: u32,
    pub shop_parent: String,
    pub created_at: u64,
    #[serde(default)]
    pub graduation_pending_by: Option<String>,
}

/// One linked child as a parent reads them (`GET family`).
#[derive(Clone, Debug, Serialize)]
pub struct FamilyChildView {
    pub child: String,
    pub birth_year: u32,
    pub shop_parent: String,
    pub linked_parents: Vec<String>,
    pub graduation_pending_by: Option<String>,
}

/// A member's whole family standing (`GET family`): the
/// children they are linked to as a parent, and their own
/// link when they stand as someone's child. Either side may
/// be empty — most members have neither.
#[derive(Clone, Debug, Serialize)]
pub struct FamilyView {
    pub children: Vec<FamilyChildView>,
    pub own_link: Option<FamilyLink>,
}

/// The device id a key answers to: `dev-` + the first 12 hex
/// of the key's SHA-256. Derived, never chosen, so the
/// activation device an old record implies has the same id
/// on every read.
fn device_id_for_key(key: &str) -> String {
    format!("dev-{}", &sha256_hex(key.as_bytes())[..12])
}

/// The one device an old record still holds: its activation
/// key, presented as a live device (LOG IN ONCE migration).
fn derived_device(account: &Account) -> Option<DeviceRecord> {
    let key = account.device_pubkey.clone()?;
    Some(DeviceRecord {
        id: device_id_for_key(&key),
        key,
        class: DeviceClass::Other,
        name: "First device".to_string(),
        added_at: account.created_at,
        added_by: "activation".to_string(),
        last_seen_at: 0,
        revoked: false,
    })
}

/// Every device the account holds, the derived activation
/// device standing in when none are recorded yet.
fn all_devices(account: &Account) -> Vec<DeviceRecord> {
    if !account.devices.is_empty() {
        return account.devices.clone();
    }
    derived_device(account).into_iter().collect()
}

/// The account's live (non-revoked) devices.
fn live_devices(account: &Account) -> Vec<DeviceRecord> {
    all_devices(account)
        .into_iter()
        .filter(|device| !device.revoked)
        .collect()
}

/// Writes the derived activation device onto the record.
/// Called only inside a genuine mutation — never on load,
/// never on a plain read (accounts.json discipline).
fn materialize_devices(account: &mut Account) {
    if account.devices.is_empty()
        && let Some(device) = derived_device(account)
    {
        account.devices.push(device);
    }
}

/// The ONE family check (KIDS-MODE.md §10): the founder-set
/// class mark OR a family link standing on the record. Every
/// family gate consults this and nothing else.
fn account_is_family(account: &Account) -> bool {
    account.family || account.family_link.is_some()
}

/// The whole-shop validation (PULSE.md §6): a shop is set whole
/// or not at all, and a refused shop writes nothing. The bounds
/// are the wire spec's own — sign ≤60, listings ≤33, each
/// listing's id ≤40 and unique in the shop, title ≤80, words
/// ≤600, the fulfillment note ≤120.
fn validate_shop(keeping: &ShopKeeping) -> AccountsResult<()> {
    let refuse = |words: &str| AccountsError::Policy(words.to_string());
    let chars = |text: &str| text.chars().count();
    if keeping.sign.trim().is_empty() || chars(&keeping.sign) > 60 {
        return Err(refuse("a shop's sign is spoken in at most 60 letters"));
    }
    if keeping.listings.len() > 33 {
        return Err(refuse("a shop's shelf holds at most 33 listings"));
    }
    if let Some(words) = &keeping.pay_words
        && words.chars().count() > 280
    {
        return Err(refuse(
            "the payment words run to at most 280 letters — a line or two, in your own words",
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    for listing in &keeping.listings {
        if listing.id.is_empty() || chars(&listing.id) > 40 || !seen.insert(listing.id.clone()) {
            return Err(refuse(
                "each listing needs its own name of at most 40 letters",
            ));
        }
        if listing.title.trim().is_empty() || chars(&listing.title) > 80 {
            return Err(refuse("a listing's title is spoken in at most 80 letters"));
        }
        if chars(&listing.words) > 600 {
            return Err(refuse("a listing's words run to at most 600 letters"));
        }
        if let Some(note) = &listing.printful
            && chars(note) > 120
        {
            return Err(refuse(
                "a fulfillment note is spoken in at most 120 letters",
            ));
        }
    }
    Ok(())
}

/// How long an unanswered bond ask stands before it fades
/// (MEET-COURTING-PROPOSAL §6): 33 days — long enough to think,
/// short enough that a silence is not a life sentence. Expiry is
/// read-time: a faded ask is no ask.
pub const BOND_ASK_TTL_SECONDS: u64 = 33 * 24 * 60 * 60;

/// How long a refused ask bars re-asking the same member (§6):
/// 33 days. The wait is the anti-pressure machine.
pub const BOND_ASK_REFUSAL_COOLDOWN_SECONDS: u64 = 33 * 24 * 60 * 60;

/// How long a proposal answered NO bars proposing again (§7):
/// 33 days, read from the proposal record itself.
pub const PROPOSAL_REFUSAL_COOLDOWN_SECONDS: u64 = 33 * 24 * 60 * 60;

/// The most words a proposal's letter may carry (§7): 333.
pub const PROPOSAL_LETTER_MAX_WORDS: usize = 333;

/// How long a Meet pass lives (§2): 15 minutes, in the claim
/// machinery's own seconds — the same clock `verify_claim` reads
/// a claim's `exp` against.
pub const MEET_PASS_TTL_SECONDS: u64 = 15 * 60;

/// The state of a standing bond (§6): courting, or betrothed
/// after a proposal's YES (§7).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BondState {
    Courting,
    Betrothed,
}

impl BondState {
    pub fn label(self) -> &'static str {
        match self {
            BondState::Courting => "courting",
            BondState::Betrothed => "betrothed",
        }
    }
}

/// A bond as the kingdom's surfaces wear it — on `/me`, on the
/// Meet pass, on the member's profile: who the bond is with and
/// how it stands. Nothing more rides along.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct BondBrief {
    pub with: String,
    pub state: BondState,
}

/// A standing bond between two member accounts (§6): two keys,
/// always — this record rests on BOTH accounts, each naming the
/// other, and it exists only because both said yes. `since` is
/// when the bond began (the answer's moment); a later betrothal
/// does not move it — the betrothal's own date is the YES
/// proposal's `answered_at` in the pair's proposal history.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Bond {
    pub with: String,
    pub state: BondState,
    pub since: u64,
}

/// Which way a standing ask points, from the record-holder's side.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AskDirection {
    Out,
    In,
}

/// A bond ask standing open on this account (§6): who the other
/// member is, which way it points, and when it was asked. It
/// rests on both accounts (Out on the asker's, In on the asked's)
/// and fades unanswered after [`BOND_ASK_TTL_SECONDS`].
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct StandingAsk {
    pub with: String,
    pub direction: AskDirection,
    pub at: u64,
}

impl StandingAsk {
    /// When this ask fades unanswered.
    pub fn expires_at(&self) -> u64 {
        self.at.saturating_add(BOND_ASK_TTL_SECONDS)
    }

    /// Whether the ask still stands at `now`.
    fn live(&self, now: u64) -> bool {
        now < self.expires_at()
    }
}

/// The state of one proposal (§7).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalState {
    Standing,
    Yes,
    No,
    Withdrawn,
}

/// One proposal inside a standing bond (§7): the stone its maker
/// chose, the letter they may have added (at most
/// [`PROPOSAL_LETTER_MAX_WORDS`] words), and how it stands. The
/// record rests on BOTH partners' accounts and is visible to no
/// one else, ever — the pair's own bond history, never a board,
/// never a post.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ProposalRecord {
    pub id: String,
    pub from: String,
    pub stone: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter: Option<String>,
    pub at: u64,
    pub state: ProposalState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered_at: Option<u64>,
}

/// A refused ask, remembered on the refused asker's own record
/// (§6): asking the same member again waits out
/// [`BOND_ASK_REFUSAL_COOLDOWN_SECONDS`] from the refusal. A
/// refusal leaves nothing public — this record is read only by
/// the asker's own bond standing.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct BondRefusal {
    pub with: String,
    pub at: u64,
}

/// A standing ask as its holder reads it: the other member, when
/// it was asked, and when it fades unanswered.
#[derive(Clone, Debug, Serialize)]
pub struct AskStanding {
    pub with: String,
    pub at: u64,
    pub expires_at: u64,
}

/// A refused-ask cooldown still running: the member who said not
/// now, and when asking them again opens.
#[derive(Clone, Debug, Serialize)]
pub struct AskCooldown {
    pub with: String,
    pub until: u64,
}

/// One member's whole bond standing, as `GET /api/v1/bond`
/// answers it: their own bond, their own asks (with the moment
/// each fades), the pair's standing proposal, their own proposal
/// history, and the cooldowns still running against them.
/// Nothing here speaks of anyone but the asking member and the
/// one member their bond life touches.
#[derive(Clone, Debug, Serialize)]
pub struct BondStanding {
    pub bond: Option<BondBrief>,
    pub ask_out: Option<AskStanding>,
    pub ask_in: Option<AskStanding>,
    pub standing_proposal: Option<ProposalRecord>,
    pub proposals: Vec<ProposalRecord>,
    pub ask_cooldowns: Vec<AskCooldown>,
    pub proposal_cooldown_until: Option<u64>,
}

/// The sealed payload of a Meet pass (§2), as this Core mints it
/// for the entrance to read. The wire shape is
/// `mkp1.<base64url(payload)>.<base64url(seal)>`, the seal
/// HMAC-SHA256 over the literal `mkp1.<base64url(payload)>` under
/// the bridge word both houses hold — the claim machinery of
/// [`ClaimPayload`] run in the other direction: a new prefix and
/// purpose, never a claim. Times are the claim clock's seconds,
/// so `exp` reads exactly as a claim's does.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct MeetPassPayload {
    v: u32,
    member: String,
    bond: Option<BondBrief>,
    iat: u64,
    exp: u64,
}

impl Account {
    /// A pending account with nothing in it.
    fn blank(name: &str, now: u64) -> Account {
        Account {
            name: name.to_string(),
            state: AccountState::Pending,
            troll: false,
            unseated: false,
            saved_name: None,
            password_hash: None,
            backup_email: None,
            device_pubkey: None,
            tongue: None,
            phone: None,
            invited_by: None,
            founding: false,
            hunt_duty: false,
            wake_secret: None,
            carried: None,
            layout: std::collections::BTreeMap::new(),
            pins: std::collections::BTreeMap::new(),
            iptv: None,
            shop: None,
            pulse_follows: Vec::new(),
            meet_photo: None,
            warning: None,
            demotion: None,
            frozen: None,
            banned: None,
            family: false,
            devices: Vec::new(),
            family_link: None,
            graduated_at: None,
            bond: None,
            bond_ask: None,
            proposals: Vec::new(),
            bond_ask_refusals: Vec::new(),
            created_at: now,
            throttle: Throttle::default(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ActivationCode {
    account: String,
    code_hash: String,
    issued_at: u64,
    expires_at: u64,
    consumed_at: Option<u64>,
    /// The public id of the pass carrying this code. Empty on codes
    /// written before passes existed.
    #[serde(default)]
    pass_id: String,
    #[serde(default)]
    short_hash: Option<String>,
    #[serde(default)]
    short_expires_at: u64,
    #[serde(default)]
    short_tries: u32,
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
    /// The device this session family rides (LOG IN ONCE):
    /// refresh verifies against THIS device's key, and
    /// revoking the device revokes the family. Absent in
    /// families minted before devices were recorded — those
    /// verify against the activation key, as they always did.
    #[serde(default)]
    device_id: Option<String>,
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
    /// Entry challenges for the troll road.
    #[serde(default)]
    troll_challenges: Vec<troll::TrollChallenge>,
}

impl AccountsData {
    fn account(&self, name: &str) -> Option<&Account> {
        self.accounts.iter().find(|account| account.name == name)
    }

    fn account_mut(&mut self, name: &str) -> Option<&mut Account> {
        self.accounts
            .iter_mut()
            .find(|account| account.name == name)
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
        self.challenges
            .retain(|challenge| challenge.expires_at > now);
    }
}

/// Failures needed from one (name, source) pair before that pair
/// is locked out for a quarter hour.
const PAIR_LOCK_FAILURES: u32 = 5;
const PAIR_LOCK_SECONDS: u64 = 15 * 60;
/// Pair failures older than this stop counting toward a lock.
const PAIR_WINDOW_SECONDS: u64 = 60 * 60;
/// Attempts across every name and source inside the window before
/// the whole door slows down.
const GLOBAL_ATTEMPT_CEILING: usize = 100;
const GLOBAL_WINDOW_SECONDS: u64 = 10 * 60;

/// In-memory login guard: the per-account `Throttle` is persisted
/// and patient, but it cannot see sources, and a stranger should
/// not be able to spend a member's throttle from one address
/// forever. This guard keys failures by (name, source): after a
/// few failures the PAIR is locked — the member can still sign in
/// from anywhere else, and an unknown name draws the identical
/// refusal, so the lock reveals nothing. A global ceiling slows
/// the whole door under a flood. Nothing here is persisted: a
/// restart clears it, which is fine — it is a flood shape, not a
/// record.
#[derive(Default)]
struct LoginGuard {
    pairs: std::collections::HashMap<(String, String), PairWindow>,
    attempts: std::collections::VecDeque<u64>,
}

#[derive(Clone, Copy, Default)]
struct PairWindow {
    failures: u32,
    locked_until: u64,
    last_failure_unix: u64,
}

impl LoginGuard {
    /// Records one attempt and refuses when the pair is locked or
    /// the global ceiling is tripped. The refusal is the same
    /// `Throttled` shape whether or not the name exists.
    fn check(&mut self, name: &str, source: &str, now: u64) -> AccountsResult<()> {
        self.attempts.push_back(now);
        while let Some(front) = self.attempts.front() {
            if now.saturating_sub(*front) >= GLOBAL_WINDOW_SECONDS {
                self.attempts.pop_front();
            } else {
                break;
            }
        }
        if self.attempts.len() > GLOBAL_ATTEMPT_CEILING {
            return Err(AccountsError::Throttled {
                retry_after_seconds: 60,
            });
        }
        if let Some(pair) = self.pairs.get(&(name.to_string(), source.to_string()))
            && now < pair.locked_until
        {
            return Err(AccountsError::Throttled {
                retry_after_seconds: pair.locked_until - now,
            });
        }
        Ok(())
    }

    fn record_failure(&mut self, name: &str, source: &str, now: u64) {
        if self.pairs.len() > 4096 {
            self.pairs
                .retain(|_, pair| now.saturating_sub(pair.last_failure_unix) < PAIR_WINDOW_SECONDS);
        }
        let pair = self
            .pairs
            .entry((name.to_string(), source.to_string()))
            .or_default();
        if now.saturating_sub(pair.last_failure_unix) >= PAIR_WINDOW_SECONDS {
            pair.failures = 0;
        }
        pair.failures = pair.failures.saturating_add(1);
        pair.last_failure_unix = now;
        if pair.failures >= PAIR_LOCK_FAILURES {
            pair.locked_until = now.saturating_add(PAIR_LOCK_SECONDS);
        }
    }

    fn record_success(&mut self, name: &str, source: &str) {
        self.pairs.remove(&(name.to_string(), source.to_string()));
    }

    /// The founder's rearm clears this name's pair locks too.
    fn clear_name(&mut self, name: &str) {
        self.pairs.retain(|(n, _), _| n != name);
    }
}

/// The accounts store: one Mutex-guarded snapshot, written through to
/// disk on every mutation (the Kin ledger's pattern).
pub struct AccountsStore {
    path: PathBuf,
    inner: Mutex<AccountsData>,
    /// The in-memory login guard (per-(name, source) lockouts and
    /// the global attempt ceiling). Never persisted.
    login_guard: Mutex<LoginGuard>,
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
        let bytes = crate::state_seal::read(&path)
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
        login_guard: Mutex::new(LoginGuard::default()),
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
        // The trailing newline goes inside the sealed box (sealed at rest, state_seal).
        let bytes = {
            let mut plain = bytes;
            plain.push(b'\n');
            crate::state_seal::seal_for(&self.path, &plain)?
        };
        let temporary = self.path.with_extension("json.tmp");
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|error| format!("Could not open {}: {error}", temporary.display()))?;
        file.write_all(&bytes)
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
        if data.name_taken(&name) {
            return Ok(false);
        }
        data.accounts.push(Account::blank(&name, now));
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
        data.account(&name)
            .map(|account| account.founding)
            .unwrap_or(false)
    }

    /// Whether an account holds a seat in the house: it came in by
    /// an invitation or a pass, not by saving a troll. Saving a
    /// troll (a name and a password, open to anyone) never gives
    /// the seat — an `unseated` account stays a named troll until a
    /// pass or an invitation seats it. Roundtable-only roads (the
    /// Table's moderation seats) ask this; it is the one question
    /// "may this account sit with the roundtable?".
    pub fn holds_seat(&self, name: &str) -> bool {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name)
            .map(|account| !account.unseated && !account.troll)
            .unwrap_or(false)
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
        data.account(&name)
            .map(|account| account.hunt_duty)
            .unwrap_or(false)
    }

    /// Every member holding Hunt duty, sorted by name — the
    /// roster, whole, for any face that must name the hands
    /// the Hunt may ride in.
    pub fn hunt_duty_roster(&self) -> Vec<String> {
        let data = self.inner.lock().expect("accounts store lock");
        let mut roster: Vec<String> = data
            .accounts
            .iter()
            .filter(|account| account.hunt_duty)
            .map(|account| account.name.clone())
            .collect();
        roster.sort();
        roster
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
        data.codes
            .push(ActivationCode::new(&name, &code, now, CODE_TTL_SECONDS)?);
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
        if inviter_account.unseated {
            return Err(AccountsError::Policy(
                "Invites come with a seat. Open a pass to get one.".to_string(),
            ));
        }
        if data.name_taken(&invitee) {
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
        let mut account = Account::blank(&invitee, now);
        account.invited_by = Some(inviter.clone());
        data.accounts.push(account);
        let code = random_token().map_err(AccountsError::Internal)?;
        data.codes
            .retain(|existing| existing.account != invitee || existing.consumed_at.is_some());
        data.codes.push(
            ActivationCode::new(&invitee, &code, now, CODE_TTL_SECONDS)
                .map_err(AccountsError::from)?,
        );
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
        } else if account.unseated {
            Some(0)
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
        self.login_guard
            .lock()
            .expect("login guard lock")
            .clear_name(&name);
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

    // ---- Devices (LOG IN ONCE, item (g)) ----

    /// Every device on the member's record, the derived
    /// activation device standing in for records written
    /// before devices existed. A read: nothing is written.
    pub fn devices(&self, name: &str) -> Vec<DeviceRecord> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name).map(all_devices).unwrap_or_default()
    }

    /// The LIVE registered key of the device a session rides
    /// — the only key a device-join grant may be verified
    /// against (the c7764a5 law: never a key carried in the
    /// request). `None` when the session has no live device.
    pub fn session_device_key(&self, name: &str, device_id: Option<&str>) -> Option<String> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        let account = data.account(&name)?;
        let devices = live_devices(account);
        match device_id {
            Some(id) => devices
                .into_iter()
                .find(|device| device.id == id)
                .map(|device| device.key),
            None => devices.into_iter().next().map(|device| device.key),
        }
    }

    /// Every LIVE registered device key on the member's
    /// record, in record order (the derived activation device
    /// standing in for records written before devices
    /// existed). The Papers' signing check (slice W2) reads
    /// this: a signature counts only when the key it names
    /// stands live here right now.
    pub fn live_device_keys(&self, name: &str) -> Vec<String> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name)
            .map(|account| {
                live_devices(account)
                    .into_iter()
                    .map(|device| device.key)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The id of the device a session rides, resolved the
    /// same way as its key (the derived device when the
    /// session predates recorded devices).
    pub fn session_device_id(&self, name: &str, device_id: Option<&str>) -> Option<String> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        let account = data.account(&name)?;
        let devices = live_devices(account);
        match device_id {
            Some(id) => devices
                .into_iter()
                .find(|device| device.id == id)
                .map(|device| device.id),
            None => devices.into_iter().next().map(|device| device.id),
        }
    }

    /// Lands a new device on the account record — the landing
    /// half of an approved device join, or the founder CLI's
    /// recovery road. The key is validated in the activation
    /// shape; a key already live on the account is refused,
    /// and a key that was revoked stays refused.
    pub fn add_device(
        &self,
        name: &str,
        key: &str,
        class: DeviceClass,
        device_name: &str,
        added_by: &str,
        now: u64,
    ) -> AccountsResult<DeviceRecord> {
        let name = normalize_name(name);
        let key = key.trim().to_string();
        if decode_b64_lenient(&key).is_none_or(|bytes| bytes.len() < 32) {
            return Err(AccountsError::Policy(
                "That device key does not read true.".to_string(),
            ));
        }
        let device_name = device_name.trim().to_string();
        if device_name.is_empty() || device_name.chars().count() > 60 {
            return Err(AccountsError::Policy(
                "A device is named in at most 60 letters.".to_string(),
            ));
        }
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        materialize_devices(account);
        let id = device_id_for_key(&key);
        if let Some(existing) = account.devices.iter().find(|device| device.id == id) {
            if existing.revoked {
                return Err(AccountsError::Policy(
                    "That device was revoked from this account — a revoked device does not rejoin."
                        .to_string(),
                ));
            }
            return Err(AccountsError::Policy(
                "That device already stands on this account.".to_string(),
            ));
        }
        let record = DeviceRecord {
            id,
            key,
            class,
            name: device_name,
            added_at: now,
            added_by: added_by.to_string(),
            last_seen_at: now,
            revoked: false,
        };
        account.devices.push(record.clone());
        data.audit(now, "device.added", &name, added_by, &record.id);
        self.save(&data).map_err(AccountsError::from)?;
        Ok(record)
    }

    /// Revokes one device: the mark lands on the record and
    /// every session family riding that device dies in the
    /// same save, so its refresh answers 401 from this moment.
    /// Plain-words refusals: no such device, already revoked,
    /// and the account's last live device (an account must
    /// always keep one road in). `actor` is the member for the
    /// session road, "founder" for the CLI recovery road.
    pub fn revoke_device(
        &self,
        name: &str,
        device_id: &str,
        actor: &str,
        now: u64,
    ) -> AccountsResult<()> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        {
            let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
            materialize_devices(account);
            let Some(index) = account
                .devices
                .iter()
                .position(|device| device.id == device_id)
            else {
                return Err(AccountsError::Policy(
                    "No device by that name stands on this account.".to_string(),
                ));
            };
            if account.devices[index].revoked {
                return Err(AccountsError::Policy(
                    "That device is already revoked.".to_string(),
                ));
            }
            let live = account.devices.iter().filter(|d| !d.revoked).count();
            if live <= 1 {
                return Err(AccountsError::Policy(
                    "That is this account's last live device — an account must keep one road in. Add another device first.".to_string(),
                ));
            }
            account.devices[index].revoked = true;
        }
        for family in data.families.iter_mut().filter(|family| {
            family.account == name
                && family.device_id.as_deref() == Some(device_id)
                && family.revoked_at.is_none()
        }) {
            family.revoked_at = Some(now);
        }
        data.audit(now, "device.revoked", &name, actor, device_id);
        self.save(&data).map_err(AccountsError::from)?;
        Ok(())
    }

    /// Mints a session family bound to one named device —
    /// the approved device join's prize, delivered by poll
    /// exactly once.
    pub fn issue_device_session(
        &self,
        name: &str,
        device_id: &str,
        now: u64,
    ) -> AccountsResult<IssuedSession> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account(&name).ok_or(AccountsError::Rejected)?;
        if account.state != AccountState::Active {
            return Err(AccountsError::Rejected);
        }
        let live = live_devices(account)
            .into_iter()
            .any(|device| device.id == device_id);
        if !live {
            return Err(AccountsError::Rejected);
        }
        if let Some(account) = data.account_mut(&name) {
            materialize_devices(account);
            if let Some(device) = account
                .devices
                .iter_mut()
                .find(|device| device.id == device_id)
            {
                device.last_seen_at = now;
            }
        }
        let session = issue_session(&mut data, &name, None, Some(device_id), now)?;
        data.audit(
            now,
            "device.session_issued",
            &name,
            device_id,
            "session issued",
        );
        data.prune(now);
        self.save(&data).map_err(AccountsError::from)?;
        Ok(session)
    }

    // ---- The family link (KIDS-MODE.md §§1.1, 7, 9.3, 10) ----

    /// BRING A CHILD IN (§1.1): a parent mints a kid account
    /// BORN LINKED — family class on, this parent in
    /// `linked_parents` with the attestation's timestamp, the
    /// parent as shop-parent (§6) and as backup holder (the
    /// invite tree is the backup tree, applied in-family).
    /// The child still walks the door with their own
    /// activation code, minted here bound to the pre-created
    /// record exactly as an invite's code is — but no invite
    /// is spent and no invite code can ever mint a kid: this
    /// road is the only birth a kid account has. Absent or
    /// false attestation refuses: the attestation IS the age
    /// assurance (§9.1), and it is recorded.
    pub fn bring_in_child(
        &self,
        parent: &str,
        child_name: &str,
        birth_year: u32,
        attestation: bool,
        now: u64,
    ) -> Result<IssuedInvite, AccountsError> {
        let parent = normalize_name(parent);
        let child = normalize_name(child_name);
        if !attestation {
            return Err(AccountsError::Policy(
                "Bringing a child in needs your word: attest that this is your child, or a child in your care, and that you are responsible for this account.".to_string(),
            ));
        }
        validate_invitee_name(&child)?;
        let this_year = year_of_unix(now);
        if birth_year < 1900 || birth_year > this_year {
            return Err(AccountsError::Policy(
                "That birth year does not read true.".to_string(),
            ));
        }
        let mut data = self.inner.lock().expect("accounts store lock");
        let parent_account = data.account(&parent).ok_or(AccountsError::Rejected)?;
        if parent_account.state != AccountState::Active {
            return Err(AccountsError::Policy(
                "Only a member who has entered may bring a child in.".to_string(),
            ));
        }
        if data.name_taken(&child) {
            return Err(AccountsError::Policy(format!(
                "The name '{child}' is already spoken for."
            )));
        }
        let mut account = Account::blank(&child, now);
        account.family = true;
        account.family_link = Some(FamilyLink {
            linked_parents: vec![ParentLink {
                parent: parent.clone(),
                attested_at: now,
            }],
            birth_year,
            shop_parent: parent.clone(),
            created_at: now,
            graduation_pending_by: None,
        });
        data.accounts.push(account);
        let code = random_token().map_err(AccountsError::Internal)?;
        data.codes.push(
            ActivationCode::new(&child, &code, now, CODE_TTL_SECONDS)
                .map_err(AccountsError::from)?,
        );
        if !data.backup_holders.contains_key(&child) {
            data.backup_holders.insert(child.clone(), parent.clone());
        }
        data.audit(now, "family.brought_in", &child, &parent, "born linked");
        data.audit(now, "activation.code_issued", &child, &parent, "issued");
        self.save(&data).map_err(AccountsError::Internal)?;
        Ok(IssuedInvite {
            invitee: child,
            code,
            expires_at: now.saturating_add(CODE_TTL_SECONDS),
        })
    }

    /// A second parent appends their own link (§9.3): their
    /// own attestation, from their own account. Two links is
    /// the whole of it — a third refuses in plain words, and
    /// a parent already linked refuses too.
    pub fn family_link_parent(
        &self,
        caller: &str,
        child: &str,
        attestation: bool,
        now: u64,
    ) -> AccountsResult<()> {
        let caller = normalize_name(caller);
        let child = normalize_name(child);
        if !attestation {
            return Err(AccountsError::Policy(
                "Linking needs your word: attest that this is your child, or a child in your care."
                    .to_string(),
            ));
        }
        let mut data = self.inner.lock().expect("accounts store lock");
        let caller_account = data.account(&caller).ok_or(AccountsError::Rejected)?;
        if caller_account.state != AccountState::Active {
            return Err(AccountsError::Policy(
                "Only a member who has entered may link to a child.".to_string(),
            ));
        }
        let account = data
            .account_mut(&child)
            .ok_or_else(|| AccountsError::Policy(format!("No member named '{child}'.")))?;
        let Some(link) = &mut account.family_link else {
            return Err(AccountsError::Policy(format!(
                "'{child}' carries no family link — a link can only join a child who was brought in linked."
            )));
        };
        if link.linked_parents.iter().any(|p| p.parent == caller) {
            return Err(AccountsError::Policy(
                "You are already linked to this child.".to_string(),
            ));
        }
        if link.linked_parents.len() >= 2 {
            return Err(AccountsError::Policy(
                "This child already has two linked parents — two households is the whole of the link.".to_string(),
            ));
        }
        link.linked_parents.push(ParentLink {
            parent: caller.clone(),
            attested_at: now,
        });
        account.family = true;
        data.audit(now, "family.linked", &child, &caller, "parent appended");
        self.save(&data).map_err(AccountsError::from)?;
        Ok(())
    }

    /// A linked parent removes ONLY their own link, instantly
    /// (§9.3: narrowing never waits). The child's link and
    /// class stand on any remaining parent; a child whose
    /// last parent unlinks keeps the family class — the mark
    /// is the founder's to lift, never an accident of unlinking.
    pub fn family_unlink(&self, caller: &str, child: &str, now: u64) -> AccountsResult<()> {
        let caller = normalize_name(caller);
        let child = normalize_name(child);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data
            .account_mut(&child)
            .ok_or_else(|| AccountsError::Policy(format!("No member named '{child}'.")))?;
        let Some(link) = &mut account.family_link else {
            return Err(AccountsError::Policy(format!(
                "'{child}' carries no family link."
            )));
        };
        let before = link.linked_parents.len();
        link.linked_parents.retain(|p| p.parent != caller);
        if link.linked_parents.len() == before {
            return Err(AccountsError::Policy(
                "You are not linked to this child — a parent can only remove their own link."
                    .to_string(),
            ));
        }
        data.audit(now, "family.unlinked", &child, &caller, "own link removed");
        self.save(&data).map_err(AccountsError::from)?;
        Ok(())
    }

    /// Graduation, the parent's hand (§7): a linked parent
    /// sets the graduation standing. Nothing changes yet —
    /// the young member accepts it themselves, or it stands.
    pub fn family_graduate(&self, caller: &str, child: &str, now: u64) -> AccountsResult<()> {
        let caller = normalize_name(caller);
        let child = normalize_name(child);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data
            .account_mut(&child)
            .ok_or_else(|| AccountsError::Policy(format!("No member named '{child}'.")))?;
        let Some(link) = &mut account.family_link else {
            return Err(AccountsError::Policy(format!(
                "'{child}' carries no family link — there is nothing to graduate from."
            )));
        };
        if !link.linked_parents.iter().any(|p| p.parent == caller) {
            return Err(AccountsError::Policy(
                "Only a linked parent may set this child's graduation.".to_string(),
            ));
        }
        if link.graduation_pending_by.is_some() {
            return Err(AccountsError::Policy(
                "Graduation already stands waiting for the young member's own word.".to_string(),
            ));
        }
        link.graduation_pending_by = Some(caller.clone());
        data.audit(
            now,
            "family.graduation_set",
            &child,
            &caller,
            "pending acceptance",
        );
        self.save(&data).map_err(AccountsError::from)?;
        Ok(())
    }

    /// Graduation, the young member's own hand (§7): the
    /// link clears whole and the class mark with it — what
    /// remains is an ordinary member and a graduated_at
    /// stamp. No oversight state survives on the record.
    pub fn family_graduate_accept(&self, member: &str, now: u64) -> AccountsResult<()> {
        let member = normalize_name(member);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&member).ok_or(AccountsError::Rejected)?;
        let Some(link) = account.family_link.take() else {
            return Err(AccountsError::Policy(
                "You carry no family link — there is nothing to graduate from.".to_string(),
            ));
        };
        if link.graduation_pending_by.is_none() {
            account.family_link = Some(link);
            return Err(AccountsError::Policy(
                "No graduation stands for you yet — a linked parent sets it first, and then the word is yours.".to_string(),
            ));
        }
        account.family = false;
        account.graduated_at = Some(now);
        data.audit(now, "family.graduated", &member, &member, "link cleared");
        self.save(&data).map_err(AccountsError::from)?;
        Ok(())
    }

    /// The member's family standing, both sides: the children
    /// they are linked to, and their own link when they stand
    /// as a child. `None` only when there is no such member.
    pub fn family_view(&self, name: &str) -> Option<FamilyView> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        let account = data.account(&name)?;
        let children = data
            .accounts
            .iter()
            .filter_map(|other| {
                let link = other.family_link.as_ref()?;
                if link.linked_parents.iter().any(|p| p.parent == name) {
                    Some(FamilyChildView {
                        child: other.name.clone(),
                        birth_year: link.birth_year,
                        shop_parent: link.shop_parent.clone(),
                        linked_parents: link
                            .linked_parents
                            .iter()
                            .map(|p| p.parent.clone())
                            .collect(),
                        graduation_pending_by: link.graduation_pending_by.clone(),
                    })
                } else {
                    None
                }
            })
            .collect();
        Some(FamilyView {
            children,
            own_link: account.family_link.clone(),
        })
    }

    /// A member's family circle, as the family gates read it:
    /// their own linked parents; the accounts whose family
    /// link names them (their linked children); those
    /// children's other linked parents; and the accounts whose
    /// link shares a linked parent with theirs (their linked
    /// siblings and those siblings' parents). The member
    /// themself is never in their own circle list.
    pub fn family_circle(&self, name: &str) -> Vec<String> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        let mut circle: Vec<String> = Vec::new();
        let push = |who: &str, circle: &mut Vec<String>| {
            if who != name && !circle.iter().any(|held| held == who) {
                circle.push(who.to_string());
            }
        };
        let own_parents: Vec<String> = data
            .account(&name)
            .and_then(|account| account.family_link.as_ref())
            .map(|link| {
                link.linked_parents
                    .iter()
                    .map(|p| p.parent.clone())
                    .collect()
            })
            .unwrap_or_default();
        for parent in &own_parents {
            push(parent, &mut circle);
        }
        for other in &data.accounts {
            if other.name == name {
                continue;
            }
            let Some(link) = &other.family_link else {
                continue;
            };
            let names_caller = link.linked_parents.iter().any(|p| p.parent == name);
            let shares_parent = link
                .linked_parents
                .iter()
                .any(|p| own_parents.iter().any(|own| own == &p.parent));
            if names_caller || shares_parent {
                push(&other.name.clone(), &mut circle);
                for parent in link
                    .linked_parents
                    .iter()
                    .map(|p| p.parent.clone())
                    .collect::<Vec<_>>()
                {
                    push(&parent, &mut circle);
                }
            }
        }
        circle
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
        data.account(&name)
            .and_then(|account| account.wake_secret.clone())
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

    // ---- Phone numbers (Run #14) ----

    /// Whether this account stands in troll state: a demotion
    /// mask standing on the record is the house's troll state
    /// for an account that has one, and a worn `troll:<mask>`
    /// name is a troll by its own spelling. Canon: a troll
    /// never gets a phone number while a troll — the phone
    /// roads refuse on this check before anything else.
    pub fn is_troll_state(&self, name: &str) -> bool {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        match data.account(&name) {
            // A saved troll keeps its `troll:` key but is not a
            // troll any more.
            Some(account) => {
                account.troll
                    || account.demotion.is_some()
                    || (name.starts_with("troll:") && account.saved_name.is_none())
            }
            None => name.starts_with("troll:"),
        }
    }

    /// The member's phone keeping, whole — for the member's
    /// own settings read and the phone roads only. No list,
    /// search, or other-member payload may call this.
    pub fn phone_record(&self, name: &str) -> Option<PhoneRecord> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name)
            .and_then(|account| account.phone.clone())
    }

    /// Open (or reopen) the verification check for a number:
    /// the number lands as pending with the sent code's hash
    /// standing. A change of number starts over unverified,
    /// always — a new number is never born verified.
    pub fn phone_begin(
        &self,
        name: &str,
        number: &str,
        code_hash: &str,
        now: u64,
    ) -> AccountsResult<()> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.phone = Some(PhoneRecord {
            number: number.to_string(),
            verified: false,
            code_hash: Some(code_hash.to_string()),
            attempts: 0,
            sent_at: now,
        });
        data.audit(now, "account.phone_check_started", &name, &name, "pending");
        self.save(&data)?;
        Ok(())
    }

    /// Answer the standing check with a code hash. Right code:
    /// verified. Wrong code: the try is counted, and at the cap
    /// the code is burned (the member asks for a new one). The
    /// error words are plain and safe to show the member.
    pub fn phone_confirm(&self, name: &str, code_hash: &str, now: u64) -> AccountsResult<()> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        let Some(phone) = account.phone.as_mut() else {
            return Err(AccountsError::Policy(
                "There is no phone check open. Add your number first, and we will send a code."
                    .to_string(),
            ));
        };
        if phone.verified {
            return Ok(());
        }
        let Some(standing) = phone.code_hash.clone() else {
            return Err(AccountsError::Policy(
                "That code has been used up. Ask for a new code and try again.".to_string(),
            ));
        };
        if standing != code_hash {
            phone.attempts = phone.attempts.saturating_add(1);
            if phone.attempts >= PHONE_CODE_MAX_ATTEMPTS {
                phone.code_hash = None;
                data.audit(now, "account.phone_code_burned", &name, &name, "cap");
                self.save(&data)?;
                return Err(AccountsError::Policy(
                    "That code does not match, and too many wrong tries have used it up. Ask for a new code and try again."
                        .to_string(),
                ));
            }
            let left = PHONE_CODE_MAX_ATTEMPTS - phone.attempts;
            data.audit(now, "account.phone_code_wrong", &name, &name, "wrong");
            self.save(&data)?;
            return Err(AccountsError::Policy(format!(
                "That code does not match. Check the code in the text and try again — {left} tries left."
            )));
        }
        phone.verified = true;
        phone.code_hash = None;
        phone.attempts = 0;
        data.audit(now, "account.phone_verified", &name, &name, "verified");
        self.save(&data)?;
        Ok(())
    }

    /// Take the number off the account entirely: back to none,
    /// verified or not, check open or not.
    pub fn phone_remove(&self, name: &str, now: u64) -> AccountsResult<()> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.phone = None;
        data.audit(now, "account.phone_removed", &name, &name, "none");
        self.save(&data)?;
        Ok(())
    }

    /// Step 1 of activation: present a name + activation code. On success
    /// the code is burned and a 15-minute activation ticket is returned.
    /// The ticket — never the code — is what step 2 presents.
    pub fn begin_activation(&self, name: &str, code: &str, now: u64) -> AccountsResult<String> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let Some(account) = data.account(&name) else {
            return Err(AccountsError::Rejected);
        };
        account.throttle.check(now)?;

        let code_hash = sha256_hex(code.trim().as_bytes());
        let short = pass::short_form(code);
        let short_hash = short.as_deref().map(|short| sha256_hex(short.as_bytes()));
        let valid = data.codes.iter().any(|record| {
            record.account == name
                && record.consumed_at.is_none()
                && record.expires_at > now
                && (record.code_hash == code_hash
                    || (short_hash.is_some()
                        && record.short_hash == short_hash
                        && record.short_expires_at > now))
        });
        if !valid {
            // Too many wrong short codes kill the short code only.
            if short.is_some() {
                for record in data.codes.iter_mut().filter(|record| {
                    record.account == name
                        && record.consumed_at.is_none()
                        && record.short_hash.is_some()
                }) {
                    record.short_tries = record.short_tries.saturating_add(1);
                    if record.short_tries >= SHORT_CODE_MAX_TRIES {
                        record.short_hash = None;
                    }
                }
            }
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
        data.audit(
            now,
            "activation.code_redeemed",
            &name,
            "self",
            "ticket issued",
        );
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
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.password_hash = Some(password_hash);
        account.backup_email = Some(email);
        account.device_pubkey = Some(pubkey.clone());
        account.state = AccountState::Active;
        // The activation key becomes the account's first
        // registered device (LOG IN ONCE): materialized here,
        // inside this genuine mutation, never on load.
        account.devices = vec![DeviceRecord {
            id: device_id_for_key(&pubkey),
            key: pubkey,
            class: DeviceClass::Other,
            name: "First device".to_string(),
            added_at: now,
            added_by: "activation".to_string(),
            last_seen_at: now,
            revoked: false,
        }];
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
                data.backup_holders.insert(name.clone(), inviter.clone());
                data.audit(
                    now,
                    "backup.holder_recorded",
                    &name,
                    &inviter,
                    "inviter holds",
                );
            }
        }
        let activation_device = device_id_for_key(
            data.account(&name)
                .and_then(|account| account.device_pubkey.clone())
                .ok_or(AccountsError::Rejected)?
                .as_str(),
        );
        let session = issue_session(&mut data, &name, None, Some(&activation_device), now)?;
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

    /// The bridge word for the Core's own outbound bridge calls
    /// (the public-live announcement push to the entrance, which
    /// speaks the same X-Bridge-Secret the troll bridge uses).
    /// Read fresh, like every verification.
    pub fn bridge_secret_value(&self) -> Option<String> {
        self.bridge_secret()
    }

    /// The bridge word, read fresh at every verification (the mail
    /// credentials pattern: a founder change takes effect without
    /// a restart). `None` when unset, empty, or unreadable.
    fn bridge_secret(&self) -> Option<String> {
        let word = crate::state_seal::read_to_string(self.bridge_secret_path()).ok()?;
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
    pub fn redeem_claim(&self, name: &str, token: &str, now: u64) -> AccountsResult<CarriedRecord> {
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

    // ---- The Bond and the Meet pass (MEET-COURTING-PROPOSAL §§2, 6, 7) ----

    /// Marks (or lifts) the family/kid class on an account. The
    /// founder's hand only, like founding and hunt duty: there is
    /// no road by which an account marks itself, and none by which
    /// anyone else marks it. Returns `true` when the mark changed.
    pub fn set_family(&self, name: &str, on: bool, now: u64) -> AppResult<bool> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data
            .account_mut(&name)
            .ok_or_else(|| format!("No account named '{name}'"))?;
        if account.family == on {
            return Ok(false);
        }
        account.family = on;
        data.audit(
            now,
            "account.family",
            &name,
            "founder",
            if on { "marked" } else { "lifted" },
        );
        self.save(&data)?;
        Ok(true)
    }

    /// Whether the account is family/kid-class — the bond roads
    /// and the Meet pass refuse this class at every step (§§2, 6).
    /// Which butterfly a member sees (founder 2026-12-18: "we need kids and
    /// teens"): "kid" under 13, "teen" 13 to 17, else "adult". Only family
    /// accounts carry a birth year; everyone else reads as an adult.
    pub fn age_band(&self, name: &str, this_year: u32) -> &'static str {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        let Some(link) = data.account(&name).and_then(|a| a.family_link.as_ref()) else {
            return "adult";
        };
        match this_year.saturating_sub(link.birth_year) {
            0..=12 => "kid",
            13..=17 => "teen",
            _ => "adult",
        }
    }

    pub fn is_family(&self, name: &str) -> bool {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name).map(account_is_family).unwrap_or(false)
    }

    /// The member's bond as the surfaces wear it (`/me`, the Meet
    /// pass, the profile): who it is with and how it stands, or
    /// `None` when no bond stands (or no such member).
    pub fn bond_brief(&self, name: &str) -> Option<BondBrief> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name)
            .and_then(|account| account.bond.as_ref())
            .map(|bond| BondBrief {
                with: bond.with.clone(),
                state: bond.state,
            })
    }

    /// The member's whole bond standing — the `GET /api/v1/bond`
    /// answer. Read-time expiry: a faded ask reads as no ask, and
    /// a run-out cooldown reads as no cooldown. `None` only when
    /// there is no such member.
    pub fn bond_standing(&self, name: &str, now: u64) -> Option<BondStanding> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        let account = data.account(&name)?;
        let (ask_out, ask_in) = match &account.bond_ask {
            Some(ask) if ask.live(now) => {
                let view = AskStanding {
                    with: ask.with.clone(),
                    at: ask.at,
                    expires_at: ask.expires_at(),
                };
                match ask.direction {
                    AskDirection::Out => (Some(view), None),
                    AskDirection::In => (None, Some(view)),
                }
            }
            _ => (None, None),
        };
        let proposal_cooldown_until = account
            .proposals
            .iter()
            .filter(|proposal| proposal.from == name && proposal.state == ProposalState::No)
            .filter_map(|proposal| proposal.answered_at)
            .map(|at| at.saturating_add(PROPOSAL_REFUSAL_COOLDOWN_SECONDS))
            .filter(|until| *until > now)
            .max();
        Some(BondStanding {
            bond: account.bond.as_ref().map(|bond| BondBrief {
                with: bond.with.clone(),
                state: bond.state,
            }),
            ask_out,
            ask_in,
            standing_proposal: account
                .proposals
                .iter()
                .find(|proposal| proposal.state == ProposalState::Standing)
                .cloned(),
            proposals: account.proposals.clone(),
            ask_cooldowns: account
                .bond_ask_refusals
                .iter()
                .map(|refusal| AskCooldown {
                    with: refusal.with.clone(),
                    until: refusal.at.saturating_add(BOND_ASK_REFUSAL_COOLDOWN_SECONDS),
                })
                .filter(|cooldown| cooldown.until > now)
                .collect(),
            proposal_cooldown_until,
        })
    }

    /// Clears the ask standing on `name`'s record that points at
    /// `other`, if any. An ask is one fact held in two places; it
    /// is only ever cleared whole, from both sides.
    fn clear_ask_with(data: &mut AccountsData, name: &str, other: &str) {
        if let Some(account) = data.account_mut(name)
            && account
                .bond_ask
                .as_ref()
                .map(|ask| ask.with == other)
                .unwrap_or(false)
        {
            account.bond_ask = None;
        }
    }

    /// Lets a faded ask fall: if the ask on `name`'s record has
    /// passed its 33 days unanswered, it is cleared from both
    /// records, so the next act starts from the world as it is.
    fn fade_ask(data: &mut AccountsData, name: &str, now: u64) {
        let faded = data
            .account(name)
            .and_then(|account| account.bond_ask.clone())
            .filter(|ask| !ask.live(now));
        if let Some(ask) = faded {
            let other = ask.with.clone();
            Self::clear_ask_with(data, name, &other);
            Self::clear_ask_with(data, &other, name);
        }
    }

    /// The first key (§6): `asker` asks `to` for a bond. Every
    /// refusal is plain words — self, unknown member, a family
    /// account on either side (Forbidden: the class may not walk
    /// this road at all), a member who has not entered, a bond
    /// already standing on either side, an ask already standing
    /// on either side, and the 33-day wait after a refusal. On
    /// success the ask rests on both records and the answer is
    /// the asker's own standing.
    pub fn bond_ask(&self, asker: &str, to: &str, now: u64) -> AccountsResult<BondStanding> {
        let asker = normalize_name(asker);
        let to = normalize_name(to);
        if asker == to {
            return Err(AccountsError::Policy(
                "A bond is two keys, and both of them are not yours — a member cannot ask themselves."
                    .to_string(),
            ));
        }
        let mut data = self.inner.lock().expect("accounts store lock");
        if data.account(&to).is_none() {
            return Err(AccountsError::Policy(format!(
                "No member named '{to}' — an ask goes to a member, not to a name in the wind."
            )));
        }
        // Faded asks fall before any check reads them.
        Self::fade_ask(&mut data, &asker, now);
        Self::fade_ask(&mut data, &to, now);
        let asker_account = data.account(&asker).ok_or(AccountsError::Rejected)?;
        if asker_account.state != AccountState::Active {
            return Err(AccountsError::Rejected);
        }
        let target = data.account(&to).expect("checked above");
        if account_is_family(asker_account) || account_is_family(target) {
            return Err(AccountsError::Forbidden(
                "Family accounts do not walk the bond road — the bond is for grown members only."
                    .to_string(),
            ));
        }
        if target.state != AccountState::Active {
            return Err(AccountsError::Policy(format!(
                "'{to}' has not entered yet — there is no one there to answer."
            )));
        }
        if asker_account.bond.is_some() {
            return Err(AccountsError::Policy(
                "You already stand in a bond — one bond at a time.".to_string(),
            ));
        }
        if target.bond.is_some() {
            return Err(AccountsError::Policy(format!(
                "'{to}' already stands in a bond — one bond at a time."
            )));
        }
        if let Some(ask) = &asker_account.bond_ask {
            return Err(AccountsError::Policy(match ask.direction {
                AskDirection::Out => format!(
                    "Your ask to '{}' still stands — one ask at a time.",
                    ask.with
                ),
                AskDirection::In => format!(
                    "'{}' has already asked you — the answer is yours to give, not another ask.",
                    ask.with
                ),
            }));
        }
        if let Some(ask) = &target.bond_ask {
            return Err(AccountsError::Policy(format!(
                "'{to}' has an ask standing with '{}' — one at a time.",
                ask.with
            )));
        }
        let refused = asker_account
            .bond_ask_refusals
            .iter()
            .filter(|refusal| refusal.with == to)
            .max_by_key(|refusal| refusal.at);
        if let Some(refusal) = refused
            && refusal.at.saturating_add(BOND_ASK_REFUSAL_COOLDOWN_SECONDS) > now
        {
            return Err(AccountsError::Policy(format!(
                "'{to}' said not now. Asking again waits 33 days from the refusal, and they have not run yet."
            )));
        }
        if let Some(account) = data.account_mut(&asker) {
            account.bond_ask = Some(StandingAsk {
                with: to.clone(),
                direction: AskDirection::Out,
                at: now,
            });
        }
        if let Some(account) = data.account_mut(&to) {
            account.bond_ask = Some(StandingAsk {
                with: asker.clone(),
                direction: AskDirection::In,
                at: now,
            });
        }
        data.audit(now, "bond.asked", &asker, &asker, &format!("asked {to}"));
        self.save(&data).map_err(AccountsError::from)?;
        drop(data);
        self.bond_standing(&asker, now)
            .ok_or(AccountsError::Rejected)
    }

    /// The second key (§6): the asked member answers. Only the
    /// asked may answer — an answer with no incoming ask standing
    /// is refused, and a faded ask (33 days unanswered) is no ask:
    /// it falls, and the answer finds nothing. A yes makes the
    /// bond stand on both accounts at once; a no clears the ask
    /// and starts the asker's 33-day wait, recorded on the
    /// asker's own record and nowhere public.
    pub fn bond_answer(&self, answerer: &str, yes: bool, now: u64) -> AccountsResult<BondStanding> {
        let answerer = normalize_name(answerer);
        let mut data = self.inner.lock().expect("accounts store lock");
        let faded = data
            .account(&answerer)
            .and_then(|account| account.bond_ask.clone())
            .filter(|ask| !ask.live(now));
        if let Some(ask) = faded {
            let asker = ask.with.clone();
            Self::clear_ask_with(&mut data, &answerer, &asker);
            Self::clear_ask_with(&mut data, &asker, &answerer);
            self.save(&data).map_err(AccountsError::from)?;
            return Err(AccountsError::Policy(
                "That ask has faded — 33 days passed unanswered, and a faded ask cannot be answered."
                    .to_string(),
            ));
        }
        let ask = data
            .account(&answerer)
            .and_then(|account| account.bond_ask.clone())
            .filter(|ask| ask.direction == AskDirection::In);
        let Some(ask) = ask else {
            return Err(AccountsError::Policy(
                "No ask stands for you to answer.".to_string(),
            ));
        };
        let asker = ask.with.clone();
        let family = data
            .account(&answerer)
            .map(account_is_family)
            .unwrap_or(false)
            || data.account(&asker).map(account_is_family).unwrap_or(false);
        if family {
            return Err(AccountsError::Forbidden(
                "Family accounts do not walk the bond road — the bond is for grown members only."
                    .to_string(),
            ));
        }
        Self::clear_ask_with(&mut data, &answerer, &asker);
        Self::clear_ask_with(&mut data, &asker, &answerer);
        if yes {
            for (member, other) in [(&answerer, &asker), (&asker, &answerer)] {
                if let Some(account) = data.account_mut(member) {
                    account.bond = Some(Bond {
                        with: other.clone(),
                        state: BondState::Courting,
                        since: now,
                    });
                }
            }
            data.audit(
                now,
                "bond.began",
                &answerer,
                &answerer,
                &format!("courting {asker}"),
            );
        } else {
            if let Some(account) = data.account_mut(&asker) {
                account.bond_ask_refusals.push(BondRefusal {
                    with: answerer.clone(),
                    at: now,
                });
            }
            data.audit(
                now,
                "bond.ask_refused",
                &answerer,
                &answerer,
                &format!("refused {asker}"),
            );
        }
        self.save(&data).map_err(AccountsError::from)?;
        drop(data);
        self.bond_standing(&answerer, now)
            .ok_or(AccountsError::Rejected)
    }

    /// Either side ends the bond, at once (§6): the bond stops
    /// standing on both accounts, and a proposal standing inside
    /// it is withdrawn with it (§7). No reason is asked and none
    /// is kept. The answer is the partner's name, so the caller
    /// (the route) can leave the one private line in the pair's
    /// Talk thread.
    pub fn bond_end(&self, member: &str, now: u64) -> AccountsResult<String> {
        let member = normalize_name(member);
        let mut data = self.inner.lock().expect("accounts store lock");
        let partner = data
            .account(&member)
            .and_then(|account| account.bond.clone())
            .map(|bond| bond.with)
            .ok_or_else(|| AccountsError::Policy("No bond stands for you to end.".to_string()))?;
        for name in [&member, &partner] {
            if let Some(account) = data.account_mut(name) {
                account.bond = None;
                for proposal in account.proposals.iter_mut() {
                    if proposal.state == ProposalState::Standing {
                        proposal.state = ProposalState::Withdrawn;
                    }
                }
            }
        }
        data.audit(
            now,
            "bond.ended",
            &member,
            &member,
            &format!("bond with {partner} ended"),
        );
        self.save(&data).map_err(AccountsError::from)?;
        Ok(partner)
    }

    /// The Proposal (§7): inside a standing courting bond, one
    /// member chooses a stone and may add a letter of at most 333
    /// words. One proposal stands at a time, and after a NO the
    /// proposing waits 33 days, read from the record. The record
    /// is laid on both partners' accounts in the same save; the
    /// Talk delivery is the route's act, from the record this
    /// returns.
    pub fn bond_propose(
        &self,
        proposer: &str,
        stone: &str,
        letter: Option<&str>,
        now: u64,
    ) -> AccountsResult<ProposalRecord> {
        let proposer = normalize_name(proposer);
        let stone = stone.trim().to_string();
        if stone.is_empty() || stone.chars().count() > 64 {
            return Err(AccountsError::Policy(
                "A proposal chooses a stone — one sign from the Selwa set, set in the Ring."
                    .to_string(),
            ));
        }
        let letter = letter.map(str::trim).filter(|letter| !letter.is_empty());
        if let Some(letter) = letter
            && letter.split_whitespace().count() > PROPOSAL_LETTER_MAX_WORDS
        {
            return Err(AccountsError::Policy(
                "A proposal's letter is at most 333 words.".to_string(),
            ));
        }
        let letter = letter.map(str::to_string);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account(&proposer).ok_or(AccountsError::Rejected)?;
        if account_is_family(account) {
            return Err(AccountsError::Forbidden(
                "Family accounts do not walk the bond road — the bond is for grown members only."
                    .to_string(),
            ));
        }
        let bond = account.bond.clone().ok_or_else(|| {
            AccountsError::Policy(
                "A proposal lives inside a standing bond — and no bond stands for you.".to_string(),
            )
        })?;
        if bond.state == BondState::Betrothed {
            return Err(AccountsError::Policy(
                "You already stand betrothed — the question has been asked and answered."
                    .to_string(),
            ));
        }
        if account
            .proposals
            .iter()
            .any(|proposal| proposal.state == ProposalState::Standing)
        {
            return Err(AccountsError::Policy(
                "A proposal already stands unanswered — one at a time.".to_string(),
            ));
        }
        let last_no = account
            .proposals
            .iter()
            .filter(|proposal| proposal.from == proposer && proposal.state == ProposalState::No)
            .filter_map(|proposal| proposal.answered_at)
            .max();
        if let Some(answered_at) = last_no
            && answered_at.saturating_add(PROPOSAL_REFUSAL_COOLDOWN_SECONDS) > now
        {
            return Err(AccountsError::Policy(
                    "The last answer was no. Proposing again waits 33 days from it, and they have not run yet."
                        .to_string(),
                ));
        }
        let partner = bond.with.clone();
        let record = ProposalRecord {
            id: random_token().map_err(AccountsError::Internal)?,
            from: proposer.clone(),
            stone,
            letter,
            at: now,
            state: ProposalState::Standing,
            answered_at: None,
        };
        for name in [&proposer, &partner] {
            if let Some(account) = data.account_mut(name) {
                account.proposals.push(record.clone());
            }
        }
        data.audit(
            now,
            "bond.proposed",
            &proposer,
            &proposer,
            &format!("to {partner}"),
        );
        self.save(&data).map_err(AccountsError::from)?;
        Ok(record)
    }

    /// The Proposal's answer (§7): only the partner may answer —
    /// the proposer's own answer is refused, as is any answer
    /// when nothing stands. YES makes the bond betrothed on both
    /// accounts; NO seals the proposal (the record stays, in the
    /// pair's own history and nowhere else) and the bond stays
    /// courting — a no answers the question, it does not end the
    /// courtship. Nothing is announced either way.
    pub fn bond_propose_answer(
        &self,
        answerer: &str,
        yes: bool,
        now: u64,
    ) -> AccountsResult<ProposalRecord> {
        let answerer = normalize_name(answerer);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account(&answerer).ok_or(AccountsError::Rejected)?;
        if account_is_family(account) {
            return Err(AccountsError::Forbidden(
                "Family accounts do not walk the bond road — the bond is for grown members only."
                    .to_string(),
            ));
        }
        if account.bond.is_none() {
            return Err(AccountsError::Policy(
                "No bond stands for you, so no proposal stands within one.".to_string(),
            ));
        }
        let standing = account
            .proposals
            .iter()
            .find(|proposal| proposal.state == ProposalState::Standing)
            .cloned();
        let Some(mut record) = standing else {
            return Err(AccountsError::Policy(
                "No proposal stands for you to answer.".to_string(),
            ));
        };
        if record.from == answerer {
            return Err(AccountsError::Policy(
                "The proposal is yours — its answer is your partner's to give.".to_string(),
            ));
        }
        let partner = record.from.clone();
        record.state = if yes {
            ProposalState::Yes
        } else {
            ProposalState::No
        };
        record.answered_at = Some(now);
        for name in [&answerer, &partner] {
            if let Some(account) = data.account_mut(name) {
                if let Some(own) = account
                    .proposals
                    .iter_mut()
                    .find(|proposal| proposal.id == record.id)
                {
                    own.state = record.state;
                    own.answered_at = record.answered_at;
                }
                if yes && let Some(bond) = &mut account.bond {
                    bond.state = BondState::Betrothed;
                }
            }
        }
        if yes {
            data.audit(
                now,
                "bond.proposal_answered",
                &answerer,
                &answerer,
                "yes — betrothed",
            );
        } else {
            data.audit(
                now,
                "bond.proposal_answered",
                &answerer,
                &answerer,
                "no — the bond stays courting",
            );
        }
        self.save(&data).map_err(AccountsError::from)?;
        Ok(record)
    }

    /// Mints a member's Meet pass (§2): the claim machinery run
    /// in the other direction. The pass is
    /// `mkp1.<base64url(payload)>.<base64url(seal)>`, the seal
    /// HMAC-SHA256 over the literal `mkp1.<base64url(payload)>`
    /// under the bridge word — the very construction
    /// `verify_claim` reads, mirrored. The payload carries the
    /// member's name, a snapshot of their bond, and a 15-minute
    /// life in the claim clock's seconds. Only an entered,
    /// grown member is minted for: family accounts are refused,
    /// and without the bridge word no pass can be sealed at all.
    pub fn mint_meet_pass(&self, member: &str, now: u64) -> AccountsResult<String> {
        let member = normalize_name(member);
        let bond = {
            let data = self.inner.lock().expect("accounts store lock");
            let account = data.account(&member).ok_or(AccountsError::Rejected)?;
            if account.state != AccountState::Active {
                return Err(AccountsError::Rejected);
            }
            if account_is_family(account) {
                return Err(AccountsError::Forbidden(
                    "Family accounts do not enter Meet — the pass is for grown members only."
                        .to_string(),
                ));
            }
            account.bond.as_ref().map(|bond| BondBrief {
                with: bond.with.clone(),
                state: bond.state,
            })
        };
        let secret = self.bridge_secret().ok_or_else(|| {
            AccountsError::Policy(
                "The bridge word is not set on this Core, so no pass can be sealed here yet."
                    .to_string(),
            )
        })?;
        let payload = MeetPassPayload {
            v: 1,
            member,
            bond,
            iat: now,
            exp: now.saturating_add(MEET_PASS_TTL_SECONDS),
        };
        let body = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).map_err(|error| {
            AccountsError::Internal(format!("Could not seal the pass: {error}"))
        })?);
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());
        let seal = ring::hmac::sign(&key, format!("mkp1.{body}").as_bytes());
        Ok(format!(
            "mkp1.{body}.{}",
            URL_SAFE_NO_PAD.encode(seal.as_ref())
        ))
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
                keeping
                    .favorites
                    .retain(|key| !key.is_empty() && key.len() <= 300 && seen.insert(key.clone()));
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

    // ---- The member's shop + Pulse (PULSE.md §§2, 6) ----

    /// The member's shop keeping, if they have set one down.
    pub fn shop(&self, name: &str) -> Option<ShopKeeping> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name).and_then(|account| account.shop.clone())
    }

    /// Every member's shop keeping, in account order — the
    /// shops road's way of standing every shelf in a row.
    pub fn all_shops(&self) -> Vec<(String, ShopKeeping)> {
        let data = self.inner.lock().expect("accounts store lock");
        data.accounts
            .iter()
            .filter_map(|account| {
                account
                    .shop
                    .clone()
                    .map(|keeping| (account.name.clone(), keeping))
            })
            .collect()
    }

    /// Whether a member by this name stands in the record at
    /// all — the conduct road's way of refusing a case against
    /// a name nobody holds.
    pub fn member_exists(&self, name: &str) -> bool {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name).is_some()
    }

    /// The member who invited this member, read from the
    /// invited_by record, or None when no inviter stands
    /// (a seeded or founding account, or no such member). The
    /// Benevolence hearth visit reads it: a hearth is proven
    /// by a member who is neither its steward nor the
    /// steward's inviter.
    pub fn inviter_of(&self, name: &str) -> Option<String> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name)
            .and_then(|account| account.invited_by.clone())
    }

    /// Set the member's whole shop at once (None puts it down
    /// entirely). Validated whole before anything is written,
    /// like the Channels keeping: a refused shop writes
    /// nothing.
    pub fn set_shop(
        &self,
        name: &str,
        keeping: Option<ShopKeeping>,
        now: u64,
    ) -> AccountsResult<Option<ShopKeeping>> {
        if let Some(keeping) = &keeping {
            validate_shop(keeping)?;
        }
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.shop = keeping.clone();
        let detail = if keeping.is_some() { "set" } else { "cleared" };
        data.audit(now, "account.shop_set", &name, &name, detail);
        self.save(&data)?;
        Ok(keeping)
    }

    /// The shops this member's Pulse follows.
    pub fn pulse_follows(&self, name: &str) -> Vec<String> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name)
            .map(|account| account.pulse_follows.clone())
            .unwrap_or_default()
    }

    /// Set the member's whole follow list at once (PULSE.md
    /// §6): at most 64 names, each at most 40 letters; a troll
    /// mask is followed as `troll:<mask>`. Validated whole — a
    /// refused list writes nothing. Duplicates are spoken
    /// once.
    pub fn set_pulse_follows(
        &self,
        name: &str,
        follows: Vec<String>,
        now: u64,
    ) -> AccountsResult<Vec<String>> {
        if follows.len() > 64 {
            return Err(AccountsError::Policy(
                "a member follows at most 64 shops".to_string(),
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut cleaned: Vec<String> = Vec::new();
        for follow in &follows {
            let follow = follow.trim().to_string();
            if follow.is_empty() || follow.chars().count() > 40 {
                return Err(AccountsError::Policy(
                    "a followed name is spoken in at most 40 letters".to_string(),
                ));
            }
            if seen.insert(follow.clone()) {
                cleaned.push(follow);
            }
        }
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.pulse_follows = cleaned.clone();
        data.audit(now, "account.pulse_follows_set", &name, &name, "set");
        self.save(&data)?;
        Ok(cleaned)
    }

    // ---- The member's Meet photo (founder rule, 2026-11-30) ----

    /// The member's Meet photo: the pictures-shelf path they
    /// chose to stand as their photo in Meet, if they chose
    /// one. See `crate::meet_photo` for how it may be served.
    pub fn meet_photo(&self, name: &str) -> Option<String> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name)
            .and_then(|account| account.meet_photo.clone())
    }

    /// Set the member's whole Meet photo at once (None puts
    /// it down entirely). The path is a pictures-shelf path:
    /// at most 300 letters, no climbing out of the shelf.
    /// Validated whole — a refused path writes nothing. The
    /// road that calls this proves the picture stands on the
    /// shelf as an image before it is ever set.
    pub fn set_meet_photo(
        &self,
        name: &str,
        path: Option<String>,
        now: u64,
    ) -> AccountsResult<Option<String>> {
        let cleaned = match &path {
            Some(path) => {
                let path = path.trim().to_string();
                if path.is_empty()
                    || path.chars().count() > 300
                    || path.starts_with('/')
                    || path.split('/').any(|part| part == ".." || part.is_empty())
                {
                    return Err(AccountsError::Policy(
                        "a Meet photo is named by its path on the pictures shelf".to_string(),
                    ));
                }
                Some(path)
            }
            None => None,
        };
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.meet_photo = cleaned.clone();
        let detail = if cleaned.is_some() { "set" } else { "cleared" };
        data.audit(now, "account.meet_photo_set", &name, &name, detail);
        self.save(&data)?;
        Ok(cleaned)
    }

    // ---- The Table's sentences on the record (MODERATION.md §2.5) ----

    /// The warning standing on this member, if one stands.
    pub fn warning(&self, name: &str) -> Option<WarningMark> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name).and_then(|account| account.warning)
    }

    /// The demotion mask standing on this member, if one stands.
    pub fn demotion(&self, name: &str) -> Option<Demotion> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name).and_then(|account| account.demotion)
    }

    /// Record a decided warning on the member's account — the
    /// execution of a warning case's Remove verdict, spoken by
    /// the Table routes at the deciding vote.
    pub fn set_warning(&self, name: &str, case_id: u64, now: u64) -> AccountsResult<()> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.warning = Some(WarningMark { case_id, at: now });
        data.audit(now, "account.warning_set", &name, "table", "warned");
        self.save(&data)?;
        Ok(())
    }

    /// Lift a standing warning — the execution of an appeal's
    /// Restore verdict on the warning case.
    pub fn clear_warning(&self, name: &str, now: u64) -> AccountsResult<()> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.warning = None;
        data.audit(now, "account.warning_cleared", &name, "table", "restored");
        self.save(&data)?;
        Ok(())
    }

    /// Set the demotion mask on the member's account — the
    /// execution of a demotion case's Remove verdict.
    pub fn set_demotion(
        &self,
        name: &str,
        case_id: u64,
        warning_case_id: u64,
        now: u64,
    ) -> AccountsResult<()> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.demotion = Some(Demotion {
            case_id,
            warning_case_id,
            at: now,
        });
        data.audit(now, "account.demotion_set", &name, "table", "demoted");
        self.save(&data)?;
        Ok(())
    }

    /// Lift the demotion mask — the execution of a restoration
    /// case's Remove verdict, or of an appeal's Restore verdict
    /// on the demotion case.
    pub fn clear_demotion(&self, name: &str, now: u64) -> AccountsResult<()> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.demotion = None;
        data.audit(now, "account.demotion_cleared", &name, "table", "restored");
        self.save(&data)?;
        Ok(())
    }

    /// The freeze standing on this member, if one stands.
    pub fn frozen(&self, name: &str) -> Option<FrozenMark> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name)
            .and_then(|account| account.frozen.clone())
    }

    /// Whether a freeze stands on this member.
    pub fn is_frozen(&self, name: &str) -> bool {
        self.frozen(name).is_some()
    }

    /// The ban standing on this member, if one stands.
    pub fn banned(&self, name: &str) -> Option<BanMark> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name).and_then(|account| account.banned)
    }

    /// Record a freeze on the member's account — the
    /// execution of a Hunt case's verdict, spoken by the
    /// Table routes at the deciding vote, in the hand that
    /// carried it out.
    pub fn set_frozen(&self, name: &str, case_id: u64, by: &str, now: u64) -> AccountsResult<()> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.frozen = Some(FrozenMark {
            case_id,
            by: by.to_string(),
            at: now,
        });
        data.audit(now, "account.frozen_set", &name, "table", "frozen");
        self.save(&data)?;
        Ok(())
    }

    /// Lift a standing freeze — but only the freeze the named
    /// case set: a case lifts its own sentence, never
    /// another's. Returns `true` when a freeze was lifted.
    pub fn clear_frozen_for_case(
        &self,
        name: &str,
        case_id: u64,
        now: u64,
    ) -> AccountsResult<bool> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        if account.frozen.as_ref().map(|mark| mark.case_id) != Some(case_id) {
            return Ok(false);
        }
        account.frozen = None;
        data.audit(now, "account.frozen_cleared", &name, "table", "restored");
        self.save(&data)?;
        Ok(true)
    }

    /// Record a ban on the member's account — the execution
    /// of a Hunt case's Remove verdict. While it stands, the
    /// account authenticates as nothing at all.
    pub fn set_banned(&self, name: &str, case_id: u64, now: u64) -> AccountsResult<()> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        account.banned = Some(BanMark { case_id, at: now });
        data.audit(now, "account.banned_set", &name, "table", "banned");
        self.save(&data)?;
        Ok(())
    }

    /// Lift a standing ban — but only the ban the named case
    /// set. Returns `true` when a ban was lifted.
    pub fn clear_banned_for_case(
        &self,
        name: &str,
        case_id: u64,
        now: u64,
    ) -> AccountsResult<bool> {
        let name = normalize_name(name);
        let mut data = self.inner.lock().expect("accounts store lock");
        let account = data.account_mut(&name).ok_or(AccountsError::Rejected)?;
        if account.banned.map(|mark| mark.case_id) != Some(case_id) {
            return Ok(false);
        }
        account.banned = None;
        data.audit(now, "account.banned_cleared", &name, "table", "restored");
        self.save(&data)?;
        Ok(true)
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
        let dir = self.path.parent().map(|dir| dir.to_path_buf());
        let read_note = |name: &str| {
            dir.as_ref()
                .map(|dir| dir.join(name))
                .and_then(|path| crate::state_seal::read_to_string(path).ok())
                .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        };
        // The schedule standing belongs to the one member whose
        // world this Core serves (`backup_member_name` in
        // core.json, when set): any other signed-in member reads
        // their own jewel (who holds for whom) but never this
        // member's run standing.
        let world_member = read_note("core.json")
            .and_then(|config| {
                config
                    .get("backup_member_name")
                    .and_then(|value| value.as_str())
                    .map(|value| value.trim().to_lowercase())
            })
            .filter(|value| !value.is_empty());
        let is_world_member = world_member
            .as_deref()
            .map(|member| member == name)
            .unwrap_or(true);
        let last_run = if is_world_member {
            read_note("backup-last-run.json")
        } else {
            None
        }
        .map(|note| {
            serde_json::json!({
                "snapshot_id": note.get("snapshot_id").cloned().unwrap_or(serde_json::Value::Null),
                "complete": note.get("complete").cloned().unwrap_or(serde_json::json!(false)),
                "files": note.get("files").cloned().unwrap_or(serde_json::json!(0)),
            })
        });
        // The automatic schedule's standing, read from the same
        // state dir: when the last run landed, when the next is
        // due, whether the holder's copy is current, and how many
        // bytes have trickled out today (the ledger counts only
        // its own day; any other day reads as zero).
        let schedule = if is_world_member {
            read_note("backup-schedule.json")
        } else {
            None
        };
        let now_seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let bytes_copied_today = if !is_world_member {
            0
        } else {
            read_note("backup-ledger.json")
                .filter(|ledger| {
                    ledger.get("day").and_then(|day| day.as_str())
                        == Some(format!("{}", now_seconds / 86_400).as_str())
                })
                .and_then(|ledger| ledger.get("sent_bytes").and_then(|v| v.as_u64()))
                .unwrap_or(0)
        };
        let schedule_field = |key: &str| {
            schedule
                .as_ref()
                .and_then(|note| note.get(key).cloned())
                .unwrap_or(serde_json::Value::Null)
        };
        serde_json::json!({
            "held_by": held_by,
            "holds_for": holds_for,
            "last_run": last_run,
            "last_run_at": schedule_field("last_run_at"),
            "last_outcome": schedule_field("last_outcome"),
            "next_run_at": schedule_field("next_due_at"),
            "bytes_copied_today": bytes_copied_today,
            "holder_copy_current": schedule_field("holder_copy_current"),
        })
    }

    /// When this account's record was created. The Split's
    /// day-close eligibility reads it: a member joins a day's
    /// division only if they stood before that day closed
    /// (PROFIT-SHARING.md section 3.2).
    pub fn created_at(&self, name: &str) -> Option<u64> {
        let name = normalize_name(name);
        let data = self.inner.lock().expect("accounts store lock");
        data.account(&name).map(|account| account.created_at)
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
    pub fn login(
        &self,
        name: &str,
        password: &str,
        source: &str,
        now: u64,
    ) -> AccountsResult<IssuedSession> {
        let name = normalize_name(name);
        // A saved troll signs in by its spoken name; the name
        // resolves to the account's permanent key (Lane C-prime).
        let name = {
            let data = self.inner.lock().expect("accounts store lock");
            data.key_for(&name)
        };
        // The flood guard answers first, identically for real and
        // unknown names, so its refusals leak nothing.
        self.login_guard
            .lock()
            .expect("login guard lock")
            .check(&name, source, now)?;
        // Read what verification needs, then DROP the store lock:
        // Argon2 runs with no lock held, so a slow verify can no
        // longer stall every other account operation behind it.
        let stored_hash = {
            let data = self.inner.lock().expect("accounts store lock");
            if let Some(account) = data.account(&name) {
                account.throttle.check(now)?;
            }
            data.account(&name)
                .filter(|account| account.state == AccountState::Active)
                .and_then(|account| account.password_hash.clone())
        };
        let verified =
            verify_password(password, stored_hash.as_deref().unwrap_or(&self.dummy_hash));
        let mut data = self.inner.lock().expect("accounts store lock");
        if stored_hash.is_none() || !verified {
            self.login_guard
                .lock()
                .expect("login guard lock")
                .record_failure(&name, source, now);
            // Only a real account's failure is recorded and saved.
            // An unknown name's failure writes nothing at all — the
            // old shape rewrote the whole accounts snapshot for
            // every guessed name.
            if data.account(&name).is_some() {
                if let Some(account) = data.account_mut(&name) {
                    account.throttle.record_failure(now);
                }
                data.audit(now, "login.rejected", &name, "self", "bad credentials");
                self.save(&data).map_err(AccountsError::from)?;
            }
            return Err(AccountsError::Rejected);
        }
        self.login_guard
            .lock()
            .expect("login guard lock")
            .record_success(&name, source);
        if let Some(account) = data.account_mut(&name) {
            account.throttle.record_success();
        }
        data.audit(now, "login.success", &name, "self", "session issued");
        // A password login rides the account's first live
        // device (LOG IN ONCE): refresh stays sender-bound
        // to that device's key, exactly as before devices
        // were recorded.
        let login_device = data
            .account(&name)
            .and_then(|account| live_devices(account).into_iter().next())
            .map(|device| device.id);
        let session = issue_session(&mut data, &name, None, login_device.as_deref(), now)?;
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
        data.challenges
            .retain(|c| c.refresh_token_hash != token_hash);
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
        data.challenges
            .retain(|c| c.refresh_token_hash != token_hash);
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
        // LOG IN ONCE: refresh is sender-constrained to the
        // device THIS session family rides — its LIVE,
        // non-revoked registered key, never any other key on
        // the account. A family minted before devices were
        // recorded verifies against the activation key.
        let family_device_id = data
            .family(&family_id)
            .and_then(|family| family.device_id.clone());
        let pubkey = {
            let account = data.account(&account_name).ok_or(AccountsError::Rejected)?;
            match &family_device_id {
                Some(device_id) => all_devices(account)
                    .into_iter()
                    .find(|device| &device.id == device_id && !device.revoked)
                    .map(|device| device.key)
                    .ok_or(AccountsError::Rejected)?,
                None => account
                    .device_pubkey
                    .clone()
                    .ok_or(AccountsError::Rejected)?,
            }
        };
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
        // The device was seen, just now: its last_seen moves
        // on refresh, the cheap honest place (LOG IN ONCE).
        if let Some(device_id) = &family_device_id
            && let Some(account) = data.account_mut(&account_name)
        {
            materialize_devices(account);
            if let Some(device) = account
                .devices
                .iter_mut()
                .find(|device| &device.id == device_id)
            {
                device.last_seen_at = now;
            }
        }
        data.audit(now, "refresh.rotated", &account_name, "self", "rotated");
        let session = issue_session(&mut data, &account_name, Some(&family_id), None, now)?;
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
            && let Some(family) = data
                .families
                .iter_mut()
                .find(|family| family.family_id == record.family_id)
            && family.revoked_at.is_none()
        {
            family.revoked_at = Some(now);
            let account = family.account.clone();
            data.audit(now, "logout", &account, "self", "family revoked");
        }
        self.save(&data).map_err(AccountsError::from)?;
        Ok(())
    }

    /// Validates an access token for the routes that take one.
    /// Returns (account name, family id).
    pub fn authenticate_access(&self, access_token: &str, now: u64) -> Option<(String, String)> {
        self.authenticate_access_with_device(access_token, now)
            .map(|(account, family_id, _device)| (account, family_id))
    }

    /// [`AccountsStore::authenticate_access`], with the device
    /// the session rides: `(account, family_id, device_id)`.
    /// A session whose device has been revoked authenticates
    /// as nothing at all (LOG IN ONCE).
    pub fn authenticate_access_with_device(
        &self,
        access_token: &str,
        now: u64,
    ) -> Option<(String, String, Option<String>)> {
        let data = self.inner.lock().expect("accounts store lock");
        let token_hash = sha256_hex(access_token.trim().as_bytes());
        let record = data
            .access_tokens
            .iter()
            .find(|record| record.token_hash == token_hash && record.expires_at > now)?;
        // A banned account authenticates as nothing at all
        // (MODERATION.md): the ban is checked where the
        // account is resolved, before any family or device
        // standing is read.
        if data
            .account(&record.account)
            .map(|account| account.banned.is_some())
            .unwrap_or(false)
        {
            return None;
        }
        let family = data.family(&record.family_id)?;
        if family.revoked_at.is_some() || family.absolute_expires_at <= now {
            return None;
        }
        if let Some(device_id) = &family.device_id {
            let account = data.account(&record.account)?;
            let live = all_devices(account)
                .into_iter()
                .any(|device| &device.id == device_id && !device.revoked);
            if !live {
                return None;
            }
        }
        Some((
            record.account.clone(),
            record.family_id.clone(),
            family.device_id.clone(),
        ))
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
    device_id: Option<&str>,
    now: u64,
) -> AccountsResult<IssuedSession> {
    let (family_id, absolute_expires_at, family_device) = match family_id {
        Some(existing) => {
            let family = data.family(existing).ok_or(AccountsError::Rejected)?;
            let bound = device_id
                .map(str::to_string)
                .or_else(|| family.device_id.clone());
            (existing.to_string(), family.absolute_expires_at, bound)
        }
        None => {
            let family_id = uuid::Uuid::new_v4().to_string();
            let absolute_expires_at = now.saturating_add(REFRESH_ABSOLUTE_SECONDS);
            data.families.push(SessionFamily {
                family_id: family_id.clone(),
                account: account_name.to_string(),
                device_id: device_id.map(str::to_string),
                created_at: now,
                last_used_at: now,
                absolute_expires_at,
                revoked_at: None,
            });
            (
                family_id,
                absolute_expires_at,
                device_id.map(str::to_string),
            )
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
    let (display_name, troll) = data
        .account(account_name)
        .map(|account| {
            (
                account
                    .saved_name
                    .clone()
                    .unwrap_or_else(|| account_name.to_string()),
                account.troll,
            )
        })
        .unwrap_or_else(|| (account_name.to_string(), false));
    Ok(IssuedSession {
        display_name,
        troll,
        device_id: family_device,
        account_name: account_name.to_string(),
        access_token,
        refresh_token,
        family_id,
        access_expires_at_ms: access_expires_at.saturating_mul(1_000),
        refresh_expires_at_ms: absolute_expires_at.saturating_mul(1_000),
    })
}

/// The civil year a Unix second falls in (Howard Hinnant's
/// days-from-civil inverse): exact across leap years, unlike
/// a seconds-per-year division.
pub fn year_of_unix(now: u64) -> u32 {
    let days = (now / 86_400) as i64 + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let doe = (days - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    // The era arithmetic counts years from March 1; January and February
    // belong to the next civil year (found 2026-12-19: early-year dates read
    // a year short, so ages were a year young and a child born this year was
    // refused in January and February).
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let march_based = yoe as i64 + era * 400;
    (if mp >= 10 {
        march_based + 1
    } else {
        march_based
    }) as u32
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
        || name.starts_with("troll:")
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
/// The device-join grant's signed bytes (LOG IN ONCE, item
/// (g)) — the exact byte string an approving device signs
/// with its EC key (ECDSA P-256 over SHA-256, ASN.1 DER,
/// base64, the refresh signature's own shape):
///
/// ```text
/// macksie-device-join-v1\n<join_id>\n<new device pubkey>\n<user_code>
/// ```
///
/// The grant binds one waiting join, one new device key, and
/// the spoken code together; it is verified ONLY against the
/// approving session device's live registered key.
pub fn device_join_signed_bytes(join_id: &str, device_pubkey: &str, user_code: &str) -> Vec<u8> {
    format!("macksie-device-join-v1\n{join_id}\n{device_pubkey}\n{user_code}").into_bytes()
}

/// Verifies a device-join grant signature against a
/// registered device key (see [`device_join_signed_bytes`]).
pub fn verify_device_join_signature(
    pubkey_b64: &str,
    join_id: &str,
    device_pubkey: &str,
    user_code: &str,
    signature_b64: &str,
) -> bool {
    let Some(signature) = decode_b64_lenient(signature_b64) else {
        return false;
    };
    verify_device_signature(
        pubkey_b64,
        &device_join_signed_bytes(join_id, device_pubkey, user_code),
        &signature,
    )
}

/// Verifies a device-key signature over an exact message,
/// in the device-join grant's own formats (ECDSA P-256 over
/// SHA-256, ASN.1 DER signature, base64 — the signature is
/// decoded leniently, like the grant's). The Papers' signing
/// (slice W2) rides this: the message there is the 32 raw
/// bytes of an agreement text's SHA-256 hash.
pub fn verify_device_signature_base64(
    pubkey_b64: &str,
    message: &[u8],
    signature_b64: &str,
) -> bool {
    let Some(signature) = decode_b64_lenient(signature_b64) else {
        return false;
    };
    verify_device_signature(pubkey_b64, message, &signature)
}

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
    const TEST_SPKI_B64: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";

    fn temp_store() -> (tempfile::TempDir, AccountsStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = load_accounts_store(Some(dir.path())).expect("store loads");
        (dir, store)
    }

    #[test]
    fn phone_check_counts_wrong_codes_and_burns_at_the_cap() {
        let (_dir, store) = temp_store();
        let now = 1_700_000_000;
        store.seed_account("phonemember", now).expect("seed");
        let good = crate::phone::code_hash("123456");
        let wrong = crate::phone::code_hash("999999");
        store
            .phone_begin("phonemember", "+15551234567", &good, now)
            .expect("begin");
        let record = store.phone_record("phonemember").expect("record");
        assert!(!record.verified);
        // Four wrong tries are refused but the code stands.
        for _ in 0..4 {
            assert!(store.phone_confirm("phonemember", &wrong, now).is_err());
        }
        // The fifth burns it — even the right code is now refused.
        let burned = store.phone_confirm("phonemember", &wrong, now);
        assert!(burned.is_err());
        assert!(store.phone_confirm("phonemember", &good, now).is_err());
        // A fresh check with a new code verifies, and removal
        // returns the account to none.
        store
            .phone_begin("phonemember", "+15551234567", &good, now)
            .expect("begin again");
        store
            .phone_confirm("phonemember", &good, now)
            .expect("confirm");
        assert!(store.phone_record("phonemember").expect("record").verified);
        store.phone_remove("phonemember", now).expect("remove");
        assert!(store.phone_record("phonemember").is_none());
        // The troll gate reads demotion as troll state.
        assert!(!store.is_troll_state("phonemember"));
        store
            .set_demotion("phonemember", 7, 6, now)
            .expect("demote");
        assert!(store.is_troll_state("phonemember"));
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
        assert!(
            store.pins("dame").is_empty(),
            "a refused map writes nothing"
        );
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
            favorites: vec![
                "live/101".to_string(),
                "vod/55".to_string(),
                "live/101".to_string(),
            ],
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
        assert_eq!(
            saved.favorites,
            vec!["live/101".to_string(), "vod/55".to_string()]
        );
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
        store
            .set_iptv("dame", Some(keeping.clone()), now)
            .expect("set");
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
            let keeping = IptvKeeping {
                source: Some(source),
                favorites: vec![],
            };
            assert!(
                store.set_iptv("dame", Some(keeping), now).is_err(),
                "a source the website refuses is refused here"
            );
        }
        let many = IptvKeeping {
            source: None,
            favorites: (0..513).map(|i| format!("live/{i}")).collect(),
        };
        assert!(
            store.set_iptv("dame", Some(many), now).is_err(),
            "the favourites bound stands"
        );
        assert!(
            store.iptv("dame").is_none(),
            "a refused keeping writes nothing"
        );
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
            store.login("dame", &code, "local", now),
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
        assert!(
            store
                .authenticate_access(&session.access_token, now)
                .is_some()
        );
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
        assert!(
            !store
                .set_backup_holder("dame", "knight", now)
                .expect("again")
        );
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
                store.login("dame", "wrong password entirely", "local", last),
                Err(AccountsError::Rejected)
            ));
        }
        // Locked now: even the right password waits.
        assert!(matches!(
            store.login("dame", "a long and winding passphrase", "local", last + 100),
            Err(AccountsError::Throttled { .. })
        ));
        store.rearm("dame", last + 101).expect("rearm");
        assert!(
            store
                .login("dame", "a long and winding passphrase", "local", last + 101)
                .is_ok()
        );
    }

    #[test]
    fn login_failures_never_disable_and_unknown_names_write_nothing() {
        let (dir, store) = temp_store();
        let now = 5_000_000;
        let _ = activate_fully(&store, now);
        // Twenty failures, spaced past every window: the old shape
        // disabled the account permanently at the twentieth. The
        // refusal must be a (long) throttle, never Disabled.
        let mut last = now;
        for attempt in 0..20_u32 {
            last = now + u64::from(attempt) * 4_000;
            assert!(matches!(
                store.login("dame", "wrong password entirely", "local", last),
                Err(AccountsError::Rejected)
            ));
        }
        assert!(matches!(
            store.login("dame", "a long and winding passphrase", "local", last + 10),
            Err(AccountsError::Throttled { .. })
        ));
        // After the long lock runs out, the right word works again
        // with no founder rearm — nothing was ever disabled.
        assert!(
            store
                .login(
                    "dame",
                    "a long and winding passphrase",
                    "local",
                    last + DISABLE_LOCK_SECONDS + 1,
                )
                .is_ok()
        );
        // An unknown name's failure writes nothing: the accounts
        // file is byte-identical afterwards.
        let path = dir.path().join(ACCOUNTS_FILE);
        let before = crate::state_seal::read(&path).expect("accounts file");
        let later = last + DISABLE_LOCK_SECONDS + 100;
        assert!(matches!(
            store.login("nosuchname", "whatever password", "local", later),
            Err(AccountsError::Rejected)
        ));
        let after = crate::state_seal::read(&path).expect("accounts file");
        assert_eq!(
            before, after,
            "an unknown name's failure must not rewrite the store"
        );
    }

    #[test]
    fn login_pair_lockout_binds_the_source_not_the_member() {
        let (_dir, store) = temp_store();
        let now = 6_000_000;
        let _ = activate_fully(&store, now);
        // Five rapid failures from one source lock that pair.
        for _ in 0..PAIR_LOCK_FAILURES {
            assert!(matches!(
                store.login("dame", "wrong password entirely", "203.0.113.7", now),
                Err(AccountsError::Rejected)
            ));
        }
        // Even the right word waits — from that source.
        assert!(matches!(
            store.login(
                "dame",
                "a long and winding passphrase",
                "203.0.113.7",
                now + 2
            ),
            Err(AccountsError::Throttled { .. })
        ));
        // From anywhere else, the member signs in fine.
        assert!(
            store
                .login("dame", "a long and winding passphrase", "local", now + 2)
                .is_ok()
        );
        // And an unknown name from the locked pair's neighbour
        // source draws the same Rejected as any bad login.
        assert!(matches!(
            store.login("nosuchname", "whatever password", "203.0.113.7", now + 2),
            Err(AccountsError::Rejected)
        ));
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
        assert!(PASSWORD_BLOCKLIST.contains(&"maxwell"));
        assert!(check_password_policy("maxwell", "dame").is_err());
        assert!(check_password_policy("Maxwell", "dame").is_err());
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

    // ---- The Bond and the Meet pass (MEET-COURTING-PROPOSAL §§2, 6, 7) ----

    /// Activates a named lab member end to end (seed, code,
    /// ticket, completion) — the bond tests' standing start.
    fn activate_member(store: &AccountsStore, name: &str, now: u64) {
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
            .expect("complete");
    }

    /// Asks and answers yes: a standing courting bond between
    /// the two, on both records.
    fn bond_pair(store: &AccountsStore, asker: &str, answerer: &str, now: u64) {
        store.bond_ask(asker, answerer, now).expect("ask");
        store.bond_answer(answerer, true, now).expect("answer");
    }

    #[test]
    fn bond_ask_and_answer_make_the_bond_stand_on_both_accounts() {
        let (_dir, store) = temp_store();
        let now = 1_000_000;
        activate_member(&store, "lab-knight", now);
        activate_member(&store, "lab-dame", now);

        let standing = store.bond_ask("lab-knight", "lab-dame", now).expect("ask");
        let ask_out = standing.ask_out.expect("ask out stands");
        assert_eq!(ask_out.with, "lab-dame");
        assert_eq!(ask_out.at, now);
        assert_eq!(ask_out.expires_at, now + BOND_ASK_TTL_SECONDS);
        assert!(standing.bond.is_none(), "an ask is not a bond");

        let asked = store.bond_standing("lab-dame", now).expect("standing");
        let ask_in = asked.ask_in.expect("ask in stands");
        assert_eq!(ask_in.with, "lab-knight");
        assert_eq!(ask_in.expires_at, now + BOND_ASK_TTL_SECONDS);

        // The asker cannot answer their own ask: the answer is
        // the asked's key to turn.
        assert!(matches!(
            store.bond_answer("lab-knight", true, now),
            Err(AccountsError::Policy(_))
        ));

        let answered = store.bond_answer("lab-dame", true, now).expect("answer");
        assert_eq!(
            answered.bond,
            Some(BondBrief {
                with: "lab-knight".to_string(),
                state: BondState::Courting,
            })
        );
        assert_eq!(
            store.bond_brief("lab-knight"),
            Some(BondBrief {
                with: "lab-dame".to_string(),
                state: BondState::Courting,
            })
        );
        let knight = store.bond_standing("lab-knight", now).expect("standing");
        assert!(
            knight.ask_out.is_none() && knight.ask_in.is_none(),
            "the ask is spent"
        );
    }

    #[test]
    fn bond_refusals_are_plain_and_nothing_stands() {
        let (_dir, store) = temp_store();
        let now = 2_000_000;
        activate_member(&store, "lab-knight", now);
        activate_member(&store, "lab-dame", now);
        activate_member(&store, "lab-third", now);
        store
            .seed_account("lab-pending", now)
            .expect("seed pending");

        // Self.
        assert!(matches!(
            store.bond_ask("lab-knight", "lab-knight", now),
            Err(AccountsError::Policy(_))
        ));
        // Unknown member.
        assert!(matches!(
            store.bond_ask("lab-knight", "lab-nobody", now),
            Err(AccountsError::Policy(_))
        ));
        // A member who has not entered yet.
        assert!(matches!(
            store.bond_ask("lab-knight", "lab-pending", now),
            Err(AccountsError::Policy(_))
        ));

        // An ask standing blocks every other ask touching either side.
        store.bond_ask("lab-knight", "lab-dame", now).expect("ask");
        assert!(matches!(
            store.bond_ask("lab-knight", "lab-third", now),
            Err(AccountsError::Policy(_))
        ));
        assert!(matches!(
            store.bond_ask("lab-dame", "lab-third", now),
            Err(AccountsError::Policy(_))
        ));
        assert!(matches!(
            store.bond_ask("lab-third", "lab-dame", now),
            Err(AccountsError::Policy(_))
        ));
        assert!(matches!(
            store.bond_ask("lab-third", "lab-knight", now),
            Err(AccountsError::Policy(_))
        ));

        // A bond standing blocks asks from and to both partners.
        store.bond_answer("lab-dame", true, now).expect("answer");
        assert!(matches!(
            store.bond_ask("lab-third", "lab-knight", now),
            Err(AccountsError::Policy(_))
        ));
        assert!(matches!(
            store.bond_ask("lab-dame", "lab-third", now),
            Err(AccountsError::Policy(_))
        ));
    }

    #[test]
    fn bond_refused_ask_waits_thirty_three_days() {
        let (_dir, store) = temp_store();
        let now = 3_000_000;
        activate_member(&store, "lab-knight", now);
        activate_member(&store, "lab-dame", now);
        activate_member(&store, "lab-third", now);

        store.bond_ask("lab-knight", "lab-dame", now).expect("ask");
        let refused = store.bond_answer("lab-dame", false, now).expect("refuse");
        assert!(refused.bond.is_none(), "a refusal makes no bond");
        assert!(store.bond_brief("lab-knight").is_none());

        // The wait stands on the asker's own standing, and only
        // against the member who refused.
        let standing = store.bond_standing("lab-knight", now).expect("standing");
        assert_eq!(standing.ask_cooldowns.len(), 1);
        assert_eq!(standing.ask_cooldowns[0].with, "lab-dame");
        assert_eq!(
            standing.ask_cooldowns[0].until,
            now + BOND_ASK_REFUSAL_COOLDOWN_SECONDS
        );
        assert!(matches!(
            store.bond_ask("lab-knight", "lab-dame", now + 100),
            Err(AccountsError::Policy(_))
        ));
        assert!(matches!(
            store.bond_ask(
                "lab-knight",
                "lab-dame",
                now + BOND_ASK_REFUSAL_COOLDOWN_SECONDS - 1
            ),
            Err(AccountsError::Policy(_))
        ));
        // Another member is another question entirely.
        store
            .bond_ask("lab-knight", "lab-third", now + 100)
            .expect("ask third");
        store
            .bond_answer("lab-third", false, now + 100)
            .expect("refuse third");
        // And when the 33 days have run, asking again opens.
        store
            .bond_ask(
                "lab-knight",
                "lab-dame",
                now + BOND_ASK_REFUSAL_COOLDOWN_SECONDS,
            )
            .expect("ask after the wait");
    }

    #[test]
    fn bond_family_accounts_are_refused_at_every_bond_road() {
        let (_dir, store) = temp_store();
        let now = 4_000_000;
        activate_member(&store, "lab-knight", now);
        activate_member(&store, "lab-dame", now);
        activate_member(&store, "lab-kid", now);
        store.set_family("lab-kid", true, now).expect("mark family");
        assert!(store.is_family("lab-kid"));

        // As the asker, and as the asked.
        assert!(matches!(
            store.bond_ask("lab-kid", "lab-dame", now),
            Err(AccountsError::Forbidden(_))
        ));
        assert!(matches!(
            store.bond_ask("lab-knight", "lab-kid", now),
            Err(AccountsError::Forbidden(_))
        ));
        // At the answer: an ask made while both stood grown does
        // not complete once either side is family-class.
        store.bond_ask("lab-knight", "lab-dame", now).expect("ask");
        store
            .set_family("lab-dame", true, now)
            .expect("mark family");
        assert!(matches!(
            store.bond_answer("lab-dame", true, now),
            Err(AccountsError::Forbidden(_))
        ));
        // And at the pass.
        assert!(matches!(
            store.mint_meet_pass("lab-kid", now),
            Err(AccountsError::Forbidden(_))
        ));
    }

    #[test]
    fn bond_ask_fades_after_thirty_three_days() {
        let (_dir, store) = temp_store();
        let now = 5_000_000;
        activate_member(&store, "lab-knight", now);
        activate_member(&store, "lab-dame", now);

        store.bond_ask("lab-knight", "lab-dame", now).expect("ask");
        let faded_at = now + BOND_ASK_TTL_SECONDS;
        // At the fade the answer finds nothing...
        assert!(matches!(
            store.bond_answer("lab-dame", true, faded_at),
            Err(AccountsError::Policy(_))
        ));
        // ...the standing reads empty on both sides...
        let knight = store
            .bond_standing("lab-knight", faded_at)
            .expect("standing");
        let dame = store.bond_standing("lab-dame", faded_at).expect("standing");
        assert!(knight.ask_out.is_none() && dame.ask_in.is_none());
        // ...and a fresh ask may be made.
        store
            .bond_ask("lab-knight", "lab-dame", faded_at)
            .expect("ask again");
    }

    #[test]
    fn bond_end_withdraws_a_standing_proposal() {
        let (_dir, store) = temp_store();
        let now = 6_000_000;
        activate_member(&store, "lab-knight", now);
        activate_member(&store, "lab-dame", now);
        bond_pair(&store, "lab-knight", "lab-dame", now);
        store
            .bond_propose("lab-knight", "✿", Some("Will you?"), now)
            .expect("propose");

        let partner = store.bond_end("lab-dame", now).expect("end");
        assert_eq!(partner, "lab-knight");
        assert!(store.bond_brief("lab-knight").is_none());
        assert!(store.bond_brief("lab-dame").is_none());
        for member in ["lab-knight", "lab-dame"] {
            let standing = store.bond_standing(member, now).expect("standing");
            assert!(standing.standing_proposal.is_none(), "no proposal stands");
            assert_eq!(standing.proposals.len(), 1);
            assert_eq!(standing.proposals[0].state, ProposalState::Withdrawn);
        }
        // Ending what does not stand is refused.
        assert!(matches!(
            store.bond_end("lab-dame", now),
            Err(AccountsError::Policy(_))
        ));
    }

    #[test]
    fn bond_propose_happy_path_and_one_at_a_time() {
        let (_dir, store) = temp_store();
        let now = 7_000_000;
        activate_member(&store, "lab-knight", now);
        activate_member(&store, "lab-dame", now);

        // No bond, no proposal.
        assert!(matches!(
            store.bond_propose("lab-knight", "✿", None, now),
            Err(AccountsError::Policy(_))
        ));
        bond_pair(&store, "lab-knight", "lab-dame", now);

        // A letter of 334 words is refused; 333 stands.
        let too_long = vec!["word"; 334].join(" ");
        assert!(matches!(
            store.bond_propose("lab-knight", "✿", Some(&too_long), now),
            Err(AccountsError::Policy(_))
        ));
        let letter = vec!["word"; 333].join(" ");
        let record = store
            .bond_propose("lab-knight", "✿", Some(&letter), now)
            .expect("propose");
        assert_eq!(record.state, ProposalState::Standing);
        assert_eq!(record.from, "lab-knight");
        // The record rests on both accounts.
        let dame = store.bond_standing("lab-dame", now).expect("standing");
        assert_eq!(
            dame.standing_proposal.as_ref().map(|p| p.id.as_str()),
            Some(record.id.as_str())
        );

        // One at a time, from either side.
        assert!(matches!(
            store.bond_propose("lab-dame", "❀", None, now),
            Err(AccountsError::Policy(_))
        ));
        // The proposer's own answer is refused.
        assert!(matches!(
            store.bond_propose_answer("lab-knight", true, now),
            Err(AccountsError::Policy(_))
        ));

        let answered = store
            .bond_propose_answer("lab-dame", true, now)
            .expect("answer yes");
        assert_eq!(answered.state, ProposalState::Yes);
        assert_eq!(answered.answered_at, Some(now));
        assert_eq!(
            store.bond_brief("lab-knight"),
            Some(BondBrief {
                with: "lab-dame".to_string(),
                state: BondState::Betrothed,
            })
        );
        assert_eq!(
            store.bond_brief("lab-dame").map(|brief| brief.state),
            Some(BondState::Betrothed)
        );
        // Betrothed, the question cannot be asked again.
        assert!(matches!(
            store.bond_propose("lab-knight", "✿", None, now),
            Err(AccountsError::Policy(_))
        ));
    }

    #[test]
    fn bond_proposal_no_keeps_courting_and_the_cooldown_reads_from_the_record() {
        let (_dir, store) = temp_store();
        let now = 8_000_000;
        activate_member(&store, "lab-knight", now);
        activate_member(&store, "lab-dame", now);
        bond_pair(&store, "lab-knight", "lab-dame", now);

        store
            .bond_propose("lab-knight", "✿", None, now)
            .expect("propose");
        let answered = store
            .bond_propose_answer("lab-dame", false, now + 10)
            .expect("answer no");
        assert_eq!(answered.state, ProposalState::No);

        // The bond stays courting, on both records.
        assert_eq!(
            store.bond_brief("lab-knight").map(|brief| brief.state),
            Some(BondState::Courting)
        );
        assert_eq!(
            store.bond_brief("lab-dame").map(|brief| brief.state),
            Some(BondState::Courting)
        );
        // The sealed record stays in the pair's own history.
        let dame = store.bond_standing("lab-dame", now + 10).expect("standing");
        assert!(dame.standing_proposal.is_none());
        assert_eq!(dame.proposals.len(), 1);
        assert_eq!(dame.proposals[0].state, ProposalState::No);

        // The refused proposer waits 33 days, read from the record...
        let knight = store
            .bond_standing("lab-knight", now + 10)
            .expect("standing");
        assert_eq!(
            knight.proposal_cooldown_until,
            Some(now + 10 + PROPOSAL_REFUSAL_COOLDOWN_SECONDS)
        );
        assert!(matches!(
            store.bond_propose("lab-knight", "❀", None, now + 20),
            Err(AccountsError::Policy(_))
        ));
        // ...but the wait is the proposer's: the partner's own
        // asking is a different act and is not cooled.
        store
            .bond_propose("lab-dame", "❀", None, now + 20)
            .expect("partner proposes");
        // And once the wait has run, the refused proposer may ask
        // again (the partner's proposal answered first).
        store
            .bond_propose_answer("lab-knight", false, now + 30)
            .expect("answer partner no");
        store
            .bond_propose(
                "lab-knight",
                "✿",
                None,
                now + 10 + PROPOSAL_REFUSAL_COOLDOWN_SECONDS,
            )
            .expect("propose after the wait");
    }

    #[test]
    fn bond_state_survives_a_store_reload() {
        let (dir, store) = temp_store();
        let now = 9_000_000;
        activate_member(&store, "lab-knight", now);
        activate_member(&store, "lab-dame", now);
        bond_pair(&store, "lab-knight", "lab-dame", now);
        store
            .bond_propose("lab-knight", "✿", None, now)
            .expect("propose");
        let reloaded = load_accounts_store(Some(dir.path())).expect("reload");
        assert_eq!(
            reloaded.bond_brief("lab-dame"),
            Some(BondBrief {
                with: "lab-knight".to_string(),
                state: BondState::Courting,
            })
        );
        let standing = reloaded.bond_standing("lab-dame", now).expect("standing");
        assert!(standing.standing_proposal.is_some());
    }

    #[test]
    fn bond_fields_default_on_a_snapshot_written_before_the_bond() {
        // An accounts.json from before the bond existed carries
        // none of the new fields; serde defaults must load it
        // unchanged, with an empty bond standing.
        let dir = tempfile::tempdir().expect("tempdir");
        let snapshot = serde_json::json!({
            "accounts": [{
                "name": "oldone",
                "state": "active",
                "password_hash": null,
                "backup_email": null,
                "device_pubkey": null,
                "created_at": 7,
            }],
        });
        std::fs::write(
            dir.path().join(ACCOUNTS_FILE),
            serde_json::to_vec(&snapshot).expect("serialize"),
        )
        .expect("write snapshot");
        let store = load_accounts_store(Some(dir.path())).expect("store loads");
        let standing = store.bond_standing("oldone", 1_000).expect("standing");
        assert!(standing.bond.is_none());
        assert!(standing.ask_out.is_none() && standing.ask_in.is_none());
        assert!(standing.proposals.is_empty());
        assert!(!store.is_family("oldone"));
    }

    #[test]
    fn meet_pass_is_sealed_with_the_bridge_word_and_reads_back() {
        let (_dir, store) = temp_store();
        let now = 10_000_000;
        activate_member(&store, "lab-knight", now);
        activate_member(&store, "lab-dame", now);

        // No bridge word on this Core: no pass can be sealed.
        assert!(matches!(
            store.mint_meet_pass("lab-knight", now),
            Err(AccountsError::Policy(_))
        ));
        store
            .set_bridge_word("a long enough bridge word for the lab")
            .expect("set bridge word");

        let pass = store.mint_meet_pass("lab-knight", now).expect("mint");
        // The hand-built verifier: the entrance's future check,
        // mirrored — shape, then the seal over the literal
        // `mkp1.<body>` under the bridge word, then the payload.
        let mut parts = pass.split('.');
        assert_eq!(parts.next(), Some("mkp1"));
        let body = parts.next().expect("body");
        let seal = parts.next().expect("seal");
        assert!(parts.next().is_none(), "exactly three parts");
        let seal_bytes = URL_SAFE_NO_PAD.decode(seal).expect("seal decodes");
        let key = ring::hmac::Key::new(
            ring::hmac::HMAC_SHA256,
            b"a long enough bridge word for the lab",
        );
        ring::hmac::verify(&key, format!("mkp1.{body}").as_bytes(), &seal_bytes)
            .expect("the seal reads true under the bridge word");
        // A forged seal does not read true.
        let forged = URL_SAFE_NO_PAD.encode([7_u8; 32]);
        let forged_bytes = URL_SAFE_NO_PAD.decode(forged).expect("decode");
        assert!(
            ring::hmac::verify(&key, format!("mkp1.{body}").as_bytes(), &forged_bytes).is_err(),
            "a forged seal is refused"
        );
        let payload: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(body).expect("body decodes"))
                .expect("payload parses");
        assert_eq!(payload["v"], 1);
        assert_eq!(payload["member"], "lab-knight");
        assert_eq!(payload["bond"], serde_json::Value::Null);
        assert_eq!(payload["iat"], now);
        assert_eq!(payload["exp"], now + MEET_PASS_TTL_SECONDS);
        assert_eq!(MEET_PASS_TTL_SECONDS, 900);

        // Bonded, the pass carries the snapshot of the bond.
        bond_pair(&store, "lab-knight", "lab-dame", now);
        let pass = store
            .mint_meet_pass("lab-knight", now)
            .expect("mint bonded");
        let body = pass.split('.').nth(1).expect("body");
        let payload: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(body).expect("body decodes"))
                .expect("payload parses");
        assert_eq!(payload["bond"]["with"], "lab-dame");
        assert_eq!(payload["bond"]["state"], "courting");

        // A member who has not entered is not minted for.
        store
            .seed_account("lab-pending", now)
            .expect("seed pending");
        assert!(matches!(
            store.mint_meet_pass("lab-pending", now),
            Err(AccountsError::Rejected)
        ));
    }
    fn a_listing(id: &str) -> Listing {
        Listing {
            id: id.to_string(),
            title: "A made thing".to_string(),
            words: "Made by hand.".to_string(),
            price_cents: 500,
            kind: ListingKind::Thing,
            printful: None,
        }
    }

    #[test]
    fn shop_keeping_stands_validated_and_follows_the_member() {
        let (_dir, store) = temp_store();
        let now = 1_000;
        store.seed_account("dame", now).expect("seed");
        assert_eq!(store.shop("dame"), None);
        let keeping = ShopKeeping {
            sign: "Dame's Shelf".to_string(),
            open: true,
            listings: vec![a_listing("mug")],
            pay_words: None,
        };
        let saved = store
            .set_shop("dame", Some(keeping.clone()), now)
            .expect("set shop");
        assert_eq!(saved, Some(keeping.clone()));
        assert_eq!(store.shop("dame"), Some(keeping));
        // Putting the shop down is the member's own act.
        assert_eq!(store.set_shop("dame", None, now).expect("clear"), None);
        assert_eq!(store.shop("dame"), None);
    }

    #[test]
    fn shop_keeping_refuses_the_overfull_and_the_duplicated() {
        let (_dir, store) = temp_store();
        let now = 1_000;
        store.seed_account("dame", now).expect("seed");
        let good = ShopKeeping {
            sign: "Dame's Shelf".to_string(),
            open: true,
            listings: vec![a_listing("mug")],
            pay_words: None,
        };
        store
            .set_shop("dame", Some(good.clone()), now)
            .expect("set");
        // Sign too long.
        let mut bad = good.clone();
        bad.sign = "x".repeat(61);
        assert!(store.set_shop("dame", Some(bad), now).is_err());
        // Shelf too full.
        let mut bad = good.clone();
        bad.listings = (0..34).map(|i| a_listing(&format!("l{i}"))).collect();
        assert!(store.set_shop("dame", Some(bad), now).is_err());
        // Two listings, one name.
        let mut bad = good.clone();
        bad.listings = vec![a_listing("mug"), a_listing("mug")];
        assert!(store.set_shop("dame", Some(bad), now).is_err());
        // A fulfillment note too long.
        let mut bad = good.clone();
        bad.listings[0].printful = Some("n".repeat(121));
        assert!(store.set_shop("dame", Some(bad), now).is_err());
        // Every refusal wrote nothing.
        assert_eq!(store.shop("dame"), Some(good));
    }

    #[test]
    fn pulse_follows_are_bounded_and_spoken_once() {
        let (_dir, store) = temp_store();
        let now = 1_000;
        store.seed_account("dame", now).expect("seed");
        let saved = store
            .set_pulse_follows(
                "dame",
                vec![
                    "knight".to_string(),
                    "troll:bramble".to_string(),
                    "knight".to_string(),
                ],
                now,
            )
            .expect("set follows");
        assert_eq!(saved, vec!["knight", "troll:bramble"]);
        assert_eq!(store.pulse_follows("dame"), saved);
        // Too many names, and an over-long name, both refuse whole.
        let many: Vec<String> = (0..65).map(|i| format!("shop{i}")).collect();
        assert!(store.set_pulse_follows("dame", many, now).is_err());
        assert!(
            store
                .set_pulse_follows("dame", vec!["x".repeat(41)], now)
                .is_err()
        );
        assert_eq!(
            store.pulse_follows("dame"),
            saved,
            "a refused list writes nothing"
        );
    }

    #[test]
    fn warning_and_demotion_stand_and_lift_on_the_record() {
        let (dir, store) = temp_store();
        let now = 1_000;
        store.seed_account("dame", now).expect("seed");
        assert_eq!(store.warning("dame"), None);
        assert_eq!(store.demotion("dame"), None);
        store.set_warning("dame", 7, now).expect("warn");
        assert_eq!(
            store.warning("dame"),
            Some(WarningMark {
                case_id: 7,
                at: now
            })
        );
        store.set_demotion("dame", 9, 7, now + 10).expect("demote");
        assert_eq!(
            store.demotion("dame"),
            Some(Demotion {
                case_id: 9,
                warning_case_id: 7,
                at: now + 10
            })
        );
        store.clear_demotion("dame", now + 20).expect("restore");
        assert_eq!(store.demotion("dame"), None);
        store
            .clear_warning("dame", now + 30)
            .expect("clear warning");
        assert_eq!(store.warning("dame"), None);
        // The marks survive a reload like everything on the record.
        store.set_warning("dame", 11, now).expect("warn again");
        let reloaded = load_accounts_store(Some(dir.path())).expect("reload");
        assert_eq!(
            reloaded.warning("dame"),
            Some(WarningMark {
                case_id: 11,
                at: now
            })
        );
    }

    #[test]
    fn freeze_stands_and_clears_only_for_its_case() {
        let (_dir, store) = temp_store();
        let now = 2_000;
        store.seed_account("dame", now).expect("seed");
        assert_eq!(store.frozen("dame"), None);
        assert!(!store.is_frozen("dame"));
        store.set_frozen("dame", 7, "knight", now).expect("freeze");
        assert!(store.is_frozen("dame"));
        assert_eq!(
            store.frozen("dame"),
            Some(FrozenMark {
                case_id: 7,
                by: "knight".to_string(),
                at: now
            })
        );
        // Another case's word does not lift this freeze.
        assert!(
            !store
                .clear_frozen_for_case("dame", 8, now + 10)
                .expect("wrong case")
        );
        assert!(store.is_frozen("dame"));
        // Its own case lifts it, once.
        assert!(
            store
                .clear_frozen_for_case("dame", 7, now + 20)
                .expect("its case")
        );
        assert_eq!(store.frozen("dame"), None);
        assert!(
            !store
                .clear_frozen_for_case("dame", 7, now + 30)
                .expect("already clear")
        );
    }

    #[test]
    fn a_ban_blocks_authentication_and_lifts_only_for_its_case() {
        let (_dir, store) = temp_store();
        let now = 5_600_000;
        let session = activate_named_key(&store, "dame", TEST_SPKI_B64, now);
        assert!(
            store
                .authenticate_access(&session.access_token, now)
                .is_some()
        );
        assert!(
            store
                .authenticate_access_with_device(&session.access_token, now)
                .is_some()
        );
        store.set_banned("dame", 42, now).expect("ban");
        assert_eq!(
            store.banned("dame"),
            Some(BanMark {
                case_id: 42,
                at: now
            })
        );
        assert!(
            store
                .authenticate_access(&session.access_token, now)
                .is_none()
        );
        assert!(
            store
                .authenticate_access_with_device(&session.access_token, now)
                .is_none()
        );
        // Another case's word does not lift this ban.
        assert!(
            !store
                .clear_banned_for_case("dame", 41, now + 10)
                .expect("wrong case")
        );
        assert!(
            store
                .authenticate_access(&session.access_token, now)
                .is_none()
        );
        // Its own case lifts it, and the session speaks again.
        assert!(
            store
                .clear_banned_for_case("dame", 42, now + 20)
                .expect("its case")
        );
        assert_eq!(store.banned("dame"), None);
        assert!(
            store
                .authenticate_access(&session.access_token, now)
                .is_some()
        );
    }

    #[test]
    fn the_hunt_duty_roster_lists_the_duty_holders_sorted() {
        let (_dir, store) = temp_store();
        let now = 3_000;
        for name in ["scribe", "dame", "knight"] {
            store.seed_account(name, now).expect("seed");
        }
        assert!(store.hunt_duty_roster().is_empty());
        store.set_hunt_duty("scribe", true, now).expect("duty");
        store.set_hunt_duty("knight", true, now).expect("duty");
        assert_eq!(store.hunt_duty_roster(), vec!["knight", "scribe"]);
        store
            .set_hunt_duty("knight", false, now)
            .expect("lift duty");
        assert_eq!(store.hunt_duty_roster(), vec!["scribe"]);
    }

    #[test]
    fn an_old_accounts_snapshot_loads_with_no_shop_no_marks() {
        // A snapshot written before shops, the Pulse, and
        // demotion existed: every new field is serde-default,
        // so the file loads unchanged and reads as absence.
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join(ACCOUNTS_FILE);
        let text = r#"{"accounts":[{"name":"dame","state":"active","password_hash":null,"backup_email":null,"device_pubkey":null,"created_at":5}]}"#;
        std::fs::write(&path, text).expect("write old snapshot");
        let store = load_accounts_store(Some(dir.path())).expect("load old snapshot");
        assert_eq!(store.shop("dame"), None);
        assert!(store.pulse_follows("dame").is_empty());
        assert_eq!(store.warning("dame"), None);
        assert_eq!(store.demotion("dame"), None);
        assert!(store.member_exists("dame"));
        assert!(!store.member_exists("nobody"));
    }

    // ---- LOG IN ONCE: devices + the family link (item (g)) ----

    const TEST2_PKCS8_B64: &str = "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgMe7XgcEniYF2JoKSWCuK1gbcwB2qM6t53aLwxbiyiDChRANCAATvp1NpweWhrJO/hOl3W2btSrLK7QVhFSvN/nYGnQIIgUDe4spCqxnz0l85G1FR6r0e/VSZNBA6UFwmGKm/t1Si";
    const TEST2_SPKI_B64: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE76dTacHloayTv4Tpd1tm7Uqyyu0FYRUrzf52Bp0CCIFA3uLKQqsZ89JfORtRUeq9Hv1UmTQQOlBcJhipv7dUog==";

    fn sign_with(pkcs8_b64: &str, message: &[u8]) -> String {
        let pkcs8 = STANDARD.decode(pkcs8_b64).expect("pkcs8");
        let rng = SystemRandom::new();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &pkcs8, &rng)
            .expect("keypair");
        let signature = pair.sign(&rng, message).expect("sign");
        URL_SAFE_NO_PAD.encode(signature.as_ref())
    }

    fn activate_named_key(
        store: &AccountsStore,
        name: &str,
        spki: &str,
        now: u64,
    ) -> IssuedSession {
        store.seed_account(name, now).expect("seed");
        let code = store.issue_code(name, now).expect("code");
        let ticket = store.begin_activation(name, &code, now).expect("ticket");
        store
            .complete_activation(
                &ticket,
                "a long and winding passphrase",
                &format!("{name}@example.com"),
                spki,
                None,
                now,
            )
            .expect("complete")
    }

    #[test]
    fn old_snapshot_loads_and_derives_its_activation_device() {
        let dir = tempfile::tempdir().expect("tempdir");
        // The bool-only, device-less shape every old record has.
        let text = r#"{"accounts":[{"name":"oldone","state":"active","password_hash":null,"backup_email":null,"device_pubkey":"MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==","family":true,"created_at":7}]}"#;
        std::fs::write(dir.path().join(ACCOUNTS_FILE), text).expect("write snapshot");
        let store = load_accounts_store(Some(dir.path())).expect("load");
        let devices = store.devices("oldone");
        assert_eq!(
            devices.len(),
            1,
            "the activation key presents as one live device"
        );
        assert_eq!(devices[0].key, TEST_SPKI_B64);
        assert_eq!(devices[0].added_by, "activation");
        assert!(!devices[0].revoked);
        assert!(
            store.is_family("oldone"),
            "the bool-only mark still reads family"
        );
        // Loading and reading wrote nothing back.
        let after =
            crate::state_seal::read_to_string(dir.path().join(ACCOUNTS_FILE)).expect("reread");
        assert_eq!(after, text, "a load must never rewrite accounts.json");
    }

    #[test]
    fn activation_materializes_the_first_device_and_binds_the_session() {
        let (_dir, store) = temp_store();
        let now = 5_000_000;
        let session = activate_named_key(&store, "dame", TEST_SPKI_B64, now);
        let devices = store.devices("dame");
        assert_eq!(devices.len(), 1);
        assert_eq!(session.device_id.as_deref(), Some(devices[0].id.as_str()));
        assert_eq!(devices[0].added_by, "activation");
    }

    #[test]
    fn a_second_devices_refresh_signs_with_its_own_key_only() {
        let (_dir, store) = temp_store();
        let now = 5_100_000;
        activate_named_key(&store, "dame", TEST_SPKI_B64, now);
        let first_id = store.devices("dame")[0].id.clone();
        let second = store
            .add_device(
                "dame",
                TEST2_SPKI_B64,
                DeviceClass::Tv,
                "Lounge TV",
                &first_id,
                now,
            )
            .expect("add device");
        assert_eq!(second.class, DeviceClass::Tv);
        let session = store
            .issue_device_session("dame", &second.id, now)
            .expect("session");
        // The first device's key does not refresh the second's session.
        let nonce = store
            .refresh_challenge(&session.refresh_token, now)
            .expect("challenge");
        let nonce_bytes = decode_b64_lenient(&nonce).expect("nonce bytes");
        let wrong = sign_with(TEST_PKCS8_B64, &nonce_bytes);
        assert!(matches!(
            store.refresh(&session.refresh_token, &nonce, &wrong, now),
            Err(AccountsError::Rejected)
        ));
        // Its own key does — and last_seen moves.
        let nonce = store
            .refresh_challenge(&session.refresh_token, now)
            .expect("challenge 2");
        let nonce_bytes = decode_b64_lenient(&nonce).expect("nonce bytes 2");
        let right = sign_with(TEST2_PKCS8_B64, &nonce_bytes);
        let rotated = store
            .refresh(&session.refresh_token, &nonce, &right, now + 10)
            .expect("refresh with own key");
        assert_eq!(rotated.device_id.as_deref(), Some(second.id.as_str()));
        let devices = store.devices("dame");
        let second_now = devices.iter().find(|d| d.id == second.id).expect("second");
        assert_eq!(second_now.last_seen_at, now + 10);
    }

    #[test]
    fn revocation_kills_the_devices_refresh_and_access() {
        let (_dir, store) = temp_store();
        let now = 5_200_000;
        activate_named_key(&store, "dame", TEST_SPKI_B64, now);
        let first_id = store.devices("dame")[0].id.clone();
        let second = store
            .add_device(
                "dame",
                TEST2_SPKI_B64,
                DeviceClass::Phone,
                "Phone",
                &first_id,
                now,
            )
            .expect("add device");
        let session = store
            .issue_device_session("dame", &second.id, now)
            .expect("session");
        assert!(
            store
                .authenticate_access(&session.access_token, now)
                .is_some()
        );
        store
            .revoke_device("dame", &second.id, "dame", now)
            .expect("revoke");
        assert!(
            store
                .authenticate_access(&session.access_token, now)
                .is_none()
        );
        assert!(matches!(
            store.refresh_challenge(&session.refresh_token, now),
            Err(AccountsError::Rejected)
        ));
        // Already revoked refuses in plain words.
        assert!(matches!(
            store.revoke_device("dame", &second.id, "dame", now),
            Err(AccountsError::Policy(_))
        ));
    }

    #[test]
    fn the_last_live_device_cannot_be_revoked() {
        let (_dir, store) = temp_store();
        let now = 5_300_000;
        activate_named_key(&store, "dame", TEST_SPKI_B64, now);
        let only = store.devices("dame")[0].id.clone();
        assert!(matches!(
            store.revoke_device("dame", &only, "dame", now),
            Err(AccountsError::Policy(_))
        ));
        assert!(!store.devices("dame")[0].revoked);
    }

    #[test]
    fn a_grant_signed_by_a_since_revoked_device_refuses() {
        let (_dir, store) = temp_store();
        let now = 5_400_000;
        activate_named_key(&store, "dame", TEST_SPKI_B64, now);
        let first_id = store.devices("dame")[0].id.clone();
        let second = store
            .add_device(
                "dame",
                TEST2_SPKI_B64,
                DeviceClass::Desktop,
                "Desk",
                &first_id,
                now,
            )
            .expect("add device");
        // While device two stands, its key is the session key and
        // a grant it signs verifies against it.
        let key = store
            .session_device_key("dame", Some(&second.id))
            .expect("live key");
        let signature = sign_with(
            TEST2_PKCS8_B64,
            &device_join_signed_bytes("join-1", TEST_SPKI_B64, "ABCD2345"),
        );
        assert!(verify_device_join_signature(
            &key,
            "join-1",
            TEST_SPKI_B64,
            "ABCD2345",
            &signature
        ));
        // Revoke the granter: the live key is gone, so the road
        // has nothing to verify a grant against — refusal.
        store
            .revoke_device("dame", &second.id, "dame", now)
            .expect("revoke granter");
        assert!(store.session_device_key("dame", Some(&second.id)).is_none());
        // And a signature from any other key never verified anyway.
        let other = sign_with(
            TEST_PKCS8_B64,
            &device_join_signed_bytes("join-1", TEST_SPKI_B64, "ABCD2345"),
        );
        assert!(!verify_device_join_signature(
            TEST2_SPKI_B64,
            "join-1",
            TEST_SPKI_B64,
            "ABCD2345",
            &other
        ));
    }

    #[test]
    fn year_of_unix_is_the_civil_year_all_year_round() {
        assert_eq!(year_of_unix(0), 1970);
        assert_eq!(year_of_unix(1_798_761_600), 2027, "2027-01-01 00:00 UTC");
        assert_eq!(year_of_unix(1_798_761_599), 2026, "2026-12-31 23:59:59 UTC");
        assert_eq!(year_of_unix(1_800_500_000), 2027, "2027-01-21");
        assert_eq!(year_of_unix(1_803_859_200), 2027, "2027-03-01");
        assert_eq!(year_of_unix(951_782_400), 2000, "2000-02-29");
        assert_eq!(year_of_unix(1_767_225_599), 2025, "2025-12-31 23:59:59");
    }

    #[test]
    fn age_bands_pick_the_kids_teens_or_grown_up_butterfly() {
        let (_dir, store) = temp_store();
        let now = 1_800_500_000; // 2027
        activate_named_key(&store, "knight", TEST_SPKI_B64, now);
        store
            .bring_in_child("knight", "little", 2019, true, now)
            .expect("bring in");
        store
            .bring_in_child("knight", "teen", 2012, true, now)
            .expect("bring in");
        let year = year_of_unix(now);
        assert_eq!(store.age_band("little", year), "kid");
        assert_eq!(store.age_band("teen", year), "teen");
        assert_eq!(store.age_band("knight", year), "adult");
        assert_eq!(store.age_band("nobody", year), "adult");
        assert_eq!(
            store.age_band("teen", 2012 + 18),
            "adult",
            "a teen grows up"
        );
        assert_eq!(store.age_band("teen", 2012 + 17), "teen");
    }

    #[test]
    fn bring_in_mints_a_kid_born_linked_and_an_invite_never_does() {
        let (_dir, store) = temp_store();
        let now = 1_800_500_000;
        activate_named_key(&store, "knight", TEST_SPKI_B64, now);
        // No attestation, no child: the attestation IS the assurance.
        assert!(matches!(
            store.bring_in_child("knight", "kid", 2019, false, now),
            Err(AccountsError::Policy(_))
        ));
        assert!(!store.member_exists("kid"));
        let issued = store
            .bring_in_child("knight", "kid", 2019, true, now)
            .expect("bring in");
        assert!(store.is_family("kid"));
        let view = store.family_view("knight").expect("parent view");
        assert_eq!(view.children.len(), 1);
        assert_eq!(view.children[0].child, "kid");
        assert_eq!(view.children[0].birth_year, 2019);
        assert_eq!(view.children[0].shop_parent, "knight");
        assert_eq!(view.children[0].linked_parents, vec!["knight".to_string()]);
        assert_eq!(store.backup_holder("kid").as_deref(), Some("knight"));
        // The child walks the door with their own code.
        let ticket = store
            .begin_activation("kid", &issued.code, now)
            .expect("kid ticket");
        store
            .complete_activation(
                &ticket,
                "a long and winding passphrase",
                "kid@example.com",
                TEST2_SPKI_B64,
                None,
                now,
            )
            .expect("kid activates");
        // An invite, by contrast, mints a grown account: no link.
        let invite = store.issue_invite("knight", "grown", now).expect("invite");
        let _ = invite;
        assert!(!store.is_family("grown"));
        assert!(
            store
                .family_view("grown")
                .expect("grown view")
                .own_link
                .is_none()
        );
    }

    #[test]
    fn second_parent_appends_third_refuses_unlink_is_own_only() {
        let (_dir, store) = temp_store();
        let now = 1_800_600_000;
        activate_named_key(&store, "dad", TEST_SPKI_B64, now);
        activate_named_key(&store, "mom", TEST_SPKI_B64, now);
        activate_named_key(&store, "third", TEST_SPKI_B64, now);
        store
            .bring_in_child("dad", "kid", 2020, true, now)
            .expect("bring in");
        // Already linked refuses.
        assert!(matches!(
            store.family_link_parent("dad", "kid", true, now),
            Err(AccountsError::Policy(_))
        ));
        store
            .family_link_parent("mom", "kid", true, now)
            .expect("second parent");
        // A third refuses: two households is the whole of it.
        assert!(matches!(
            store.family_link_parent("third", "kid", true, now),
            Err(AccountsError::Policy(_))
        ));
        // Unlink removes only the caller's own link.
        assert!(matches!(
            store.family_unlink("third", "kid", now),
            Err(AccountsError::Policy(_))
        ));
        store
            .family_unlink("mom", "kid", now)
            .expect("mom unlinks herself");
        let view = store.family_view("dad").expect("dad view");
        assert_eq!(view.children[0].linked_parents, vec!["dad".to_string()]);
        assert!(
            store
                .family_view("mom")
                .expect("mom view")
                .children
                .is_empty()
        );
        assert!(
            store.is_family("kid"),
            "the link and class stand on the remaining parent"
        );
    }

    #[test]
    fn graduation_takes_two_hands_and_clears_the_link_whole() {
        let (_dir, store) = temp_store();
        let now = 1_800_700_000;
        activate_named_key(&store, "dad", TEST_SPKI_B64, now);
        store
            .bring_in_child("dad", "kid", 2013, true, now)
            .expect("bring in");
        // The young member cannot accept what was never set.
        assert!(matches!(
            store.family_graduate_accept("kid", now),
            Err(AccountsError::Policy(_))
        ));
        // A stranger cannot set it.
        activate_named_key(&store, "stranger", TEST_SPKI_B64, now);
        assert!(matches!(
            store.family_graduate("stranger", "kid", now),
            Err(AccountsError::Policy(_))
        ));
        store
            .family_graduate("dad", "kid", now)
            .expect("parent sets");
        store
            .family_graduate_accept("kid", now)
            .expect("young member accepts");
        assert!(!store.is_family("kid"));
        let view = store.family_view("kid").expect("kid view");
        assert!(view.own_link.is_none(), "no oversight state remains");
        assert!(
            store
                .family_view("dad")
                .expect("dad view")
                .children
                .is_empty()
        );
    }

    #[test]
    fn a_link_only_kid_is_refused_at_a_bond_road() {
        let (_dir, store) = temp_store();
        let now = 1_800_800_000;
        activate_named_key(&store, "dad", TEST_SPKI_B64, now);
        activate_named_key(&store, "grown", TEST_SPKI_B64, now);
        store
            .bring_in_child("dad", "kid", 2018, true, now)
            .expect("bring in");
        // Lift the founder bool: the LINK alone must still gate.
        store.set_family("kid", false, now).expect("lift bool");
        assert!(store.is_family("kid"), "the link alone makes the class");
        assert!(matches!(
            store.bond_ask("grown", "kid", now),
            Err(AccountsError::Forbidden(_))
        ));
        assert!(matches!(
            store.bond_ask("kid", "grown", now),
            Err(AccountsError::Rejected) | Err(AccountsError::Forbidden(_))
        ));
    }
    #[test]
    fn an_expired_activation_code_no_longer_opens_the_door() {
        let (_dir, store) = temp_store();
        let now = 1_200_000;
        store.seed_account("dame", now).expect("seed");
        let code = store.issue_code("dame", now).expect("code");
        // One second before the 72-hour mark the code still redeems.
        let ticket = store
            .begin_activation("dame", &code, now + CODE_TTL_SECONDS - 1)
            .expect("the code lives until its expiry");
        drop(ticket);
        // A fresh code, taken past its expiry, is refused — and at
        // exactly the expiry instant too (validity is expires_at > now).
        let code = store.issue_code("dame", now).expect("second code");
        assert!(matches!(
            store.begin_activation("dame", &code, now + CODE_TTL_SECONDS),
            Err(AccountsError::Rejected)
        ));
        assert!(matches!(
            store.begin_activation("dame", &code, now + CODE_TTL_SECONDS + 1),
            Err(AccountsError::Rejected)
        ));
    }

    #[test]
    fn reissuing_a_code_retires_the_unconsumed_one() {
        let (_dir, store) = temp_store();
        let now = 1_300_000;
        store.seed_account("dame", now).expect("seed");
        let first = store.issue_code("dame", now).expect("first code");
        let second = store.issue_code("dame", now).expect("second code");
        assert_ne!(first, second);
        // The retired code is refused; its replacement redeems.
        assert!(matches!(
            store.begin_activation("dame", &first, now),
            Err(AccountsError::Rejected)
        ));
        assert!(store.begin_activation("dame", &second, now).is_ok());
    }

    #[test]
    fn an_expired_activation_ticket_cannot_complete() {
        let (_dir, store) = temp_store();
        let now = 1_400_000;
        store.seed_account("dame", now).expect("seed");
        let code = store.issue_code("dame", now).expect("code");
        let ticket = store.begin_activation("dame", &code, now).expect("ticket");
        // The ticket lives fifteen minutes; at its expiry instant
        // and beyond, completion is refused whole.
        assert!(matches!(
            store.complete_activation(
                &ticket,
                "a long and winding passphrase",
                "dame@example.com",
                TEST_SPKI_B64,
                None,
                now + TICKET_TTL_SECONDS,
            ),
            Err(AccountsError::Rejected)
        ));
        assert!(matches!(
            store.complete_activation(
                &ticket,
                "a long and winding passphrase",
                "dame@example.com",
                TEST_SPKI_B64,
                None,
                now + TICKET_TTL_SECONDS + 60,
            ),
            Err(AccountsError::Rejected)
        ));
        // And the account never activated: the code-as-password road
        // and a password login both stay shut.
        assert!(matches!(
            store.login("dame", "a long and winding passphrase", "local", now),
            Err(AccountsError::Rejected)
        ));
    }
}
