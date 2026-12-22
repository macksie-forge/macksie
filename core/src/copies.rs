//! COPIES — the member's own answer to "how many times is my data
//! backed up?" (backup-visibility brief, 2026-12-12).
//!
//! This is accounting, not a sync engine. The Core already keeps
//! the libraries (pictures, documents, music, games, the Macksie
//! data itself), the sealed copy its inviter holds, and the
//! node-to-node links. What it did not have was one honest ledger
//! that says, per library, how many copies exist, where, and when
//! each was last *verified* — and that says so plainly when a copy
//! is behind, out of reach, or has never been checked.
//!
//! Sources of a copy:
//! - **This computer** — the library's own folder. Always counted
//!   when the library is set; checked live.
//! - **Backup holder** — the sealed copy the member's inviter holds
//!   (Macksie data only), read from the existing backup standing.
//! - **A backup drive or another computer's folder** the member
//!   names (`kind` = `backup_drive` / `computer` with a `path` this
//!   Core can read — a plugged-in drive, or a synced folder). A
//!   verification compares the library file by file (relative path
//!   and size) with that folder; it never trusts "the folder
//!   exists".
//! - **Another computer that reports in** (`computer`, no path) —
//!   the other end tells us how many files it holds; the copy is
//!   shown as "reported by that computer", with the time it said so.
//!
//! Honesty rule: the headline count is of copies *confirmed* —
//! verified current, and verified recently. A copy that is behind,
//! unreachable, never checked, or last checked too long ago is
//! listed with its state in plain words and is NOT in the count.
//! Hidden files and folders (sync bookkeeping such as `.stfolder`)
//! and symlinks never count on either side.

use crate::paths::{state_dir, write_private_file_atomic};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

/// A check older than this is "stale": shown, but not counted.
pub const STALE_AFTER_SECONDS: u64 = 3 * 86_400;

const COPIES_FILE: &str = "copies.json";

/// The libraries a member's copies are counted for, in display order.
pub const LIBRARIES: &[(&str, &str)] = &[
    ("pictures", "Pictures"),
    ("documents", "Documents"),
    ("music", "Music"),
    ("games", "Games"),
    ("data", "Macksie data"),
];

pub fn library_label(id: &str) -> Option<&'static str> {
    LIBRARIES
        .iter()
        .find(|(key, _)| *key == id)
        .map(|(_, label)| *label)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Place {
    pub id: String,
    pub library: String,
    pub name: String,
    /// `backup_drive` or `computer`.
    pub kind: String,
    /// A folder this Core can read; `None` for a computer that
    /// reports in on its own.
    #[serde(default)]
    pub path: Option<String>,
    pub added_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
    pub verified_at: u64,
    /// `current`, `behind`, or `unreachable`.
    pub state: String,
    pub files_expected: u64,
    pub files_found: u64,
    /// `true` when the other computer reported this itself.
    #[serde(default)]
    pub reported: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct Data {
    #[serde(default)]
    places: Vec<Place>,
    #[serde(default)]
    checks: HashMap<String, Check>,
}

pub struct CopiesStore {
    path: Option<PathBuf>,
    inner: Mutex<Data>,
}

pub fn load_copies_store(base_dir: Option<&Path>) -> CopiesStore {
    let path = state_dir(base_dir).ok().map(|dir| dir.join(COPIES_FILE));
    let data = path
        .as_ref()
        .and_then(|path| crate::state_seal::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str::<Data>(&text).ok())
        .unwrap_or_default();
    CopiesStore {
        path,
        inner: Mutex::new(data),
    }
}

/// What a library looks like on this computer: relative path → size.
pub type Tree = BTreeMap<String, u64>;

/// Walks `root`, skipping hidden entries and symlinks at every
/// depth, plus any top-level name in `skip_top`.
pub fn scan_tree(root: &Path, skip_top: &[&str]) -> std::io::Result<Tree> {
    let mut tree = Tree::new();
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = stack.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || (prefix.is_empty() && skip_top.contains(&name.as_str())) {
                continue;
            }
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                continue;
            }
            let rel = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            if kind.is_dir() {
                stack.push((entry.path(), rel));
            } else if kind.is_file() {
                tree.insert(rel, entry.metadata()?.len());
            }
        }
    }
    Ok(tree)
}

