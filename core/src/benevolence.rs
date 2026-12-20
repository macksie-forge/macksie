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
//! THE CAPS (§3.5) ARE ENFORCED (B2): the weekly mint cap, the
//! reciprocal-pair cap, the cluster discount, and the Round
//! Table's mint suspension (§3.5.6) all stand guard at the
//! completing close, in that order after the suspension itself.
//! Every candidate mint still appends exactly one Standing line;
//! a guard may rest its amount to 0 (or clamp it to the week's
//! headroom), and every mint — rested or not — leaves a
//! [`MintNote`] on the act saying in plain words what stood.
//! Sybil resistance is UNSOLVED by design (BENEVOLENCE.md §8) —
//! the guards raise the cost of farming; no stronger claim is
//! made anywhere here.
//!
//! THE THIRD KEY (§3.2, §7): a true independent witness stands
//! on any band's close when a party names one — the third key
//! is a named witness carried on the close — and the act's
//! record LABELS which form it took (`third_key_form`: "pair"
//! or "named_witness"). The pair form remains the Day band's
//! alone: an unwitnessed Day close still needs its third key
//! and takes it from the pair. A named witness who is a member
//! in their own right, and not one of the pair, mints the
//! witness's 3.
//!
//! HEARTHS (§6, B3): an org gets no account — it gets a
//! HEARTH, a named presence on a place board kept by a member
//! who answers for it. A hearth is raised by its steward on a
//! board that already stands, starts UNPROVEN, and becomes
//! PROVEN when a second member — neither the steward nor the
//! steward's inviter — witnesses a visit on the record. Its
//! cards are ordinary cards wearing the hearth's name, with
//! the steward as contact: the answerer always works them and
//! the steward always receives, whatever the card's kind. A
//! hearth holds no score and no money — its closes mint only
//! to the members who work them: the helper's band, and on a
//! SHIFTS act the steward's witness 3 (the steward witnesses
//! the shift, §2.7); the receiver candidate an ordinary act
//! carries never stands for the org. A steward who is also
//! the only volunteer cannot self-witness: with no distinct
//! named witness the close stands unwitnessed and mints
//! nothing. The Table can mark a hearth FALLEN — its Open and
//! Answered cards stop, its history stays readable, and any
//! member may raise the org again under a new steward.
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
    collections::HashSet,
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

/// The default life of a card, in days (§4.2: every card
/// carries an expiry). The Rule of 3s governs defaults (§3.3):
/// a card posted without a chosen expiry stands for 33 days.
pub const DEFAULT_EXPIRY_DAYS: u64 = 33;

/// The plain words an answer, accept, or withdraw on a
/// composted card is refused with (§4.3).
pub const COMPOSTED_WORDS: &str =
    "This card has composted — its time ran out unfilled. It can be posted again, narrower.";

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

/// §3.5 cap, ENFORCED at the close (B2): a member's Benevolence
/// mint is capped per rolling week at 99 — three Days' worth.
/// Acts beyond the cap are recorded in the Book at full honor
/// and zero additional mint; a mint that only partly fits mints
/// the part that fits.
pub const WEEKLY_MINT_CAP: u64 = 99;
/// §3.5 cap, ENFORCED at the close (B2): two members closing
/// acts for each other mint at full weight for the first 3
/// closes; beyond that the pair's mutual closes mint zero until
/// each has closed acts with 3 other members.
pub const PAIR_FULL_WEIGHT_CLOSES: u64 = 3;
/// The other-members count of the pair rule above (§3.5).
pub const PAIR_UNLOCK_OTHER_MEMBERS: u64 = 3;

/// The rolling window of the weekly cap (§3.5.3): seven days,
/// in seconds.
pub const WEEK_SECONDS: u64 = 604_800;

/// The plain words of a mint rested by the pair rule (§3.5.2).
pub const PAIR_REST_WORDS: &str = "Mint rested by the pair rule. Three closes for each other already stand at full weight; the mint wakes when each of you has closed acts with three other members.";
/// The plain words of a mint rested whole at the week's cap
/// (§3.5.3).
pub const WEEK_FULL_REST_WORDS: &str =
    "Mint rested at the week's cap. Ninety-nine already stand in this member's week.";
/// The plain words of a mint rested in part at the week's cap
/// (§3.5.3).
pub const WEEK_PARTIAL_REST_WORDS: &str = "Mint rested in part at the week's cap of ninety-nine.";
/// The plain words of a mint rested by a Round Table suspension
/// (§3.5.6).
pub const SUSPENSION_REST_WORDS: &str =
    "Mint rested. The Round Table has suspended this member's mint pending a panel.";
/// The plain words of a witness mint rested by the cluster
/// discount (§3.5.4).
pub const CLUSTER_REST_WORDS: &str = "Mint rested. The witnesses on this close are a closed circle; a stranger's witness counts, a circle's is rested.";

/// The plain words of a hearth-act mint rested whole by the
/// no-self-witness rule (§6.2, B3): a steward who is also the
/// only volunteer cannot witness their own shift, and with no
/// other member's witness standing, the close mints nothing.
pub const UNWITNESSED_REST_WORDS: &str = "This close stands unwitnessed: a steward cannot witness their own shift, and no other member's witness stands on it. The act is recorded; nothing minted.";

pub const GIFT_ALREADY_LIT_WORDS: &str = "This gift already stands turned outward on the board.";
pub const GIFT_NOT_LIT_WORDS: &str = "This gift is not turned outward. It is resting.";
pub const GIFT_NO_WORDS_WORDS: &str =
    "This gift has no words to turn outward. The words are the answer you gave at the door.";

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
    Composted,
}

impl CardState {
    pub fn as_str(&self) -> &'static str {
        match self {
            CardState::Open => "open",
            CardState::Answered => "answered",
            CardState::Accepted => "accepted",
            CardState::Closed => "closed",
            CardState::Withdrawn => "withdrawn",
            CardState::Composted => "composted",
        }
    }

    /// The board's order rank (§4.3): unmet first. Composted
    /// cards never stand on the board at all — they are read
    /// from the board's compost list — so their rank is never
    /// compared; it stands last for completeness.
    fn board_rank(&self) -> u8 {
        match self {
            CardState::Open => 0,
            CardState::Answered => 1,
            CardState::Accepted => 2,
            CardState::Closed => 3,
            CardState::Withdrawn => 4,
            CardState::Composted => 5,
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

/// Where a hearth stands (§6.2, B3): raised UNPROVEN, PROVEN
/// by another member's visit, FALLEN by the Round Table.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HearthState {
    Unproven,
    Proven,
    Fallen,
}

impl HearthState {
    pub fn as_str(&self) -> &'static str {
        match self {
            HearthState::Unproven => "unproven",
            HearthState::Proven => "proven",
            HearthState::Fallen => "fallen",
        }
    }
}

/// One hearth (§6.1, B3): a real local org's named presence on
/// a place board, kept by a member who answers for it. An org
/// gets NO account — the hearth is a record on the board, held
/// by its steward. A hearth holds no score and no money: it
/// has no money fields and no mint of its own; its cards mint
/// Standing only to the members who work them (§6.2).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Hearth {
    pub id: String,
    /// The place board the hearth stands on, in the board's
    /// canonical spelling.
    pub place: String,
    /// The org's real name.
    pub name: String,
    /// The org's rough where: a neighborhood name, never an
    /// address (§6.2).
    pub neighborhood: String,
    /// What the org does, in the steward's words.
    pub about: String,
    /// The member who raised the hearth and answers for it.
    pub steward: String,
    pub state: HearthState,
    pub raised_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proven_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proven_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallen_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallen_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallen_reason: Option<String>,
}

pub fn hearth_json(hearth: &Hearth) -> Value {
    json!({
        "id": hearth.id,
        "place": hearth.place,
        "name": hearth.name,
        "neighborhood": hearth.neighborhood,
        "about": hearth.about,
        "steward": hearth.steward,
        "state": hearth.state.as_str(),
        "raised_at": hearth.raised_at,
        "proven_by": hearth.proven_by,
        "proven_at": hearth.proven_at,
        "fallen_by": hearth.fallen_by,
        "fallen_at": hearth.fallen_at,
        "fallen_reason": hearth.fallen_reason,
    })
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
    /// The hearth this card wears, when it stands for one
    /// (§6.2, B3): the hearth's id. Serde-defaulted and omitted
    /// when absent — a card written before B3, and every
    /// ordinary member card, carries no hearth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hearth: Option<String>,
    /// When this card composts if it stands unfilled (§4.2),
    /// as a unix time. Serde-defaulted: a card written before
    /// B2 carries no expiry and never composts.
    #[serde(default)]
    pub expires_at: Option<u64>,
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

pub fn card_json(card: &Card, hearth: Option<&Hearth>) -> Value {
    json!({
        "id": card.id,
        "author": card.author,
        "board": card.board,
        "hearth": match (&card.hearth, hearth) {
            (Some(_), Some(hearth)) => json!({
                "id": hearth.id,
                "name": hearth.name,
                "state": hearth.state.as_str(),
            }),
            _ => Value::Null,
        },
        "kind": card.kind.as_str(),
        "family": card.family,
        "gift": card.gift,
        "title": card.title,
        "words": card.words,
        "band": card.band.as_str(),
        "risky": card.risky,
        "risk_note": if card.risky { Value::String(RISKY_WORDS.to_string()) } else { Value::Null },
        "state": card.state.as_str(),
        "expires_at": card.expires_at,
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
    /// The hearth the act's card wore, when it wore one (§6.2,
    /// B3): the hearth's id, and its name copied at the answer
    /// so the Book reads whole without the card or the hearth
    /// beside it. Serde-defaulted: an act written before B3
    /// carries no hearth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hearth: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hearth_name: Option<String>,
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
    /// The named witness, when the close carried one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub witness: Option<String>,
    /// Which form the third key took (§3.2, §7): "pair"
    /// (the other member of the pair, the Day band's alone) or
    /// "named_witness". None until an act closes with a form:
    /// a Day act always carries one, an Errand/Task act only
    /// when a witness was named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub third_key_form: Option<String>,
    /// The pair's Talk thread, opened (or returned) at the
    /// accept: Talk threads are pairs, so the id names the pair,
    /// sorted, and the same accept always returns the same id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talk_thread_id: Option<String>,
    /// The §3.5 guards' record of this act's mint (B2): one
    /// note per minted line, in mint order, recorded at the
    /// completing close. Empty until the act closes.
    #[serde(default)]
    pub mint_notes: Vec<MintNote>,
    /// The cluster discount's visibility (§3.5.4): whether the
    /// witness graph around a close's named witness stood
    /// as a closed circle, counting this act. Set only when a
    /// named member-witness stands on a close; None else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub witness_cluster_closed: Option<bool>,
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<u64>,
}

/// One mint's guard record (§3.5, B2): the member and role the
/// line was minted for, the full band `amount` it would have
/// carried, what actually `minted`, and — when a guard rested
/// it — which guard (`rest`: "pair" | "week" | "suspension" |
/// "cluster") and the plain `words` the Book shows. An unrested
/// mint carries `rest: None` and empty words.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct MintNote {
    pub member: String,
    pub role: String,
    pub amount: u64,
    pub minted: u64,
    #[serde(default)]
    pub rest: Option<String>,
    #[serde(default)]
    pub words: String,
}

pub fn mint_note_json(note: &MintNote) -> Value {
    json!({
        "member": note.member,
        "role": note.role,
        "amount": note.amount,
        "minted": note.minted,
        "rest": note.rest,
        "words": note.words,
    })
}

/// One Round Table mint suspension (§3.5.6): the Table may
/// suspend a member's *mint* pending a panel — their Book keeps
/// recording; the score pauses. The record stands from `at`
/// until it is lifted (`lifted_at`); a suspension stands at
/// time t iff `at <= t && (lifted_at is none || lifted_at > t)`.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct MintSuspension {
    pub member: String,
    pub by: String,
    pub reason: String,
    pub at: u64,
    #[serde(default)]
    pub lifted_by: Option<String>,
    #[serde(default)]
    pub lifted_at: Option<u64>,
}

impl MintSuspension {
    /// Whether this suspension stands at time `t`.
    pub fn stands_at(&self, t: u64) -> bool {
        self.at <= t && self.lifted_at.map(|lifted| lifted > t).unwrap_or(true)
    }
}

pub fn suspension_json(suspension: &MintSuspension) -> Value {
    json!({
        "member": suspension.member,
        "by": suspension.by,
        "reason": suspension.reason,
        "at": suspension.at,
        "lifted_by": suspension.lifted_by,
        "lifted_at": suspension.lifted_at,
        "standing": suspension.lifted_at.is_none(),
    })
}

/// One pattern (§6.3): a member's marking of one of their own
/// completed acts as a pattern for the kingdom's knowledge
/// commons, with the short note of how they did it. A pattern
/// is signed by its writer (`author`) and mints NOTHING (§3.4:
/// no act pays twice).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Pattern {
    pub id: String,
    pub act_id: String,
    pub author: String,
    pub note: String,
    pub created_at: u64,
    /// The hearth the marked act wore, when it wore one
    /// (§6.3, B3 — hearths accumulate patterns too): the
    /// hearth's id and its name, copied from the act at the
    /// mark. Serde-defaulted: a pattern written before B3
    /// carries no hearth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hearth: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hearth_name: Option<String>,
}

/// A pattern's wire shape: the pattern's own facts, with the
/// act's title, family, and band read off the act it marks.
pub fn pattern_json(pattern: &Pattern, act: &Act) -> Value {
    json!({
        "id": pattern.id,
        "act_id": pattern.act_id,
        "author": pattern.author,
        "title": act.title,
        "family": act.family,
        "band": act.band.as_str(),
        "hearth": match (&pattern.hearth, &pattern.hearth_name) {
            (Some(id), Some(name)) => json!({ "id": id, "name": name }),
            _ => Value::Null,
        },
        "note": pattern.note,
        "created_at": pattern.created_at,
    })
}

/// One standing offer-in-waiting record (§1.3, §2.4): a member's
/// gift turned outward. Presence = the gift was lit; the EFFECTIVE
/// state derives from the card it names.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct GiftOffer {
    pub member: String,
    pub gift: String,
    pub card_id: String,
    pub lit_at: u64,
}

fn gift_is_live(card: Option<&Card>) -> bool {
    matches!(
        card.map(|c| c.state),
        Some(CardState::Open) | Some(CardState::Answered) | Some(CardState::Accepted)
    )
}

pub fn gift_offer_json(offer: &GiftOffer, card: Option<&Card>) -> Value {
    let lit = gift_is_live(card);
    json!({
        "gift": offer.gift,
        "state": if lit { "lit" } else { "rested" },
        "card": card.map(|card| card_json(card, None)),
        "lit_at": if lit { Value::from(offer.lit_at) } else { Value::Null },
    })
}

pub fn gift_entry_json(
    gift: &str,
    label: &str,
    answer: Option<&str>,
    reading: &(Option<GiftOffer>, Option<Card>),
) -> Value {
    let (offer, card) = reading;
    let (state, card_v, lit_at) = match offer {
        Some(o) => {
            let v = gift_offer_json(o, card.as_ref());
            (
                v["state"].as_str().unwrap_or("rested").to_string(),
                v["card"].clone(),
                v["lit_at"].clone(),
            )
        }
        None => ("rested".to_string(), Value::Null, Value::Null),
    };
    json!({
        "gift": gift,
        "label": label,
        "answer": answer,
        "state": state,
        "card": card_v,
        "lit_at": lit_at,
    })
}

pub fn act_json(act: &Act) -> Value {
    json!({
        "id": act.id,
        "card_id": act.card_id,
        "title": act.title,
        "family": act.family,
        "band": act.band.as_str(),
        "hearth": match (&act.hearth, &act.hearth_name) {
            (Some(id), Some(name)) => json!({ "id": id, "name": name }),
            _ => Value::Null,
        },
        "answerer": act.answerer,
        "helper": act.helper,
        "receiver": act.receiver,
        "state": act.state.as_str(),
        "close_pending_by": act.close_pending_by,
        "close_keys": act.close_keys,
        "witness": act.witness,
        "third_key_form": act.third_key_form,
        "talk_thread_id": act.talk_thread_id,
        "mint_notes": act.mint_notes.iter().map(mint_note_json).collect::<Vec<_>>(),
        "witness_cluster_closed": act.witness_cluster_closed,
        "created_at": act.created_at,
        "closed_at": act.closed_at,
    })
}

