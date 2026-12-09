//! Seeds — the last step of the door (see
//! `goals/.../files/SEEDING.md` for the full design).
//!
//! Every invite plants exactly three seeds from inviter to invitee, one
//! per gift (Time, Talent, Treasure). A seed is the inviter's gift
//! declared (a short post) plus one question. The invitee sits in the
//! antechamber — entry state `Seeded` — until all three are answered;
//! the third answer founds three public Plaza boards named for the
//! gifts, the seed as each board's first post and the answer as its
//! second, and the member's entry state becomes `Entered`.
//!
//! Deliberately narrow, same posture as `plaza.rs`: data model and file
//! persistence only. Who may plant and who may answer is enforced here
//! as store rules (one open set per invitee, invitee-only answers,
//! answer-once); *proof* of who is asking waits on the accounts session
//! layer — the routes take member names from the request until then
//! (documented in `routes/seeds.rs`).

use crate::{crypto::DeviceKeys, error::AppResult, plaza::PlazaStore};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const SEEDS_PROTOCOL_VERSION: u8 = 1;

const MAX_NAME_BYTES: usize = 128;
const MAX_DECLARATION_BYTES: usize = 4 * 1024;
const MAX_QUESTION_BYTES: usize = 1024;
/// Answers become Plaza posts, so they inherit the Plaza post limit.
const MAX_TEXT_ANSWER_BYTES: usize = 16 * 1024;
const MAX_MEDIA_REF_BYTES: usize = 1024;

/// The charter line carried in every seed-founded board's rules.
pub const BOARD_RULES: &str =
    "Founded by a seed. The seed was a gift; the answer was a gift. Build here.";

/// One of the three gifts. Every seed set holds exactly one seed per
/// gift, in this order.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Gift {
    Time,
    Talent,
    Treasure,
}

impl Gift {
    pub fn all() -> [Gift; 3] {
        [Gift::Time, Gift::Talent, Gift::Treasure]
    }

    /// The board name and one-word label.
    pub fn label(&self) -> &'static str {
        match self {
            Gift::Time => "TIME",
            Gift::Talent => "TALENT",
            Gift::Treasure => "TREASURE",
        }
    }

    /// The gift's word in the made tongue (Selwa), per the canon:
    /// Shí / Tálanton / Kaspu.
    pub fn tongue_word(&self) -> &'static str {
        match self {
            Gift::Time => "Shí",
            Gift::Talent => "Tálanton",
            Gift::Treasure => "Kaspu",
        }
    }

    pub fn numeral(&self) -> &'static str {
        match self {
            Gift::Time => "I",
            Gift::Talent => "II",
            Gift::Treasure => "III",
        }
    }
}

/// How an answer was given. Text works end to end today; audio and
/// video are carried in the model from the start so the Talk build
/// only has to fill in capture, not reshape data.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AnswerKind {
    Text,
    Audio,
    Video,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SeedAnswer {
    pub kind: AnswerKind,
    /// The answer text, or a media reference for audio/video answers.
    pub body: String,
    pub answered_at_unix: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Seed {
    pub seed_id: String,
    pub gift: Gift,
    /// The inviter's gift, declared.
    pub declaration: String,
    /// The inviter's one question to the invitee.
    pub question: String,
    pub answer: Option<SeedAnswer>,
}

/// A board founded by a completed seed: the gift and its Plaza topic.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SeedBoard {
    pub gift: Gift,
    pub topic_id: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SeedSet {
    pub protocol_version: u8,
    pub set_id: String,
    pub inviter: String,
    pub invitee: String,
    pub planted_at_unix: u64,
    pub seeds: Vec<Seed>,
    /// Filled as completion founds each board; complete exactly when
    /// `entered_at_unix` is set.
    #[serde(default)]
    pub boards: Vec<SeedBoard>,
    pub entered_at_unix: Option<u64>,
    /// The member's placement, written at the same moment
    /// `entered_at_unix` is set (see the placement section below).
    /// Sets completed before placement existed load unplaced —
    /// placement happens at entry, never retroactively.
    #[serde(default)]
    pub placement: Option<Placement>,
}

impl SeedSet {
    pub fn answered_count(&self) -> usize {
        self.seeds
            .iter()
            .filter(|seed| seed.answer.is_some())
            .count()
    }

    pub fn is_entered(&self) -> bool {
        self.entered_at_unix.is_some()
    }
}

/// What a member's door looks like from the seeds store. Derived from
/// their seed sets, never stored as a flag that can drift.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryState {
    /// No seed set: no gate (the founder, or not yet invited).
    Unseeded,
    /// An open set waits: the member is in the antechamber.
    Seeded,
    /// All three answered; the boards exist; the world is open.
    Entered,
}

/// One seed as offered at planting time (no id, no answer yet).
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct SeedDraft {
    pub gift: Gift,
    pub declaration: String,
    pub question: String,
}

/// The result of an answer attempt: the set as it now stands and the
/// member's entry state after it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AnswerOutcome {
    pub set: SeedSet,
    pub state: EntryState,
}

#[derive(Serialize, Deserialize, Default)]
struct SeedFile {
    items: Vec<SeedSet>,
}

/// File-backed store for seed sets. Mirrors `PlazaStore`'s persistence
/// pattern (one JSON file, `Mutex`-guarded in-memory copy, 0600).
pub struct SeedStore {
    path: PathBuf,
    sets: Mutex<Vec<SeedSet>>,
}

