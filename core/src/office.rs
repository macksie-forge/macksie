//! Office, the Chancery (founder 2026-12-18: "build our own full featured
//! software for everything"): Docs, Sheets and Slides.
//!
//! A paper here is one member's: a kind (doc, sheet, slides), a title, and
//! its body (a doc's HTML, a sheet's or a deck's JSON), kept as its own
//! file on the house's disk so saving one paper never rewrites the rest.
//! The owner may share a paper with a named member to read or to edit, and
//! take that back at any time. Every save carries the version it was made
//! from; a save from an older version is refused, so two editors never
//! silently overwrite each other.
//!
//! Limits keep one member from filling the house: 1,000 papers, 4 MB a
//! paper, 200 MB in all, 50 people on a paper.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write as _,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const MAX_PAPERS: usize = 1000;
pub const MAX_BODY: usize = 4 * 1024 * 1024;
pub const MAX_TOTAL: usize = 200 * 1024 * 1024;
pub const MAX_TITLE: usize = 200;
pub const MAX_SHARES: usize = 50;
pub const KINDS: [&str; 3] = ["doc", "sheet", "slides"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Paper {
    pub id: String,
    pub owner: String,
    pub kind: String,
    pub title: String,
    pub version: u64,
    pub size: usize,
    /// Member name to "read" or "edit".
    #[serde(default)]
    pub shared: BTreeMap<String, String>,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    #[serde(default)]
    pub updated_by: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Index {
    #[serde(default)]
    papers: BTreeMap<String, Paper>,
}

pub struct OfficeStore {
    dir: Option<PathBuf>,
    index: Mutex<Index>,
    /// Bodies held in memory when there is no disk (tests).
    bodies: Mutex<BTreeMap<String, String>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum OfficeError {
    NotFound,
    Forbidden,
    Conflict(u64),
    Bad(String),
}

impl std::fmt::Display for OfficeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound => write!(f, "That paper is not here."),
            Self::Forbidden => write!(f, "That paper is not yours to change."),
            Self::Conflict(v) => write!(
                f,
                "Someone saved this paper after you opened it (now version {v}). Reload to see their changes."
            ),
            Self::Bad(s) => write!(f, "{s}"),
        }
    }
}

fn norm(name: &str) -> String {
    name.trim().to_lowercase()
}

fn clean_title(title: &str) -> String {
    let t: String = title
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TITLE)
        .collect();
    if t.is_empty() {
        "Untitled".to_string()
    } else {
        t
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let temp = path.with_extension("tmp");
    let mut file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(&temp)
        .map_err(|e| format!("Could not save: {e}"))?;
    file.write_all(bytes)
        .map_err(|e| format!("Could not save: {e}"))?;
    file.sync_all().ok();
    fs::rename(&temp, path).map_err(|e| format!("Could not save: {e}"))
}

impl OfficeStore {
    pub fn load(dir: Option<PathBuf>) -> Self {
        let index = dir
            .as_ref()
            .and_then(|d| crate::state_seal::read(d.join("index.json")).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if let Some(d) = &dir {
            let _ = fs::create_dir_all(d.join("papers"));
        }
        Self {
            dir,
            index: Mutex::new(index),
            bodies: Mutex::new(BTreeMap::new()),
        }
    }

    fn save_index(&self, index: &Index) -> Result<(), OfficeError> {
        let Some(d) = &self.dir else { return Ok(()) };
        let bytes = serde_json::to_vec(index).map_err(|e| OfficeError::Bad(e.to_string()))?;
        write_private(&d.join("index.json"), &bytes).map_err(OfficeError::Bad)
    }

    fn body_path(&self, id: &str) -> Option<PathBuf> {
        self.dir
            .as_ref()
            .map(|d| d.join("papers").join(format!("{id}.body")))
    }

    fn write_body(&self, id: &str, body: &str) -> Result<(), OfficeError> {
        match self.body_path(id) {
            Some(p) => write_private(&p, body.as_bytes()).map_err(OfficeError::Bad),
            None => {
                self.bodies
                    .lock()
                    .expect("bodies")
                    .insert(id.to_string(), body.to_string());
                Ok(())
            }
        }
    }

    fn read_body(&self, id: &str) -> String {
        match self.body_path(id) {
            Some(p) => crate::state_seal::read_to_string(p).unwrap_or_default(),
            None => self
                .bodies
                .lock()
                .expect("bodies")
                .get(id)
                .cloned()
                .unwrap_or_default(),
        }
    }

    fn access(paper: &Paper, who: &str) -> Option<&'static str> {
        if paper.owner == who {
            return Some("owner");
        }
        match paper.shared.get(who).map(String::as_str) {
            Some("edit") => Some("edit"),
            Some("read") => Some("read"),
            _ => None,
        }
    }

