//! THE WORK BOARD — work offered, work needed (MEETINGS-AND-WORK.md
//! §4.1, slice W1): members post work they need done, work they can
//! do, and shifts. Prices are free-form words the poster writes, or
//! empty for a gift or a talk first — sellers price freely and no
//! format is imposed. No money moves here: the Rail and the Bank
//! are unlit, and the two-key close below is the witness.
//!
//! §4.1.1 IS THE SPINE: paid work mints NO Standing, ever. A job
//! closed by both parties mints a WORK RECORD — a permanent record
//! of an act (who, what, when, both keys), shown as a list of acts,
//! never a number, never a score, never a ranking. The record
//! shape carries no standing field, and a test pins that. This
//! module does not touch any Standing machinery; there is none in
//! its imports and none in its files.
//!
//! Storage follows the meetings/table idiom: the posts rest in
//! `work.json` in the state dir (0600, tmp+rename through the
//! atomic private-file helper), and the records rest in an
//! append-only `work-records.jsonl` beside it, each record
//! carrying the hash of the previous line (a prev-hash chain).
//! The chain helper below is shaped for reuse: Benevolence's
//! ledger (B1) can carry its own payloads over the same
//! `chain_hash` / `verify_chain` pair.

use crate::{
    accounts::AccountsStore,
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const WORK_FILE: &str = "work.json";
pub const WORK_RECORDS_FILE: &str = "work-records.jsonl";

/// The prev-hash the first record in a chain carries.
pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// The one plain sentence a family account is answered with on
/// every Work Board road (MEETINGS-AND-WORK §5, KIDS-MODE §6:
/// business rooms are absent in the family version).
pub const FAMILY_WORDS: &str =
    "A family member cannot use the Work Board. The family version has no Work Board.";

pub const TITLE_MAX_CHARS: usize = 80;
pub const BODY_MAX_CHARS: usize = 2000;
pub const PRICE_MAX_CHARS: usize = 80;
pub const PLACE_MAX_CHARS: usize = 120;
pub const RECEIPT_MAX_CHARS: usize = 200;

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// One link of a prev-hash chain: the hash of a payload standing
/// on the hash before it. Shaped for reuse — B1's ledger can
/// chain its own payload strings with this same pair.
pub fn chain_hash(prev_hash: &str, payload: &str) -> String {
    sha256_hex(format!("{prev_hash}\n{payload}").as_bytes())
}

/// Verify a whole chain: each entry is (prev_hash, payload, hash)
/// in order; the first prev_hash must be the genesis hash, every
/// later prev_hash must be the hash before it, and every hash
/// must recompute from its prev_hash and payload.
pub fn verify_chain(entries: &[(String, String, String)]) -> bool {
    let mut expected_prev = GENESIS_HASH.to_string();
    for (prev_hash, payload, hash) in entries {
        if prev_hash != &expected_prev {
            return false;
        }
        if &chain_hash(prev_hash, payload) != hash {
            return false;
        }
        expected_prev = hash.clone();
    }
    true
}

/// The kind of a work post: work a member needs done, work a
/// member can do, or a shift.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkKind {
    Need,
    Skill,
    Shift,
}

impl WorkKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            WorkKind::Need => "need",
            WorkKind::Skill => "skill",
            WorkKind::Shift => "shift",
        }
    }

    pub fn parse(raw: &str) -> Option<WorkKind> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "need" => Some(WorkKind::Need),
            "skill" => Some(WorkKind::Skill),
            "shift" => Some(WorkKind::Shift),
            _ => None,
        }
    }
}

/// Where a post stands.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkState {
    Open,
    Taken,
    Closed,
    Withdrawn,
}

impl WorkState {
    pub fn as_str(&self) -> &'static str {
        match self {
            WorkState::Open => "open",
            WorkState::Taken => "taken",
            WorkState::Closed => "closed",
            WorkState::Withdrawn => "withdrawn",
        }
    }
}

/// One post on the Board. `close_pending_receipt` is the receipt
/// words the first closing party attached, kept until the second
/// party completes the close; it is internal keeping and never
/// part of the post's view (`post_json` builds the view by hand).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct WorkPost {
    pub id: String,
    pub author: String,
    /// The house this post stands under, when it stands under
    /// one (W3, §4.5): the house's id. The post's view carries
    /// the house's name beside it — the routes resolve the id
    /// against the houses store when they build the view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub house: Option<String>,
    pub kind: WorkKind,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub price: String,
    #[serde(default)]
    pub where_: String,
    #[serde(default)]
    pub when_text: String,
    pub state: WorkState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_pending_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_pending_receipt: Option<String>,
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<u64>,
}