/// Compares the source library with the folder at `target`.
/// Every source file must be there with the same size.
pub fn compare(source: &Tree, target: &Path, now: u64) -> Check {
    let expected = source.len() as u64;
    let unreachable = Check {
        verified_at: now,
        state: "unreachable".into(),
        files_expected: expected,
        files_found: 0,
        reported: false,
    };
    if !target.is_dir() {
        return unreachable;
    }
    let found = match scan_tree(target, &[]) {
        Ok(found) => found,
        Err(_) => return unreachable,
    };
    let matched = source
        .iter()
        .filter(|(rel, size)| found.get(*rel) == Some(*size))
        .count() as u64;
    Check {
        verified_at: now,
        state: if matched == expected {
            "current"
        } else {
            "behind"
        }
        .into(),
        files_expected: expected,
        files_found: matched,
        reported: false,
    }
}

/// What the Core knows of the sealed copy the inviter holds,
/// from the existing backup standing (`AccountsStore::backup_jewel`).
pub struct HolderStanding {
    pub held_by: Option<String>,
    pub last_run_at: Option<u64>,
    pub current: Option<bool>,
}

impl HolderStanding {
    pub fn from_jewel(jewel: &Value) -> Self {
        HolderStanding {
            held_by: jewel
                .get("held_by")
                .and_then(|v| v.as_str())
                .map(String::from),
            last_run_at: jewel.get("last_run_at").and_then(|v| v.as_u64()),
            current: jewel.get("holder_copy_current").and_then(|v| v.as_bool()),
        }
    }
}

fn clean_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(|c| c.is_control()) {
        return Err("Give this place a short name, like “backup drive”.".into());
    }
    Ok(name.to_string())
}

