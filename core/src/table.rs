//! The Round Table — where bad things are judged.
//!
//! Talk is the private pair channel; the Table is the commons
//! court. A member brings a spoken message before the Table (a
//! flag), the members who have chosen to sit judge it, and the
//! verdict carries itself out: no founder in the loop, no hand on
//! the scale after the votes are counted. Sitting is voluntary —
//! a member may take a seat or leave it at any time, and nobody
//! is made to judge.
//!
//! The rules of the court, as the store keeps them:
//!
//! - A flag opens a case against one Talk message, with the
//!   words snapshotted into the case (the Talk record itself is
//!   never the case's evidence copy — and is never deleted,
//!   only marked removed when a verdict says so). A message
//!   already under an open case cannot be flagged again.
//! - Only the seated may vote, and never on their own words.
//!   One member, one verdict per case.
//! - A case decides the moment one verdict — keep or remove —
//!   holds a majority of the eligible voters: the members
//!   seated at that moment, minus the message's author. A tie,
//!   or no majority yet, leaves the case open.
//! - Execution is automatic and immediate: a remove verdict
//!   marks the message removed in the Talk store (listings
//!   withhold its words; the record stays), a keep verdict
//!   closes the case with the message untouched.
//!
//! Every case opened and every verdict decided is appended to
//! the ledger kept in this same file. The ledger is public —
//! every member reads the whole of it — and it is the Hunt's
//! ledger in embryo: when the Hunt stands up, its record is
//! this one, grown.
//!
//! Persistence mirrors `messages.rs`: one JSON file in the
//! state dir (`table.json`), a `Mutex`-guarded in-memory copy,
//! mode 0600, rewritten whole on each change — the right size
//! for a small world's court.
//!
//! THE TEN MARKS (EXPANSION §16.3) — the flag grew a language.
//! A member no longer only flags a message; they mark it, with
//! one of the ten canonical marks, and the marks are counted
//! arithmetic, never an algorithm: counts are raw and whole,
//! standing never multiplies a mark, and one member holds at
//! most one mark of each kind per message (placing a held mark
//! again withdraws it; the change is the member's own). Three
//! of the marks move the world by themselves:
//!
//! - 🚩 Flag opens a case (the plain flag above, now spoken in
//!   the marks' tongue), or attaches to the case already open.
//! - 🔥 Quarantine is the Hunt's mark (§16.5): it opens a
//!   Hunt-class case — the words are sealed (the case carries
//!   only their hash and category, never the words) — and in
//!   the hand of a member holding Hunt duty it quarantines the
//!   words at once, before any vote. The founders are told the
//!   moment a Hunt case stands (see `routes::table`).
//! - 👎 Sink, 🛡️ Protect, and 👀 Witness are the collapse
//!   arithmetic: when net Sink (sinks minus protects minus
//!   witnesses) reaches the threshold, the words collapse in
//!   Talk listings — a state, not a deletion; the reason shows
//!   and one tap reads them anyway — and the same arithmetic
//!   lifts the collapse when the net falls. The transitions are
//!   written in the ledger.
//!
//! The remaining marks — 👍 Rise, ⚖️ Dispute, 🔄 Appeal,
//! ✅ Validate, ♻️ Redeem — are counted and shown, and move
//! nothing by arithmetic alone: in this kingdom marks move
//! visibility; only panels judge violations; only the Hunt
//! touches the illegal.
//!
//! PANELS (§16.4) — what arithmetic cannot decide, a drawn
//! panel does. When a case's first vote is cast, its panel is
//! drawn by lot from the eligible seated (the author never
//! sits on their own case; flaggers are excluded while the
//! pool is large enough to spare them — at the founding scale
//! the pool is the whole Table, and the draw degenerates to
//! exactly the v1 court). The draw is deterministic from the
//! case's own data — case, message, opening time, and the
//! pool, hashed and shuffled — and the panel and its basis are
//! recorded on the case and on the verdict's ledger line, so
//! anyone may recompute the lot and check it. Only the drawn
//! may vote; a verdict needs a majority of the panel. Panels
//! are five; appeal panels are seven.
//!
//! APPEALS (§16.4) — a right, once. The author of removed
//! words may appeal; the appeal draws a fresh panel excluding
//! the original voters (while the pool can spare them), and
//! its verdict — restore or uphold — executes the same way:
//! restore returns the words to Talk, uphold leaves them
//! removed, and after the appeal the case closes. Its record
//! does not.
//!
//! THE HUNT (§16.5) — the fast lane. A Hunt case is judged by
//! the same panels after the fact: a keep verdict on a
//! quarantined case reverses the quarantine and restores the
//! words; a remove verdict upholds it. The founder holds no
//! exemption and no un-quarantine key — restoration is a
//! panel's word or nobody's.
//!
//! THE CENTRE (space 33, Heaven and Hell) — where this court
//! sits, and the three ways a weighing ends. A keep verdict
//! CLEARS: the words stand, and the case is stamped
//! weighed-and-cleared — the good side of the Centre. A panel
//! may instead CAST lawful-but-flagged words to the Dark Side
//! ([`Verdict::Cast`], `crate::darkside`): the words leave the
//! open rooms and stand behind the shipped gates, marked red.
//! Casting names no ground and is never the Hunt's road — the
//! Hunt's ground is illegality, and what is illegal is
//! REMOVED, never relocated: a remove verdict on the ground
//! of illegality destroys the words whole (the routes carry
//! that out; see `routes::table`). Every verdict of every
//! kind lands in the one public ledger below. Held content
//! flows in as cases too: an Ivy clip or comment born held
//! (a demoted member's words) opens an Ivy case here, and its
//! verdict places, casts, refuses, or — on illegality —
//! destroys it, by the same panel rules.
//!
//! REASONS AND GROUNDS (MODERATION.md §3) — no verdict is
//! spoken bare. Every vote and every appeal vote carries its
//! written reason, spoken with the verdict and kept on the
//! vote's record; the deciding reason is written on the
//! verdict's ledger line, and the losing votes' reasons ride
//! beside it as minority notes, so a decision can always be
//! read with its dissent. A removal also names its ground —
//! one of the five in the law ([`Ground`]: illegality,
//! targeted harassment, spam and fraud, the kids' space, a
//! gate's violation) — and a decided removal records the
//! ground its remove votes most spoke. Words that stay need
//! no ground; a conduct case stands on its citations, not a
//! ground; and the Hunt's ground is illegality, and no other.
//! The Hunt's ledger line prints hash, category, and verdict
//! only — its reasons stay on the vote records, never on the
//! public line.
//!
//! THE CLOCKS (MODERATION.md §3–§4) — three spans govern the
//! machinery, and they are constants here so every face reads
//! the same numbers: the Hunt's review is due within
//! [`HUNT_REVIEW_SECONDS`] (24 hours) of the quarantine; a
//! verdict is due within [`VERDICT_SECONDS`] (7 days) of a
//! case's opening; an appeal is due within
//! [`APPEAL_SECONDS`] (14 days) of the appeal's opening. The
//! spans are tracked on the case record and printed by the
//! faces. Expiry of interim measures is the entrance Meet
//! road's shape; the Core's only interim states are the
//! marks' arithmetic — self-lifting, by the same arithmetic
//! that set it — and the Hunt quarantine, which is Hunt-class
//! and exempt.
//!
//! STATEMENTS (MODERATION.md §3) — a case hears its sides.
//! The member who spoke the words and the member who brought
//! them may each leave one statement on the case while it
//! stands open (or while its appeal stands open); speaking
//! again replaces the words, and a decided case's record
//! stands as it was spoken.
//!
//! THE SEALED EVIDENCE (MODERATION.md §4.2) — when the Hunt
//! quarantines, the store seals an evidence record beside the
//! case: when it was preserved, by whom, a checklist spoken
//! by named hands (preservation, freeze, verification — and
//! the hand that quarantined never verifies its own act), and
//! an access log: every reading of the record through the
//! store is itself written into the log. The reporting
//! procedure that follows a Hunt case is set with legal
//! counsel and is not yet set — [`HUNT_REPORT_PROCEDURE`]
//! names the placeholder, and [`HUNT_REPORT_NOTE`] speaks it
//! plainly wherever a face needs the words.
//!
//! Deliberately NOT here: judgment of anything but Talk
//! messages, guest flags, panelist replacement draws when a
//! panelist unseats mid-case (a case whose panel cannot reach
//! a majority simply stands open), and mark-weighted anything.

use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const TABLE_PROTOCOL_VERSION: u8 = 1;

const MAX_NAME_BYTES: usize = 128;

/// How many sit on a case's panel (§16.4: five).
pub const PANEL_SIZE: usize = 5;

/// How many sit on an appeal's panel (§16.4: seven).
pub const APPEAL_PANEL_SIZE: usize = 7;

/// The collapse threshold for Talk: net Sink at or above this
/// collapses the words in listings (§16.3's arithmetic with
/// the smallest honest number — in a two-member room, one
/// member's unanswered Sink is the whole room's doubt). A
/// space's own threshold, printed on its board, when spaces
/// learn to set one.
pub const COLLAPSE_NET_SINK: i64 = 1;

/// The Hunt's review clock (MODERATION.md §4): a quarantined
/// case is reviewed within 24 hours of its quarantine.
pub const HUNT_REVIEW_SECONDS: u64 = 86_400;

/// The verdict clock (MODERATION.md §3): a case is decided
/// within 7 days of its opening.
pub const VERDICT_SECONDS: u64 = 7 * 86_400;

/// The appeal clock (MODERATION.md §3): an appeal is decided
/// within 14 days of the appeal's opening.
pub const APPEAL_SECONDS: u64 = 14 * 86_400;

/// The Hunt's reporting procedure, as it stands: a placeholder
/// name, spoken wherever a face must name the procedure —
/// the procedure itself is set with legal counsel (HUNT.md
/// §5) and does not exist yet.
pub const HUNT_REPORT_PROCEDURE: &str = "counsel_pending";

/// The Hunt's reporting note, in plain words, for any face
/// that must say what happens until the procedure exists.
pub const HUNT_REPORT_NOTE: &str = "The reporting procedure is set with legal counsel (HUNT.md §5) and is not yet set. Until it is: quarantine at once, preserve everything, delete nothing, and escalate to the founder the same day. The kingdom does not grow beyond the founding friends until the procedure exists.";

/// A removal's ground (MODERATION.md §3.3): the five, and
/// only the five, reasons in the law for which words — or a
/// member, on a conduct case's execution — are removed. A
/// removal verdict names one; the decided case records the
/// ground its remove votes most spoke.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ground {
    Illegality,
    TargetedHarassment,
    SpamFraud,
    KidsSpace,
    GateViolation,
}

impl Ground {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().as_str() {
            "illegality" => Some(Self::Illegality),
            "targeted_harassment" => Some(Self::TargetedHarassment),
            "spam_fraud" => Some(Self::SpamFraud),
            "kids_space" => Some(Self::KidsSpace),
            "gate_violation" => Some(Self::GateViolation),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Illegality => "illegality",
            Self::TargetedHarassment => "targeted_harassment",
            Self::SpamFraud => "spam_fraud",
            Self::KidsSpace => "kids_space",
            Self::GateViolation => "gate_violation",
        }
    }
}

/// A judgment on a case: the words stay, the words are
/// removed, or — the Centre's third word — the words are cast
/// to the Dark Side: lawful, but flagged, and so kept only
/// behind the gates (see `crate::darkside`). A cast names no
/// ground, and the Hunt never casts.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Keep,
    Remove,
    Cast,
}

/// A judgment on an appeal: the removal stands (uphold), or
/// the words come back (restore).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AppealVerdict {
    Restore,
    Uphold,
}

/// Where a case stands: still before the Table, or decided —
/// and if decided, how. `Restored` is a removal undone: by an
/// appeal's verdict, the words stand again.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CaseStatus {
    Open,
    Kept,
    Removed,
    Restored,
    /// The words were cast to the Dark Side: gone from the
    /// open rooms, standing behind the gates, marked red.
    Cast,
}

/// The two kinds of case the Table holds. An ordinary case is
/// the commons judging words in the open, snapshot and all. A
/// Hunt case (§16.5) judges what may not be shown: its card
/// carries a hash and a category, never the words.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CaseKind {
    #[default]
    Ordinary,
    Hunt,
    /// A conduct case (MODERATION.md §2.5, PULSE.md §5): the
    /// Table judging a member, not their words. A warning case
    /// judges whether a pattern of removals earns the formal
    /// warning; a demotion case, whether a warned member who
    /// continued earns the mask; a restoration case — opened
    /// only by the demoted member's own knock — whether the
    /// mask lifts. Conduct cases carry `message_id: 0` (no
    /// words stand judged), `from` = the subject, `body` = the
    /// written reason, and `cited` = the prior cases the
    /// pattern stands on.
    Warning,
    Demotion,
    Restoration,
    /// A photo case (TEDDY-QUEST.md §4.2): the Table judging
    /// one photograph asked onto the public shelf — object
    /// only, ever. Keep sets the photo public; Remove holds
    /// it back, and the deciding voter's written reason
    /// stands on the owner's card as the soft words. Photo
    /// cases carry `message_id: 0` (no words stand judged),
    /// `from` = the specimen's owner, `flagged_by` = the
    /// member who asked (or whose flag took a public photo
    /// down), `body` = the case's evidence sentence in plain
    /// words, and `photo` = the photograph's reference. A
    /// photo case's votes take no §3.3 ground: the question
    /// is only whether the photo shows an object, and the
    /// NO's reason is the soft words. Photo cases are NOT
    /// appealable — the road back is a new photograph and a
    /// new ask (§4.2.3).
    Photo,
    /// A business-comment case (BUSINESS-DIRECTORY.md §5): the
    /// Table judging one comment on a business's directory
    /// thread, by the photo road's precedent. The case carries
    /// `message_id` = the comment's namespaced id
    /// (`crate::directory::DIRECTORY_ID_BASE` + its comment
    /// number), `from` = the comment's author, `body` = the
    /// snapshot of its words, `place_id` = the business's
    /// anchor place, and `business` = the reference that finds
    /// the comment again at the verdict. A Hunt case on a
    /// directory comment keeps `kind: Hunt` — the Hunt's lane
    /// is the kind — and carries the same `business` payload,
    /// which is what the verdict's execution branch reads.
    #[serde(rename = "business_comment")]
    BusinessComment,
    /// An Ivy case: the Table judging held Ivy content — a
    /// clip or a comment born held under a member's demotion
    /// (MODERATION.md §2.5) — flowing in from the held queue
    /// instead of waiting on a single seated hand. The case
    /// carries `message_id: 0` (no Talk words stand judged),
    /// `from` = the content's author, `flagged_by` = the held
    /// queue itself (the Table's own sender name), `body` =
    /// the held words (a clip's title, for a clip), and `ivy`
    /// = the reference that finds the content again at the
    /// verdict. Keep places it (cleared), Cast sends it to the
    /// Dark Side, Remove refuses it — and on the ground of
    /// illegality, destroys it.
    Ivy,
}

impl CaseKind {
    /// A conduct case judges a member, not words: Talk
    /// execution never touches one, and its verdict executes
    /// on the member's account record instead.
    pub fn is_conduct(&self) -> bool {
        matches!(
            self,
            CaseKind::Warning | CaseKind::Demotion | CaseKind::Restoration
        )
    }
}

/// The photograph a photo case judges (TEDDY-QUEST.md §4):
/// whose specimen it stands on, and its path on the pictures
/// shelf. Carried on the case (serde-defaulted, like
/// `place_id`, so every case written before photo cases
/// loads unchanged) so the verdict's execution and the case
/// card can act and show without guessing.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct PhotoRef {
    pub owner: String,
    pub specimen_id: String,
    pub photo_path: String,
}

/// The directory comment a business-comment case judges
/// (BUSINESS-DIRECTORY.md §5): which business its thread
/// stands on, which Plaza post carries its words, and its
/// number in the directory store's sequence (its Table key is
/// `crate::directory::DIRECTORY_ID_BASE` + this number, also
/// the case's `message_id`). Carried on the case
/// (serde-defaulted, like `photo`, so every case written
/// before directory cases loads unchanged) so the verdict's
/// execution can find the comment in the directory store
/// without guessing.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct BusinessRef {
    pub biz_id: String,
    pub post_id: String,
    pub comment_no: u64,
}

/// The Ivy content an Ivy case judges: which clip it
/// stands on, and which comment — absent for a case judging
/// the clip itself. Carried on the case (serde-defaulted, so
/// every case written before Ivy cases loads unchanged) so
/// the verdict's execution can find the content in the Ivy
/// store without guessing.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct IvyRef {
    pub video_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_id: Option<String>,
}

/// Why the Hunt rides: the three lanes of §16.5. Suspected
/// child-safety material, a credible threat of imminent
/// violence, or content whose illegality is not a judgment
/// call.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HuntCategory {
    ChildSafety,
    ImminentViolence,
    ClearlyIllegal,
}

impl HuntCategory {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().as_str() {
            "child_safety" | "child-safety" => Some(Self::ChildSafety),
            "imminent_violence" | "imminent-violence" => Some(Self::ImminentViolence),
            "clearly_illegal" | "clearly-illegal" => Some(Self::ClearlyIllegal),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ChildSafety => "child_safety",
            Self::ImminentViolence => "imminent_violence",
            Self::ClearlyIllegal => "clearly_illegal",
        }
    }
}

/// One of the Ten Marks (§16.3) — the Board's whole vocabulary
/// of feeling, fixed and few. Only these ten move Board state;
/// any other reaction is weather.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    Rise,
    Sink,
    Witness,
    Protect,
    Flag,
    Dispute,
    Appeal,
    Validate,
    Quarantine,
    Redeem,
}

impl Mark {
    /// The ten, in the canon's order.
    pub const ALL: [Mark; 10] = [
        Mark::Rise,
        Mark::Sink,
        Mark::Witness,
        Mark::Protect,
        Mark::Flag,
        Mark::Dispute,
        Mark::Appeal,
        Mark::Validate,
        Mark::Quarantine,
        Mark::Redeem,
    ];

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().as_str() {
            "rise" => Some(Self::Rise),
            "sink" => Some(Self::Sink),
            "witness" => Some(Self::Witness),
            "protect" => Some(Self::Protect),
            "flag" => Some(Self::Flag),
            "dispute" => Some(Self::Dispute),
            "appeal" => Some(Self::Appeal),
            "validate" => Some(Self::Validate),
            "quarantine" => Some(Self::Quarantine),
            "redeem" => Some(Self::Redeem),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Rise => "rise",
            Self::Sink => "sink",
            Self::Witness => "witness",
            Self::Protect => "protect",
            Self::Flag => "flag",
            Self::Dispute => "dispute",
            Self::Appeal => "appeal",
            Self::Validate => "validate",
            Self::Quarantine => "quarantine",
            Self::Redeem => "redeem",
        }
    }

    /// The mark itself, as a member's hand speaks it.
    pub fn glyph(&self) -> &'static str {
        match self {
            Self::Rise => "👍",
            Self::Sink => "👎",
            Self::Witness => "👀",
            Self::Protect => "🛡️",
            Self::Flag => "🚩",
            Self::Dispute => "⚖️",
            Self::Appeal => "🔄",
            Self::Validate => "✅",
            Self::Quarantine => "🔥",
            Self::Redeem => "♻️",
        }
    }

    /// The Hunt-class marks: the ones that call the fast lane.
    pub fn is_hunt_class(&self) -> bool {
        matches!(self, Self::Quarantine)
    }
}

/// The count of every mark on one message — raw and whole,
/// never blended (§16.3).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct MarkCounts {
    pub rise: usize,
    pub sink: usize,
    pub witness: usize,
    pub protect: usize,
    pub flag: usize,
    pub dispute: usize,
    pub appeal: usize,
    pub validate: usize,
    pub quarantine: usize,
    pub redeem: usize,
}

impl MarkCounts {
    pub fn of(&self, mark: Mark) -> usize {
        match mark {
            Mark::Rise => self.rise,
            Mark::Sink => self.sink,
            Mark::Witness => self.witness,
            Mark::Protect => self.protect,
            Mark::Flag => self.flag,
            Mark::Dispute => self.dispute,
            Mark::Appeal => self.appeal,
            Mark::Validate => self.validate,
            Mark::Quarantine => self.quarantine,
            Mark::Redeem => self.redeem,
        }
    }

    fn add(&mut self, mark: Mark, delta: i64) {
        let slot = match mark {
            Mark::Rise => &mut self.rise,
            Mark::Sink => &mut self.sink,
            Mark::Witness => &mut self.witness,
            Mark::Protect => &mut self.protect,
            Mark::Flag => &mut self.flag,
            Mark::Dispute => &mut self.dispute,
            Mark::Appeal => &mut self.appeal,
            Mark::Validate => &mut self.validate,
            Mark::Quarantine => &mut self.quarantine,
            Mark::Redeem => &mut self.redeem,
        };
        *slot = slot.saturating_add_signed(delta as isize);
    }

    /// Net Sink: sinks, answered by protects and witnesses
    /// (§16.3 — Protect/Witness marks lift a collapse by the
    /// same arithmetic that made it).
    pub fn net_sink(&self) -> i64 {
        self.sink as i64 - self.protect as i64 - self.witness as i64
    }
}

