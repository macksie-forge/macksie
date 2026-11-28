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
//!   already under an open case cannot be flagged again. In v1
//!   the flag is one plain action; the Ten Marks hook in here
//!   later, when a mark-count becomes the flag.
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
//! Deliberately NOT here: the Ten Marks (the flag is plain in
//! v1), sortition panels (at two members the whole Table is
//! the panel; drawn panels matter at scale), appeals, and any
//! judgment of anything but Talk messages.

use crate::error::AppResult;
use serde::{Deserialize, Serialize};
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

/// A judgment on a case: the words stay, or the words are
/// removed.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Keep,
    Remove,
}

/// Where a case stands: still before the Table, or decided —
/// and if decided, how.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CaseStatus {
    Open,
    Kept,
    Removed,
}

/// One seated member's spoken verdict on a case.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Vote {
    pub member: String,
    pub verdict: Verdict,
    pub at_unix: u64,
}

/// A case before the Table: one Talk message, its words held as
/// a snapshot, brought by one member and judged by the seated.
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
    pub body: String,
    /// The member who brought the words before the Table.
    pub flagged_by: String,
    pub status: CaseStatus,
    pub votes: Vec<Vote>,
    pub opened_at_unix: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_at_unix: Option<u64>,
}

/// What a line of the ledger records: a case opened, or a
/// verdict decided.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LedgerKind {
    CaseOpened,
    Verdict,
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
    /// voter for a verdict.
    pub actor: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    pub at_unix: u64,
}

/// The outcome of a vote: the case as it now stands, and the
/// verdict it decided — if this vote decided it.
pub struct VoteOutcome {
    pub case: Case,
    pub decided: Option<Verdict>,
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
        };
        file.cases.push(case.clone());
        file.next_case_id = id + 1;
        append_ledger(
            &mut file,
            LedgerKind::CaseOpened,
            id,
            flagged_by,
            None,
            now,
        );
        self.save(&file)?;
        Ok(case)
    }

    /// One case, by its number — the vote route's way of asking
    /// who stands accused and who may not judge.
    pub fn case(&self, case_id: u64) -> AppResult<Option<Case>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Table lock failed".to_string())?;
        Ok(file
            .cases
            .iter()
            .find(|case| case.id == case_id)
            .cloned())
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

    /// Speak a verdict on a case. The court's rules, enforced
    /// here where the record lives: the case must still be open;
    /// the voter must be seated; a member never judges their own
    /// words; one member speaks once per case. The case decides
    /// the moment one verdict holds a majority of the eligible
    /// voters — the members seated now, the author aside — and
    /// deciding writes the ledger's line. Whether a remove
    /// verdict is then carried out on the Talk record is the
    /// routes' step (they hold the Talk store); the outcome
    /// names it.
    pub fn vote(
        &self,
        case_id: u64,
        member: &str,
        verdict: Verdict,
        now: u64,
    ) -> AppResult<VoteOutcome> {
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
            if case.status != CaseStatus::Open {
                return Err("That case is already decided".to_string());
            }
            if !file.seats.iter().any(|seated| seated == member) {
                return Err("Only the seated may judge".to_string());
            }
            if case.from == member {
                return Err("A member does not judge their own words".to_string());
            }
            if case.votes.iter().any(|vote| vote.member == member) {
                return Err("Your verdict on this case is already spoken".to_string());
            }
        }

        // The count: eligible voters are the seated, the author
        // aside; a verdict needs more than half of them.
        let author = file.cases[index].from.clone();
        let eligible = file
            .seats
            .iter()
            .filter(|seated| *seated != &author)
            .count();
        let threshold = eligible / 2 + 1;

        let case = &mut file.cases[index];
        case.votes.push(Vote {
            member: member.to_string(),
            verdict,
            at_unix: now,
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
        } else {
            None
        };
        if let Some(verdict) = decided {
            case.status = match verdict {
                Verdict::Keep => CaseStatus::Kept,
                Verdict::Remove => CaseStatus::Removed,
            };
            case.decided_at_unix = Some(now);
        }
        let case = case.clone();
        if let Some(verdict) = decided {
            append_ledger(
                &mut file,
                LedgerKind::Verdict,
                case_id,
                member,
                Some(verdict),
                now,
            );
        }
        self.save(&file)?;
        Ok(VoteOutcome { case, decided })
    }
}