pub fn load_seeds_store(base_dir: Option<&Path>) -> AppResult<SeedStore> {
    let path = crate::paths::state_dir(base_dir)?.join("seeds.json");
    SeedStore::load_from_path(path)
}

impl SeedStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let sets = load_json::<SeedFile>(&path)?.items;
        Ok(Self {
            path,
            sets: Mutex::new(sets),
        })
    }

    fn save(&self, sets: &[SeedSet]) -> AppResult<()> {
        save_json(
            &self.path,
            &SeedFile {
                items: sets.to_vec(),
            },
        )
    }

    /// Plant a full set of three seeds from `inviter` to `invitee`.
    /// Exactly one seed per gift, or the planting is rejected whole.
    /// One invitation, one planting: an invitee who already holds an
    /// open set, or who has already entered, cannot be planted for
    /// again.
    pub fn plant(
        &self,
        inviter: &str,
        invitee: &str,
        drafts: Vec<SeedDraft>,
        planted_at_unix: u64,
    ) -> AppResult<SeedSet> {
        require_name(inviter, "Inviter")?;
        require_name(invitee, "Invitee")?;
        if inviter == invitee {
            return Err("The inviter and the invitee are the same member".to_string());
        }
        if drafts.len() != 3 {
            return Err(format!(
                "A planting is exactly three seeds, one per gift; got {}",
                drafts.len()
            ));
        }
        let mut by_gift: BTreeMap<Gift, SeedDraft> = BTreeMap::new();
        for draft in drafts {
            require_text(&draft.declaration, "Declaration", MAX_DECLARATION_BYTES)?;
            require_text(&draft.question, "Question", MAX_QUESTION_BYTES)?;
            if by_gift.insert(draft.gift, draft).is_some() {
                return Err("A planting holds one seed per gift, no more".to_string());
            }
        }

        let mut sets = self
            .sets
            .lock()
            .map_err(|_| "Seeds lock failed".to_string())?;
        if let Some(existing) = sets.iter().find(|set| set.invitee == invitee) {
            if existing.is_entered() {
                return Err(format!(
                    "{invitee} has already entered; the door is behind them"
                ));
            }
            return Err(format!(
                "{invitee} already holds an open set of seeds; one invitation, one planting"
            ));
        }

        let set = SeedSet {
            protocol_version: SEEDS_PROTOCOL_VERSION,
            set_id: Uuid::new_v4().to_string(),
            inviter: inviter.to_string(),
            invitee: invitee.to_string(),
            planted_at_unix,
            seeds: Gift::all()
                .into_iter()
                .map(|gift| {
                    let draft = by_gift.remove(&gift).expect("one draft per gift, checked");
                    Seed {
                        seed_id: Uuid::new_v4().to_string(),
                        gift,
                        declaration: draft.declaration,
                        question: draft.question,
                        answer: None,
                    }
                })
                .collect(),
            boards: Vec::new(),
            entered_at_unix: None,
            placement: None,
        };
        sets.push(set.clone());
        self.save(&sets)?;
        Ok(set)
    }

    /// The member's open (planted, not yet entered) set, if any.
    pub fn pending_for(&self, member: &str) -> AppResult<Option<SeedSet>> {
        let sets = self
            .sets
            .lock()
            .map_err(|_| "Seeds lock failed".to_string())?;
        Ok(sets
            .iter()
            .find(|set| set.invitee == member && !set.is_entered())
            .cloned())
    }

    /// The member's completed set, if any.
    pub fn completed_for(&self, member: &str) -> AppResult<Option<SeedSet>> {
        let sets = self
            .sets
            .lock()
            .map_err(|_| "Seeds lock failed".to_string())?;
        Ok(sets
            .iter()
            .find(|set| set.invitee == member && set.is_entered())
            .cloned())
    }

    /// Every completed set, in planting order — the seed boards'
    /// index. A board exists exactly when a set has entered, so the
    /// founded boards of the whole kingdom are read from here.
    pub fn all_completed(&self) -> AppResult<Vec<SeedSet>> {
        let sets = self
            .sets
            .lock()
            .map_err(|_| "Seeds lock failed".to_string())?;
        Ok(sets
            .iter()
            .filter(|set| set.is_entered())
            .cloned()
            .collect())
    }

    /// Mirror a member's declared places (COMMONS-WORLD.md
    /// §4.1) onto their placement record, in the placement's
    /// own shape: the declare road calls this after the tree's
    /// own record is written, so the door's record and the
    /// tree's record agree. A member who holds no completed set
    /// (the founders, who were never seeded) has no placement
    /// to mirror onto \u2014 that is not an error, and the
    /// tree's record stands alone for them. Returns whether a
    /// placement was updated.
    pub fn record_declared_places(
        &self,
        member: &str,
        home: &str,
        roots: &[String],
        road: &[String],
    ) -> AppResult<bool> {
        let mut sets = self
            .sets
            .lock()
            .map_err(|_| "Seeds lock failed".to_string())?;
        let Some(set) = sets
            .iter_mut()
            .find(|set| set.invitee == member && set.is_entered())
        else {
            return Ok(false);
        };
        let placement = set.placement.get_or_insert_with(|| Placement {
            member: member.to_string(),
            leaning: Vec::new(),
            first_spaces: Vec::new(),
            centre_shade: "gold".to_string(),
            sentence: String::new(),
            placed_at_unix: 0,
            home_place: None,
            roots_places: Vec::new(),
            road_places: Vec::new(),
        });
        placement.home_place = Some(home.to_string());
        placement.roots_places = roots.to_vec();
        placement.road_places = road.to_vec();
        let snapshot = sets.clone();
        self.save(&snapshot)?;
        Ok(true)
    }

    /// Derive the member's entry state from their seed sets.
    pub fn entry_state(&self, member: &str) -> AppResult<EntryState> {
        if self.completed_for(member)?.is_some() {
            return Ok(EntryState::Entered);
        }
        if self.pending_for(member)?.is_some() {
            return Ok(EntryState::Seeded);
        }
        Ok(EntryState::Unseeded)
    }

    /// Record `member`'s answer to one seed in their open set. When the
    /// answer completes the set, the three boards are founded in the
    /// Plaza first and only then is the set marked entered — if board
    /// founding fails, the boards founded so far are kept on the set
    /// and calling `answer` again (any seed of the set) resumes the
    /// founding where it stopped.
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn answer(
        &self,
        member: &str,
        seed_id: &str,
        kind: AnswerKind,
        body: &str,
        answered_at_unix: u64,
        tongue: Option<&str>,
        plaza: &PlazaStore,
        keys: &DeviceKeys,
    ) -> AppResult<AnswerOutcome> {
        self.answer_inner(
            member,
            seed_id,
            kind,
            body,
            answered_at_unix,
            tongue,
            plaza,
            keys,
            false,
        )
    }

    /// The family version's answer road (KIDS-MODE.md §1.1):
    /// a kid's three answers stay inside the family version —
    /// they found NO public Plaza boards, ever. The set still
    /// completes and the member still enters; the boards list
    /// simply stands empty, because a family-only board is not
    /// a Plaza surface and none is founded in the child's name.
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn answer_family(
        &self,
        member: &str,
        seed_id: &str,
        kind: AnswerKind,
        body: &str,
        answered_at_unix: u64,
        tongue: Option<&str>,
        plaza: &PlazaStore,
        keys: &DeviceKeys,
    ) -> AppResult<AnswerOutcome> {
        self.answer_inner(
            member,
            seed_id,
            kind,
            body,
            answered_at_unix,
            tongue,
            plaza,
            keys,
            true,
        )
    }

    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    fn answer_inner(
        &self,
        member: &str,
        seed_id: &str,
        kind: AnswerKind,
        body: &str,
        answered_at_unix: u64,
        tongue: Option<&str>,
        plaza: &PlazaStore,
        keys: &DeviceKeys,
        family_only: bool,
    ) -> AppResult<AnswerOutcome> {
        match kind {
            AnswerKind::Text => require_text(body, "Answer", MAX_TEXT_ANSWER_BYTES)?,
            AnswerKind::Audio | AnswerKind::Video => {
                require_text(body, "Answer media reference", MAX_MEDIA_REF_BYTES)?
            }
        }

        // Record the answer (or find the set already fully answered and
        // awaiting its boards — the resume path).
        let working = {
            let mut sets = self
                .sets
                .lock()
                .map_err(|_| "Seeds lock failed".to_string())?;
            let index = sets
                .iter()
                .position(|set| set.invitee == member && !set.is_entered())
                .ok_or_else(|| format!("No open set of seeds waits for {member}"))?;
            let set = &mut sets[index];
            let seed_index = set
                .seeds
                .iter()
                .position(|seed| seed.seed_id == seed_id)
                .ok_or_else(|| "That seed is not part of the waiting set".to_string())?;
            if set.seeds[seed_index].answer.is_none() {
                set.seeds[seed_index].answer = Some(SeedAnswer {
                    kind,
                    body: body.to_string(),
                    answered_at_unix,
                });
                self.save(&sets)?;
            } else if set.answered_count() < 3 {
                return Err("That seed already holds its answer".to_string());
            }
            sets[index].clone()
        };

        if working.answered_count() < 3 {
            return Ok(AnswerOutcome {
                set: working,
                state: EntryState::Seeded,
            });
        }

        // All three answered: found the boards that do not exist yet.
        // A family set founds none of them (see `answer_family`):
        // the boards list stands empty and the set still enters.
        let mut boards = working.boards.clone();
        for seed in if family_only {
            &[][..]
        } else {
            &working.seeds[..]
        } {
            if boards.iter().any(|board| board.gift == seed.gift) {
                continue;
            }
            found_board(&working, seed, plaza, keys, answered_at_unix).and_then(|topic_id| {
                boards.push(SeedBoard {
                    gift: seed.gift,
                    topic_id,
                });
                // Persist each founded board at once, so a failure
                // further down the gifts resumes instead of
                // re-founding.
                self.record_boards(&working.set_id, &boards)
            })?;
        }

        let mut sets = self
            .sets
            .lock()
            .map_err(|_| "Seeds lock failed".to_string())?;
        let set = sets
            .iter_mut()
            .find(|set| set.set_id == working.set_id)
            .ok_or_else(|| "The waiting set vanished".to_string())?;
        set.boards = boards;
        set.entered_at_unix = Some(answered_at_unix);
        if set.placement.is_none() {
            let placement = compute_placement(set, tongue, answered_at_unix);
            set.placement = Some(placement);
        }
        let entered = set.clone();
        self.save(&sets)?;
        Ok(AnswerOutcome {
            set: entered,
            state: EntryState::Entered,
        })
    }

    fn record_boards(&self, set_id: &str, boards: &[SeedBoard]) -> AppResult<()> {
        let mut sets = self
            .sets
            .lock()
            .map_err(|_| "Seeds lock failed".to_string())?;
        if let Some(set) = sets.iter_mut().find(|set| set.set_id == set_id) {
            set.boards = boards.to_vec();
        }
        self.save(&sets)
    }
}

