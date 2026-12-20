//! THE PAPERS — the member's document room (MEETINGS-AND-WORK.md
//! §4.2, slice W2): two drawers in one room.
//!
//! PRIVATE PAPERS: the member's own written documents, shared
//! only by a named grant to a named person for a named time.
//! Every grant stands listed where the owner can see it, every
//! grant is revocable, a grant ends when its time runs out, and
//! nothing leaves the house except by a grant the owner made.
//!
//! AGREEMENTS: plain-words contracts between two members,
//! signed with two device keys. Signing a paper = the member's
//! device key signs the SHA-256 hash of the exact document
//! text — the 32 raw bytes of the hash, no other bytes. The
//! signature, the hash, and the timestamp rest with the paper.
//! An agreement's words never change after it is made: change
//! one word and the hash changes, and the proof breaks.
//!
//! THE HONESTY LINE (§4.2): the cryptography here proves key,
//! text, and time — these two keys signed this exact text at
//! this time. Whether an agreement is legally enforceable is
//! counsel territory, and nothing in this module asserts it.
//!
//! Papers in W2 are TEXT papers: a title and written words.
//! Papers that carry files ride the Files machinery (item (f))
//! as a named later slice — no file machinery lives here.
//!
//! Storage follows the meetings/work idiom: the papers rest in
//! `papers.json` in the state dir (0600, tmp+rename through the
//! atomic private-file helper).

use crate::{
    accounts::{AccountsStore, verify_device_signature_base64},
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const PAPERS_FILE: &str = "papers.json";

/// The one plain sentence a family account is answered with on
/// every Papers road (MEETINGS-AND-WORK §5, KIDS-MODE §6:
/// business rooms are absent in the family version — KIDS-MODE
/// names no Papers sentence of its own, so §5's rule is carried
/// in the Work Board's parallel shape).
pub const FAMILY_WORDS: &str =
    "A family member cannot use the Papers. The family version has no Papers.";

pub const TITLE_MAX_CHARS: usize = 120;
/// A paper's words, at most 64 KiB of text.
pub const TEXT_MAX_BYTES: usize = 64 * 1024;
pub const GRANT_DAYS_MAX: u64 = 365;
const DAY_SECONDS: u64 = 24 * 60 * 60;

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// The raw 32 bytes a text hash names, from its hex spelling —
/// the exact bytes a device key signs for an agreement.
fn hash_bytes(text_hash: &str) -> Option<Vec<u8>> {
    if text_hash.len() != 64 {
        return None;
    }
    let mut bytes = Vec::with_capacity(32);
    let raw = text_hash.as_bytes();
    for index in 0..32 {
        let high = char::from(raw[index * 2]).to_digit(16)?;
        let low = char::from(raw[index * 2 + 1]).to_digit(16)?;
        bytes.push((high * 16 + low) as u8);
    }
    Some(bytes)
}

/// Which drawer a paper rests in.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PaperKind {
    Private,
    Agreement,
}

impl PaperKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            PaperKind::Private => "private",
            PaperKind::Agreement => "agreement",
        }
    }
}

/// One named grant on a private paper: this member may read
/// this paper until `expires_at`. A grant whose time has run
/// out reads as no grant at all.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PaperGrant {
    pub member: String,
    pub granted_at: u64,
    pub expires_at: u64,
}

impl PaperGrant {
    fn live(&self, now: u64) -> bool {
        now < self.expires_at
    }
}

/// One party's signature on an agreement. The pubkey the party
/// signed WITH rests in the record on purpose: verification of
/// a stored signature stands on this stored key forever, even
/// after that device is revoked or replaced — the Core checks
/// the key was live at signing time (see `PapersStore::sign`),
/// and the record keeps the proof self-contained from then on.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PaperSignature {
    pub signer: String,
    pub pubkey: String,
    pub signature: String,
    pub signed_at: u64,
}

/// One paper. `other` names an agreement's second party and is
/// null on a private paper. `text_hash` is the SHA-256 hex of
/// the exact text, computed when the paper is made and again
/// when a private paper's words change; an agreement's words
/// never change, so its hash never moves.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Paper {
    pub id: String,
    pub owner: String,
    /// The house this paper rests under, when it rests under
    /// one (W3, §4.5): the house's id. The paper's view carries
    /// the house's name beside it — the routes resolve the id
    /// against the houses store when they build the view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub house: Option<String>,
    pub kind: PaperKind,
    pub title: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<String>,
    #[serde(default)]
    pub grants: Vec<PaperGrant>,
    #[serde(default)]
    pub signatures: Vec<PaperSignature>,
    pub created_at: u64,
    pub text_hash: String,
}

impl Paper {
    /// The agreement's two parties: its maker and its other.
    pub fn is_party(&self, member: &str) -> bool {
        self.kind == PaperKind::Agreement
            && (self.owner == member || self.other.as_deref() == Some(member))
    }

    /// Whether this agreement stands signed: both parties'
    /// signatures stand on it. One signature per party is the
    /// store's rule, so two signatures is both parties.
    pub fn is_signed(&self) -> bool {
        self.kind == PaperKind::Agreement && self.signatures.len() >= 2
    }

    fn live_grant_for(&self, member: &str, now: u64) -> Option<&PaperGrant> {
        self.grants
            .iter()
            .find(|grant| grant.member == member && grant.live(now))
    }

    /// Whether `member` may read this paper at `now`: its
    /// owner, an agreement's two parties, or the holder of a
    /// live grant. Everyone else may not — and may not learn
    /// that the paper stands at all (the no-oracle shape).
    pub fn visible_to(&self, member: &str, now: u64) -> bool {
        self.owner == member || self.is_party(member) || self.live_grant_for(member, now).is_some()
    }
}