fn append_ledger(
    file: &mut TableFile,
    kind: LedgerKind,
    case_id: u64,
    actor: &str,
    verdict: Option<Verdict>,
    now: u64,
) {
    let seq = if file.next_ledger_seq == 0 {
        1
    } else {
        file.next_ledger_seq
    };
    file.ledger.push(LedgerEntry {
        seq,
        kind,
        case_id,
        actor: actor.to_string(),
        verdict,
        at_unix: now,
    });
    file.next_ledger_seq = seq + 1;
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
    serde_json::from_str(&text)
        .map_err(|error| format!("Invalid file {}: {error}", path.display()))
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
        assert!(store
            .flag(7, "dame", "Words that will be judged.", "dame", 101)
            .is_err());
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
        let outcome = store.vote(case.id, "knight", Verdict::Remove, 20).unwrap();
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
        assert!(store.vote(case.id, "knight", Verdict::Keep, 30).is_err());
        let reopened = store
            .flag(3, "dame", "Judged words.", "knight", 40)
            .unwrap();
        assert_eq!(reopened.status, CaseStatus::Open);
        assert_ne!(reopened.id, case.id);
    }

    #[test]
    fn vote_refuses_the_unseated_the_author_and_the_twice_spoken() {
        let (_dir, store) = store();
        let case = store
            .flag(5, "dame", "Her words.", "knight", 10)
            .unwrap();
        // Unseated: knight brought the case but has not sat.
        assert!(store.vote(case.id, "knight", Verdict::Remove, 11).is_err());
        // The author, even seated, never judges her own words.
        store.set_seat("dame", true).unwrap();
        assert!(store.vote(case.id, "dame", Verdict::Keep, 12).is_err());
        // Seated and eligible, knight speaks — with dame the
        // only other seat and the author besides, knight alone
        // is eligible, so this decides; a second word from him
        // is refused first by the case being closed.
        store.set_seat("knight", true).unwrap();
        let outcome = store.vote(case.id, "knight", Verdict::Keep, 13).unwrap();
        assert_eq!(outcome.decided, Some(Verdict::Keep));
        assert!(store.vote(case.id, "knight", Verdict::Keep, 14).is_err());
        // No case by that number.
        assert!(store.vote(99, "knight", Verdict::Keep, 15).is_err());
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
        let first = store.vote(case.id, "knight", Verdict::Keep, 11).unwrap();
        assert_eq!(first.decided, None);
        assert_eq!(first.case.status, CaseStatus::Open);
        // Knight cannot speak twice to break his own tie.
        assert!(store.vote(case.id, "knight", Verdict::Remove, 12).is_err());
        let second = store.vote(case.id, "dame", Verdict::Remove, 13).unwrap();
        assert_eq!(second.decided, None);
        assert_eq!(second.case.status, CaseStatus::Open);

        // A fresh case, a fourth member sitting: three eligible,
        // two of one mind decide.
        store.set_seat("muse", true).unwrap();
        let case = store.flag(10, "linz", "Fourth words.", "dame", 20).unwrap();
        let first = store.vote(case.id, "knight", Verdict::Remove, 21).unwrap();
        assert_eq!(first.decided, None);
        let second = store.vote(case.id, "dame", Verdict::Remove, 22).unwrap();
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
            let outcome = store.vote(case.id, "knight", Verdict::Keep, 11).unwrap();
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
        let next = reopened.flag(5, "dame", "More words.", "knight", 12).unwrap();
        assert_eq!(next.id, 2);
        assert_eq!(reopened.ledger().unwrap()[2].seq, 3);
    }
}