/// Found one gift's board in the Plaza: a topic named for the gift,
/// the seed as its first post, the answer as its second. The founding
/// pair keeps the bare gift names; if a name is already held, the
/// board is named for the gift and the invitee.
fn found_board(
    set: &SeedSet,
    seed: &Seed,
    plaza: &PlazaStore,
    keys: &DeviceKeys,
    now: u64,
) -> AppResult<String> {
    let taken: Vec<String> = plaza
        .list_topics()?
        .into_iter()
        .map(|topic| topic.name)
        .collect();
    let label = seed.gift.label();
    let name = if !taken.iter().any(|name| name == label) {
        label.to_string()
    } else {
        let marked = format!("{label} · {}", set.invitee);
        if !taken.iter().any(|name| name == &marked) {
            marked
        } else {
            format!("{marked} · {}", &set.set_id[..8])
        }
    };

    let topic = plaza.create_topic(name, &set.inviter, BOARD_RULES.to_string(), now, keys)?;
    let seed_body = format!("{}\n\n{}", seed.declaration, seed.question);
    plaza.create_post(topic.topic_id.clone(), &set.inviter, seed_body, now, keys)?;
    let answer = seed
        .answer
        .as_ref()
        .ok_or_else(|| "The seed holds no answer to found a board with".to_string())?;
    plaza.create_post(
        topic.topic_id.clone(),
        &set.invitee,
        answer.body.clone(),
        now,
        keys,
    )?;
    Ok(topic.topic_id)
}