/// A Work Post as the roads show it: exactly the post's own
/// fields, in plain words.
pub fn post_json(post: &WorkPost) -> Value {
    json!({
        "id": post.id,
        "author": post.author,
        "house": post.house,
        "kind": post.kind.as_str(),
        "title": post.title,
        "body": post.body,
        "price": post.price,
        "where": post.where_,
        "when_text": post.when_text,
        "state": post.state.as_str(),
        "taken_by": post.taken_by,
        "close_pending_by": post.close_pending_by,
        "created_at": post.created_at,
        "closed_at": post.closed_at,
    })
}

/// One Work Record (§4.1.1): a permanent record of one act of
/// work, witnessed closed by both parties. `poster` is the post's
/// author; `worker` is the one who did the work, derived from the
/// post's kind at close (see `WorkStore::close`). `receipt_ref`
/// is words the closing parties may attach — it is hashed into
/// the record and never interpreted; no money moves here. There
/// is NO standing field in this shape, by law, and a test pins it.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct WorkRecord {
    pub id: String,
    pub post_id: String,
    /// The house the closed post stood under, when it stood
    /// under one (W3, §4.5): the act was the house's act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub house: Option<String>,
    pub poster: String,
    pub worker: String,
    pub title: String,
    #[serde(default)]
    pub price: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt_ref: Option<String>,
    pub closed_at: u64,
    pub prev_hash: String,
    pub hash: String,
}

/// The record as the roads show it — the same fields that rest in
/// the chain, so a reader can verify the chain from the answer.
pub fn record_json(record: &WorkRecord) -> Value {
    json!({
        "id": record.id,
        "post_id": record.post_id,
        "house": record.house,
        "poster": record.poster,
        "worker": record.worker,
        "title": record.title,
        "price": record.price,
        "receipt_ref": record.receipt_ref,
        "closed_at": record.closed_at,
        "prev_hash": record.prev_hash,
        "hash": record.hash,
    })
}

/// The fixed-order payload a record's hash stands on: every field
/// of the record except the hash itself.
#[derive(Serialize)]
struct RecordPayload<'a> {
    id: &'a str,
    post_id: &'a str,
    // A record written before houses carries no house field in
    // its payload, so its hash still recomputes exactly as it
    // did when the chain link was made.
    #[serde(skip_serializing_if = "Option::is_none")]
    house: Option<&'a str>,
    poster: &'a str,
    worker: &'a str,
    title: &'a str,
    price: &'a str,
    receipt_ref: Option<&'a str>,
    closed_at: u64,
    prev_hash: &'a str,
}

fn record_payload(record: &WorkRecord) -> String {
    let payload = RecordPayload {
        id: &record.id,
        post_id: &record.post_id,
        house: record.house.as_deref(),
        poster: &record.poster,
        worker: &record.worker,
        title: &record.title,
        price: &record.price,
        receipt_ref: record.receipt_ref.as_deref(),
        closed_at: record.closed_at,
        prev_hash: &record.prev_hash,
    };
    serde_json::to_string(&payload).unwrap_or_default()
}

/// Verify the Work Records chain as it stands.
pub fn verify_records(records: &[WorkRecord]) -> bool {
    let entries: Vec<(String, String, String)> = records
        .iter()
        .map(|record| {
            (
                record.prev_hash.clone(),
                record_payload(record),
                record.hash.clone(),
            )
        })
        .collect();
    verify_chain(&entries)
}

#[derive(Default, Deserialize, Serialize)]
struct WorkData {
    #[serde(default)]
    posts: Vec<WorkPost>,
}

struct WorkInner {
    data: WorkData,
    records: Vec<WorkRecord>,
}

/// The outcome of a close call: the post as it now stands, and
/// the Work Record when this call completed the close.
#[derive(Debug)]
pub struct CloseOutcome {
    pub post: WorkPost,
    pub record: Option<WorkRecord>,
}

/// File-backed store for the Work Board: posts in one snapshot
/// file, records in the append-only chain beside it.
pub struct WorkStore {
    posts_path: PathBuf,
    records_path: PathBuf,
    inner: Mutex<WorkInner>,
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

/// Whether `caller` may see `post`: open posts stand open to every
/// member; taken, closed, and withdrawn posts stand open only to
/// their two parties (the author and the one who took it).
pub fn post_visible(post: &WorkPost, caller: &str) -> bool {
    let caller = normalize(caller);
    match post.state {
        WorkState::Open => true,
        WorkState::Taken | WorkState::Closed | WorkState::Withdrawn => {
            post.author == caller || post.taken_by.as_deref() == Some(caller.as_str())
        }
    }
}

pub fn load_work_store(base_dir: Option<&Path>) -> AppResult<WorkStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    WorkStore::load_from_paths(dir.join(WORK_FILE), dir.join(WORK_RECORDS_FILE))
}

