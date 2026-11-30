//! BENEVOLENCE — the kingdom's open hand (BENEVOLENCE.md, slice
//! B1 "TWO HANDS"): one place board (Crestview, the founder's
//! place), OFFER/ASK cards in the families of §2, the need
//! lifecycle end to end (post → answer → accept → Talk thread →
//! close), two-key closes, the Book, and Standing minted at the
//! close in the §3.3 bands.
//!
//! THE MINT: Standing is minted at the close, and only at the
//! close (§3.2). A posted offer mints nothing; an accepted ask
//! mints nothing. The completed close appends lines to the
//! append-only `standing.jsonl` in the Core state dir, hash-
//! chained with the SAME `chain_hash` / `verify_chain` pair the
//! Work Records use (see `crate::work` — the pair was shaped for
//! this reuse), genesis prev = 64 zeros. Helper mints the band
//! (Errand 3 / Task 9 / Day 33), the receiver mints 3, a third-
//! key witness mints 3 (§3.3). NOTHING else in this module mints,
//! and no other module's records carry standing: paid work's
//! records stay scoreless (a test cross-checks that here).
//!
//! THE CAPS (§3.5) EXIST AS CONSTANTS ONLY in B1: the weekly mint
//! cap and the reciprocal-pair cap are named below with their B2
//! note. Enforcement lands in B2, when the population makes them
//! load-bearing; B1 does not half-enforce. Sybil resistance is
//! UNSOLVED by design (BENEVOLENCE.md §8) — the guards raise the
//! cost of farming; no stronger claim is made anywhere here.
//!
//! THE DAY BAND'S THIRD KEY (§7): in B1's two-person world the
//! independent-witness rule is exercised in its honest small
//! form — the third key is the other member of the pair, or a
//! named witness carried on the close — and the act's record
//! LABELS which form it took (`third_key_form`: "pair" or
//! "named_witness"). A named witness who is a member in their
//! own right, and not one of the pair, mints the witness's 3.
//!
//! SAFETY (§5): the composer refuses, in plain words and writing
//! NOTHING, a card that carries a home address or a phone number
//! (exact addresses move inside Talk, after acceptance), a card
//! that names a child, a school run, or a child's day (kids are
//! NEVER in matching), and a WIRE card that asks for a password.
//! Risky work (§5.4) is LABELLED, never refused for risk alone:
//! the card carries `risky` and the plain warning. Family
//! accounts are refused at every Benevolence road with the
//! family sentence — the family version has no Benevolence
//! matching at all (§5.5).
//!
//! Storage follows the work/planner idiom: the room's cards and
//! acts rest in `benevolence.json` in the state dir (0600,
//! tmp+rename through the atomic private-file helper), and the
//! Standing lines rest in the append-only `standing.jsonl`
//! beside it (0600, appended and synced at the close, in the
//! same write as the Book entry — the act's close).

use crate::{
    accounts::AccountsStore,
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
    work::{GENESIS_HASH, chain_hash, verify_chain},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const BENEVOLENCE_FILE: &str = "benevolence.json";
pub const STANDING_FILE: &str = "standing.jsonl";

/// The one place board of B1: Crestview, the founder's place
/// (§4.1 — place is self-declared; the card's board is a plain
/// string the poster stands on). More boards are B2.
pub const PLACE: &str = "Crestview";

/// The one plain sentence a family account is answered with on
/// every Benevolence road (BENEVOLENCE.md §5.5: the family
/// version has no Benevolence matching at all).
pub const FAMILY_WORDS: &str =
    "A family member cannot use Benevolence. The family version has no Benevolence matching.";

/// Printed on the board, unchangeable by any member (§5.7).
pub const BOARD_WORDS: &str = "Benevolence records and witnesses help between people. It does not employ, insure, certify, or guarantee anyone. Neighbors are neighbors; the kingdom just remembers.";

/// The board's standing counsel (§1.2).
pub const EMERGENCY_WORDS: &str =
    "This board is neighbors, not rescue. If someone is in danger, call emergency services first.";

pub const TITLE_MAX_CHARS: usize = 80;
pub const WORDS_MAX_CHARS: usize = 2000;

/// Standing to the receiver for an honest close, in every band
/// (§3.3): asking plainly and witnessing truthfully is itself a
/// contribution to the commons.
pub const RECEIVER_AMOUNT: u64 = 3;
/// Standing to a third-key witness (§3.3): witnessing is work
/// the kingdom needs, and the score pays for its own binding
/// constraint.
pub const WITNESS_AMOUNT: u64 = 3;

/// §3.5 cap, B1 CONSTANT ONLY (B2 enforces): a member's
/// Benevolence mint is capped per week at 99 — three Days'
/// worth. Acts beyond the cap are recorded in the Book at full
/// honor and zero additional mint. NOT enforced in B1.
pub const WEEKLY_MINT_CAP: u64 = 99;
/// §3.5 cap, B1 CONSTANT ONLY (B2 enforces): two members closing
/// acts for each other mint at full weight for the first 3
/// closes in a season; beyond that the pair's mutual closes mint
/// zero until each has closed acts with 3 other members. NOT
/// enforced in B1.
pub const PAIR_FULL_WEIGHT_CLOSES: u64 = 3;
/// The other-members count of the pair rule above (§3.5).
pub const PAIR_UNLOCK_OTHER_MEMBERS: u64 = 3;

/// The families of §2, as §2 heads them — the wire names. (The
/// doc's §7 calls them "the ten families"; §2 heads eleven, and
/// all eleven stand here, with OTHER for a card that fits none.)
pub const FAMILIES: &[&str] = &[
    "WHEELS",
    "ROAD",
    "ROOF & WALLS",
    "YARD & LAND",
    "HEAVY THINGS",
    "TABLE",
    "SHIFTS",
    "STREET",
    "WIRE",
    "KIN",
    "TEACHING",
    "OTHER",
];

/// Normalize a family name for matching: case, spacing, and the
/// ampersand are the poster's choice; the family is the same.
fn normalize_family(raw: &str) -> String {
    raw.trim()
        .to_ascii_lowercase()
        .replace(['_', '-'], " ")
        .replace('&', " and ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The canonical family head for a wire name, or None.
pub fn parse_family(raw: &str) -> Option<&'static str> {
    let wanted = normalize_family(raw);
    FAMILIES
        .iter()
        .find(|head| normalize_family(head) == wanted)
        .copied()
}

/// The three gifts (EXPANSION §6): time, talent, treasure.
pub fn parse_gift(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "time" => Some("time"),
        "talent" => Some("talent"),
        "treasure" => Some("treasure"),
        _ => None,
    }
}

/// The band of an act (§3.3) and the Standing it mints the
/// helper: Errand 3, Task 9, Day 33. (Project, 33 per witnessed
/// day, is a later band — not a B1 wire name.)
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Band {
    Errand,
    Task,
    Day,
}

impl Band {
    pub fn as_str(&self) -> &'static str {
        match self {
            Band::Errand => "errand",
            Band::Task => "task",
            Band::Day => "day",
        }
    }

    pub fn parse(raw: &str) -> Option<Band> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "errand" => Some(Band::Errand),
            "task" => Some(Band::Task),
            "day" => Some(Band::Day),
            _ => None,
        }
    }

    /// The Standing this band mints the helper at the close.
    pub fn helper_amount(&self) -> u64 {
        match self {
            Band::Errand => 3,
            Band::Task => 9,
            Band::Day => 33,
        }
    }
}

/// Whether a card is an OFFER ("I have") or an ASK ("I need").
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CardKind {
    Offer,
    Ask,
}

impl CardKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            CardKind::Offer => "offer",
            CardKind::Ask => "ask",
        }
    }

    pub fn parse(raw: &str) -> Option<CardKind> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "offer" => Some(CardKind::Offer),
            "ask" => Some(CardKind::Ask),
            _ => None,
        }
    }
}