/// One open act as MY HAND reads it (the `/mine` answer's
/// entry): the act's own facts, the card's kind, the other
/// party's name, and the caller's role in the act — `helper`
/// when the caller is the act's helper, `receiver` when they
/// receive. An act's witness facts ride as they stand:
/// `witness` is the named witness carried on a close key so
/// far (or at the close), and `third_key_form` is set only
/// once an act has closed with a form — an open act answers null for it.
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

// ── The §3.5 guards' arithmetic (B2) ─────────────────────────
//
// The guards read the witness graph the ledger already is:
// prior Standing lines, grouped by act (one act's lines are
// consecutive, in ledger order). Participants of an act are the
// union of its lines' members and their witness lists.

/// Prior lines grouped by act, in ledger order.
fn act_groups(lines: &[StandingLine]) -> Vec<Vec<&StandingLine>> {
    let mut groups: Vec<Vec<&StandingLine>> = Vec::new();
    for line in lines {
        match groups.last_mut() {
            Some(group)
                if group.first().map(|first| first.act_id.as_str())
                    == Some(line.act_id.as_str()) =>
            {
                group.push(line)
            }
            _ => groups.push(vec![line]),
        }
    }
    groups
}

/// One act's participants: every name its lines carry, as a
/// member or in a witness list.
fn group_participants(group: &[&StandingLine]) -> HashSet<String> {
    let mut participants = HashSet::new();
    for line in group {
        participants.insert(line.member.clone());
        for witness in &line.witnesses {
            participants.insert(witness.clone());
        }
    }
    participants
}

/// A member's partners across the grouped prior acts: everyone
/// who stands in an act the member stands in, minus the member.
fn partners_of(groups: &[Vec<&StandingLine>], member: &str) -> HashSet<String> {
    let mut partners = HashSet::new();
    for group in groups {
        let participants = group_participants(group);
        if participants.iter().any(|name| name == member) {
            partners.extend(participants);
        }
    }
    partners.remove(member);
    partners
}

