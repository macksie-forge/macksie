//! The Dark Side — the far room of the Centre (space 33,
//! Heaven and Hell), where the Table casts what is lawful but
//! flagged: content a panel weighed and would not keep in the
//! open, and would not destroy either. It stands behind the
//! shipped gates, and the gates are the whole law of the room:
//!
//! - DEFAULT OFF: a member who has not spoken the adult
//!   preference (the Sanctuary feed preferences, the same gate
//!   Ivy's adult clips stand behind — see `routes::ivy`'s
//!   `adult_ok`) finds the room dark: no items, no words.
//! - ADULT OPT-IN: only a member whose own preference lifts
//!   the veil sees the room lit.
//! - CHILDREN HARD-BLOCKED: a family/kid-class account, and a
//!   linked child account, never see the room at all — the
//!   road answers them exactly as it answers for a room that
//!   does not exist, whatever their preferences say. The gate
//!   is read in `routes::centre`, on every road, every time.
//!
//! What stands here is MARKED RED: every item carries its
//! `marked_red` stamp on its face, so no one mistakes where
//! they are standing or what they are reading.
//!
//! Targeted harassment is still moderated even here: an item
//! standing in this room may be flagged like any other words
//! (see `routes::centre`), the flag opens a case at the Table
//! like any other, and a remove verdict on that case takes the
//! item out of this room too — with the ground of illegality,
//! out of the world whole (see `routes::table`).
//!
//! Illegal-category content is NEVER cast here. A cast verdict
//! names no ground, and the Hunt's cases — whose ground is
//! illegality and no other — cannot be cast at all (see
//! `crate::table`). What the law forbids is removed, not
//! relocated.
//!
//! Persistence mirrors `table.rs`: one JSON file in the state
//! dir (`darkside.json`), a `Mutex`-guarded in-memory copy,
//! mode 0600, rewritten whole on each change.

use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

/// What kind of words stand in the room: a Talk message, an
/// Ivy clip (its title stands for it; the clip itself stays
/// held in the Ivy store, and this room is the only face that
/// names it), or an Ivy comment (its words, snapshotted).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DarkKind {
    Talk,
    IvyClip,
    IvyComment,
}

impl DarkKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Talk => "talk",
            Self::IvyClip => "ivy_clip",
            Self::IvyComment => "ivy_comment",
        }
    }
}

/// One thing cast to the Dark Side: the words (or, for a clip,
/// its title), who spoke them, the case that cast them, and
/// the red mark every cast thing wears. A removed item keeps
/// its record with `removed` standing — the room's own memory
/// of what was taken out of it — but it is never listed again;
/// an item purged for illegality leaves no record at all (see
/// [`DarkSideStore::purge_for_case`]).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct DarkItem {
    pub id: u64,
    pub kind: DarkKind,
    /// The words' own id in their home store: the Talk message
    /// number as words, the clip's video id, the comment's id.
    pub source_id: String,
    /// The member who spoke the words.
    pub author: String,
    /// The words themselves (a clip's title, for a clip).
    pub body: String,
    /// Cast content is explicit by the verdict that sent it
    /// here, and wears the red mark on its face. Always true
    /// on a standing item; the field is on the record so the
    /// faces never guess.
    pub marked_red: bool,
    /// The Table case whose verdict cast these words here.
    pub case_id: u64,
    pub cast_at_unix: u64,
    /// Taken out of the room by a later remove verdict: kept
    /// on the record, withheld from every listing.
    #[serde(default, skip_serializing_if = "is_false")]
    pub removed: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Default, Deserialize, Serialize)]
struct DarkSideFile {
    next_id: u64,
    items: Vec<DarkItem>,
}

/// File-backed store for the Dark Side room: what was cast,
/// what still stands, what was taken out.
pub struct DarkSideStore {
    path: PathBuf,
    file: Mutex<DarkSideFile>,
}

pub fn load_darkside_store(base_dir: Option<&Path>) -> AppResult<DarkSideStore> {
    let path = crate::paths::state_dir(base_dir)?.join("darkside.json");
    DarkSideStore::load_from_path(path)
}