    /// Papers the member owns or was given, newest first. `kind` narrows.
    pub fn list(&self, who: &str, kind: Option<&str>) -> Vec<(Paper, &'static str)> {
        let who = norm(who);
        let index = self.index.lock().expect("office lock");
        let mut out: Vec<(Paper, &'static str)> = index
            .papers
            .values()
            .filter(|p| kind.is_none_or(|k| p.kind == k))
            .filter_map(|p| Self::access(p, &who).map(|a| (p.clone(), a)))
            .collect();
        out.sort_by(|a, b| b.0.updated_at_unix.cmp(&a.0.updated_at_unix));
        out
    }

    pub fn create(
        &self,
        who: &str,
        kind: &str,
        title: &str,
        body: &str,
        now: u64,
    ) -> Result<Paper, OfficeError> {
        let who = norm(who);
        if !KINDS.contains(&kind) {
            return Err(OfficeError::Bad(
                "A paper is a doc, a sheet or slides.".to_string(),
            ));
        }
        if body.len() > MAX_BODY {
            return Err(OfficeError::Bad("A paper holds up to 4 MB.".to_string()));
        }
        let mut index = self.index.lock().expect("office lock");
        let mine: Vec<&Paper> = index.papers.values().filter(|p| p.owner == who).collect();
        if mine.len() >= MAX_PAPERS {
            return Err(OfficeError::Bad(format!(
                "You keep {MAX_PAPERS} papers, the most one person keeps. Remove some first."
            )));
        }
        if mine.iter().map(|p| p.size).sum::<usize>() + body.len() > MAX_TOTAL {
            return Err(OfficeError::Bad(
                "Your papers fill your 200 MB. Remove some first.".to_string(),
            ));
        }
        let paper = Paper {
            id: uuid::Uuid::new_v4().simple().to_string(),
            owner: who.clone(),
            kind: kind.to_string(),
            title: clean_title(title),
            version: 1,
            size: body.len(),
            shared: BTreeMap::new(),
            created_at_unix: now,
            updated_at_unix: now,
            updated_by: who,
        };
        self.write_body(&paper.id, body)?;
        index.papers.insert(paper.id.clone(), paper.clone());
        self.save_index(&index)?;
        Ok(paper)
    }

    pub fn open(&self, who: &str, id: &str) -> Result<(Paper, &'static str, String), OfficeError> {
        let who = norm(who);
        let index = self.index.lock().expect("office lock");
        let paper = index.papers.get(id).ok_or(OfficeError::NotFound)?;
        let access = Self::access(paper, &who).ok_or(OfficeError::NotFound)?;
        Ok((paper.clone(), access, self.read_body(id)))
    }

    /// Save from `base` version. Owners and editors may; readers may not.
    pub fn save(
        &self,
        who: &str,
        id: &str,
        title: Option<&str>,
        body: &str,
        base: u64,
        now: u64,
    ) -> Result<Paper, OfficeError> {
        let who = norm(who);
        if body.len() > MAX_BODY {
            return Err(OfficeError::Bad("A paper holds up to 4 MB.".to_string()));
        }
        let mut index = self.index.lock().expect("office lock");
        let owner_total: usize = {
            let paper = index.papers.get(id).ok_or(OfficeError::NotFound)?;
            match Self::access(paper, &who) {
                None => return Err(OfficeError::NotFound),
                Some("read") => return Err(OfficeError::Forbidden),
                _ => {}
            }
            if paper.version != base {
                return Err(OfficeError::Conflict(paper.version));
            }
            let owner = paper.owner.clone();
            index
                .papers
                .values()
                .filter(|p| p.owner == owner && p.id != id)
                .map(|p| p.size)
                .sum()
        };
        if owner_total + body.len() > MAX_TOTAL {
            return Err(OfficeError::Bad(
                "The owner's papers fill their 200 MB.".to_string(),
            ));
        }
        self.write_body(id, body)?;
        let paper = index.papers.get_mut(id).expect("checked above");
        if let Some(t) = title {
            paper.title = clean_title(t);
        }
        paper.version += 1;
        paper.size = body.len();
        paper.updated_at_unix = now;
        paper.updated_by = who;
        let out = paper.clone();
        self.save_index(&index)?;
        Ok(out)
    }

    /// The owner shares with a member ("read", "edit") or takes it back ("none").
    pub fn share(
        &self,
        who: &str,
        id: &str,
        with: &str,
        level: &str,
    ) -> Result<Paper, OfficeError> {
        let who = norm(who);
        let with = norm(with);
        let mut index = self.index.lock().expect("office lock");
        let paper = index.papers.get_mut(id).ok_or(OfficeError::NotFound)?;
        if paper.owner != who {
            return Err(if paper.shared.contains_key(&who) {
                OfficeError::Forbidden
            } else {
                OfficeError::NotFound
            });
        }
        if with.is_empty() || with == who {
            return Err(OfficeError::Bad(
                "Name another member to share with.".to_string(),
            ));
        }
        match level {
            "none" => {
                paper.shared.remove(&with);
            }
            "read" | "edit" => {
                if !paper.shared.contains_key(&with) && paper.shared.len() >= MAX_SHARES {
                    return Err(OfficeError::Bad(format!(
                        "A paper is shared with up to {MAX_SHARES} people."
                    )));
                }
                paper.shared.insert(with, level.to_string());
            }
            _ => {
                return Err(OfficeError::Bad(
                    "Share to read, to edit, or not at all.".to_string(),
                ));
            }
        }
        let out = paper.clone();
        self.save_index(&index)?;
        Ok(out)
    }

    pub fn remove(&self, who: &str, id: &str) -> Result<(), OfficeError> {
        let who = norm(who);
        let mut index = self.index.lock().expect("office lock");
        let paper = index.papers.get(id).ok_or(OfficeError::NotFound)?;
        if paper.owner != who {
            return Err(if paper.shared.contains_key(&who) {
                OfficeError::Forbidden
            } else {
                OfficeError::NotFound
            });
        }
        index.papers.remove(id);
        self.save_index(&index)?;
        match self.body_path(id) {
            Some(p) => {
                let _ = fs::remove_file(p);
            }
            None => {
                self.bodies.lock().expect("bodies").remove(id);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn papers_belong_to_their_owner_and_whoever_they_share_with() {
        let dir = tempfile::tempdir().expect("dir");
        let s = OfficeStore::load(Some(dir.path().to_path_buf()));
        let doc = s
            .create("Ann", "doc", "Plan", "<p>hi</p>", 10)
            .expect("create");
        assert_eq!(s.list("ann", None).len(), 1);
        assert!(s.list("bob", None).is_empty());
        assert_eq!(s.open("bob", &doc.id).unwrap_err(), OfficeError::NotFound);
        assert_eq!(
            s.save("bob", &doc.id, None, "x", 1, 11).unwrap_err(),
            OfficeError::NotFound
        );
        s.share("ann", &doc.id, "bob", "read").expect("share");
        assert_eq!(s.open("bob", &doc.id).expect("open").1, "read");
        assert_eq!(
            s.save("bob", &doc.id, None, "x", 1, 11).unwrap_err(),
            OfficeError::Forbidden
        );
        assert_eq!(
            s.share("bob", &doc.id, "cat", "edit").unwrap_err(),
            OfficeError::Forbidden
        );
        s.share("ann", &doc.id, "bob", "edit").expect("share");
        let saved = s
            .save("bob", &doc.id, Some("Plan B"), "<p>bob</p>", 1, 12)
            .expect("save");
        assert_eq!(
            (
                saved.version,
                saved.title.as_str(),
                saved.updated_by.as_str()
            ),
            (2, "Plan B", "bob")
        );
        assert_eq!(
            s.save("ann", &doc.id, None, "<p>stale</p>", 1, 13)
                .unwrap_err(),
            OfficeError::Conflict(2)
        );
        s.share("ann", &doc.id, "bob", "none").expect("unshare");
        assert!(s.list("bob", None).is_empty());
        assert_eq!(s.remove("bob", &doc.id).unwrap_err(), OfficeError::NotFound);

        // Survives a restart, body and all.
        let again = OfficeStore::load(Some(dir.path().to_path_buf()));
        let (p, access, body) = again.open("ann", &doc.id).expect("reopen");
        assert_eq!(
            (p.version, access, body.as_str()),
            (2, "owner", "<p>bob</p>")
        );
        again.remove("ann", &doc.id).expect("remove");
        assert!(again.list("ann", None).is_empty());
        assert!(
            !dir.path()
                .join("papers")
                .join(format!("{}.body", doc.id))
                .exists()
        );
    }

    #[test]
    fn kinds_and_limits_hold() {
        let s = OfficeStore::load(None);
        assert!(s.create("ann", "video", "x", "", 1).is_err());
        assert!(
            s.create("ann", "sheet", "", &"x".repeat(MAX_BODY + 1), 1)
                .is_err()
        );
        let sheet = s.create("ann", "sheet", "  ", "{}", 1).expect("sheet");
        assert_eq!(sheet.title, "Untitled");
        s.create("ann", "slides", "Deck", "{}", 2).expect("slides");
        assert_eq!(s.list("ann", Some("sheet")).len(), 1);
        assert_eq!(s.list("ann", None)[0].0.kind, "slides", "newest first");
    }
}