/// The reciprocal-pair rule (§3.5.2), replayed over the prior
/// ledger for the pair {a, b}: the pair's mutual closes mint at
/// full weight for the first [`PAIR_FULL_WEIGHT_CLOSES`]; beyond
/// that the pair is capped until each side has closed acts with
/// [`PAIR_UNLOCK_OTHER_MEMBERS`] other members, which wakes the
/// mint again. True when the pair stands rested for a new close.
fn pair_is_rested(prior: &[StandingLine], a: &str, b: &str) -> bool {
    let groups = act_groups(prior);
    let mut capped = false;
    let mut full_used: u64 = 0;
    let mut others_a: HashSet<String> = HashSet::new();
    let mut others_b: HashSet<String> = HashSet::new();
    let unlocked = |others_a: &HashSet<String>, others_b: &HashSet<String>| {
        others_a.len() as u64 >= PAIR_UNLOCK_OTHER_MEMBERS
            && others_b.len() as u64 >= PAIR_UNLOCK_OTHER_MEMBERS
    };
    for group in &groups {
        let mut pair_names: HashSet<&str> = HashSet::new();
        for line in group.iter() {
            if line.role == "helper" || line.role == "receiver" {
                pair_names.insert(line.member.as_str());
            }
        }
        let mutual = pair_names.len() == 2 && pair_names.contains(a) && pair_names.contains(b);
        let participants = group_participants(group);
        if mutual {
            if capped && unlocked(&others_a, &others_b) {
                capped = false;
                full_used = 0;
                others_a.clear();
                others_b.clear();
            }
            if !capped {
                full_used += 1;
                if full_used == PAIR_FULL_WEIGHT_CLOSES {
                    capped = true;
                    others_a.clear();
                    others_b.clear();
                }
            }
        } else if capped {
            if participants.iter().any(|name| name == a) {
                others_a.extend(
                    participants
                        .iter()
                        .filter(|name| name.as_str() != a && name.as_str() != b)
                        .cloned(),
                );
            }
            if participants.iter().any(|name| name == b) {
                others_b.extend(
                    participants
                        .iter()
                        .filter(|name| name.as_str() != a && name.as_str() != b)
                        .cloned(),
                );
            }
        }
    }
    capped && !unlocked(&others_a, &others_b)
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
    "street",
    "st",
    "avenue",
    "ave",
    "road",
    "rd",
    "lane",
    "ln",
    "drive",
    "dr",
    "court",
    "ct",
    "boulevard",
    "blvd",
    "highway",
    "hwy",
    "trail",
    "trl",
    "circle",
    "cir",
    "place",
    "pl",
    "parkway",
    "pkwy",
    "alley",
    "way",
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
    let hits = [
        "roof",
        "electrical",
        "electric",
        "wiring",
        "tree",
        "chainsaw",
        "vulnerable",
    ]
    .iter()
    .any(|word| lower.contains(word));
    hits && (family == "ROOF & WALLS"
        || family == "ROAD"
        || lower.contains("chainsaw")
        || lower.contains("vulnerable")
        || lower.contains("roof"))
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
    /// The Round Table's mint suspensions (§3.5.6), in the
    /// order they were laid. Serde-defaulted: a store written
    /// before B2 loads with none standing.
    #[serde(default)]
    suspensions: Vec<MintSuspension>,
    /// The patterns members have marked on their own closed
    /// acts (§6.3), in the order they were marked.
    /// Serde-defaulted: a store written before this B2 shape
    /// loads with no patterns standing.
    #[serde(default)]
    patterns: Vec<Pattern>,
    #[serde(default)]
    gift_offers: Vec<GiftOffer>,
    /// The hearths standing on the place boards (§6, B3), in
    /// the order they were raised. Serde-defaulted: a store
    /// written before B3 loads with no hearths standing.
    #[serde(default)]
    hearths: Vec<Hearth>,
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
/// One row of a gift reading: the member name, their standing
/// offer if any, and their card if any.
pub type GiftReadingRow = (String, Option<GiftOffer>, Option<Card>);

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

/// A board's identity fold (§4.1): boards are named by their
/// members, and the same place spoken in another case is the
/// same board. The display spelling is the founding offer's;
/// identity compares folded.
fn fold_board(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The boards standing in a store: the recorded boards, or —
/// for a store whose record stands empty — the founding
/// board alone, as `default_boards` has always answered.
fn standing_boards(data: &BenevolenceData) -> Vec<BoardRecord> {
    if data.boards.is_empty() {
        default_boards()
    } else {
        data.boards.clone()
    }
}

/// Resolve a board name against the standing boards (§4.1):
/// none named is Crestview; a standing board (folded match)
/// lends its canonical spelling; a name no board carries yet
/// is remembered as a birth to stand only if the card stands.
fn resolve_board(
    records: &[BoardRecord],
    board: Option<&str>,
) -> AppResult<(String, Option<String>)> {
    match board {
        None => Ok((PLACE.to_string(), None)),
        Some(raw) => {
            let name = raw.trim().to_string();
            if name.is_empty() || name.chars().count() > 80 {
                return Err("A place's name is 1 to 80 letters.".to_string());
            }
            match records
                .iter()
                .find(|record| fold_board(&record.name) == fold_board(&name))
            {
                Some(record) => Ok((record.name.clone(), None)),
                None => Ok((name.clone(), Some(name))),
            }
        }
    }
}

/// The compost pass (§4.3): an Open card whose expiry has
/// passed flips to Composted — visibly, as the board's count
/// of unmet needs. Answered cards do NOT compost (an answer
/// standing means the need is being met; never orphan an act),
/// and neither do Accepted, Closed, or Withdrawn cards. A
/// card with no expiry (written before B2) never composts.
/// Returns whether anything changed.
fn compost_pass(data: &mut BenevolenceData, now: u64) -> bool {
    let mut changed = false;
    for card in data.cards.iter_mut() {
        if card.state == CardState::Open
            && card.expires_at.map(|expiry| expiry <= now).unwrap_or(false)
        {
            card.state = CardState::Composted;
            changed = true;
        }
    }
    changed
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
            let bytes = crate::state_seal::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the benevolence store: {error}"))?
        } else {
            BenevolenceData::default()
        };
        let mut standing: Vec<StandingLine> = Vec::new();
        if standing_path.exists() {
            let text = crate::state_seal::read_to_string(&standing_path)
                .map_err(|error| format!("Could not read {}: {error}", standing_path.display()))?;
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
        let mut file = options
            .open(&self.standing_path)
            .map_err(|error| format!("Could not open {}: {error}", self.standing_path.display()))?;
        file.write_all(format!("{text}\n").as_bytes())
            .map_err(|error| {
                format!("Could not write {}: {error}", self.standing_path.display())
            })?;
        file.sync_all()
            .map_err(|error| format!("Could not sync {}: {error}", self.standing_path.display()))?;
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

    /// Post a card to a place board (§4.1, §4.2). The
    /// composer validation runs first and writes nothing on a
    /// refusal (§5). The board: none named is Crestview, the
    /// founding board; a standing board lends its canonical
    /// spelling (identity folds case); a name no board carries
    /// yet is a birth — and a board is born giving, not
    /// begging, so only an OFFER may open it, and the board
    /// stands in the same save as its founding offer.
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
        expires_in_days: Option<u64>,
        now: u64,
        hearth: Option<&str>,
    ) -> AppResult<Card> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        // Resolve the board before the card's own words are
        // judged: a standing board (folded match) lends its
        // canonical spelling; an unborn board is remembered as
        // a birth to stand only if the card itself stands.
        let (records, hearth_record) = {
            let inner = self
                .inner
                .lock()
                .map_err(|_| "Benevolence lock failed".to_string())?;
            let hearth_record = match hearth {
                Some(id) => Some(
                    inner
                        .data
                        .hearths
                        .iter()
                        .find(|standing| standing.id == id)
                        .cloned()
                        .ok_or_else(|| "No such hearth.".to_string())?,
                ),
                None => None,
            };
            (standing_boards(&inner.data), hearth_record)
        };
        let (board, birth): (String, Option<String>) = resolve_board(&records, board)?;
        // A card wearing a hearth (§6.2): only its steward
        // posts for it, it must stand unfallen, and its cards
        // stand on its own place board.
        if let Some(hearth_record) = &hearth_record {
            if hearth_record.steward != caller {
                return Err("Only the hearth's steward posts for the hearth.".to_string());
            }
            if hearth_record.state == HearthState::Fallen {
                return Err("This hearth has fallen. Its cards have stopped.".to_string());
            }
            if fold_board(&board) != fold_board(&hearth_record.place) {
                return Err("A hearth's cards stand on its own place board.".to_string());
            }
        }
        let kind =
            CardKind::parse(kind_raw).ok_or_else(|| "A card is an offer or an ask.".to_string())?;
        if let Some(name) = &birth
            && kind != CardKind::Offer
        {
            return Err(format!(
                "A board is born giving, not begging: {name} has no board yet, and a board opens with its first offer. Post an offer and the board stands."
            ));
        }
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
        let days = expires_in_days.unwrap_or(DEFAULT_EXPIRY_DAYS);
        if !(1..=365).contains(&days) {
            return Err("A card stands for 1 to 365 days.".to_string());
        }
        let expires_at = now + days * 86_400;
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
            hearth: hearth.map(str::to_string),
            expires_at: Some(expires_at),
            accepted_act: None,
            created_at: now,
            closed_at: None,
        };
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        compost_pass(&mut inner.data, now);
        if let Some(name) = birth {
            if inner.data.boards.is_empty() {
                inner.data.boards = default_boards();
            }
            inner.data.boards.push(BoardRecord {
                name,
                place_id: None,
            });
        }
        inner.data.cards.push(card.clone());
        self.save(&inner.data)?;
        Ok(card)
    }

    /// Raise a hearth for a real local org (§6.2): any member
    /// may raise one for an org they are part of or volunteer
    /// with — the org's real name, its rough where (a standing
    /// place board plus a neighborhood name, never more), what
    /// it does, and the steward's own name as responsible
    /// keeper (the steward is the caller). A hearth stands on
    /// a STANDING board only: a hearth raise births nothing.
    /// One standing hearth per org per place; a fallen hearth
    /// does not block the org being raised again (§6.4). The
    /// hearth starts UNPROVEN.
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn raise_hearth(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        place: Option<&str>,
        name: &str,
        neighborhood: &str,
        about: &str,
        now: u64,
    ) -> AppResult<Hearth> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let records = {
            let inner = self
                .inner
                .lock()
                .map_err(|_| "Benevolence lock failed".to_string())?;
            standing_boards(&inner.data)
        };
        // The board must already stand: resolve_board names an
        // unborn board as a birth, and a hearth raise takes no
        // births — the board opens with its first offer, never
        // with a hearth.
        let (board, birth) = resolve_board(&records, place)?;
        if birth.is_some() {
            return Err(format!(
                "There is no board standing at {board} yet. A hearth stands on a place board; the board opens with its first offer."
            ));
        }
        let name = name.trim().to_string();
        if name.is_empty() || name.chars().count() > 80 {
            return Err("A hearth's name is the org's real name — 1 to 80 letters.".to_string());
        }
        let neighborhood = neighborhood.trim().to_string();
        if neighborhood.is_empty() || neighborhood.chars().count() > 80 {
            return Err(
                "A hearth's rough where is its place board and a neighborhood name — 1 to 80 letters, never an address."
                    .to_string(),
            );
        }
        let about = about.trim().to_string();
        if about.is_empty() || about.chars().count() > 2000 {
            return Err("Say what the org does — 1 to 2000 letters.".to_string());
        }
        // The composer's text law (§5) stands over a hearth's
        // words as it stands over a card's: no address, no
        // child named — refused in its words, writing nothing.
        validate_card_text("OTHER", &name, &about)?;
        validate_card_text("OTHER", &neighborhood, "")?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        if let Some(standing) = inner.data.hearths.iter().find(|hearth| {
            hearth.state != HearthState::Fallen
                && fold_board(&hearth.place) == fold_board(&board)
                && fold_board(&hearth.name) == fold_board(&name)
        }) {
            return Err(format!(
                "A hearth for {} already stands on the {} board, kept by {}.",
                standing.name, standing.place, standing.steward
            ));
        }
        let hearth = Hearth {
            id: Uuid::new_v4().to_string(),
            place: board,
            name,
            neighborhood,
            about,
            steward: caller,
            state: HearthState::Unproven,
            raised_at: now,
            proven_by: None,
            proven_at: None,
            fallen_by: None,
            fallen_at: None,
            fallen_reason: None,
        };
        inner.data.hearths.push(hearth.clone());
        self.save(&inner.data)?;
        Ok(hearth)
    }

    /// Prove a hearth by a visit (§6.2): a second member — not
    /// the steward, not the steward's inviter — witnesses on
    /// the record that the org is real, at its place, doing
    /// its work. Proven is a fact in the Book, not a badge.
    /// A visit mints NOTHING and writes no Standing line.
    pub fn witness_hearth(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        hearth_id: &str,
        now: u64,
    ) -> AppResult<Hearth> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let hearth = inner
            .data
            .hearths
            .iter()
            .find(|hearth| hearth.id == hearth_id)
            .cloned()
            .ok_or_else(|| "No such hearth.".to_string())?;
        if hearth.state == HearthState::Fallen {
            return Err("This hearth has fallen; it cannot be proven now.".to_string());
        }
        if hearth.state == HearthState::Proven {
            return Err("This hearth already stands proven.".to_string());
        }
        if caller == hearth.steward {
            return Err(
                "A hearth is proven by another member's visit — its own steward cannot prove it."
                    .to_string(),
            );
        }
        if accounts.inviter_of(&hearth.steward).as_deref() == Some(caller.as_str()) {
            return Err(
                "The visit that proves a hearth comes from a member who is neither its steward nor the steward's inviter."
                    .to_string(),
            );
        }
        let hearth = inner
            .data
            .hearths
            .iter_mut()
            .find(|standing| standing.id == hearth_id)
            .ok_or_else(|| "No such hearth.".to_string())?;
        hearth.state = HearthState::Proven;
        hearth.proven_by = Some(caller);
        hearth.proven_at = Some(now);
        let hearth = hearth.clone();
        self.save(&inner.data)?;
        Ok(hearth)
    }

    /// Mark a hearth FALLEN (§6.4): the Round Table's act —
    /// the road seat-gates the caller before this is reached.
    /// Its cards stop: the hearth's Open and Answered cards
    /// withdraw in the same save, while Accepted cards live
    /// out their lifecycle and every Closed or Composted card
    /// and every act stands untouched — its history stays
    /// readable.
    pub fn fall_hearth(
        &self,
        caller: &str,
        hearth_id: &str,
        reason: &str,
        now: u64,
    ) -> AppResult<Hearth> {
        let caller = normalize(caller);
        let reason = reason.trim().to_string();
        if reason.is_empty() {
            return Err("A hearth falls for a stated reason.".to_string());
        }
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let hearth = inner
            .data
            .hearths
            .iter_mut()
            .find(|hearth| hearth.id == hearth_id)
            .ok_or_else(|| "No such hearth.".to_string())?;
        if hearth.state == HearthState::Fallen {
            return Err("This hearth has already fallen.".to_string());
        }
        hearth.state = HearthState::Fallen;
        hearth.fallen_by = Some(caller);
        hearth.fallen_at = Some(now);
        hearth.fallen_reason = Some(reason);
        let hearth = hearth.clone();
        for card in inner.data.cards.iter_mut() {
            if card.hearth.as_deref() == Some(hearth_id)
                && matches!(card.state, CardState::Open | CardState::Answered)
            {
                card.state = CardState::Withdrawn;
            }
        }
        self.save(&inner.data)?;
        Ok(hearth)
    }

    /// One hearth by its id, as it stands.
    pub fn hearth_by_id(&self, id: &str) -> AppResult<Option<Hearth>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        Ok(inner
            .data
            .hearths
            .iter()
            .find(|hearth| hearth.id == id)
            .cloned())
    }

    /// The hearths on the record: standing hearths first, in
    /// record order, then the fallen, in record order. A place
    /// named filters folded against the hearths' boards.
    pub fn hearths(&self, place: Option<&str>) -> AppResult<Vec<Hearth>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let wanted = place.map(fold_board);
        let on_board = |hearth: &Hearth| match &wanted {
            Some(wanted) => fold_board(&hearth.place) == *wanted,
            None => true,
        };
        let mut out: Vec<Hearth> = inner
            .data
            .hearths
            .iter()
            .filter(|hearth| hearth.state != HearthState::Fallen && on_board(hearth))
            .cloned()
            .collect();
        out.extend(
            inner
                .data
                .hearths
                .iter()
                .filter(|hearth| hearth.state == HearthState::Fallen && on_board(hearth))
                .cloned(),
        );
        Ok(out)
    }

    pub fn gift_reading(&self, member: &str) -> AppResult<Vec<GiftReadingRow>> {
        let member = normalize(member);
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let mut out = Vec::new();
        for gift in ["time", "talent", "treasure"] {
            let offer = inner
                .data
                .gift_offers
                .iter()
                .find(|o| o.member == member && o.gift == gift)
                .cloned();
            let card = offer
                .as_ref()
                .and_then(|o| inner.data.cards.iter().find(|c| c.id == o.card_id).cloned());
            out.push((gift.to_string(), offer, card));
        }
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn light_gift(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        gift_raw: &str,
        answer: &str,
        board: Option<&str>,
        band_raw: &str,
        now: u64,
    ) -> AppResult<(GiftOffer, Card)> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let gift = parse_gift(gift_raw)
            .ok_or_else(|| "The three gifts are time, talent, and treasure.".to_string())?;
        let answer = answer.trim().to_string();
        if answer.is_empty() {
            return Err(GIFT_NO_WORDS_WORDS.to_string());
        }
        let band = Band::parse(band_raw).ok_or_else(|| {
            "A card's band is errand, task, or day — your honest sizing of the act.".to_string()
        })?;
        // Already-lit check (preliminary read; re-checked in the write lock).
        {
            let inner = self
                .inner
                .lock()
                .map_err(|_| "Benevolence lock failed".to_string())?;
            if let Some(existing) = inner
                .data
                .gift_offers
                .iter()
                .find(|o| o.member == caller && o.gift == gift)
            {
                let card = inner.data.cards.iter().find(|c| c.id == existing.card_id);
                if gift_is_live(card) {
                    return Err(GIFT_ALREADY_LIT_WORDS.to_string());
                }
            }
        }
        let title: String = answer
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .chars()
            .take(80)
            .collect();
        let words = answer.clone();
        validate_card_text("OTHER", &title, &words)?;
        let risky = is_risky("OTHER", &format!("{title} {words}"));
        let records = {
            let inner = self
                .inner
                .lock()
                .map_err(|_| "Benevolence lock failed".to_string())?;
            standing_boards(&inner.data)
        };
        let (board_name, birth) = resolve_board(&records, board)?;
        let card = Card {
            id: Uuid::new_v4().to_string(),
            author: caller.clone(),
            board: board_name,
            kind: CardKind::Offer,
            family: "OTHER".to_string(),
            gift: gift.to_string(),
            title,
            words,
            band,
            risky,
            state: CardState::Open,
            hearth: None,
            expires_at: None,
            accepted_act: None,
            created_at: now,
            closed_at: None,
        };
        let offer = GiftOffer {
            member: caller.clone(),
            gift: gift.to_string(),
            card_id: card.id.clone(),
            lit_at: now,
        };
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        // Re-check already-lit in the write lock before any mutation.
        if let Some(existing) = inner
            .data
            .gift_offers
            .iter()
            .find(|o| o.member == caller && o.gift == gift)
            .cloned()
        {
            let card_ref = inner.data.cards.iter().find(|c| c.id == existing.card_id);
            if gift_is_live(card_ref) {
                return Err(GIFT_ALREADY_LIT_WORDS.to_string());
            }
        }
        compost_pass(&mut inner.data, now);
        if let Some(name) = birth {
            if inner.data.boards.is_empty() {
                inner.data.boards = default_boards();
            }
            inner.data.boards.push(BoardRecord {
                name,
                place_id: None,
            });
        }
        inner
            .data
            .gift_offers
            .retain(|o| !(o.member == caller && o.gift == gift));
        inner.data.cards.push(card.clone());
        inner.data.gift_offers.push(offer.clone());
        self.save(&inner.data)?;
        Ok((offer, card))
    }

    pub fn rest_gift(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        gift_raw: &str,
        now: u64,
    ) -> AppResult<GiftOffer> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let gift = parse_gift(gift_raw)
            .ok_or_else(|| "The three gifts are time, talent, and treasure.".to_string())?;
        let _ = now;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let pos = inner
            .data
            .gift_offers
            .iter()
            .position(|o| o.member == caller && o.gift == gift)
            .ok_or_else(|| GIFT_NOT_LIT_WORDS.to_string())?;
        let removed = inner.data.gift_offers.remove(pos);
        if let Some(card) = inner
            .data
            .cards
            .iter_mut()
            .find(|c| c.id == removed.card_id)
            && card.state == CardState::Open
        {
            card.state = CardState::Withdrawn;
        }
        self.save(&inner.data)?;
        Ok(removed)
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

    /// The member's place boards with their counts (§4.1,
    /// §4.3): every standing board, in record order — its
    /// canonical name, its open-card count, its standing-card
    /// count (composted cards stand in neither), and its
    /// unmet-needs count: the cards that composted there,
    /// expired unfilled, kept as a plain count so a place can
    /// see its own gaps.
    pub fn boards(&self, now: u64) -> AppResult<Vec<(String, usize, usize, usize)>> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        if compost_pass(&mut inner.data, now) {
            self.save(&inner.data)?;
        }
        let records = standing_boards(&inner.data);
        Ok(records
            .iter()
            .map(|record| {
                let standing: Vec<&Card> = inner
                    .data
                    .cards
                    .iter()
                    .filter(|card| {
                        fold_board(&card.board) == fold_board(&record.name)
                            && card.state != CardState::Composted
                    })
                    .collect();
                let open = standing
                    .iter()
                    .filter(|card| card.state == CardState::Open)
                    .count();
                let unmet = inner
                    .data
                    .cards
                    .iter()
                    .filter(|card| {
                        fold_board(&card.board) == fold_board(&record.name)
                            && card.state == CardState::Composted
                    })
                    .count();
                (record.name.clone(), open, standing.len(), unmet)
            })
            .collect())
    }

    /// One board's cards, in the board's order (§4.3): state
    /// rank as the board has always ordered (unmet first),
    /// then soonest expiry — a card with no expiry stands last
    /// in its rank — then newest. Composted cards do not
    /// stand here; they are read from `board_compost`. The
    /// place resolves folded against the standing boards; a
    /// place no board carries is no board at all.
    pub fn board_cards(&self, place: &str, now: u64) -> AppResult<Vec<Card>> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        if compost_pass(&mut inner.data, now) {
            self.save(&inner.data)?;
        }
        let canonical = standing_boards(&inner.data)
            .iter()
            .find(|record| fold_board(&record.name) == fold_board(place))
            .map(|record| record.name.clone())
            .ok_or_else(|| "No such board.".to_string())?;
        let mut cards: Vec<Card> = inner
            .data
            .cards
            .iter()
            .filter(|card| {
                fold_board(&card.board) == fold_board(&canonical)
                    && card.state != CardState::Composted
            })
            .cloned()
            .collect();
        cards.sort_by(|a, b| {
            a.state
                .board_rank()
                .cmp(&b.state.board_rank())
                .then(
                    a.expires_at
                        .unwrap_or(u64::MAX)
                        .cmp(&b.expires_at.unwrap_or(u64::MAX)),
                )
                .then(b.created_at.cmp(&a.created_at))
                .then(b.id.cmp(&a.id))
        });
        Ok(cards)
    }

    /// One board's compost (§4.3): the canonical board name,
    /// its expired-unfilled cards, newest first, and their
    /// count — the board's plain count of unmet needs. The
    /// compost pass is `board_cards`' business; this reads the
    /// record as it stands, folded-resolved like it.
    pub fn board_compost(&self, place: &str) -> AppResult<(String, Vec<Card>, usize)> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let canonical = standing_boards(&inner.data)
            .iter()
            .find(|record| fold_board(&record.name) == fold_board(place))
            .map(|record| record.name.clone())
            .ok_or_else(|| "No such board.".to_string())?;
        let mut cards: Vec<Card> = inner
            .data
            .cards
            .iter()
            .filter(|card| {
                fold_board(&card.board) == fold_board(&canonical)
                    && card.state == CardState::Composted
            })
            .cloned()
            .collect();
        cards.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));
        let count = cards.len();
        Ok((canonical, cards, count))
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
        if compost_pass(&mut inner.data, now) {
            self.save(&inner.data)?;
        }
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
                return Err("This card was withdrawn, so it cannot be answered.".to_string());
            }
            CardState::Composted => return Err(COMPOSTED_WORDS.to_string()),
        }
        let (helper, receiver) = if card.hearth.is_some() {
            // A hearth's card (§6.2): whatever its kind, the
            // answerer works the hearth's card and the steward
            // — the card's author — receives and answers for
            // it. (The steward cannot answer their own card, so
            // the steward is never the worker here.)
            (caller.clone(), card.author.clone())
        } else {
            match card.kind {
                // An ASK: the answerer helps the author.
                CardKind::Ask => (caller.clone(), card.author.clone()),
                // An OFFER: the answerer receives the author's help.
                CardKind::Offer => (card.author.clone(), caller.clone()),
            }
        };
        let hearth_name = card.hearth.as_ref().and_then(|id| {
            inner
                .data
                .hearths
                .iter()
                .find(|hearth| &hearth.id == id)
                .map(|hearth| hearth.name.clone())
        });
        let act = Act {
            id: Uuid::new_v4().to_string(),
            card_id: card.id.clone(),
            title: card.title.clone(),
            family: card.family.clone(),
            band: card.band,
            hearth: card.hearth.clone(),
            hearth_name,
            answerer: caller,
            helper,
            receiver,
            state: ActState::Open,
            close_pending_by: None,
            close_keys: Vec::new(),
            witness: None,
            third_key_form: None,
            talk_thread_id: None,
            mint_notes: Vec::new(),
            witness_cluster_closed: None,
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
        if compost_pass(&mut inner.data, now) {
            self.save(&inner.data)?;
        }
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
                return Err("This card was withdrawn, so no answer can be accepted.".to_string());
            }
            CardState::Composted => return Err(COMPOSTED_WORDS.to_string()),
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
                        "More than one answer stands — say which answer you accept.".to_string()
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
        now: u64,
    ) -> AppResult<Card> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        if compost_pass(&mut inner.data, now) {
            self.save(&inner.data)?;
        }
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
            CardState::Withdrawn => return Err("This card is already withdrawn.".to_string()),
            CardState::Composted => return Err(COMPOSTED_WORDS.to_string()),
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
    /// same-key second call completes nothing. A true independent
    /// witness stands on any band's close (§3.2): a named
    /// witness carried on either party's call
    /// (`third_key_form = "named_witness"`). The pair form
    /// remains the Day band's alone: an unwitnessed Day close
    /// takes its third key from the pair (`"pair"`) — labelled
    /// in the record either way. On completion, in the same write as the Book entry:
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
        let witness = witness.map(normalize).filter(|name| !name.is_empty());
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
        // The close completes. The third key is labelled as
        // it stood (§3.2, §7).
        let is_hearth = act.hearth.is_some();
        let shifts_hearth = is_hearth && act.family == "SHIFTS";
        // A DISTINCT named witness: a named witness who is
        // neither of the act's two people.
        let distinct_named = named_witness
            .clone()
            .filter(|name| name != &act.helper && name != &act.receiver);
        // The no-self-witness rule (§6.2, B3): on a hearth act
        // whose two people are one member — a steward who is
        // also the only volunteer — the close completes on the
        // two keys as usual, but with no distinct named witness
        // standing it stands unwitnessed and mints nothing.
        let unwitnessed = is_hearth && act.helper == act.receiver && distinct_named.is_none();
        let (third_key_form, witness_name) =
            if shifts_hearth && distinct_named.is_none() && !unwitnessed {
                // A hearth shift (§2.7, §6.2): the steward witnesses
                // the shift, so the steward stands as the act's
                // witness in the named-witness form — unless a party
                // named a distinct witness, who stands instead (the
                // steward-witness mint below stands either way).
                (
                    Some("named_witness".to_string()),
                    Some(act.receiver.clone()),
                )
            } else {
                match &named_witness {
                    Some(name) => (Some("named_witness".to_string()), Some(name.clone())),
                    None if act.band == Band::Day => (Some("pair".to_string()), None),
                    None => (None, None),
                }
            };
        let mut witnesses = vec![act.helper.clone(), act.receiver.clone()];
        if let Some(name) = &witness_name
            && !witnesses.contains(name)
        {
            witnesses.push(name.clone());
        }
        // The mint (§3.3) — helper the band, receiver 3, and a
        // named member-witness 3 — under the §3.5 guards (B2),
        // applied per candidate in their order: suspension,
        // pair, cluster, week. The first guard that rests a mint
        // decides its note; every candidate still appends
        // exactly one line, its amount rested to 0 or clamped,
        // and every line leaves its note on the act.
        // The candidates, in mint order — each carries the
        // guards that may rest it: the pair guard rests the
        // helper and the receiver-side candidates, the cluster
        // discount rests only a distinct named witness.
        let mut mints: Vec<(String, u64, String, bool, bool)> = vec![(
            act.helper.clone(),
            act.band.helper_amount(),
            "helper".to_string(),
            true,
            false,
        )];
        if is_hearth {
            // A hearth holds no score (§6.2): the receiver —
            // the steward answering for the org — takes NO
            // receiver candidate. On a SHIFTS act the steward
            // stands instead as the shift's witness (§2.7),
            // rested by the pair guard like a receiver (their
            // member IS the receiver), never by the cluster
            // discount.
            if shifts_hearth {
                mints.push((
                    act.receiver.clone(),
                    WITNESS_AMOUNT,
                    "witness".to_string(),
                    true,
                    false,
                ));
            }
        } else {
            mints.push((
                act.receiver.clone(),
                RECEIVER_AMOUNT,
                "receiver".to_string(),
                true,
                false,
            ));
        }
        let mut witness_candidate: Option<String> = None;
        if let Some(name) = &distinct_named
            && accounts.member_exists(name)
        {
            mints.push((
                name.clone(),
                WITNESS_AMOUNT,
                "witness".to_string(),
                false,
                true,
            ));
            witness_candidate = Some(name.clone());
        }
        // The guards' facts, all read from the PRIOR ledger —
        // this close's lines are not yet in it.
        let prior: Vec<StandingLine> = inner.standing.clone();
        let prior_groups = act_groups(&prior);
        let suspended_now: HashSet<String> = inner
            .data
            .suspensions
            .iter()
            .filter(|suspension| suspension.stands_at(now))
            .map(|suspension| suspension.member.clone())
            .collect();
        let pair_rested = pair_is_rested(&prior, &act.helper, &act.receiver);
        // The cluster discount (§3.5.4), for the witness line:
        // the trio's prior witness graph is a closed circle and
        // the witness is established in it.
        let ring_discount = match &witness_candidate {
            Some(witness) => {
                let trio: HashSet<&str> =
                    [act.helper.as_str(), act.receiver.as_str(), witness.as_str()]
                        .into_iter()
                        .collect();
                let closed_prior = [&act.helper, &act.receiver, witness].iter().all(|member| {
                    partners_of(&prior_groups, member)
                        .iter()
                        .all(|partner| trio.contains(partner.as_str()))
                });
                let established = prior
                    .iter()
                    .any(|line| line.member == *witness || line.witnesses.contains(witness));
                closed_prior && established
            }
            None => false,
        };
        // The cluster's visibility (§3.5.4), stored on the act
        // whenever a named member-witness stands on a close:
        // every participant's partners INCLUDING this act stay
        // inside the trio, and at least one prior act already
        // joins two or more of the trio.
        // On a hearth act the cluster reading follows the
        // DISTINCT named witness alone — the steward's own
        // witness line never reads as a circle (§6.2, B3).
        let cluster_witness_name = if is_hearth {
            distinct_named.clone()
        } else {
            witness_name.clone()
        };
        let witness_cluster_closed = {
            cluster_witness_name.as_ref().map(|witness| {
                let trio: HashSet<&str> =
                    [act.helper.as_str(), act.receiver.as_str(), witness.as_str()]
                        .into_iter()
                        .collect();
                let closed_including = trio.iter().all(|member| {
                    let mut partners = partners_of(&prior_groups, member);
                    partners.extend(
                        trio.iter()
                            .filter(|other| *other != member)
                            .map(|other| other.to_string()),
                    );
                    partners
                        .iter()
                        .all(|partner| trio.contains(partner.as_str()))
                });
                let prior_joins = prior_groups.iter().any(|group| {
                    group_participants(group)
                        .iter()
                        .filter(|name| trio.contains(name.as_str()))
                        .count()
                        >= 2
                });
                closed_including && prior_joins
            })
        };
        // The week's standing sums (§3.5.3): amounts on lines
        // closed in (now - 604800, now], before this close.
        let week_floor = now.saturating_sub(WEEK_SECONDS);
        let mut week_base: std::collections::HashMap<String, u64> =
            std::collections::HashMap::new();
        for line in &prior {
            if line.closed_at > week_floor && line.closed_at <= now {
                *week_base.entry(line.member.clone()).or_default() += line.amount;
            }
        }
        let mut decided: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
        let mut mint_notes: Vec<MintNote> = Vec::new();
        let mut minted: Vec<StandingLine> = Vec::new();
        for (member, amount, role, pair_rests, cluster_rests) in mints {
            let (minted_amount, rest, words): (u64, Option<&str>, &str) = if unwitnessed {
                (0, Some("unwitnessed"), UNWITNESSED_REST_WORDS)
            } else if suspended_now.contains(&member) {
                (0, Some("suspension"), SUSPENSION_REST_WORDS)
            } else if pair_rests && pair_rested {
                (0, Some("pair"), PAIR_REST_WORDS)
            } else if cluster_rests && ring_discount {
                (0, Some("cluster"), CLUSTER_REST_WORDS)
            } else {
                let used = week_base.get(&member).copied().unwrap_or(0)
                    + decided.get(&member).copied().unwrap_or(0);
                let headroom = WEEKLY_MINT_CAP as i64 - used as i64;
                if headroom <= 0 {
                    (0, Some("week"), WEEK_FULL_REST_WORDS)
                } else if amount > headroom as u64 {
                    (headroom as u64, Some("week"), WEEK_PARTIAL_REST_WORDS)
                } else {
                    (amount, None, "")
                }
            };
            *decided.entry(member.clone()).or_default() += minted_amount;
            mint_notes.push(MintNote {
                member: member.clone(),
                role: role.clone(),
                amount,
                minted: minted_amount,
                rest: rest.map(str::to_string),
                words: words.to_string(),
            });
            let prev_hash = inner
                .standing
                .last()
                .map(|line| line.hash.clone())
                .unwrap_or_else(|| GENESIS_HASH.to_string());
            let mut line = StandingLine {
                id: Uuid::new_v4().to_string(),
                act_id: act.id.clone(),
                member,
                amount: minted_amount,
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
            act.mint_notes = mint_notes;
            if witness_cluster_closed.is_some() {
                act.witness_cluster_closed = witness_cluster_closed;
            }
            act.closed_at = Some(now);
        }
        if let Some(card) = inner
            .data
            .cards
            .iter_mut()
            .find(|card| card.id == act.card_id)
            && (card.accepted_act.as_deref() == Some(act_id) || card.state != CardState::Closed)
        {
            card.state = CardState::Closed;
            card.closed_at = Some(now);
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

    /// Mark one of the caller's own completed acts as a
    /// pattern (§6.3): the act must stand Closed, the caller
    /// must be one of its two people, and the note is the
    /// short "how you did it" the commons reads. A pattern
    /// mints NOTHING and touches no Standing (§3.4) — it files
    /// the act into the kingdom's knowledge commons, signed by
    /// its writer.
    pub fn mark_pattern(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        act_id: &str,
        note: &str,
        now: u64,
    ) -> AppResult<Pattern> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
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
        if act.state != ActState::Closed {
            return Err(
                "A pattern is marked on a finished act — this one has not closed.".to_string(),
            );
        }
        if act.helper != caller && act.receiver != caller {
            return Err(
                "A pattern is marked on your own record — this act is not yours to mark."
                    .to_string(),
            );
        }
        let note = note.trim().to_string();
        if note.is_empty() || note.chars().count() > 2000 {
            return Err(
                "A pattern carries a short note — how you did it — of 1 to 2000 letters."
                    .to_string(),
            );
        }
        if inner
            .data
            .patterns
            .iter()
            .any(|pattern| pattern.act_id == act_id)
        {
            return Err("This act already stands as a pattern.".to_string());
        }
        let pattern = Pattern {
            id: Uuid::new_v4().to_string(),
            act_id: act_id.to_string(),
            author: caller,
            note,
            created_at: now,
            hearth: act.hearth.clone(),
            hearth_name: act.hearth_name.clone(),
        };
        inner.data.patterns.push(pattern.clone());
        self.save(&inner.data)?;
        Ok(pattern)
    }

    /// Every pattern on the record, newest first, each riding
    /// with the act it marks (§6.3): the knowledge commons'
    /// shelf, member-readable.
    pub fn patterns(&self) -> AppResult<Vec<(Pattern, Act)>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let mut patterns: Vec<(Pattern, Act)> = inner
            .data
            .patterns
            .iter()
            .filter_map(|pattern| {
                inner
                    .data
                    .acts
                    .iter()
                    .find(|act| act.id == pattern.act_id)
                    .map(|act| (pattern.clone(), act.clone()))
            })
            .collect();
        patterns.reverse();
        Ok(patterns)
    }

    /// One member's own patterns, newest first (§1.2: the
    /// Book shows the patterns you've published).
    pub fn patterns_for(&self, member: &str) -> AppResult<Vec<(Pattern, Act)>> {
        let member = normalize(member);
        Ok(self
            .patterns()?
            .into_iter()
            .filter(|(pattern, _act)| pattern.author == member)
            .collect())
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
                act.state == ActState::Closed && (act.helper == member || act.receiver == member)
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
                act.state != ActState::Closed && (act.helper == member || act.receiver == member)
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

    /// Lay a mint suspension (§3.5.6): the Round Table suspends
    /// a member's mint pending a panel. A suspension names the
    /// pattern it answers — an empty reason refuses — and one
    /// member's mint cannot stand suspended twice.
    pub fn suspend_mint(
        &self,
        member: &str,
        by: &str,
        reason: &str,
        now: u64,
    ) -> AppResult<MintSuspension> {
        let member = normalize(member);
        let by = normalize(by);
        let reason = reason.trim().to_string();
        if reason.is_empty() {
            return Err("A suspension names the pattern it answers.".to_string());
        }
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        if inner
            .data
            .suspensions
            .iter()
            .any(|suspension| suspension.member == member && suspension.lifted_at.is_none())
        {
            return Err("That member's mint already stands suspended.".to_string());
        }
        let suspension = MintSuspension {
            member,
            by,
            reason,
            at: now,
            lifted_by: None,
            lifted_at: None,
        };
        inner.data.suspensions.push(suspension.clone());
        self.save(&inner.data)?;
        Ok(suspension)
    }

    /// Lift the mint suspension standing on a member (§3.5.6).
    /// The record stays — lifted, named, and timed — it simply
    /// stops standing.
    pub fn lift_mint_suspension(
        &self,
        member: &str,
        by: &str,
        now: u64,
    ) -> AppResult<MintSuspension> {
        let member = normalize(member);
        let by = normalize(by);
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        let suspension = inner
            .data
            .suspensions
            .iter_mut()
            .find(|suspension| suspension.member == member && suspension.lifted_at.is_none())
            .ok_or_else(|| "No mint suspension stands on that member.".to_string())?;
        suspension.lifted_by = Some(by);
        suspension.lifted_at = Some(now);
        let suspension = suspension.clone();
        self.save(&inner.data)?;
        Ok(suspension)
    }

    /// Every mint suspension on the record, in the order they
    /// were laid (§3.5.6).
    pub fn suspensions(&self) -> AppResult<Vec<MintSuspension>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Benevolence lock failed".to_string())?;
        Ok(inner.data.suspensions.clone())
    }

    /// The suspension standing on a member at time `at`, if one
    /// stands then: laid at or before `at`, and not lifted at or
    /// before `at`.
    pub fn suspension_standing_at(&self, member: &str, at: u64) -> Option<MintSuspension> {
        let member = normalize(member);
        let inner = self.inner.lock().ok()?;
        inner
            .data
            .suspensions
            .iter()
            .find(|suspension| suspension.member == member && suspension.stands_at(at))
            .cloned()
    }

    /// The members whose mint stands suspended at time `at`
    /// (§3.5.6) — the set the guards at the close and the
    /// Split's eligibility both read.
    pub fn mint_suspended_set_at(&self, at: u64) -> HashSet<String> {
        let Ok(inner) = self.inner.lock() else {
            return HashSet::new();
        };
        inner
            .data
            .suspensions
            .iter()
            .filter(|suspension| suspension.stands_at(at))
            .map(|suspension| suspension.member.clone())
            .collect()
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
                None,
                100,
                None,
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
        let act = store
            .answer(accounts, answerer, &card.id, 110)
            .expect("answer");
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
        let act = store
            .answer(&accounts, "dame", &card.id, 110)
            .expect("answer");
        assert_eq!(act.helper, "knight");
        assert_eq!(act.receiver, "dame");
        assert_eq!(act.answerer, "dame");
        let accepted = store
            .accept(&accounts, "knight", &card.id, Some(&act.id), 120)
            .expect("accept");
        assert!(accepted.thread_opened);
        assert_eq!(accepted.act.talk_thread_id.as_deref(), Some("dame:knight"));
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
                None,
                100,
                None,
            )
            .expect("ask");
        // For an ASK, the answerer helps the author.
        let act = store
            .answer(&accounts, "knight", &card.id, 110)
            .expect("answer");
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
        assert_eq!(
            helper.witnesses,
            vec!["knight".to_string(), "dame".to_string()]
        );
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
            store
                .card_by_id(&card.id)
                .expect("card")
                .expect("card")
                .state,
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
        let act = store
            .answer(&accounts, "dame", &card.id, 110)
            .expect("answer");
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
                None,
                100,
                None,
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
                None,
                100,
                None,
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
                None,
                100,
                None,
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
                None,
                100,
                None,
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
                None,
                100,
                None,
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
                None,
                100,
                None,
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
                None,
                100,
                None,
            )
            .unwrap_err();
        assert!(err.contains("cannot ask for a password"), "{err}");
        // Nothing was written by any of them.
        let (_place, _open, total, _unmet) = &store.boards(200).expect("boards")[0];
        assert_eq!(*total, 0);
        assert!(store.board_cards(PLACE, 200).expect("board").is_empty());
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
                None,
                100,
                None,
            )
            .expect("risky card posts");
        assert!(card.risky, "roof work is labelled risky");
        let view = card_json(&card, None);
        assert_eq!(view["risky"], json!(true));
        assert!(
            view["risk_note"]
                .as_str()
                .expect("note")
                .contains("never certifies")
        );
        let brakes = offer_brakes(&store, &accounts);
        assert!(!brakes.risky);
    }

    #[test]
    fn family_accounts_are_refused_at_every_road_the_store_holds() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "kid"]);
        accounts.set_family("kid", true, 100).expect("mark family");
        let (_s, store) = store();
        let card = offer_brakes(&store, &accounts);
        let act = store
            .answer(&accounts, "dame", &card.id, 110)
            .expect("answer");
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
                None,
                100,
                None,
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
                None,
                100,
                None,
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
        let err = store
            .answer(&accounts, "knight", &first.id, 105)
            .unwrap_err();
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
                None,
                110,
                None,
            )
            .expect("second");
        store
            .answer(&accounts, "dame", &first.id, 120)
            .expect("answer first");
        let board = store.board_cards(PLACE, 200).expect("board");
        // The unmet ask stands before the answered offer.
        assert_eq!(board[0].id, second.id);
        assert_eq!(board[1].id, first.id);
        let boards = store.boards(200).expect("boards");
        assert_eq!(boards, vec![(PLACE.to_string(), 1, 2, 0)]);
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
        assert!(
            !verify_standing_lines(&lines),
            "a changed amount breaks the chain"
        );
        // And on disk: flip a digit in the file and the reloaded
        // chain no longer verifies.
        let path = store.standing_path.clone();
        let text = crate::state_seal::read_to_string(&path).expect("read");
        let tampered = text.replacen("\"amount\":9", "\"amount\":8", 1);
        assert_ne!(text, tampered);
        std::fs::write(&path, tampered).expect("write");
        let reloaded = BenevolenceStore::load_from_paths(store.path.clone(), path).expect("reload");
        assert!(!reloaded.verify_standing().expect("verify"));
    }

    #[test]
    fn the_caps_stand_as_constants_for_b2() {
        // §3.5's numbers, unchanged from B1 — B2 enforces them
        // (see the module doc and the guard tests above).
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
        let act = store
            .answer(&accounts, "dame", &card.id, 110)
            .expect("answer");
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
                None,
                100,
                None,
            )
            .expect("day offer");
        let act = store
            .answer(&accounts, "dame", &card.id, 110)
            .expect("answer");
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
        store
            .answer(&accounts, "dame", &card.id, 110)
            .expect("answer");
        assert_eq!(store.mine_for("dame").expect("mine").len(), 1);
        store
            .withdraw(&accounts, "knight", &card.id, 120)
            .expect("withdraw");
        assert!(store.mine_for("knight").expect("mine").is_empty());
        assert!(store.mine_for("dame").expect("mine").is_empty());
    }

    /// Drive one whole act at one moment: `helper` offers,
    /// `receiver` answers, both keys turn at `now`. Returns the
    /// closed act and the lines the completing close minted.
    fn close_full(
        store: &BenevolenceStore,
        accounts: &AccountsStore,
        helper: &str,
        receiver: &str,
        band: &str,
        witness: Option<&str>,
        now: u64,
    ) -> (Act, Vec<StandingLine>) {
        let card = store
            .create_card(
                accounts,
                helper,
                None,
                "offer",
                "OTHER",
                "time",
                "A hand with the work",
                "A hand with the work, as the card says.",
                band,
                None,
                now,
                None,
            )
            .expect("card");
        let act = store
            .answer(accounts, receiver, &card.id, now)
            .expect("answer");
        store
            .accept(accounts, helper, &card.id, Some(&act.id), now)
            .expect("accept");
        let first = store
            .close_act(accounts, helper, &act.id, witness, now)
            .expect("first key");
        assert!(first.minted.is_empty(), "the first key mints nothing");
        let second = store
            .close_act(accounts, receiver, &act.id, None, now)
            .expect("second key");
        (second.act, second.minted)
    }

    fn note_for<'a>(act: &'a Act, member: &str) -> &'a MintNote {
        act.mint_notes
            .iter()
            .find(|note| note.member == member)
            .expect("a note for the member")
    }

    #[test]
    fn the_pair_cap_rests_the_fourth_mutual_close_and_wakes_after_three_others_each() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "sage", "rue", "ash"]);
        let (_s, store) = store();
        // Three knight<->dame Errands mint full, both ways.
        for index in 0..3 {
            let (_act, minted) = close_full(
                &store,
                &accounts,
                "knight",
                "dame",
                "errand",
                None,
                1_000 + index * 100,
            );
            assert_eq!(minted[0].amount, 3, "close {} helper full", index + 1);
            assert_eq!(minted[1].amount, 3, "close {} receiver full", index + 1);
        }
        // The fourth mints 0/0 under the pair rule — and the act
        // still closes and stands in both Books.
        let (act, minted) = close_full(&store, &accounts, "knight", "dame", "errand", None, 2_000);
        assert_eq!(minted.len(), 2, "every candidate still appends its line");
        assert_eq!(minted[0].amount, 0);
        assert_eq!(minted[1].amount, 0);
        assert_eq!(act.state, ActState::Closed);
        for member in ["knight", "dame"] {
            let note = note_for(&act, member);
            assert_eq!(note.amount, 3, "the note carries the full band amount");
            assert_eq!(note.minted, 0);
            assert_eq!(note.rest.as_deref(), Some("pair"));
            assert_eq!(note.words, PAIR_REST_WORDS);
        }
        assert_eq!(store.book_for("knight").expect("book").len(), 4);
        assert_eq!(store.book_for("dame").expect("book").len(), 4);
        // Each closes Errands with three other members.
        for (index, other) in ["sage", "rue", "ash"].iter().enumerate() {
            close_full(
                &store,
                &accounts,
                "knight",
                other,
                "errand",
                None,
                3_000 + index as u64 * 100,
            );
            close_full(
                &store,
                &accounts,
                "dame",
                other,
                "errand",
                None,
                4_000 + index as u64 * 100,
            );
        }
        // The pair's mint wakes: the next mutual close is full.
        let (act, minted) = close_full(&store, &accounts, "knight", "dame", "errand", None, 5_000);
        assert_eq!(minted[0].amount, 3);
        assert_eq!(minted[1].amount, 3);
        for member in ["knight", "dame"] {
            let note = note_for(&act, member);
            assert_eq!(note.rest, None);
            assert_eq!(note.words, "");
        }
    }

    #[test]
    fn the_weekly_cap_rests_a_full_week_and_clamps_a_part_week() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "sage", "rue", "ash"]);
        let (_s, store1) = store();
        // Knight helps three Days for three different partners:
        // 33 + 33 + 33 = 99, the week's whole cap.
        for (index, partner) in ["dame", "sage", "rue"].iter().enumerate() {
            let (_act, minted) = close_full(
                &store1,
                &accounts,
                "knight",
                partner,
                "day",
                None,
                10_000 + index as u64 * 100,
            );
            assert_eq!(minted[0].amount, 33);
        }
        // A fourth close in the week: knight's mint rests whole.
        let (act, minted) = close_full(&store1, &accounts, "knight", "ash", "errand", None, 20_000);
        assert_eq!(minted[0].member, "knight");
        assert_eq!(minted[0].amount, 0);
        assert_eq!(minted[1].amount, 3, "the receiver's own week is fresh");
        let note = note_for(&act, "knight");
        assert_eq!(note.rest.as_deref(), Some("week"));
        assert_eq!(note.words, WEEK_FULL_REST_WORDS);

        // A separate store, the partial shape: knight's week
        // stands at 96 (33+33+9+9+9+3 across rotating partners),
        // so a Task's 9 clamps to the 3 of headroom left.
        let (_a2, accounts2) = accounts_with(&["knight", "dame", "sage", "rue", "ash"]);
        let (_s2, store2) = store();
        let plan: [(&str, &str); 6] = [
            ("dame", "day"),
            ("sage", "day"),
            ("rue", "task"),
            ("ash", "task"),
            ("sage", "task"),
            ("rue", "errand"),
        ];
        for (index, (partner, band)) in plan.iter().enumerate() {
            close_full(
                &store2,
                &accounts2,
                "knight",
                partner,
                band,
                None,
                10_000 + index as u64 * 100,
            );
        }
        let (knight_total, _) = store2.standing_for("knight").expect("standing");
        assert_eq!(knight_total, 96);
        let (act, minted) = close_full(&store2, &accounts2, "knight", "ash", "task", None, 20_000);
        assert_eq!(minted[0].amount, 3, "exactly the headroom mints");
        let note = note_for(&act, "knight");
        assert_eq!(note.amount, 9);
        assert_eq!(note.minted, 3);
        assert_eq!(note.rest.as_deref(), Some("week"));
        assert_eq!(note.words, WEEK_PARTIAL_REST_WORDS);

        // The window rolls: a close eight days after the first
        // mints full again.
        let (_a3, accounts3) = accounts_with(&["knight", "dame", "sage"]);
        let (_s3, store3) = store();
        close_full(&store3, &accounts3, "knight", "dame", "day", None, 10_000);
        let (_act, minted) = close_full(
            &store3,
            &accounts3,
            "knight",
            "sage",
            "day",
            None,
            10_000 + 8 * 86_400,
        );
        assert_eq!(
            minted[0].amount, 33,
            "the first Day has rolled out of the week"
        );
    }

    #[test]
    fn a_mint_suspension_rests_the_mint_and_lifts_clean() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        // The refusals, in their exact sentences.
        let err = store.suspend_mint("dame", "knight", "  ", 900).unwrap_err();
        assert_eq!(err, "A suspension names the pattern it answers.");
        let err = store
            .lift_mint_suspension("dame", "knight", 900)
            .unwrap_err();
        assert_eq!(err, "No mint suspension stands on that member.");

        let record = store
            .suspend_mint(
                "dame",
                "knight",
                "Reciprocal closes, one afternoon, no witnesses.",
                1_000,
            )
            .expect("suspend");
        assert_eq!(record.member, "dame");
        assert_eq!(record.by, "knight");
        assert_eq!(record.at, 1_000);
        assert_eq!(record.lifted_at, None);
        let view = suspension_json(&record);
        assert_eq!(view["standing"], json!(true));
        assert_eq!(view["lifted_by"], Value::Null);
        let err = store
            .suspend_mint("dame", "knight", "Again.", 1_100)
            .unwrap_err();
        assert_eq!(err, "That member's mint already stands suspended.");
        assert_eq!(store.suspensions().expect("suspensions").len(), 1);

        // The set honors the record's own times.
        assert!(
            store.mint_suspended_set_at(999).is_empty(),
            "before it was laid"
        );
        assert!(
            store.mint_suspended_set_at(1_500).contains("dame"),
            "while it stands"
        );
        assert!(store.suspension_standing_at("dame", 999).is_none());
        assert!(store.suspension_standing_at("dame", 1_500).is_some());

        // A close under the suspension: dame's line rests at 0,
        // knight's mints full, and both lines still append.
        let (act, minted) = close_full(&store, &accounts, "knight", "dame", "errand", None, 2_000);
        assert_eq!(minted.len(), 2);
        assert_eq!(minted[0].amount, 3, "knight mints full");
        assert_eq!(minted[1].amount, 0, "dame's mint rests");
        let note = note_for(&act, "dame");
        assert_eq!(note.rest.as_deref(), Some("suspension"));
        assert_eq!(note.words, SUSPENSION_REST_WORDS);
        assert_eq!(note_for(&act, "knight").rest, None);

        // The lift: the record stands lifted, the set empties
        // after it — and still reads standing before it.
        let lifted = store
            .lift_mint_suspension("dame", "knight", 2_500)
            .expect("lift");
        assert_eq!(lifted.lifted_by.as_deref(), Some("knight"));
        assert_eq!(lifted.lifted_at, Some(2_500));
        assert_eq!(suspension_json(&lifted)["standing"], json!(false));
        assert!(
            store.mint_suspended_set_at(2_000).contains("dame"),
            "it stood then"
        );
        assert!(
            store.mint_suspended_set_at(3_000).is_empty(),
            "and stands no longer"
        );
        let err = store
            .lift_mint_suspension("dame", "knight", 2_600)
            .unwrap_err();
        assert_eq!(err, "No mint suspension stands on that member.");

        // The next close mints dame again.
        let (_act, minted) = close_full(&store, &accounts, "knight", "dame", "errand", None, 3_000);
        assert_eq!(minted[1].amount, 3);
    }

    #[test]
    fn the_cluster_discount_rests_a_ring_witness_and_counts_a_stranger() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "sage", "rue"]);
        let (_s, store) = store();
        // Sage is new: her first witness counts, and with no
        // prior act joining the trio the circle does not read
        // closed.
        let (act, minted) = close_full(
            &store,
            &accounts,
            "knight",
            "dame",
            "day",
            Some("sage"),
            10_000,
        );
        assert_eq!(minted.len(), 3);
        assert_eq!(minted[2].member, "sage");
        assert_eq!(minted[2].amount, 3, "a new witness counts");
        assert_eq!(act.witness_cluster_closed, Some(false));
        // The same trio again: sage's graph is now a closed
        // circle of three, and her witness mint rests.
        let (act, minted) = close_full(
            &store,
            &accounts,
            "knight",
            "dame",
            "day",
            Some("sage"),
            20_000,
        );
        assert_eq!(minted[2].member, "sage");
        assert_eq!(minted[2].amount, 0);
        let note = note_for(&act, "sage");
        assert_eq!(note.rest.as_deref(), Some("cluster"));
        assert_eq!(note.words, CLUSTER_REST_WORDS);
        assert_eq!(act.witness_cluster_closed, Some(true));
        // A stranger to the circle: rue closes an Errand with
        // knight, then witnesses a knight+dame Day. Knight's
        // graph reaches outside the trio (to sage), so rue's
        // witness counts in full.
        close_full(&store, &accounts, "rue", "knight", "errand", None, 30_000);
        let (act, minted) = close_full(
            &store,
            &accounts,
            "knight",
            "dame",
            "day",
            Some("rue"),
            40_000,
        );
        assert_eq!(minted[2].member, "rue");
        assert_eq!(minted[2].amount, 3, "a stranger's witness counts");
        assert_eq!(note_for(&act, "rue").rest, None);
        assert_eq!(act.witness_cluster_closed, Some(false));
    }

    #[test]
    fn an_old_shape_store_loads_with_no_suspensions_and_no_notes() {
        // A benevolence.json written before B2: no suspensions
        // field, an act with no mint_notes and no
        // witness_cluster_closed, and no standing file at all.
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("benevolence.json");
        std::fs::write(
            &path,
            r#"{"cards":[],"acts":[{"id":"act-1","card_id":"card-1","title":"Brakes","family":"WHEELS","band":"task","answerer":"dame","helper":"knight","receiver":"dame","state":"closed","created_at":100,"closed_at":140}],"boards":[]}"#,
        )
        .expect("write old shape");
        let store = BenevolenceStore::load_from_paths(path, dir.path().join("standing.jsonl"))
            .expect("load");
        assert!(store.suspensions().expect("suspensions").is_empty());
        assert!(store.mint_suspended_set_at(200).is_empty());
        let act = store.act_by_id("act-1").expect("act").expect("act stands");
        assert!(act.mint_notes.is_empty());
        assert_eq!(act.witness_cluster_closed, None);
        let view = act_json(&act);
        assert_eq!(view["mint_notes"], json!([]));
        assert_eq!(view["witness_cluster_closed"], Value::Null);
    }

    #[test]
    fn a_board_is_born_giving_and_folds_case() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        // An ASK cannot open a board: the refusal, verbatim.
        let err = store
            .create_card(
                &accounts,
                "knight",
                Some("Niceville"),
                "ask",
                "TABLE",
                "time",
                "Two dinners",
                "Home from hospital Thursday.",
                "errand",
                None,
                100,
                None,
            )
            .unwrap_err();
        assert_eq!(
            err,
            "A board is born giving, not begging: Niceville has no board yet, and a board opens with its first offer. Post an offer and the board stands."
        );
        // And no board stood from the refusal.
        assert_eq!(store.boards(100).expect("boards").len(), 1);
        // The name law.
        for bad in ["  ", &"x".repeat(81)] {
            let err = store
                .create_card(
                    &accounts,
                    "knight",
                    Some(bad),
                    "offer",
                    "TABLE",
                    "time",
                    "Soup",
                    "I cooked too much.",
                    "errand",
                    None,
                    100,
                    None,
                )
                .unwrap_err();
            assert_eq!(err, "A place's name is 1 to 80 letters.");
        }
        // The founding OFFER opens it; the display spelling is
        // the founding offer's own.
        let founding = store
            .create_card(
                &accounts,
                "knight",
                Some("niceville"),
                "offer",
                "TABLE",
                "time",
                "Soup Sundays",
                "I cook too much on Sundays.",
                "errand",
                None,
                100,
                None,
            )
            .expect("founding offer");
        assert_eq!(founding.board, "niceville");
        // A folded spelling lends the canonical one.
        let second = store
            .create_card(
                &accounts,
                "dame",
                Some("NICEVILLE"),
                "ask",
                "TABLE",
                "time",
                "One dinner",
                "Home late Thursday.",
                "errand",
                None,
                110,
                None,
            )
            .expect("folded ask stands once the board stands");
        assert_eq!(second.board, "niceville");
        // The boards list: record order, the new board second.
        let boards = store.boards(120).expect("boards");
        assert_eq!(boards.len(), 2);
        assert_eq!(boards[0], (PLACE.to_string(), 0, 0, 0));
        assert_eq!(boards[1], ("niceville".to_string(), 2, 2, 0));
        // Isolation: each board reads only its own cards, and
        // the board resolves folded either way.
        let niceville = store.board_cards("Niceville", 120).expect("board");
        assert_eq!(niceville.len(), 2);
        assert!(store.board_cards(PLACE, 120).expect("board").is_empty());
        let err = store.board_cards("Nowhere", 120).unwrap_err();
        assert_eq!(err, "No such board.");
    }

    #[test]
    fn expiry_defaults_to_thirty_three_days_and_honours_a_chosen_span() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let card = offer_brakes(&store, &accounts);
        assert_eq!(card.expires_at, Some(100 + 33 * 86_400));
        assert_eq!(
            card_json(&card, None)["expires_at"],
            json!(100 + 33 * 86_400)
        );
        let chosen = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "WHEELS",
                "time",
                "Jump box",
                "Near the school till 6.",
                "errand",
                Some(7),
                100,
                None,
            )
            .expect("chosen span");
        assert_eq!(chosen.expires_at, Some(100 + 7 * 86_400));
        for bad in [0, 366] {
            let err = store
                .create_card(
                    &accounts,
                    "knight",
                    None,
                    "offer",
                    "WHEELS",
                    "time",
                    "Jump box",
                    "Near the school till 6.",
                    "errand",
                    Some(bad),
                    100,
                    None,
                )
                .unwrap_err();
            assert_eq!(err, "A card stands for 1 to 365 days.");
        }
        for good in [1, 365] {
            store
                .create_card(
                    &accounts,
                    "knight",
                    None,
                    "offer",
                    "WHEELS",
                    "time",
                    "Jump box",
                    "Near the school till 6.",
                    "errand",
                    Some(good),
                    100,
                    None,
                )
                .expect("the span's ends stand");
        }
    }

    #[test]
    fn expired_open_cards_compost_visibly_and_answered_ones_stand() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        // An open card with a day to live.
        let doomed = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "TABLE",
                "time",
                "Soup, one day only",
                "I cooked too much, today.",
                "errand",
                Some(1),
                1_000,
                None,
            )
            .expect("doomed");
        // An answered card with the same span: an answer
        // standing means the need is being met.
        let answered = store
            .create_card(
                &accounts,
                "dame",
                None,
                "ask",
                "TABLE",
                "time",
                "One dinner",
                "Home late Thursday.",
                "errand",
                Some(1),
                1_000,
                None,
            )
            .expect("answered");
        store
            .answer(&accounts, "knight", &answered.id, 2_000)
            .expect("answer");
        // An accepted card, same span.
        let accepted = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "WHEELS",
                "talent",
                "Brakes, one day only",
                "My driveway, today.",
                "task",
                Some(1),
                1_000,
                None,
            )
            .expect("accepted");
        let act = store
            .answer(&accounts, "dame", &accepted.id, 2_000)
            .expect("answer");
        store
            .accept(&accounts, "knight", &accepted.id, Some(&act.id), 2_100)
            .expect("accept");
        // A day and a second later, the board reads: the open
        // card has composted off it; the answered and accepted
        // cards still stand.
        let later = 1_000 + 86_400 + 1;
        let board = store.board_cards(PLACE, later).expect("board");
        let ids: Vec<&str> = board.iter().map(|card| card.id.as_str()).collect();
        assert!(!ids.contains(&doomed.id.as_str()), "{ids:?}");
        assert!(ids.contains(&answered.id.as_str()));
        assert!(ids.contains(&accepted.id.as_str()));
        // The compost: visible, counted, newest first.
        let (canonical, compost, count) = store.board_compost(PLACE).expect("compost");
        assert_eq!(canonical, PLACE);
        assert_eq!(count, 1);
        assert_eq!(compost.len(), 1);
        assert_eq!(compost[0].id, doomed.id);
        assert_eq!(compost[0].state, CardState::Composted);
        assert_eq!(
            store
                .card_by_id(&doomed.id)
                .expect("card")
                .expect("card")
                .state,
            CardState::Composted
        );
        // The boards list carries the unmet count.
        let boards = store.boards(later).expect("boards");
        assert_eq!(boards[0].3, 1, "one unmet need: {boards:?}");
        // The composted card refuses answer and withdraw in
        // the compost words.
        let err = store
            .answer(&accounts, "dame", &doomed.id, later)
            .unwrap_err();
        assert_eq!(err, COMPOSTED_WORDS);
        let err = store
            .withdraw(&accounts, "knight", &doomed.id, later)
            .unwrap_err();
        assert_eq!(err, COMPOSTED_WORDS);
    }

    #[test]
    fn a_legacy_card_with_no_expiry_never_composts() {
        // A benevolence.json written before B2: a card with no
        // expires_at, and no patterns field at all.
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("benevolence.json");
        std::fs::write(
            &path,
            r#"{"cards":[{"id":"card-1","author":"knight","board":"Crestview","kind":"offer","family":"WHEELS","gift":"talent","title":"Brakes","words":"Saturday.","band":"task","state":"open","created_at":100}],"acts":[],"boards":[{"name":"Crestview","place_id":null}]}"#,
        )
        .expect("write pre-B2 shape");
        let store = BenevolenceStore::load_from_paths(path, dir.path().join("standing.jsonl"))
            .expect("load");
        assert!(store.patterns().expect("patterns").is_empty());
        let board = store.board_cards(PLACE, u64::MAX / 2).expect("board");
        assert_eq!(board.len(), 1, "a card with no expiry never composts");
        assert_eq!(board[0].expires_at, None);
        assert_eq!(card_json(&board[0], None)["expires_at"], Value::Null);
        let (_canonical, compost, count) = store.board_compost(PLACE).expect("compost");
        assert!(compost.is_empty());
        assert_eq!(count, 0);
    }

    #[test]
    fn the_board_orders_soonest_expiry_before_newest_within_a_rank() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let old = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "OTHER",
                "time",
                "Old, long-lived",
                "Standing a while.",
                "errand",
                Some(30),
                1_000,
                None,
            )
            .expect("old");
        let soon = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "OTHER",
                "time",
                "Soon gone",
                "Today only, really.",
                "errand",
                Some(1),
                1_500,
                None,
            )
            .expect("soon");
        let new = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "OTHER",
                "time",
                "New, long-lived",
                "Just posted.",
                "errand",
                Some(30),
                2_000,
                None,
            )
            .expect("new");
        let board = store.board_cards(PLACE, 3_000).expect("board");
        let ids: Vec<&str> = board.iter().map(|card| card.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![soon.id.as_str(), old.id.as_str(), new.id.as_str()],
            "soonest expiry first, then the older of the equal spans"
        );
    }

    #[test]
    fn a_pattern_marks_your_own_closed_act_and_mints_nothing() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "sage", "kid"]);
        accounts.set_family("kid", true, 100).expect("mark family");
        let (_s, store) = store();
        let card = offer_brakes(&store, &accounts);
        let minted = close_out(&store, &accounts, &card, "dame", None);
        let act_id = minted[0].act_id.clone();
        let lines_before = store.all_standing().expect("standing").len();
        let (knight_before, _) = store.standing_for("knight").expect("standing");
        // The family gate fires first, even before the act is
        // looked for.
        let err = store
            .mark_pattern(&accounts, "kid", "no-such-act", "How we did it.", 200)
            .unwrap_err();
        assert_eq!(err, FAMILY_WORDS);
        // No such act.
        let err = store
            .mark_pattern(&accounts, "knight", "no-such-act", "How we did it.", 200)
            .unwrap_err();
        assert_eq!(err, "No such act.");
        // A stranger to the act cannot mark it.
        let err = store
            .mark_pattern(&accounts, "sage", &act_id, "How we did it.", 200)
            .unwrap_err();
        assert_eq!(
            err,
            "A pattern is marked on your own record — this act is not yours to mark."
        );
        // The note's law.
        for bad in ["", &"x".repeat(2001)] {
            let err = store
                .mark_pattern(&accounts, "knight", &act_id, bad, 200)
                .unwrap_err();
            assert_eq!(
                err,
                "A pattern carries a short note — how you did it — of 1 to 2000 letters."
            );
        }
        // The mark stands, signed by its writer, and the wire
        // shape carries the act's own facts.
        let pattern = store
            .mark_pattern(
                &accounts,
                "knight",
                &act_id,
                "Jack stands on the frame rail, wheels chocked, parts on the tarp in order.",
                300,
            )
            .expect("mark");
        assert_eq!(pattern.author, "knight");
        assert_eq!(pattern.act_id, act_id);
        let act = store.act_by_id(&act_id).expect("act").expect("act");
        let view = pattern_json(&pattern, &act);
        assert_eq!(view["title"], "Brakes, batteries, alternators");
        assert_eq!(view["family"], "WHEELS");
        assert_eq!(view["band"], "task");
        assert_eq!(view["author"], "knight");
        // A second mark refuses, from either party.
        let err = store
            .mark_pattern(&accounts, "dame", &act_id, "Again.", 400)
            .unwrap_err();
        assert_eq!(err, "This act already stands as a pattern.");
        // The commons shelf and the Book's own shelf.
        assert_eq!(store.patterns().expect("patterns").len(), 1);
        assert_eq!(store.patterns_for("knight").expect("mine").len(), 1);
        assert!(store.patterns_for("dame").expect("hers").is_empty());
        // Nothing minted, nothing moved: the ledger stands
        // byte-for-byte as it stood.
        assert_eq!(store.all_standing().expect("standing").len(), lines_before);
        let (knight_after, _) = store.standing_for("knight").expect("standing");
        assert_eq!(knight_after, knight_before);
        // An act that has not closed cannot be marked.
        let open_card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "OTHER",
                "time",
                "A hand",
                "A hand with the work.",
                "errand",
                None,
                500,
                None,
            )
            .expect("card");
        let open_act = store
            .answer(&accounts, "dame", &open_card.id, 510)
            .expect("answer");
        let err = store
            .mark_pattern(&accounts, "knight", &open_act.id, "Too soon.", 520)
            .unwrap_err();
        assert_eq!(
            err,
            "A pattern is marked on a finished act — this one has not closed."
        );
    }

    #[test]
    fn a_task_close_with_a_named_witness_mints_the_witness_three() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_s, store) = store();
        let card = offer_brakes(&store, &accounts);
        let minted = close_out(&store, &accounts, &card, "dame", Some("sage"));
        assert_eq!(minted.len(), 3);
        assert_eq!(minted[0].member, "knight");
        assert_eq!(minted[0].amount, 9);
        assert_eq!(minted[1].member, "dame");
        assert_eq!(minted[1].amount, 3);
        assert_eq!(minted[2].member, "sage");
        assert_eq!(minted[2].amount, 3);
        assert_eq!(minted[2].role, "witness");
        let act = store
            .act_by_id(&minted[0].act_id)
            .expect("act")
            .expect("act");
        assert_eq!(act.third_key_form.as_deref(), Some("named_witness"));
        assert_eq!(act.witness.as_deref(), Some("sage"));
        for line in &minted {
            assert!(line.witnesses.contains(&"sage".to_string()), "{line:?}");
        }
        let book = store.book_for("knight").expect("book");
        assert_eq!(book[0].third_key_form.as_deref(), Some("named_witness"));
        assert_eq!(book[0].witness.as_deref(), Some("sage"));
    }

    #[test]
    fn an_errand_close_with_witness_named_on_the_second_key_mints_three() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_s, store) = store();
        let card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "OTHER",
                "time",
                "A quick hand",
                "A quick hand, as the card says.",
                "errand",
                None,
                100,
                None,
            )
            .expect("card");
        let act = store
            .answer(&accounts, "dame", &card.id, 110)
            .expect("answer");
        store
            .accept(&accounts, "knight", &card.id, Some(&act.id), 120)
            .expect("accept");
        let first = store
            .close_act(&accounts, &act.helper, &act.id, None, 130)
            .expect("first key");
        assert!(first.minted.is_empty());
        let second = store
            .close_act(&accounts, &act.receiver, &act.id, Some("sage"), 140)
            .expect("second key");
        assert_eq!(second.minted.len(), 3);
        assert_eq!(second.minted[0].amount, 3);
        assert_eq!(second.minted[1].amount, 3);
        assert_eq!(second.minted[2].member, "sage");
        assert_eq!(second.minted[2].amount, 3);
        assert_eq!(second.act.third_key_form.as_deref(), Some("named_witness"));
        assert_eq!(second.act.witness.as_deref(), Some("sage"));
    }

    #[test]
    fn an_errand_close_naming_a_pair_member_or_a_non_member_records_without_a_witness_mint() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_s, store) = store();
        // Pair member named.
        let card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "OTHER",
                "time",
                "A quick hand",
                "A quick hand, as the card says.",
                "errand",
                None,
                100,
                None,
            )
            .expect("card");
        let minted = close_out(&store, &accounts, &card, "dame", Some("dame"));
        assert_eq!(minted.len(), 2);
        let act = store
            .act_by_id(&minted[0].act_id)
            .expect("act")
            .expect("act");
        assert_eq!(act.third_key_form.as_deref(), Some("named_witness"));
        assert_eq!(act.witness.as_deref(), Some("dame"));
        // Non-member named.
        let card2 = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "OTHER",
                "time",
                "Another hand",
                "Another hand, as the card says.",
                "errand",
                None,
                200,
                None,
            )
            .expect("card2");
        let minted2 = close_out(&store, &accounts, &card2, "dame", Some("ghost"));
        assert_eq!(minted2.len(), 2);
        let act2 = store
            .act_by_id(&minted2[0].act_id)
            .expect("act")
            .expect("act");
        assert_eq!(act2.third_key_form.as_deref(), Some("named_witness"));
        assert_eq!(act2.witness.as_deref(), Some("ghost"));
    }

    #[test]
    fn an_ordinary_errand_close_has_no_third_key_form() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "OTHER",
                "time",
                "A quick hand",
                "A quick hand, as the card says.",
                "errand",
                None,
                100,
                None,
            )
            .expect("card");
        let minted = close_out(&store, &accounts, &card, "dame", None);
        assert_eq!(minted.len(), 2);
        let act = store
            .act_by_id(&minted[0].act_id)
            .expect("act")
            .expect("act");
        assert_eq!(act.third_key_form, None);
        assert_eq!(act.witness, None);
    }

    #[test]
    fn the_cluster_discount_rests_a_ring_witness_on_a_task_and_counts_a_stranger() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "sage", "rue"]);
        let (_s, store) = store();
        let (act, minted) = close_full(
            &store,
            &accounts,
            "knight",
            "dame",
            "task",
            Some("sage"),
            10_000,
        );
        assert_eq!(minted.len(), 3);
        assert_eq!(minted[2].member, "sage");
        assert_eq!(minted[2].amount, 3, "a new witness counts");
        assert_eq!(act.witness_cluster_closed, Some(false));
        let (act, minted) = close_full(
            &store,
            &accounts,
            "knight",
            "dame",
            "task",
            Some("sage"),
            20_000,
        );
        assert_eq!(minted[2].member, "sage");
        assert_eq!(minted[2].amount, 0);
        let note = note_for(&act, "sage");
        assert_eq!(note.rest.as_deref(), Some("cluster"));
        assert_eq!(note.words, CLUSTER_REST_WORDS);
        assert_eq!(act.witness_cluster_closed, Some(true));
        close_full(&store, &accounts, "rue", "knight", "errand", None, 30_000);
        let (act, minted) = close_full(
            &store,
            &accounts,
            "knight",
            "dame",
            "task",
            Some("rue"),
            40_000,
        );
        assert_eq!(minted[2].member, "rue");
        assert_eq!(minted[2].amount, 3, "a stranger's witness counts");
        assert_eq!(act.witness_cluster_closed, Some(false));
    }

    #[test]
    fn gifts_light_rest_and_relight_stand_a_standing_offer() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "kid"]);
        accounts.set_family("kid", true, 100).expect("mark family");
        let (_s, store) = store();
        let answer = "Brakes and batteries\nI can look at brakes and batteries on Saturdays.";
        let (offer, card) = store
            .light_gift(&accounts, "dame", "talent", answer, None, "task", 1_000)
            .expect("light");
        assert_eq!(offer.member, "dame");
        assert_eq!(offer.gift, "talent");
        assert_eq!(offer.card_id, card.id);
        assert_eq!(card.kind, CardKind::Offer);
        assert_eq!(card.family, "OTHER");
        assert_eq!(card.gift, "talent");
        assert_eq!(card.title, "Brakes and batteries");
        assert_eq!(card.words, answer);
        assert_eq!(card.expires_at, None);
        assert_eq!(card.board, "Crestview");
        assert_eq!(card.state, CardState::Open);
        // Reading reads lit with the card.
        let reading = store.gift_reading("dame").expect("reading");
        assert_eq!(reading.len(), 3);
        assert_eq!(reading[1].0, "talent");
        let entry = gift_entry_json(
            "talent",
            "TALENT",
            Some(answer),
            &(reading[1].1.clone(), reading[1].2.clone()),
        );
        assert_eq!(entry["state"], "lit");
        assert_eq!(entry["card"]["id"], card.id.as_str());
        assert_eq!(entry["lit_at"], json!(1_000));
        // Double-light refuses whole.
        let err = store
            .light_gift(&accounts, "dame", "talent", answer, None, "task", 1_100)
            .unwrap_err();
        assert_eq!(err, GIFT_ALREADY_LIT_WORDS);
        // The standing offer never composts.
        let board = store
            .board_cards(PLACE, 1_000 + 40 * 86_400)
            .expect("board");
        let standing = board
            .iter()
            .find(|c| c.id == card.id)
            .expect("standing offer still on board");
        assert_eq!(standing.state, CardState::Open);
        // Rest withdraws the open card and the reading rests.
        let removed = store
            .rest_gift(&accounts, "dame", "talent", 1_200)
            .expect("rest");
        assert_eq!(removed.card_id, card.id);
        assert_eq!(
            store
                .card_by_id(&card.id)
                .expect("card")
                .expect("card")
                .state,
            CardState::Withdrawn
        );
        let reading = store.gift_reading("dame").expect("reading");
        let entry = gift_entry_json(
            "talent",
            "TALENT",
            Some(answer),
            &(reading[1].1.clone(), reading[1].2.clone()),
        );
        assert_eq!(entry["state"], "rested");
        // Rest again refuses whole.
        let err = store
            .rest_gift(&accounts, "dame", "talent", 1_300)
            .unwrap_err();
        assert_eq!(err, GIFT_NOT_LIT_WORDS);
        // Light after rest stands a fresh card.
        let (_offer2, card2) = store
            .light_gift(&accounts, "dame", "talent", answer, None, "task", 1_400)
            .expect("relight");
        assert_ne!(card2.id, card.id);
        assert_eq!(card2.state, CardState::Open);
        // An answer carrying a home address refuses whole and writes nothing.
        let err = store
            .light_gift(
                &accounts,
                "dame",
                "time",
                "Come to 123 Main Street and help.",
                None,
                "errand",
                1_500,
            )
            .unwrap_err();
        assert!(err.contains("never carries a home address"), "{err}");
        let reading = store.gift_reading("dame").expect("reading");
        assert!(reading[0].1.is_none(), "no record written by the refusal");
        assert!(reading[0].2.is_none());
        // Family refusal at light and rest.
        let err = store
            .light_gift(
                &accounts,
                "kid",
                "time",
                "Saturday mornings.",
                None,
                "errand",
                1_600,
            )
            .unwrap_err();
        assert_eq!(err, FAMILY_WORDS);
        let err = store
            .rest_gift(&accounts, "kid", "time", 1_600)
            .unwrap_err();
        assert_eq!(err, FAMILY_WORDS);
        // Blank words refuse.
        let err = store
            .light_gift(&accounts, "dame", "treasure", "   ", None, "errand", 1_700)
            .unwrap_err();
        assert_eq!(err, GIFT_NO_WORDS_WORDS);
    }

    #[test]
    fn a_legacy_store_without_gift_offers_reads_all_rested() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("benevolence.json");
        std::fs::write(&path, r#"{"cards":[],"acts":[],"boards":[]}"#).expect("write legacy shape");
        let store = BenevolenceStore::load_from_paths(path, dir.path().join("standing.jsonl"))
            .expect("load");
        let reading = store.gift_reading("knight").expect("reading");
        assert_eq!(reading.len(), 3);
        for (gift, offer, card) in &reading {
            assert!(offer.is_none());
            assert!(card.is_none());
            let entry = gift_entry_json(
                gift,
                &gift.to_uppercase(),
                None,
                &(offer.clone(), card.clone()),
            );
            assert_eq!(entry["state"], "rested");
            assert_eq!(entry["card"], Value::Null);
            assert_eq!(entry["lit_at"], Value::Null);
        }
    }

    #[test]
    fn an_answered_standing_offer_reads_rested_after_close_and_relights_fresh() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let (_offer, card) = store
            .light_gift(
                &accounts,
                "dame",
                "time",
                "Saturday mornings, a truck",
                None,
                "errand",
                1_000,
            )
            .expect("light");
        let act = store
            .answer(&accounts, "knight", &card.id, 1_100)
            .expect("answer");
        store
            .accept(&accounts, "dame", &card.id, Some(&act.id), 1_200)
            .expect("accept");
        store
            .close_act(&accounts, &act.helper, &act.id, None, 1_300)
            .expect("first key");
        store
            .close_act(&accounts, &act.receiver, &act.id, None, 1_400)
            .expect("second key");
        let reading = store.gift_reading("dame").expect("reading");
        let entry = gift_entry_json(
            "time",
            "TIME",
            Some("Saturday mornings, a truck"),
            &(reading[0].1.clone(), reading[0].2.clone()),
        );
        assert_eq!(
            entry["state"], "rested",
            "a closed card reads rested: {entry}"
        );
        let (_offer2, card2) = store
            .light_gift(
                &accounts,
                "dame",
                "time",
                "Saturday mornings, a truck",
                None,
                "errand",
                1_500,
            )
            .expect("relight replaces the stale record");
        assert_ne!(card2.id, card.id);
        let reading = store.gift_reading("dame").expect("reading");
        assert_eq!(reading[0].1.as_ref().expect("offer").card_id, card2.id);
        let entry = gift_entry_json(
            "time",
            "TIME",
            Some("Saturday mornings, a truck"),
            &(reading[0].1.clone(), reading[0].2.clone()),
        );
        assert_eq!(entry["state"], "lit");
    }

    fn activate_account(store: &AccountsStore, name: &str, code: &str, now: u64) {
        let ticket = store
            .begin_activation(name, code, now)
            .expect("begin activation");
        let pubkey = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7u8; 32]);
        store
            .complete_activation(
                &ticket,
                "correct horse battery",
                &format!("{name}@example.com"),
                &pubkey,
                None,
                now,
            )
            .expect("complete activation");
    }

    /// Founder (active, founding) who invited the steward;
    /// sage and dame stand seeded beside them.
    fn accounts_with_inviter() -> (tempfile::TempDir, AccountsStore) {
        let dir = tempdir().expect("tempdir");
        let store = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        store.seed_account("founder", 100).expect("seed founder");
        store.mark_founding("founder", 100).expect("mark founding");
        let code = store.issue_code("founder", 100).expect("issue code");
        activate_account(&store, "founder", &code, 100);
        store
            .issue_invite("founder", "steward", 100)
            .expect("invite steward");
        store.seed_account("sage", 100).expect("seed sage");
        store.seed_account("dame", 100).expect("seed dame");
        (dir, store)
    }

    fn raise_pantry(store: &BenevolenceStore, accounts: &AccountsStore, steward: &str) -> Hearth {
        store
            .raise_hearth(
                accounts,
                steward,
                None,
                "Crestview Food Bank",
                "Downtown",
                "We hand out groceries every Saturday morning.",
                100,
            )
            .expect("raise hearth")
    }

    /// Post a hearth card as its steward, answer it as
    /// `answerer`, accept, and close with both keys. Returns
    /// the closed act and the completing close's lines.
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    fn close_hearth_card(
        store: &BenevolenceStore,
        accounts: &AccountsStore,
        steward: &str,
        hearth_id: &str,
        kind: &str,
        family: &str,
        band: &str,
        answerer: &str,
    ) -> (Act, Vec<StandingLine>) {
        let card = store
            .create_card(
                accounts,
                steward,
                None,
                kind,
                family,
                "time",
                "Saturday hands",
                "Two hands for the Saturday work, as the card says.",
                band,
                None,
                200,
                Some(hearth_id),
            )
            .expect("hearth card");
        let act = store
            .answer(accounts, answerer, &card.id, 210)
            .expect("answer");
        store
            .accept(accounts, steward, &card.id, Some(&act.id), 220)
            .expect("accept");
        let first = store
            .close_act(accounts, &act.helper, &act.id, None, 230)
            .expect("first key");
        assert!(first.minted.is_empty(), "the first key mints nothing");
        let second = store
            .close_act(accounts, &act.receiver, &act.id, None, 240)
            .expect("second key");
        (second.act, second.minted)
    }

    #[test]
    fn a_hearth_raises_unproven_and_its_refusals_speak_plainly() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "kid"]);
        accounts.set_family("kid", true, 100).expect("mark family");
        let (_s, store) = store();
        // The family gate stands on the hearth roads too (§5.5).
        let err = store
            .raise_hearth(
                &accounts,
                "kid",
                None,
                "Crestview Food Bank",
                "Downtown",
                "We hand out groceries.",
                100,
            )
            .unwrap_err();
        assert_eq!(err, FAMILY_WORDS);
        // A hearth stands on a STANDING board only: an unborn
        // board refuses, and a hearth raise births nothing.
        let err = store
            .raise_hearth(
                &accounts,
                "knight",
                Some("Niceville"),
                "Niceville Pantry",
                "Old Town",
                "We hand out groceries.",
                100,
            )
            .unwrap_err();
        assert_eq!(
            err,
            "There is no board standing at Niceville yet. A hearth stands on a place board; the board opens with its first offer."
        );
        assert_eq!(
            store.boards(100).expect("boards").len(),
            1,
            "no board was born"
        );
        // The name law.
        for bad in ["", &"x".repeat(81)] {
            let err = store
                .raise_hearth(
                    &accounts,
                    "knight",
                    None,
                    bad,
                    "Downtown",
                    "We hand out groceries.",
                    100,
                )
                .unwrap_err();
            assert_eq!(
                err,
                "A hearth's name is the org's real name — 1 to 80 letters."
            );
        }
        // The rough-where law.
        for bad in ["", &"x".repeat(81)] {
            let err = store
                .raise_hearth(
                    &accounts,
                    "knight",
                    None,
                    "Crestview Food Bank",
                    bad,
                    "We hand out groceries.",
                    100,
                )
                .unwrap_err();
            assert_eq!(
                err,
                "A hearth's rough where is its place board and a neighborhood name — 1 to 80 letters, never an address."
            );
        }
        // The about law.
        for bad in ["", &"x".repeat(2001)] {
            let err = store
                .raise_hearth(
                    &accounts,
                    "knight",
                    None,
                    "Crestview Food Bank",
                    "Downtown",
                    bad,
                    100,
                )
                .unwrap_err();
            assert_eq!(err, "Say what the org does — 1 to 2000 letters.");
        }
        // The composer's law stands over a hearth's words: an
        // address in the about, a child named in the about —
        // refused in its words, writing nothing.
        let err = store
            .raise_hearth(
                &accounts,
                "knight",
                None,
                "Crestview Food Bank",
                "Downtown",
                "Come to 123 Main Street for food.",
                100,
            )
            .unwrap_err();
        assert!(err.contains("never carries a home address"), "{err}");
        let err = store
            .raise_hearth(
                &accounts,
                "knight",
                None,
                "Crestview Food Bank",
                "Downtown",
                "We watch children after school.",
                100,
            )
            .unwrap_err();
        assert!(err.contains("cannot name a child"), "{err}");
        assert!(
            store.hearths(None).expect("hearths").is_empty(),
            "the refusals wrote nothing"
        );
        // The raise stands: unproven, the steward answering.
        let hearth = raise_pantry(&store, &accounts, "knight");
        assert_eq!(hearth.place, "Crestview");
        assert_eq!(hearth.name, "Crestview Food Bank");
        assert_eq!(hearth.neighborhood, "Downtown");
        assert_eq!(hearth.steward, "knight");
        assert_eq!(hearth.state, HearthState::Unproven);
        assert_eq!(hearth.raised_at, 100);
        assert_eq!(hearth.proven_by, None);
        let view = hearth_json(&hearth);
        assert_eq!(view["state"], "unproven");
        assert_eq!(view["proven_by"], Value::Null);
        assert_eq!(view["proven_at"], Value::Null);
        assert_eq!(view["fallen_by"], Value::Null);
        assert_eq!(view["fallen_reason"], Value::Null);
        // One standing hearth per org per place: the same name
        // folded, raised by another member, refuses whole.
        let err = store
            .raise_hearth(
                &accounts,
                "dame",
                None,
                "crestview food bank",
                "Downtown",
                "We hand out groceries.",
                110,
            )
            .unwrap_err();
        assert_eq!(
            err,
            "A hearth for Crestview Food Bank already stands on the Crestview board, kept by knight."
        );
        assert_eq!(store.hearths(None).expect("hearths").len(), 1);
    }

    #[test]
    fn a_hearth_is_proven_by_a_visit_neither_steward_nor_inviter() {
        let (_a, accounts) = accounts_with_inviter();
        assert_eq!(accounts.inviter_of("steward").as_deref(), Some("founder"));
        assert_eq!(accounts.inviter_of("sage"), None);
        let (_s, store) = store();
        let hearth = raise_pantry(&store, &accounts, "steward");
        // No such hearth.
        let err = store
            .witness_hearth(&accounts, "sage", "no-such-hearth", 110)
            .unwrap_err();
        assert_eq!(err, "No such hearth.");
        // The steward cannot prove their own hearth.
        let err = store
            .witness_hearth(&accounts, "steward", &hearth.id, 110)
            .unwrap_err();
        assert_eq!(
            err,
            "A hearth is proven by another member's visit — its own steward cannot prove it."
        );
        // Nor can the steward's inviter.
        let err = store
            .witness_hearth(&accounts, "founder", &hearth.id, 110)
            .unwrap_err();
        assert_eq!(
            err,
            "The visit that proves a hearth comes from a member who is neither its steward nor the steward's inviter."
        );
        // Sage's visit proves it: the fact stands in the Book,
        // and NO Standing line is written by a visit.
        let proven = store
            .witness_hearth(&accounts, "sage", &hearth.id, 120)
            .expect("prove");
        assert_eq!(proven.state, HearthState::Proven);
        assert_eq!(proven.proven_by.as_deref(), Some("sage"));
        assert_eq!(proven.proven_at, Some(120));
        let view = hearth_json(&proven);
        assert_eq!(view["state"], "proven");
        assert_eq!(view["proven_by"], "sage");
        assert_eq!(view["proven_at"], json!(120));
        assert!(
            store.all_standing().expect("standing").is_empty(),
            "a visit mints nothing"
        );
        // Proven is proven: a second visit refuses.
        let err = store
            .witness_hearth(&accounts, "dame", &hearth.id, 130)
            .unwrap_err();
        assert_eq!(err, "This hearth already stands proven.");
    }

    #[test]
    fn hearth_cards_post_by_the_steward_on_its_own_board_only() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let hearth = raise_pantry(&store, &accounts, "knight");
        // No such hearth.
        let err = store
            .create_card(
                &accounts,
                "knight",
                None,
                "ask",
                "SHIFTS",
                "time",
                "Saturday hands",
                "Two hands for Saturday.",
                "errand",
                None,
                200,
                Some("no-such-hearth"),
            )
            .unwrap_err();
        assert_eq!(err, "No such hearth.");
        // Only the steward posts for the hearth.
        let err = store
            .create_card(
                &accounts,
                "dame",
                None,
                "ask",
                "SHIFTS",
                "time",
                "Saturday hands",
                "Two hands for Saturday.",
                "errand",
                None,
                200,
                Some(&hearth.id),
            )
            .unwrap_err();
        assert_eq!(err, "Only the hearth's steward posts for the hearth.");
        // Its cards stand on its own place board: Niceville is
        // born by an ordinary offer, and the hearth's card
        // still refuses to stand there.
        store
            .create_card(
                &accounts,
                "knight",
                Some("Niceville"),
                "offer",
                "TABLE",
                "time",
                "Soup Sundays",
                "I cook too much on Sundays.",
                "errand",
                None,
                200,
                None,
            )
            .expect("founding offer");
        let err = store
            .create_card(
                &accounts,
                "knight",
                Some("Niceville"),
                "ask",
                "SHIFTS",
                "time",
                "Saturday hands",
                "Two hands for Saturday.",
                "errand",
                None,
                210,
                Some(&hearth.id),
            )
            .unwrap_err();
        assert_eq!(err, "A hearth's cards stand on its own place board.");
        // The steward's card on the hearth's own board stands,
        // wearing the hearth, UNPROVEN in plain sight.
        let card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "ask",
                "SHIFTS",
                "time",
                "Saturday hands",
                "Two hands for Saturday.",
                "errand",
                None,
                220,
                Some(&hearth.id),
            )
            .expect("hearth card");
        assert_eq!(card.hearth.as_deref(), Some(hearth.id.as_str()));
        let standing = store
            .hearth_by_id(&hearth.id)
            .expect("hearth")
            .expect("hearth");
        let view = card_json(&card, Some(&standing));
        assert_eq!(view["hearth"]["id"], hearth.id.as_str());
        assert_eq!(view["hearth"]["name"], "Crestview Food Bank");
        assert_eq!(view["hearth"]["state"], "unproven");
        // An ordinary card carries no hearth.
        let plain = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "TABLE",
                "time",
                "Soup",
                "I cooked too much.",
                "errand",
                None,
                230,
                None,
            )
            .expect("plain card");
        assert_eq!(plain.hearth, None);
        assert_eq!(card_json(&plain, None)["hearth"], Value::Null);
    }

    #[test]
    fn a_shifts_hearth_act_mints_helper_and_steward_witness_only() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let hearth = raise_pantry(&store, &accounts, "knight");
        // The steward cannot work their own hearth's card.
        let card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "ask",
                "SHIFTS",
                "time",
                "Saturday hands",
                "Two hands for Saturday.",
                "task",
                None,
                150,
                Some(&hearth.id),
            )
            .expect("shift card");
        let err = store
            .answer(&accounts, "knight", &card.id, 160)
            .unwrap_err();
        assert_eq!(err, "You cannot answer your own card.");
        // The full shift: dame works it, knight answers for
        // the org — helper is the worker, receiver the steward.
        let (act, minted) = close_hearth_card(
            &store, &accounts, "knight", &hearth.id, "ask", "SHIFTS", "task", "dame",
        );
        assert_eq!(act.helper, "dame");
        assert_eq!(act.receiver, "knight");
        assert_eq!(act.hearth.as_deref(), Some(hearth.id.as_str()));
        assert_eq!(act.hearth_name.as_deref(), Some("Crestview Food Bank"));
        let view = act_json(&act);
        assert_eq!(view["hearth"]["id"], hearth.id.as_str());
        assert_eq!(view["hearth"]["name"], "Crestview Food Bank");
        // The mint: the helper's band, then the steward's
        // witness 3 — and NO receiver candidate: the receiver
        // is the org, which holds no score.
        assert_eq!(minted.len(), 2, "{minted:?}");
        assert_eq!(minted[0].member, "dame");
        assert_eq!(minted[0].amount, 9, "a Task mints the helper 9");
        assert_eq!(minted[0].role, "helper");
        assert_eq!(minted[1].member, "knight");
        assert_eq!(minted[1].amount, 3, "the steward witnesses the shift for 3");
        assert_eq!(minted[1].role, "witness");
        assert_eq!(act.mint_notes.len(), 2);
        assert!(
            act.mint_notes.iter().all(|note| note.role != "receiver"),
            "no receiver candidate stands on a hearth act: {:?}",
            act.mint_notes
        );
        // The steward stands as the act's witness, in the
        // named-witness form.
        assert_eq!(act.witness.as_deref(), Some("knight"));
        assert_eq!(act.third_key_form.as_deref(), Some("named_witness"));
        let (dame_total, _) = store.standing_for("dame").expect("standing");
        let (knight_total, _) = store.standing_for("knight").expect("standing");
        assert_eq!(dame_total, 9);
        assert_eq!(knight_total, 3);
        assert!(store.verify_standing().expect("verify"));
    }

    #[test]
    fn a_need_card_hearth_act_mints_the_helper_only() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let hearth = raise_pantry(&store, &accounts, "knight");
        let (act, minted) = close_hearth_card(
            &store, &accounts, "knight", &hearth.id, "ask", "TABLE", "errand", "dame",
        );
        assert_eq!(act.helper, "dame");
        assert_eq!(act.receiver, "knight");
        // Helper only: no receiver line for the org, and no
        // steward-witness line off the SHIFTS family.
        assert_eq!(minted.len(), 1, "{minted:?}");
        assert_eq!(minted[0].member, "dame");
        assert_eq!(minted[0].amount, 3);
        assert_eq!(minted[0].role, "helper");
        assert_eq!(act.mint_notes.len(), 1);
        assert_eq!(act.witness, None);
        assert_eq!(act.third_key_form, None);
        let (knight_total, _) = store.standing_for("knight").expect("standing");
        assert_eq!(knight_total, 0, "the org's steward mints nothing here");
        // The hearth rule derives the parties whatever the
        // kind: even an OFFER card's answerer works it, and the
        // steward receives — the reverse of an ordinary offer.
        let card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "TABLE",
                "time",
                "A spare van",
                "The pantry van, Saturdays.",
                "errand",
                None,
                300,
                Some(&hearth.id),
            )
            .expect("hearth offer");
        let act = store
            .answer(&accounts, "dame", &card.id, 310)
            .expect("answer");
        assert_eq!(act.helper, "dame");
        assert_eq!(act.receiver, "knight");
    }

    #[test]
    fn a_fallen_hearth_stops_its_cards_and_the_org_can_rise_again() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let hearth = raise_pantry(&store, &accounts, "knight");
        let post = |store: &BenevolenceStore, title: &str, now: u64| {
            store
                .create_card(
                    &accounts,
                    "knight",
                    None,
                    "ask",
                    "SHIFTS",
                    "time",
                    title,
                    "Hands for the Saturday work.",
                    "errand",
                    None,
                    now,
                    Some(&hearth.id),
                )
                .expect("hearth card")
        };
        let open_card = post(&store, "Open hands", 200);
        let answered_card = post(&store, "Answered hands", 201);
        store
            .answer(&accounts, "dame", &answered_card.id, 210)
            .expect("answer");
        let accepted_card = post(&store, "Accepted hands", 202);
        let accepted_act = store
            .answer(&accounts, "dame", &accepted_card.id, 210)
            .expect("answer");
        store
            .accept(
                &accounts,
                "knight",
                &accepted_card.id,
                Some(&accepted_act.id),
                220,
            )
            .expect("accept");
        let plain_card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "offer",
                "TABLE",
                "time",
                "Soup",
                "I cooked too much.",
                "errand",
                None,
                203,
                None,
            )
            .expect("plain card");
        // The fall's own refusals.
        let err = store
            .fall_hearth("knight", &hearth.id, "  ", 300)
            .unwrap_err();
        assert_eq!(err, "A hearth falls for a stated reason.");
        let err = store
            .fall_hearth("knight", "no-such-hearth", "Gone.", 300)
            .unwrap_err();
        assert_eq!(err, "No such hearth.");
        // The fall stands, with its record whole.
        let fallen = store
            .fall_hearth(
                "knight",
                &hearth.id,
                "The pantry closed its doors in October.",
                300,
            )
            .expect("fall");
        assert_eq!(fallen.state, HearthState::Fallen);
        assert_eq!(fallen.fallen_by.as_deref(), Some("knight"));
        assert_eq!(fallen.fallen_at, Some(300));
        assert_eq!(
            fallen.fallen_reason.as_deref(),
            Some("The pantry closed its doors in October.")
        );
        let view = hearth_json(&fallen);
        assert_eq!(view["state"], "fallen");
        assert_eq!(
            view["fallen_reason"],
            "The pantry closed its doors in October."
        );
        let err = store
            .fall_hearth("knight", &hearth.id, "Again.", 310)
            .unwrap_err();
        assert_eq!(err, "This hearth has already fallen.");
        // Its cards stop: Open and Answered withdraw in the
        // same save; the Accepted card lives out its lifecycle;
        // an ordinary card of the steward's is untouched.
        let state_of = |id: &str| store.card_by_id(id).expect("card").expect("card").state;
        assert_eq!(state_of(&open_card.id), CardState::Withdrawn);
        assert_eq!(state_of(&answered_card.id), CardState::Withdrawn);
        assert_eq!(state_of(&accepted_card.id), CardState::Accepted);
        assert_eq!(state_of(&plain_card.id), CardState::Open);
        // No new cards for a fallen hearth, and no proving it.
        let err = store
            .create_card(
                &accounts,
                "knight",
                None,
                "ask",
                "SHIFTS",
                "time",
                "More hands",
                "Hands for Saturday.",
                "errand",
                None,
                320,
                Some(&hearth.id),
            )
            .unwrap_err();
        assert_eq!(err, "This hearth has fallen. Its cards have stopped.");
        let err = store
            .witness_hearth(&accounts, "dame", &hearth.id, 320)
            .unwrap_err();
        assert_eq!(err, "This hearth has fallen; it cannot be proven now.");
        // Its history stays readable: the fallen hearth reads
        // on the list, after the standing ones.
        let all = store.hearths(None).expect("hearths");
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].state, HearthState::Fallen);
        // Any member may raise the org again under a new
        // steward (§6.4): the fallen hearth does not block it.
        let raised = store
            .raise_hearth(
                &accounts,
                "dame",
                None,
                "Crestview Food Bank",
                "Downtown",
                "We hand out groceries every Saturday morning.",
                400,
            )
            .expect("re-raise");
        assert_ne!(raised.id, hearth.id);
        assert_eq!(raised.steward, "dame");
        assert_eq!(raised.state, HearthState::Unproven);
        let all = store.hearths(None).expect("hearths");
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, raised.id, "standing hearths read first");
        assert_eq!(all[1].id, hearth.id, "the fallen read after");
        // The place filter folds.
        assert_eq!(store.hearths(Some("crestview")).expect("hearths").len(), 2);
        assert!(
            store
                .hearths(Some("Niceville"))
                .expect("hearths")
                .is_empty()
        );
    }

    #[test]
    fn a_steward_cannot_witness_their_own_shift() {
        let (_a, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_s, store) = store();
        let hearth = raise_pantry(&store, &accounts, "knight");
        let card = store
            .create_card(
                &accounts,
                "knight",
                None,
                "ask",
                "SHIFTS",
                "time",
                "Saturday hands",
                "Two hands for Saturday.",
                "errand",
                None,
                150,
                Some(&hearth.id),
            )
            .expect("shift card");
        // Hand-built: an act whose helper and receiver are the
        // one steward — unreachable through the roads, but the
        // no-self-witness rule stands in the store (§6.2).
        let hand_act = |id: &str| Act {
            id: id.to_string(),
            card_id: card.id.clone(),
            title: card.title.clone(),
            family: "SHIFTS".to_string(),
            band: Band::Errand,
            hearth: Some(hearth.id.clone()),
            hearth_name: Some(hearth.name.clone()),
            answerer: "knight".to_string(),
            helper: "knight".to_string(),
            receiver: "knight".to_string(),
            state: ActState::Open,
            close_pending_by: None,
            close_keys: Vec::new(),
            witness: None,
            third_key_form: None,
            talk_thread_id: None,
            mint_notes: Vec::new(),
            witness_cluster_closed: None,
            created_at: 200,
            closed_at: None,
        };
        {
            let mut inner = store.inner.lock().expect("lock");
            inner.data.acts.push(hand_act("act-self"));
        }
        let outcome = store
            .close_act(&accounts, "knight", "act-self", None, 300)
            .expect("close");
        assert_eq!(
            outcome.act.state,
            ActState::Closed,
            "the close completes on its keys"
        );
        assert!(!outcome.minted.is_empty());
        assert!(
            outcome.minted.iter().all(|line| line.amount == 0),
            "an unwitnessed close mints nothing: {:?}",
            outcome.minted
        );
        assert!(!outcome.act.mint_notes.is_empty());
        for note in &outcome.act.mint_notes {
            assert_eq!(note.rest.as_deref(), Some("unwitnessed"));
            assert_eq!(note.words, UNWITNESSED_REST_WORDS);
        }
        let (total, _) = store.standing_for("knight").expect("standing");
        assert_eq!(total, 0);
        assert!(store.verify_standing().expect("verify"));
        // With a distinct named witness standing, the same
        // shape mints: the named witness is the second key of
        // fact.
        {
            let mut inner = store.inner.lock().expect("lock");
            inner.data.acts.push(hand_act("act-self-witnessed"));
        }
        let outcome = store
            .close_act(&accounts, "knight", "act-self-witnessed", Some("sage"), 400)
            .expect("close witnessed");
        assert_eq!(outcome.act.witness.as_deref(), Some("sage"));
        assert!(
            outcome.minted.iter().all(|line| line.amount == 3),
            "every candidate mints with a true witness standing: {:?}",
            outcome.minted
        );
        assert!(
            outcome
                .minted
                .iter()
                .any(|line| line.member == "sage" && line.role == "witness")
        );
        let (sage_total, _) = store.standing_for("sage").expect("standing");
        assert_eq!(sage_total, 3);
        assert!(store.verify_standing().expect("verify"));
    }

    #[test]
    fn a_pre_b3_store_loads_with_no_hearths_and_records_unchanged() {
        // A benevolence.json written before B3: a card, an act,
        // and a pattern with no hearth fields anywhere.
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("benevolence.json");
        std::fs::write(
            &path,
            r#"{"cards":[{"id":"card-1","author":"knight","board":"Crestview","kind":"offer","family":"WHEELS","gift":"talent","title":"Brakes","words":"Saturday.","band":"task","state":"closed","created_at":100,"closed_at":140}],"acts":[{"id":"act-1","card_id":"card-1","title":"Brakes","family":"WHEELS","band":"task","answerer":"dame","helper":"knight","receiver":"dame","state":"closed","created_at":110,"closed_at":140}],"boards":[{"name":"Crestview","place_id":null}],"patterns":[{"id":"pat-1","act_id":"act-1","author":"knight","note":"How we did it.","created_at":150}]}"#,
        )
        .expect("write pre-B3 shape");
        let store = BenevolenceStore::load_from_paths(path, dir.path().join("standing.jsonl"))
            .expect("load");
        assert!(store.hearths(None).expect("hearths").is_empty());
        let card = store.card_by_id("card-1").expect("card").expect("card");
        assert_eq!(card.hearth, None);
        assert_eq!(card_json(&card, None)["hearth"], Value::Null);
        let act = store.act_by_id("act-1").expect("act").expect("act");
        assert_eq!(act.hearth, None);
        assert_eq!(act.hearth_name, None);
        assert_eq!(act_json(&act)["hearth"], Value::Null);
        let patterns = store.patterns().expect("patterns");
        assert_eq!(patterns.len(), 1);
        assert_eq!(patterns[0].0.hearth, None);
        assert_eq!(
            pattern_json(&patterns[0].0, &patterns[0].1)["hearth"],
            Value::Null
        );
    }

    #[test]
    fn a_pattern_on_a_hearth_act_carries_the_hearth() {
        let (_a, accounts) = accounts_with(&["knight", "dame"]);
        let (_s, store) = store();
        let hearth = raise_pantry(&store, &accounts, "knight");
        let (act, _minted) = close_hearth_card(
            &store, &accounts, "knight", &hearth.id, "ask", "SHIFTS", "task", "dame",
        );
        // The worker marks it: hearths accumulate patterns too
        // (§6.3), and the pattern carries the hearth with it.
        let pattern = store
            .mark_pattern(
                &accounts,
                "dame",
                &act.id,
                "Two people to a van, boxes taped before the doors open.",
                300,
            )
            .expect("mark");
        assert_eq!(pattern.hearth.as_deref(), Some(hearth.id.as_str()));
        assert_eq!(pattern.hearth_name.as_deref(), Some("Crestview Food Bank"));
        let view = pattern_json(&pattern, &act);
        assert_eq!(view["hearth"]["id"], hearth.id.as_str());
        assert_eq!(view["hearth"]["name"], "Crestview Food Bank");
        let shelf = store.patterns().expect("patterns");
        assert_eq!(shelf.len(), 1);
        assert_eq!(shelf[0].0.id, pattern.id);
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
        assert!(
            !object.contains_key("standing"),
            "no standing on a work record"
        );
        assert!(!object.contains_key("amount"), "no amount on a work record");
    }
}
