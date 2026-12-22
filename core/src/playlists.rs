//! Harp's playlists (founder 2026-12-18: "the dopest podcasting, music
//! app ever"): a member's named lists of songs and episodes, kept on the
//! house's own disk. A list item names where its sound is (a path on the
//! music shelf, a vault file, or an episode key) and how it reads; the
//! sound itself never moves. 200 lists, 5,000 items each.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap, fs, io::Write as _, os::unix::fs::OpenOptionsExt, path::PathBuf,
    sync::Mutex,
};

pub const MAX_LISTS: usize = 200;
pub const MAX_ITEMS: usize = 5000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Item {
    /// "music", "vault" or "episode".
    pub source: String,
    /// The music shelf path, the vault file id, or the episode key.
    pub key: String,
    pub title: String,
    #[serde(default)]
    pub by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub items: Vec<Item>,
    pub updated_at_unix: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct Data {
    #[serde(default)]
    people: BTreeMap<String, Vec<Playlist>>,
}

pub struct PlaylistStore {
    path: Option<PathBuf>,
    data: Mutex<Data>,
}

fn clean(s: &str, max: usize) -> String {
    s.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect()
}

fn checked(name: &str, items: &[Item]) -> Result<(String, Vec<Item>), String> {
    let name = clean(name, 120);
    if name.is_empty() {
        return Err("Name the list.".to_string());
    }
    if items.len() > MAX_ITEMS {
        return Err(format!("A list holds up to {MAX_ITEMS} songs."));
    }
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        if !matches!(i.source.as_str(), "music" | "vault" | "episode") {
            return Err("A list holds songs from your music, your vault or podcasts.".to_string());
        }
        let key = clean(&i.key, 1000);
        if key.is_empty() || key.contains("..") {
            return Err("That song's place is not one Harp can play.".to_string());
        }
        out.push(Item {
            source: i.source.clone(),
            key,
            title: clean(&i.title, 300),
            by: clean(&i.by, 200),
        });
    }
    Ok((name, out))
}

impl PlaylistStore {
    pub fn load(path: Option<PathBuf>) -> Self {
        let data = path
            .as_ref()
            .and_then(|p| crate::state_seal::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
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
        let mut f = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|e| format!("Could not save lists: {e}"))?;
        f.write_all(&bytes)
            .map_err(|e| format!("Could not save lists: {e}"))?;
        f.sync_all().ok();
        fs::rename(&temp, path).map_err(|e| format!("Could not save lists: {e}"))
    }

    pub fn list(&self, who: &str) -> Vec<Playlist> {
        let who = who.trim().to_lowercase();
        let data = self.data.lock().expect("lists lock");
        let mut out = data.people.get(&who).cloned().unwrap_or_default();
        out.sort_by(|a, b| b.updated_at_unix.cmp(&a.updated_at_unix));
        out
    }

    pub fn create(
        &self,
        who: &str,
        name: &str,
        items: &[Item],
        now: u64,
    ) -> Result<Playlist, String> {
        let who = who.trim().to_lowercase();
        let (name, items) = checked(name, items)?;
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Lists are busy.".to_string())?;
        let mine = data.people.entry(who).or_default();
        if mine.len() >= MAX_LISTS {
            return Err(format!(
                "You keep {MAX_LISTS} lists, the most one person keeps."
            ));
        }
        let p = Playlist {
            id: uuid::Uuid::new_v4().simple().to_string(),
            name,
            items,
            updated_at_unix: now,
        };
        mine.push(p.clone());
        self.save(&data)?;
        Ok(p)
    }

    pub fn update(
        &self,
        who: &str,
        id: &str,
        name: &str,
        items: &[Item],
        now: u64,
    ) -> Result<Playlist, String> {
        let who = who.trim().to_lowercase();
        let (name, items) = checked(name, items)?;
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Lists are busy.".to_string())?;
        let p = data
            .people
            .get_mut(&who)
            .and_then(|l| l.iter_mut().find(|p| p.id == id))
            .ok_or("That list is not here.")?;
        p.name = name;
        p.items = items;
        p.updated_at_unix = now;
        let out = p.clone();
        self.save(&data)?;
        Ok(out)
    }

    pub fn remove(&self, who: &str, id: &str) -> Result<(), String> {
        let who = who.trim().to_lowercase();
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Lists are busy.".to_string())?;
        let lists = data.people.get_mut(&who).ok_or("That list is not here.")?;
        let before = lists.len();
        lists.retain(|p| p.id != id);
        if lists.len() == before {
            return Err("That list is not here.".to_string());
        }
        self.save(&data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(k: &str) -> Item {
        Item {
            source: "music".into(),
            key: k.into(),
            title: k.into(),
            by: String::new(),
        }
    }

    #[test]
    fn lists_are_the_members_own_and_refuse_odd_places() {
        let dir = tempfile::tempdir().expect("dir");
        let s = PlaylistStore::load(Some(dir.path().join("lists.json")));
        let p = s
            .create("Ann", "Road trip", &[song("a.mp3"), song("b/c.flac")], 1)
            .expect("make");
        assert!(s.list("bob").is_empty());
        assert!(s.update("bob", &p.id, "mine", &[], 2).is_err());
        assert!(s.remove("bob", &p.id).is_err());
        assert!(s.create("ann", "bad", &[song("../etc/passwd")], 2).is_err());
        assert!(
            s.create(
                "ann",
                "bad",
                &[Item {
                    source: "web".into(),
                    ..song("x")
                }],
                2
            )
            .is_err()
        );
        assert!(s.create("ann", "  ", &[], 2).is_err());
        s.update("ann", &p.id, "Road trip II", &[song("b/c.flac")], 3)
            .expect("update");
        let again = PlaylistStore::load(Some(dir.path().join("lists.json")));
        let l = again.list("ann");
        assert_eq!((l[0].name.as_str(), l[0].items.len()), ("Road trip II", 1));
        again.remove("ann", &p.id).expect("remove");
        assert!(again.list("ann").is_empty());
    }
}