/// Where a card stands.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CardState {
    Open,
    Answered,
    Accepted,
    Closed,
    Withdrawn,
}

impl CardState {
    pub fn as_str(&self) -> &'static str {
        match self {
            CardState::Open => "open",
            CardState::Answered => "answered",
            CardState::Accepted => "accepted",
            CardState::Closed => "closed",
            CardState::Withdrawn => "withdrawn",
        }
    }

    /// The board's order rank (§4.3): unmet first. (Expiry, the
    /// order's second key, lands with B2's expiry; B1's cards
    /// carry no expiry, so within a rank the order is newest
    /// first.)
    fn board_rank(&self) -> u8 {
        match self {
            CardState::Open => 0,
            CardState::Answered => 1,
            CardState::Accepted => 2,
            CardState::Closed => 3,
            CardState::Withdrawn => 4,
        }
    }
}

/// Where an act stands.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActState {
    Open,
    ClosePending,
    Closed,
}

impl ActState {
    pub fn as_str(&self) -> &'static str {
        match self {
            ActState::Open => "open",
            ActState::ClosePending => "close_pending",
            ActState::Closed => "closed",
        }
    }
}

/// One card on the place board (§4.2, B1's shape): what, which
/// gift, which family, the author's honest sizing of the act
/// (the band), and the risky-work label (§5.4) the family rules
/// set. Rough where is the board itself — never a home address;
/// the composer refuses one (§5.1 rung 4).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Card {
    pub id: String,
    pub author: String,
    /// The place board this card stands on — a plain
    /// self-declared string (§4.1). B1 ships the one board.
    pub board: String,
    pub kind: CardKind,
    /// The family, as §2 heads it (see [`FAMILIES`]).
    pub family: String,
    /// time | talent | treasure.
    pub gift: String,
    pub title: String,
    #[serde(default)]
    pub words: String,
    pub band: Band,
    /// The §5.4 risky-work label: labelled, never refused for
    /// risk alone.
    #[serde(default)]
    pub risky: bool,
    pub state: CardState,
    /// The act this card's author accepted, when one stands
    /// accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_act: Option<String>,
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<u64>,
}

/// The plain warning a risky card carries (§5.4).
pub const RISKY_WORDS: &str = "Risky work: this card names work that can hurt someone. Benevolence shows the helper's witnessed history and never certifies anyone. A helper may state their qualifications on the card — stated is not certified.";

pub fn card_json(card: &Card) -> Value {
    json!({
        "id": card.id,
        "author": card.author,
        "board": card.board,
        "kind": card.kind.as_str(),
        "family": card.family,
        "gift": card.gift,
        "title": card.title,
        "words": card.words,
        "band": card.band.as_str(),
        "risky": card.risky,
        "risk_note": if card.risky { Value::String(RISKY_WORDS.to_string()) } else { Value::Null },
        "state": card.state.as_str(),
        "accepted_act": card.accepted_act,
        "created_at": card.created_at,
        "closed_at": card.closed_at,
    })
}

/// One act of help: an answer that stands between two members.
/// `helper` and `receiver` are DERIVED from the card's kind at
/// the answer, never asked (§3.2's keys need to know who helped
/// whom): for an ASK, the answerer helps the author; for an
/// OFFER, the answerer receives the author's help.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Act {
    pub id: String,
    pub card_id: String,
    /// The card's title, family, and band, copied at the answer
    /// so the Book reads whole without the card beside it.
    pub title: String,
    pub family: String,
    pub band: Band,
    /// The member who answered the card.
    pub answerer: String,
    pub helper: String,
    pub receiver: String,
    pub state: ActState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_pending_by: Option<String>,
    /// The close keys turned so far, in the order they turned.
    #[serde(default)]
    pub close_keys: Vec<String>,
    /// The Day band's named witness, when the close carried one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub witness: Option<String>,
    /// Which form the Day band's third key took (§7): "pair"
    /// (the other member of the pair) or "named_witness". None
    /// until a Day act closes; always None on Errand/Task acts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub third_key_form: Option<String>,
    /// The pair's Talk thread, opened (or returned) at the
    /// accept: Talk threads are pairs, so the id names the pair,
    /// sorted, and the same accept always returns the same id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talk_thread_id: Option<String>,
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<u64>,
}

pub fn act_json(act: &Act) -> Value {
    json!({
        "id": act.id,
        "card_id": act.card_id,
        "title": act.title,
        "family": act.family,
        "band": act.band.as_str(),
        "answerer": act.answerer,
        "helper": act.helper,
        "receiver": act.receiver,
        "state": act.state.as_str(),
        "close_pending_by": act.close_pending_by,
        "close_keys": act.close_keys,
        "witness": act.witness,
        "third_key_form": act.third_key_form,
        "talk_thread_id": act.talk_thread_id,
        "created_at": act.created_at,
        "closed_at": act.closed_at,
    })
}

/// One open act as MY HAND reads it (the `/mine` answer's
/// entry): the act's own facts, the card's kind, the other
/// party's name, and the caller's role in the act — `helper`
/// when the caller is the act's helper, `receiver` when they
/// receive. The Day band's witness facts ride as they stand:
/// `witness` is the named witness carried on a close key so
/// far (or at the close), and `third_key_form` is set only
/// once a Day act has closed — an open act answers null for it.
pub fn mine_json(act: &Act, kind: CardKind, caller: &str) -> Value {
    let (other, role) = if act.helper == caller {
        (act.receiver.as_str(), "helper")
    } else {
        (act.helper.as_str(), "receiver")
    };
    json!({
        "id": act.id,
        "card_id": act.card_id,
        "title": act.title,
        "family": act.family,
        "kind": kind.as_str(),
        "band": act.band.as_str(),
        "other": other,
        "role": role,
        "state": act.state.as_str(),
        "close_pending_by": act.close_pending_by,
        "third_key_form": act.third_key_form,
        "witness": act.witness,
        "created_at": act.created_at,
    })
}

/// The Talk thread id of a pair: the two names, sorted, joined —
/// Talk's conversation IS the pair, so the pair names the thread.
pub fn pair_thread_id(a: &str, b: &str) -> String {
    let (first, second) = if a <= b { (a, b) } else { (b, a) };
    format!("{first}:{second}")
}

/// One line of the Standing ledger (§3): an append-only public
/// record that `member` minted `amount` for `act_id`, in `role`,
/// witnessed by the named `witnesses`. Hash-chained like the
/// Work Records, over the reused chain pair.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct StandingLine {
    pub id: String,
    pub act_id: String,
    pub member: String,
    pub amount: u64,
    /// errand | task | day.
    pub band: String,
    /// helper | receiver | witness.
    pub role: String,
    pub witnesses: Vec<String>,
    pub source: String,
    pub closed_at: u64,
    pub prev_hash: String,
    pub hash: String,
}

pub fn standing_json(line: &StandingLine) -> Value {
    json!({
        "id": line.id,
        "act_id": line.act_id,
        "member": line.member,
        "amount": line.amount,
        "band": line.band,
        "role": line.role,
        "witnesses": line.witnesses,
        "source": line.source,
        "closed_at": line.closed_at,
        "prev_hash": line.prev_hash,
        "hash": line.hash,
    })
}

/// The fixed-order payload a Standing line's hash stands on:
/// every field of the line except the hash itself.
#[derive(Serialize)]
struct StandingPayload<'a> {
    id: &'a str,
    act_id: &'a str,
    member: &'a str,
    amount: u64,
    band: &'a str,
    role: &'a str,
    witnesses: &'a [String],
    source: &'a str,
    closed_at: u64,
    prev_hash: &'a str,
}

fn standing_payload(line: &StandingLine) -> String {
    let payload = StandingPayload {
        id: &line.id,
        act_id: &line.act_id,
        member: &line.member,
        amount: line.amount,
        band: &line.band,
        role: &line.role,
        witnesses: &line.witnesses,
        source: &line.source,
        closed_at: line.closed_at,
        prev_hash: &line.prev_hash,
    };
    serde_json::to_string(&payload).unwrap_or_default()
}

