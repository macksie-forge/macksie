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

use crate::{
    crypto::DeviceKeys,
    error::AppResult,
    plaza::PlazaStore,
};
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
}

impl SeedSet {
    pub fn answered_count(&self) -> usize {
        self.seeds.iter().filter(|seed| seed.answer.is_some()).count()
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
                return Err(format!("{invitee} has already entered; the door is behind them"));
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
    pub fn answer(
        &self,
        member: &str,
        seed_id: &str,
        kind: AnswerKind,
        body: &str,
        answered_at_unix: u64,
        plaza: &PlazaStore,
        keys: &DeviceKeys,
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
                .ok_or_else(|| {
                    format!("No open set of seeds waits for {member}")
                })?;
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
        let mut boards = working.boards.clone();
        for seed in &working.seeds {
            if boards.iter().any(|board| board.gift == seed.gift) {
                continue;
            }
            found_board(&working, seed, plaza, keys, answered_at_unix).and_then(
                |topic_id| {
                    boards.push(SeedBoard {
                        gift: seed.gift,
                        topic_id,
                    });
                    // Persist each founded board at once, so a failure
                    // further down the gifts resumes instead of
                    // re-founding.
                    self.record_boards(&working.set_id, &boards)
                },
            )?;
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

    let topic = plaza.create_topic(
        name,
        &set.inviter,
        BOARD_RULES.to_string(),
        now,
        keys,
    )?;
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
    serde_json::from_str(&text)
        .map_err(|error| format!("Invalid file {}: {error}", path.display()))
}

fn save_json<T: Serialize>(path: &Path, data: &T) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid path: {}", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text =
        serde_json::to_string_pretty(data).map_err(|error| format!("Could not serialize: {error}"))?;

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
        assert_eq!(
            rig.seeds.entry_state("dame").unwrap(),
            EntryState::Unseeded
        );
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
        assert_eq!(
            rig.seeds.entry_state("dame").unwrap(),
            EntryState::Seeded
        );

        // A stranger cannot answer dame's seeds.
        assert!(
            rig.seeds
                .answer(
                    "mallory",
                    &set.seeds[0].seed_id,
                    AnswerKind::Text,
                    "not mine",
                    11,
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
                &rig.plaza,
                &rig.keys,
            )
            .unwrap();
        assert_eq!(third.state, EntryState::Entered);
        assert_eq!(third.set.boards.len(), 3);
        assert_eq!(
            rig.seeds.entry_state("dame").unwrap(),
            EntryState::Entered
        );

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
        assert_eq!(
            reloaded.entry_state("dame").unwrap(),
            EntryState::Seeded
        );
        assert_eq!(reloaded.pending_for("dame").unwrap().unwrap().seeds.len(), 3);
    }
}
