//! THE GROUPINGS — a member's own named groups inside the
//! three stack spaces (Modules Plan Part 1 §4 + Part 4 Wave 2,
//! founder-approved 2026-12-01).
//!
//! A space can hold a small stack the member flips through by
//! hand. Beyond the hung kit and the home room, a stack's cards
//! are the member's own groupings: ALL-APPS groups (space 30 —
//! named groups of installed apps), PLAY collections (space 3 —
//! named collections over the Play table), and PHOTOS albums
//! (space 7 — named albums over the member's photos). Each
//! grouping is one stack card. The ARRANGEMENT carries only the
//! order the member stacked the grouping ids in (see
//! `crate::arrangement`); the groupings themselves — name and
//! members — live HERE, in `groupings.json` in the state dir
//! (0600, tmp+rename through the atomic private-file helper —
//! the planner/wall idiom), one list per member. Because it
//! rests in the state dir, the member backup's recursive walk
//! of that dir carries it sealed with the rest of the member's
//! world, exactly like the arrangement. NO new transport.
//!
//! A grouping's `items` are plain names as the member typed
//! them: an app's name or desktop-file path for space 30, a
//! game's title (or its Play entry id) for space 3, a photo's
//! path or name for space 7. The store does not pretend to
//! resolve them — the faces match them against what the app
//! honestly enumerates, and an item that matches nothing is
//! shown as standing unmatched, never silently dropped and
//! never invented into a match.
//!
//! FAMILY: groupings are the member's own private data, like
//! the planner's lists — there is deliberately no family gate
//! on a member's own groupings (the planner precedent). What a
//! child's butterfly may STACK is the arrangement's business,
//! and a child's arrangement is written by their parent
//! through the family road, as always.

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const GROUPINGS_FILE: &str = "groupings.json";

/// The spaces a grouping can belong to: 3 Play, 7 Photos,
/// 30 All-Apps. The same set as the arrangement's STACK_SPACES.
pub const GROUPING_SPACES: [u32; 3] = [3, 7, 30];

pub const MAX_GROUPINGS_PER_MEMBER: usize = 64;
pub const MAX_GROUPING_ITEMS: usize = 200;

/// One named grouping: one stack card inside its space.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Grouping {
    pub id: String,
    pub space: u32,
    pub name: String,
    #[serde(default)]
    pub items: Vec<String>,
}

fn grouping_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Validate one grouping whole, in plain sentences.
pub fn validate_grouping(grouping: &Grouping) -> AppResult<()> {
    if !GROUPING_SPACES.contains(&grouping.space) {
        return Err(
            "Groupings live in Play (3), Photos (7), and All-Apps (30). Nothing was saved."
                .to_string(),
        );
    }
    if !grouping_id_ok(&grouping.id) {
        return Err("A grouping needs a plain name for its card. Nothing was saved.".to_string());
    }
    let name = grouping.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err("A grouping needs a name, up to 80 letters. Nothing was saved.".to_string());
    }
    if grouping.items.len() > MAX_GROUPING_ITEMS {
        return Err(format!(
            "One grouping holds at most {MAX_GROUPING_ITEMS} things. Nothing was saved."
        ));
    }
    for item in &grouping.items {
        if item.trim().is_empty() || item.len() > 512 {
            return Err(
                "Every thing in a grouping needs its name, in plain letters. Nothing was saved."
                    .to_string(),
            );
        }
    }
    Ok(())
}

/// The grouping as the roads answer it.
pub fn grouping_json(grouping: &Grouping) -> serde_json::Value {
    serde_json::to_value(grouping).unwrap_or(serde_json::Value::Null)
}

#[derive(Default, Deserialize, Serialize)]
struct GroupingsData {
    #[serde(default)]
    members: BTreeMap<String, Vec<Grouping>>,
}

/// File-backed store for the groupings: one snapshot file in
/// the state dir, the planner/wall discipline.
pub struct GroupingStore {
    path: PathBuf,
    inner: Mutex<GroupingsData>,
}

pub fn load_grouping_store(base_dir: Option<&Path>) -> AppResult<GroupingStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    GroupingStore::load_from_path(dir.join(GROUPINGS_FILE))
}