// ---------------------------------------------------------------------------
// Placement — the third step of the door
// ---------------------------------------------------------------------------
//
// Canon (PLAN.md §2, EXPANSION §6): after the tongue and the three
// gifts, the newcomer is PLACED in their butterfly, Sorting-Hat
// style. Placement is the moment the butterfly takes its first
// shape — which spaces wake first. It never locks anything (every
// space can be woken by use; placement only chooses the order),
// never ranks members against each other (leans are a shape, not
// a score, and no numbers are shown to anyone), and never changes
// after entry (the seeds law: one set of answers, once). It is
// computed from the member's own three answers and tongue —
// nothing else: no behaviour, no metadata, no inviter influence.
//
// The mechanism — "the three answers lean" — reads each answer
// with a small, published, hand-kept word-list per gift. Never a
// model, never a hidden score: the lists below ARE the sorting,
// printed where anyone can read them.
//
// *** THE WORD-LISTS ARE DRAFTS. *** They were drafted on
// 2026-11-28 from the founding seed texts (SEEDING.md §6) while
// the founder was away; striking and extending them is his work,
// and the lean code is built so that editing a list is the whole
// change. The space table (`lean_space`) is likewise a draft: it
// names the spaces the leans wake first, in the grid's own
// numbering (1–16 the left wing, 17–32 the right, 33 the centre —
// the centre is never assigned; the tongue only shades it).

/// One member's placement, written once at the third answer and
/// carried on the completed seed set.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Placement {
    pub member: String,
    /// The three leans, in gift order (time, talent, treasure).
    /// Time: `keeping` | `making`. Talent: `hands` | `words` |
    /// `numbers`. Treasure: `coin` | `made` | `hours`.
    pub leaning: Vec<String>,
    /// Up to three space ids (grid numbering) that wake first, in
    /// gift order, duplicates removed.
    pub first_spaces: Vec<u32>,
    /// The centre's shade: `selwa` for the member who speaks the
    /// invented tongue, `gold` for everyone else. Purely cosmetic,
    /// deliberately — the centre stays open for all.
    pub centre_shade: String,
    /// The one sentence spoken at placement, made from the leans
    /// by the fixed template in `placement_sentence` — the same
    /// three slots for everyone, so the ritual reads the same for
    /// everyone and nobody is ranked by it.
    pub sentence: String,
    pub placed_at_unix: u64,
    /// The member's declared places on the Commons tree
    /// (COMMONS-WORLD.md §4.1), mirrored by the places
    /// declare road from the tree's own record: the home place
    /// (a declaration requires one), and the roots and road
    /// lists. Absent on every placement written before places
    /// existed \u2014 declaring is a member's own later act,
    /// never part of the door's sorting, and it never touches
    /// the leans, the spaces, or the sentence above.
    #[serde(default)]
    pub home_place: Option<String>,
    #[serde(default)]
    pub roots_places: Vec<String>,
    #[serde(default)]
    pub road_places: Vec<String>,
}

// DRAFT word-lists (founder strikes/extends). Drafted from the
// founding TIME declaration: "I mend what breaks, I carry what is
// heavy, I come when I am called."
const TIME_KEEPING_WORDS: &[&str] = &[
    "mend",
    "mends",
    "mending",
    "carry",
    "carries",
    "carrying",
    "tend",
    "tends",
    "tending",
    "watch",
    "watches",
    "watching",
    "stay",
    "stays",
    "staying",
    "hold",
    "holds",
    "holding",
    "keep",
    "keeps",
    "keeping",
    "guard",
    "guards",
    "guarding",
    "care",
    "cares",
    "caring",
    "listen",
    "listens",
    "listening",
    "serve",
    "serves",
    "serving",
    "wait",
    "waits",
    "waiting",
    "called",
    "sit",
    "sits",
    "sitting",
];
const TIME_MAKING_WORDS: &[&str] = &[
    "build", "builds", "building", "built", "make", "makes", "making", "made", "start", "starts",
    "starting", "plant", "plants", "planting", "open", "opens", "opening", "raise", "raises",
    "raising", "create", "creates", "creating", "grow", "grows", "growing", "launch", "launches",
    "write", "writes", "writing", "teach", "teaches", "teaching",
];

