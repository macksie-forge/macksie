//! THIS FEELS BAD — a kid's reports (KIDS-MODE.md §5): one big
//! button a child can actually use. One tap is a complete
//! report; the child may also pick a why — a stranger, it
//! scares me, it's mean — or nothing at all. The child watches
//! their reports as stones at space 13: we got it, a grown-up
//! is looking, it's handled — `received`, `looking`, `handled`
//! in the record's own words.
//!
//! The stones are moved by the Table (MODERATION.md §6): the
//! hand that moves one must hold a seat at the Table, as the
//! Table store itself knows it (`TableStore::is_seated`). The
//! reports rest in this store — the Table's case machinery
//! judges messages by id and has no seat for a report whose
//! subject is a plain name or words, so the state road here is
//! the Table's handle on them, and this store is where they
//! live. That is the seating choice, named.
//!
//! A parent reads the reports their linked kids made (the
//! child's own act, shown by the child's own hand, §1.2) and
//! the reports about their kids where the subject names the
//! kid — in this first version the subject match is plain:
//! the subject is the kid's name, or begins with the kid's
//! name and a `:` or a `/`. Nothing here is indexed or fed to
//! any search surface: a kid's reports are read by their
//! parents and the Table, and by no one else.
//!
//! Storage follows the houses idiom: the reports rest in
//! `kid-reports.json` in the state dir (0600, tmp+rename).

use crate::{
    accounts::AccountsStore,
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
    table::TableStore,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const KID_REPORTS_FILE: &str = "kid-reports.json";

/// The no-oracle answer for a report: it does not stand, or it
/// does not stand for the caller.
pub const NO_SUCH_REPORT: &str = "No such report.";

/// The plain sentence for a hand that holds no Table seat.
pub const TABLE_WORDS: &str = "Only a member who sits at the Table can move a report's stone.";

pub const SUBJECT_KINDS: [&str; 4] = ["talk", "creation", "member", "other"];
pub const WHY_WORDS: [&str; 4] = ["stranger", "scares", "mean", "none"];
pub const REPORT_STATES: [&str; 3] = ["received", "looking", "handled"];
pub const SUBJECT_REF_MAX_CHARS: usize = 200;

/// One report a kid made (§5): the tap, and the why if the
/// child picked one.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct KidReport {
    pub id: String,
    pub reporter: String,
    pub subject_kind: String,
    pub subject_ref: String,
    pub why: String,
    pub state: String,
    pub created_at: u64,
    pub updated_at: u64,
}

/// A report as the roads show it.
pub fn report_json(report: &KidReport) -> Value {
    json!({
        "id": report.id,
        "reporter": report.reporter,
        "subject_kind": report.subject_kind,
        "subject_ref": report.subject_ref,
        "why": report.why,
        "state": report.state,
        "created_at": report.created_at,
        "updated_at": report.updated_at,
    })
}

/// Whether a report's subject names this kid, in the plain
/// first-version reading: the subject is the kid's name, or
/// begins with the kid's name and a `:` or a `/` (a creation
/// named under its maker, a talk named under its member).
pub fn subject_names(report: &KidReport, kid: &str) -> bool {
    report.subject_ref == kid
        || report
            .subject_ref
            .strip_prefix(kid)
            .map(|rest| rest.starts_with(':') || rest.starts_with('/'))
            .unwrap_or(false)
}

#[derive(Default, Deserialize, Serialize)]
struct KidReportsData {
    #[serde(default)]
    reports: Vec<KidReport>,
}

/// File-backed store for the kids' reports: one snapshot file.
pub struct KidReportsStore {
    path: PathBuf,
    inner: Mutex<KidReportsData>,
}

fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

pub fn load_kid_reports_store(base_dir: Option<&Path>) -> AppResult<KidReportsStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    KidReportsStore::load_from_path(dir.join(KID_REPORTS_FILE))
}