/// One member's mark on one message, as the record keeps it.
/// A member holds at most one of each kind per message;
/// placing a held mark again withdraws it.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PlacedMark {
    pub message_id: u64,
    pub member: String,
    pub mark: Mark,
    pub at_unix: u64,
}

/// What a mark did when it landed: whether it now stands
/// (or was withdrawn), the counts as they now stand, and
/// whether the words stand collapsed under the arithmetic.
pub struct MarkOutcome {
    pub placed: bool,
    pub counts: MarkCounts,
    pub collapsed: bool,
}

/// A panel drawn by lot (§16.4). `basis` is the canonical
/// string the lot was drawn from — case, message, opening,
/// and the eligible pool — hashed and shuffled by
/// [`draw_panel`]; anyone holding the case's public record
/// can recompute the draw and check that these were the
/// names the lot spoke.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Panel {
    pub members: Vec<String>,
    pub basis: String,
    pub drawn_at_unix: u64,
}

/// Where an appeal stands.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AppealStatus {
    Open,
    Upheld,
    Restored,
}

/// One seated panelist's spoken verdict on an appeal.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct AppealVote {
    pub member: String,
    pub verdict: AppealVerdict,
    pub at_unix: u64,
    /// The reason spoken with the verdict (MODERATION.md §3).
    /// Absent in every appeal vote written before reasons.
    #[serde(default)]
    pub reason: String,
}

/// The appeal of a decided case: brought by the author,
/// judged by a fresh panel, spoken once.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Appeal {
    pub by: String,
    pub opened_at_unix: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel: Option<Panel>,
    pub votes: Vec<AppealVote>,
    pub status: AppealStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_at_unix: Option<u64>,
}

/// One seated member's spoken verdict on a case.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Vote {
    pub member: String,
    pub verdict: Verdict,
    pub at_unix: u64,
    /// The reason spoken with the verdict (MODERATION.md §3).
    /// Absent in every vote written before reasons.
    #[serde(default)]
    pub reason: String,
    /// The ground named by a remove verdict (MODERATION.md
    /// §3.3). Absent on a keep verdict, and on every vote
    /// written before grounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<Ground>,
}

/// One side's statement on a case (MODERATION.md §3): the
/// words of the member who spoke the judged words, or of the
/// member who brought them — one per member, replaced by
/// speaking again while the case still hears them.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Statement {
    pub member: String,
    pub words: String,
    pub at_unix: u64,
}

/// A case before the Table: one Talk message, its words held as
/// a snapshot, brought by one member and judged by the seated.
/// A Hunt case holds no snapshot: `body` stands empty and
/// `content_hash` carries the words' SHA-256, so the card can
/// be public without the content ever being shown.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Case {
    pub id: u64,
    /// The Talk message this case judges (its id in the Talk
    /// store's own sequence).
    pub message_id: u64,
    /// The member who spoke the words.
    pub from: String,
    /// The words themselves, snapshotted at the flag — the
    /// case's evidence, kept even if the message is removed.
    /// Empty in a Hunt case, by design and forever.
    pub body: String,
    /// The member who brought the words before the Table.
    pub flagged_by: String,
    pub status: CaseStatus,
    pub votes: Vec<Vote>,
    pub opened_at_unix: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_at_unix: Option<u64>,
    /// Ordinary, or the Hunt's (§16.5).
    #[serde(default)]
    pub kind: CaseKind,
    /// The Hunt's lane, when this is a Hunt case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<HuntCategory>,
    /// The words' SHA-256, hex — a Hunt case's only evidence
    /// on the public card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
    /// The words stand quarantined under the Hunt while this
    /// case awaits its review: withheld from Talk, preserved
    /// in the record, reversible only by the panel's verdict.
    #[serde(default)]
    pub quarantined: bool,
    /// The prior cases a conduct case stands on (PULSE.md
    /// §6): the warning's case id and the removals that make
    /// the pattern, cited by ledger number so anyone may
    /// check the pattern is real. Empty on every ordinary and
    /// Hunt case, and on every case written before conduct
    /// cases existed.
    #[serde(default)]
    pub cited: Vec<u64>,
    /// The panel the lot drew for this case, once drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel: Option<Panel>,
    /// The appeal, once the author has spoken it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appeal: Option<Appeal>,
    /// The ground a removal decision stands on (MODERATION.md
    /// §3.3): the ground the case's remove votes most spoke,
    /// or illegality on a Hunt removal. Absent until a case is
    /// decided, and on every kept case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_ground: Option<Ground>,
    /// The sides' statements (MODERATION.md §3), one per
    /// member. Empty on every case written before statements.
    #[serde(default)]
    pub statements: Vec<Statement>,
    /// When the Hunt's quarantine landed on these words, if
    /// it has. The review clock ([`HUNT_REVIEW_SECONDS`])
    /// reads from here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quarantined_at_unix: Option<u64>,
    /// The place this case belongs to (COMMONS-WORLD.md §5.3,
    /// Slice 3): a case flagged in a place's rooms stands
    /// before that place's chapter where one sits, and before
    /// the founding Table in trust where none does yet.
    /// Absent on every case the founding Table hears as its
    /// own — and on every case written before chapters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_id: Option<String>,
    /// A place-born case whose place seated no chapter when
    /// the case opened: the founding Table holds it in trust,
    /// and keeps it — the court that opens a case finishes
    /// it, as a chapter finishing its docket does (§5.3).
    #[serde(default)]
    pub trustee: bool,
    /// The steward who carried this case up to the founding
    /// Table (§5.2.2: carrying cases is the steward's
    /// housekeeping), and when. A carried case is heard by
    /// the founding Table whatever its place's chapter does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carried_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carried_at_unix: Option<u64>,
    /// The photograph this case judges, when it is a photo
    /// case (TEDDY-QUEST.md §4) — an ordinary photo case, or
    /// a Hunt case opened by a child-identifiable flag on a
    /// public photo. Absent on every other case, and on
    /// every case written before photo cases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<PhotoRef>,
    /// The directory comment this case judges, when it is a
    /// business-comment case (BUSINESS-DIRECTORY.md §5) — an
    /// ordinary directory case, or a Hunt case opened on a
    /// directory comment. Absent on every other case, and on
    /// every case written before directory cases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub business: Option<BusinessRef>,
    /// The Ivy content this case judges, when it is an Ivy
    /// case — a held clip, or a held comment on a clip.
    /// Absent on every other case, and on every case written
    /// before Ivy cases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ivy: Option<IvyRef>,
    /// The Centre's stamp on the good side: these words were
    /// weighed by a panel and cleared — set the moment a keep
    /// verdict decides the case, and when an appeal restores
    /// removed words. Absent (false) on every case written
    /// before the Centre stood up.
    #[serde(default, skip_serializing_if = "is_false")]
    pub weighed_and_cleared: bool,
}

/// What a line of the ledger records. The grammar is the
/// v1 court's — a case opened, a verdict decided — grown by
/// the Hunt's lines, the collapse arithmetic's transitions,
/// the appeal's two lines, and the steward's carrying of a
/// place's case up to the founding Table (Slice 3). (A
/// panel's draw is recorded on its case and on the verdict
/// line that the draw made possible, not as a line of its
/// own: the ledger counts outcomes, and the draw is
/// verifiable from the case card.)
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LedgerKind {
    CaseOpened,
    Verdict,
    HuntQuarantine,
    HuntEscalation,
    Collapsed,
    Uncollapsed,
    AppealOpened,
    AppealVerdict,
    Carried,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// One line of the public ledger. `seq` is its own sequence
/// (1, 2, 3, …): the order the world's judgment happened in,
/// readable by every member, append-only.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct LedgerEntry {
    pub seq: u64,
    pub kind: LedgerKind,
    pub case_id: u64,
    /// Who acted: the flagger for an opening, the deciding
    /// voter for a verdict, the duty-holder for a quarantine,
    /// the marker whose mark crossed the line for a collapse.
    pub actor: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    pub at_unix: u64,
    /// The appeal verdict, on an appeal's line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appeal_verdict: Option<AppealVerdict>,
    /// The Hunt's lane, on a Hunt line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<HuntCategory>,
    /// The sealed words' hash, on a Hunt line — the fact of
    /// the thing, never the thing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
    /// The panel the lot drew, named on the verdict line it
    /// made possible — decision-makers are always named
    /// (§16.2), and the draw is recomputable from the case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel: Option<Vec<String>>,
    /// The ground a verdict line's removal stands on
    /// (MODERATION.md §3.3). Absent on every other line, and
    /// on every line written before grounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<Ground>,
    /// The deciding vote's reason, on a verdict or appeal
    /// line (MODERATION.md §3) — never on a Hunt line, whose
    /// reasons stay on the vote records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// What a verdict carried out, in one word: "ban",
    /// "warning", "demotion", "restoration", or "removal" —
    /// on a remove verdict's line only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sanction: Option<String>,
    /// The losing votes' reasons, on a verdict or appeal
    /// line: the minority, kept with the decision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minority_notes: Option<Vec<MinorityNote>>,
    /// The marks' whole count at a collapse crossing, on a
    /// Collapsed/Uncollapsed line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark_counts: Option<MarkCounts>,
    /// Net Sink at a collapse crossing, on a
    /// Collapsed/Uncollapsed line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net_sink: Option<i64>,
}

/// A losing vote's reason, kept on the decision's ledger
/// line (MODERATION.md §3): the minority is part of the
/// record, named with its words.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct MinorityNote {
    pub member: String,
    pub reason: String,
}

/// The Hunt's evidence checklist (MODERATION.md §4.2): each
/// step confirmed by the named hand that did it. The hand
/// that quarantined never verifies its own act — a second
/// duty-holder verifies.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct HuntChecklist {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preservation_confirmed_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freeze_confirmed_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_by: Option<String>,
}

/// One reading of a sealed evidence record, written into the
/// record's own log (MODERATION.md §4.2).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct EvidenceAccess {
    pub member: String,
    pub at_unix: u64,
    pub what: String,
}

/// The sealed evidence of a Hunt case (MODERATION.md §4.2):
/// preserved when the quarantine landed, by the hand that
/// landed it, with its checklist and its access log. The
/// record holds no words — the case holds their hash, and
/// this holds the fact and the handling of the preservation.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct HuntEvidence {
    pub case_id: u64,
    pub preserved_at_unix: u64,
    pub preserved_by: String,
    #[serde(default)]
    pub checklist: HuntChecklist,
    #[serde(default)]
    pub access_log: Vec<EvidenceAccess>,
}

/// One step of the Hunt's evidence checklist, named for the
/// store's callers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HuntChecklistStep {
    Preservation,
    Freeze,
    Verify,
}

impl HuntChecklistStep {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().as_str() {
            "preservation" => Some(Self::Preservation),
            "freeze" => Some(Self::Freeze),
            "verify" => Some(Self::Verify),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Preservation => "preservation",
            Self::Freeze => "freeze",
            Self::Verify => "verify",
        }
    }
}

/// The outcome of a vote: the case as it now stands, and the
/// verdict it decided — if this vote decided it.
pub struct VoteOutcome {
    pub case: Case,
    pub decided: Option<Verdict>,
}

/// The outcome of an appeal vote: the case as it now stands,
/// and the appeal verdict it decided — if this vote decided
/// it.
pub struct AppealOutcome {
    pub case: Case,
    pub decided: Option<AppealVerdict>,
}

/// The outcome of a Hunt mark: the case it opened or
/// escalated, and what the mark itself did.
pub struct HuntOutcome {
    pub case: Case,
    /// A new case stands where none did.
    pub opened: bool,
    /// An ordinary case already stood; the Hunt took it up.
    pub escalated: bool,
    /// The words were quarantined by this mark (the marker
    /// holds Hunt duty and they were not already held).
    pub quarantined_now: bool,
}

/// One message's marks as a member reads them: the whole
/// count, and which of the marks are the reader's own.
#[derive(Clone, Debug, Serialize)]
pub struct MessageMarksView {
    pub message_id: u64,
    pub counts: MarkCounts,
    pub mine: Vec<Mark>,
    pub collapsed: bool,
}

#[derive(Default, Deserialize, Serialize)]
struct TableFile {
    /// The next case id to hand out. Zero only in a file that
    /// predates the counter; `flag` treats it as 1.
    next_case_id: u64,
    /// The next ledger sequence to hand out; same rule.
    next_ledger_seq: u64,
    /// The members currently sitting at the Table, in the
    /// order they took their seats.
    seats: Vec<String>,
    cases: Vec<Case>,
    ledger: Vec<LedgerEntry>,
    /// Every mark standing on every message, in the order
    /// they were placed.
    #[serde(default)]
    marks: Vec<PlacedMark>,
    /// The messages currently collapsed by the marks'
    /// arithmetic — kept as state so a crossing of the line,
    /// either way, is written in the ledger exactly once.
    #[serde(default)]
    collapsed: Vec<u64>,
    /// The sealed Hunt evidence records (MODERATION.md §4.2),
    /// one per quarantined Hunt case. Absent in every file
    /// written before the evidence was sealed.
    #[serde(default)]
    hunt_evidence: Vec<HuntEvidence>,
}

/// File-backed store for the Round Table: seats, cases, and
/// the public ledger. Mirrors the Talk store's persistence
/// pattern (one JSON file, `Mutex`-guarded in-memory copy,
/// 0600).
pub struct TableStore {
    path: PathBuf,
    file: Mutex<TableFile>,
}

pub fn load_table_store(base_dir: Option<&Path>) -> AppResult<TableStore> {
    let path = crate::paths::state_dir(base_dir)?.join("table.json");
    TableStore::load_from_path(path)
}