/// A paper as the roads show it, from one reader's seat. The
/// grant list stands only in the owner's view — every grant
/// listed where the owner can see it. A reader who holds a
/// grant sees that they hold one, and when it ends.
pub fn paper_json(paper: &Paper, reader: &str, now: u64) -> Value {
    let reader = normalize(reader);
    let grant = paper.live_grant_for(&reader, now);
    json!({
        "id": paper.id,
        "owner": paper.owner,
        "house": paper.house,
        "kind": paper.kind.as_str(),
        "title": paper.title,
        "text": paper.text,
        "other": paper.other,
        "grants": if paper.owner == reader {
            Value::Array(
                paper
                    .grants
                    .iter()
                    .map(|grant| json!({
                        "member": grant.member,
                        "granted_at": grant.granted_at,
                        "expires_at": grant.expires_at,
                    }))
                    .collect(),
            )
        } else {
            Value::Null
        },
        "granted": grant.is_some() && paper.owner != reader,
        "grant_expires_at": grant.map(|grant| grant.expires_at),
        "signatures": paper
            .signatures
            .iter()
            .map(|signature| json!({
                "signer": signature.signer,
                "pubkey": signature.pubkey,
                "signature": signature.signature,
                "signed_at": signature.signed_at,
            }))
            .collect::<Vec<_>>(),
        "signed": paper.is_signed(),
        "created_at": paper.created_at,
        "text_hash": paper.text_hash,
    })
}

/// The verify road's answer for one agreement: the stored hash,
/// whether the stored words still hash to it, and each stored
/// signature re-verified over that hash under its stored key.
#[derive(Debug)]
pub struct VerifyReport {
    pub text_hash: String,
    pub hash_matches: bool,
    pub signatures: Vec<SignatureCheck>,
}

#[derive(Debug)]
pub struct SignatureCheck {
    pub signer: String,
    pub signed_at: u64,
    pub verifies: bool,
}

pub fn verify_json(report: &VerifyReport) -> Value {
    json!({
        "text_hash": report.text_hash,
        "hash_matches": report.hash_matches,
        "signatures": report
            .signatures
            .iter()
            .map(|check| json!({
                "signer": check.signer,
                "signed_at": check.signed_at,
                "verifies": check.verifies,
            }))
            .collect::<Vec<_>>(),
    })
}

#[derive(Default, Deserialize, Serialize)]
struct PapersData {
    #[serde(default)]
    papers: Vec<Paper>,
}

/// File-backed store for the Papers: one snapshot file.
pub struct PapersStore {
    path: PathBuf,
    inner: Mutex<PapersData>,
}

fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

fn family_refusal(accounts: &AccountsStore, caller: &str) -> AppResult<()> {
    if accounts.is_family(caller) {
        return Err(FAMILY_WORDS.to_string());
    }
    Ok(())
}

fn check_title(title: &str) -> AppResult<String> {
    let title = title.trim().to_string();
    if title.is_empty() || title.chars().count() > TITLE_MAX_CHARS {
        return Err("A paper's title is 1 to 120 letters.".to_string());
    }
    Ok(title)
}

fn check_text(text: &str) -> AppResult<()> {
    if text.len() > TEXT_MAX_BYTES {
        return Err("A paper's words are at most 64 KiB.".to_string());
    }
    Ok(())
}

fn no_such_paper() -> String {
    "No such paper.".to_string()
}

/// The house gate for a housed paper (W3, §4.5): the caller
/// must be the named house's owner or a hand, and the answer
/// for anyone else is the no-oracle sentence — the same as a
/// house that does not stand. Returns the house's id.
fn check_house(
    accounts: &AccountsStore,
    houses: &crate::houses::HousesStore,
    caller: &str,
    house_id: &str,
) -> AppResult<String> {
    let caller = normalize(caller);
    family_refusal(accounts, &caller)?;
    let house = houses
        .house(house_id)?
        .filter(|house| crate::houses::is_house_hand_or_owner(house, &caller))
        .ok_or_else(|| "No such house.".to_string())?;
    Ok(house.id)
}

pub fn load_papers_store(base_dir: Option<&Path>) -> AppResult<PapersStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    PapersStore::load_from_path(dir.join(PAPERS_FILE))
}

