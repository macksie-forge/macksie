//! TEDDY QUEST — Scarlett's shelf (TEDDY-QUEST.md §8, slice 1):
//! the catalog game in its first, private shape. A member
//! photographs a real thing, gives it a name and a story, and
//! it stands on their shelf. Slice 1 is PRIVATE/FAMILY ONLY:
//! a specimen is visible to its owner and to the owner's
//! family circle, and to no one else. There is no public road
//! of any kind, no Table gate (slice 3), and no kind-tree
//! (slice 2).
//!
//! The photo itself is the Library's: the app uploads it
//! through the library upload road (EXIF stripped at the door
//! there) and catalogs the landed photo here by its pictures-
//! shelf path. This store keeps only the record — dropping a
//! specimen never touches the photo.
//!
//! The record adopts the stuffies README shape: a name and a
//! story, where the story carries the thing's personality and
//! backstory. A specimen may also carry a portrait ask
//! (`portrait_state` "none" | "queued") — slice 1 only queues
//! the ask and remembers when it was made; the portrait work
//! itself is named here, not built.
//!
//! Storage follows the wall/planner idiom: the shelf rests in
//! `teddy.json` in the state dir (0600, tmp+rename through the
//! atomic private-file helper), held behind a Mutex.

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const TEDDY_FILE: &str = "teddy.json";

/// The one no-oracle sentence: an unknown id and another
/// member's id answer exactly the same words, so the roads
/// never say whether a thing stands in someone else's
/// collection.
pub const NO_SUCH_SPECIMEN: &str = "No such thing stands in your collection.";

pub const NAME_MAX_CHARS: usize = 120;
pub const STORY_MAX_CHARS: usize = 2000;

/// One cataloged thing standing on a member's shelf.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Specimen {
    pub id: String,
    pub owner: String,
    /// The photo's path on the Library's pictures shelf.
    pub photo_path: String,
    pub name: String,
    /// The thing's story: its personality and backstory.
    pub story: String,
    pub cataloged_at: u64,
    /// "none" | "queued" — the portrait ask, as it stands.
    pub portrait_state: String,
    #[serde(default)]
    pub portrait_queued_at: Option<u64>,
}

#[derive(Default, Deserialize, Serialize)]
struct TeddyData {
    #[serde(default)]
    specimens: Vec<Specimen>,
}

/// A specimen as the Teddy roads show it: the record's own
/// words, with the portrait ask nested as its own small shape.
pub fn specimen_json(specimen: &Specimen) -> Value {
    json!({
        "id": specimen.id,
        "owner": specimen.owner,
        "name": specimen.name,
        "story": specimen.story,
        "photo_path": specimen.photo_path,
        "cataloged_at": specimen.cataloged_at,
        "portrait": {
            "state": specimen.portrait_state,
            "queued_at": specimen.portrait_queued_at,
        },
    })
}

fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The name law, shared by catalog and edit: a thing needs its
/// name first, and a name is a few words. Answers the trimmed
/// name as it will stand.
fn valid_name(name: &str) -> AppResult<String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("A thing needs its name first.".to_string());
    }
    if name.chars().count() > NAME_MAX_CHARS {
        return Err("That name is too long. A name is a few words.".to_string());
    }
    Ok(name)
}

/// The story law, shared by catalog and edit: the story may
/// be long, but it tells the heart of it.
fn valid_story(story: &str) -> AppResult<String> {
    if story.chars().count() > STORY_MAX_CHARS {
        return Err("That story is too long. Tell the heart of it.".to_string());
    }
    Ok(story.to_string())
}

/// File-backed store for Teddy Quest: one snapshot file, the
/// wall/planner discipline.
pub struct TeddyStore {
    path: PathBuf,
    inner: Mutex<TeddyData>,
}

pub fn load_teddy_store(base_dir: Option<&Path>) -> AppResult<TeddyStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    TeddyStore::load_from_path(dir.join(TEDDY_FILE))
}