// DRAFT. The founding TALENT declaration: "Machines, games, broken
// things — I take them apart, and they work again."
const TALENT_HANDS_WORDS: &[&str] = &[
    "fix",
    "fixes",
    "fixing",
    "fixed",
    "repair",
    "repairs",
    "repairing",
    "build",
    "builds",
    "building",
    "built",
    "make",
    "makes",
    "making",
    "made",
    "hands",
    "hand",
    "craft",
    "machine",
    "machines",
    "engine",
    "engines",
    "motor",
    "motors",
    "car",
    "cars",
    "truck",
    "trucks",
    "wood",
    "metal",
    "tool",
    "tools",
    "cook",
    "cooks",
    "cooking",
    "bake",
    "bakes",
    "baking",
    "sew",
    "sews",
    "sewing",
    "paint",
    "paints",
    "painting",
    "garden",
    "gardens",
    "gardening",
    "weld",
    "welds",
    "solder",
    "apart",
];
const TALENT_WORDS_WORDS: &[&str] = &[
    "write",
    "writes",
    "writing",
    "written",
    "sing",
    "sings",
    "singing",
    "song",
    "songs",
    "speak",
    "speaks",
    "speaking",
    "tell",
    "tells",
    "telling",
    "story",
    "stories",
    "teach",
    "teaches",
    "teaching",
    "read",
    "reads",
    "reading",
    "book",
    "books",
    "poem",
    "poems",
    "poetry",
    "music",
    "language",
    "languages",
    "translate",
    "translates",
    "voice",
];
const TALENT_NUMBERS_WORDS: &[&str] = &[
    "count",
    "counts",
    "counting",
    "number",
    "numbers",
    "math",
    "code",
    "codes",
    "coding",
    "program",
    "programs",
    "programming",
    "computer",
    "computers",
    "system",
    "systems",
    "data",
    "measure",
    "measures",
    "measuring",
    "budget",
    "budgets",
    "plan",
    "plans",
    "planning",
    "organize",
    "organizes",
    "organizing",
    "schedule",
    "schedules",
    "ledger",
    "accounting",
    "reckon",
    "reckons",
    "reckoning",
];

// DRAFT. The founding TREASURE declaration: "Three dollars of my
// own coin — real coin, on the chain — is planted first."
const TREASURE_COIN_WORDS: &[&str] = &[
    "coin", "coins", "bitcoin", "btc", "sats", "sat", "money", "dollar", "dollars", "cash", "gold",
    "silver", "fund", "funds", "savings", "save", "saved", "saving",
];
const TREASURE_MADE_WORDS: &[&str] = &[
    "made", "make", "makes", "built", "build", "builds", "carved", "carve", "painted", "paint",
    "drew", "drawn", "written", "wrote", "grown", "grew", "baked", "sewn", "crafted", "craft",
    "handmade", "forged", "cooked", "sew",
];
const TREASURE_HOURS_WORDS: &[&str] = &[
    "hour",
    "hours",
    "time",
    "day",
    "days",
    "week",
    "weeks",
    "month",
    "months",
    "year",
    "years",
    "morning",
    "mornings",
    "evening",
    "evenings",
    "weekend",
    "weekends",
    "saturday",
    "saturdays",
    "sunday",
    "sundays",
];

/// Count how many distinct list words appear as whole tokens in
/// the text. Tokenising is deliberately crude: lowercase, split on
/// anything that is not a letter or a digit, compare whole tokens.
/// The lists carry their own inflections (mend / mends / mending)
/// so no stemming is needed — what the list does not name, the
/// lean does not see.
fn count_list_hits(text: &str, list: &[&str]) -> usize {
    let tokens: std::collections::HashSet<String> = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect();
    list.iter().filter(|word| tokens.contains(**word)).count()
}

/// Pick the lean with the most hits. Ties — including no hits at
/// all — go to the kind listed first: the order of the kinds is
/// part of the published rule, not an accident of the code.
fn pick_lean<'a>(text: &str, kinds: &[(&'a str, &[&str])]) -> &'a str {
    let mut best = kinds[0].0;
    let mut best_hits = count_list_hits(text, kinds[0].1);
    for (name, list) in &kinds[1..] {
        let hits = count_list_hits(text, list);
        if hits > best_hits {
            best = name;
            best_hits = hits;
        }
    }
    best
}

/// DRAFT — the space each lean wakes first, in the grid's
/// numbering (1–16 left wing, 17–32 right wing, 33 the centre,
/// never assigned). Anchored where the grid already has names:
/// 1 is TALK, 2 is MAIL. Keeping leans left (the wing of care),
/// making leans right (the wing of making), per the design.
fn lean_space(gift: Gift, lean: &str) -> u32 {
    match (gift, lean) {
        (Gift::Time, "keeping") => 1,   // TALK — the care wing's first space
        (Gift::Time, _) => 17,          // the making wing's first cell
        (Gift::Talent, "hands") => 18,  // the Forge side of the right wing
        (Gift::Talent, "words") => 2,   // MAIL — letters are words
        (Gift::Talent, _) => 19,        // the Bank/Tablet side
        (Gift::Treasure, "coin") => 20, // the Bank side
        (Gift::Treasure, "made") => 18, // the Forge side (dedupes with hands)
        (Gift::Treasure, _) => 5,       // hours — the care wing (Benevolence)
    }
}