/// Verify a Standing chain as it stands, over the reused pair.
pub fn verify_standing_lines(lines: &[StandingLine]) -> bool {
    let entries: Vec<(String, String, String)> = lines
        .iter()
        .map(|line| {
            (
                line.prev_hash.clone(),
                standing_payload(line),
                line.hash.clone(),
            )
        })
        .collect();
    verify_chain(&entries)
}

// ── The composer (§5): refusals in plain words, writing nothing ──

const STREET_TYPES: &[&str] = &[
    "street", "st", "avenue", "ave", "road", "rd", "lane", "ln", "drive", "dr", "court", "ct",
    "boulevard", "blvd", "highway", "hwy", "trail", "trl", "circle", "cir", "place", "pl",
    "parkway", "pkwy", "alley", "way",
];

const CHILD_PHRASES: &[&str] = &[
    "child",
    "children",
    "minor",
    "my son",
    "my daughter",
    "my kid",
    "babysit",
    "childcare",
    "child care",
    "school run",
];

/// Whether the text carries a home address: a house number
/// standing before a street-type word, or a ZIP code standing
/// alone (§4.2/§5.1 rung 4 — rough where is a neighborhood name
/// at finest, never a home address).
fn carries_address(text: &str) -> bool {
    let tokens: Vec<String> = text
        .split_whitespace()
        .map(|token| {
            token
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_ascii_lowercase()
        })
        .collect();
    for (index, token) in tokens.iter().enumerate() {
        if token.is_empty() {
            continue;
        }
        // A ZIP code standing alone (12345 or 12345-6789).
        let digits: String = token.chars().filter(|c| c.is_ascii_digit()).collect();
        if token.chars().all(|c| c.is_ascii_digit() || c == '-')
            && (digits.len() == 5 || digits.len() == 9)
            && token.chars().any(|c| c.is_ascii_digit())
        {
            return true;
        }
        // A house number, with a street-type word within the
        // next few words ("123 Main Street", "48 County Road 9"
        // is a road name, not this — the type word must follow).
        if token.chars().all(|c| c.is_ascii_digit()) && token.len() <= 6 {
            for next in tokens.iter().skip(index + 1).take(4) {
                if STREET_TYPES.contains(&next.as_str()) {
                    return true;
                }
                if next.chars().all(|c| c.is_ascii_digit()) {
                    continue;
                }
            }
        }
    }
    false
}

/// Whether the text carries a phone number: ten digits in a row
/// once the usual separators are set aside.
fn carries_phone(text: &str) -> bool {
    let digits: Vec<u8> = text.bytes().filter(|b| b.is_ascii_digit()).collect();
    // A run of exactly-ten-or-more digits that is not part of a
    // longer unbroken number is checked on the digit stream of
    // each whitespace token group instead: simpler and honest —
    // join tokens that are mostly digits/separators.
    let mut run: Vec<u8> = Vec::new();
    for token in text.split_whitespace() {
        let token_digits: Vec<u8> = token.bytes().filter(|b| b.is_ascii_digit()).collect();
        let separators_only = token
            .chars()
            .all(|c| c.is_ascii_digit() || "()-.+".contains(c));
        if separators_only && !token_digits.is_empty() {
            run.extend_from_slice(&token_digits);
            if run.len() >= 10 {
                return true;
            }
        } else {
            run.clear();
        }
    }
    let _ = digits;
    false
}

/// The §5.4 risky-work label: roof, electrical, tree, chainsaw,
/// and transport of vulnerable people. Labelled, never refused.
fn is_risky(family: &str, text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let hits = ["roof", "electrical", "electric", "wiring", "tree", "chainsaw", "vulnerable"]
        .iter()
        .any(|word| lower.contains(word));
    hits && (family == "ROOF & WALLS" || family == "ROAD" || lower.contains("chainsaw") || lower.contains("vulnerable") || lower.contains("roof"))
}

/// The composer's whole law, checked before anything is
/// written: the no-address rule, the no-child rule, the WIRE
/// credential rule (§2.9). Each refusal is a plain sentence.
pub fn validate_card_text(family: &str, title: &str, words: &str) -> AppResult<()> {
    let text = format!("{title} {words}");
    if carries_address(&text) || carries_phone(&text) {
        return Err(
            "A card never carries a home address or a phone number. Say the neighborhood in plain words — the exact address moves inside Talk, after you and the other member accept each other."
                .to_string(),
        );
    }
    let lower = text.to_ascii_lowercase();
    if CHILD_PHRASES.iter().any(|phrase| lower.contains(phrase)) {
        return Err(
            "A card cannot name a child, a school run, or a child's day. Benevolence never matches anyone to a child — help for a family moves inside the family, not on this board."
                .to_string(),
        );
    }
    if family == "WIRE" && lower.contains("password") {
        return Err(
            "A WIRE card cannot ask for a password. Passwords never travel on a card — the owner stays present while the work is done."
                .to_string(),
        );
    }
    Ok(())
}

/// One Benevolence board's record: its name (the board's
/// address on the Benevolence roads) and the place it stands
/// in, by tree id (COMMONS-WORLD.md §1's reconciliation:
/// declaration is how a member joins a place board; the tree
/// id is how the board is addressed \u2014 both ride the same
/// record). B1 stands one board: Crestview's.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BoardRecord {
    pub name: String,
    #[serde(default)]
    pub place_id: Option<String>,
}

fn default_boards() -> Vec<BoardRecord> {
    vec![BoardRecord {
        name: PLACE.to_string(),
        place_id: Some(crate::places::CRESTVIEW_PLACE_ID.to_string()),
    }]
}

#[derive(Default, Deserialize, Serialize)]
struct BenevolenceData {
    #[serde(default)]
    cards: Vec<Card>,
    #[serde(default)]
    acts: Vec<Act>,
    #[serde(default = "default_boards")]
    boards: Vec<BoardRecord>,
}

struct BenevolenceInner {
    data: BenevolenceData,
    standing: Vec<StandingLine>,
}

/// The outcome of a close call: the act as it now stands, and
/// the Standing lines this call minted (empty until the close
/// completes — a first key mints NOTHING).
#[derive(Debug)]
pub struct CloseOutcome {
    pub act: Act,
    pub minted: Vec<StandingLine>,
}

/// The outcome of an accept: the act, and whether this accept
/// opened the pair's Talk thread (false when it returned the
/// thread the pair already had).
#[derive(Debug)]
pub struct AcceptOutcome {
    pub act: Act,
    pub thread_opened: bool,
}

/// File-backed store for Benevolence: cards and acts in one
/// snapshot file, Standing in the append-only chain beside it.
pub struct BenevolenceStore {
    path: PathBuf,
    standing_path: PathBuf,
    inner: Mutex<BenevolenceInner>,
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

pub fn load_benevolence_store(base_dir: Option<&Path>) -> AppResult<BenevolenceStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    BenevolenceStore::load_from_paths(dir.join(BENEVOLENCE_FILE), dir.join(STANDING_FILE))
}