impl CopiesStore {
    fn save(&self, data: &Data) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let text = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
        write_private_file_atomic(path, format!("{text}\n")).map_err(|e| e.to_string())
    }

    pub fn add_place(
        &self,
        library: &str,
        name: &str,
        kind: &str,
        path: Option<&str>,
        now: u64,
    ) -> Result<Place, String> {
        if library_label(library).is_none() {
            return Err("That library is not one of the five.".into());
        }
        if kind != "backup_drive" && kind != "computer" {
            return Err("A copy lives on a backup drive or another computer.".into());
        }
        let name = clean_name(name)?;
        let path = path.map(str::trim).filter(|p| !p.is_empty());
        if kind == "backup_drive" && path.is_none() {
            return Err("Choose the folder on the backup drive that holds this copy.".into());
        }
        if let Some(path) = path {
            if !Path::new(path).is_absolute() {
                return Err("That folder needs its full address.".into());
            }
        }
        let mut data = self.inner.lock().expect("copies lock");
        if data
            .places
            .iter()
            .any(|p| p.library == library && p.name.eq_ignore_ascii_case(&name))
        {
            return Err("This library already has a copy with that name.".into());
        }
        let place = Place {
            id: format!("{library}-{}", data.places.len() as u64 + now),
            library: library.into(),
            name,
            kind: kind.into(),
            path: path.map(String::from),
            added_at: now,
        };
        data.places.push(place.clone());
        self.save(&data)?;
        Ok(place)
    }

    pub fn remove_place(&self, id: &str) -> Result<(), String> {
        let mut data = self.inner.lock().expect("copies lock");
        let before = data.places.len();
        data.places.retain(|p| p.id != id);
        if data.places.len() == before {
            return Err("No such copy.".into());
        }
        data.checks.remove(id);
        self.save(&data)
    }

    /// Another computer reporting how many files of a library it holds.
    pub fn check_in(
        &self,
        library: &str,
        name: &str,
        files_held: u64,
        expected: u64,
        now: u64,
    ) -> Result<(), String> {
        let mut data = self.inner.lock().expect("copies lock");
        let place = data
            .places
            .iter()
            .find(|p| {
                p.library == library
                    && p.kind == "computer"
                    && p.path.is_none()
                    && p.name.eq_ignore_ascii_case(name.trim())
            })
            .cloned()
            .ok_or("Add this computer as a copy first.")?;
        let state = if files_held >= expected {
            "current"
        } else {
            "behind"
        };
        data.checks.insert(
            place.id,
            Check {
                verified_at: now,
                state: state.into(),
                files_expected: expected,
                files_found: files_held.min(expected),
                reported: true,
            },
        );
        self.save(&data)
    }

    /// Verifies every named place against `sources` (library → tree
    /// on this computer) and stores the outcomes.
    pub fn verify_all(&self, sources: &HashMap<String, Tree>, now: u64) -> Result<(), String> {
        let mut data = self.inner.lock().expect("copies lock");
        let places = data.places.clone();
        for place in places {
            let Some(source) = sources.get(&place.library) else {
                continue;
            };
            match place.path.as_deref() {
                Some(path) => {
                    data.checks
                        .insert(place.id.clone(), compare(source, Path::new(path), now));
                }
                None => {
                    // A reporting computer: only its own report counts. An
                    // earlier report stays as it was; its age is shown.
                }
            }
        }
        self.save(&data)
    }

    fn snapshot(&self) -> (Vec<Place>, HashMap<String, Check>) {
        let data = self.inner.lock().expect("copies lock");
        (data.places.clone(), data.checks.clone())
    }

    /// The whole answer. `locals` maps library id → (files, bytes)
    /// for libraries set on this computer; `data` is always present.
    pub fn report(
        &self,
        locals: &BTreeMap<String, (u64, u64)>,
        holder: &HolderStanding,
        now: u64,
    ) -> Value {
        let (places, checks) = self.snapshot();
        let mut libraries = Vec::new();
        let mut last_any: Option<u64> = None;
        for (id, label) in LIBRARIES {
            let local = locals.get(*id);
            let named: Vec<&Place> = places.iter().filter(|p| p.library == *id).collect();
            if local.is_none() && named.is_empty() {
                continue;
            }
            let mut copies: Vec<Value> = Vec::new();
            if let Some((files, bytes)) = local {
                copies.push(json!({
                    "where": "This computer",
                    "kind": "this_computer",
                    "state": "current",
                    "counted": true,
                    "verified_at": now,
                    "files": files,
                    "bytes": bytes,
                    "words": "Here and readable right now.",
                }));
            }
            if *id == "data" {
                if let Some(holder_name) = &holder.held_by {
                    let (state, words, at) = match (holder.last_run_at, holder.current) {
                        (None, _) => (
                            "unverified",
                            "Not backed up yet — the first backup has not run.",
                            None,
                        ),
                        (Some(at), Some(true)) => (
                            "current",
                            "Up to date — sealed, so only you can read it.",
                            Some(at),
                        ),
                        (Some(at), Some(false)) => (
                            "behind",
                            "Behind — the last backup did not finish; it tries again on its own.",
                            Some(at),
                        ),
                        (Some(at), None) => (
                            "unverified",
                            "Not confirmed — the last backup has not been checked.",
                            Some(at),
                        ),
                    };
                    let stale = at
                        .map(|at| now.saturating_sub(at) > STALE_AFTER_SECONDS)
                        .unwrap_or(false);
                    let (state, words) = if state == "current" && stale {
                        ("stale", "Not checked for several days.")
                    } else {
                        (state, words)
                    };
                    copies.push(json!({
                        "where": format!("Held by {holder_name}"),
                        "kind": "holder",
                        "state": state,
                        "counted": state == "current",
                        "verified_at": at,
                        "words": words,
                    }));
                }
            }
            for place in named {
                let kind_label = if place.kind == "backup_drive" {
                    "backup_drive"
                } else {
                    "computer"
                };
                let (state, words, at, found, expected, reported) = match checks.get(&place.id) {
                    None => (
                        "unverified",
                        "Never checked yet.".to_string(),
                        None,
                        None,
                        None,
                        false,
                    ),
                    Some(check) => {
                        let stale = now.saturating_sub(check.verified_at) > STALE_AFTER_SECONDS;
                        let (state, words) = match check.state.as_str() {
                            "unreachable" => (
                                "unreachable",
                                "Can't be reached right now — is it plugged in?".to_string(),
                            ),
                            "behind" => (
                                "behind",
                                format!(
                                    "Behind — {} of {} files are there.",
                                    check.files_found, check.files_expected
                                ),
                            ),
                            _ if stale => (
                                "stale",
                                "Was complete, but not checked for several days.".to_string(),
                            ),
                            _ if check.reported => (
                                "current",
                                "Complete, as reported by that computer.".to_string(),
                            ),
                            _ => ("current", "Complete — every file matches.".to_string()),
                        };
                        (
                            state,
                            words,
                            Some(check.verified_at),
                            Some(check.files_found),
                            Some(check.files_expected),
                            check.reported,
                        )
                    }
                };
                copies.push(json!({
                    "id": place.id,
                    "where": place.name,
                    "kind": kind_label,
                    "state": state,
                    "counted": state == "current",
                    "verified_at": at,
                    "files_found": found,
                    "files_expected": expected,
                    "reported": reported,
                    "words": words,
                }));
            }
            let confirmed = copies.iter().filter(|c| c["counted"] == true).count();
            let verified: Vec<u64> = copies
                .iter()
                .filter_map(|c| c["verified_at"].as_u64())
                .collect();
            let oldest = verified.iter().copied().min();
            if let Some(newest) = verified.iter().copied().max() {
                last_any = Some(last_any.map_or(newest, |l: u64| l.max(newest)));
            }
            libraries.push(json!({
                "id": id,
                "label": label,
                "copies": copies,
                "confirmed": confirmed,
                "total": copies.len(),
                "oldest_check_at": oldest,
            }));
        }
        json!({ "libraries": libraries, "checked_at": last_any, "now": now })
    }
}