impl TableStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let file = load_json::<TableFile>(&path)?;
        Ok(Self {
            path,
            file: Mutex::new(file),
        })
    }

    fn save(&self, file: &TableFile) -> AppResult<()> {
        save_json(&self.path, file)
    }

    /// The members currently sitting at the Table, in the
    /// order they took their seats.
    pub fn seats(&self) -> AppResult<Vec<String>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        Ok(file.seats.clone())
    }

    /// Whether `member` currently sits at the Table.
    pub fn is_seated(&self, member: &str) -> AppResult<bool> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        Ok(file.seats.iter().any(|seated| seated == member))
    }

    /// Take a seat at the Table, or leave it. Sitting is
    /// voluntary and leaving is free; neither needs anyone's
    /// leave. The answer is the roll of seats as it now stands.
    pub fn set_seat(&self, member: &str, sit: bool) -> AppResult<Vec<String>> {
        require_name(member, "Member")?;
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        if sit {
            if !file.seats.iter().any(|seated| seated == member) {
                file.seats.push(member.to_string());
            }
        } else {
            file.seats.retain(|seated| seated != member);
        }
        let seats = file.seats.clone();
        self.save(&file)?;
        Ok(seats)
    }

    /// Bring a Talk message before the Table. The routes resolve
    /// the message (it must exist) and pass its author and words
    /// for the case's snapshot; the store's rule is the court's:
    /// a message already under an open case cannot be brought
    /// again. Opening the case writes the ledger's line.
    pub fn flag(
        &self,
        message_id: u64,
        from: &str,
        body: &str,
        flagged_by: &str,
        now: u64,
    ) -> AppResult<Case> {
        self.flag_in_place(message_id, from, body, flagged_by, None, false, now)
    }

    /// Bring a Talk message before the Table AS A CASE OF A
    /// PLACE (COMMONS-WORLD.md §5.3): the case is born into
    /// the place's rooms, and the court that hears it — the
    /// place's chapter, or the founding Table in trust — is
    /// read from the place's chapter at the vote (see
    /// `routes::table`). `trustee` records the birth state:
    /// a case opened while its place seated no chapter is
    /// held in trust, and the founding Table keeps it.
    #[allow(clippy::too_many_arguments)]
    pub fn flag_in_place(
        &self,
        message_id: u64,
        from: &str,
        body: &str,
        flagged_by: &str,
        place_id: Option<&str>,
        trustee: bool,
        now: u64,
    ) -> AppResult<Case> {
        require_name(from, "Author")?;
        require_name(flagged_by, "Flagger")?;
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        if file
            .cases
            .iter()
            .any(|case| case.message_id == message_id && case.status == CaseStatus::Open)
        {
            return Err("Those words are already before the Table".to_string());
        }
        let id = if file.next_case_id == 0 {
            1
        } else {
            file.next_case_id
        };
        let case = Case {
            id,
            message_id,
            from: from.to_string(),
            body: body.to_string(),
            flagged_by: flagged_by.to_string(),
            status: CaseStatus::Open,
            votes: Vec::new(),
            opened_at_unix: now,
            decided_at_unix: None,
            kind: CaseKind::Ordinary,
            category: None,
            content_hash: None,
            quarantined: false,
            cited: Vec::new(),
            panel: None,
            appeal: None,
            decided_ground: None,
            statements: Vec::new(),
            quarantined_at_unix: None,
            place_id: place_id.map(str::to_string),
            trustee: trustee && place_id.is_some(),
            carried_by: None,
            carried_at_unix: None,
            photo: None,
            business: None,
            ivy: None,
            weighed_and_cleared: false,
        };
        file.cases.push(case.clone());
        file.next_case_id = id + 1;
        append_ledger(&mut file, LedgerKind::CaseOpened, id, flagged_by, None, now);
        self.save(&file)?;
        Ok(case)
    }

    /// Bring a conduct case before the Table (MODERATION.md
    /// §2.5, PULSE.md §5): the Table judging a member, not
    /// their words. The gates are the design's own, enforced
    /// here where the record lives, and every refusal is a
    /// plain sentence:
    ///
    /// - One open conduct case per subject, of any kind.
    /// - A warning opens only on a pattern: at least two
    ///   decided Remove verdicts on the subject's words, no
    ///   warning already standing, and the subject not demoted.
    /// - A demotion opens only when a warning stands and at
    ///   least one further Remove verdict has landed since it
    ///   — warned, and continued — and the case cites both the
    ///   warning's case and that post-warning removal.
    /// - A restoration opens only by the knock: the subject
    ///   is the caller, the subject stands demoted, and no
    ///   decided-Keep restoration stands within the last 33
    ///   days (a refused knock may be spoken again after 33
    ///   days, the troll road's patience).
    ///
    /// "Standing" and "demoted" are read from the ledger
    /// itself: a warning stands when a warning case stands
    /// decided Remove with no demotion or restoration decided
    /// after it; a member stands demoted when a demotion case
    /// stands decided Remove with no restoration decided
    /// after it — exactly the verdicts whose execution sets
    /// and lifts the mask on the account record.
    pub fn flag_conduct(
        &self,
        kind: CaseKind,
        subject: &str,
        reason: &str,
        cited: Vec<u64>,
        flagged_by: &str,
        now: u64,
    ) -> AppResult<Case> {
        self.flag_conduct_in_place(kind, subject, reason, cited, flagged_by, None, false, now)
    }

    /// Bring a photograph before the Table (TEDDY-QUEST.md
    /// §4.2): the public gate's case. The specimen's owner is
    /// the case's `from`; the asker — the owner, or the linked
    /// parent who asked for a child's specimen — is its
    /// `flagged_by`; and the body is the evidence sentence in
    /// plain words: the specimen's name, the photograph's
    /// path, and the house first look's flag sentences, if it
    /// raised any. One open photo case may stand on one
    /// photograph: the gate record already refuses a second
    /// ask while one waits, and the court refuses it here too.
    /// Opening the case writes the ledger's line, like every
    /// case.
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn flag_photo(
        &self,
        owner: &str,
        asker: &str,
        specimen_name: &str,
        photo: PhotoRef,
        flags: &[String],
        brought: &str,
        now: u64,
    ) -> AppResult<Case> {
        require_name(owner, "Owner")?;
        require_name(asker, "Asker")?;
        let mut body = format!(
            "A photograph of {} ({}), {} by {}. Public photos show only the thing itself — no people, ever.",
            specimen_name, photo.photo_path, brought, asker
        );
        for flag in flags {
            body.push(' ');
            body.push_str(flag);
        }
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        if file
            .cases
            .iter()
            .any(|case| case.status == CaseStatus::Open && case.photo.as_ref() == Some(&photo))
        {
            return Err("That photo is already before the Table".to_string());
        }
        let id = if file.next_case_id == 0 {
            1
        } else {
            file.next_case_id
        };
        let case = Case {
            id,
            message_id: 0,
            from: owner.to_string(),
            body,
            flagged_by: asker.to_string(),
            status: CaseStatus::Open,
            votes: Vec::new(),
            opened_at_unix: now,
            decided_at_unix: None,
            kind: CaseKind::Photo,
            category: None,
            content_hash: None,
            quarantined: false,
            cited: Vec::new(),
            panel: None,
            appeal: None,
            decided_ground: None,
            statements: Vec::new(),
            quarantined_at_unix: None,
            place_id: None,
            trustee: false,
            carried_by: None,
            carried_at_unix: None,
            photo: Some(photo),
            business: None,
            ivy: None,
            weighed_and_cleared: false,
        };
        file.cases.push(case.clone());
        file.next_case_id = id + 1;
        append_ledger(&mut file, LedgerKind::CaseOpened, id, asker, None, now);
        self.save(&file)?;
        Ok(case)
    }

    /// Bring a flagged public photograph before the Hunt
    /// (TEDDY-QUEST.md §4.2.4, MODERATION.md's fast lane):
    /// the flag said a child could be known from this photo,
    /// so the Hunt judges it — a Hunt case whose card carries
    /// the photo bytes' SHA-256 and the child-safety lane,
    /// never the photo and never a body. The photo itself is
    /// already unpublished (the teddy gate record stands
    /// private with this case's number to be stamped on it);
    /// nothing here is quarantined from Talk, because no Talk
    /// words stand judged. The verdict executes on the gate
    /// record in the routes, like every photo verdict.
    pub fn flag_photo_hunt(
        &self,
        owner: &str,
        flagged_by: &str,
        photo: PhotoRef,
        photo_hash: &str,
        now: u64,
    ) -> AppResult<Case> {
        require_name(owner, "Owner")?;
        require_name(flagged_by, "Flagger")?;
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        if file
            .cases
            .iter()
            .any(|case| case.status == CaseStatus::Open && case.photo.as_ref() == Some(&photo))
        {
            return Err("That photo is already before the Table".to_string());
        }
        let id = if file.next_case_id == 0 {
            1
        } else {
            file.next_case_id
        };
        let case = Case {
            id,
            message_id: 0,
            from: owner.to_string(),
            body: String::new(),
            flagged_by: flagged_by.to_string(),
            status: CaseStatus::Open,
            votes: Vec::new(),
            opened_at_unix: now,
            decided_at_unix: None,
            kind: CaseKind::Hunt,
            category: Some(HuntCategory::ChildSafety),
            content_hash: Some(photo_hash.to_string()),
            quarantined: false,
            cited: Vec::new(),
            panel: None,
            appeal: None,
            decided_ground: None,
            statements: Vec::new(),
            quarantined_at_unix: None,
            place_id: None,
            trustee: false,
            carried_by: None,
            carried_at_unix: None,
            photo: Some(photo),
            business: None,
            ivy: None,
            weighed_and_cleared: false,
        };
        file.cases.push(case.clone());
        file.next_case_id = id + 1;
        append_ledger_hunt(
            &mut file,
            LedgerKind::CaseOpened,
            id,
            flagged_by,
            HuntCategory::ChildSafety,
            photo_hash,
            now,
        );
        self.save(&file)?;
        Ok(case)
    }

    /// Bring a directory comment before the Table
    /// (BUSINESS-DIRECTORY.md §5): the photo road's shape for
    /// the directory. The case carries `message_id` = the
    /// comment's namespaced id (DIRECTORY_ID_BASE + its
    /// number), `kind: BusinessComment`, the `business`
    /// payload that names the comment on its business, and
    /// `place_id` = the business's anchor place — so place-born
    /// case birth, chapters, and trusteeship work exactly as
    /// they do for place content. The routes resolve the
    /// comment in the directory store (never in Talk) and pass
    /// its author and words for the snapshot. One open case may
    /// stand on one comment.
    #[allow(clippy::too_many_arguments)]
    pub fn flag_business(
        &self,
        message_id: u64,
        from: &str,
        body: &str,
        flagged_by: &str,
        business: BusinessRef,
        place_id: Option<&str>,
        trustee: bool,
        now: u64,
    ) -> AppResult<Case> {
        require_name(from, "Author")?;
        require_name(flagged_by, "Flagger")?;
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        if file
            .cases
            .iter()
            .any(|case| case.message_id == message_id && case.status == CaseStatus::Open)
        {
            return Err("Those words are already before the Table".to_string());
        }
        let id = if file.next_case_id == 0 {
            1
        } else {
            file.next_case_id
        };
        let case = Case {
            id,
            message_id,
            from: from.to_string(),
            body: body.to_string(),
            flagged_by: flagged_by.to_string(),
            status: CaseStatus::Open,
            votes: Vec::new(),
            opened_at_unix: now,
            decided_at_unix: None,
            kind: CaseKind::BusinessComment,
            category: None,
            content_hash: None,
            quarantined: false,
            cited: Vec::new(),
            panel: None,
            appeal: None,
            decided_ground: None,
            statements: Vec::new(),
            quarantined_at_unix: None,
            place_id: place_id.map(str::to_string),
            trustee: trustee && place_id.is_some(),
            carried_by: None,
            carried_at_unix: None,
            photo: None,
            business: Some(business),
            ivy: None,
            weighed_and_cleared: false,
        };
        file.cases.push(case.clone());
        file.next_case_id = id + 1;
        append_ledger(&mut file, LedgerKind::CaseOpened, id, flagged_by, None, now);
        self.save(&file)?;
        Ok(case)
    }

    /// Bring a directory comment before the Hunt
    /// (BUSINESS-DIRECTORY.md §5): `hunt_flag_in_place` with the
    /// business payload carried — the case stands as a Hunt
    /// case (its card carries the words' hash and its lane,
    /// never the words), and the payload is what the verdict's
    /// execution branch reads to find the comment again. An
    /// ordinary business case already open is escalated in
    /// place, its payload untouched. The quarantine itself —
    /// the directory store's hold and the author's freeze — is
    /// the routes' step, as it is for Talk words.
    #[allow(clippy::too_many_arguments)]
    pub fn flag_business_hunt(
        &self,
        message_id: u64,
        from: &str,
        body: &str,
        actor: &str,
        category: HuntCategory,
        duty: bool,
        business: BusinessRef,
        place_id: Option<&str>,
        trustee: bool,
        now: u64,
    ) -> AppResult<HuntOutcome> {
        require_name(from, "Author")?;
        require_name(actor, "Caller")?;
        let hash = content_hash(body);
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        let open_index = file
            .cases
            .iter()
            .position(|case| case.message_id == message_id && case.status == CaseStatus::Open);
        if let Some(index) = open_index {
            if file.cases[index].kind == CaseKind::Hunt {
                return Err("Those words are already before the Hunt".to_string());
            }
            let case = &mut file.cases[index];
            case.kind = CaseKind::Hunt;
            case.category = Some(category);
            case.content_hash = Some(hash.clone());
            case.body.clear();
            let quarantined_now = duty && !case.quarantined;
            if quarantined_now {
                case.quarantined = true;
                case.quarantined_at_unix = Some(now);
            }
            let case = case.clone();
            if quarantined_now {
                seal_evidence(&mut file, case.id, actor, now);
            }
            append_ledger_hunt(
                &mut file,
                LedgerKind::HuntEscalation,
                case.id,
                actor,
                category,
                &hash,
                now,
            );
            if quarantined_now {
                append_ledger_hunt(
                    &mut file,
                    LedgerKind::HuntQuarantine,
                    case.id,
                    actor,
                    category,
                    &hash,
                    now,
                );
            }
            self.save(&file)?;
            return Ok(HuntOutcome {
                case,
                opened: false,
                escalated: true,
                quarantined_now,
            });
        }
        let id = if file.next_case_id == 0 {
            1
        } else {
            file.next_case_id
        };
        let case = Case {
            id,
            message_id,
            from: from.to_string(),
            body: String::new(),
            flagged_by: actor.to_string(),
            status: CaseStatus::Open,
            votes: Vec::new(),
            opened_at_unix: now,
            decided_at_unix: None,
            kind: CaseKind::Hunt,
            category: Some(category),
            content_hash: Some(hash.clone()),
            quarantined: duty,
            cited: Vec::new(),
            panel: None,
            appeal: None,
            decided_ground: None,
            statements: Vec::new(),
            quarantined_at_unix: if duty { Some(now) } else { None },
            place_id: place_id.map(str::to_string),
            trustee: trustee && place_id.is_some(),
            carried_by: None,
            carried_at_unix: None,
            photo: None,
            business: Some(business),
            ivy: None,
            weighed_and_cleared: false,
        };
        file.cases.push(case.clone());
        file.next_case_id = id + 1;
        append_ledger_hunt(
            &mut file,
            LedgerKind::CaseOpened,
            id,
            actor,
            category,
            &hash,
            now,
        );
        if duty {
            append_ledger_hunt(
                &mut file,
                LedgerKind::HuntQuarantine,
                id,
                actor,
                category,
                &hash,
                now,
            );
            seal_evidence(&mut file, id, actor, now);
        }
        self.save(&file)?;
        Ok(HuntOutcome {
            case,
            opened: true,
            escalated: false,
            quarantined_now: duty,
        })
    }

    /// Bring a conduct case AS A CASE OF A PLACE: a place's
    /// chapter judges conduct in its own rooms (§5.3), under
    /// the same gates as any conduct case. See [`Self::flag`]
    /// for the place and trust words.
    #[allow(clippy::too_many_arguments)]
    pub fn flag_conduct_in_place(
        &self,
        kind: CaseKind,
        subject: &str,
        reason: &str,
        cited: Vec<u64>,
        flagged_by: &str,
        place_id: Option<&str>,
        trustee: bool,
        now: u64,
    ) -> AppResult<Case> {
        require_name(subject, "Subject")?;
        require_name(flagged_by, "Flagger")?;
        if !kind.is_conduct() {
            return Err("That is not a conduct case".to_string());
        }
        if reason.trim().is_empty() || reason.chars().count() > 600 {
            return Err(
                "A conduct case is brought with a reason of at most 600 letters".to_string(),
            );
        }
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        if file.cases.iter().any(|case| {
            case.kind.is_conduct() && case.from == subject && case.status == CaseStatus::Open
        }) {
            return Err(format!(
                "A conduct case already stands open on {subject} — the Table judges one at a time"
            ));
        }
        match kind {
            CaseKind::Warning => {
                if decided_removals(&file, subject).len() < 2 {
                    return Err(
                        "A warning is opened on a pattern: two decided removals of the member's words must stand first"
                            .to_string(),
                    );
                }
                if standing_warning(&file, subject).is_some() {
                    return Err("A warning already stands on this member".to_string());
                }
                if is_demoted(&file, subject) {
                    return Err("This member already wears the mask".to_string());
                }
            }
            CaseKind::Demotion => {
                let warning = standing_warning(&file, subject).ok_or_else(|| {
                    "A demotion is opened only on a standing warning — warn first, in the ledger"
                        .to_string()
                })?;
                if is_demoted(&file, subject) {
                    return Err("This member already wears the mask".to_string());
                }
                let warned_at = warning.decided_at_unix.unwrap_or(0);
                let continued: Vec<&Case> = decided_removals(&file, subject)
                    .into_iter()
                    .filter(|case| {
                        (case.decided_at_unix.unwrap_or(0), case.id) > (warned_at, warning.id)
                    })
                    .collect();
                if continued.is_empty() {
                    return Err(
                        "A demotion is opened only when the warned member has continued: a further removal must stand since the warning"
                            .to_string(),
                    );
                }
                if !cited.contains(&warning.id)
                    || !continued.iter().any(|case| cited.contains(&case.id))
                {
                    return Err(format!(
                        "A demotion case cites its pattern: the warning (case {}) and a removal since it (case {}) must both be cited",
                        warning.id, continued[0].id
                    ));
                }
            }
            CaseKind::Restoration => {
                if subject != flagged_by {
                    return Err(
                        "The climb back is the demoted member's own knock — no one knocks for another"
                            .to_string(),
                    );
                }
                if !is_demoted(&file, subject) {
                    return Err("No mask stands on you to lift".to_string());
                }
                let refused_at = file
                    .cases
                    .iter()
                    .filter(|case| {
                        case.kind == CaseKind::Restoration
                            && case.from == subject
                            && case.status == CaseStatus::Kept
                    })
                    .filter_map(|case| case.decided_at_unix)
                    .max();
                if let Some(decided) = refused_at
                    && now < decided.saturating_add(RESTORATION_REKNOCK_SECONDS)
                {
                    return Err("A refused knock may be spoken again after 33 days".to_string());
                }
            }
            _ => unreachable!("conduct kinds only, checked above"),
        }
        let id = if file.next_case_id == 0 {
            1
        } else {
            file.next_case_id
        };
        let case = Case {
            id,
            message_id: 0,
            from: subject.to_string(),
            body: reason.to_string(),
            flagged_by: flagged_by.to_string(),
            status: CaseStatus::Open,
            votes: Vec::new(),
            opened_at_unix: now,
            decided_at_unix: None,
            kind,
            category: None,
            content_hash: None,
            quarantined: false,
            cited,
            panel: None,
            appeal: None,
            decided_ground: None,
            statements: Vec::new(),
            quarantined_at_unix: None,
            place_id: place_id.map(str::to_string),
            trustee: trustee && place_id.is_some(),
            carried_by: None,
            carried_at_unix: None,
            photo: None,
            business: None,
            ivy: None,
            weighed_and_cleared: false,
        };
        file.cases.push(case.clone());
        file.next_case_id = id + 1;
        append_ledger(&mut file, LedgerKind::CaseOpened, id, flagged_by, None, now);
        self.save(&file)?;
        Ok(case)
    }

    /// The demoted member's knock (PULSE.md §5): their own
    /// words, spoken for themselves, opening the restoration
    /// case that judges the demotion itself. Remove lifts the
    /// mask; Keep leaves it.
    /// Bring held Ivy content before the Table (the Centre's
    /// intake from the held queue): a clip or comment born
    /// held under its author's demotion opens a case here, so
    /// a panel — not one seated hand — weighs it. The bringer
    /// is the queue itself, spoken in the Table's own sender
    /// name; the author is `from`, as on every case. One open
    /// Ivy case per piece of content: bringing the same held
    /// words twice answers the case already standing.
    pub fn flag_ivy(&self, ivy: IvyRef, from: &str, body: &str, now: u64) -> AppResult<Case> {
        require_name(from, "Author")?;
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        if let Some(case) = file.cases.iter().find(|case| {
            case.kind == CaseKind::Ivy
                && case.ivy.as_ref() == Some(&ivy)
                && case.status == CaseStatus::Open
        }) {
            return Ok(case.clone());
        }
        let id = if file.next_case_id == 0 {
            1
        } else {
            file.next_case_id
        };
        let case = Case {
            id,
            message_id: 0,
            from: from.to_string(),
            body: body.to_string(),
            flagged_by: crate::messages::TABLE_SENDER.to_string(),
            status: CaseStatus::Open,
            votes: Vec::new(),
            opened_at_unix: now,
            decided_at_unix: None,
            kind: CaseKind::Ivy,
            category: None,
            content_hash: None,
            quarantined: false,
            cited: Vec::new(),
            panel: None,
            appeal: None,
            decided_ground: None,
            statements: Vec::new(),
            quarantined_at_unix: None,
            place_id: None,
            trustee: false,
            carried_by: None,
            carried_at_unix: None,
            photo: None,
            business: None,
            ivy: Some(ivy),
            weighed_and_cleared: false,
        };
        file.cases.push(case.clone());
        file.next_case_id = id + 1;
        append_ledger(
            &mut file,
            LedgerKind::CaseOpened,
            id,
            crate::messages::TABLE_SENDER,
            None,
            now,
        );
        self.save(&file)?;
        Ok(case)
    }

    /// Scrub a decided case's snapshot — the record half of
    /// an illegality removal's execution (the routes purge
    /// the words' home store in the same breath): the case
    /// keeps its number, its panel, its verdict and its hash,
    /// and gives up the words themselves, so what the law
    /// forbids exists nowhere afterwards. The hash is sealed
    /// onto the case first when it does not already stand
    /// there, so the ledger's fact of the thing survives the
    /// thing.
    pub fn scrub_words(&self, case_id: u64) -> AppResult<Case> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        let case = file
            .cases
            .iter_mut()
            .find(|case| case.id == case_id)
            .ok_or_else(|| "No case by that number".to_string())?;
        if !case.body.is_empty() && case.content_hash.is_none() {
            case.content_hash = Some(content_hash(&case.body));
        }
        case.body = String::new();
        let case = case.clone();
        self.save(&file)?;
        Ok(case)
    }

    pub fn knock(&self, member: &str, words: &str, now: u64) -> AppResult<Case> {
        self.flag_conduct(
            CaseKind::Restoration,
            member,
            words,
            Vec::new(),
            member,
            now,
        )
    }

    /// The knock, spoken as a case of a place: the demoted
    /// member's climb back, heard by the chapter of the place
    /// whose rooms the demotion was judged in — or by the
    /// founding Table in trust, as any place case.
    pub fn knock_in_place(
        &self,
        member: &str,
        words: &str,
        place_id: Option<&str>,
        trustee: bool,
        now: u64,
    ) -> AppResult<Case> {
        self.flag_conduct_in_place(
            CaseKind::Restoration,
            member,
            words,
            Vec::new(),
            member,
            place_id,
            trustee,
            now,
        )
    }

    /// The Hunt is called: a 🔥 Quarantine mark lands on a
    /// message. If no case stands open on the words, a Hunt
    /// case opens — sealed: the card carries the words' hash
    /// and the lane, never the words. If an ordinary case
    /// already stands open, the Hunt takes it up (an
    /// escalation): the snapshot is sealed the same way, the
    /// case's kind becomes the Hunt's, and its panel and votes
    /// stand as they were. In a duty-holder's hand the mark
    /// also quarantines the words at once — the case records
    /// it, the ledger writes it, and carrying the quarantine
    /// out on the Talk record is the routes' step. A message
    /// already before the Hunt refuses a second calling.
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn hunt_flag(
        &self,
        message_id: u64,
        from: &str,
        body: &str,
        actor: &str,
        category: HuntCategory,
        duty: bool,
        now: u64,
    ) -> AppResult<HuntOutcome> {
        self.hunt_flag_in_place(
            message_id, from, body, actor, category, duty, None, false, now,
        )
    }

    /// The Hunt is called, as a case of a place. A Hunt case
    /// born in a place whose chapter seats no duty-holders of
    /// its own is born in trust and stays with the founding
    /// Table (§5.3) — the routes speak that trusteeship into
    /// `trustee` at the calling, as for any place case. An
    /// escalation takes up the case as it was born: its place
    /// and its trust stand as they were.
    #[allow(clippy::too_many_arguments)]
    pub fn hunt_flag_in_place(
        &self,
        message_id: u64,
        from: &str,
        body: &str,
        actor: &str,
        category: HuntCategory,
        duty: bool,
        place_id: Option<&str>,
        trustee: bool,
        now: u64,
    ) -> AppResult<HuntOutcome> {
        require_name(from, "Author")?;
        require_name(actor, "Caller")?;
        let hash = content_hash(body);
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        let open_index = file
            .cases
            .iter()
            .position(|case| case.message_id == message_id && case.status == CaseStatus::Open);
        if let Some(index) = open_index {
            if file.cases[index].kind == CaseKind::Hunt {
                return Err("Those words are already before the Hunt".to_string());
            }
            // The escalation: an ordinary case, sealed and
            // taken up by the Hunt.
            let case = &mut file.cases[index];
            case.kind = CaseKind::Hunt;
            case.category = Some(category);
            case.content_hash = Some(hash.clone());
            case.body.clear();
            let quarantined_now = duty && !case.quarantined;
            if quarantined_now {
                case.quarantined = true;
                case.quarantined_at_unix = Some(now);
            }
            let case = case.clone();
            if quarantined_now {
                seal_evidence(&mut file, case.id, actor, now);
            }
            append_ledger_hunt(
                &mut file,
                LedgerKind::HuntEscalation,
                case.id,
                actor,
                category,
                &hash,
                now,
            );
            if quarantined_now {
                append_ledger_hunt(
                    &mut file,
                    LedgerKind::HuntQuarantine,
                    case.id,
                    actor,
                    category,
                    &hash,
                    now,
                );
            }
            self.save(&file)?;
            return Ok(HuntOutcome {
                case,
                opened: false,
                escalated: true,
                quarantined_now,
            });
        }
        let id = if file.next_case_id == 0 {
            1
        } else {
            file.next_case_id
        };
        let case = Case {
            id,
            message_id,
            from: from.to_string(),
            body: String::new(),
            flagged_by: actor.to_string(),
            status: CaseStatus::Open,
            votes: Vec::new(),
            opened_at_unix: now,
            decided_at_unix: None,
            kind: CaseKind::Hunt,
            category: Some(category),
            content_hash: Some(hash.clone()),
            quarantined: duty,
            cited: Vec::new(),
            panel: None,
            appeal: None,
            decided_ground: None,
            statements: Vec::new(),
            quarantined_at_unix: if duty { Some(now) } else { None },
            place_id: place_id.map(str::to_string),
            trustee: trustee && place_id.is_some(),
            carried_by: None,
            carried_at_unix: None,
            photo: None,
            business: None,
            ivy: None,
            weighed_and_cleared: false,
        };
        file.cases.push(case.clone());
        file.next_case_id = id + 1;
        append_ledger_hunt(
            &mut file,
            LedgerKind::CaseOpened,
            id,
            actor,
            category,
            &hash,
            now,
        );
        if duty {
            append_ledger_hunt(
                &mut file,
                LedgerKind::HuntQuarantine,
                id,
                actor,
                category,
                &hash,
                now,
            );
            seal_evidence(&mut file, id, actor, now);
        }
        self.save(&file)?;
        Ok(HuntOutcome {
            case,
            opened: true,
            escalated: false,
            quarantined_now: duty,
        })
    }

    /// One case, by its number — the vote route's way of asking
    /// who stands accused and who may not judge.
    pub fn case(&self, case_id: u64) -> AppResult<Option<Case>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        Ok(file.cases.iter().find(|case| case.id == case_id).cloned())
    }

    /// Every case the Table has ever held, oldest first.
    pub fn cases(&self) -> AppResult<Vec<Case>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        Ok(file.cases.clone())
    }

    /// The whole public ledger, in the order it happened.
    pub fn ledger(&self) -> AppResult<Vec<LedgerEntry>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        Ok(file.ledger.clone())
    }

    // ---- The Ten Marks ----

    /// Place a mark, or withdraw it: the `/mark` route's
    /// toggle. Placing a kind the member already holds on the
    /// message withdraws it; any other placing stands.
    pub fn apply_mark(
        &self,
        member: &str,
        message_id: u64,
        mark: Mark,
        now: u64,
    ) -> AppResult<MarkOutcome> {
        self.mark_inner(member, message_id, mark, true, now)
    }

    /// Place a mark that stands: the flag route recording its
    /// 🚩 beside the case it opened. Never withdraws; placing
    /// a held kind again is the same mark, once.
    pub fn record_mark(
        &self,
        member: &str,
        message_id: u64,
        mark: Mark,
        now: u64,
    ) -> AppResult<MarkOutcome> {
        self.mark_inner(member, message_id, mark, false, now)
    }

    fn mark_inner(
        &self,
        member: &str,
        message_id: u64,
        mark: Mark,
        toggle: bool,
        now: u64,
    ) -> AppResult<MarkOutcome> {
        require_name(member, "Member")?;
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        let held = file.marks.iter().position(|placed| {
            placed.message_id == message_id && placed.member == member && placed.mark == mark
        });
        let placed = match (held, toggle) {
            (Some(_), true) => {
                file.marks.retain(|placed| {
                    !(placed.message_id == message_id
                        && placed.member == member
                        && placed.mark == mark)
                });
                false
            }
            (Some(_), false) => true,
            (None, _) => {
                file.marks.push(PlacedMark {
                    message_id,
                    member: member.to_string(),
                    mark,
                    at_unix: now,
                });
                true
            }
        };
        // The collapse arithmetic (§16.3): net Sink against
        // the threshold, either way across the line, written
        // in the ledger exactly once per crossing. The
        // case_id on a collapse line is the message's open
        // case when one stands, else 0 — the arithmetic is
        // about the words, not about a case.
        let counts = counts_of(&file, message_id);
        let collapsed_now = counts.net_sink() >= COLLAPSE_NET_SINK;
        let was_collapsed = file.collapsed.contains(&message_id);
        if collapsed_now != was_collapsed {
            let case_id = file
                .cases
                .iter()
                .filter(|case| case.message_id == message_id && case.status == CaseStatus::Open)
                .map(|case| case.id)
                .next_back()
                .unwrap_or(0);
            let extras = LedgerExtras {
                net_sink: Some(counts.net_sink()),
                mark_counts: Some(counts),
                ..Default::default()
            };
            if collapsed_now {
                file.collapsed.push(message_id);
                append_ledger_verdict(
                    &mut file,
                    LedgerKind::Collapsed,
                    case_id,
                    member,
                    None,
                    None,
                    None,
                    extras,
                    now,
                );
            } else {
                file.collapsed.retain(|id| *id != message_id);
                append_ledger_verdict(
                    &mut file,
                    LedgerKind::Uncollapsed,
                    case_id,
                    member,
                    None,
                    None,
                    None,
                    extras,
                    now,
                );
            }
        }
        let outcome = MarkOutcome {
            placed,
            counts,
            collapsed: collapsed_now,
        };
        self.save(&file)?;
        Ok(outcome)
    }

    /// The count of the marks on one message, raw and whole.
    pub fn counts_for(&self, message_id: u64) -> AppResult<MarkCounts> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        Ok(counts_of(&file, message_id))
    }

    /// Every message's marks as `member` reads them: the
    /// whole count, the reader's own marks, and whether the
    /// words stand collapsed. Only messages holding at least
    /// one mark appear.
    pub fn marks_view(&self, member: &str) -> AppResult<Vec<MessageMarksView>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        let mut ids: Vec<u64> = Vec::new();
        for placed in &file.marks {
            if !ids.contains(&placed.message_id) {
                ids.push(placed.message_id);
            }
        }
        Ok(ids
            .iter()
            .map(|id| MessageMarksView {
                message_id: *id,
                counts: counts_of(&file, *id),
                mine: file
                    .marks
                    .iter()
                    .filter(|placed| placed.message_id == *id && placed.member == member)
                    .map(|placed| placed.mark)
                    .collect(),
                collapsed: file.collapsed.contains(id),
            })
            .collect())
    }

    /// The messages currently collapsed by the arithmetic —
    /// the Talk listing's way of knowing which words to fold.
    pub fn collapsed_ids(&self) -> AppResult<Vec<u64>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        Ok(file.collapsed.clone())
    }

    // ---- Panels, votes, appeals ----

    /// Speak a verdict on a case. The court's rules, enforced
    /// here where the record lives: the case must still be
    /// open; the voter must be seated; a member never judges
    /// their own words; one member speaks once per case; and
    /// only the drawn panel may speak — the lot is cast at
    /// the first vote, from the case's own data, and recorded
    /// on the case for anyone to recompute. The case decides
    /// the moment one verdict holds a majority of the panel,
    /// and deciding writes the ledger's line, naming the
    /// panel. Whether a verdict is then carried out on the
    /// Talk record is the routes' step (they hold the Talk
    /// store); the outcome names it.
    pub fn vote(
        &self,
        case_id: u64,
        member: &str,
        verdict: Verdict,
        ground: Option<Ground>,
        reason: &str,
        now: u64,
    ) -> AppResult<VoteOutcome> {
        let seats = self.seats()?;
        self.vote_with_seats(case_id, member, verdict, ground, reason, &seats, now)
    }

    /// Speak a verdict, judged by a named court: the seats
    /// handed in are the bench this case answers to — the
    /// founding Table's own seats for its cases (which is all
    /// [`Self::vote`] ever passes), or a place chapter's seats
    /// for a case of that place (COMMONS-WORLD.md §5.3). The
    /// rules are the court's one rules — the written reason,
    /// the grounds, the lot drawn from the court's own pool at
    /// the first vote, majority executes — only the bench
    /// differs. The routes read the court from the case and
    /// the place's chapter, and answer the standing refusals
    /// in the court's own words before the store is asked;
    /// the store enforces them again here, where the record
    /// lives.
    #[allow(clippy::too_many_arguments)]
    pub fn vote_with_seats(
        &self,
        case_id: u64,
        member: &str,
        verdict: Verdict,
        ground: Option<Ground>,
        reason: &str,
        court_seats: &[String],
        now: u64,
    ) -> AppResult<VoteOutcome> {
        require_name(member, "Member")?;
        if reason.trim().is_empty() {
            return Err("A verdict is spoken with its written reason".to_string());
        }
        if reason.chars().count() > 600 {
            return Err("A verdict's reason is at most 600 letters".to_string());
        }
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        let index = file
            .cases
            .iter()
            .position(|case| case.id == case_id)
            .ok_or_else(|| "No case by that number".to_string())?;
        {
            let case = &file.cases[index];
            if case.status != CaseStatus::Open {
                return Err("That case is already decided".to_string());
            }
            if !court_seats.iter().any(|seated| seated == member) {
                return Err("Only the seated may judge".to_string());
            }
            if case.from == member {
                return Err("A member does not judge their own words".to_string());
            }
            if case.votes.iter().any(|vote| vote.member == member) {
                return Err("Your verdict on this case is already spoken".to_string());
            }
            // The ground rules (MODERATION.md §3.3): a removal
            // names its ground, words that stay need none, a
            // conduct case stands on its citations, and the
            // Hunt's ground is illegality, and no other.
            match case.kind {
                CaseKind::Hunt => match (verdict, ground) {
                    (Verdict::Remove, Some(Ground::Illegality)) | (Verdict::Remove, None) => {}
                    (Verdict::Remove, Some(_)) => {
                        return Err("The Hunt's ground is illegality, and no other".to_string());
                    }
                    (Verdict::Keep, Some(_)) => {
                        return Err("Words that stay need no ground".to_string());
                    }
                    (Verdict::Keep, None) => {}
                    (Verdict::Cast, _) => {
                        return Err("The Hunt never casts — its ground is illegality, and what is illegal is removed, never relocated".to_string());
                    }
                },
                kind if kind.is_conduct() => {
                    if ground.is_some() {
                        return Err(
                            "A conduct case stands on its citations, not a ground".to_string()
                        );
                    }
                    if verdict == Verdict::Cast {
                        return Err(
                            "A conduct case judges a member, not words — there is nothing to cast"
                                .to_string(),
                        );
                    }
                }
                CaseKind::Photo => {
                    if ground.is_some() {
                        return Err(
                            "A photo case takes no ground — the question is only whether the photo shows an object"
                                .to_string(),
                        );
                    }
                    if verdict == Verdict::Cast {
                        return Err(
                            "A photo case takes no cast — the question is only whether the photo shows an object"
                                .to_string(),
                        );
                    }
                }
                CaseKind::BusinessComment => match (verdict, ground) {
                    (Verdict::Remove, None) => {
                        return Err(
                            "A removal names its ground — one of the five in the law".to_string()
                        );
                    }
                    (Verdict::Keep, Some(_)) => {
                        return Err("Words that stay need no ground".to_string());
                    }
                    (Verdict::Cast, _) => {
                        return Err("A directory comment is weighed where it stands — the Dark Side holds no directory words".to_string());
                    }
                    _ => {}
                },
                _ => match (verdict, ground) {
                    (Verdict::Remove, None) => {
                        return Err(
                            "A removal names its ground — one of the five in the law".to_string()
                        );
                    }
                    (Verdict::Keep, Some(_)) => {
                        return Err("Words that stay need no ground".to_string());
                    }
                    (Verdict::Cast, Some(_)) => {
                        return Err("Words cast to the Dark Side name no ground — casting is for what is lawful but flagged".to_string());
                    }
                    _ => {}
                },
            }
        }
        // The ground this vote stands on, as the record keeps
        // it: a Hunt removal's is illegality, spoken or not.
        let vote_ground = match (file.cases[index].kind, verdict) {
            (CaseKind::Hunt, Verdict::Remove) => Some(Ground::Illegality),
            (_, Verdict::Remove) => ground,
            (_, Verdict::Keep) => None,
            (_, Verdict::Cast) => None,
        };

        // The lot: cast at the first vote, if it has not been
        // cast. The pool is the seated, the author aside;
        // flaggers step off while the pool is larger than the
        // panel (see `panel_pool`) — at the founding scale the
        // pool is the panel, exactly the v1 court.
        if file.cases[index].panel.is_none() {
            let case = &file.cases[index];
            let flaggers = flaggers_of(&file, case);
            let pool = panel_pool(court_seats, &case.from, &flaggers, PANEL_SIZE);
            if pool.is_empty() {
                return Err("No one is left to judge these words".to_string());
            }
            let basis = format!(
                "panel|case:{}|msg:{}|opened:{}|pool:{}",
                case.id,
                case.message_id,
                case.opened_at_unix,
                pool.join(",")
            );
            let members = draw_panel(&basis, &pool, PANEL_SIZE);
            file.cases[index].panel = Some(Panel {
                members,
                basis,
                drawn_at_unix: now,
            });
        }
        let panel = file.cases[index]
            .panel
            .clone()
            .expect("the panel stands drawn");
        if !panel.members.iter().any(|chosen| chosen == member) {
            return Err("The lot did not choose you for this case".to_string());
        }
        let threshold = panel.members.len() / 2 + 1;

        let case = &mut file.cases[index];
        case.votes.push(Vote {
            member: member.to_string(),
            verdict,
            at_unix: now,
            reason: reason.to_string(),
            ground: vote_ground,
        });
        let count = |wanted: Verdict| {
            case.votes
                .iter()
                .filter(|vote| vote.verdict == wanted)
                .count()
        };
        let decided = if count(Verdict::Remove) >= threshold {
            Some(Verdict::Remove)
        } else if count(Verdict::Keep) >= threshold {
            Some(Verdict::Keep)
        } else if count(Verdict::Cast) >= threshold {
            Some(Verdict::Cast)
        } else {
            None
        };
        let mut extras = LedgerExtras::default();
        if let Some(verdict) = decided {
            case.status = match verdict {
                Verdict::Keep => CaseStatus::Kept,
                Verdict::Remove => CaseStatus::Removed,
                Verdict::Cast => CaseStatus::Cast,
            };
            // The Centre's stamp on the good side: a keep
            // verdict is a clearing, and the record says so.
            if verdict == Verdict::Keep {
                case.weighed_and_cleared = true;
            }
            case.decided_at_unix = Some(now);
            // The decided ground: on a removal, the ground the
            // remove votes most spoke — a tie goes to the
            // deciding vote's ground; on the Hunt, illegality.
            case.decided_ground = match (case.kind, verdict) {
                (CaseKind::Hunt, Verdict::Remove) => Some(Ground::Illegality),
                (_, Verdict::Remove) => {
                    let mut best: Option<Ground> = None;
                    let mut best_count = 0usize;
                    for vote in case
                        .votes
                        .iter()
                        .filter(|vote| vote.verdict == Verdict::Remove)
                    {
                        let Some(spoken) = vote.ground else { continue };
                        let spoken_count = case
                            .votes
                            .iter()
                            .filter(|other| {
                                other.verdict == Verdict::Remove && other.ground == Some(spoken)
                            })
                            .count();
                        if spoken_count > best_count
                            || (spoken_count == best_count && Some(spoken) == vote_ground)
                        {
                            best = Some(spoken);
                            best_count = spoken_count;
                        }
                    }
                    best
                }
                _ => None,
            };
            extras.ground = case.decided_ground;
            // The Hunt's line prints hash, category, and verdict
            // only: its reason stays on the vote record.
            extras.reason = if case.kind == CaseKind::Hunt {
                None
            } else {
                Some(reason.to_string())
            };
            extras.sanction = match (case.kind, verdict) {
                // A Hunt PHOTO case (§4) judges a photograph,
                // not an account: its line carries no sanction.
                (CaseKind::Hunt, Verdict::Remove) if case.photo.is_some() => None,
                (CaseKind::Hunt, Verdict::Remove) => Some("ban".to_string()),
                (CaseKind::Warning, Verdict::Remove) => Some("warning".to_string()),
                (CaseKind::Demotion, Verdict::Remove) => Some("demotion".to_string()),
                (CaseKind::Restoration, Verdict::Remove) => Some("restoration".to_string()),
                (CaseKind::Ordinary, Verdict::Remove) => Some("removal".to_string()),
                (CaseKind::Photo, Verdict::Remove) => Some("held".to_string()),
                _ => None,
            };
            let minority: Vec<MinorityNote> = case
                .votes
                .iter()
                .filter(|vote| vote.verdict != verdict)
                .map(|vote| MinorityNote {
                    member: vote.member.clone(),
                    reason: vote.reason.clone(),
                })
                .collect();
            extras.minority_notes = if minority.is_empty() {
                None
            } else {
                Some(minority)
            };
        }
        let case = case.clone();
        if let Some(verdict) = decided {
            append_ledger_verdict(
                &mut file,
                LedgerKind::Verdict,
                case_id,
                member,
                Some(verdict),
                None,
                Some(panel.members.clone()),
                extras,
                now,
            );
        }
        self.save(&file)?;
        Ok(VoteOutcome { case, decided })
    }

    /// Carry a place's case up to the founding Table
    /// (COMMONS-WORLD.md §5.2.2): the steward's housekeeping
    /// hand, moving a case of the place's rooms out of its
    /// chapter's hearing and into the founding court's. The
    /// road checks the hand (the place's steward or council);
    /// the store keeps the case's rules: only an open case of
    /// a place can be carried — a decided case has nothing to
    /// carry, an appealed case is already on its way up, and
    /// a founding case already stands where carrying ends.
    /// The carrying is written in the ledger, like everything
    /// the court does.
    pub fn carry_case(&self, case_id: u64, by: &str, now: u64) -> AppResult<Case> {
        require_name(by, "Member")?;
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        let index = file
            .cases
            .iter()
            .position(|case| case.id == case_id)
            .ok_or_else(|| "No case by that number".to_string())?;
        {
            let case = &file.cases[index];
            if case.place_id.is_none() || case.carried_by.is_some() {
                return Err("That case already stands before the founding Table".to_string());
            }
            if case.appeal.is_some() {
                return Err(
                    "That case stands appealed — the founding Table already hears it".to_string(),
                );
            }
            if case.status != CaseStatus::Open {
                return Err("That case is already decided — there is nothing to carry".to_string());
            }
        }
        let case = &mut file.cases[index];
        case.carried_by = Some(by.to_string());
        case.carried_at_unix = Some(now);
        let case = case.clone();
        append_ledger(&mut file, LedgerKind::Carried, case_id, by, None, now);
        self.save(&file)?;
        Ok(case)
    }

    /// Appeal a removal: the author's right, once (§16.4).
    /// Only removed words may be appealed, only by the member
    /// who spoke them, and only while no appeal stands or has
    /// stood on the case. The appeal opens here; its panel is
    /// drawn at its first vote, fresh — the original voters
    /// step off while the pool can spare them.
    pub fn appeal(&self, case_id: u64, member: &str, now: u64) -> AppResult<Case> {
        require_name(member, "Member")?;
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        let index = file
            .cases
            .iter()
            .position(|case| case.id == case_id)
            .ok_or_else(|| "No case by that number".to_string())?;
        {
            let case = &file.cases[index];
            if case.kind == CaseKind::Photo || case.photo.is_some() {
                return Err(
                    "A photo case cannot be appealed — the road back is a new photograph and a new ask"
                        .to_string(),
                );
            }
            if case.status != CaseStatus::Removed {
                return Err("Only removed words may be appealed".to_string());
            }
            if case.from != member {
                return Err("The appeal is the author's to speak".to_string());
            }
            if case.appeal.is_some() {
                return Err("The appeal is a right, once — this case has had it".to_string());
            }
        }
        file.cases[index].appeal = Some(Appeal {
            by: member.to_string(),
            opened_at_unix: now,
            panel: None,
            votes: Vec::new(),
            status: AppealStatus::Open,
            decided_at_unix: None,
        });
        let case = file.cases[index].clone();
        append_ledger(
            &mut file,
            LedgerKind::AppealOpened,
            case_id,
            member,
            None,
            now,
        );
        self.save(&file)?;
        Ok(case)
    }

    /// Speak a verdict on an appeal: restore, or uphold. The
    /// rules mirror the case's own court — seated, never the
    /// author, once each, the drawn panel only — with the
    /// fresh panel of seven the canon promises. A restore
    /// decision returns the case to `Restored`; carrying it
    /// out on the Talk record is the routes' step.
    pub fn appeal_vote(
        &self,
        case_id: u64,
        member: &str,
        verdict: AppealVerdict,
        reason: &str,
        now: u64,
    ) -> AppResult<AppealOutcome> {
        require_name(member, "Member")?;
        if reason.trim().is_empty() {
            return Err("An appeal verdict is spoken with its written reason".to_string());
        }
        if reason.chars().count() > 600 {
            return Err("An appeal verdict's reason is at most 600 letters".to_string());
        }
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        let index = file
            .cases
            .iter()
            .position(|case| case.id == case_id)
            .ok_or_else(|| "No case by that number".to_string())?;
        {
            let case = &file.cases[index];
            let appeal = case
                .appeal
                .as_ref()
                .ok_or_else(|| "No appeal stands on that case".to_string())?;
            if appeal.status != AppealStatus::Open {
                return Err("That appeal is already decided".to_string());
            }
            if !file.seats.iter().any(|seated| seated == member) {
                return Err("Only the seated may judge".to_string());
            }
            if case.from == member {
                return Err("A member does not judge their own words".to_string());
            }
            if appeal.votes.iter().any(|vote| vote.member == member) {
                return Err("Your verdict on this appeal is already spoken".to_string());
            }
        }

        // The fresh lot: the original voters — and the
        // flaggers, as ever — step off while the pool is
        // larger than the panel.
        if file.cases[index]
            .appeal
            .as_ref()
            .expect("the appeal stands")
            .panel
            .is_none()
        {
            let case = &file.cases[index];
            let appeal = case.appeal.as_ref().expect("the appeal stands");
            let mut aside = flaggers_of(&file, case);
            for vote in &case.votes {
                if !aside.contains(&vote.member) {
                    aside.push(vote.member.clone());
                }
            }
            let pool = panel_pool(&file.seats, &case.from, &aside, APPEAL_PANEL_SIZE);
            if pool.is_empty() {
                return Err("No one is left to judge this appeal".to_string());
            }
            let basis = format!(
                "appeal|case:{}|msg:{}|opened:{}|appeal_opened:{}|pool:{}",
                case.id,
                case.message_id,
                case.opened_at_unix,
                appeal.opened_at_unix,
                pool.join(",")
            );
            let members = draw_panel(&basis, &pool, APPEAL_PANEL_SIZE);
            file.cases[index]
                .appeal
                .as_mut()
                .expect("the appeal stands")
                .panel = Some(Panel {
                members,
                basis,
                drawn_at_unix: now,
            });
        }
        let panel = file.cases[index]
            .appeal
            .as_ref()
            .expect("the appeal stands")
            .panel
            .clone()
            .expect("the appeal panel stands drawn");
        if !panel.members.iter().any(|chosen| chosen == member) {
            return Err("The lot did not choose you for this appeal".to_string());
        }
        let threshold = panel.members.len() / 2 + 1;

        let case = &mut file.cases[index];
        let appeal = case.appeal.as_mut().expect("the appeal stands");
        appeal.votes.push(AppealVote {
            member: member.to_string(),
            verdict,
            at_unix: now,
            reason: reason.to_string(),
        });
        let count = |wanted: AppealVerdict| {
            appeal
                .votes
                .iter()
                .filter(|vote| vote.verdict == wanted)
                .count()
        };
        let decided = if count(AppealVerdict::Restore) >= threshold {
            Some(AppealVerdict::Restore)
        } else if count(AppealVerdict::Uphold) >= threshold {
            Some(AppealVerdict::Uphold)
        } else {
            None
        };
        if let Some(verdict) = decided {
            appeal.status = match verdict {
                AppealVerdict::Restore => AppealStatus::Restored,
                AppealVerdict::Uphold => AppealStatus::Upheld,
            };
            appeal.decided_at_unix = Some(now);
            if verdict == AppealVerdict::Restore {
                case.status = CaseStatus::Restored;
                case.weighed_and_cleared = true;
            }
        }
        // The appeal line's extras: the deciding reason and
        // the minority's notes — and, as on every Hunt line,
        // no reason at all when the case is the Hunt's.
        let mut extras = LedgerExtras::default();
        if let Some(verdict) = decided {
            let is_hunt = case.kind == CaseKind::Hunt;
            extras.reason = if is_hunt {
                None
            } else {
                Some(reason.to_string())
            };
            let minority: Vec<MinorityNote> = case
                .appeal
                .as_ref()
                .expect("the appeal stands")
                .votes
                .iter()
                .filter(|vote| vote.verdict != verdict)
                .map(|vote| MinorityNote {
                    member: vote.member.clone(),
                    reason: vote.reason.clone(),
                })
                .collect();
            extras.minority_notes = if minority.is_empty() {
                None
            } else {
                Some(minority)
            };
        }
        let case = case.clone();
        if let Some(verdict) = decided {
            append_ledger_verdict(
                &mut file,
                LedgerKind::AppealVerdict,
                case_id,
                member,
                None,
                Some(verdict),
                Some(panel.members.clone()),
                extras,
                now,
            );
        }
        self.save(&file)?;
        Ok(AppealOutcome { case, decided })
    }

    // ---- Statements (MODERATION.md §3) ----

    /// Speak a statement on a case: a side's own words, left
    /// on the record. Only the member who spoke the judged
    /// words and the member who brought them may speak; one
    /// statement stands per member, and speaking again
    /// replaces it. A case hears statements while it stands
    /// open, and while its appeal stands open — a decided
    /// case's record stands as it was spoken.
    pub fn add_statement(
        &self,
        case_id: u64,
        member: &str,
        words: &str,
        now: u64,
    ) -> AppResult<Case> {
        require_name(member, "Member")?;
        if words.trim().is_empty() || words.chars().count() > 2000 {
            return Err(
                "A statement is spoken in at most 2000 letters, and not in none".to_string(),
            );
        }
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        let index = file
            .cases
            .iter()
            .position(|case| case.id == case_id)
            .ok_or_else(|| "No case by that number".to_string())?;
        {
            let case = &file.cases[index];
            if member != case.from && member != case.flagged_by {
                return Err(
                    "A statement is spoken by a side of the case — the one who spoke the words, or the one who brought them"
                        .to_string(),
                );
            }
            let hearing = case.status == CaseStatus::Open
                || (case.status == CaseStatus::Removed
                    && case
                        .appeal
                        .as_ref()
                        .is_some_and(|appeal| appeal.status == AppealStatus::Open));
            if !hearing {
                return Err("That case is decided — its record stands as it was spoken".to_string());
            }
        }
        let case = &mut file.cases[index];
        if let Some(statement) = case
            .statements
            .iter_mut()
            .find(|statement| statement.member == member)
        {
            statement.words = words.to_string();
            statement.at_unix = now;
        } else {
            case.statements.push(Statement {
                member: member.to_string(),
                words: words.to_string(),
                at_unix: now,
            });
        }
        let case = case.clone();
        self.save(&file)?;
        Ok(case)
    }

    // ---- The sealed evidence (MODERATION.md §4.2) ----

    /// Read a case's sealed evidence record — and be written
    /// doing it: every reading through this door appends its
    /// own line to the record's access log before the record
    /// is handed over. `Ok(None)` when no record stands on
    /// the case.
    pub fn hunt_evidence(
        &self,
        case_id: u64,
        member: &str,
        what: &str,
        now: u64,
    ) -> AppResult<Option<HuntEvidence>> {
        require_name(member, "Member")?;
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        let Some(record) = file
            .hunt_evidence
            .iter_mut()
            .find(|record| record.case_id == case_id)
        else {
            return Ok(None);
        };
        record.access_log.push(EvidenceAccess {
            member: member.to_string(),
            at_unix: now,
            what: what.to_string(),
        });
        let record = record.clone();
        self.save(&file)?;
        Ok(Some(record))
    }

    /// A case's sealed evidence record, read without logging:
    /// the store's own inner door (and the tests'), never a
    /// face's — faces read through [`TableStore::hunt_evidence`]
    /// and are written in the log.
    pub fn evidence_for(&self, case_id: u64) -> AppResult<Option<HuntEvidence>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        Ok(file
            .hunt_evidence
            .iter()
            .find(|record| record.case_id == case_id)
            .cloned())
    }

    /// Speak one step of a Hunt case's evidence checklist, in
    /// the speaker's own name. Preservation and freeze are
    /// confirmed by the hand that did them; verification is a
    /// second duty-holder's — the hand that quarantined does
    /// not verify its own act.
    pub fn hunt_checklist(
        &self,
        case_id: u64,
        member: &str,
        step: HuntChecklistStep,
        _now: u64,
    ) -> AppResult<HuntEvidence> {
        require_name(member, "Member")?;
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        let record = file
            .hunt_evidence
            .iter_mut()
            .find(|record| record.case_id == case_id)
            .ok_or_else(|| "No Hunt record stands on that case".to_string())?;
        match step {
            HuntChecklistStep::Preservation => {
                record.checklist.preservation_confirmed_by = Some(member.to_string());
            }
            HuntChecklistStep::Freeze => {
                record.checklist.freeze_confirmed_by = Some(member.to_string());
            }
            HuntChecklistStep::Verify => {
                if member == record.preserved_by {
                    return Err(
                        "The hand that quarantined does not verify its own act — a second duty-holder verifies"
                            .to_string(),
                    );
                }
                record.checklist.verified_by = Some(member.to_string());
            }
        }
        let record = record.clone();
        self.save(&file)?;
        Ok(record)
    }
}