impl KidReportsStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: KidReportsData = if path.exists() {
            let bytes = crate::state_seal::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the kid reports store: {error}"))?
        } else {
            KidReportsData::default()
        };
        Ok(Self {
            path,
            inner: Mutex::new(data),
        })
    }

    fn save(&self, data: &KidReportsData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the kid reports store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// The tap itself (§5): a kid account only, the subject
    /// named in a few plain words, the why one of the three
    /// picture-words or none. The report is born `received`.
    pub fn create(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        subject_kind: &str,
        subject_ref: &str,
        why: &str,
        now: u64,
    ) -> AppResult<KidReport> {
        let caller = normalize(caller);
        if !accounts.is_family(&caller) {
            return Err("Only a child in the family version can tap This Feels Bad.".to_string());
        }
        let subject_kind = subject_kind.trim().to_ascii_lowercase();
        if !SUBJECT_KINDS.contains(&subject_kind.as_str()) {
            return Err(
                "A report names what it is about: talk, a creation, a member, or other."
                    .to_string(),
            );
        }
        let subject_ref = subject_ref.trim().to_string();
        if subject_ref.is_empty() || subject_ref.chars().count() > SUBJECT_REF_MAX_CHARS {
            return Err("A report names the thing in a few words.".to_string());
        }
        let why = why.trim().to_ascii_lowercase();
        let why = if why.is_empty() {
            "none".to_string()
        } else {
            why
        };
        if !WHY_WORDS.contains(&why.as_str()) {
            return Err(
                "The why is one of: a stranger, it scares me, it is mean, or nothing.".to_string(),
            );
        }
        let report = KidReport {
            id: Uuid::new_v4().to_string(),
            reporter: caller,
            subject_kind,
            subject_ref,
            why,
            state: "received".to_string(),
            created_at: now,
            updated_at: now,
        };
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Kid reports lock failed".to_string())?;
        data.reports.push(report.clone());
        self.save(&data)?;
        Ok(report)
    }

    /// Move a report's stone (the Table's hand, §5): the caller
    /// must sit at the Table, as the Table store knows it. The
    /// state is one of the three stone words.
    pub fn set_state(
        &self,
        table: &TableStore,
        caller: &str,
        id: &str,
        state: &str,
        now: u64,
    ) -> AppResult<KidReport> {
        let caller = normalize(caller);
        let seated = table
            .is_seated(&caller)
            .map_err(|error| format!("Could not read the Table's seats: {error}"))?;
        if !seated {
            return Err(TABLE_WORDS.to_string());
        }
        let state = state.trim().to_ascii_lowercase();
        if !REPORT_STATES.contains(&state.as_str()) {
            return Err("A report's stone is one of: received, looking, handled.".to_string());
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Kid reports lock failed".to_string())?;
        let report = data
            .reports
            .iter_mut()
            .find(|report| report.id == id)
            .ok_or_else(|| NO_SUCH_REPORT.to_string())?;
        report.state = state;
        report.updated_at = now;
        let report = report.clone();
        self.save(&data)?;
        Ok(report)
    }

    /// One report by its id, with no seat asked.
    pub fn report(&self, id: &str) -> AppResult<Option<KidReport>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Kid reports lock failed".to_string())?;
        Ok(data.reports.iter().find(|report| report.id == id).cloned())
    }

    /// Every report this member made, oldest first: a kid's own
    /// stones, and a parent's reading of their kid's stones.
    pub fn reports_by(&self, reporter: &str) -> AppResult<Vec<KidReport>> {
        let reporter = normalize(reporter);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Kid reports lock failed".to_string())?;
        Ok(data
            .reports
            .iter()
            .filter(|report| report.reporter == reporter)
            .cloned()
            .collect())
    }

    /// Every report whose subject names one of these kids: a
    /// parent's reading of what is said about their children.
    pub fn reports_about(&self, kids: &[String]) -> AppResult<Vec<KidReport>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Kid reports lock failed".to_string())?;
        Ok(data
            .reports
            .iter()
            .filter(|report| kids.iter().any(|kid| subject_names(report, kid)))
            .cloned()
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const NOW: u64 = 1_800_500_000;

    fn accounts_with_kid() -> (tempfile::TempDir, AccountsStore) {
        let dir = tempdir().expect("tempdir");
        let accounts = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        accounts.seed_account("parenta", NOW).expect("seed");
        let code = accounts.issue_code("parenta", NOW).expect("issue code");
        let ticket = accounts
            .begin_activation("parenta", &code, NOW)
            .expect("ticket");
        let pubkey = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7u8; 32]);
        accounts
            .complete_activation(
                &ticket,
                "correct horse battery",
                "parenta@example.com",
                &pubkey,
                None,
                NOW,
            )
            .expect("activate");
        accounts
            .bring_in_child("parenta", "kida", 2019, true, NOW)
            .expect("bring in");
        (dir, accounts)
    }

    fn stores() -> (tempfile::TempDir, KidReportsStore, TableStore) {
        let dir = tempdir().expect("tempdir");
        let reports =
            KidReportsStore::load_from_path(dir.path().join("kid-reports.json")).expect("reports");
        let table = TableStore::load_from_path(dir.path().join("table.json")).expect("table");
        (dir, reports, table)
    }

    #[test]
    fn a_kid_reports_and_the_tap_alone_is_complete() {
        let (_adir, accounts) = accounts_with_kid();
        let (_dir, reports, _table) = stores();
        // No why at all: the tap alone stands.
        let report = reports
            .create(&accounts, "kida", "talk", "kidb", "", NOW)
            .expect("report");
        assert_eq!(report.state, "received");
        assert_eq!(report.why, "none");
        let report = reports
            .create(&accounts, "kida", "member", "someone", "mean", NOW + 1)
            .expect("report with why");
        assert_eq!(report.why, "mean");
        // A grown-up cannot tap it, and the words are bounded.
        assert!(
            reports
                .create(&accounts, "parenta", "talk", "x", "none", NOW)
                .is_err()
        );
        assert!(
            reports
                .create(&accounts, "kida", "sky", "x", "none", NOW)
                .is_err()
        );
        assert!(
            reports
                .create(&accounts, "kida", "talk", &"x".repeat(201), "none", NOW)
                .is_err()
        );
        assert!(
            reports
                .create(&accounts, "kida", "talk", "x", "rude", NOW)
                .is_err()
        );
        assert_eq!(reports.reports_by("kida").expect("mine").len(), 2);
    }

    #[test]
    fn the_table_hand_moves_the_stones_and_no_other_hand_does() {
        let (_adir, accounts) = accounts_with_kid();
        let (_dir, reports, table) = stores();
        let report = reports
            .create(
                &accounts,
                "kida",
                "creation",
                "kidb: a drawing",
                "scares",
                NOW,
            )
            .expect("report");
        // No seat, no move.
        let error = reports
            .set_state(&table, "parenta", &report.id, "looking", NOW + 1)
            .unwrap_err();
        assert_eq!(error, TABLE_WORDS);
        // Take a seat at the Table, as its own store keeps it.
        table.set_seat("parenta", true).expect("seat");
        let moved = reports
            .set_state(&table, "parenta", &report.id, "looking", NOW + 2)
            .expect("move");
        assert_eq!(moved.state, "looking");
        let moved = reports
            .set_state(&table, "parenta", &report.id, "handled", NOW + 3)
            .expect("move");
        assert_eq!(moved.state, "handled");
        assert_eq!(moved.updated_at, NOW + 3);
        // A word that is not a stone refuses, and a report that
        // does not stand is the no-oracle answer.
        assert!(
            reports
                .set_state(&table, "parenta", &report.id, "gone", NOW)
                .is_err()
        );
        let error = reports
            .set_state(&table, "parenta", "no-such-id", "looking", NOW)
            .unwrap_err();
        assert_eq!(error, NO_SUCH_REPORT);
    }

    #[test]
    fn reports_about_reads_the_plain_subject_match() {
        let (_adir, accounts) = accounts_with_kid();
        let (_dir, reports, _table) = stores();
        reports
            .create(
                &accounts,
                "kida",
                "creation",
                "kidb: a drawing",
                "mean",
                NOW,
            )
            .expect("about kidb");
        reports
            .create(&accounts, "kida", "talk", "kidb", "none", NOW)
            .expect("about kidb too");
        reports
            .create(&accounts, "kida", "member", "kidbar", "none", NOW)
            .expect("about a longer name");
        let about = reports.reports_about(&["kidb".to_string()]).expect("about");
        assert_eq!(
            about.len(),
            2,
            "the name and the name-under match; kidbar does not"
        );
    }

    #[test]
    fn the_file_is_private_and_the_reports_survive_a_reload() {
        let (_adir, accounts) = accounts_with_kid();
        let (dir, reports, _table) = stores();
        let report = reports
            .create(&accounts, "kida", "other", "the dark room", "scares", NOW)
            .expect("report");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join("kid-reports.json"))
                .expect("reports file")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let reloaded =
            KidReportsStore::load_from_path(dir.path().join("kid-reports.json")).expect("reload");
        assert_eq!(
            reloaded.report(&report.id).expect("look").expect("report"),
            report
        );
    }
}