impl TeddyStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: TeddyData = if path.exists() {
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the teddy store: {error}"))?
        } else {
            TeddyData::default()
        };
        Ok(Self {
            path,
            inner: Mutex::new(data),
        })
    }

    fn save(&self, data: &TeddyData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the teddy store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// Catalog a thing onto the owner's shelf: name it, tell
    /// its story, and it stands. One photo stands once per
    /// owner — cataloging the same photo again refuses, naming
    /// the specimen that already stands there. (That the photo
    /// truly stands on the pictures shelf is the routes layer's
    /// check, made against the Library before this is called.)
    pub fn catalog(
        &self,
        owner: &str,
        photo_path: &str,
        name: &str,
        story: &str,
        now: u64,
    ) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let name = valid_name(name)?;
        let story = valid_story(story)?;
        let photo_path = photo_path.trim().to_string();
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        if let Some(existing) = data
            .specimens
            .iter()
            .find(|specimen| specimen.owner == owner && specimen.photo_path == photo_path)
        {
            return Err(format!(
                "That photo already stands in your collection as {}.",
                existing.name
            ));
        }
        let specimen = Specimen {
            id: Uuid::new_v4().to_string(),
            owner,
            photo_path,
            name,
            story,
            cataloged_at: now,
            portrait_state: "none".to_string(),
            portrait_queued_at: None,
        };
        data.specimens.push(specimen.clone());
        self.save(&data)?;
        Ok(specimen)
    }

    /// The shelf as one member sees it: their own specimens
    /// and their family circle's, newest first. Everyone else's
    /// shelf does not exist from here.
    pub fn visible(&self, viewer: &str, circle: &[String]) -> AppResult<Vec<Specimen>> {
        let viewer = normalize(viewer);
        let circle: Vec<String> = circle.iter().map(|name| normalize(name)).collect();
        let data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let mut shown: Vec<Specimen> = data
            .specimens
            .iter()
            .filter(|specimen| {
                specimen.owner == viewer || circle.iter().any(|name| name == &specimen.owner)
            })
            .cloned()
            .collect();
        // Newest first; the sort is stable, so specimens that
        // share a moment keep their catalog order.
        shown.sort_by(|a, b| b.cataloged_at.cmp(&a.cataloged_at));
        Ok(shown)
    }

    /// Find one of the owner's own specimens, or refuse with
    /// the one no-oracle sentence — an unknown id and another
    /// member's id are the same answer.
    fn own<'a>(data: &'a mut TeddyData, owner: &str, id: &str) -> AppResult<&'a mut Specimen> {
        data.specimens
            .iter_mut()
            .find(|specimen| specimen.id == id && specimen.owner == owner)
            .ok_or_else(|| NO_SUCH_SPECIMEN.to_string())
    }

    /// Rename a thing and retell its story. Owner only; the
    /// same name and story laws as cataloging.
    pub fn edit(
        &self,
        owner: &str,
        id: &str,
        name: &str,
        story: &str,
    ) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let name = valid_name(name)?;
        let story = valid_story(story)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let specimen = Self::own(&mut data, &owner, id)?;
        specimen.name = name;
        specimen.story = story;
        let specimen = specimen.clone();
        self.save(&data)?;
        Ok(specimen)
    }

    /// Ask for the thing's portrait. Owner only. Idempotent:
    /// a thing already queued answers as it stands, keeping
    /// the first moment it was queued.
    pub fn queue_portrait(&self, owner: &str, id: &str, now: u64) -> AppResult<Specimen> {
        let owner = normalize(owner);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let specimen = Self::own(&mut data, &owner, id)?;
        if specimen.portrait_state != "queued" {
            specimen.portrait_state = "queued".to_string();
            specimen.portrait_queued_at = Some(now);
        }
        let specimen = specimen.clone();
        self.save(&data)?;
        Ok(specimen)
    }

    /// Take a thing off the shelf. Owner only. Only the record
    /// goes — the photo is the Library's and is never touched.
    pub fn drop(&self, owner: &str, id: &str) -> AppResult<()> {
        let owner = normalize(owner);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Teddy lock failed".to_string())?;
        let before = data.specimens.len();
        data.specimens
            .retain(|specimen| !(specimen.id == id && specimen.owner == owner));
        if data.specimens.len() == before {
            return Err(NO_SUCH_SPECIMEN.to_string());
        }
        self.save(&data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn store() -> (tempfile::TempDir, TeddyStore) {
        let dir = tempdir().expect("tempdir");
        let store =
            TeddyStore::load_from_path(dir.path().join("teddy.json")).expect("teddy store");
        (dir, store)
    }

    #[test]
    fn catalog_stands_a_specimen_on_the_shelf() {
        let (_dir, store) = store();
        let specimen = store
            .catalog(
                "scarlett",
                "teddy.jpg",
                "  Sir Buttons  ",
                "A bear of great dignity.",
                100,
            )
            .expect("catalog");
        assert_eq!(specimen.owner, "scarlett");
        assert_eq!(specimen.name, "Sir Buttons");
        assert_eq!(specimen.story, "A bear of great dignity.");
        assert_eq!(specimen.photo_path, "teddy.jpg");
        assert_eq!(specimen.cataloged_at, 100);
        assert_eq!(specimen.portrait_state, "none");
        assert_eq!(specimen.portrait_queued_at, None);
        assert!(!specimen.id.is_empty());
        let shown = specimen_json(&specimen);
        assert_eq!(shown["name"], "Sir Buttons");
        assert_eq!(shown["portrait"]["state"], "none");
        assert_eq!(shown["portrait"]["queued_at"], Value::Null);
        let visible = store.visible("scarlett", &[]).expect("visible");
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, specimen.id);
    }

    #[test]
    fn catalog_refuses_in_plain_words() {
        let (_dir, store) = store();
        // No name at all — and a name of only spaces is no name.
        assert_eq!(
            store
                .catalog("scarlett", "a.jpg", "", "story", 1)
                .expect_err("must refuse"),
            "A thing needs its name first."
        );
        assert_eq!(
            store
                .catalog("scarlett", "a.jpg", "   ", "story", 1)
                .expect_err("must refuse"),
            "A thing needs its name first."
        );
        // A name past the cap.
        let long_name = "n".repeat(NAME_MAX_CHARS + 1);
        assert_eq!(
            store
                .catalog("scarlett", "a.jpg", &long_name, "story", 1)
                .expect_err("must refuse"),
            "That name is too long. A name is a few words."
        );
        // A name exactly at the cap stands.
        let at_cap = "n".repeat(NAME_MAX_CHARS);
        store
            .catalog("scarlett", "a.jpg", &at_cap, "story", 1)
            .expect("at the cap stands");
        // A story past the cap.
        let long_story = "s".repeat(STORY_MAX_CHARS + 1);
        assert_eq!(
            store
                .catalog("scarlett", "b.jpg", "Name", &long_story, 1)
                .expect_err("must refuse"),
            "That story is too long. Tell the heart of it."
        );
        // Only the at-cap specimen ever stood.
        assert_eq!(store.visible("scarlett", &[]).expect("visible").len(), 1);
    }

    #[test]
    fn the_same_photo_stands_once_and_the_refusal_names_it() {
        let (_dir, store) = store();
        store
            .catalog("scarlett", "teddy.jpg", "Sir Buttons", "story", 1)
            .expect("catalog");
        assert_eq!(
            store
                .catalog("scarlett", "teddy.jpg", "Another Name", "story", 2)
                .expect_err("must refuse"),
            "That photo already stands in your collection as Sir Buttons."
        );
        // Another member may catalog the same photo path on
        // their own shelf — the rule is per owner.
        store
            .catalog("maxwell", "teddy.jpg", "Buttons, Esq.", "story", 2)
            .expect("another owner's shelf is their own");
    }

    #[test]
    fn visible_shows_own_and_circle_newest_first_and_hides_strangers() {
        let (_dir, store) = store();
        store
            .catalog("scarlett", "a.jpg", "First", "s", 100)
            .expect("catalog");
        store
            .catalog("maxwell", "b.jpg", "Second", "s", 200)
            .expect("catalog");
        store
            .catalog("stranger", "c.jpg", "Hidden", "s", 300)
            .expect("catalog");
        store
            .catalog("scarlett", "d.jpg", "Third", "s", 400)
            .expect("catalog");
        let circle = vec!["maxwell".to_string()];
        let shown = store.visible("scarlett", &circle).expect("visible");
        let names: Vec<&str> = shown.iter().map(|specimen| specimen.name.as_str()).collect();
        assert_eq!(names, vec!["Third", "Second", "First"]);
        // The stranger sees only their own shelf.
        let shown = store.visible("stranger", &[]).expect("visible");
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].name, "Hidden");
    }

    #[test]
    fn edit_is_owner_only_with_one_sentence_for_unknown_and_foreign() {
        let (_dir, store) = store();
        let specimen = store
            .catalog("scarlett", "a.jpg", "Old Name", "old story", 1)
            .expect("catalog");
        let edited = store
            .edit("scarlett", &specimen.id, "New Name", "new story")
            .expect("edit");
        assert_eq!(edited.name, "New Name");
        assert_eq!(edited.story, "new story");
        // An unknown id and another member's id answer the
        // same sentence — no oracle.
        assert_eq!(
            store
                .edit("scarlett", "no-such-id", "Name", "story")
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(
            store
                .edit("maxwell", &specimen.id, "Name", "story")
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        // The edit laws are the catalog laws.
        assert_eq!(
            store
                .edit("scarlett", &specimen.id, "  ", "story")
                .expect_err("must refuse"),
            "A thing needs its name first."
        );
        // And the standing record never moved under the refusals.
        let shown = store.visible("scarlett", &[]).expect("visible");
        assert_eq!(shown[0].name, "New Name");
    }

    #[test]
    fn portrait_queue_is_idempotent_and_keeps_the_first_moment() {
        let (_dir, store) = store();
        let specimen = store
            .catalog("scarlett", "a.jpg", "Sir Buttons", "s", 1)
            .expect("catalog");
        let queued = store
            .queue_portrait("scarlett", &specimen.id, 500)
            .expect("queue");
        assert_eq!(queued.portrait_state, "queued");
        assert_eq!(queued.portrait_queued_at, Some(500));
        let again = store
            .queue_portrait("scarlett", &specimen.id, 900)
            .expect("queue again");
        assert_eq!(again.portrait_state, "queued");
        assert_eq!(again.portrait_queued_at, Some(500));
        assert_eq!(
            store
                .queue_portrait("maxwell", &specimen.id, 1000)
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(
            store
                .queue_portrait("scarlett", "no-such-id", 1000)
                .expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
    }

    #[test]
    fn drop_removes_only_that_record() {
        let (_dir, store) = store();
        let first = store
            .catalog("scarlett", "a.jpg", "First", "s", 1)
            .expect("catalog");
        store
            .catalog("scarlett", "b.jpg", "Second", "s", 2)
            .expect("catalog");
        store
            .catalog("maxwell", "a.jpg", "Not Hers", "s", 3)
            .expect("catalog");
        // Another member cannot drop it, and an unknown id is
        // the same sentence.
        assert_eq!(
            store.drop("maxwell", &first.id).expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(
            store.drop("scarlett", "no-such-id").expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        store.drop("scarlett", &first.id).expect("drop");
        let shown = store.visible("scarlett", &[]).expect("visible");
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].name, "Second");
        // Dropping it again is the no-oracle sentence, and the
        // other owner's record of the same photo path stands.
        assert_eq!(
            store.drop("scarlett", &first.id).expect_err("must refuse"),
            NO_SUCH_SPECIMEN
        );
        assert_eq!(store.visible("maxwell", &[]).expect("visible").len(), 1);
    }
}