/// How long a refused knock bars the next one (PULSE.md §5):
/// 33 days, the troll road's patience.
pub const RESTORATION_REKNOCK_SECONDS: u64 = 33 * 86_400;

/// The decided Remove verdicts standing on a member's words:
/// ordinary and Hunt cases alike, decided Remove and not since
/// restored by an appeal (a restored case's status is
/// `Restored`, so it does not count — the words stand).
fn decided_removals<'a>(file: &'a TableFile, subject: &str) -> Vec<&'a Case> {
    file.cases
        .iter()
        .filter(|case| {
            case.from == subject
                && matches!(case.kind, CaseKind::Ordinary | CaseKind::Hunt)
                && case.status == CaseStatus::Removed
        })
        .collect()
}

/// The warning standing on a member, if one stands: a warning
/// case decided Remove, with no demotion and no restoration
/// decided after it.
fn standing_warning<'a>(file: &'a TableFile, subject: &str) -> Option<&'a Case> {
    // Verdicts land in an order; two landing in the same
    // second order by the case book, so a removal decided in
    // the warning's own second but under a later case still
    // reads as what it is — later.
    let decided_after =
        |case: &Case, at: u64, id: u64| (case.decided_at_unix.unwrap_or(0), case.id) > (at, id);
    file.cases
        .iter()
        .filter(|case| {
            case.kind == CaseKind::Warning
                && case.from == subject
                && case.status == CaseStatus::Removed
        })
        .filter(|warning| {
            let at = warning.decided_at_unix.unwrap_or(0);
            !file.cases.iter().any(|case| {
                case.from == subject
                    && matches!(case.kind, CaseKind::Demotion | CaseKind::Restoration)
                    && case.status == CaseStatus::Removed
                    && decided_after(case, at, warning.id)
            })
        })
        .max_by_key(|warning| warning.decided_at_unix.unwrap_or(0))
}