impl PapersStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: PapersData = if path.exists() {
            let bytes = crate::state_seal::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the papers store: {error}"))?
        } else {
            PapersData::default()
        };
        Ok(Self {
            path,
            inner: Mutex::new(data),
        })
    }

    fn save(&self, data: &PapersData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the papers store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    fn paper_mut<'a>(data: &'a mut PapersData, id: &str) -> AppResult<&'a mut Paper> {
        data.papers
            .iter_mut()
            .find(|paper| paper.id == id)
            .ok_or_else(no_such_paper)
    }

    /// Make a private paper: the caller's own written document.
    /// It is shared with no one until the owner grants it.
    pub fn create_private(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        title: &str,
        text: &str,
        now: u64,
    ) -> AppResult<Paper> {
        self.create_private_inner(accounts, caller, None, title, text, now)
    }

    /// Make a private paper under a house's name (§4.5): only
    /// the house's owner and hands may rest a paper in its
    /// drawer — anyone else learns nothing (the no-oracle
    /// answer).
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn create_private_housed(
        &self,
        accounts: &AccountsStore,
        houses: &crate::houses::HousesStore,
        caller: &str,
        house_id: &str,
        title: &str,
        text: &str,
        now: u64,
    ) -> AppResult<Paper> {
        let house = check_house(accounts, houses, caller, house_id)?;
        self.create_private_inner(accounts, caller, Some(house), title, text, now)
    }

    fn create_private_inner(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        house: Option<String>,
        title: &str,
        text: &str,
        now: u64,
    ) -> AppResult<Paper> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let title = check_title(title)?;
        check_text(text)?;
        let paper = Paper {
            id: Uuid::new_v4().to_string(),
            owner: caller,
            house,
            kind: PaperKind::Private,
            title,
            text: text.to_string(),
            other: None,
            grants: Vec::new(),
            signatures: Vec::new(),
            created_at: now,
            text_hash: sha256_hex(text.as_bytes()),
        };
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Papers lock failed".to_string())?;
        data.papers.push(paper.clone());
        self.save(&data)?;
        Ok(paper)
    }

    /// Make an agreement between the caller and one other
    /// member. Its words are fixed from this moment: an
    /// agreement's text never changes after it is made.
    pub fn create_agreement(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        other: &str,
        title: &str,
        text: &str,
        now: u64,
    ) -> AppResult<Paper> {
        self.create_agreement_inner(accounts, caller, None, other, title, text, now)
    }

    /// Make an agreement under a house's name (§4.5): the
    /// caller must be the house's owner or a hand — anyone else
    /// learns nothing (the no-oracle answer).
    #[allow(clippy::too_many_arguments)]
    pub fn create_agreement_housed(
        &self,
        accounts: &AccountsStore,
        houses: &crate::houses::HousesStore,
        caller: &str,
        house_id: &str,
        other: &str,
        title: &str,
        text: &str,
        now: u64,
    ) -> AppResult<Paper> {
        let house = check_house(accounts, houses, caller, house_id)?;
        self.create_agreement_inner(accounts, caller, Some(house), other, title, text, now)
    }

    #[allow(clippy::too_many_arguments)]
    fn create_agreement_inner(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        house: Option<String>,
        other: &str,
        title: &str,
        text: &str,
        now: u64,
    ) -> AppResult<Paper> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let other = normalize(other);
        if other == caller {
            return Err("An agreement is between two different members.".to_string());
        }
        if !accounts.member_exists(&other) {
            return Err(format!("No member named '{other}' stands in this house."));
        }
        let title = check_title(title)?;
        check_text(text)?;
        let paper = Paper {
            id: Uuid::new_v4().to_string(),
            owner: caller,
            house,
            kind: PaperKind::Agreement,
            title,
            text: text.to_string(),
            other: Some(other),
            grants: Vec::new(),
            signatures: Vec::new(),
            created_at: now,
            text_hash: sha256_hex(text.as_bytes()),
        };
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Papers lock failed".to_string())?;
        data.papers.push(paper.clone());
        self.save(&data)?;
        Ok(paper)
    }

    /// Every paper the caller may read, newest first: their own
    /// papers, papers under a live grant to them (and no other
    /// papers of that owner), and agreements they are party to.
    pub fn list_for_caller(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        now: u64,
    ) -> AppResult<Vec<Paper>> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let data = self
            .inner
            .lock()
            .map_err(|_| "Papers lock failed".to_string())?;
        let mut papers: Vec<Paper> = data
            .papers
            .iter()
            .filter(|paper| paper.visible_to(&caller, now))
            .cloned()
            .collect();
        papers.reverse();
        Ok(papers)
    }

    /// One house's Papers drawer (W3, §4.5): the papers that
    /// rest under the house's name, read by its owner and hands
    /// only — anyone else gets the no-oracle house answer. A
    /// private paper in the drawer is the house's paper: its
    /// own people read it. An agreement in the drawer keeps
    /// W2's law whole: only its two parties read it, house or
    /// no house.
    pub fn list_for_house(
        &self,
        accounts: &AccountsStore,
        houses: &crate::houses::HousesStore,
        caller: &str,
        house_id: &str,
        now: u64,
    ) -> AppResult<Vec<Paper>> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let house = houses
            .house(house_id)?
            .filter(|house| crate::houses::is_house_member(house, &caller))
            .ok_or_else(|| "No such house.".to_string())?;
        let data = self
            .inner
            .lock()
            .map_err(|_| "Papers lock failed".to_string())?;
        let mut papers: Vec<Paper> = data
            .papers
            .iter()
            .filter(|paper| paper.house.as_deref() == Some(house.id.as_str()))
            .filter(|paper| match paper.kind {
                PaperKind::Private => true,
                PaperKind::Agreement => paper.is_party(&caller) || paper.visible_to(&caller, now),
            })
            .cloned()
            .collect();
        papers.reverse();
        Ok(papers)
    }

    /// One private paper in a house's drawer, read by the
    /// house's owner or a hand who is not the paper's owner
    /// (W3): the drawer's reading seat. Agreements never read
    /// this way — their two parties only, by W2's law. `None`
    /// is the no-oracle answer, as everywhere in this room.
    pub fn house_paper_for_member(
        &self,
        accounts: &AccountsStore,
        houses: &crate::houses::HousesStore,
        id: &str,
        caller: &str,
        now: u64,
    ) -> AppResult<Option<Paper>> {
        let _ = now;
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let data = self
            .inner
            .lock()
            .map_err(|_| "Papers lock failed".to_string())?;
        let Some(paper) = data.papers.iter().find(|paper| paper.id == id) else {
            return Ok(None);
        };
        if paper.kind != PaperKind::Private {
            return Ok(None);
        }
        let Some(house_id) = &paper.house else {
            return Ok(None);
        };
        let seated = match houses.house(house_id)? {
            Some(house) => crate::houses::is_house_member(&house, &caller),
            None => false,
        };
        Ok(if seated { Some(paper.clone()) } else { None })
    }

    /// One paper as the caller may know it: `None` when the
    /// paper does not stand OR the caller may not read it — the
    /// house's no-oracle shape, so the two are one answer.
    pub fn paper_for_caller(
        &self,
        accounts: &AccountsStore,
        id: &str,
        caller: &str,
        now: u64,
    ) -> AppResult<Option<Paper>> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let data = self
            .inner
            .lock()
            .map_err(|_| "Papers lock failed".to_string())?;
        Ok(data
            .papers
            .iter()
            .find(|paper| paper.id == id && paper.visible_to(&caller, now))
            .cloned())
    }

    /// Grant a private paper to one named member for a named
    /// number of days (1 to 365). Owner only. A new grant to a
    /// member who already holds one takes the old one's place.
    /// Agreements are read by their two parties by construction
    /// and cannot be granted.
    pub fn grant(
        &self,
        accounts: &AccountsStore,
        id: &str,
        caller: &str,
        member: &str,
        days: u64,
        now: u64,
    ) -> AppResult<Paper> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let member = normalize(member);
        if !accounts.member_exists(&member) {
            return Err(format!("No member named '{member}' stands in this house."));
        }
        if days == 0 || days > GRANT_DAYS_MAX {
            return Err("A grant is for 1 to 365 days.".to_string());
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Papers lock failed".to_string())?;
        let paper = Self::paper_mut(&mut data, id)?;
        if paper.owner != caller {
            return Err(no_such_paper());
        }
        if paper.kind != PaperKind::Private {
            return Err(
                "An agreement is read by its two people. It cannot be granted.".to_string(),
            );
        }
        paper.grants.retain(|grant| grant.member != member);
        paper.grants.push(PaperGrant {
            member,
            granted_at: now,
            expires_at: now.saturating_add(days.saturating_mul(DAY_SECONDS)),
        });
        let paper = paper.clone();
        self.save(&data)?;
        Ok(paper)
    }

    /// End one member's grant on a private paper now. Owner
    /// only; the grant ends in this save.
    pub fn revoke_grant(
        &self,
        accounts: &AccountsStore,
        id: &str,
        caller: &str,
        member: &str,
        now: u64,
    ) -> AppResult<Paper> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let member = normalize(member);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Papers lock failed".to_string())?;
        let paper = Self::paper_mut(&mut data, id)?;
        if paper.owner != caller {
            return Err(no_such_paper());
        }
        if paper.kind != PaperKind::Private {
            return Err(
                "An agreement is read by its two people. It cannot be granted.".to_string(),
            );
        }
        let held = paper
            .grants
            .iter()
            .any(|grant| grant.member == member && grant.live(now));
        if !held {
            return Err("That member holds no grant on this paper.".to_string());
        }
        paper.grants.retain(|grant| grant.member != member);
        let paper = paper.clone();
        self.save(&data)?;
        Ok(paper)
    }

    /// Change a private paper's words: owner only. The hash is
    /// computed again over the new words. An agreement's words
    /// cannot change — they were fixed when it was made, and
    /// any attempt is answered in plain words.
    pub fn edit(
        &self,
        accounts: &AccountsStore,
        id: &str,
        caller: &str,
        text: &str,
        now: u64,
    ) -> AppResult<Paper> {
        let _ = now;
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        check_text(text)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Papers lock failed".to_string())?;
        let paper = Self::paper_mut(&mut data, id)?;
        if paper.kind == PaperKind::Agreement {
            // A party is told plainly why the words stand; a
            // member who is not a party learns nothing.
            if paper.is_party(&caller) {
                return Err(
                    "An agreement's words cannot change. They were fixed when the agreement was made."
                        .to_string(),
                );
            }
            return Err(no_such_paper());
        }
        if paper.owner != caller {
            return Err(no_such_paper());
        }
        paper.text = text.to_string();
        paper.text_hash = sha256_hex(text.as_bytes());
        let paper = paper.clone();
        self.save(&data)?;
        Ok(paper)
    }

    /// Sign an agreement with one of the caller's device keys.
    /// The Core checks, in order: the caller is a party to this
    /// agreement; the named pubkey is one of the caller's LIVE
    /// registered device keys in the accounts store right now;
    /// and the signature verifies over the paper's text hash —
    /// the 32 raw bytes of the SHA-256 of the exact text —
    /// under that pubkey (ECDSA P-256 over SHA-256, DER
    /// signature, base64: the device-join grant's own formats
    /// and verification, reused). The stored record keeps the
    /// pubkey signed with, so the proof stands on its own
    /// forever, even after that device is revoked or replaced.
    /// One signature per party: a party who has signed is
    /// refused plainly if they sign again.
    pub fn sign(
        &self,
        accounts: &AccountsStore,
        id: &str,
        caller: &str,
        pubkey: &str,
        signature: &str,
        now: u64,
    ) -> AppResult<Paper> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let pubkey = pubkey.trim().to_string();
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Papers lock failed".to_string())?;
        let paper = Self::paper_mut(&mut data, id)?;
        if !paper.is_party(&caller) {
            return Err(no_such_paper());
        }
        if paper
            .signatures
            .iter()
            .any(|standing| standing.signer == caller)
        {
            return Err("You have already signed this paper.".to_string());
        }
        if !accounts
            .live_device_keys(&caller)
            .iter()
            .any(|key| key == &pubkey)
        {
            return Err("That key is not one of your live device keys.".to_string());
        }
        let Some(bytes) = hash_bytes(&paper.text_hash) else {
            return Err("This paper's hash does not read true.".to_string());
        };
        if !verify_device_signature_base64(&pubkey, &bytes, signature.trim()) {
            return Err("That signature does not read true.".to_string());
        }
        paper.signatures.push(PaperSignature {
            signer: caller,
            pubkey,
            signature: signature.trim().to_string(),
            signed_at: now,
        });
        let paper = paper.clone();
        self.save(&data)?;
        Ok(paper)
    }

    /// The verify answer for an agreement's two parties, and no
    /// one else (`None` is the no-oracle shape). Each stored
    /// signature is verified over the stored text hash under
    /// its STORED pubkey — never a key looked up in the
    /// accounts store — so the answer stays true after a
    /// signing device is revoked or replaced.
    pub fn verify(
        &self,
        accounts: &AccountsStore,
        id: &str,
        caller: &str,
        now: u64,
    ) -> AppResult<Option<VerifyReport>> {
        let _ = now;
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let data = self
            .inner
            .lock()
            .map_err(|_| "Papers lock failed".to_string())?;
        let Some(paper) = data.papers.iter().find(|paper| paper.id == id) else {
            return Ok(None);
        };
        if paper.kind != PaperKind::Agreement || !paper.is_party(&caller) {
            return Ok(None);
        }
        let hash_matches = sha256_hex(paper.text.as_bytes()) == paper.text_hash;
        let bytes = hash_bytes(&paper.text_hash).unwrap_or_default();
        let signatures = paper
            .signatures
            .iter()
            .map(|signature| SignatureCheck {
                signer: signature.signer.clone(),
                signed_at: signature.signed_at,
                verifies: verify_device_signature_base64(
                    &signature.pubkey,
                    &bytes,
                    &signature.signature,
                ),
            })
            .collect();
        Ok(Some(VerifyReport {
            text_hash: paper.text_hash.clone(),
            hash_matches,
            signatures,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use ring::{
        rand::SystemRandom,
        signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
    };
    use tempfile::tempdir;

    /// One real, freshly generated P-256 device key: its PKCS8
    /// (for signing in tests) and its SPKI (what the accounts
    /// store registers, the activation shape).
    struct LabKey {
        pkcs8_b64: String,
        spki_b64: String,
    }

    fn lab_key() -> LabKey {
        // The fixed 26-byte P-256 SPKI header (see accounts.rs).
        const SPKI_HEADER: [u8; 26] = [
            0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06,
            0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
        ];
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng)
            .expect("generate pkcs8");
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng)
            .expect("keypair");
        let mut spki = SPKI_HEADER.to_vec();
        spki.extend_from_slice(pair.public_key().as_ref());
        LabKey {
            pkcs8_b64: STANDARD.encode(pkcs8.as_ref()),
            spki_b64: STANDARD.encode(spki),
        }
    }

    fn sign_hash(key: &LabKey, text_hash: &str) -> String {
        let pkcs8 = STANDARD.decode(&key.pkcs8_b64).expect("pkcs8");
        let rng = SystemRandom::new();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &pkcs8, &rng)
            .expect("keypair");
        let bytes = hash_bytes(text_hash).expect("hash bytes");
        let signature = pair.sign(&rng, &bytes).expect("sign");
        STANDARD.encode(signature.as_ref())
    }

    fn accounts_with(names: &[&str]) -> (tempfile::TempDir, AccountsStore) {
        let dir = tempdir().expect("tempdir");
        let store = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        for name in names {
            store.seed_account(name, 100).expect("seed");
        }
        (dir, store)
    }

    /// Seed + activate one member riding one lab key, so the
    /// key stands as their live registered device key.
    fn activate_with(accounts: &AccountsStore, name: &str, key: &LabKey) {
        let code = accounts.issue_code(name, 100).expect("code");
        let ticket = accounts.begin_activation(name, &code, 100).expect("ticket");
        accounts
            .complete_activation(
                &ticket,
                "correct horse battery",
                &format!("{name}@example.com"),
                &key.spki_b64,
                None,
                100,
            )
            .expect("activate");
    }

    fn store() -> (tempfile::TempDir, PapersStore) {
        let dir = tempdir().expect("tempdir");
        let store = PapersStore::load_from_path(dir.path().join("papers.json")).expect("store");
        (dir, store)
    }

    #[test]
    fn private_paper_validation_and_hash() {
        let (_adir, accounts) = accounts_with(&["knight"]);
        let (_dir, store) = store();
        assert!(
            store
                .create_private(&accounts, "knight", "  ", "Words.", 100)
                .is_err()
        );
        assert!(
            store
                .create_private(&accounts, "knight", &"x".repeat(121), "Words.", 100)
                .is_err()
        );
        let big = "x".repeat(TEXT_MAX_BYTES + 1);
        assert!(
            store
                .create_private(&accounts, "knight", "Big", &big, 100)
                .is_err()
        );
        let paper = store
            .create_private(&accounts, "knight", "The deed", "The exact words.", 100)
            .expect("paper");
        assert_eq!(paper.kind, PaperKind::Private);
        assert_eq!(paper.other, None);
        assert_eq!(paper.text_hash, sha256_hex("The exact words.".as_bytes()));
        assert!(paper.signatures.is_empty());
        // A private paper's words may change under its owner,
        // and the hash follows the new words.
        let edited = store
            .edit(&accounts, &paper.id, "knight", "New exact words.", 110)
            .expect("edit");
        assert_eq!(edited.text, "New exact words.");
        assert_eq!(edited.text_hash, sha256_hex("New exact words.".as_bytes()));
        // No one else may edit it: the no-oracle answer.
        let error = store
            .edit(&accounts, &paper.id, "dame", "Other words.", 110)
            .unwrap_err();
        assert_eq!(error, "No such paper.");
    }

    #[test]
    fn grant_lifecycle_expiry_and_revoke() {
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_dir, store) = store();
        let paper = store
            .create_private(&accounts, "knight", "The deed", "Words.", 100)
            .expect("paper");
        // Ungranted: only the owner reads it.
        assert!(
            store
                .paper_for_caller(&accounts, &paper.id, "dame", 100)
                .expect("view")
                .is_none()
        );
        assert!(
            store
                .list_for_caller(&accounts, "dame", 100)
                .expect("list")
                .is_empty()
        );
        // The grant checks: a member who does not stand, a span
        // outside 1 to 365 days, and a non-owner granting.
        assert!(
            store
                .grant(&accounts, &paper.id, "knight", "nobody", 7, 100)
                .is_err()
        );
        assert!(
            store
                .grant(&accounts, &paper.id, "knight", "dame", 0, 100)
                .is_err()
        );
        assert!(
            store
                .grant(&accounts, &paper.id, "knight", "dame", 366, 100)
                .is_err()
        );
        let error = store
            .grant(&accounts, &paper.id, "dame", "sage", 7, 100)
            .unwrap_err();
        assert_eq!(error, "No such paper.");
        // A live grant: dame reads it, marked as granted in her
        // view; sage still reads nothing, and dame's list holds
        // this paper and no other paper of knight's.
        let granted = store
            .grant(&accounts, &paper.id, "knight", "dame", 7, 100)
            .expect("grant");
        assert_eq!(granted.grants.len(), 1);
        assert_eq!(granted.grants[0].expires_at, 100 + 7 * DAY_SECONDS);
        let view = store
            .paper_for_caller(&accounts, &paper.id, "dame", 200)
            .expect("view")
            .expect("granted view");
        let shown = paper_json(&view, "dame", 200);
        assert_eq!(shown["granted"], true);
        assert_eq!(
            shown["grants"],
            Value::Null,
            "the list is the owner's to see"
        );
        let owner_shown = paper_json(&view, "knight", 200);
        assert_eq!(owner_shown["grants"][0]["member"], "dame");
        let dame_list = store.list_for_caller(&accounts, "dame", 200).expect("list");
        assert_eq!(dame_list.len(), 1);
        assert!(
            store
                .paper_for_caller(&accounts, &paper.id, "sage", 200)
                .expect("view")
                .is_none()
        );
        // The grant's clock runs out: at its end it reads as no
        // grant at all.
        let end = 100 + 7 * DAY_SECONDS;
        assert!(
            store
                .paper_for_caller(&accounts, &paper.id, "dame", end)
                .expect("view")
                .is_none()
        );
        // A fresh grant, then the revoke: the grant ends now.
        store
            .grant(&accounts, &paper.id, "knight", "dame", 30, 300)
            .expect("grant again");
        assert!(
            store
                .paper_for_caller(&accounts, &paper.id, "dame", 400)
                .expect("view")
                .is_some()
        );
        let error = store
            .revoke_grant(&accounts, &paper.id, "knight", "sage", 400)
            .unwrap_err();
        assert!(error.contains("holds no grant"), "{error}");
        store
            .revoke_grant(&accounts, &paper.id, "knight", "dame", 400)
            .expect("revoke");
        assert!(
            store
                .paper_for_caller(&accounts, &paper.id, "dame", 400)
                .expect("view")
                .is_none()
        );
    }

    #[test]
    fn agreement_words_never_change_and_grants_refuse() {
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_dir, store) = store();
        // An agreement needs a second member who stands, and
        // who is not the maker.
        assert!(
            store
                .create_agreement(&accounts, "knight", "knight", "Terms", "Words.", 100)
                .is_err()
        );
        assert!(
            store
                .create_agreement(&accounts, "knight", "nobody", "Terms", "Words.", 100)
                .is_err()
        );
        let paper = store
            .create_agreement(
                &accounts,
                "knight",
                "dame",
                "Terms",
                "The exact terms.",
                100,
            )
            .expect("agreement");
        assert_eq!(paper.other.as_deref(), Some("dame"));
        assert!(!paper.is_signed());
        // Neither party may edit its words; the refusal is plain.
        for who in ["knight", "dame"] {
            let error = store
                .edit(&accounts, &paper.id, who, "Changed words.", 110)
                .unwrap_err();
            assert!(error.contains("cannot change"), "{who}: {error}");
        }
        // Granting an agreement refuses plainly: its two people
        // read it by construction.
        let error = store
            .grant(&accounts, &paper.id, "knight", "sage", 7, 110)
            .unwrap_err();
        assert!(error.contains("cannot be granted"), "{error}");
        // Both parties read it forever; a third member cannot.
        assert!(
            store
                .paper_for_caller(&accounts, &paper.id, "dame", 9_999_999)
                .expect("view")
                .is_some()
        );
        assert!(
            store
                .paper_for_caller(&accounts, &paper.id, "sage", 200)
                .expect("view")
                .is_none()
        );
    }

    #[test]
    fn sign_flow_with_real_keys_and_the_self_contained_proof() {
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let knight_key = lab_key();
        let dame_key = lab_key();
        let stranger_key = lab_key();
        activate_with(&accounts, "knight", &knight_key);
        activate_with(&accounts, "dame", &dame_key);
        let (_dir, store) = store();
        let text = "Knight lends Dame the cart until spring.";
        let paper = store
            .create_agreement(&accounts, "knight", "dame", "The cart", text, 100)
            .expect("agreement");
        let hash = paper.text_hash.clone();

        // A third member cannot sign: the no-oracle answer.
        let error = store
            .sign(
                &accounts,
                &paper.id,
                "sage",
                &stranger_key.spki_b64,
                &sign_hash(&stranger_key, &hash),
                110,
            )
            .unwrap_err();
        assert_eq!(error, "No such paper.");
        // A signature from a key that is not registered to the
        // caller refuses, even though the key is real.
        let error = store
            .sign(
                &accounts,
                &paper.id,
                "knight",
                &stranger_key.spki_b64,
                &sign_hash(&stranger_key, &hash),
                110,
            )
            .unwrap_err();
        assert!(
            error.contains("not one of your live device keys"),
            "{error}"
        );
        // The caller's own key, signing a different hash, refuses.
        let other_hash = sha256_hex("Different words.".as_bytes());
        let error = store
            .sign(
                &accounts,
                &paper.id,
                "knight",
                &knight_key.spki_b64,
                &sign_hash(&knight_key, &other_hash),
                110,
            )
            .unwrap_err();
        assert!(error.contains("does not read true"), "{error}");
        // Knight signs truly: the paper stands open, one signature.
        let signed = store
            .sign(
                &accounts,
                &paper.id,
                "knight",
                &knight_key.spki_b64,
                &sign_hash(&knight_key, &hash),
                120,
            )
            .expect("knight signs");
        assert_eq!(signed.signatures.len(), 1);
        assert_eq!(signed.signatures[0].signer, "knight");
        assert_eq!(signed.signatures[0].pubkey, knight_key.spki_b64);
        assert!(!signed.is_signed());
        // Signing twice refuses plainly.
        let error = store
            .sign(
                &accounts,
                &paper.id,
                "knight",
                &knight_key.spki_b64,
                &sign_hash(&knight_key, &hash),
                121,
            )
            .unwrap_err();
        assert!(error.contains("already signed"), "{error}");
        // Dame signs: the agreement stands signed.
        let signed = store
            .sign(
                &accounts,
                &paper.id,
                "dame",
                &dame_key.spki_b64,
                &sign_hash(&dame_key, &hash),
                130,
            )
            .expect("dame signs");
        assert!(signed.is_signed());

        // Verify: the hash matches the words, and both stored
        // signatures verify. A third member gets no answer.
        assert!(
            store
                .verify(&accounts, &paper.id, "sage", 200)
                .expect("verify")
                .is_none()
        );
        let report = store
            .verify(&accounts, &paper.id, "knight", 200)
            .expect("verify")
            .expect("report");
        assert_eq!(report.text_hash, hash);
        assert!(report.hash_matches);
        assert_eq!(report.signatures.len(), 2);
        assert!(report.signatures.iter().all(|check| check.verifies));

        // The self-contained property: knight adds a second
        // device and the signing device is revoked in the
        // accounts store. The stored signature still verifies —
        // it stands on its stored pubkey — while a NEW signature
        // from the revoked key is refused, because the key is no
        // longer live.
        let spare_key = lab_key();
        let first_id = accounts
            .devices("knight")
            .into_iter()
            .find(|device| device.key == knight_key.spki_b64)
            .expect("first device")
            .id;
        accounts
            .add_device(
                "knight",
                &spare_key.spki_b64,
                crate::accounts::DeviceClass::Desktop,
                "Desk",
                &first_id,
                200,
            )
            .expect("add spare");
        accounts
            .revoke_device("knight", &first_id, "knight", 210)
            .expect("revoke signer");
        let report = store
            .verify(&accounts, &paper.id, "dame", 220)
            .expect("verify")
            .expect("report after revoke");
        assert!(report.hash_matches);
        assert!(
            report.signatures.iter().all(|check| check.verifies),
            "a stored signature verifies under its stored key after revocation"
        );
        let second = store
            .create_agreement(&accounts, "knight", "dame", "The boat", "Other terms.", 230)
            .expect("second agreement");
        let error = store
            .sign(
                &accounts,
                &second.id,
                "knight",
                &knight_key.spki_b64,
                &sign_hash(&knight_key, &second.text_hash),
                240,
            )
            .unwrap_err();
        assert!(
            error.contains("not one of your live device keys"),
            "{error}"
        );
    }

    #[test]
    fn family_accounts_are_refused_everywhere() {
        let (_adir, accounts) = accounts_with(&["knight", "kid"]);
        accounts.set_family("kid", true, 100).expect("mark family");
        let (_dir, store) = store();
        let error = store
            .create_private(&accounts, "kid", "Mine", "Words.", 100)
            .unwrap_err();
        assert_eq!(error, FAMILY_WORDS);
        let error = store
            .create_agreement(&accounts, "kid", "knight", "Terms", "Words.", 100)
            .unwrap_err();
        assert_eq!(error, FAMILY_WORDS);
        let paper = store
            .create_private(&accounts, "knight", "The deed", "Words.", 100)
            .expect("paper");
        let error = store.list_for_caller(&accounts, "kid", 100).unwrap_err();
        assert_eq!(error, FAMILY_WORDS);
        let error = store
            .paper_for_caller(&accounts, &paper.id, "kid", 100)
            .unwrap_err();
        assert_eq!(error, FAMILY_WORDS);
        let error = store
            .grant(&accounts, &paper.id, "kid", "knight", 7, 100)
            .unwrap_err();
        assert_eq!(error, FAMILY_WORDS);
    }

    #[test]
    fn papers_rest_at_0600_and_survive_reload() {
        let (_adir, accounts) = accounts_with(&["knight", "dame"]);
        let (dir, store) = store();
        store
            .create_agreement(&accounts, "knight", "dame", "Terms", "Words.", 100)
            .expect("agreement");
        let reloaded = PapersStore::load_from_path(dir.path().join("papers.json")).expect("reload");
        let list = reloaded
            .list_for_caller(&accounts, "dame", 200)
            .expect("list");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].title, "Terms");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join("papers.json"))
                .expect("papers file")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    // -----------------------------------------------------------------
    // Lane B second pass (2026-12-03): multi-holder grants, revoke /
    // re-grant, expiry renewal, and the house seat vs the direct
    // grant. Lab accounts only.
    // -----------------------------------------------------------------

    #[test]
    fn three_holders_read_at_once_and_revoke_is_per_member() {
        // (a) three holders on one paper all read it at once, each
        // sees only their own paper in their list, and revoking one
        // holder ends that holder's read alone.
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage", "rook"]);
        let (_dir, store) = store();
        let paper = store
            .create_private(&accounts, "knight", "The deed", "Words.", 100)
            .expect("paper");
        for member in ["dame", "sage", "rook"] {
            store
                .grant(&accounts, &paper.id, "knight", member, 7, 100)
                .expect("grant");
        }
        let granted = store
            .paper_for_caller(&accounts, &paper.id, "knight", 200)
            .expect("owner view")
            .expect("owner reads");
        assert_eq!(granted.grants.len(), 3, "all three grants stand");
        for member in ["dame", "sage", "rook"] {
            assert!(
                store
                    .paper_for_caller(&accounts, &paper.id, member, 200)
                    .expect("view")
                    .is_some(),
                "{member} reads under their grant"
            );
            assert_eq!(
                store
                    .list_for_caller(&accounts, member, 200)
                    .expect("list")
                    .len(),
                1,
                "{member}'s list holds this paper and no other"
            );
        }
        store
            .revoke_grant(&accounts, &paper.id, "knight", "sage", 300)
            .expect("revoke sage");
        assert!(
            store
                .paper_for_caller(&accounts, &paper.id, "sage", 300)
                .expect("view")
                .is_none()
        );
        for member in ["dame", "rook"] {
            assert!(
                store
                    .paper_for_caller(&accounts, &paper.id, member, 300)
                    .expect("view")
                    .is_some(),
                "{member} still reads after sage's revoke"
            );
        }
    }

    #[test]
    fn revoke_then_regrant_same_and_other_member() {
        // (c) revoke → re-grant to a DIFFERENT member moves the
        // access whole; revoke → re-grant to the SAME member
        // restores it.
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_dir, store) = store();
        let paper = store
            .create_private(&accounts, "knight", "The deed", "Words.", 100)
            .expect("paper");
        store
            .grant(&accounts, &paper.id, "knight", "dame", 7, 100)
            .expect("grant dame");
        store
            .revoke_grant(&accounts, &paper.id, "knight", "dame", 200)
            .expect("revoke dame");
        store
            .grant(&accounts, &paper.id, "knight", "sage", 7, 200)
            .expect("grant sage");
        assert!(
            store
                .paper_for_caller(&accounts, &paper.id, "dame", 300)
                .expect("view")
                .is_none(),
            "the revoked member stays locked out"
        );
        assert!(
            store
                .paper_for_caller(&accounts, &paper.id, "sage", 300)
                .expect("view")
                .is_some(),
            "the new holder reads"
        );
        store
            .revoke_grant(&accounts, &paper.id, "knight", "sage", 300)
            .expect("revoke sage");
        store
            .grant(&accounts, &paper.id, "knight", "dame", 7, 300)
            .expect("re-grant dame");
        assert!(
            store
                .paper_for_caller(&accounts, &paper.id, "dame", 400)
                .expect("view")
                .is_some(),
            "the re-grant restores the same member's read"
        );
    }

    #[test]
    fn expired_grant_renews_and_an_expired_grant_cannot_be_revoked() {
        // (d) after expiry the holder reads nothing; a fresh grant
        // after expiry (renewal) restores the read; and revoking a
        // grant whose time already ran out is refused in words —
        // there is no live grant to end.
        let (_adir, accounts) = accounts_with(&["knight", "dame"]);
        let (_dir, store) = store();
        let paper = store
            .create_private(&accounts, "knight", "The deed", "Words.", 100)
            .expect("paper");
        store
            .grant(&accounts, &paper.id, "knight", "dame", 1, 100)
            .expect("grant");
        let end = 100 + DAY_SECONDS;
        assert!(
            store
                .paper_for_caller(&accounts, &paper.id, "dame", end)
                .expect("view")
                .is_none(),
            "expired reads as no grant"
        );
        let error = store
            .revoke_grant(&accounts, &paper.id, "knight", "dame", end)
            .unwrap_err();
        assert!(error.contains("holds no grant"), "{error}");
        store
            .grant(&accounts, &paper.id, "knight", "dame", 7, end)
            .expect("renewal after expiry");
        assert!(
            store
                .paper_for_caller(&accounts, &paper.id, "dame", end + 100)
                .expect("view")
                .is_some(),
            "the renewal restores the read"
        );
    }

    #[test]
    fn house_seat_wins_over_the_direct_grant() {
        // (g) a private paper resting under a house is read by the
        // house's own people through the drawer, grant or no grant;
        // a direct grant neither adds a non-member nor does its
        // revoke lock a house member out. An agreement in the same
        // drawer keeps its two-party law whole.
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_dir, store) = store();
        let (_hdir, houses) = {
            let dir = tempdir().expect("tempdir");
            let houses = crate::houses::HousesStore::load_from_path(dir.path().join("houses.json"))
                .expect("houses");
            (dir, houses)
        };
        let house = houses
            .create_house(&accounts, "knight", "Lab House", 100)
            .expect("house");
        houses
            .set_hand(&accounts, &house.id, "knight", "dame", "add", 100)
            .expect("dame is a hand");
        let paper = store
            .create_private_housed(
                &accounts,
                &houses,
                "knight",
                &house.id,
                "House deed",
                "Words.",
                100,
            )
            .expect("housed paper");
        // No direct grant stands, yet the hand reads it through
        // the drawer — and a non-member reads nothing either way.
        assert!(
            store
                .house_paper_for_member(&accounts, &houses, &paper.id, "dame", 200)
                .expect("drawer read")
                .is_some(),
            "the house seat reads without a direct grant"
        );
        assert_eq!(
            store
                .list_for_house(&accounts, &houses, "dame", &house.id, 200)
                .expect("drawer list")
                .len(),
            1
        );
        assert!(
            store
                .house_paper_for_member(&accounts, &houses, &paper.id, "sage", 200)
                .expect("drawer read")
                .is_none(),
            "no seat, no read"
        );
        assert!(
            store
                .list_for_house(&accounts, &houses, "sage", &house.id, 200)
                .is_err(),
            "the drawer itself is no-oracle to a non-member"
        );
        // Grant + revoke a direct grant to the hand: the drawer
        // read stands through both — the house seat wins.
        store
            .grant(&accounts, &paper.id, "knight", "dame", 7, 200)
            .expect("direct grant");
        store
            .revoke_grant(&accounts, &paper.id, "knight", "dame", 300)
            .expect("revoke direct grant");
        assert!(
            store
                .house_paper_for_member(&accounts, &houses, &paper.id, "dame", 300)
                .expect("drawer read")
                .is_some(),
            "revoking the direct grant does not lock out the house seat"
        );
        // An agreement in the drawer: the hand who is not a party
        // reads nothing through the drawer.
        let agreement = store
            .create_agreement_housed(
                &accounts,
                &houses,
                "knight",
                &house.id,
                "sage",
                "The pact",
                "Fixed words.",
                100,
            )
            .expect("housed agreement");
        assert!(
            store
                .house_paper_for_member(&accounts, &houses, &agreement.id, "dame", 200)
                .expect("drawer read")
                .is_none(),
            "agreements never read through the drawer seat"
        );
        let drawer = store
            .list_for_house(&accounts, &houses, "dame", &house.id, 200)
            .expect("drawer list");
        assert!(
            drawer.iter().all(|p| p.id != agreement.id),
            "the agreement stays out of the non-party's drawer list"
        );
    }
}