impl WorkStore {
    pub fn load_from_paths(posts_path: PathBuf, records_path: PathBuf) -> AppResult<Self> {
        let data: WorkData = if posts_path.exists() {
            let bytes = crate::state_seal::read(&posts_path)
                .map_err(|error| format!("Could not read {}: {error}", posts_path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the work store: {error}"))?
        } else {
            WorkData::default()
        };
        let mut records: Vec<WorkRecord> = Vec::new();
        if records_path.exists() {
            let text = crate::state_seal::read_to_string(&records_path)
                .map_err(|error| format!("Could not read {}: {error}", records_path.display()))?;
            for (index, line) in text.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let record: WorkRecord = serde_json::from_str(line).map_err(|error| {
                    format!(
                        "Could not parse work record {} in {}: {error}",
                        index + 1,
                        records_path.display()
                    )
                })?;
                records.push(record);
            }
        }
        Ok(Self {
            posts_path,
            records_path,
            inner: Mutex::new(WorkInner { data, records }),
        })
    }

    fn save_posts(&self, data: &WorkData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the work store: {error}"))?;
        write_private_file_atomic(&self.posts_path, format!("{text}\n"))
    }

    /// Append one record line to the chain file (0600, synced
    /// before the post's close is saved, so a record never stands
    /// behind a post that does not know it closed).
    fn append_record(&self, record: &WorkRecord) -> AppResult<()> {
        let line = serde_json::to_string(record)
            .map_err(|error| format!("Could not serialize a work record: {error}"))?;
        let parent = self
            .records_path
            .parent()
            .ok_or_else(|| "Invalid work records path".to_string())?;
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
        let mut options = std::fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&self.records_path)
            .map_err(|error| format!("Could not open {}: {error}", self.records_path.display()))?;
        file.write_all(format!("{line}\n").as_bytes())
            .map_err(|error| format!("Could not write {}: {error}", self.records_path.display()))?;
        file.sync_all()
            .map_err(|error| format!("Could not sync {}: {error}", self.records_path.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(
                &self.records_path,
                std::fs::Permissions::from_mode(0o600),
            );
        }
        Ok(())
    }

    /// Post work to the Board. The price is the poster's own
    /// words, free-form, and may be empty (a gift, or a talk
    /// first). A family account cannot post (§5).
    #[allow(clippy::too_many_arguments)]
    pub fn create_post(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        kind_raw: &str,
        title: &str,
        body: &str,
        price: &str,
        where_: &str,
        when_text: &str,
        now: u64,
    ) -> AppResult<WorkPost> {
        self.create_post_inner(
            accounts, caller, kind_raw, title, body, price, where_, when_text, None, now,
        )
    }

    /// Post work under a house's name (§4.5): only the house's
    /// owner and hands may post under it — anyone else learns
    /// nothing (the no-oracle answer, the same as a house that
    /// does not stand).
    #[allow(clippy::too_many_arguments)]
    pub fn create_post_housed(
        &self,
        accounts: &AccountsStore,
        houses: &crate::houses::HousesStore,
        caller: &str,
        house_id: &str,
        kind_raw: &str,
        title: &str,
        body: &str,
        price: &str,
        where_: &str,
        when_text: &str,
        now: u64,
    ) -> AppResult<WorkPost> {
        let caller_now = normalize(caller);
        family_refusal(accounts, &caller_now)?;
        let house = houses
            .house(house_id)?
            .filter(|house| crate::houses::is_house_hand_or_owner(house, &caller_now))
            .ok_or_else(|| "No such house.".to_string())?;
        self.create_post_inner(
            accounts,
            caller,
            kind_raw,
            title,
            body,
            price,
            where_,
            when_text,
            Some(house.id),
            now,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn create_post_inner(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        kind_raw: &str,
        title: &str,
        body: &str,
        price: &str,
        where_: &str,
        when_text: &str,
        house: Option<String>,
        now: u64,
    ) -> AppResult<WorkPost> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let kind = WorkKind::parse(kind_raw)
            .ok_or_else(|| "A work post is a need, a skill, or a shift.".to_string())?;
        let title = title.trim().to_string();
        if title.is_empty() || title.chars().count() > TITLE_MAX_CHARS {
            return Err("A work post's title is 1 to 80 letters.".to_string());
        }
        let body = body.trim().to_string();
        if body.chars().count() > BODY_MAX_CHARS {
            return Err("A work post's words are at most 2000 letters.".to_string());
        }
        let price = price.trim().to_string();
        if price.chars().count() > PRICE_MAX_CHARS {
            return Err("A price is at most 80 letters.".to_string());
        }
        let where_ = where_.trim().to_string();
        if where_.chars().count() > PLACE_MAX_CHARS {
            return Err("The place is at most 120 letters.".to_string());
        }
        let when_text = when_text.trim().to_string();
        if when_text.chars().count() > PLACE_MAX_CHARS {
            return Err("The time is at most 120 letters.".to_string());
        }
        let post = WorkPost {
            id: Uuid::new_v4().to_string(),
            author: caller,
            house,
            kind,
            title,
            body,
            price,
            where_,
            when_text,
            state: WorkState::Open,
            taken_by: None,
            close_pending_by: None,
            close_pending_receipt: None,
            created_at: now,
            closed_at: None,
        };
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Work lock failed".to_string())?;
        inner.data.posts.push(post.clone());
        self.save_posts(&inner.data)?;
        Ok(post)
    }

    /// Every post the caller may see, newest first: open posts
    /// for all, and the caller's own taken, closed, and withdrawn
    /// posts where they are a party. `kind` narrows the list when
    /// it names a kind; a word that names no kind refuses plainly.
    pub fn list_visible(&self, caller: &str, kind_raw: Option<&str>) -> AppResult<Vec<WorkPost>> {
        let kind = match kind_raw {
            None => None,
            Some(raw) => Some(
                WorkKind::parse(raw)
                    .ok_or_else(|| "A work post is a need, a skill, or a shift.".to_string())?,
            ),
        };
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Work lock failed".to_string())?;
        let mut posts: Vec<WorkPost> = inner
            .data
            .posts
            .iter()
            .filter(|post| post_visible(post, caller))
            .filter(|post| kind.is_none() || Some(post.kind) == kind)
            .cloned()
            .collect();
        posts.reverse();
        Ok(posts)
    }

    /// One post as the caller may know it: `None` when the post
    /// does not stand OR the caller may not see it — the house's
    /// no-oracle shape, so the two are one answer.
    pub fn post_for_caller(&self, id: &str, caller: &str) -> AppResult<Option<WorkPost>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Work lock failed".to_string())?;
        Ok(inner
            .data
            .posts
            .iter()
            .find(|post| post.id == id && post_visible(post, caller))
            .cloned())
    }

    /// The caller's own posts, in every state, newest first.
    pub fn posts_by(&self, caller: &str) -> AppResult<Vec<WorkPost>> {
        let caller = normalize(caller);
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Work lock failed".to_string())?;
        let mut posts: Vec<WorkPost> = inner
            .data
            .posts
            .iter()
            .filter(|post| post.author == caller)
            .cloned()
            .collect();
        posts.reverse();
        Ok(posts)
    }

    fn post_mut<'a>(inner: &'a mut WorkInner, id: &str) -> AppResult<&'a mut WorkPost> {
        inner
            .data
            .posts
            .iter_mut()
            .find(|post| post.id == id)
            .ok_or_else(|| "No such work post.".to_string())
    }

    /// Take an open post. The author cannot take their own post.
    pub fn take(
        &self,
        accounts: &AccountsStore,
        id: &str,
        caller: &str,
        _now: u64,
    ) -> AppResult<WorkPost> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Work lock failed".to_string())?;
        let post = Self::post_mut(&mut inner, id)?;
        if !post_visible(post, &caller) {
            return Err("No such work post.".to_string());
        }
        if post.author == caller {
            return Err("You cannot take your own post.".to_string());
        }
        match post.state {
            WorkState::Open => {}
            WorkState::Taken => return Err("This post is already taken.".to_string()),
            WorkState::Closed => return Err("This work is already closed.".to_string()),
            WorkState::Withdrawn => {
                return Err("This post was withdrawn, so it cannot be taken.".to_string());
            }
        }
        post.state = WorkState::Taken;
        post.taken_by = Some(caller);
        let post = post.clone();
        self.save_posts(&inner.data)?;
        Ok(post)
    }

    /// The two-key witnessed close (§4.1.1). Only the post's two
    /// parties may call: the first call marks the close pending
    /// and mints nothing; the OTHER party's call completes it —
    /// the post closes and a Work Record is appended to the
    /// chain. The same party calling twice completes nothing.
    /// The worker is derived from the post's kind, never asked:
    /// a need post's work was done by the one who took it; a
    /// skill post's work was done by its author; a shift post's
    /// work was done by the one who took the shift.
    pub fn close(
        &self,
        accounts: &AccountsStore,
        id: &str,
        caller: &str,
        receipt_ref: Option<&str>,
        now: u64,
    ) -> AppResult<CloseOutcome> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let receipt_ref = match receipt_ref {
            None => None,
            Some(raw) => {
                let raw = raw.trim().to_string();
                if raw.chars().count() > RECEIPT_MAX_CHARS {
                    return Err("A receipt note is at most 200 letters.".to_string());
                }
                if raw.is_empty() { None } else { Some(raw) }
            }
        };
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Work lock failed".to_string())?;
        let post = Self::post_mut(&mut inner, id)?;
        if !post_visible(post, &caller) {
            return Err("No such work post.".to_string());
        }
        match post.state {
            WorkState::Open => {
                return Err("Work must be taken before it can be closed.".to_string());
            }
            WorkState::Closed => return Err("This work is already closed.".to_string()),
            WorkState::Withdrawn => {
                return Err("This post was withdrawn, so it cannot be closed.".to_string());
            }
            WorkState::Taken => {}
        }
        let taken_by = post.taken_by.clone().unwrap_or_default();
        if caller != post.author && caller != taken_by {
            return Err("Only the two people in this work can close it.".to_string());
        }
        if let Some(pending) = post.close_pending_by.clone() {
            if pending == caller {
                // The same key turned twice is not two keys.
                let post = post.clone();
                return Ok(CloseOutcome { post, record: None });
            }
            // The other key turns: the close completes. The
            // record is built from the post's own fields, copied
            // out first so the post's borrow ends before the
            // chain is touched.
            let worker = match post.kind {
                WorkKind::Need | WorkKind::Shift => taken_by.clone(),
                WorkKind::Skill => post.author.clone(),
            };
            let receipt = receipt_ref.or_else(|| post.close_pending_receipt.clone());
            let (post_id, post_house, poster, title, price) = (
                post.id.clone(),
                post.house.clone(),
                post.author.clone(),
                post.title.clone(),
                post.price.clone(),
            );
            let prev_hash = inner
                .records
                .last()
                .map(|record| record.hash.clone())
                .unwrap_or_else(|| GENESIS_HASH.to_string());
            let mut record = WorkRecord {
                id: Uuid::new_v4().to_string(),
                post_id,
                house: post_house,
                poster,
                worker,
                title,
                price,
                receipt_ref: receipt,
                closed_at: now,
                prev_hash: prev_hash.clone(),
                hash: String::new(),
            };
            record.hash = chain_hash(&prev_hash, &record_payload(&record));
            self.append_record(&record)?;
            inner.records.push(record.clone());
            let post = Self::post_mut(&mut inner, id)?;
            post.state = WorkState::Closed;
            post.closed_at = Some(now);
            post.close_pending_by = None;
            post.close_pending_receipt = None;
            let post = post.clone();
            self.save_posts(&inner.data)?;
            Ok(CloseOutcome {
                post,
                record: Some(record),
            })
        } else {
            post.close_pending_by = Some(caller);
            if receipt_ref.is_some() {
                post.close_pending_receipt = receipt_ref;
            }
            let post = post.clone();
            self.save_posts(&inner.data)?;
            Ok(CloseOutcome { post, record: None })
        }
    }

    /// Withdraw a post: the author only, while it stands open or
    /// taken. Closed work cannot be withdrawn.
    pub fn withdraw(
        &self,
        accounts: &AccountsStore,
        id: &str,
        caller: &str,
        _now: u64,
    ) -> AppResult<WorkPost> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Work lock failed".to_string())?;
        let post = Self::post_mut(&mut inner, id)?;
        if !post_visible(post, &caller) {
            return Err("No such work post.".to_string());
        }
        if post.author != caller {
            return Err("Only the person who posted this work can withdraw it.".to_string());
        }
        match post.state {
            WorkState::Open | WorkState::Taken => {}
            WorkState::Closed => return Err("Closed work cannot be withdrawn.".to_string()),
            WorkState::Withdrawn => return Err("This post is already withdrawn.".to_string()),
        }
        post.state = WorkState::Withdrawn;
        post.close_pending_by = None;
        post.close_pending_receipt = None;
        let post = post.clone();
        self.save_posts(&inner.data)?;
        Ok(post)
    }

    /// One post by its id, with no seat asked: the internal
    /// look other rooms use when a post is named as a source
    /// (the Ledger names one on an invoice, W3).
    pub fn post_by_id(&self, id: &str) -> AppResult<Option<WorkPost>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Work lock failed".to_string())?;
        Ok(inner.data.posts.iter().find(|post| post.id == id).cloned())
    }

    /// One house's Work Records, newest first (W3): the acts
    /// that stood under the house's name. The records road
    /// reads these only for the house's owner and hands; any
    /// member may still read a person's acts through
    /// `records_for`, as the Board's law has always stood.
    pub fn records_for_house(&self, house_id: &str) -> AppResult<Vec<WorkRecord>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Work lock failed".to_string())?;
        let mut records: Vec<WorkRecord> = inner
            .records
            .iter()
            .filter(|record| record.house.as_deref() == Some(house_id))
            .cloned()
            .collect();
        records.reverse();
        Ok(records)
    }

    /// One member's Work Records, newest first: the acts where
    /// they posted the work or did the work. A list of acts —
    /// never a number, never a score.
    pub fn records_for(&self, member: &str) -> AppResult<Vec<WorkRecord>> {
        let member = normalize(member);
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Work lock failed".to_string())?;
        let mut records: Vec<WorkRecord> = inner
            .records
            .iter()
            .filter(|record| record.poster == member || record.worker == member)
            .cloned()
            .collect();
        records.reverse();
        Ok(records)
    }

    /// Every record in the chain, in chain order.
    pub fn all_records(&self) -> AppResult<Vec<WorkRecord>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Work lock failed".to_string())?;
        Ok(inner.records.clone())
    }

    /// Whether the chain as it stands verifies, link by link.
    pub fn verify_records(&self) -> AppResult<bool> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Work lock failed".to_string())?;
        Ok(verify_records(&inner.records))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn accounts_with(names: &[&str]) -> (tempfile::TempDir, AccountsStore) {
        let dir = tempdir().expect("tempdir");
        let store = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        for name in names {
            store.seed_account(name, 100).expect("seed");
        }
        (dir, store)
    }

    fn store() -> (tempfile::TempDir, WorkStore) {
        let dir = tempdir().expect("tempdir");
        let store = WorkStore::load_from_paths(
            dir.path().join("work.json"),
            dir.path().join("work-records.jsonl"),
        )
        .expect("store");
        (dir, store)
    }

    fn post_need(store: &WorkStore, accounts: &AccountsStore) -> WorkPost {
        store
            .create_post(
                accounts,
                "knight",
                "need",
                "Fix the gate",
                "The gate hangs crooked.",
                "20 dollars",
                "The farm road",
                "Saturday morning",
                100,
            )
            .expect("post")
    }

    #[test]
    fn create_validates_and_prices_are_free_words() {
        let (_adir, accounts) = accounts_with(&["knight"]);
        let (_dir, store) = store();
        // A bad kind, an empty title, and a long title all refuse.
        assert!(
            store
                .create_post(&accounts, "knight", "chore", "X", "", "", "", "", 100)
                .is_err()
        );
        assert!(
            store
                .create_post(&accounts, "knight", "need", "  ", "", "", "", "", 100)
                .is_err()
        );
        assert!(
            store
                .create_post(
                    &accounts,
                    "knight",
                    "need",
                    &"x".repeat(81),
                    "",
                    "",
                    "",
                    "",
                    100
                )
                .is_err()
        );
        // A long price refuses; a free-form price and an empty
        // price (a gift) both stand exactly as written.
        assert!(
            store
                .create_post(
                    &accounts,
                    "knight",
                    "need",
                    "Gate",
                    "",
                    &"x".repeat(81),
                    "",
                    "",
                    100
                )
                .is_err()
        );
        let priced = post_need(&store, &accounts);
        assert_eq!(priced.price, "20 dollars");
        assert_eq!(priced.state, WorkState::Open);
        let gift = store
            .create_post(
                &accounts,
                "knight",
                "skill",
                "I mend fences",
                "",
                "",
                "",
                "",
                100,
            )
            .expect("gift post");
        assert_eq!(gift.price, "");
        assert_eq!(gift.kind, WorkKind::Skill);
    }

    #[test]
    fn lifecycle_take_close_two_keys_in_either_order() {
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_dir, store) = store();
        let post = post_need(&store, &accounts);

        // The author cannot take their own post; a close before a
        // take refuses in plain words.
        assert!(store.take(&accounts, &post.id, "knight", 110).is_err());
        let error = store
            .close(&accounts, &post.id, "knight", None, 110)
            .unwrap_err();
        assert!(error.contains("taken before it can be closed"), "{error}");

        let taken = store.take(&accounts, &post.id, "dame", 120).expect("take");
        assert_eq!(taken.state, WorkState::Taken);
        assert_eq!(taken.taken_by.as_deref(), Some("dame"));
        // A second take refuses; a third member cannot close.
        assert!(store.take(&accounts, &post.id, "sage", 121).is_err());
        assert!(store.close(&accounts, &post.id, "sage", None, 121).is_err());

        // The worker opens the close: pending, and no record yet.
        let first = store
            .close(&accounts, &post.id, "dame", None, 130)
            .expect("first key");
        assert!(first.record.is_none());
        assert_eq!(first.post.state, WorkState::Taken);
        assert_eq!(first.post.close_pending_by.as_deref(), Some("dame"));
        assert!(store.all_records().expect("records").is_empty());

        // The same key again completes nothing.
        let again = store
            .close(&accounts, &post.id, "dame", None, 131)
            .expect("same key");
        assert!(again.record.is_none());
        assert!(store.all_records().expect("records").is_empty());

        // The other key completes it: the post closes and the
        // record lands. A need post's worker is the one who took it.
        let done = store
            .close(&accounts, &post.id, "knight", Some("receipt 7"), 140)
            .expect("second key");
        let record = done.record.expect("record");
        assert_eq!(done.post.state, WorkState::Closed);
        assert_eq!(done.post.closed_at, Some(140));
        assert_eq!(record.poster, "knight");
        assert_eq!(record.worker, "dame");
        assert_eq!(record.title, "Fix the gate");
        assert_eq!(record.price, "20 dollars");
        assert_eq!(record.receipt_ref.as_deref(), Some("receipt 7"));
        assert_eq!(record.prev_hash, GENESIS_HASH);
        assert!(store.verify_records().expect("verify"));

        // A second close on closed work refuses.
        assert!(
            store
                .close(&accounts, &post.id, "knight", None, 150)
                .is_err()
        );
        assert!(store.close(&accounts, &post.id, "dame", None, 150).is_err());
    }

    #[test]
    fn skill_post_close_derives_the_author_as_worker() {
        let (_adir, accounts) = accounts_with(&["knight", "dame"]);
        let (_dir, store) = store();
        let post = store
            .create_post(
                &accounts,
                "knight",
                "skill",
                "I fix brakes",
                "Cars and trucks.",
                "by the job",
                "",
                "",
                100,
            )
            .expect("skill post");
        store.take(&accounts, &post.id, "dame", 110).expect("take");
        // The author opens this close; the taker completes it.
        let first = store
            .close(&accounts, &post.id, "knight", None, 120)
            .expect("first key");
        assert!(first.record.is_none());
        let done = store
            .close(&accounts, &post.id, "dame", None, 130)
            .expect("second key");
        let record = done.record.expect("record");
        assert_eq!(record.poster, "knight");
        assert_eq!(
            record.worker, "knight",
            "a skill post's author did the work"
        );
    }

    #[test]
    fn hash_chain_verifies_and_tampering_fails() {
        let (_adir, accounts) = accounts_with(&["knight", "dame"]);
        let (dir, store) = store();
        for index in 0..3 {
            let post = store
                .create_post(
                    &accounts,
                    "knight",
                    "need",
                    &format!("Job {index}"),
                    "",
                    "",
                    "",
                    "",
                    100 + index,
                )
                .expect("post");
            store.take(&accounts, &post.id, "dame", 200).expect("take");
            store
                .close(&accounts, &post.id, "knight", None, 210)
                .expect("one");
            store
                .close(&accounts, &post.id, "dame", None, 220)
                .expect("two");
        }
        let records = store.all_records().expect("records");
        assert_eq!(records.len(), 3);
        assert_eq!(records[1].prev_hash, records[0].hash);
        assert_eq!(records[2].prev_hash, records[1].hash);
        assert!(verify_records(&records));

        // A tampered title breaks that record's hash.
        let mut tampered = records.clone();
        tampered[1].title = "A different job".to_string();
        assert!(!verify_records(&tampered));
        // A tampered link breaks the chain.
        let mut unlinked = records.clone();
        unlinked[2].prev_hash = GENESIS_HASH.to_string();
        assert!(!verify_records(&unlinked));

        // The chain survives a reload from the two files, and the
        // records file is owner-only.
        let reloaded = WorkStore::load_from_paths(
            dir.path().join("work.json"),
            dir.path().join("work-records.jsonl"),
        )
        .expect("reload");
        assert!(reloaded.verify_records().expect("verify reloaded"));
        assert_eq!(reloaded.records_for("dame").expect("dame records").len(), 3);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join("work-records.jsonl"))
                .expect("records file")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
            let mode = std::fs::metadata(dir.path().join("work.json"))
                .expect("posts file")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn record_shape_carries_no_standing() {
        // §4.1.1 pinned: a Work Record is a list of acts, never a
        // score. The shape has no standing field, in the record
        // and in its road view alike.
        let record = WorkRecord {
            id: "r".to_string(),
            post_id: "p".to_string(),
            house: None,
            poster: "knight".to_string(),
            worker: "dame".to_string(),
            title: "Fix the gate".to_string(),
            price: "".to_string(),
            receipt_ref: None,
            closed_at: 100,
            prev_hash: GENESIS_HASH.to_string(),
            hash: "x".to_string(),
        };
        let stored = serde_json::to_value(&record).expect("record value");
        let view = record_json(&record);
        for value in [&stored, &view] {
            let object = value.as_object().expect("object");
            assert!(
                !object
                    .keys()
                    .any(|key| key.to_lowercase().contains("standing")),
                "a Work Record carries no standing: {object:?}"
            );
        }
    }

    #[test]
    fn withdraw_rules_and_visibility() {
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_dir, store) = store();
        let post = post_need(&store, &accounts);
        // Open posts are visible to all; only the author withdraws.
        assert!(
            store
                .post_for_caller(&post.id, "sage")
                .expect("view")
                .is_some()
        );
        assert!(store.withdraw(&accounts, &post.id, "dame", 110).is_err());
        store.take(&accounts, &post.id, "dame", 120).expect("take");
        // A taken post is visible only to its parties.
        assert!(
            store
                .post_for_caller(&post.id, "sage")
                .expect("view")
                .is_none()
        );
        assert!(
            store
                .post_for_caller(&post.id, "dame")
                .expect("view")
                .is_some()
        );
        let withdrawn = store
            .withdraw(&accounts, &post.id, "knight", 130)
            .expect("withdraw");
        assert_eq!(withdrawn.state, WorkState::Withdrawn);
        // Withdrawn work can neither be taken nor closed.
        assert!(store.take(&accounts, &post.id, "sage", 140).is_err());
        assert!(
            store
                .close(&accounts, &post.id, "knight", None, 140)
                .is_err()
        );
    }

    #[test]
    fn family_accounts_cannot_post_or_take() {
        let (_adir, accounts) = accounts_with(&["knight", "dame"]);
        accounts.set_family("dame", true, 100).expect("mark family");
        let (_dir, store) = store();
        let error = store
            .create_post(&accounts, "dame", "need", "Gate", "", "", "", "", 100)
            .unwrap_err();
        assert_eq!(error, FAMILY_WORDS);
        let post = post_need(&store, &accounts);
        let error = store.take(&accounts, &post.id, "dame", 110).unwrap_err();
        assert_eq!(error, FAMILY_WORDS);
    }

    #[test]
    fn housed_posts_stand_under_the_house_and_the_record_carries_it() {
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let hdir = tempdir().expect("tempdir");
        let houses = crate::houses::HousesStore::load_from_path(hdir.path().join("houses.json"))
            .expect("houses");
        let house = houses
            .create_house(&accounts, "knight", "Knight's Shirts", 100)
            .expect("house");
        houses
            .set_hand(&accounts, &house.id, "knight", "dame", "add", 101)
            .expect("hand");
        let (_dir, store) = store();
        // A stranger cannot post under the house's name, and
        // learns nothing by trying.
        let error = store
            .create_post_housed(
                &accounts,
                &houses,
                "sage",
                &house.id,
                "need",
                "Print shirts",
                "",
                "40 dollars",
                "",
                "",
                110,
            )
            .unwrap_err();
        assert_eq!(error, "No such house.");
        // A hand can. The post carries the house.
        let post = store
            .create_post_housed(
                &accounts,
                &houses,
                "dame",
                &house.id,
                "need",
                "Print shirts",
                "",
                "40 dollars",
                "",
                "",
                120,
            )
            .expect("housed post");
        assert_eq!(post.house.as_deref(), Some(house.id.as_str()));
        assert_eq!(post.author, "dame");
        // The close writes the house onto the Work Record.
        store
            .take(&accounts, &post.id, "knight", 130)
            .expect("take");
        store
            .close(&accounts, &post.id, "dame", None, 140)
            .expect("one key");
        let done = store
            .close(&accounts, &post.id, "knight", None, 150)
            .expect("two keys");
        let record = done.record.expect("record");
        assert_eq!(record.house.as_deref(), Some(house.id.as_str()));
        assert!(store.verify_records().expect("verify"));
        let housed = store.records_for_house(&house.id).expect("house records");
        assert_eq!(housed.len(), 1);
        assert_eq!(housed[0].id, record.id);
        assert!(
            store
                .records_for_house("no-such-house")
                .expect("none")
                .is_empty()
        );
    }
}