/// Whether the mask stands on a member, read from the ledger:
/// a demotion case decided Remove, with no restoration
/// decided after it.
fn is_demoted(file: &TableFile, subject: &str) -> bool {
    let demotion = file
        .cases
        .iter()
        .filter(|case| {
            case.kind == CaseKind::Demotion
                && case.from == subject
                && case.status == CaseStatus::Removed
        })
        .max_by_key(|case| case.decided_at_unix.unwrap_or(0));
    match demotion {
        None => false,
        Some(demotion) => {
            let at = demotion.decided_at_unix.unwrap_or(0);
            !file.cases.iter().any(|case| {
                case.kind == CaseKind::Restoration
                    && case.from == subject
                    && case.status == CaseStatus::Removed
                    && (case.decided_at_unix.unwrap_or(0), case.id) > (at, demotion.id)
            })
        }
    }
}

/// The whole count of the marks standing on one message.
fn counts_of(file: &TableFile, message_id: u64) -> MarkCounts {
    let mut counts = MarkCounts::default();
    for placed in &file.marks {
        if placed.message_id == message_id {
            counts.add(placed.mark, 1);
        }
    }
    counts
}

/// Who brought a case, in the panel's eyes: the member who
/// flagged it, and every member holding a 🚩 or 🔥 mark on
/// its message — the case's movers, who step off its panel
/// while the pool can spare them (§16.4).
fn flaggers_of(file: &TableFile, case: &Case) -> Vec<String> {
    let mut names = vec![case.flagged_by.clone()];
    for placed in &file.marks {
        if placed.message_id == case.message_id
            && matches!(placed.mark, Mark::Flag | Mark::Quarantine)
            && !names.contains(&placed.member)
        {
            names.push(placed.member.clone());
        }
    }
    names
}

/// The pool a panel is drawn from: the seated, the author
/// aside, sorted so the basis string is canonical. The
/// `aside` names (flaggers, and for appeals the original
/// voters) step off only while the pool is larger than the
/// panel itself — sortition chooses among a surplus; where
/// there is no surplus, the whole eligible Table is the
/// panel, which is exactly the founding-scale court. If
/// stepping aside would empty a surplus pool entirely, the
/// un-narrowed pool stands (someone must be able to judge).
impl TableStore {
    /// The panel arithmetic for one open case, computed exactly
    /// as the vote computes it — same pool, same sizes, same
    /// threshold — so the state answer's counts can never drift
    /// from the rule the vote enforces: (seated_count, panel_size,
    /// votes_needed). A drawn panel speaks for itself; an undrawn
    /// one is sized from the pool it would be drawn from. An open
    /// appeal is measured by the appeal's own rule (founding
    /// seats, the first panel's voters aside, seven to a panel).
    pub fn panel_need(
        &self,
        case: &Case,
        court_seats: &[String],
    ) -> AppResult<(usize, usize, usize)> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        let appeal_open = case
            .appeal
            .as_ref()
            .is_some_and(|appeal| appeal.status == AppealStatus::Open);
        if appeal_open {
            let appeal = case.appeal.as_ref().expect("the appeal stands");
            let panel_size = if let Some(panel) = &appeal.panel {
                panel.members.len()
            } else {
                let mut aside = flaggers_of(&file, case);
                for vote in &case.votes {
                    if !aside.contains(&vote.member) {
                        aside.push(vote.member.clone());
                    }
                }
                let pool = panel_pool(&file.seats, &case.from, &aside, APPEAL_PANEL_SIZE);
                pool.len().min(APPEAL_PANEL_SIZE)
            };
            return Ok((file.seats.len(), panel_size, panel_size / 2 + 1));
        }
        let panel_size = if let Some(panel) = &case.panel {
            panel.members.len()
        } else {
            let flaggers = flaggers_of(&file, case);
            let pool = panel_pool(court_seats, &case.from, &flaggers, PANEL_SIZE);
            pool.len().min(PANEL_SIZE)
        };
        Ok((court_seats.len(), panel_size, panel_size / 2 + 1))
    }
}

fn panel_pool(seats: &[String], author: &str, aside: &[String], panel_size: usize) -> Vec<String> {
    let mut pool: Vec<String> = seats
        .iter()
        .filter(|seated| *seated != author)
        .cloned()
        .collect();
    if pool.len() > panel_size {
        let narrowed: Vec<String> = pool
            .iter()
            .filter(|name| !aside.contains(name))
            .cloned()
            .collect();
        if !narrowed.is_empty() {
            pool = narrowed;
        }
    }
    pool.sort();
    pool
}

/// Draw a panel by lot: deterministic from `basis` alone.
/// The basis is hashed with SHA-256; the digest seeds a
/// SplitMix64 stream; the pool is Fisher–Yates shuffled by
/// that stream and the first `size` names are the panel, in
/// the order the lot spoke them. Same basis, same pool, same
/// panel — anyone can recompute it, which is the point: the
/// lot is verifiable, not trusted.
pub fn draw_panel(basis: &str, pool: &[String], size: usize) -> Vec<String> {
    let digest = Sha256::digest(basis.as_bytes());
    let mut seed = u64::from_be_bytes(digest[..8].try_into().expect("eight bytes"));
    let mut names = pool.to_vec();
    // Fisher–Yates, from the last name down.
    for i in (1..names.len()).rev() {
        seed = splitmix64(seed);
        let j = (seed % (i as u64 + 1)) as usize;
        names.swap(i, j);
    }
    names.truncate(size.min(names.len()));
    names
}