/// The one placement sentence, from the fixed template: the same
/// three slots every time, so the ritual reads the same for
/// everyone. The wing is decided by where the first spaces sit —
/// left wing cells are 1–16, right wing 17–32.
fn placement_sentence(leaning: &[String], first_spaces: &[u32]) -> String {
    let time = match leaning[0].as_str() {
        "keeping" => "keep",
        _ => "build",
    };
    let talent = match leaning[1].as_str() {
        "hands" => "your hands make",
        "words" => "your words carry",
        _ => "your numbers stand",
    };
    let treasure = match leaning[2].as_str() {
        "coin" => "is coin",
        "made" => "is a thing made",
        _ => "is hours",
    };
    let left = first_spaces.iter().filter(|space| **space <= 16).count();
    let right = first_spaces.len() - left;
    let wing = if right > left {
        "The butterfly wakes on its right wing."
    } else if left > right {
        "The butterfly wakes on its left wing."
    } else {
        "The butterfly wakes with both wings open."
    };
    format!("Your hours {time}, {talent}, your treasure {treasure}. {wing}")
}

/// Read a completed set's three answers and write its placement.
/// Only text answers are read: an audio or video answer leans
/// nowhere the lists can see, so it contributes its gift's first
/// kind by the tie rule. (A transcript for a media answer is a
/// kindness the member may add, per the design — never an
/// analysis run on their voice.)
pub fn compute_placement(set: &SeedSet, tongue: Option<&str>, placed_at_unix: u64) -> Placement {
    let answer_text = |gift: Gift| -> String {
        set.seeds
            .iter()
            .find(|seed| seed.gift == gift)
            .and_then(|seed| seed.answer.as_ref())
            .filter(|answer| answer.kind == AnswerKind::Text)
            .map(|answer| answer.body.clone())
            .unwrap_or_default()
    };
    let leaning = vec![
        pick_lean(
            &answer_text(Gift::Time),
            &[
                ("keeping", TIME_KEEPING_WORDS),
                ("making", TIME_MAKING_WORDS),
            ],
        )
        .to_string(),
        pick_lean(
            &answer_text(Gift::Talent),
            &[
                ("hands", TALENT_HANDS_WORDS),
                ("words", TALENT_WORDS_WORDS),
                ("numbers", TALENT_NUMBERS_WORDS),
            ],
        )
        .to_string(),
        pick_lean(
            &answer_text(Gift::Treasure),
            &[
                ("coin", TREASURE_COIN_WORDS),
                ("made", TREASURE_MADE_WORDS),
                ("hours", TREASURE_HOURS_WORDS),
            ],
        )
        .to_string(),
    ];
    let mut first_spaces: Vec<u32> = Vec::new();
    for (gift, lean) in Gift::all().into_iter().zip(leaning.iter()) {
        let space = lean_space(gift, lean);
        if !first_spaces.contains(&space) {
            first_spaces.push(space);
        }
    }
    let sentence = placement_sentence(&leaning, &first_spaces);
    Placement {
        member: set.invitee.clone(),
        leaning,
        first_spaces,
        centre_shade: if tongue == Some("selwa") {
            "selwa".to_string()
        } else {
            "gold".to_string()
        },
        sentence,
        placed_at_unix,
        home_place: None,
        roots_places: Vec::new(),
        road_places: Vec::new(),
    }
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

fn require_text(value: &str, label: &str, max_bytes: usize) -> AppResult<()> {
    if value.trim().is_empty() {
        return Err(format!("{label} is empty"));
    }
    if value.len() > max_bytes {
        return Err(format!("{label} exceeds {max_bytes} bytes"));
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
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text = serde_json::to_string_pretty(data)
        .map_err(|error| format!("Could not serialize: {error}"))?;

    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))?;

    file.write_all(format!("{text}\n").as_bytes())
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::load_or_create_device_keys;
    use tempfile::tempdir;

    fn drafts() -> Vec<SeedDraft> {
        vec![
            SeedDraft {
                gift: Gift::Time,
                declaration: "I give my hours.".to_string(),
                question: "Where will your hours go?".to_string(),
            },
            SeedDraft {
                gift: Gift::Talent,
                declaration: "I give my craft.".to_string(),
                question: "What can your hands do?".to_string(),
            },
            SeedDraft {
                gift: Gift::Treasure,
                declaration: "I give my coin.".to_string(),
                question: "What is your treasure?".to_string(),
            },
        ]
    }

    struct Rig {
        _dir: tempfile::TempDir,
        seeds: SeedStore,
        plaza: PlazaStore,
        keys: DeviceKeys,
    }

    fn rig() -> Rig {
        let dir = tempdir().expect("tempdir");
        let seeds = SeedStore::load_from_path(dir.path().join("seeds.json")).expect("seeds");
        let plaza = PlazaStore::load_from_paths(
            dir.path().join("topics.json"),
            dir.path().join("posts.json"),
            dir.path().join("troll_flags.json"),
            dir.path().join("comments.json"),
        )
        .expect("plaza");
        let keys = load_or_create_device_keys(&dir.path().join("keys.json")).expect("keys");
        Rig {
            _dir: dir,
            seeds,
            plaza,
            keys,
        }
    }

    #[test]
    fn planting_requires_exactly_one_seed_per_gift() {
        let rig = rig();
        let mut two = drafts();
        two.pop();
        assert!(rig.seeds.plant("knight", "dame", two, 10).is_err());

        let mut doubled = drafts();
        doubled[2].gift = Gift::Time;
        assert!(rig.seeds.plant("knight", "dame", doubled, 10).is_err());

        assert!(rig.seeds.plant("knight", "knight", drafts(), 10).is_err());
        assert_eq!(rig.seeds.entry_state("dame").unwrap(), EntryState::Unseeded);
    }

    #[test]
    fn all_completed_lists_only_entered_sets_with_their_boards() {
        let rig = rig();
        let set = rig.seeds.plant("knight", "dame", drafts(), 10).unwrap();
        // Nothing has entered yet: no boards stand.
        assert!(rig.seeds.all_completed().unwrap().is_empty());

        for (index, seed) in set.seeds.iter().enumerate() {
            rig.seeds
                .answer(
                    "dame",
                    &seed.seed_id,
                    AnswerKind::Text,
                    "an answer",
                    11 + index as u64,
                    Some("selwa"),
                    &rig.plaza,
                    &rig.keys,
                )
                .unwrap();
        }
        let completed = rig.seeds.all_completed().unwrap();
        assert_eq!(completed.len(), 1);
        assert_eq!(completed[0].inviter, "knight");
        assert_eq!(completed[0].invitee, "dame");
        assert_eq!(completed[0].boards.len(), 3);
    }

    #[test]
    fn the_door_opens_on_the_third_answer() {
        let rig = rig();
        let set = rig.seeds.plant("knight", "dame", drafts(), 10).unwrap();
        assert_eq!(rig.seeds.entry_state("dame").unwrap(), EntryState::Seeded);

        // A stranger cannot answer dame's seeds.
        assert!(
            rig.seeds
                .answer(
                    "mallory",
                    &set.seeds[0].seed_id,
                    AnswerKind::Text,
                    "not mine",
                    11,
                    None,
                    &rig.plaza,
                    &rig.keys,
                )
                .is_err()
        );

        let first = rig
            .seeds
            .answer(
                "dame",
                &set.seeds[0].seed_id,
                AnswerKind::Text,
                "My hours go to the garden.",
                12,
                None,
                &rig.plaza,
                &rig.keys,
            )
            .unwrap();
        assert_eq!(first.state, EntryState::Seeded);
        assert!(rig.plaza.list_topics().unwrap().is_empty());

        // The same seed cannot be answered twice.
        assert!(
            rig.seeds
                .answer(
                    "dame",
                    &set.seeds[0].seed_id,
                    AnswerKind::Text,
                    "again",
                    13,
                    None,
                    &rig.plaza,
                    &rig.keys,
                )
                .is_err()
        );

        rig.seeds
            .answer(
                "dame",
                &set.seeds[1].seed_id,
                AnswerKind::Text,
                "My hands mend fences.",
                14,
                None,
                &rig.plaza,
                &rig.keys,
            )
            .unwrap();
        let third = rig
            .seeds
            .answer(
                "dame",
                &set.seeds[2].seed_id,
                AnswerKind::Text,
                "My treasure is my grandmother's songs.",
                15,
                None,
                &rig.plaza,
                &rig.keys,
            )
            .unwrap();
        assert_eq!(third.state, EntryState::Entered);
        assert_eq!(third.set.boards.len(), 3);
        assert_eq!(rig.seeds.entry_state("dame").unwrap(), EntryState::Entered);

        // Three boards, named for the gifts; seed first, answer second.
        let topics = rig.plaza.list_topics().unwrap();
        assert_eq!(topics.len(), 3);
        let names: Vec<&str> = topics.iter().map(|topic| topic.name.as_str()).collect();
        assert_eq!(names, vec!["TIME", "TALENT", "TREASURE"]);
        let time_posts = rig.plaza.list_posts(&topics[0].topic_id).unwrap();
        assert_eq!(time_posts.len(), 2);
        assert!(time_posts[0].body.contains("I give my hours."));
        assert!(time_posts[0].body.contains("Where will your hours go?"));
        assert_eq!(time_posts[1].body, "My hours go to the garden.");

        // One invitation, one planting — even after entry.
        assert!(rig.seeds.plant("knight", "dame", drafts(), 20).is_err());
    }

    #[test]
    fn a_second_pair_takes_marked_board_names() {
        let rig = rig();
        let first = rig.seeds.plant("knight", "dame", drafts(), 10).unwrap();
        for seed in &first.seeds {
            rig.seeds
                .answer(
                    "dame",
                    &seed.seed_id,
                    AnswerKind::Text,
                    "an answer",
                    11,
                    None,
                    &rig.plaza,
                    &rig.keys,
                )
                .unwrap();
        }
        let second = rig.seeds.plant("dame", "squire", drafts(), 12).unwrap();
        for seed in &second.seeds {
            rig.seeds
                .answer(
                    "squire",
                    &seed.seed_id,
                    AnswerKind::Text,
                    "an answer",
                    13,
                    None,
                    &rig.plaza,
                    &rig.keys,
                )
                .unwrap();
        }
        let topics = rig.plaza.list_topics().unwrap();
        let names: Vec<&str> = topics.iter().map(|topic| topic.name.as_str()).collect();
        assert!(names.contains(&"TIME · squire"));
        assert!(names.contains(&"TREASURE · squire"));
    }

    #[test]
    fn sets_persist_across_reload() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("seeds.json");
        let store = SeedStore::load_from_path(path.clone()).expect("seeds");
        store.plant("knight", "dame", drafts(), 10).unwrap();
        drop(store);
        let reloaded = SeedStore::load_from_path(path).expect("seeds reload");
        assert_eq!(reloaded.entry_state("dame").unwrap(), EntryState::Seeded);
        assert_eq!(
            reloaded.pending_for("dame").unwrap().unwrap().seeds.len(),
            3
        );
    }

    #[test]
    fn placement_is_written_at_the_third_answer() {
        let rig = rig();
        let set = rig.seeds.plant("knight", "dame", drafts(), 10).unwrap();
        let bodies = [
            "I will mend what breaks and carry what is heavy. I stay, I tend, I watch.",
            "I fix machines and build engines with my hands.",
            "Three dollars of my own coin \u{2014} bitcoin, planted first in the bank.",
        ];
        let mut last = None;
        for (seed, body) in set.seeds.iter().zip(bodies) {
            last = Some(
                rig.seeds
                    .answer(
                        "dame",
                        &seed.seed_id,
                        AnswerKind::Text,
                        body,
                        20,
                        Some("selwa"),
                        &rig.plaza,
                        &rig.keys,
                    )
                    .unwrap(),
            );
        }
        let outcome = last.unwrap();
        assert_eq!(outcome.state, EntryState::Entered);
        let placement = outcome.set.placement.expect("placement written at entry");
        assert_eq!(placement.member, "dame");
        assert_eq!(placement.leaning, vec!["keeping", "hands", "coin"]);
        assert_eq!(placement.first_spaces, vec![1, 18, 20]);
        assert_eq!(placement.centre_shade, "selwa");
        assert_eq!(
            placement.sentence,
            "Your hours keep, your hands make, your treasure is coin. The butterfly wakes on its right wing."
        );
        assert_eq!(placement.placed_at_unix, 20);

        // It persists on the completed set.
        let completed = rig.seeds.completed_for("dame").unwrap().unwrap();
        assert_eq!(completed.placement, Some(placement));
    }

    #[test]
    fn placement_leans_the_other_way() {
        let rig = rig();
        let set = rig.seeds.plant("knight", "dame", drafts(), 10).unwrap();
        let bodies = [
            "I build and start things. I plant orchards and open doors.",
            "I write songs and tell stories; my voice carries what I know.",
            "My treasure is my hours \u{2014} Saturday mornings, every week.",
        ];
        let mut last = None;
        for (seed, body) in set.seeds.iter().zip(bodies) {
            last = Some(
                rig.seeds
                    .answer(
                        "dame",
                        &seed.seed_id,
                        AnswerKind::Text,
                        body,
                        20,
                        Some("en"),
                        &rig.plaza,
                        &rig.keys,
                    )
                    .unwrap(),
            );
        }
        let placement = last.unwrap().set.placement.expect("placement");
        assert_eq!(placement.leaning, vec!["making", "words", "hours"]);
        assert_eq!(placement.first_spaces, vec![17, 2, 5]);
        assert_eq!(placement.centre_shade, "gold");
        assert_eq!(
            placement.sentence,
            "Your hours build, your words carry, your treasure is hours. The butterfly wakes on its left wing."
        );
    }

    #[test]
    fn placement_with_no_list_words_takes_the_first_kinds() {
        // The tie rule is published, not accidental: no hits at all
        // still places the member, on each gift's first kind.
        let rig = rig();
        let set = rig.seeds.plant("knight", "dame", drafts(), 10).unwrap();
        let mut last = None;
        for seed in &set.seeds {
            last = Some(
                rig.seeds
                    .answer(
                        "dame",
                        &seed.seed_id,
                        AnswerKind::Text,
                        "an answer",
                        20,
                        None,
                        &rig.plaza,
                        &rig.keys,
                    )
                    .unwrap(),
            );
        }
        let placement = last.unwrap().set.placement.expect("placement");
        assert_eq!(placement.leaning, vec!["keeping", "hands", "coin"]);
        assert_eq!(placement.first_spaces, vec![1, 18, 20]);
        assert_eq!(placement.centre_shade, "gold");
    }

    #[test]
    fn sets_written_before_placement_load_unplaced() {
        // A seeds.json from before placement existed: no
        // `placement` key at all. It must load, unplaced.
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("seeds.json");
        let text = r#"{"items":[{"protocol_version":1,"set_id":"set-1","inviter":"knight","invitee":"dame","planted_at_unix":10,"seeds":[{"seed_id":"s1","gift":"time","declaration":"d","question":"q","answer":{"kind":"text","body":"b","answered_at_unix":11}},{"seed_id":"s2","gift":"talent","declaration":"d","question":"q","answer":{"kind":"text","body":"b","answered_at_unix":11}},{"seed_id":"s3","gift":"treasure","declaration":"d","question":"q","answer":{"kind":"text","body":"b","answered_at_unix":11}}],"boards":[],"entered_at_unix":11}]}"#;
        fs::write(&path, text).unwrap();
        let store = SeedStore::load_from_path(path).expect("loads");
        let set = store.completed_for("dame").unwrap().unwrap();
        assert!(set.placement.is_none());
    }
}