impl GroupingStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: GroupingsData = if path.exists() {
            let bytes = crate::state_seal::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the groupings store: {error}"))?
        } else {
            GroupingsData::default()
        };
        Ok(Self {
            path,
            inner: Mutex::new(data),
        })
    }

    fn save(&self, data: &GroupingsData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the groupings store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// The member's own groupings, in the order they made them.
    pub fn for_member(&self, member: &str) -> Vec<Grouping> {
        let data = self.inner.lock().expect("groupings store lock");
        data.members.get(member).cloned().unwrap_or_default()
    }

    /// Save one grouping (a new one stands at the end of the
    /// member's list; a standing one is replaced in place).
    /// Validated whole before anything is saved.
    pub fn save_grouping(&self, member: &str, grouping: Grouping) -> AppResult<Vec<Grouping>> {
        validate_grouping(&grouping)?;
        let mut data = self.inner.lock().expect("groupings store lock");
        let list = data.members.entry(member.to_string()).or_default();
        if let Some(slot) = list.iter_mut().find(|g| g.id == grouping.id) {
            *slot = grouping;
        } else {
            if list.len() >= MAX_GROUPINGS_PER_MEMBER {
                return Err(format!(
                    "One member keeps at most {MAX_GROUPINGS_PER_MEMBER} groupings. Nothing was saved."
                ));
            }
            list.push(grouping);
        }
        let mine = list.clone();
        self.save(&data)?;
        Ok(mine)
    }

    /// Take one grouping away. The arrangement's stack keeps
    /// the id; the face skips a card whose grouping is gone,
    /// in words — removing a grouping never breaks a butterfly.
    pub fn remove_grouping(&self, member: &str, id: &str) -> AppResult<Vec<Grouping>> {
        let mut data = self.inner.lock().expect("groupings store lock");
        let list = data.members.entry(member.to_string()).or_default();
        let before = list.len();
        list.retain(|g| g.id != id);
        if list.len() == before {
            return Err("No grouping by that name stands here.".to_string());
        }
        let mine = list.clone();
        self.save(&data)?;
        Ok(mine)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grouping(id: &str, space: u32) -> Grouping {
        Grouping {
            id: id.to_string(),
            space,
            name: format!("Grouping {id}"),
            items: vec!["one".to_string(), "two".to_string()],
        }
    }

    fn store() -> (tempfile::TempDir, GroupingStore) {
        let dir = tempfile::tempdir().expect("temp dir");
        let store =
            GroupingStore::load_from_path(dir.path().join(GROUPINGS_FILE)).expect("store loads");
        (dir, store)
    }

    #[test]
    fn save_read_round_trip_and_reload() {
        let (_dir, store) = store();
        store
            .save_grouping("lab-knight", grouping("album-trip", 7))
            .expect("save");
        store
            .save_grouping("lab-knight", grouping("grp-games", 30))
            .expect("save");
        let mine = store.for_member("lab-knight");
        assert_eq!(mine.len(), 2);
        assert_eq!(mine[0].id, "album-trip");
        assert_eq!(store.for_member("nobody"), Vec::new());
        let reloaded =
            GroupingStore::load_from_path(_dir.path().join(GROUPINGS_FILE)).expect("reload");
        assert_eq!(reloaded.for_member("lab-knight"), mine);
    }

    #[test]
    fn a_save_replaces_in_place_and_a_remove_takes_it_away() {
        let (_dir, store) = store();
        store
            .save_grouping("lab-knight", grouping("col-faves", 3))
            .expect("save");
        let mut renamed = grouping("col-faves", 3);
        renamed.name = "Favourites".to_string();
        let mine = store.save_grouping("lab-knight", renamed).expect("replace");
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].name, "Favourites");
        let mine = store
            .remove_grouping("lab-knight", "col-faves")
            .expect("remove");
        assert!(mine.is_empty());
        assert!(store.remove_grouping("lab-knight", "col-faves").is_err());
    }

    #[test]
    fn a_bad_grouping_is_refused_whole() {
        let (_dir, store) = store();
        assert!(
            store.save_grouping("lab-knight", grouping("x", 9)).is_err(),
            "space 9 holds no groupings"
        );
        let mut bad = grouping("bad id!", 7);
        assert!(store.save_grouping("lab-knight", bad.clone()).is_err());
        bad.id = "ok-id".to_string();
        bad.name = "   ".to_string();
        assert!(store.save_grouping("lab-knight", bad).is_err());
        assert!(
            store.for_member("lab-knight").is_empty(),
            "nothing half-saved"
        );
    }
}