/// One step of SplitMix64: a small, well-known stream with
/// good avalanche — enough for a lot, and nothing like a
/// secret: the seed is printed on the case.
fn splitmix64(state: u64) -> u64 {
    let mut z = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The sealed evidence of a Hunt case: the words' SHA-256,
/// hex — the fact of the thing, never the thing.
fn content_hash(body: &str) -> String {
    let digest = Sha256::digest(body.as_bytes());
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

/// Seal a Hunt case's evidence record (MODERATION.md §4.2)
/// at the moment its quarantine lands, if none stands yet:
/// preserved now, by this hand, with the preservation itself
/// as the access log's first line.
fn seal_evidence(file: &mut TableFile, case_id: u64, actor: &str, now: u64) {
    if file
        .hunt_evidence
        .iter()
        .any(|record| record.case_id == case_id)
    {
        return;
    }
    file.hunt_evidence.push(HuntEvidence {
        case_id,
        preserved_at_unix: now,
        preserved_by: actor.to_string(),
        checklist: HuntChecklist::default(),
        access_log: vec![EvidenceAccess {
            member: actor.to_string(),
            at_unix: now,
            what: "preserved".to_string(),
        }],
    });
}

/// The extra record a ledger line may carry (MODERATION.md
/// §3, §4): grounds, reasons, sanctions, minority notes, and
/// the collapse arithmetic's counts — each line kind speaks
/// only its own.
#[derive(Default)]
struct LedgerExtras {
    ground: Option<Ground>,
    reason: Option<String>,
    sanction: Option<String>,
    minority_notes: Option<Vec<MinorityNote>>,
    mark_counts: Option<MarkCounts>,
    net_sink: Option<i64>,
}

fn append_ledger(
    file: &mut TableFile,
    kind: LedgerKind,
    case_id: u64,
    actor: &str,
    verdict: Option<Verdict>,
    now: u64,
) {
    append_ledger_verdict(
        file,
        kind,
        case_id,
        actor,
        verdict,
        None,
        None,
        LedgerExtras::default(),
        now,
    );
}

fn append_ledger_hunt(
    file: &mut TableFile,
    kind: LedgerKind,
    case_id: u64,
    actor: &str,
    category: HuntCategory,
    hash: &str,
    now: u64,
) {
    let seq = next_seq(file);
    file.ledger.push(LedgerEntry {
        seq,
        kind,
        case_id,
        actor: actor.to_string(),
        verdict: None,
        at_unix: now,
        appeal_verdict: None,
        category: Some(category),
        content_hash: Some(hash.to_string()),
        panel: None,
        ground: None,
        reason: None,
        sanction: None,
        minority_notes: None,
        mark_counts: None,
        net_sink: None,
    });
}

#[allow(clippy::too_many_arguments)]
fn append_ledger_verdict(
    file: &mut TableFile,
    kind: LedgerKind,
    case_id: u64,
    actor: &str,
    verdict: Option<Verdict>,
    appeal_verdict: Option<AppealVerdict>,
    panel: Option<Vec<String>>,
    extras: LedgerExtras,
    now: u64,
) {
    let seq = next_seq(file);
    file.ledger.push(LedgerEntry {
        seq,
        kind,
        case_id,
        actor: actor.to_string(),
        verdict,
        at_unix: now,
        appeal_verdict,
        category: None,
        content_hash: None,
        panel,
        ground: extras.ground,
        reason: extras.reason,
        sanction: extras.sanction,
        minority_notes: extras.minority_notes,
        mark_counts: extras.mark_counts,
        net_sink: extras.net_sink,
    });
}

fn next_seq(file: &mut TableFile) -> u64 {
    let seq = if file.next_ledger_seq == 0 {
        1
    } else {
        file.next_ledger_seq
    };
    file.next_ledger_seq = seq + 1;
    seq
}

fn require_name(value: &str, label: &str) -> AppResult<()> {
    if value.trim().is_empty() {
        return Err(format!("{label} name is empty"));
    }
    if value.len() > MAX_NAME_BYTES {
        return Err(format!("{label} name exceeds {MAX_NAME_BYTES} bytes"));
    }
    Ok(())
}

fn load_json<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> AppResult<T> {
    if !path.exists() {
        return Ok(T::default());
    }
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("Invalid file {}: {error}", path.display()))
}

fn save_json<T: Serialize>(path: &Path, data: &T) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid path: {}", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {}", parent.display(), error))?;

    let text = serde_json::to_string_pretty(data)
        .map_err(|error| format!("Could not serialize: {error}"))?;

    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not open {}: {}", path.display(), error))?;

    file.write_all(format!("{text}\n").as_bytes())
        .map_err(|error| format!("Could not write {}: {}", path.display(), error))?;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure {}: {}", path.display(), error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn store() -> (tempfile::TempDir, TableStore) {
        let dir = tempdir().expect("tempdir");
        let store = TableStore::load_from_path(dir.path().join("table.json")).expect("store");
        (dir, store)
    }

    #[test]
    fn seats_are_voluntary_and_survive_a_reload() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("table.json");
        {
            let store = TableStore::load_from_path(path.clone()).expect("store");
            assert!(store.seats().unwrap().is_empty());
            assert!(!store.is_seated("knight").unwrap());
            // Sitting twice is sitting once; the roll keeps
            // the order seats were taken in.
            store.set_seat("knight", true).unwrap();
            store.set_seat("knight", true).unwrap();
            store.set_seat("dame", true).unwrap();
            assert_eq!(store.seats().unwrap(), vec!["knight", "dame"]);
            // Leaving is free, and leaving twice is nothing.
            store.set_seat("knight", false).unwrap();
            store.set_seat("knight", false).unwrap();
            assert_eq!(store.seats().unwrap(), vec!["dame"]);
            assert!(!store.is_seated("knight").unwrap());
        }
        let reopened = TableStore::load_from_path(path).expect("reopened store");
        assert_eq!(reopened.seats().unwrap(), vec!["dame"]);
        assert!(reopened.is_seated("dame").unwrap());
    }

    #[test]
    fn a_place_case_is_born_with_its_place_and_its_trust() {
        let (_dir, store) = store();
        let case = store
            .flag_in_place(
                7,
                "dame",
                "Words spoken in the place.",
                "knight",
                Some("pl:US:FL:Okaloosa:4152311"),
                true,
                100,
            )
            .unwrap();
        assert_eq!(case.place_id.as_deref(), Some("pl:US:FL:Okaloosa:4152311"));
        assert!(case.trustee);
        assert_eq!(case.carried_by, None);
        // A founding case carries neither mark.
        let plain = store.flag(8, "dame", "Words.", "knight", 101).unwrap();
        assert_eq!(plain.place_id, None);
        assert!(!plain.trustee);
        // The marks survive the file: a reloaded store reads
        // the same case.
        let reloaded = store.case(case.id).unwrap().expect("the case");
        assert_eq!(reloaded, case);
    }

    #[test]
    fn a_chapter_bench_judges_its_places_case_and_the_founding_bench_may_not() {
        let (_dir, store) = store();
        // The founding Table sits knight; the place's chapter
        // sits three of its own.
        store.set_seat("knight", true).unwrap();
        let chapter = vec!["ada".to_string(), "bob".to_string(), "cy".to_string()];
        let case = store
            .flag_in_place(
                9,
                "dame",
                "Words in the place's rooms.",
                "ada",
                Some("pl:US:FL:Okaloosa:4152311"),
                false,
                100,
            )
            .unwrap();
        // A founding seat is not a chapter seat.
        let refused = store.vote_with_seats(
            case.id,
            "knight",
            Verdict::Keep,
            None,
            "A spoken reason",
            &chapter,
            110,
        );
        assert!(
            refused
                .err()
                .expect("the founding bench does not judge here")
                .contains("Only the seated may judge")
        );
        // The panel is drawn from the chapter's own pool: all
        // three sit on it, and two voices decide.
        let first = store
            .vote_with_seats(
                case.id,
                "ada",
                Verdict::Remove,
                Some(Ground::SpamFraud),
                "A spoken reason",
                &chapter,
                111,
            )
            .unwrap();
        assert_eq!(first.decided, None);
        let panel = first.case.panel.clone().expect("the lot was cast");
        assert_eq!(panel.members.len(), 3);
        for member in &panel.members {
            assert!(chapter.contains(member));
        }
        let second = store
            .vote_with_seats(
                case.id,
                "bob",
                Verdict::Remove,
                Some(Ground::SpamFraud),
                "A spoken reason",
                &chapter,
                112,
            )
            .unwrap();
        assert_eq!(second.decided, Some(Verdict::Remove));
        assert_eq!(second.case.status, CaseStatus::Removed);
    }

    #[test]
    fn carrying_moves_a_place_case_to_the_founding_table_and_writes_the_ledger() {
        let (_dir, store) = store();
        let case = store
            .flag_in_place(
                11,
                "dame",
                "Words carried up.",
                "knight",
                Some("pl:US:FL:Okaloosa:4152311"),
                false,
                100,
            )
            .unwrap();
        let carried = store.carry_case(case.id, "steward", 120).unwrap();
        assert_eq!(carried.carried_by.as_deref(), Some("steward"));
        assert_eq!(carried.carried_at_unix, Some(120));
        let ledger = store.ledger().unwrap();
        let line = ledger.last().expect("the carrying is written");
        assert_eq!(line.kind, LedgerKind::Carried);
        assert_eq!(line.case_id, case.id);
        assert_eq!(line.actor, "steward");
        // A carried case cannot be carried again, and a
        // founding case was never anywhere else.
        assert!(store.carry_case(case.id, "steward", 121).is_err());
        let plain = store.flag(12, "dame", "Words.", "knight", 122).unwrap();
        assert!(store.carry_case(plain.id, "steward", 123).is_err());
        // A decided case has nothing to carry.
        let decided = store
            .flag_in_place(
                13,
                "dame",
                "Words decided.",
                "knight",
                Some("pl:US:FL:Okaloosa:4152311"),
                false,
                124,
            )
            .unwrap();
        store.set_seat("knight", true).unwrap();
        store
            .vote(
                decided.id,
                "knight",
                Verdict::Keep,
                None,
                "A spoken reason",
                125,
            )
            .unwrap();
        assert!(store.carry_case(decided.id, "steward", 126).is_err());
    }

    #[test]
    fn flag_opens_a_case_and_writes_the_ledger() {
        let (_dir, store) = store();
        let case = store
            .flag(7, "dame", "Words that will be judged.", "knight", 100)
            .unwrap();
        assert_eq!(case.id, 1);
        assert_eq!(case.message_id, 7);
        assert_eq!(case.from, "dame");
        assert_eq!(case.body, "Words that will be judged.");
        assert_eq!(case.flagged_by, "knight");
        assert_eq!(case.status, CaseStatus::Open);
        assert!(case.votes.is_empty());

        // The same words cannot be brought twice while a case
        // stands open — but another message can.
        assert!(
            store
                .flag(7, "dame", "Words that will be judged.", "dame", 101)
                .is_err()
        );
        let second = store
            .flag(8, "dame", "Other words.", "knight", 102)
            .unwrap();
        assert_eq!(second.id, 2);

        let ledger = store.ledger().unwrap();
        assert_eq!(ledger.len(), 2);
        assert_eq!(ledger[0].seq, 1);
        assert_eq!(ledger[0].kind, LedgerKind::CaseOpened);
        assert_eq!(ledger[0].case_id, 1);
        assert_eq!(ledger[0].actor, "knight");
        assert_eq!(ledger[0].verdict, None);
        assert_eq!(ledger[1].seq, 2);
        assert_eq!(ledger[1].case_id, 2);
    }

    #[test]
    fn a_lone_seated_voter_decides_and_the_ledger_speaks() {
        let (_dir, store) = store();
        store.set_seat("knight", true).unwrap();
        let case = store
            .flag(3, "dame", "Judged words.", "knight", 10)
            .unwrap();
        // Dame does not sit: knight is the only seated member,
        // and the only eligible voter — one vote is the court.
        let outcome = store
            .vote(
                case.id,
                "knight",
                Verdict::Remove,
                Some(Ground::SpamFraud),
                "A spoken reason",
                20,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(Verdict::Remove));
        assert_eq!(outcome.case.status, CaseStatus::Removed);
        assert_eq!(outcome.case.decided_at_unix, Some(20));
        assert_eq!(outcome.case.votes.len(), 1);

        let ledger = store.ledger().unwrap();
        assert_eq!(ledger.len(), 2);
        assert_eq!(ledger[1].kind, LedgerKind::Verdict);
        assert_eq!(ledger[1].case_id, case.id);
        assert_eq!(ledger[1].actor, "knight");
        assert_eq!(ledger[1].verdict, Some(Verdict::Remove));

        // A decided case takes no more votes — and its words
        // may be brought again under a new case.
        assert!(
            store
                .vote(
                    case.id,
                    "knight",
                    Verdict::Keep,
                    None,
                    "A spoken reason",
                    30
                )
                .is_err()
        );
        let reopened = store
            .flag(3, "dame", "Judged words.", "knight", 40)
            .unwrap();
        assert_eq!(reopened.status, CaseStatus::Open);
        assert_ne!(reopened.id, case.id);
    }

    #[test]
    fn vote_refuses_the_unseated_the_author_and_the_twice_spoken() {
        let (_dir, store) = store();
        let case = store.flag(5, "dame", "Her words.", "knight", 10).unwrap();
        // Unseated: knight brought the case but has not sat.
        assert!(
            store
                .vote(
                    case.id,
                    "knight",
                    Verdict::Remove,
                    None,
                    "A spoken reason",
                    11
                )
                .is_err()
        );
        // The author, even seated, never judges her own words.
        store.set_seat("dame", true).unwrap();
        assert!(
            store
                .vote(case.id, "dame", Verdict::Keep, None, "A spoken reason", 12)
                .is_err()
        );
        // Seated and eligible, knight speaks — with dame the
        // only other seat and the author besides, knight alone
        // is eligible, so this decides; a second word from him
        // is refused first by the case being closed.
        store.set_seat("knight", true).unwrap();
        let outcome = store
            .vote(
                case.id,
                "knight",
                Verdict::Keep,
                None,
                "A spoken reason",
                13,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(Verdict::Keep));
        assert!(
            store
                .vote(
                    case.id,
                    "knight",
                    Verdict::Keep,
                    None,
                    "A spoken reason",
                    14
                )
                .is_err()
        );
        // No case by that number.
        assert!(
            store
                .vote(99, "knight", Verdict::Keep, None, "A spoken reason", 15)
                .is_err()
        );
    }

    #[test]
    fn majority_of_three_and_a_tie_stays_open() {
        let (_dir, store) = store();
        for member in ["knight", "dame", "linz"] {
            store.set_seat(member, true).unwrap();
        }
        // Three seated, author among them: two eligible voters,
        // so a verdict needs both — one keep and one remove is
        // a tie, and the case stands open.
        let case = store.flag(9, "linz", "Third words.", "knight", 10).unwrap();
        let first = store
            .vote(
                case.id,
                "knight",
                Verdict::Keep,
                None,
                "A spoken reason",
                11,
            )
            .unwrap();
        assert_eq!(first.decided, None);
        assert_eq!(first.case.status, CaseStatus::Open);
        // Knight cannot speak twice to break his own tie.
        assert!(
            store
                .vote(
                    case.id,
                    "knight",
                    Verdict::Remove,
                    Some(Ground::SpamFraud),
                    "A spoken reason",
                    12
                )
                .is_err()
        );
        let second = store
            .vote(
                case.id,
                "dame",
                Verdict::Remove,
                Some(Ground::SpamFraud),
                "A spoken reason",
                13,
            )
            .unwrap();
        assert_eq!(second.decided, None);
        assert_eq!(second.case.status, CaseStatus::Open);

        // A fresh case, a fourth member sitting: three eligible,
        // two of one mind decide.
        store.set_seat("muse", true).unwrap();
        let case = store.flag(10, "linz", "Fourth words.", "dame", 20).unwrap();
        let first = store
            .vote(
                case.id,
                "knight",
                Verdict::Remove,
                Some(Ground::SpamFraud),
                "A spoken reason",
                21,
            )
            .unwrap();
        assert_eq!(first.decided, None);
        let second = store
            .vote(
                case.id,
                "dame",
                Verdict::Remove,
                Some(Ground::SpamFraud),
                "A spoken reason",
                22,
            )
            .unwrap();
        assert_eq!(second.decided, Some(Verdict::Remove));
        assert_eq!(second.case.status, CaseStatus::Removed);
    }

    #[test]
    fn cases_and_ledger_survive_a_reload() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("table.json");
        {
            let store = TableStore::load_from_path(path.clone()).expect("store");
            store.set_seat("knight", true).unwrap();
            let case = store.flag(4, "dame", "Kept words.", "knight", 10).unwrap();
            let outcome = store
                .vote(
                    case.id,
                    "knight",
                    Verdict::Keep,
                    None,
                    "A spoken reason",
                    11,
                )
                .unwrap();
            assert_eq!(outcome.decided, Some(Verdict::Keep));
        }
        let reopened = TableStore::load_from_path(path).expect("reopened store");
        let cases = reopened.cases().unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].status, CaseStatus::Kept);
        assert_eq!(cases[0].votes.len(), 1);
        let ledger = reopened.ledger().unwrap();
        assert_eq!(ledger.len(), 2);
        assert_eq!(ledger[1].verdict, Some(Verdict::Keep));
        // The sequences continue where the last life left them.
        let next = reopened
            .flag(5, "dame", "More words.", "knight", 12)
            .unwrap();
        assert_eq!(next.id, 2);
        assert_eq!(reopened.ledger().unwrap()[2].seq, 3);
    }

    // ---- The Ten Marks ----

    #[test]
    fn the_ten_marks_are_the_canon_set() {
        // EXPANSION §16.3, in its own order — if this list ever
        // drifts from the doc, one of them is wrong on purpose
        // and the change belongs in both places.
        let names: Vec<&str> = Mark::ALL.iter().map(|mark| mark.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "rise",
                "sink",
                "witness",
                "protect",
                "flag",
                "dispute",
                "appeal",
                "validate",
                "quarantine",
                "redeem"
            ]
        );
        for mark in Mark::ALL {
            assert_eq!(Mark::parse(mark.as_str()), Some(mark));
            assert!(!mark.glyph().is_empty());
        }
        assert!(Mark::Quarantine.is_hunt_class());
        assert!(!Mark::Flag.is_hunt_class());
    }

    #[test]
    fn marks_toggle_count_and_are_one_of_each_kind() {
        let (_dir, store) = store();
        // Placing stands; placing again withdraws.
        let outcome = store.apply_mark("knight", 7, Mark::Rise, 10).unwrap();
        assert!(outcome.placed);
        assert_eq!(outcome.counts.rise, 1);
        let outcome = store.apply_mark("knight", 7, Mark::Rise, 11).unwrap();
        assert!(!outcome.placed);
        assert_eq!(outcome.counts.rise, 0);
        // Kinds are independent: one member may hold several.
        store.apply_mark("knight", 7, Mark::Rise, 12).unwrap();
        store.apply_mark("knight", 7, Mark::Validate, 13).unwrap();
        store.apply_mark("dame", 7, Mark::Rise, 14).unwrap();
        let counts = store.counts_for(7).unwrap();
        assert_eq!(counts.rise, 2);
        assert_eq!(counts.validate, 1);
        // record_mark never withdraws and never doubles.
        store.record_mark("knight", 7, Mark::Flag, 15).unwrap();
        let outcome = store.record_mark("knight", 7, Mark::Flag, 16).unwrap();
        assert!(outcome.placed);
        assert_eq!(outcome.counts.flag, 1);
        // The view: whole counts, and which are mine.
        let view = store.marks_view("knight").unwrap();
        assert_eq!(view.len(), 1);
        assert_eq!(view[0].message_id, 7);
        assert_eq!(view[0].mine, vec![Mark::Rise, Mark::Validate, Mark::Flag]);
        assert!(!view[0].collapsed);
    }

    #[test]
    fn collapse_is_arithmetic_and_lifts_by_the_same_arithmetic() {
        let (_dir, store) = store();
        // One unanswered Sink collapses (the Talk threshold).
        let outcome = store.apply_mark("knight", 7, Mark::Sink, 10).unwrap();
        assert!(outcome.collapsed);
        assert_eq!(store.collapsed_ids().unwrap(), vec![7]);
        // A Witness lifts it: net Sink falls below the line.
        let outcome = store.apply_mark("dame", 7, Mark::Witness, 11).unwrap();
        assert!(!outcome.collapsed);
        assert!(store.collapsed_ids().unwrap().is_empty());
        // A Protect answers a Sink the same way.
        store.apply_mark("knight", 8, Mark::Sink, 12).unwrap();
        assert_eq!(store.collapsed_ids().unwrap(), vec![8]);
        store.apply_mark("dame", 8, Mark::Protect, 13).unwrap();
        assert!(store.collapsed_ids().unwrap().is_empty());
        // Withdrawing the Sink lifts it too.
        store.apply_mark("knight", 9, Mark::Sink, 14).unwrap();
        store.apply_mark("knight", 9, Mark::Sink, 15).unwrap();
        assert!(store.collapsed_ids().unwrap().is_empty());
        // The crossings are written, once each, in order.
        let kinds: Vec<LedgerKind> = store
            .ledger()
            .unwrap()
            .iter()
            .map(|entry| entry.kind)
            .collect();
        assert_eq!(
            kinds,
            vec![
                LedgerKind::Collapsed,
                LedgerKind::Uncollapsed,
                LedgerKind::Collapsed,
                LedgerKind::Uncollapsed,
                LedgerKind::Collapsed,
                LedgerKind::Uncollapsed,
            ]
        );
    }

    // ---- The Hunt ----

    #[test]
    fn a_duty_quarantine_seals_the_words_and_writes_the_hunt_lines() {
        let (_dir, store) = store();
        let outcome = store
            .hunt_flag(
                7,
                "dame",
                "Words that may not be shown.",
                "knight",
                HuntCategory::ChildSafety,
                true,
                100,
            )
            .unwrap();
        assert!(outcome.opened);
        assert!(!outcome.escalated);
        assert!(outcome.quarantined_now);
        let case = outcome.case;
        assert_eq!(case.kind, CaseKind::Hunt);
        assert_eq!(case.category, Some(HuntCategory::ChildSafety));
        // The card is sealed: no words, only their hash.
        assert_eq!(case.body, "");
        assert_eq!(
            case.content_hash.as_deref(),
            Some(content_hash("Words that may not be shown.").as_str())
        );
        assert!(case.quarantined);
        // The ledger: the opening and the quarantine, both
        // carrying the hash and the lane, neither the words.
        let ledger = store.ledger().unwrap();
        assert_eq!(ledger.len(), 2);
        assert_eq!(ledger[0].kind, LedgerKind::CaseOpened);
        assert_eq!(ledger[0].category, Some(HuntCategory::ChildSafety));
        assert_eq!(ledger[0].content_hash, case.content_hash);
        assert_eq!(ledger[1].kind, LedgerKind::HuntQuarantine);
        assert_eq!(ledger[1].actor, "knight");
        // The Hunt is not called twice on the same words.
        assert!(
            store
                .hunt_flag(
                    7,
                    "dame",
                    "Words that may not be shown.",
                    "dame",
                    HuntCategory::ChildSafety,
                    true,
                    101,
                )
                .is_err()
        );
    }

    #[test]
    fn a_hunt_mark_without_duty_opens_but_does_not_quarantine() {
        let (_dir, store) = store();
        let outcome = store
            .hunt_flag(
                7,
                "dame",
                "Suspected words.",
                "knight",
                HuntCategory::ImminentViolence,
                false,
                100,
            )
            .unwrap();
        assert!(outcome.opened);
        assert!(!outcome.quarantined_now);
        assert!(!outcome.case.quarantined);
        // Only the opening line: no quarantine happened.
        let ledger = store.ledger().unwrap();
        assert_eq!(ledger.len(), 1);
        assert_eq!(ledger[0].kind, LedgerKind::CaseOpened);
    }

    #[test]
    fn the_hunt_takes_up_an_open_ordinary_case_and_seals_it() {
        let (_dir, store) = store();
        let ordinary = store
            .flag(7, "dame", "Words first judged in the open.", "dame", 10)
            .unwrap();
        assert_eq!(ordinary.body, "Words first judged in the open.");
        let outcome = store
            .hunt_flag(
                7,
                "dame",
                "Words first judged in the open.",
                "knight",
                HuntCategory::ClearlyIllegal,
                true,
                20,
            )
            .unwrap();
        assert!(outcome.escalated);
        assert!(!outcome.opened);
        assert_eq!(outcome.case.id, ordinary.id);
        assert_eq!(outcome.case.kind, CaseKind::Hunt);
        // The snapshot is gone from the card; the hash stands.
        assert_eq!(outcome.case.body, "");
        assert!(outcome.case.content_hash.is_some());
        assert!(outcome.case.quarantined);
        let kinds: Vec<LedgerKind> = store
            .ledger()
            .unwrap()
            .iter()
            .map(|entry| entry.kind)
            .collect();
        assert_eq!(
            kinds,
            vec![
                LedgerKind::CaseOpened,
                LedgerKind::HuntEscalation,
                LedgerKind::HuntQuarantine,
            ]
        );
    }

    #[test]
    fn a_hunt_case_is_reviewed_by_the_panel_after_the_fact() {
        let (_dir, store) = store();
        store.set_seat("knight", true).unwrap();
        let outcome = store
            .hunt_flag(
                7,
                "dame",
                "Quarantined words.",
                "knight",
                HuntCategory::ChildSafety,
                true,
                10,
            )
            .unwrap();
        // The review: knight, the only seated member besides
        // the author, keeps the words — the quarantine is
        // reversed by the panel's word (the routes restore
        // the Talk record on this outcome).
        let review = store
            .vote(
                outcome.case.id,
                "knight",
                Verdict::Keep,
                None,
                "A spoken reason",
                20,
            )
            .unwrap();
        assert_eq!(review.decided, Some(Verdict::Keep));
        assert_eq!(review.case.status, CaseStatus::Kept);
    }

    #[test]
    fn a_photo_case_opens_votes_without_grounds_and_refuses_an_appeal() {
        let (_dir, store) = store();
        store.set_seat("knight", true).unwrap();
        store.set_seat("dame", true).unwrap();
        let photo = PhotoRef {
            owner: "scarlett".to_string(),
            specimen_id: "spec-1".to_string(),
            photo_path: "bear.jpg".to_string(),
        };
        let case = store
            .flag_photo(
                "scarlett",
                "knight",
                "Barnaby",
                photo.clone(),
                &["A person may be in this photo, about the middle.".to_string()],
                "asked onto the public shelf",
                100,
            )
            .unwrap();
        assert_eq!(case.kind, CaseKind::Photo);
        assert_eq!(case.message_id, 0);
        assert_eq!(case.from, "scarlett");
        assert_eq!(case.flagged_by, "knight");
        assert_eq!(case.photo.as_ref(), Some(&photo));
        assert!(case.body.contains("Barnaby"));
        assert!(case.body.contains("bear.jpg"));
        assert!(case.body.contains("A person may be in this photo"));
        // One open photo case per photograph.
        assert_eq!(
            store
                .flag_photo(
                    "scarlett",
                    "knight",
                    "Barnaby",
                    photo.clone(),
                    &[],
                    "asked onto the public shelf",
                    101,
                )
                .expect_err("must refuse"),
            "That photo is already before the Table"
        );
        // A photo vote takes no ground.
        assert_eq!(
            store
                .vote(
                    case.id,
                    "knight",
                    Verdict::Remove,
                    Some(Ground::KidsSpace),
                    "A person can be seen.",
                    110,
                )
                .err()
                .expect("must refuse"),
            "A photo case takes no ground — the question is only whether the photo shows an object"
        );
        // Remove without a ground decides: held, no ground on
        // the record, and the ledger line names the outcome
        // and carries the deciding reason.
        let first = store
            .vote(
                case.id,
                "knight",
                Verdict::Remove,
                None,
                "Hands are in it.",
                111,
            )
            .unwrap();
        assert_eq!(first.decided, None);
        let decided = store
            .vote(
                case.id,
                "dame",
                Verdict::Remove,
                None,
                "A person can be seen in this photo.",
                112,
            )
            .unwrap();
        assert_eq!(decided.decided, Some(Verdict::Remove));
        assert_eq!(decided.case.decided_ground, None);
        let ledger = store.ledger().unwrap();
        let line = ledger
            .iter()
            .find(|entry| entry.kind == LedgerKind::Verdict && entry.case_id == case.id)
            .expect("the verdict line");
        assert_eq!(line.verdict, Some(Verdict::Remove));
        assert_eq!(line.sanction.as_deref(), Some("held"));
        assert_eq!(
            line.reason.as_deref(),
            Some("A person can be seen in this photo.")
        );
        // No appeal stands on a photo case: the road back is
        // a new photograph and a new ask.
        assert_eq!(
            store
                .appeal(case.id, "scarlett", 120)
                .expect_err("must refuse"),
            "A photo case cannot be appealed — the road back is a new photograph and a new ask"
        );
        // And a fresh ask on the same photograph opens a fresh
        // case once the first is decided.
        let second = store
            .flag_photo(
                "scarlett",
                "scarlett",
                "Barnaby",
                photo.clone(),
                &[],
                "asked onto the public shelf",
                130,
            )
            .unwrap();
        let kept = store
            .vote(
                second.id,
                "knight",
                Verdict::Keep,
                None,
                "Only the bear.",
                131,
            )
            .unwrap();
        assert_eq!(kept.decided, None);
        let kept = store
            .vote(
                second.id,
                "dame",
                Verdict::Keep,
                None,
                "Only the bear.",
                132,
            )
            .unwrap();
        assert_eq!(kept.decided, Some(Verdict::Keep));
    }

    #[test]
    fn a_hunt_photo_case_carries_hash_and_lane_and_no_body() {
        let (_dir, store) = store();
        store.set_seat("knight", true).unwrap();
        store.set_seat("dame", true).unwrap();
        let photo = PhotoRef {
            owner: "scarlett".to_string(),
            specimen_id: "spec-1".to_string(),
            photo_path: "bear.jpg".to_string(),
        };
        let case = store
            .flag_photo_hunt("scarlett", "maxwell", photo, "ab12cd", 100)
            .unwrap();
        assert_eq!(case.kind, CaseKind::Hunt);
        assert_eq!(case.category, Some(HuntCategory::ChildSafety));
        assert_eq!(case.content_hash.as_deref(), Some("ab12cd"));
        assert_eq!(case.body, "");
        assert!(case.photo.is_some());
        // The Hunt's verdict line prints hash, category, and
        // verdict only — no reason.
        store
            .vote(
                case.id,
                "knight",
                Verdict::Remove,
                None,
                "sealed words",
                110,
            )
            .unwrap();
        let decided = store
            .vote(case.id, "dame", Verdict::Remove, None, "sealed words", 111)
            .unwrap();
        assert_eq!(decided.decided, Some(Verdict::Remove));
        let ledger = store.ledger().unwrap();
        let line = ledger
            .iter()
            .find(|entry| entry.kind == LedgerKind::Verdict && entry.case_id == case.id)
            .expect("the verdict line");
        assert_eq!(line.reason, None);
        // The opening line is the Hunt line that carries the
        // hash and the lane.
        let opened = ledger
            .iter()
            .find(|entry| entry.kind == LedgerKind::CaseOpened && entry.case_id == case.id)
            .expect("the opening line");
        assert_eq!(opened.content_hash.as_deref(), Some("ab12cd"));
        assert_eq!(opened.category, Some(HuntCategory::ChildSafety));
    }

    // ---- Panels by lot ----

    #[test]
    fn the_lot_is_deterministic_and_anyone_can_recompute_it() {
        let pool: Vec<String> = (0..200).map(|i| format!("member-{i:03}")).collect();
        let first = draw_panel("panel|case:1|msg:7|opened:100|pool:x", &pool, PANEL_SIZE);
        let second = draw_panel("panel|case:1|msg:7|opened:100|pool:x", &pool, PANEL_SIZE);
        assert_eq!(first, second);
        assert_eq!(first.len(), PANEL_SIZE);
        // Distinct names, all from the pool.
        let mut sorted = first.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), PANEL_SIZE);
        assert!(first.iter().all(|name| pool.contains(name)));
        // A different case draws a different lot.
        let other = draw_panel("panel|case:2|msg:7|opened:100|pool:x", &pool, PANEL_SIZE);
        assert_ne!(first, other);
        // A small pool is taken whole: the founding-scale court.
        let pair = vec!["dame".to_string(), "knight".to_string()];
        let drawn = draw_panel(
            "panel|case:1|msg:1|opened:1|pool:dame,knight",
            &pair,
            PANEL_SIZE,
        );
        assert_eq!(drawn.len(), 2);
        assert!(drawn.contains(&"knight".to_string()));
        assert!(drawn.contains(&"dame".to_string()));
    }

    #[test]
    fn at_scale_the_lot_excludes_the_flagger_and_the_unchosen_may_not_vote() {
        let (_dir, store) = store();
        // Author + nine more at the Table.
        store.set_seat("author", true).unwrap();
        for i in 1..=9 {
            store.set_seat(&format!("m{i}"), true).unwrap();
        }
        let case = store
            .flag(7, "author", "Judged at scale.", "m1", 100)
            .unwrap();
        // The pool the lot must use: the seated, the author
        // aside (9), narrowed by the flagger (m1) because the
        // pool is larger than the panel — 8 names.
        let pool: Vec<String> = (2..=9).map(|i| format!("m{i}")).collect();
        let basis = format!(
            "panel|case:{}|msg:7|opened:100|pool:{}",
            case.id,
            pool.join(",")
        );
        let panel = draw_panel(&basis, &pool, PANEL_SIZE);
        assert_eq!(panel.len(), PANEL_SIZE);
        assert!(!panel.contains(&"m1".to_string()));
        // A seated member the lot did not choose speaks and
        // is refused — and the refusal itself casts the lot,
        // recorded on the case with its basis.
        let unchosen = pool
            .iter()
            .find(|name| !panel.contains(name))
            .expect("someone is unchosen")
            .clone();
        let refused = store.vote(
            case.id,
            &unchosen,
            Verdict::Remove,
            Some(Ground::SpamFraud),
            "A spoken reason",
            110,
        );
        assert!(refused.is_err());
        let drawn = store.case(case.id).unwrap().expect("the case");
        assert_eq!(drawn.panel.as_ref().expect("panel").members, panel);
        assert_eq!(drawn.panel.as_ref().expect("panel").basis, basis);
        // Three of the five remove: the case decides, and the
        // verdict's ledger line names the panel.
        for (step, member) in panel.iter().take(3).enumerate() {
            let outcome = store
                .vote(
                    case.id,
                    member,
                    Verdict::Remove,
                    Some(Ground::SpamFraud),
                    "A spoken reason",
                    120 + step as u64,
                )
                .unwrap();
            if step < 2 {
                assert_eq!(outcome.decided, None);
            } else {
                assert_eq!(outcome.decided, Some(Verdict::Remove));
            }
        }
        let ledger = store.ledger().unwrap();
        let verdict_line = ledger.last().expect("a verdict line");
        assert_eq!(verdict_line.kind, LedgerKind::Verdict);
        assert_eq!(verdict_line.panel.as_ref().expect("panel named"), &panel);
    }

    // ---- Appeals ----

    #[test]
    fn a_case_written_before_business_cases_loads_unchanged() {
        // The photo precedent's law, carried to the directory:
        // a case JSON with no `business` field loads as an
        // ordinary case with no business standing on it
        // (BUSINESS-DIRECTORY.md §5).
        let spoken = r#"{"id":7,"message_id":42,"from":"dame","body":"Words that will be judged.","flagged_by":"knight","status":"open","votes":[],"opened_at_unix":100}"#;
        let case: Case = serde_json::from_str(spoken).expect("legacy case loads");
        assert_eq!(case.kind, CaseKind::Ordinary);
        assert_eq!(case.business, None);
        // And the new kind speaks its own word on the wire.
        let business = BusinessRef {
            biz_id: "biz:US:FL:1".to_string(),
            post_id: "post-1".to_string(),
            comment_no: 3,
        };
        let mut case = case.clone();
        case.kind = CaseKind::BusinessComment;
        case.business = Some(business);
        let written = serde_json::to_value(&case).expect("case writes");
        assert_eq!(written["kind"], "business_comment");
        assert_eq!(written["business"]["comment_no"], 3);
    }

    fn removed_case(store: &TableStore) -> Case {
        store.set_seat("knight", true).unwrap();
        let case = store
            .flag(7, "dame", "Removed words.", "knight", 10)
            .unwrap();
        let outcome = store
            .vote(
                case.id,
                "knight",
                Verdict::Remove,
                Some(Ground::SpamFraud),
                "A spoken reason",
                20,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(Verdict::Remove));
        outcome.case
    }

    #[test]
    fn an_appeal_restores_and_is_a_right_once() {
        let (_dir, store) = store();
        let case = removed_case(&store);
        // Only the author may appeal, and only removed words.
        assert!(store.appeal(case.id, "knight", 30).is_err());
        let appealed = store.appeal(case.id, "dame", 31).unwrap();
        assert_eq!(appealed.appeal.as_ref().expect("appeal").by, "dame");
        assert_eq!(
            appealed.appeal.as_ref().expect("appeal").status,
            AppealStatus::Open
        );
        // At the founding scale the fresh panel degenerates:
        // the original voter is the only other seated member,
        // and the lot cannot spare him — he judges the appeal.
        let outcome = store
            .appeal_vote(
                case.id,
                "knight",
                AppealVerdict::Restore,
                "A spoken reason",
                40,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(AppealVerdict::Restore));
        assert_eq!(outcome.case.status, CaseStatus::Restored);
        assert_eq!(
            outcome.case.appeal.as_ref().expect("appeal").status,
            AppealStatus::Restored
        );
        // The right is spent.
        assert!(store.appeal(case.id, "dame", 50).is_err());
        // The ledger carries the appeal's two lines.
        let kinds: Vec<LedgerKind> = store
            .ledger()
            .unwrap()
            .iter()
            .map(|entry| entry.kind)
            .collect();
        assert_eq!(
            kinds,
            vec![
                LedgerKind::CaseOpened,
                LedgerKind::Verdict,
                LedgerKind::AppealOpened,
                LedgerKind::AppealVerdict,
            ]
        );
        let line = store.ledger().unwrap().pop().expect("appeal line");
        assert_eq!(line.appeal_verdict, Some(AppealVerdict::Restore));
        assert_eq!(line.panel.as_ref().expect("panel named").len(), 1);
    }

    #[test]
    fn an_appeal_upheld_leaves_the_words_removed() {
        let (_dir, store) = store();
        let case = removed_case(&store);
        store.appeal(case.id, "dame", 30).unwrap();
        let outcome = store
            .appeal_vote(
                case.id,
                "knight",
                AppealVerdict::Uphold,
                "A spoken reason",
                40,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(AppealVerdict::Uphold));
        assert_eq!(outcome.case.status, CaseStatus::Removed);
        // No appeal stands on words that were never removed.
        let kept = store.flag(8, "dame", "Kept words.", "knight", 50).unwrap();
        store
            .vote(
                kept.id,
                "knight",
                Verdict::Keep,
                None,
                "A spoken reason",
                51,
            )
            .unwrap();
        assert!(store.appeal(kept.id, "dame", 52).is_err());
    }

    #[test]
    fn at_scale_the_appeal_panel_excludes_the_original_voters() {
        let (_dir, store) = store();
        store.set_seat("author", true).unwrap();
        for i in 1..=9 {
            store.set_seat(&format!("m{i}"), true).unwrap();
        }
        let case = store
            .flag(7, "author", "Judged at scale.", "m1", 100)
            .unwrap();
        // Decide it: the case panel (flagger excluded at this
        // scale) removes with three votes.
        let pool: Vec<String> = (2..=9).map(|i| format!("m{i}")).collect();
        let basis = format!(
            "panel|case:{}|msg:7|opened:100|pool:{}",
            case.id,
            pool.join(",")
        );
        let panel = draw_panel(&basis, &pool, PANEL_SIZE);
        let voters: Vec<String> = panel.iter().take(3).cloned().collect();
        for (step, member) in voters.iter().enumerate() {
            store
                .vote(
                    case.id,
                    member,
                    Verdict::Remove,
                    Some(Ground::SpamFraud),
                    "A spoken reason",
                    110 + step as u64,
                )
                .unwrap();
        }
        assert_eq!(
            store.case(case.id).unwrap().expect("case").status,
            CaseStatus::Removed
        );
        // The appeal's lot: the seated, the author aside (9),
        // narrowed by the flagger and the three original
        // voters — five remain, and they are the panel.
        store.appeal(case.id, "author", 200).unwrap();
        let expected_pool: Vec<String> = pool
            .iter()
            .filter(|name| !voters.contains(name))
            .cloned()
            .collect();
        assert_eq!(expected_pool.len(), 5);
        let appeal_basis = format!(
            "appeal|case:{}|msg:7|opened:100|appeal_opened:200|pool:{}",
            case.id,
            expected_pool.join(",")
        );
        let expected_panel = draw_panel(&appeal_basis, &expected_pool, APPEAL_PANEL_SIZE);
        // An original voter tries first: refused, and the
        // refusal casts the appeal's lot.
        assert!(
            store
                .appeal_vote(
                    case.id,
                    &voters[0],
                    AppealVerdict::Uphold,
                    "A spoken reason",
                    210
                )
                .is_err()
        );
        let drawn = store.case(case.id).unwrap().expect("case");
        let appeal = drawn.appeal.as_ref().expect("appeal");
        assert_eq!(
            appeal.panel.as_ref().expect("panel").members,
            expected_panel
        );
        assert!(
            expected_panel
                .iter()
                .all(|name| !voters.contains(name) && name != "m1")
        );
        // Three restores of five decide the appeal.
        for (step, member) in expected_panel.iter().take(3).enumerate() {
            let outcome = store
                .appeal_vote(
                    case.id,
                    member,
                    AppealVerdict::Restore,
                    "A spoken reason",
                    220 + step as u64,
                )
                .unwrap();
            if step < 2 {
                assert_eq!(outcome.decided, None);
            } else {
                assert_eq!(outcome.decided, Some(AppealVerdict::Restore));
                assert_eq!(outcome.case.status, CaseStatus::Restored);
            }
        }
    }
    /// Seat the lone judge and remove a message of the
    /// subject's, the founding-scale court in one helper.
    fn remove_words(store: &TableStore, message_id: u64, subject: &str, at: u64) -> Case {
        let case = store
            .flag(
                message_id,
                subject,
                "Words that will be judged.",
                "knight",
                at,
            )
            .unwrap();
        let outcome = store
            .vote(
                case.id,
                "knight",
                Verdict::Remove,
                Some(Ground::SpamFraud),
                "A spoken reason",
                at + 1,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(Verdict::Remove));
        outcome.case
    }

    #[test]
    fn conduct_gates_refuse_in_words_until_the_pattern_stands() {
        let (_dir, store) = store();
        store.set_seat("knight", true).unwrap();
        // No removals yet: no warning.
        let refused = store
            .flag_conduct(
                CaseKind::Warning,
                "mabel",
                "A pattern.",
                vec![],
                "knight",
                100,
            )
            .unwrap_err();
        assert!(refused.contains("two decided removals"), "{refused}");
        remove_words(&store, 1, "mabel", 110);
        // One removal is not a pattern.
        assert!(
            store
                .flag_conduct(
                    CaseKind::Warning,
                    "mabel",
                    "A pattern.",
                    vec![],
                    "knight",
                    120
                )
                .is_err()
        );
        remove_words(&store, 2, "mabel", 130);
        // Demotion without a warning refuses too.
        let refused = store
            .flag_conduct(
                CaseKind::Demotion,
                "mabel",
                "The mask.",
                vec![],
                "knight",
                140,
            )
            .unwrap_err();
        assert!(refused.contains("standing warning"), "{refused}");
        // The warning opens, and while it stands open no second
        // conduct case opens on the same subject.
        let warning = store
            .flag_conduct(
                CaseKind::Warning,
                "mabel",
                "A pattern of removals.",
                vec![],
                "knight",
                150,
            )
            .unwrap();
        assert_eq!(warning.kind, CaseKind::Warning);
        assert_eq!(warning.message_id, 0);
        assert_eq!(warning.from, "mabel");
        assert!(
            store
                .flag_conduct(CaseKind::Warning, "mabel", "Again.", vec![], "knight", 151)
                .is_err()
        );
        let outcome = store
            .vote(
                warning.id,
                "knight",
                Verdict::Remove,
                None,
                "A spoken reason",
                160,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(Verdict::Remove));
        // A second warning refuses: one already stands.
        assert!(
            store
                .flag_conduct(CaseKind::Warning, "mabel", "Again.", vec![], "knight", 170)
                .is_err()
        );
        // Demotion before any further removal refuses: warned,
        // but not yet continued.
        let refused = store
            .flag_conduct(
                CaseKind::Demotion,
                "mabel",
                "The mask.",
                vec![warning.id],
                "knight",
                180,
            )
            .unwrap_err();
        assert!(refused.contains("continued"), "{refused}");
        let third = remove_words(&store, 3, "mabel", 190);
        // The citations are enforced: the warning and the
        // post-warning removal must both be named.
        let refused = store
            .flag_conduct(
                CaseKind::Demotion,
                "mabel",
                "The mask.",
                vec![third.id],
                "knight",
                200,
            )
            .unwrap_err();
        assert!(refused.contains("cites its pattern"), "{refused}");
        let demotion = store
            .flag_conduct(
                CaseKind::Demotion,
                "mabel",
                "Warned, and continued.",
                vec![warning.id, third.id],
                "knight",
                210,
            )
            .unwrap();
        assert_eq!(demotion.cited, vec![warning.id, third.id]);
        let outcome = store
            .vote(
                demotion.id,
                "knight",
                Verdict::Remove,
                None,
                "A spoken reason",
                220,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(Verdict::Remove));
        // Demoted: no new warning, no second demotion.
        assert!(
            store
                .flag_conduct(CaseKind::Warning, "mabel", "Again.", vec![], "knight", 230)
                .is_err()
        );
        // The knock is the subject's own, and no one else's.
        assert!(store.knock("knight", "Let me back.", 240).is_err());
        let restoration = store
            .knock("mabel", "I have learned the road.", 240)
            .unwrap();
        assert_eq!(restoration.kind, CaseKind::Restoration);
        assert_eq!(restoration.from, "mabel");
        // Kept: the mask stays, and the next knock waits 33 days.
        let outcome = store
            .vote(
                restoration.id,
                "knight",
                Verdict::Keep,
                None,
                "A spoken reason",
                250,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(Verdict::Keep));
        let refused = store.knock("mabel", "Again, at once.", 260).unwrap_err();
        assert!(refused.contains("33 days"), "{refused}");
        let restoration = store
            .knock(
                "mabel",
                "Again, in season.",
                250 + RESTORATION_REKNOCK_SECONDS,
            )
            .unwrap();
        let outcome = store
            .vote(
                restoration.id,
                "knight",
                Verdict::Remove,
                None,
                "A spoken reason",
                250 + RESTORATION_REKNOCK_SECONDS + 10,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(Verdict::Remove));
        // Lifted: no mask stands, so no knock stands either.
        assert!(store.knock("mabel", "Once more.", 999_999).is_err());
    }

    #[test]
    fn a_demotions_appeal_restores_the_member() {
        let (_dir, store) = store();
        store.set_seat("knight", true).unwrap();
        remove_words(&store, 1, "mabel", 100);
        remove_words(&store, 2, "mabel", 120);
        let warning = store
            .flag_conduct(
                CaseKind::Warning,
                "mabel",
                "A pattern.",
                vec![],
                "knight",
                140,
            )
            .unwrap();
        store
            .vote(
                warning.id,
                "knight",
                Verdict::Remove,
                None,
                "A spoken reason",
                150,
            )
            .unwrap();
        let third = remove_words(&store, 3, "mabel", 160);
        let demotion = store
            .flag_conduct(
                CaseKind::Demotion,
                "mabel",
                "Warned, and continued.",
                vec![warning.id, third.id],
                "knight",
                180,
            )
            .unwrap();
        store
            .vote(
                demotion.id,
                "knight",
                Verdict::Remove,
                None,
                "A spoken reason",
                190,
            )
            .unwrap();
        // The subject appeals her own demotion; a fresh panel
        // restores her, and the case reads Restored.
        let appealed = store.appeal(demotion.id, "mabel", 200).unwrap();
        assert!(appealed.appeal.is_some());
        let outcome = store
            .appeal_vote(
                demotion.id,
                "knight",
                AppealVerdict::Restore,
                "A spoken reason",
                210,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(AppealVerdict::Restore));
        assert_eq!(outcome.case.status, CaseStatus::Restored);
        // Restored, the mask no longer stands in the ledger:
        // a knock finds nothing to lift.
        assert!(store.knock("mabel", "Let me back.", 220).is_err());
    }

    #[test]
    fn an_old_table_file_loads_conduct_free() {
        // A table file written before conduct cases existed:
        // no `kind` on the case reads as ordinary, no `cited`
        // reads as empty.
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("table.json");
        let text = r#"{"next_case_id":2,"next_ledger_seq":1,"seats":[],"cases":[{"id":1,"message_id":7,"from":"dame","body":"Words.","flagged_by":"knight","status":"open","votes":[],"opened_at_unix":10}],"ledger":[]}"#;
        std::fs::write(&path, text).expect("write old file");
        let store = TableStore::load_from_path(path).expect("load old file");
        let cases = store.cases().unwrap();
        assert_eq!(cases[0].kind, CaseKind::Ordinary);
        assert!(cases[0].cited.is_empty());
    }

    // ---- Reasons, grounds, and the new record (MODERATION.md §3–§4) ----

    #[test]
    fn a_remove_vote_names_its_ground_and_the_decision_carries_it() {
        let (_dir, store) = store();
        for member in ["knight", "dame", "muse", "scribe"] {
            store.set_seat(member, true).unwrap();
        }
        let case = store
            .flag(7, "author", "Words under judgment.", "knight", 100)
            .unwrap();
        // A removal without a ground is refused in plain words.
        let refused = store
            .vote(
                case.id,
                "dame",
                Verdict::Remove,
                None,
                "No ground spoken.",
                110,
            )
            .err()
            .expect("refused");
        assert!(refused.contains("names its ground"), "{refused}");
        // And words that stay need no ground: a keep carrying
        // one is refused too.
        assert!(
            store
                .vote(
                    case.id,
                    "knight",
                    Verdict::Keep,
                    Some(Ground::SpamFraud),
                    "A ground on a keep.",
                    111
                )
                .is_err()
        );
        // The minority speaks first, then three removes decide:
        // two for one ground, one for another — the most-spoken
        // ground is the case's.
        store
            .vote(
                case.id,
                "knight",
                Verdict::Keep,
                None,
                "These words are fair.",
                112,
            )
            .unwrap();
        store
            .vote(
                case.id,
                "dame",
                Verdict::Remove,
                Some(Ground::SpamFraud),
                "A fraud pattern.",
                113,
            )
            .unwrap();
        store
            .vote(
                case.id,
                "muse",
                Verdict::Remove,
                Some(Ground::SpamFraud),
                "Agreed: a fraud.",
                114,
            )
            .unwrap();
        let outcome = store
            .vote(
                case.id,
                "scribe",
                Verdict::Remove,
                Some(Ground::TargetedHarassment),
                "It reads as a fraud to me.",
                115,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(Verdict::Remove));
        assert_eq!(outcome.case.decided_ground, Some(Ground::SpamFraud));
        let line = store
            .ledger()
            .unwrap()
            .into_iter()
            .find(|entry| entry.kind == LedgerKind::Verdict)
            .expect("a verdict line");
        assert_eq!(line.ground, Some(Ground::SpamFraud));
        assert_eq!(line.reason.as_deref(), Some("It reads as a fraud to me."));
        assert_eq!(line.sanction.as_deref(), Some("removal"));
        let minority = line.minority_notes.expect("the minority is kept");
        assert_eq!(minority.len(), 1);
        assert_eq!(minority[0].member, "knight");
        assert_eq!(minority[0].reason, "These words are fair.");
    }

    #[test]
    fn a_keep_verdicts_line_carries_its_reason_and_no_ground_or_sanction() {
        let (_dir, store) = store();
        store.set_seat("knight", true).unwrap();
        let case = store
            .flag(3, "dame", "Judged words.", "knight", 10)
            .unwrap();
        let outcome = store
            .vote(
                case.id,
                "knight",
                Verdict::Keep,
                None,
                "Nothing here breaks the law of the Table.",
                20,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(Verdict::Keep));
        assert_eq!(outcome.case.decided_ground, None);
        let line = store
            .ledger()
            .unwrap()
            .into_iter()
            .find(|entry| entry.kind == LedgerKind::Verdict)
            .expect("a verdict line");
        assert_eq!(
            line.reason.as_deref(),
            Some("Nothing here breaks the law of the Table.")
        );
        assert_eq!(line.ground, None);
        assert_eq!(line.sanction, None);
    }

    #[test]
    fn a_hunt_removes_line_hides_its_reason_and_the_vote_keeps_it() {
        let (_dir, store) = store();
        store.set_seat("knight", true).unwrap();
        let outcome = store
            .hunt_flag(
                7,
                "dame",
                "Sealed words.",
                "knight",
                HuntCategory::ClearlyIllegal,
                true,
                10,
            )
            .unwrap();
        // No ground is spoken: the Hunt's is forced.
        let review = store
            .vote(
                outcome.case.id,
                "knight",
                Verdict::Remove,
                None,
                "Sealed, and unlawful on its face.",
                20,
            )
            .unwrap();
        assert_eq!(review.decided, Some(Verdict::Remove));
        assert_eq!(review.case.decided_ground, Some(Ground::Illegality));
        assert_eq!(review.case.votes[0].ground, Some(Ground::Illegality));
        assert_eq!(
            review.case.votes[0].reason,
            "Sealed, and unlawful on its face."
        );
        // Another ground on a Hunt removal is refused.
        let second = store
            .hunt_flag(
                8,
                "dame",
                "More sealed words.",
                "knight",
                HuntCategory::ChildSafety,
                true,
                30,
            )
            .unwrap();
        assert!(
            store
                .vote(
                    second.case.id,
                    "knight",
                    Verdict::Remove,
                    Some(Ground::SpamFraud),
                    "Wrong lane.",
                    31
                )
                .is_err()
        );
        let line = store
            .ledger()
            .unwrap()
            .into_iter()
            .find(|entry| entry.kind == LedgerKind::Verdict && entry.case_id == outcome.case.id)
            .expect("a verdict line");
        assert_eq!(line.ground, Some(Ground::Illegality));
        assert_eq!(line.sanction.as_deref(), Some("ban"));
        assert_eq!(line.reason, None);
    }

    #[test]
    fn a_conduct_vote_with_a_ground_is_refused() {
        let (_dir, store) = store();
        store.set_seat("knight", true).unwrap();
        remove_words(&store, 1, "mabel", 100);
        remove_words(&store, 2, "mabel", 120);
        let warning = store
            .flag_conduct(
                CaseKind::Warning,
                "mabel",
                "A pattern.",
                vec![],
                "knight",
                140,
            )
            .unwrap();
        let refused = store
            .vote(
                warning.id,
                "knight",
                Verdict::Remove,
                Some(Ground::SpamFraud),
                "A ground, wrongly.",
                150,
            )
            .err()
            .expect("refused");
        assert!(refused.contains("citations"), "{refused}");
    }

    #[test]
    fn verdicts_without_reasons_are_refused() {
        let (_dir, store) = store();
        store.set_seat("knight", true).unwrap();
        let case = store.flag(9, "dame", "Words.", "knight", 10).unwrap();
        let refused = store
            .vote(case.id, "knight", Verdict::Keep, None, "   ", 11)
            .err()
            .expect("refused");
        assert!(refused.contains("written reason"), "{refused}");
        // The appeal's court asks the same.
        let case = removed_case(&store);
        store.appeal(case.id, "dame", 30).unwrap();
        let refused = store
            .appeal_vote(case.id, "knight", AppealVerdict::Restore, "", 31)
            .err()
            .expect("refused");
        assert!(refused.contains("written reason"), "{refused}");
    }

    #[test]
    fn an_appeals_line_carries_the_deciding_reason_and_the_minority() {
        let (_dir, store) = store();
        for member in ["knight", "muse", "scribe"] {
            store.set_seat(member, true).unwrap();
        }
        let case = store
            .flag(7, "dame", "Removed words.", "knight", 10)
            .unwrap();
        store
            .vote(
                case.id,
                "knight",
                Verdict::Remove,
                Some(Ground::SpamFraud),
                "A fraud.",
                11,
            )
            .unwrap();
        let decided = store
            .vote(
                case.id,
                "muse",
                Verdict::Remove,
                Some(Ground::SpamFraud),
                "A fraud, agreed.",
                12,
            )
            .unwrap();
        assert_eq!(decided.decided, Some(Verdict::Remove));
        store.appeal(case.id, "dame", 20).unwrap();
        store
            .appeal_vote(
                case.id,
                "muse",
                AppealVerdict::Uphold,
                "Stand by the removal.",
                21,
            )
            .unwrap();
        store
            .appeal_vote(
                case.id,
                "scribe",
                AppealVerdict::Restore,
                "Return them.",
                22,
            )
            .unwrap();
        let outcome = store
            .appeal_vote(
                case.id,
                "knight",
                AppealVerdict::Restore,
                "Return them, and gladly.",
                23,
            )
            .unwrap();
        assert_eq!(outcome.decided, Some(AppealVerdict::Restore));
        let line = store
            .ledger()
            .unwrap()
            .into_iter()
            .find(|entry| entry.kind == LedgerKind::AppealVerdict)
            .expect("an appeal line");
        assert_eq!(line.reason.as_deref(), Some("Return them, and gladly."));
        assert_eq!(line.ground, None);
        assert_eq!(line.sanction, None);
        let minority = line.minority_notes.expect("the minority is kept");
        assert_eq!(minority.len(), 1);
        assert_eq!(minority[0].member, "muse");
        assert_eq!(minority[0].reason, "Stand by the removal.");
    }

    #[test]
    fn a_duty_quarantine_seals_the_evidence_and_the_checklist_needs_two_hands() {
        let (_dir, store) = store();
        let outcome = store
            .hunt_flag(
                7,
                "dame",
                "Sealed words.",
                "knight",
                HuntCategory::ChildSafety,
                true,
                100,
            )
            .unwrap();
        assert_eq!(outcome.case.quarantined_at_unix, Some(100));
        let record = store
            .evidence_for(outcome.case.id)
            .unwrap()
            .expect("the evidence stands sealed");
        assert_eq!(record.preserved_at_unix, 100);
        assert_eq!(record.preserved_by, "knight");
        assert_eq!(record.access_log.len(), 1);
        assert_eq!(record.access_log[0].member, "knight");
        assert_eq!(record.access_log[0].what, "preserved");
        // The checklist: preservation and freeze confirmed;
        // the preserver may not verify his own act.
        store
            .hunt_checklist(
                outcome.case.id,
                "knight",
                HuntChecklistStep::Preservation,
                110,
            )
            .unwrap();
        store
            .hunt_checklist(outcome.case.id, "knight", HuntChecklistStep::Freeze, 111)
            .unwrap();
        let refused = store
            .hunt_checklist(outcome.case.id, "knight", HuntChecklistStep::Verify, 112)
            .unwrap_err();
        assert!(refused.contains("does not verify its own act"), "{refused}");
        let record = store
            .hunt_checklist(outcome.case.id, "dame", HuntChecklistStep::Verify, 113)
            .unwrap();
        assert_eq!(
            record.checklist.preservation_confirmed_by.as_deref(),
            Some("knight")
        );
        assert_eq!(
            record.checklist.freeze_confirmed_by.as_deref(),
            Some("knight")
        );
        assert_eq!(record.checklist.verified_by.as_deref(), Some("dame"));
        // No record stands on a case that was never sealed.
        assert!(
            store
                .hunt_checklist(99, "dame", HuntChecklistStep::Verify, 114)
                .is_err()
        );
        assert!(store.evidence_for(99).unwrap().is_none());
        // Every reading through the logged door writes a line.
        let read = store
            .hunt_evidence(outcome.case.id, "dame", "review", 120)
            .unwrap()
            .expect("the record");
        assert_eq!(read.access_log.len(), 2);
        assert_eq!(read.access_log[1].what, "review");
        store
            .hunt_evidence(outcome.case.id, "knight", "review", 121)
            .unwrap();
        let record = store
            .evidence_for(outcome.case.id)
            .unwrap()
            .expect("the record");
        assert_eq!(record.access_log.len(), 3);
        // The step names parse as the faces speak them.
        assert_eq!(
            HuntChecklistStep::parse("preservation"),
            Some(HuntChecklistStep::Preservation)
        );
        assert_eq!(
            HuntChecklistStep::parse("freeze"),
            Some(HuntChecklistStep::Freeze)
        );
        assert_eq!(
            HuntChecklistStep::parse("verify"),
            Some(HuntChecklistStep::Verify)
        );
        assert_eq!(HuntChecklistStep::parse("other"), None);
    }

    #[test]
    fn statements_are_spoken_by_the_sides_and_replaced_by_respeaking() {
        let (_dir, store) = store();
        store.set_seat("knight", true).unwrap();
        let case = store
            .flag(7, "dame", "Judged words.", "knight", 10)
            .unwrap();
        let spoken = store
            .add_statement(case.id, "dame", "I spoke in anger.", 11)
            .unwrap();
        assert_eq!(spoken.statements.len(), 1);
        store
            .add_statement(case.id, "knight", "The words broke the peace.", 12)
            .unwrap();
        // A third member is no side of this case.
        let refused = store
            .add_statement(case.id, "muse", "I only watched.", 13)
            .unwrap_err();
        assert!(refused.contains("a side of the case"), "{refused}");
        // Re-speaking replaces: still two statements, new words.
        let spoken = store
            .add_statement(case.id, "dame", "I spoke in anger, and I am sorry.", 14)
            .unwrap();
        assert_eq!(spoken.statements.len(), 2);
        assert_eq!(
            spoken.statements[0].words,
            "I spoke in anger, and I am sorry."
        );
        assert_eq!(spoken.statements[0].at_unix, 14);
        // Silence and a flood are both refused.
        assert!(store.add_statement(case.id, "dame", "  ", 15).is_err());
        assert!(
            store
                .add_statement(case.id, "dame", &"x".repeat(2001), 15)
                .is_err()
        );
        // Decided, the record stands as it was spoken.
        store
            .vote(
                case.id,
                "knight",
                Verdict::Keep,
                None,
                "The words stand.",
                20,
            )
            .unwrap();
        let refused = store
            .add_statement(case.id, "dame", "One more word.", 21)
            .unwrap_err();
        assert!(refused.contains("stands as it was spoken"), "{refused}");
    }

    #[test]
    fn collapse_lines_carry_the_counts_and_the_net() {
        let (_dir, store) = store();
        store.apply_mark("knight", 7, Mark::Sink, 10).unwrap();
        let line = store.ledger().unwrap().pop().expect("a collapse line");
        assert_eq!(line.kind, LedgerKind::Collapsed);
        assert_eq!(line.mark_counts.expect("counts").sink, 1);
        assert_eq!(line.net_sink, Some(1));
        store.apply_mark("dame", 7, Mark::Witness, 11).unwrap();
        let line = store.ledger().unwrap().pop().expect("an uncollapse line");
        assert_eq!(line.kind, LedgerKind::Uncollapsed);
        assert_eq!(line.mark_counts.expect("counts").witness, 1);
        assert_eq!(line.net_sink, Some(0));
    }

    #[test]
    fn an_old_table_file_loads_without_the_new_fields() {
        // A table file written before reasons, grounds,
        // statements, and the sealed evidence existed: every
        // new field is serde-default, so the file loads and
        // reads as absence.
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("table.json");
        let text = r#"{"next_case_id":2,"next_ledger_seq":2,"seats":["knight"],"cases":[{"id":1,"message_id":7,"from":"dame","body":"Words.","flagged_by":"knight","status":"removed","votes":[{"member":"knight","verdict":"remove","at_unix":20}],"opened_at_unix":10,"decided_at_unix":20}],"ledger":[{"seq":1,"kind":"verdict","case_id":1,"actor":"knight","at_unix":20,"verdict":"remove"}]}"#;
        std::fs::write(&path, text).expect("write old file");
        let store = TableStore::load_from_path(path).expect("load old file");
        let cases = store.cases().unwrap();
        assert_eq!(cases[0].decided_ground, None);
        assert!(cases[0].statements.is_empty());
        assert_eq!(cases[0].quarantined_at_unix, None);
        assert_eq!(cases[0].votes[0].reason, "");
        assert_eq!(cases[0].votes[0].ground, None);
        let ledger = store.ledger().unwrap();
        assert_eq!(ledger[0].ground, None);
        assert_eq!(ledger[0].reason, None);
        assert_eq!(ledger[0].sanction, None);
        assert!(store.evidence_for(1).unwrap().is_none());
    }

    #[test]
    fn the_grounds_are_the_five_in_the_law() {
        for (ground, name) in [
            (Ground::Illegality, "illegality"),
            (Ground::TargetedHarassment, "targeted_harassment"),
            (Ground::SpamFraud, "spam_fraud"),
            (Ground::KidsSpace, "kids_space"),
            (Ground::GateViolation, "gate_violation"),
        ] {
            assert_eq!(ground.as_str(), name);
            assert_eq!(Ground::parse(name), Some(ground));
        }
        assert_eq!(Ground::parse("rudeness"), None);
        assert_eq!(HUNT_REVIEW_SECONDS, 86_400);
        assert_eq!(VERDICT_SECONDS, 7 * 86_400);
        assert_eq!(APPEAL_SECONDS, 14 * 86_400);
        assert_eq!(HUNT_REPORT_PROCEDURE, "counsel_pending");
        assert!(HUNT_REPORT_NOTE.contains("quarantine at once"));
    }
    // ---- The Centre (run #10, lane B) ----

    #[test]
    fn a_panel_may_cast_lawful_but_flagged_words_to_the_dark_side() {
        let (_dir, store) = store();
        store.set_seat("ana", true).expect("seat ana");
        store.set_seat("bob", true).expect("seat bob");
        let case = store
            .flag(7, "cyd", "lawful but far too much", "ana", 100)
            .expect("flag");
        // Two seated, the author aside: both voices are the
        // panel, and both must speak to cast.
        let first = store
            .vote(
                case.id,
                "ana",
                Verdict::Cast,
                None,
                "lawful, but not for the open rooms",
                110,
            )
            .expect("first cast vote");
        assert_eq!(first.decided, None);
        let second = store
            .vote(
                case.id,
                "bob",
                Verdict::Cast,
                None,
                "agreed — behind the gate",
                120,
            )
            .expect("second cast vote");
        assert_eq!(second.decided, Some(Verdict::Cast));
        assert_eq!(second.case.status, CaseStatus::Cast);
        assert!(!second.case.weighed_and_cleared);
        // The verdict stands in the public ledger.
        let ledger = store.ledger().expect("ledger");
        let line = ledger
            .iter()
            .find(|entry| entry.kind == LedgerKind::Verdict && entry.case_id == case.id)
            .expect("the verdict line");
        assert_eq!(line.verdict, Some(Verdict::Cast));
    }

    #[test]
    fn a_keep_verdict_stamps_the_case_weighed_and_cleared() {
        let (_dir, store) = store();
        store.set_seat("ana", true).expect("seat ana");
        store.set_seat("bob", true).expect("seat bob");
        let case = store
            .flag(7, "cyd", "plain words", "ana", 100)
            .expect("flag");
        store
            .vote(
                case.id,
                "ana",
                Verdict::Keep,
                None,
                "nothing wrong here",
                110,
            )
            .expect("keep one");
        let decided = store
            .vote(case.id, "bob", Verdict::Keep, None, "agreed", 120)
            .expect("keep two");
        assert_eq!(decided.decided, Some(Verdict::Keep));
        assert_eq!(decided.case.status, CaseStatus::Kept);
        assert!(
            decided.case.weighed_and_cleared,
            "the Centre's stamp stands"
        );
    }

    #[test]
    fn cast_names_no_ground_and_the_hunt_never_casts() {
        let (_dir, store) = store();
        store.set_seat("ana", true).expect("seat ana");
        let case = store.flag(7, "cyd", "words", "ana", 100).expect("flag");
        let error = store
            .vote(
                case.id,
                "ana",
                Verdict::Cast,
                Some(Ground::GateViolation),
                "with a ground",
                110,
            )
            .map(|outcome| outcome.decided)
            .expect_err("a cast with a ground is refused");
        assert!(error.contains("name no ground"), "{error}");
        // A Hunt case refuses a cast outright.
        let hunt = store
            .hunt_flag(
                9,
                "cyd",
                "sealed words",
                "ana",
                HuntCategory::ClearlyIllegal,
                false,
                200,
            )
            .expect("hunt flag");
        let error = store
            .vote(
                hunt.case.id,
                "ana",
                Verdict::Cast,
                None,
                "cast it away",
                210,
            )
            .map(|outcome| outcome.decided)
            .expect_err("the Hunt never casts");
        assert!(error.contains("never casts"), "{error}");
    }

    #[test]
    fn held_ivy_content_opens_one_case_and_no_more() {
        let (_dir, store) = store();
        let ivy = IvyRef {
            video_id: "clip-1".to_string(),
            comment_id: None,
        };
        let case = store
            .flag_ivy(ivy.clone(), "cyd", "a held clip's title", 100)
            .expect("intake");
        assert_eq!(case.kind, CaseKind::Ivy);
        assert_eq!(case.flagged_by, crate::messages::TABLE_SENDER);
        let again = store
            .flag_ivy(ivy, "cyd", "a held clip's title", 200)
            .expect("intake again");
        assert_eq!(again.id, case.id, "the same held words open no second case");
        assert_eq!(store.cases().expect("cases").len(), 1);
    }

    #[test]
    fn scrub_words_keeps_the_hash_and_gives_up_the_words() {
        let (_dir, store) = store();
        let case = store
            .flag(7, "cyd", "words the law forbids", "ana", 100)
            .expect("flag");
        let scrubbed = store.scrub_words(case.id).expect("scrub");
        assert!(scrubbed.body.is_empty());
        assert_eq!(
            scrubbed.content_hash.as_deref(),
            Some(content_hash("words the law forbids").as_str()),
            "the fact of the thing survives the thing"
        );
    }
}