impl DarkSideStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let file = load_json::<DarkSideFile>(&path)?;
        Ok(Self {
            path,
            file: Mutex::new(file),
        })
    }

    fn save(&self, file: &DarkSideFile) -> AppResult<()> {
        save_json(&self.path, file)
    }

    /// Cast words into the room: the verdict's execution, in
    /// `routes::table`. One standing item per case — casting
    /// the same case's words twice is the same item.
    pub fn cast(
        &self,
        kind: DarkKind,
        source_id: &str,
        author: &str,
        body: &str,
        case_id: u64,
        now: u64,
    ) -> AppResult<DarkItem> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Dark Side lock failed".to_string())?;
        if let Some(item) = file
            .items
            .iter()
            .find(|item| item.case_id == case_id && !item.removed)
        {
            return Ok(item.clone());
        }
        let id = if file.next_id == 0 { 1 } else { file.next_id };
        let item = DarkItem {
            id,
            kind,
            source_id: source_id.to_string(),
            author: author.to_string(),
            body: body.to_string(),
            marked_red: true,
            case_id,
            cast_at_unix: now,
            removed: false,
        };
        file.items.push(item.clone());
        file.next_id = id + 1;
        self.save(&file)?;
        Ok(item)
    }

    /// Everything standing in the room, oldest cast first.
    /// Removed items are never listed.
    pub fn standing(&self) -> AppResult<Vec<DarkItem>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Dark Side lock failed".to_string())?;
        Ok(file
            .items
            .iter()
            .filter(|item| !item.removed)
            .cloned()
            .collect())
    }

    /// One standing item by its room number.
    pub fn item(&self, id: u64) -> AppResult<Option<DarkItem>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Dark Side lock failed".to_string())?;
        Ok(file
            .items
            .iter()
            .find(|item| item.id == id && !item.removed)
            .cloned())
    }

    /// The standing item that holds one source's words, if
    /// the words stand in this room — the verdict executions
    /// ask this to know whether a removal or a purge must
    /// reach into the room too.
    pub fn standing_for_source(
        &self,
        kind: DarkKind,
        source_id: &str,
    ) -> AppResult<Option<DarkItem>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Dark Side lock failed".to_string())?;
        Ok(file
            .items
            .iter()
            .find(|item| item.kind == kind && item.source_id == source_id && !item.removed)
            .cloned())
    }

    /// Take a source's standing item out of the room (a remove
    /// verdict on words that stood here): the record stays,
    /// marked; the listing forgets it. Answers whether an item
    /// stood to be taken.
    pub fn mark_removed_for_source(&self, kind: DarkKind, source_id: &str) -> AppResult<bool> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Dark Side lock failed".to_string())?;
        let mut took = false;
        for item in file.items.iter_mut() {
            if item.kind == kind && item.source_id == source_id && !item.removed {
                item.removed = true;
                took = true;
            }
        }
        if took {
            self.save(&file)?;
        }
        Ok(took)
    }

    /// Take one source's standing item out of the record
    /// WHOLE — the same purge, addressed by the words
    /// themselves (a Hunt verdict on words an earlier case
    /// cast: the case that cast them is not the case that
    /// condemns them, but the words go all the same).
    pub fn purge_for_source(&self, kind: DarkKind, source_id: &str) -> AppResult<bool> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Dark Side lock failed".to_string())?;
        let before = file.items.len();
        file.items
            .retain(|item| !(item.kind == kind && item.source_id == source_id));
        let took = file.items.len() != before;
        if took {
            self.save(&file)?;
        }
        Ok(took)
    }

    /// Take one case's item out of the record WHOLE — the
    /// illegality purge: what the law forbids exists nowhere
    /// afterwards, not even as this room's memory. Answers
    /// whether an item stood to be purged.
    pub fn purge_for_case(&self, case_id: u64) -> AppResult<bool> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Dark Side lock failed".to_string())?;
        let before = file.items.len();
        file.items.retain(|item| item.case_id != case_id);
        let took = file.items.len() != before;
        if took {
            self.save(&file)?;
        }
        Ok(took)
    }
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
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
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

    fn store() -> (tempfile::TempDir, DarkSideStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = DarkSideStore::load_from_path(dir.path().join("darkside.json")).expect("load");
        (dir, store)
    }

    #[test]
    fn cast_words_stand_marked_red_and_list_in_order() {
        let (_dir, store) = store();
        let first = store
            .cast(DarkKind::Talk, "7", "ana", "lawful but flagged", 3, 100)
            .expect("cast");
        let second = store
            .cast(DarkKind::IvyComment, "c-9", "bob", "spicy words", 4, 200)
            .expect("cast");
        assert!(first.marked_red && second.marked_red);
        let standing = store.standing().expect("standing");
        assert_eq!(standing.len(), 2);
        assert_eq!(standing[0].id, first.id);
        assert_eq!(standing[1].kind, DarkKind::IvyComment);
        // Casting the same case again is the same item.
        let again = store
            .cast(DarkKind::Talk, "7", "ana", "lawful but flagged", 3, 300)
            .expect("cast again");
        assert_eq!(again.id, first.id);
        assert_eq!(store.standing().expect("standing").len(), 2);
    }

    #[test]
    fn a_remove_takes_words_out_of_the_room_but_keeps_the_record() {
        let (_dir, store) = store();
        store
            .cast(DarkKind::Talk, "7", "ana", "harassing words", 3, 100)
            .expect("cast");
        assert!(
            store
                .mark_removed_for_source(DarkKind::Talk, "7")
                .expect("remove")
        );
        assert!(store.standing().expect("standing").is_empty());
        assert!(store.item(1).expect("item").is_none());
        // A second taking finds nothing standing.
        assert!(
            !store
                .mark_removed_for_source(DarkKind::Talk, "7")
                .expect("remove again")
        );
    }

    #[test]
    fn a_purge_leaves_no_record_at_all() {
        let (dir, store) = store();
        store
            .cast(DarkKind::Talk, "7", "ana", "forbidden words", 3, 100)
            .expect("cast");
        assert!(store.purge_for_case(3).expect("purge"));
        assert!(store.standing().expect("standing").is_empty());
        let raw = fs::read_to_string(dir.path().join("darkside.json")).expect("read file");
        assert!(
            !raw.contains("forbidden words"),
            "purged words survive in the file: {raw}"
        );
    }
}
