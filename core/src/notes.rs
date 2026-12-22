//! Notes: the first room of Office, the Chancery (founder 2026-12-18:
//! "build our own full featured software for everything").
//!
//! A note is a title, words, an optional checklist, a colour, labels and
//! a pin, owned by one member and kept on the house's own disk. Nobody
//! else reads another member's notes; there is no sharing yet (shared
//! notes come with co-editing, docs/OFFICE.md). Limits keep one member
//! from filling the house: 2,000 notes, 100,000 characters each,
//! 200 checklist lines.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap, fs, io::Write as _, os::unix::fs::OpenOptionsExt, path::PathBuf,
    sync::Mutex,
};

pub const MAX_NOTES: usize = 2000;
pub const MAX_BODY: usize = 100_000;
pub const MAX_TITLE: usize = 200;
pub const MAX_ITEMS: usize = 200;
pub const MAX_LABELS: usize = 12;
const COLOURS: [&str; 8] = [
    "plain", "violet", "rose", "amber", "moss", "sky", "slate", "gold",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Item {
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Note {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub items: Vec<Item>,
    #[serde(default = "plain")]
    pub colour: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
}

fn plain() -> String {
    "plain".to_string()
}

/// What a member sends to make or change a note.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Draft {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub items: Vec<Item>,
    #[serde(default)]
    pub colour: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct Data {
    #[serde(default)]
    people: BTreeMap<String, Vec<Note>>,
}

pub struct NotesStore {
    path: Option<PathBuf>,
    data: Mutex<Data>,
}

fn clean(text: &str, max: usize) -> String {
    text.chars()
        .filter(|c| *c == '\n' || *c == '\t' || !c.is_control())
        .take(max)
        .collect()
}

fn checked(draft: &Draft) -> Result<Draft, String> {
    let title = clean(draft.title.trim(), MAX_TITLE);
    let body = clean(&draft.body, MAX_BODY);
    if draft.body.chars().count() > MAX_BODY {
        return Err(format!("A note holds up to {MAX_BODY} characters."));
    }
    if draft.items.len() > MAX_ITEMS {
        return Err(format!("A checklist holds up to {MAX_ITEMS} lines."));
    }
    let items: Vec<Item> = draft
        .items
        .iter()
        .map(|i| Item {
            text: clean(i.text.trim(), 500),
            done: i.done,
        })
        .filter(|i| !i.text.is_empty())
        .collect();
    if title.is_empty() && body.trim().is_empty() && items.is_empty() {
        return Err("Write something first.".to_string());
    }
    let colour = if draft.colour.is_empty() {
        "plain".to_string()
    } else {
        draft.colour.clone()
    };
    if !COLOURS.contains(&colour.as_str()) {
        return Err("That is not one of the note colours.".to_string());
    }
    let mut labels: Vec<String> = draft
        .labels
        .iter()
        .map(|l| clean(l.trim(), 40).to_lowercase())
        .filter(|l| !l.is_empty())
        .collect();
    labels.sort();
    labels.dedup();
    if labels.len() > MAX_LABELS {
        return Err(format!("A note carries up to {MAX_LABELS} labels."));
    }
    Ok(Draft {
        title,
        body,
        items,
        colour,
        labels,
        pinned: draft.pinned,
        archived: draft.archived,
    })
}

fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

impl NotesStore {
    pub fn load(path: Option<PathBuf>) -> Self {
        let data = path
            .as_ref()
            .and_then(|p| crate::state_seal::read(p).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            data: Mutex::new(data),
        }
    }

    fn save(&self, data: &Data) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let bytes = serde_json::to_vec(data).map_err(|e| e.to_string())?;
        let bytes = crate::state_seal::seal_for(path, &bytes)?; // sealed at rest (state_seal)
        let temp = path.with_extension("json.tmp");
        let mut file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|e| format!("Could not save notes: {e}"))?;
        file.write_all(&bytes)
            .map_err(|e| format!("Could not save notes: {e}"))?;
        file.sync_all().ok();
        fs::rename(&temp, path).map_err(|e| format!("Could not save notes: {e}"))
    }

    /// A member's notes: pinned first, then most recently changed.
    /// `query` matches title, words, checklist lines and labels.
    pub fn list(&self, who: &str, query: &str, archived: bool) -> Vec<Note> {
        let who = who.trim().to_lowercase();
        let query = query.trim().to_lowercase();
        let data = self.data.lock().expect("notes lock");
        let mut out: Vec<Note> = data
            .people
            .get(&who)
            .map(|notes| {
                notes
                    .iter()
                    .filter(|n| n.archived == archived)
                    .filter(|n| {
                        query.is_empty()
                            || n.title.to_lowercase().contains(&query)
                            || n.body.to_lowercase().contains(&query)
                            || n.items
                                .iter()
                                .any(|i| i.text.to_lowercase().contains(&query))
                            || n.labels.iter().any(|l| l.contains(&query))
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        out.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then(b.updated_at_unix.cmp(&a.updated_at_unix))
        });
        out
    }

    pub fn create(&self, who: &str, draft: &Draft, now: u64) -> Result<Note, String> {
        let who = who.trim().to_lowercase();
        let d = checked(draft)?;
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Notes are busy.".to_string())?;
        let notes = data.people.entry(who).or_default();
        if notes.len() >= MAX_NOTES {
            return Err(format!(
                "You have {MAX_NOTES} notes, the most one person keeps. Remove some first."
            ));
        }
        let note = Note {
            id: new_id(),
            title: d.title,
            body: d.body,
            items: d.items,
            colour: d.colour,
            labels: d.labels,
            pinned: d.pinned,
            archived: d.archived,
            created_at_unix: now,
            updated_at_unix: now,
        };
        notes.push(note.clone());
        self.save(&data)?;
        Ok(note)
    }

    pub fn update(&self, who: &str, id: &str, draft: &Draft, now: u64) -> Result<Note, String> {
        let who = who.trim().to_lowercase();
        let d = checked(draft)?;
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Notes are busy.".to_string())?;
        let note = data
            .people
            .get_mut(&who)
            .and_then(|notes| notes.iter_mut().find(|n| n.id == id))
            .ok_or("That note is not here.".to_string())?;
        note.title = d.title;
        note.body = d.body;
        note.items = d.items;
        note.colour = d.colour;
        note.labels = d.labels;
        note.pinned = d.pinned;
        note.archived = d.archived;
        note.updated_at_unix = now;
        let note = note.clone();
        self.save(&data)?;
        Ok(note)
    }

    pub fn remove(&self, who: &str, id: &str) -> Result<(), String> {
        let who = who.trim().to_lowercase();
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Notes are busy.".to_string())?;
        let notes = data
            .people
            .get_mut(&who)
            .ok_or("That note is not here.".to_string())?;
        let before = notes.len();
        notes.retain(|n| n.id != id);
        if notes.len() == before {
            return Err("That note is not here.".to_string());
        }
        self.save(&data)
    }

    /// Every label a member uses, for the side list.
    pub fn labels(&self, who: &str) -> Vec<String> {
        let who = who.trim().to_lowercase();
        let data = self.data.lock().expect("notes lock");
        let mut out: Vec<String> = data
            .people
            .get(&who)
            .map(|notes| {
                notes
                    .iter()
                    .flat_map(|n| n.labels.iter().cloned())
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out.dedup();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(title: &str) -> Draft {
        Draft {
            title: title.into(),
            ..Draft::default()
        }
    }

    #[test]
    fn notes_belong_to_their_owner_and_sort_pinned_first() {
        let s = NotesStore::load(None);
        let a = s.create("Ann", &draft("shopping"), 1).unwrap();
        s.create(
            "ann",
            &Draft {
                title: "pinned".into(),
                pinned: true,
                ..Draft::default()
            },
            2,
        )
        .unwrap();
        s.create("bob", &draft("bob's"), 3).unwrap();
        let titles: Vec<String> = s
            .list("ann", "", false)
            .into_iter()
            .map(|n| n.title)
            .collect();
        assert_eq!(titles, vec!["pinned", "shopping"]);
        assert!(
            s.update("bob", &a.id, &draft("stolen"), 4).is_err(),
            "nobody changes another's note"
        );
        assert!(s.remove("bob", &a.id).is_err());
        assert_eq!(s.list("bob", "", false).len(), 1);
    }

    #[test]
    fn checklists_labels_search_and_limits() {
        let s = NotesStore::load(None);
        assert!(
            s.create("ann", &Draft::default(), 1).is_err(),
            "an empty note is refused"
        );
        let n = s
            .create(
                "ann",
                &Draft {
                    title: "Trip".into(),
                    items: vec![
                        Item {
                            text: "tent".into(),
                            done: false,
                        },
                        Item {
                            text: "  ".into(),
                            done: false,
                        },
                    ],
                    labels: vec!["Travel".into(), "travel".into()],
                    colour: "moss".into(),
                    ..Draft::default()
                },
                1,
            )
            .unwrap();
        assert_eq!(n.items.len(), 1, "blank lines drop");
        assert_eq!(n.labels, vec!["travel"]);
        assert_eq!(s.list("ann", "tent", false).len(), 1);
        assert_eq!(s.list("ann", "travel", false).len(), 1);
        assert!(s.list("ann", "boat", false).is_empty());
        assert!(
            s.create(
                "ann",
                &Draft {
                    title: "x".into(),
                    colour: "neon".into(),
                    ..Draft::default()
                },
                2
            )
            .is_err()
        );
        let archived = s
            .update(
                "ann",
                &n.id,
                &Draft {
                    title: "Trip".into(),
                    archived: true,
                    ..Draft::default()
                },
                3,
            )
            .unwrap();
        assert!(archived.archived);
        assert!(s.list("ann", "", false).is_empty());
        assert_eq!(s.list("ann", "", true).len(), 1);
        assert_eq!(s.labels("ann"), Vec::<String>::new());
    }
}