pub fn stats(tree: &Tree) -> (u64, u64) {
    (tree.len() as u64, tree.values().sum())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> CopiesStore {
        CopiesStore {
            path: None,
            inner: Mutex::new(Data::default()),
        }
    }

    fn holder(last: Option<u64>, current: Option<bool>) -> HolderStanding {
        HolderStanding {
            held_by: Some("knight".into()),
            last_run_at: last,
            current,
        }
    }

    fn data_copies(report: &Value) -> Vec<Value> {
        report["libraries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["id"] == "data")
            .unwrap()["copies"]
            .as_array()
            .unwrap()
            .clone()
    }

    #[test]
    fn holder_copy_is_counted_only_when_current_and_recent() {
        let locals: BTreeMap<String, (u64, u64)> = [("data".to_string(), (3, 30))].into();
        let now = 10_000_000;
        let s = store();
        let r = s.report(&locals, &holder(Some(now - 60), Some(true)), now);
        assert_eq!(data_copies(&r)[1]["state"], "current");
        assert_eq!(r["libraries"][0]["confirmed"], 2);
        let r = s.report(&locals, &holder(Some(now - 60), Some(false)), now);
        assert_eq!(data_copies(&r)[1]["state"], "behind");
        let r = s.report(&locals, &holder(None, None), now);
        assert_eq!(data_copies(&r)[1]["state"], "unverified");
        assert_eq!(r["libraries"][0]["confirmed"], 1);
        let r = s.report(
            &locals,
            &holder(Some(now - STALE_AFTER_SECONDS - 5), Some(true)),
            now,
        );
        assert_eq!(data_copies(&r)[1]["state"], "stale");
        assert_eq!(data_copies(&r)[1]["counted"], false);
    }

    #[test]
    fn an_old_complete_check_goes_stale_and_leaves_the_count() {
        let s = store();
        let place = s
            .add_place("data", "drive", "backup_drive", Some("/mnt/x"), 100)
            .unwrap();
        s.inner.lock().unwrap().checks.insert(
            place.id,
            Check {
                verified_at: 100,
                state: "current".into(),
                files_expected: 1,
                files_found: 1,
                reported: false,
            },
        );
        let locals: BTreeMap<String, (u64, u64)> = [("data".to_string(), (1, 1))].into();
        let none = HolderStanding {
            held_by: None,
            last_run_at: None,
            current: None,
        };
        let fresh = s.report(&locals, &none, 200);
        assert_eq!(fresh["libraries"][0]["confirmed"], 2);
        let late = s.report(&locals, &none, 100 + STALE_AFTER_SECONDS + 1);
        assert_eq!(late["libraries"][0]["confirmed"], 1);
        assert_eq!(data_copies(&late)[1]["state"], "stale");
    }

    #[test]
    fn plain_refusals() {
        let s = store();
        assert!(s.add_place("videos", "x", "computer", None, 1).is_err());
        assert!(s.add_place("data", "  ", "computer", None, 1).is_err());
        assert!(
            s.add_place("data", "d", "backup_drive", Some("relative"), 1)
                .is_err()
        );
        s.add_place("data", "d", "computer", None, 1).unwrap();
        assert!(s.add_place("data", "D", "computer", None, 2).is_err());
    }
}