impl BenevolenceStore {
    pub fn load_from_paths(path: PathBuf, standing_path: PathBuf) -> AppResult<Self> {
        let data: BenevolenceData = if path.exists() {
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the benevolence store: {error}"))?
        } else {
            BenevolenceData::default()
        };
        let mut standing: Vec<StandingLine> = Vec::new();
        if standing_path.exists() {
            let text = std::fs::read_to_string(&standing_path).map_err(|error| {
                format!("Could not read {}: {error}", standing_path.display())
            })?;
            for (index, line) in text.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let parsed: StandingLine = serde_json::from_str(line).map_err(|error| {
                    format!(
                        "Could not parse standing line {} in {}: {error}",
                        index + 1,
                        standing_path.display()
                    )
                })?;
                standing.push(parsed);
            }
        }
        Ok(Self {
            path,
            standing_path,
            inner: Mutex::new(BenevolenceInner { data, standing }),
        })
    }

    fn save(&self, data: &BenevolenceData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the benevolence store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// Append one Standing line to the chain file (0600, synced
    /// before the act's close is saved, so a mint never stands
    /// behind an act that does not know it closed).
    fn append_standing(&self, line: &StandingLine) -> AppResult<()> {
        let text = serde_json::to_string(line)
            .map_err(|error| format!("Could not serialize a standing line: {error}"))?;
        let parent = self
            .standing_path
            .parent()
            .ok_or_else(|| "Invalid standing path".to_string())?;
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
        let mut options = std::fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&self.standing_path).map_err(|error| {
            format!("Could not open {}: {error}", self.standing_path.display())
        })?;
        file.write_all(format!("{text}\n").as_bytes())
            .map_err(|error| {
                format!("Could not write {}: {error}", self.standing_path.display())
            })?;
        file.sync_all().map_err(|error| {
            format!("Could not sync {}: {error}", self.standing_path.display())
        })?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(
                &self.standing_path,
                std::fs::Permissions::from_mode(0o600),
            );
        }
        Ok(())
    }

    /// Post a card to the place board. The composer validation
    /// runs first and writes nothing on a refusal (§5).
    #[allow(clippy::too_many_arguments)]
    pub fn create_card(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        board: Option<&str>,
        kind_raw: &str,
        family_raw: &str,
        gift_raw: &str,
        title: &str,
        words: &str,
        band_raw: &str,
        now: u64,
    ) -> AppResult<Card> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let board = match board {
            None => PLACE.to_string(),
            Some(place) if place.trim() == PLACE => PLACE.to_string(),
            Some(_) => {
                return Err(
                    "Benevolence has one board in this first shape: Crestview.".to_string(),
                )
            }
        };
        let kind = CardKind::parse(kind_raw)
            .ok_or_else(|| "A card is an offer or an ask.".to_string())?;
        let family = parse_family(family_raw).ok_or_else(|| {
            "A card's family is one of the ways to be benevolent: WHEELS, ROAD, ROOF & WALLS, YARD & LAND, HEAVY THINGS, TABLE, SHIFTS, STREET, WIRE, KIN, TEACHING, or OTHER."
                .to_string()
        })?;
        let gift = parse_gift(gift_raw).ok_or_else(|| {
            "A card moves in one of the three gifts: time, talent, or treasure.".to_string()
        })?;
        let band = Band::parse(band_raw).ok_or_else(|| {
            "A card's band is errand, task, or day — your honest sizing of the act.".to_string()
        })?;
        let title = title.trim().to_string();
        if title.is_empty() || title.chars().count() > TITLE_MAX_CHARS {
            return Err("A card's title is 1 to 80 letters.".to_string());
        }
        let words = words.trim().to_string();
        if words.chars().count() > WORDS_MAX_CHARS {
            return Err("A card's words are at most 2000 letters.".to_string());
        }
        // The composer's law (§5): refused in plain words, and
        // NOTHING is written.
        validate_card_text(family, &title, &words)?;
        let risky = is_risky(family, &format!("{title} {words}"));
        let card = Card {
            id: Uuid::new_v4().to_string(),
            author: caller,
            board,
            kind,
            family: family.to_string(),
            gift: gift.to_string(),
            title,
            words,
            band,
            risky,
            state: CardState::Open,
            accepted_act: None,
            created_at: now,
            closed_at: None,
        };
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        inner.data.cards.push(card.clone());
        self.save(&inner.data)?;
        Ok(card)
    }

    /// The tree id a board stands in, by the board's name:
    /// the place-room's way of answering its Benevolence slot.
    /// `None` for a board that does not stand, or one recorded
    /// without a place.
    pub fn board_place_id(&self, board: &str) -> AppResult<Option<String>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let boards = if inner.data.boards.is_empty() {
            default_boards()
        } else {
            inner.data.boards.clone()
        };
        Ok(boards
            .iter()
            .find(|record| record.name == board)
            .and_then(|record| record.place_id.clone()))
    }

    /// The member's place boards with their counts (§7): in B1
    /// the one board, with its open-card count and its whole
    /// count.
    pub fn boards(&self) -> AppResult<Vec<(String, usize, usize)>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let cards = inner
            .data
            .cards
            .iter()
            .filter(|card| card.board == PLACE)
            .count();
        let open = inner
            .data
            .cards
            .iter()
            .filter(|card| card.board == PLACE && card.state == CardState::Open)
            .count();
        Ok(vec![(PLACE.to_string(), open, cards)])
    }

    /// One board's cards, in the board's order (§4.3): unmet
    /// first, then newest. No algorithm, ever.
    pub fn board_cards(&self, place: &str) -> AppResult<Vec<Card>> {
        if place.trim() != PLACE {
            return Err("No such board.".to_string());
        }
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let mut cards: Vec<Card> = inner
            .data
            .cards
            .iter()
            .filter(|card| card.board == PLACE)
            .cloned()
            .collect();
        cards.sort_by(|a, b| {
            a.state
                .board_rank()
                .cmp(&b.state.board_rank())
                .then(b.created_at.cmp(&a.created_at))
                .then(b.id.cmp(&a.id))
        });
        Ok(cards)
    }

    pub fn card_by_id(&self, id: &str) -> AppResult<Option<Card>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        Ok(inner.data.cards.iter().find(|card| card.id == id).cloned())
    }

    pub fn act_by_id(&self, id: &str) -> AppResult<Option<Act>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        Ok(inner.data.acts.iter().find(|act| act.id == id).cloned())
    }

    /// Answer a card: the act is born, with helper and receiver
    /// DERIVED from the card's kind (see [`Act`]). Your own card
    /// refuses — you cannot answer yourself.
    pub fn answer(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        card_id: &str,
        now: u64,
    ) -> AppResult<Act> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let card = inner
            .data
            .cards
            .iter()
            .find(|card| card.id == card_id)
            .cloned()
            .ok_or_else(|| "No such card.".to_string())?;
        if card.author == caller {
            return Err("You cannot answer your own card.".to_string());
        }
        match card.state {
            CardState::Open | CardState::Answered => {}
            CardState::Accepted => return Err("This card is already accepted.".to_string()),
            CardState::Closed => return Err("This card is already closed.".to_string()),
            CardState::Withdrawn => {
                return Err("This card was withdrawn, so it cannot be answered.".to_string())
            }
        }
        let (helper, receiver) = match card.kind {
            // An ASK: the answerer helps the author.
            CardKind::Ask => (caller.clone(), card.author.clone()),
            // An OFFER: the answerer receives the author's help.
            CardKind::Offer => (card.author.clone(), caller.clone()),
        };
        let act = Act {
            id: Uuid::new_v4().to_string(),
            card_id: card.id.clone(),
            title: card.title.clone(),
            family: card.family.clone(),
            band: card.band,
            answerer: caller,
            helper,
            receiver,
            state: ActState::Open,
            close_pending_by: None,
            close_keys: Vec::new(),
            witness: None,
            third_key_form: None,
            talk_thread_id: None,
            created_at: now,
            closed_at: None,
        };
        inner.data.acts.push(act.clone());
        if let Some(card) = inner.data.cards.iter_mut().find(|card| card.id == card_id) {
            card.state = CardState::Answered;
        }
        self.save(&inner.data)?;
        Ok(act)
    }

    /// Accept an answer: the card's author only. The accept
    /// opens the pair's Talk thread (or returns the one the pair
    /// already has) — the routes speak the opening line into it
    /// when `thread_opened` is true.
    pub fn accept(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        card_id: &str,
        act_id: Option<&str>,
        now: u64,
    ) -> AppResult<AcceptOutcome> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let card = inner
            .data
            .cards
            .iter()
            .find(|card| card.id == card_id)
            .cloned()
            .ok_or_else(|| "No such card.".to_string())?;
        if card.author != caller {
            return Err("Only the person who posted this card can accept an answer.".to_string());
        }
        // Already accepted: the same act returns, thread and
        // all; a different act refuses.
        if card.state == CardState::Accepted {
            let standing = card
                .accepted_act
                .clone()
                .and_then(|id| inner.data.acts.iter().find(|act| act.id == id).cloned())
                .ok_or_else(|| "No such act.".to_string())?;
            if act_id.is_some() && act_id != Some(standing.id.as_str()) {
                return Err("This card is already accepted.".to_string());
            }
            return Ok(AcceptOutcome {
                act: standing,
                thread_opened: false,
            });
        }
        match card.state {
            CardState::Answered => {}
            CardState::Open => return Err("This card has no answer to accept yet.".to_string()),
            CardState::Closed => return Err("This card is already closed.".to_string()),
            CardState::Withdrawn => {
                return Err("This card was withdrawn, so no answer can be accepted.".to_string())
            }
            CardState::Accepted => unreachable!(),
        }
        let candidates: Vec<Act> = inner
            .data
            .acts
            .iter()
            .filter(|act| act.card_id == card_id && act.state != ActState::Closed)
            .cloned()
            .collect();
        let chosen = match act_id {
            Some(id) => candidates
                .iter()
                .find(|act| act.id == id)
                .cloned()
                .ok_or_else(|| "No such act.".to_string())?,
            None => {
                if candidates.len() == 1 {
                    candidates[0].clone()
                } else {
                    return Err(
                        "More than one answer stands — say which answer you accept.".to_string(),
                    );
                }
            }
        };
        let thread = pair_thread_id(&chosen.helper, &chosen.receiver);
        let mut opened = true;
        if let Some(act) = inner.data.acts.iter_mut().find(|act| act.id == chosen.id) {
            if act.talk_thread_id.is_some() {
                opened = false;
            }
            act.talk_thread_id = Some(thread);
        }
        if let Some(card) = inner.data.cards.iter_mut().find(|card| card.id == card_id) {
            card.state = CardState::Accepted;
            card.accepted_act = Some(chosen.id.clone());
        }
        let act = inner
            .data
            .acts
            .iter()
            .find(|act| act.id == chosen.id)
            .cloned()
            .ok_or_else(|| "No such act.".to_string())?;
        let _ = now;
        self.save(&inner.data)?;
        Ok(AcceptOutcome {
            act,
            thread_opened: opened,
        })
    }

    /// Withdraw a card: the author only, while it stands open,
    /// answered, or accepted. A closed card is the Book's, and
    /// cannot be withdrawn.
    pub fn withdraw(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        card_id: &str,
        _now: u64,
    ) -> AppResult<Card> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let card = inner
            .data
            .cards
            .iter_mut()
            .find(|card| card.id == card_id)
            .ok_or_else(|| "No such card.".to_string())?;
        if card.author != caller {
            return Err("Only the person who posted this card can withdraw it.".to_string());
        }
        match card.state {
            CardState::Open | CardState::Answered | CardState::Accepted => {}
            CardState::Closed => return Err("A closed card cannot be withdrawn.".to_string()),
            CardState::Withdrawn => {
                return Err("This card is already withdrawn.".to_string())
            }
        }
        card.state = CardState::Withdrawn;
        let card = card.clone();
        self.save(&inner.data)?;
        Ok(card)
    }

    /// THE CLOSE — the witnessing event, and the ONLY mint in
    /// the kingdom's Benevolence (§3.2). Two keys for Errand and
    /// Task: the first party's call sets `close_pending_by` and
    /// mints NOTHING; the other party's call completes it. A
    /// same-key second call completes nothing. For the Day band
    /// the third key rides as the act records it (§7): a named
    /// witness carried on either party's call
    /// (`third_key_form = "named_witness"`), or the other member
    /// of the pair (`"pair"`) — labelled in the record either
    /// way. On completion, in the same write as the Book entry:
    /// the helper mints the band, the receiver mints 3, and a
    /// named witness who is a member in their own right (and not
    /// one of the pair) mints 3.
    pub fn close_act(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        act_id: &str,
        witness: Option<&str>,
        now: u64,
    ) -> AppResult<CloseOutcome> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let witness = witness
            .map(normalize)
            .filter(|name| !name.is_empty());
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let act = inner
            .data
            .acts
            .iter()
            .find(|act| act.id == act_id)
            .cloned()
            .ok_or_else(|| "No such act.".to_string())?;
        if act.state == ActState::Closed {
            return Err("This act is already closed.".to_string());
        }
        if caller != act.helper && caller != act.receiver {
            return Err("Only the two people in this act can close it.".to_string());
        }
        // A same-key second call completes nothing (§3.2).
        if act.close_keys.contains(&caller) {
            return Ok(CloseOutcome {
                act,
                minted: Vec::new(),
            });
        }
        // A named witness rides the first call that carries one.
        let named_witness = witness.clone().or_else(|| act.witness.clone());
        let mut keys = act.close_keys.clone();
        keys.push(caller.clone());
        let both_keys = keys.contains(&act.helper) && keys.contains(&act.receiver);
        if !both_keys {
            if let Some(act) = inner.data.acts.iter_mut().find(|act| act.id == act_id) {
                act.state = ActState::ClosePending;
                act.close_pending_by = Some(caller);
                act.close_keys = keys;
                if witness.is_some() {
                    act.witness = witness;
                }
            }
            let act = inner
                .data
                .acts
                .iter()
                .find(|act| act.id == act_id)
                .cloned()
                .ok_or_else(|| "No such act.".to_string())?;
            self.save(&inner.data)?;
            return Ok(CloseOutcome {
                act,
                minted: Vec::new(),
            });
        }
        // The close completes. The Day band's third key is
        // labelled as it stood (§7).
        let (third_key_form, witness_name) = if act.band == Band::Day {
            match &named_witness {
                Some(name) => (Some("named_witness".to_string()), Some(name.clone())),
                None => (Some("pair".to_string()), None),
            }
        } else {
            (None, None)
        };
        let mut witnesses = vec![act.helper.clone(), act.receiver.clone()];
        if let Some(name) = &witness_name {
            if !witnesses.contains(name) {
                witnesses.push(name.clone());
            }
        }
        // The mint (§3.3) — helper the band, receiver 3, and a
        // named member-witness 3. The §3.5 caps stand as
        // constants above; B2 enforces them, B1 does not
        // half-enforce.
        let mut mints: Vec<(String, u64, String)> = vec![
            (
                act.helper.clone(),
                act.band.helper_amount(),
                "helper".to_string(),
            ),
            (act.receiver.clone(), RECEIVER_AMOUNT, "receiver".to_string()),
        ];
        if let (Some(name), Some(_)) = (&witness_name, &third_key_form) {
            if name != &act.helper
                && name != &act.receiver
                && accounts.member_exists(name)
            {
                mints.push((name.clone(), WITNESS_AMOUNT, "witness".to_string()));
            }
        }
        let mut minted: Vec<StandingLine> = Vec::new();
        for (member, amount, role) in mints {
            let prev_hash = inner
                .standing
                .last()
                .map(|line| line.hash.clone())
                .unwrap_or_else(|| GENESIS_HASH.to_string());
            let mut line = StandingLine {
                id: Uuid::new_v4().to_string(),
                act_id: act.id.clone(),
                member,
                amount,
                band: act.band.as_str().to_string(),
                role,
                witnesses: witnesses.clone(),
                source: "benevolence".to_string(),
                closed_at: now,
                prev_hash: prev_hash.clone(),
                hash: String::new(),
            };
            line.hash = chain_hash(&prev_hash, &standing_payload(&line));
            self.append_standing(&line)?;
            inner.standing.push(line.clone());
            minted.push(line);
        }
        if let Some(act) = inner.data.acts.iter_mut().find(|act| act.id == act_id) {
            act.state = ActState::Closed;
            act.close_pending_by = None;
            act.close_keys = keys;
            act.witness = witness_name.clone();
            act.third_key_form = third_key_form;
            act.closed_at = Some(now);
        }
        if let Some(card) = inner
            .data
            .cards
            .iter_mut()
            .find(|card| card.id == act.card_id)
        {
            if card.accepted_act.as_deref() == Some(act_id) || card.state != CardState::Closed {
                card.state = CardState::Closed;
                card.closed_at = Some(now);
            }
        }
        let act = inner
            .data
            .acts
            .iter()
            .find(|act| act.id == act_id)
            .cloned()
            .ok_or_else(|| "No such act.".to_string())?;
        self.save(&inner.data)?;
        Ok(CloseOutcome { act, minted })
    }

    /// The Book (§1.2): one member's closed acts, newest first —
    /// every act where they helped or were helped. Public by
    /// default, like the Work Records.
    pub fn book_for(&self, member: &str) -> AppResult<Vec<Act>> {
        let member = normalize(member);
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let mut acts: Vec<Act> = inner
            .data
            .acts
            .iter()
            .filter(|act| {
                act.state == ActState::Closed
                    && (act.helper == member || act.receiver == member)
            })
            .cloned()
            .collect();
        acts.reverse();
        Ok(acts)
    }

    /// MY HAND: one member's OPEN acts — every act that is not
    /// closed and whose card is not withdrawn, where the member
    /// is the helper or the receiver, newest first. This is the
    /// re-listing road's store half: after a restart the app can
    /// ask what still stands in the caller's hand, including an
    /// act born when they answered someone else's card. Closed
    /// acts are NOT here — they are the Book's business
    /// (`book_for`). Each act rides with its card's kind, which
    /// the act itself does not copy at the answer.
    pub fn mine_for(&self, member: &str) -> AppResult<Vec<(Act, CardKind)>> {
        let member = normalize(member);
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let mut acts: Vec<(Act, CardKind)> = inner
            .data
            .acts
            .iter()
            .filter(|act| {
                act.state != ActState::Closed
                    && (act.helper == member || act.receiver == member)
            })
            .filter_map(|act| {
                let card = inner
                    .data
                    .cards
                    .iter()
                    .find(|card| card.id == act.card_id)?;
                if card.state == CardState::Withdrawn {
                    return None;
                }
                Some((act.clone(), card.kind))
            })
            .collect();
        acts.reverse();
        Ok(acts)
    }

    /// One member's Standing: the total read from the ledger,
    /// and their lines, newest first.
    pub fn standing_for(&self, member: &str) -> AppResult<(u64, Vec<StandingLine>)> {
        let member = normalize(member);
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let mut lines: Vec<StandingLine> = inner
            .standing
            .iter()
            .filter(|line| line.member == member)
            .cloned()
            .collect();
        let total: u64 = lines.iter().map(|line| line.amount).sum();
        lines.reverse();
        Ok((total, lines))
    }

    /// Every Standing line, in chain order.
    pub fn all_standing(&self) -> AppResult<Vec<StandingLine>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        Ok(inner.standing.clone())
    }

    /// Whether the Standing chain as it stands verifies, link
    /// by link, over the reused chain pair.
    pub fn verify_standing(&self) -> AppResult<bool> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        Ok(verify_standing_lines(&inner.standing))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::tempdir;

    fn accounts_with(names: &[&str]) -> (tempfile::TempDir, AccountsStore) {
        let dir = tempdir().expect("tempdir");
        let store = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        for name in names {
            store.seed_account(name, 100).expect("seed");
        }
        (dir, store)
    }

    fn store() -> (tempfile::TempDir, BenevolenceStore) {
        let dir = tempdir().expect("tempdir");
        let store = BenevolenceStore::load_from_paths(
            dir.path().join("benevolence.json"),
            dir.path().join("standing.jsonl"),
        )
        .expect("store");
        (dir, store)
    }

    fn offer_brakes(store: &BenevolenceStore, accounts: &AccountsStore) -> Card {
        store
            .create_card(
                accounts,
                "knight",
                None,
                "offer",
                "WHEELS",
                "talent",
                "Brakes, batteries, alternators",
                "My driveway, your parts, Saturday.",
                "task",
                100,
            )
            .expect("offer")
    }

    /// Drive one act all the way to a completed close and
    /// return the minted lines.
    fn close_out(
        store: &BenevolenceStore,
        accounts: &AccountsStore,
        card: &Card,
        answerer: &str,
        witness: Option<&str>,
    ) -> Vec<StandingLine> {
        let act = store.answer(accounts, answerer, &card.id, 110).expect("answer");
        store
            .accept(accounts, &card.author, &card.id, Some(&act.id), 120)
            .expect("accept");
        let first = store
            .close_act(accounts, &act.helper, &act.id, witness, 130)
            .expect("first key");
        assert!(first.minted.is_empty(), "the first key mints nothing");
        assert_eq!(first.act.state, ActState::ClosePending);
        let second = store
            .close_act(accounts, &act.receiver, &act.id, None, 140)
            .expect("second key");
        second.minted
    }

    #[test]
    fn the_lifecycle_derives_helper_and_receiver_for_an_offer() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let card = offer_brakes(&store, &accounts);
        assert_eq!(card.state, CardState::Open);
        assert!(!card.risky);
        // For an OFFER, the answerer receives the author's help.
        let act = store.answer(&accounts, "dame", &card.id, 110).expect("answer");
        assert_eq!(act.helper, "knight");
        assert_eq!(act.receiver, "dame");
        assert_eq!(act.answerer, "dame");
        let accepted = store
            .accept(&accounts, "knight", &card.id, Some(&act.id), 120)
            .expect("accept");
        assert!(accepted.thread_opened);
        assert_eq!(
            accepted.act.talk_thread_id.as_deref(),
            Some("dame:knight")
        );
        // A second accept returns the same thread, unopened.
        let again = store
            .accept(&accounts, "knight", &card.id, Some(&act.id), 121)
            .expect("accept again");
        assert!(!again.thread_opened);
        assert_eq!(again.act.talk_thread_id, accepted.act.talk_thread_id);
    }

    #[test]
    fn the_lifecycle_derives_helper_and_receiver_for_an_ask() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let card = store
            .create_card(
                &accounts,
                "dame",
                None,
                "ask",
                "WHEELS",
                "time",
                "Brakes grinding",
                "Can anyone look before I pay a shop to look?",
                "task",
                100,
            )
            .expect("ask");
        // For an ASK, the answerer helps the author.
        let act = store.answer(&accounts, "knight", &card.id, 110).expect("answer");
        assert_eq!(act.helper, "knight");
        assert_eq!(act.receiver, "dame");
    }

    #[test]
    fn two_keys_close_and_mint_the_band_and_the_receivers_three() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let card = offer_brakes(&store, &accounts);
        let minted = close_out(&store, &accounts, &card, "dame", None);
        assert_eq!(minted.len(), 2);
        let helper = &minted[0];
        assert_eq!(helper.member, "knight");
        assert_eq!(helper.amount, 9, "a Task mints the helper 9");
        assert_eq!(helper.role, "helper");
        assert_eq!(helper.band, "task");
        assert_eq!(helper.source, "benevolence");
        assert_eq!(helper.witnesses, vec!["knight".to_string(), "dame".to_string()]);
        assert_eq!(helper.prev_hash, GENESIS_HASH);
        let receiver = &minted[1];
        assert_eq!(receiver.member, "dame");
        assert_eq!(receiver.amount, 3, "the receiver mints 3");
        assert_eq!(receiver.role, "receiver");
        assert_eq!(receiver.prev_hash, helper.hash);
        // The totals read back from the ledger.
        let (knight_total, _) = store.standing_for("knight").expect("standing");
        let (dame_total, _) = store.standing_for("dame").expect("standing");
        assert_eq!(knight_total, 9);
        assert_eq!(dame_total, 3);
        // The Book shows the act to both parties.
        assert_eq!(store.book_for("knight").expect("book").len(), 1);
        assert_eq!(store.book_for("dame").expect("book").len(), 1);
        // The chain verifies, and the card stands closed.
        assert!(store.verify_standing().expect("verify"));
        assert_eq!(
            store.card_by_id(&card.id).expect("card").expect("card").state,
            CardState::Closed
        );
        // Both files rest at 0600.
        let dir = store.path.parent().expect("dir").to_path_buf();
        for name in [BENEVOLENCE_FILE, STANDING_FILE] {
            let mode = std::fs::metadata(dir.join(name))
                .expect("metadata")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "{name} must rest at 0600");
        }
    }

    #[test]
    fn a_same_key_second_call_completes_nothing() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let card = offer_brakes(&store, &accounts);
        let act = store.answer(&accounts, "dame", &card.id, 110).expect("answer");
        store
            .accept(&accounts, "knight", &card.id, Some(&act.id), 120)
            .expect("accept");
        let first = store
            .close_act(&accounts, "knight", &act.id, None, 130)
            .expect("first");
        assert_eq!(first.act.state, ActState::ClosePending);
        assert_eq!(first.act.close_pending_by.as_deref(), Some("knight"));
        let again = store
            .close_act(&accounts, "knight", &act.id, None, 131)
            .expect("same key");
        assert_eq!(again.act.state, ActState::ClosePending);
        assert!(again.minted.is_empty());
        assert!(store.all_standing().expect("standing").is_empty());
        // A stranger cannot close it at all.
        let (_a2, accounts2) = accounts_with(&["knight", "dame", "sage"]);
        let _ = accounts2;
        let err = store
            .close_act(&accounts, "mallory", &act.id, None, 132)
            .unwrap_err();
        assert_eq!(err, "Only the two people in this act can close it.");
    }

    #[test]
    fn errand_mints_three_and_three() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "WHEELS",
                "time",
                "Jump box and cables",
                "Near the school till 6.",
                "errand",
                100,
            )
            .expect("errand");
        let minted = close_out(&store, &accounts, &card, "dame", None);
        assert_eq!(minted.len(), 2);
        assert_eq!(minted[0].amount, 3);
        assert_eq!(minted[1].amount, 3);
    }

    #[test]
    fn a_day_close_with_a_named_witness_mints_the_witness_three() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_s, store) = store();
        let card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "HEAVY THINGS",
                "time",
                "The whole move",
                "Truck and two backs, all day Saturday.",
                "day",
                100,
            )
            .expect("day card");
        let minted = close_out(&store, &accounts, &card, "dame", Some("sage"));
        assert_eq!(minted.len(), 3);
        assert_eq!(minted[0].amount, 33, "a Day mints the helper 33");
        assert_eq!(minted[1].amount, 3);
        let witness = &minted[2];
        assert_eq!(witness.member, "sage");
        assert_eq!(witness.amount, 3);
        assert_eq!(witness.role, "witness");
        let act = store
            .act_by_id(&minted[0].act_id)
            .expect("act")
            .expect("act");
        assert_eq!(act.third_key_form.as_deref(), Some("named_witness"));
        assert_eq!(act.witness.as_deref(), Some("sage"));
        assert_eq!(
            minted[0].witnesses,
            vec!["knight".to_string(), "dame".to_string(), "sage".to_string()]
        );
    }

    #[test]
    fn a_day_close_without_a_witness_labels_the_pair_as_third_key() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "YARD & LAND",
                "time",
                "Storm cleanup, the whole day",
                "Chainsaw and a free Saturday after the storm.",
                "day",
                100,
            )
            .expect("day card");
        let minted = close_out(&store, &accounts, &card, "dame", None);
        assert_eq!(minted.len(), 2, "no witness mint without a witness");
        let act = store
            .act_by_id(&minted[0].act_id)
            .expect("act")
            .expect("act");
        assert_eq!(act.third_key_form.as_deref(), Some("pair"));
        assert_eq!(minted[0].amount, 33);
    }

    #[test]
    fn the_composer_refusals_write_nothing() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        // A home address in the words.
        let err = store
            .create_card(
                &accounts,
                "knight",
                None,
                "ask",
                "WHEELS",
                "time",
                "Car won't start",
                "Come to 123 Main Street and jump it.",
                "errand",
                100,
            )
            .unwrap_err();
        assert!(err.contains("never carries a home address"), "{err}");
        // A ZIP code standing alone.
        let err = store
            .create_card(
                &accounts,
                "knight",
                None,
                "ask",
                "TABLE",
                "treasure",
                "Two dinners",
                "Home from hospital Thursday, 32536.",
                "errand",
                100,
            )
            .unwrap_err();
        assert!(err.contains("never carries a home address"), "{err}");
        // A card naming a child.
        let err = store
            .create_card(
                &accounts,
                "knight",
                None,
                "ask",
                "KIN",
                "time",
                "Sit with my child",
                "Someone to watch my child during my shift.",
                "task",
                100,
            )
            .unwrap_err();
        assert!(err.contains("cannot name a child"), "{err}");
        // A WIRE card asking for a password.
        let err = store
            .create_card(
                &accounts,
                "knight",
                None,
                "ask",
                "WIRE",
                "talent",
                "Locked out",
                "Send me your password and I will fix it.",
                "errand",
                100,
            )
            .unwrap_err();
        assert!(err.contains("cannot ask for a password"), "{err}");
        // Nothing was written by any of them.
        let (_place, _open, total) = &store.boards().expect("boards")[0];
        assert_eq!(*total, 0);
        assert!(store.board_cards(PLACE).expect("board").is_empty());
    }

    #[test]
    fn risky_work_is_labelled_never_refused() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "ROOF & WALLS",
                "talent",
                "I can patch a roof",
                "Ladder and tools, lent with the hands attached.",
                "task",
                100,
            )
            .expect("risky card posts");
        assert!(card.risky, "roof work is labelled risky");
        let view = card_json(&card);
        assert_eq!(view["risky"], json!(true));
        assert!(view["risk_note"].as_str().expect("note").contains("never certifies"));
        let brakes = offer_brakes(&store, &accounts);
        assert!(!brakes.risky);
    }

    #[test]
    fn family_accounts_are_refused_at_every_road_the_store_holds() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "kid"]);
        accounts.set_family("kid", true, 100).expect("mark family");
        let (_s, store) = store();
        let card = offer_brakes(&store, &accounts);
        let act = store.answer(&accounts, "dame", &card.id, 110).expect("answer");
        // Create.
        let err = store
            .create_card(
                &accounts,
                "kid",
                None,
                "offer",
                "TABLE",
                "time",
                "Cookies",
                "I baked too many.",
                "errand",
                100,
            )
            .unwrap_err();
        assert_eq!(err, FAMILY_WORDS);
        // Answer.
        let other = store
            .create_card(
                &accounts,
                "dame",
                None,
                "offer",
                "TABLE",
                "time",
                "Soup",
                "I cooked too much on Sunday.",
                "errand",
                100,
            )
            .expect("dame card");
        let err = store.answer(&accounts, "kid", &other.id, 110).unwrap_err();
        assert_eq!(err, FAMILY_WORDS);
        // Accept (as a would-be author the kid cannot be, the
        // gate fires before the authorship check).
        let err = store
            .accept(&accounts, "kid", &card.id, Some(&act.id), 120)
            .unwrap_err();
        assert_eq!(err, FAMILY_WORDS);
        // Close.
        let err = store
            .close_act(&accounts, "kid", &act.id, None, 130)
            .unwrap_err();
        assert_eq!(err, FAMILY_WORDS);
        // Withdraw.
        let err = store.withdraw(&accounts, "kid", &card.id, 130).unwrap_err();
        assert_eq!(err, FAMILY_WORDS);
    }

    #[test]
    fn own_card_refuses_and_the_board_orders_unmet_first_then_newest() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let first = offer_brakes(&store, &accounts);
        let err = store.answer(&accounts, "knight", &first.id, 105).unwrap_err();
        assert_eq!(err, "You cannot answer your own card.");
        let second = store
            .create_card(
                &accounts,
                "dame",
                None,
                "ask",
                "TABLE",
                "treasure",
                "Two dinners",
                "Home from hospital Thursday.",
                "errand",
                110,
            )
            .expect("second");
        store.answer(&accounts, "dame", &first.id, 120).expect("answer first");
        let board = store.board_cards(PLACE).expect("board");
        // The unmet ask stands before the answered offer.
        assert_eq!(board[0].id, second.id);
        assert_eq!(board[1].id, first.id);
        let boards = store.boards().expect("boards");
        assert_eq!(boards, vec![(PLACE.to_string(), 1, 2)]);
    }

    #[test]
    fn the_chain_detects_tampering() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let card = offer_brakes(&store, &accounts);
        close_out(&store, &accounts, &card, "dame", None);
        let mut lines = store.all_standing().expect("lines");
        assert!(verify_standing_lines(&lines));
        lines[0].amount = 900;
        assert!(!verify_standing_lines(&lines), "a changed amount breaks the chain");
        // And on disk: flip a digit in the file and the reloaded
        // chain no longer verifies.
        let path = store.standing_path.clone();
        let text = std::fs::read_to_string(&path).expect("read");
        let tampered = text.replacen("\"amount\":9", "\"amount\":8", 1);
        assert_ne!(text, tampered);
        std::fs::write(&path, tampered).expect("write");
        let reloaded = BenevolenceStore::load_from_paths(store.path.clone(), path)
            .expect("reload");
        assert!(!reloaded.verify_standing().expect("verify"));
    }

    #[test]
    fn the_caps_stand_as_constants_for_b2() {
        // §3.5 in B1: named, not enforced (see the module doc).
        assert_eq!(WEEKLY_MINT_CAP, 99);
        assert_eq!(PAIR_FULL_WEIGHT_CLOSES, 3);
        assert_eq!(PAIR_UNLOCK_OTHER_MEMBERS, 3);
        assert_eq!(Band::Errand.helper_amount(), 3);
        assert_eq!(Band::Task.helper_amount(), 9);
        assert_eq!(Band::Day.helper_amount(), 33);
        assert_eq!(RECEIVER_AMOUNT, 3);
        assert_eq!(WITNESS_AMOUNT, 3);
    }

    #[test]
    fn mine_lists_open_acts_for_both_parties_and_only_them() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_s, store) = store();
        let card = offer_brakes(&store, &accounts);
        // Nothing stands before an answer.
        assert!(store.mine_for("knight").expect("mine").is_empty());
        assert!(store.mine_for("dame").expect("mine").is_empty());
        let act = store.answer(&accounts, "dame", &card.id, 110).expect("answer");
        // The answered act stands in BOTH parties' mine — the
        // answerer (dame, the receiver on an offer) and the
        // author (knight, the helper) — and in no one else's.
        for member in ["knight", "dame"] {
            let mine = store.mine_for(member).expect("mine");
            assert_eq!(mine.len(), 1, "{member}");
            let (found, kind) = &mine[0];
            assert_eq!(found.id, act.id);
            assert_eq!(kind.as_str(), "offer");
            assert_eq!(found.state, ActState::Open);
        }
        assert!(store.mine_for("sage").expect("mine").is_empty());
        // The wire shape names the other party and the role.
        let dame_view = mine_json(&act, CardKind::Offer, "dame");
        assert_eq!(dame_view["other"], "knight");
        assert_eq!(dame_view["role"], "receiver");
        assert_eq!(dame_view["kind"], "offer");
        assert_eq!(dame_view["family"], "WHEELS");
        assert_eq!(dame_view["band"], "task");
        assert_eq!(dame_view["state"], "open");
        assert_eq!(dame_view["close_pending_by"], Value::Null);
        let knight_view = mine_json(&act, CardKind::Offer, "knight");
        assert_eq!(knight_view["other"], "dame");
        assert_eq!(knight_view["role"], "helper");
    }

    #[test]
    fn mine_shows_a_close_pending_act_and_who_holds_the_key() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_s, store) = store();
        // A Day card, so the witness facts ride too.
        let card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "YARD & LAND",
                "time",
                "A full day clearing the back lot",
                "Bring gloves; I have the tools.",
                "day",
                100,
            )
            .expect("day offer");
        let act = store.answer(&accounts, "dame", &card.id, 110).expect("answer");
        store
            .accept(&accounts, "knight", &card.id, Some(&act.id), 120)
            .expect("accept");
        let first = store
            .close_act(&accounts, "dame", &act.id, Some("sage"), 130)
            .expect("first key");
        assert_eq!(first.act.state, ActState::ClosePending);
        // Both parties still hold the act in mine, pending, and
        // the view says who turned the first key and which
        // witness name rides so far.
        for member in ["knight", "dame"] {
            let mine = store.mine_for(member).expect("mine");
            assert_eq!(mine.len(), 1, "{member}");
            let view = mine_json(&mine[0].0, mine[0].1, member);
            assert_eq!(view["state"], "close_pending");
            assert_eq!(view["close_pending_by"], "dame");
            assert_eq!(view["witness"], "sage");
            // The third key's form is labelled only at the close.
            assert_eq!(view["third_key_form"], Value::Null);
        }
        // The close completes: the act leaves BOTH mines and
        // stands in the Book instead.
        store
            .close_act(&accounts, "knight", &act.id, None, 140)
            .expect("second key");
        assert!(store.mine_for("knight").expect("mine").is_empty());
        assert!(store.mine_for("dame").expect("mine").is_empty());
        let book = store.book_for("dame").expect("book");
        assert_eq!(book.len(), 1);
        assert_eq!(book[0].id, act.id);
        assert_eq!(book[0].third_key_form.as_deref(), Some("named_witness"));
        assert_eq!(book[0].witness.as_deref(), Some("sage"));
    }

    #[test]
    fn mine_never_shows_a_withdrawn_cards_act() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let card = offer_brakes(&store, &accounts);
        store.answer(&accounts, "dame", &card.id, 110).expect("answer");
        assert_eq!(store.mine_for("dame").expect("mine").len(), 1);
        store.withdraw(&accounts, "knight", &card.id, 120).expect("withdraw");
        assert!(store.mine_for("knight").expect("mine").is_empty());
        assert!(store.mine_for("dame").expect("mine").is_empty());
    }

    #[test]
    fn work_records_still_carry_no_standing() {
        // The cross-check (§3.1/§4.1.1): Benevolence is a source
        // of the one score; paid work's records are a list of
        // acts, never a score. Minting here must not leak a
        // standing field into the work module's shape.
        let dir = tempdir().expect("tempdir");
        let work = crate::work::WorkStore::load_from_paths(
            dir.path().join("work.json"),
            dir.path().join("work-records.jsonl"),
        )
        .expect("work store");
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let post = work
            .create_post(
                &accounts,
                "knight",
                "need",
                "Print shirts",
                "",
                "40 dollars",
                "",
                "",
                100,
            )
            .expect("post");
        work.take(&accounts, &post.id, "dame", 110).expect("take");
        work.close(&accounts, &post.id, "knight", None, 120)
            .expect("one key");
        let done = work
            .close(&accounts, &post.id, "dame", None, 130)
            .expect("two keys");
        let record = done.record.expect("record");
        let view = crate::work::record_json(&record);
        let object = view.as_object().expect("object");
        assert!(!object.contains_key("standing"), "no standing on a work record");
        assert!(!object.contains_key("amount"), "no amount on a work record");
    }
}
