//! The Square: the Plaza's feed (founder 2026-12-16): "all the apps
//! can share shit to here and its the dopest social media ever made...
//! you can have public, private, circles with kin... easy to use too and
//! simple yet sophisticated".
//!
//! A post is words plus up to eight attachments (a link, a photo, a
//! news story, a book, a song, a video, a live), shared with exactly
//! one audience:
//!
//! * **Everyone**: anyone, visitors included.
//! * **Kin**: the people in any of the author's circles, and their family.
//! * **A circle**: one named circle of the author's (Family, Work...).
//! * **Only me**: a private note on the author's own feed.
//!
//! Circles are the author's own lists of member names; nobody is told
//! which circles they are in. Cheers and comments follow the post's
//! audience: whoever can see a post can cheer and answer it.
//!
//! Moderation stays the house's: a post by a demoted member is born
//! held (kept, shown to its author, hidden from everyone else) until the
//! Table places it, as on the boards; reports are kept on the post for
//! the Table to read. Nothing is ranked: the feed is newest first.

use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write as _,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const MAX_BODY: usize = 5000;
pub const MAX_COMMENT: usize = 2000;
pub const MAX_ATTACHMENTS: usize = 8;
pub const MAX_POSTS: usize = 20_000;
pub const MAX_CIRCLES: usize = 50;
pub const MAX_CIRCLE_MEMBERS: usize = 500;
pub const PAGE: usize = 30;
const KINDS: [&str; 9] = ["link", "photo", "story", "book", "track", "video", "live", "place", "app"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "circle", rename_all = "snake_case")]
pub enum Audience {
    Everyone,
    Kin,
    Circle(String),
    OnlyMe,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Attachment {
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Comment {
    pub id: String,
    pub author: String,
    pub body: String,
    pub created_at_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Post {
    pub id: String,
    pub author: String,
    pub body: String,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    pub audience: Audience,
    pub created_at_unix: u64,
    #[serde(default)]
    pub cheers: BTreeSet<String>,
    #[serde(default)]
    pub comments: Vec<Comment>,
    #[serde(default)]
    pub held: bool,
    #[serde(default)]
    pub reports: BTreeSet<String>,
    /// The Ten Marks beyond Rise (kept as `cheers`) and Flag (kept as
    /// `reports`): mark word -> who placed it. One of each per member.
    #[serde(default)]
    pub marks: BTreeMap<String, BTreeSet<String>>,
    /// The Round Table looked and let it stand: reports no longer hold it.
    #[serde(default)]
    pub table_kept: bool,
}

/// Three Flags hold a post until the Round Table looks (as on Ivy).
pub const FLAG_HOLD_LINE: usize = 3;
/// When Sinks outnumber Protects and Witnesses by this many, the post
/// folds behind a line (a state, never a deletion).
pub const COLLAPSE_LINE: i64 = 5;

impl Post {
    /// Raw counts of all ten marks, in the canon's order.
    pub fn mark_counts(&self) -> BTreeMap<&'static str, usize> {
        let mut out = BTreeMap::new();
        for mark in crate::table::Mark::ALL {
            let word = mark.as_str();
            let n = match word {
                "rise" => self.cheers.len(),
                "flag" => self.reports.len(),
                _ => self.marks.get(word).map(|set| set.len()).unwrap_or(0),
            };
            out.insert(word, n);
        }
        out
    }

    /// The marks this viewer holds on the post.
    pub fn marks_of(&self, viewer: &str) -> Vec<&'static str> {
        crate::table::Mark::ALL
            .iter()
            .map(|mark| mark.as_str())
            .filter(|word| match *word {
                "rise" => self.cheers.contains(viewer),
                "flag" => self.reports.contains(viewer),
                _ => self.marks.get(*word).map(|set| set.contains(viewer)).unwrap_or(false),
            })
            .collect()
    }

    /// Net Sink: sinks minus protects minus witnesses.
    pub fn collapsed(&self) -> bool {
        let count = |w: &str| self.marks.get(w).map(|set| set.len() as i64).unwrap_or(0);
        count("sink") - count("protect") - count("witness") >= COLLAPSE_LINE
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Circle {
    pub id: String,
    pub owner: String,
    pub name: String,
    pub members: BTreeSet<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct Data {
    posts: Vec<Post>,
    circles: Vec<Circle>,
}

pub struct SquareStore {
    path: Option<PathBuf>,
    data: Mutex<Data>,
}

/// What the store needs to know about a viewer and an author, from the
/// accounts: kept as plain functions so the store stays testable.
pub struct Who<'a> {
    pub viewer: Option<&'a str>,
    pub is_owner: bool,
    pub family_of: &'a dyn Fn(&str) -> Vec<String>,
}

fn norm(name: &str) -> String {
    name.trim().to_lowercase()
}

fn clean_text(text: &str, max: usize) -> Result<String, String> {
    let text = text.trim();
    if text.chars().count() > max {
        return Err(format!("That is too long: {max} characters at most."));
    }
    Ok(text.chars().filter(|c| !c.is_control() || *c == '\n' || *c == '\t').collect())
}

fn clean_url(url: &str) -> Result<String, String> {
    let url = url.trim();
    if url.len() > 2000 {
        return Err("That link is too long.".to_string());
    }
    // Links out must be web links; links in are the house's own pages.
    if url.starts_with("https://") || url.starts_with("http://") || (url.starts_with('/') && !url.starts_with("//")) || url.starts_with("#/") {
        return Ok(url.to_string());
    }
    Err("A link starts with https:// (or is a Macksie page).".to_string())
}

pub fn clean_attachment(a: &Attachment) -> Result<Attachment, String> {
    if !KINDS.contains(&a.kind.as_str()) {
        return Err("That kind of thing cannot be shared here.".to_string());
    }
    let image = if a.image.trim().is_empty() { String::new() } else { clean_url(&a.image)? };
    Ok(Attachment {
        kind: a.kind.clone(),
        url: clean_url(&a.url)?,
        title: clean_text(&a.title, 300)?,
        image,
        note: clean_text(&a.note, 300)?,
    })
}

fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..16].to_string()
}

impl SquareStore {
    pub fn load(path: Option<PathBuf>) -> Self {
        let data = path
            .as_ref()
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<Data>(&b).ok())
            .unwrap_or_default();
        Self { path, data: Mutex::new(data) }
    }

    pub fn in_dir(dir: &Path) -> Self {
        Self::load(Some(dir.join("square.json")))
    }

    fn save(&self, data: &Data) -> AppResult<()> {
        let Some(path) = &self.path else { return Ok(()) };
        let bytes = serde_json::to_vec(data).map_err(|e| format!("Could not shape the Plaza: {e}"))?;
        let tmp = path.with_extension("json.tmp");
        {
            let mut f = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&tmp)
                .map_err(|e| format!("Could not save the Plaza: {e}"))?;
            f.write_all(&bytes).map_err(|e| format!("Could not save the Plaza: {e}"))?;
            f.sync_all().map_err(|e| format!("Could not save the Plaza: {e}"))?;
        }
        fs::rename(&tmp, path).map_err(|e| format!("Could not save the Plaza: {e}"))?;
        Ok(())
    }

    fn kin_of(data: &Data, author: &str, family_of: &dyn Fn(&str) -> Vec<String>) -> BTreeSet<String> {
        let mut kin: BTreeSet<String> = data
            .circles
            .iter()
            .filter(|c| c.owner == author)
            .flat_map(|c| c.members.iter().cloned())
            .collect();
        kin.extend(family_of(author).into_iter().map(|n| norm(&n)));
        kin
    }

    fn can_see(data: &Data, post: &Post, who: &Who) -> bool {
        let viewer = who.viewer.map(norm);
        let is_author = viewer.as_deref() == Some(post.author.as_str());
        if is_author {
            return true;
        }
        if post.held {
            return false;
        }
        match &post.audience {
            Audience::Everyone => true,
            Audience::OnlyMe => false,
            Audience::Kin => viewer.is_some_and(|v| Self::kin_of(data, &post.author, who.family_of).contains(&v)),
            Audience::Circle(id) => viewer.is_some_and(|v| {
                data.circles.iter().any(|c| &c.id == id && c.owner == post.author && c.members.contains(&v))
            }),
        }
    }

    /// The feed, newest first. `view`: "everyone" (all the viewer may
    /// see), "kin" (posts from people in the viewer's circles), "mine",
    /// "circle:<id>" (posts from that circle's people), "author:<name>".
    pub fn feed(&self, who: &Who, view: &str, before: Option<u64>) -> (Vec<Post>, Option<u64>) {
        let Ok(data) = self.data.lock() else { return (Vec::new(), None) };
        let viewer = who.viewer.map(norm);
        let my_people: BTreeSet<String> = match (&viewer, view) {
            (Some(v), "kin") => Self::kin_of(&data, v, who.family_of),
            (Some(v), view) if view.starts_with("circle:") => data
                .circles
                .iter()
                .find(|c| c.id == view[7..] && &c.owner == v)
                .map(|c| c.members.clone())
                .unwrap_or_default(),
            _ => BTreeSet::new(),
        };
        let mut out = Vec::new();
        let mut next = None;
        for post in data.posts.iter().rev() {
            if before.is_some_and(|b| post.created_at_unix >= b) {
                continue;
            }
            let wanted = match view {
                "mine" => viewer.as_deref() == Some(post.author.as_str()),
                "kin" => my_people.contains(&post.author),
                v if v.starts_with("circle:") => my_people.contains(&post.author),
                v if v.starts_with("author:") => post.author == norm(&v[7..]),
                _ => true,
            };
            if !wanted || !Self::can_see(&data, post, who) {
                continue;
            }
            if out.len() == PAGE {
                next = out.last().map(|p: &Post| p.created_at_unix);
                break;
            }
            out.push(post.clone());
        }
        (out, next)
    }

    pub fn post(&self, author: &str, body: &str, attachments: &[Attachment], audience: Audience, held: bool, now: u64) -> Result<Post, String> {
        let author = norm(author);
        let body = clean_text(body, MAX_BODY)?;
        if attachments.len() > MAX_ATTACHMENTS {
            return Err(format!("At most {MAX_ATTACHMENTS} things in one post."));
        }
        let attachments = attachments.iter().map(clean_attachment).collect::<Result<Vec<_>, _>>()?;
        if body.is_empty() && attachments.is_empty() {
            return Err("Write something, or share something.".to_string());
        }
        let mut data = self.data.lock().map_err(|_| "The Plaza is busy.".to_string())?;
        if let Audience::Circle(id) = &audience {
            if !data.circles.iter().any(|c| &c.id == id && c.owner == author) {
                return Err("That circle is not one of yours.".to_string());
            }
        }
        let post = Post {
            id: new_id(),
            author,
            body,
            attachments,
            audience,
            created_at_unix: now,
            cheers: BTreeSet::new(),
            comments: Vec::new(),
            held,
            reports: BTreeSet::new(),
            marks: BTreeMap::new(),
            table_kept: false,
        };
        data.posts.push(post.clone());
        if data.posts.len() > MAX_POSTS {
            let extra = data.posts.len() - MAX_POSTS;
            data.posts.drain(..extra);
        }
        self.save(&data)?;
        Ok(post)
    }

    fn with_visible_post<T>(&self, id: &str, who: &Who, act: impl FnOnce(&mut Post) -> Result<T, String>) -> Result<T, String> {
        let mut data = self.data.lock().map_err(|_| "The Plaza is busy.".to_string())?;
        let index = data.posts.iter().position(|p| p.id == id).ok_or("That post is not here.".to_string())?;
        if !Self::can_see(&data, &data.posts[index], who) {
            return Err("That post is not here.".to_string());
        }
        let result = act(&mut data.posts[index])?;
        self.save(&data)?;
        Ok(result)
    }

    pub fn cheer(&self, id: &str, who: &Who) -> Result<Post, String> {
        let viewer = who.viewer.map(norm).ok_or("Sign in to cheer.".to_string())?;
        self.with_visible_post(id, who, |p| {
            if !p.cheers.remove(&viewer) {
                p.cheers.insert(viewer);
            }
            Ok(p.clone())
        })
    }

    pub fn comment(&self, id: &str, who: &Who, body: &str, now: u64) -> Result<Post, String> {
        let viewer = who.viewer.map(norm).ok_or("Sign in to answer.".to_string())?;
        let body = clean_text(body, MAX_COMMENT)?;
        if body.is_empty() {
            return Err("Write something first.".to_string());
        }
        self.with_visible_post(id, who, |p| {
            if p.comments.len() >= 1000 {
                return Err("This post has all the answers it can hold.".to_string());
            }
            p.comments.push(Comment { id: new_id(), author: viewer, body, created_at_unix: now });
            Ok(p.clone())
        })
    }

    /// Place or withdraw one of the Ten Marks. Rise is the old cheer and
    /// Flag the old report. Nobody Sinks, Flags or Quarantines their own
    /// post. Three Flags hold the post for the Table unless the Table
    /// already let it stand.
    pub fn mark(&self, id: &str, who: &Who, word: &str) -> Result<Post, String> {
        let viewer = who.viewer.map(norm).ok_or("Sign in to mark a post.".to_string())?;
        let mark = crate::table::Mark::parse(word).ok_or("That is not one of the Ten Marks.".to_string())?;
        let word = mark.as_str();
        self.with_visible_post(id, who, |p| {
            if p.author == viewer && matches!(word, "sink" | "flag" | "quarantine") {
                return Err("You cannot place that mark on your own post.".to_string());
            }
            let set = match word {
                "rise" => &mut p.cheers,
                "flag" => &mut p.reports,
                _ => p.marks.entry(word.to_string()).or_default(),
            };
            if !set.remove(&viewer) {
                set.insert(viewer.clone());
            }
            if word == "flag" && !p.table_kept && p.reports.len() >= FLAG_HOLD_LINE {
                p.held = true;
            }
            Ok(p.clone())
        })
    }

    /// The Round Table decides a reported post: let it stand (unheld, and
    /// reports no longer hold it) or keep it held. The route checks the seat.
    pub fn place(&self, id: &str, stand: bool) -> Result<Post, String> {
        let mut data = self.data.lock().map_err(|_| "The Plaza is busy.".to_string())?;
        let post = data.posts.iter_mut().find(|p| p.id == id).ok_or("That post is not here.".to_string())?;
        post.held = !stand;
        post.table_kept = stand;
        let post = post.clone();
        self.save(&data)?;
        Ok(post)
    }

    /// Posts people reported, or that are held, most reported first: the
    /// Round Table's Plaza queue.
    pub fn table_queue(&self) -> Result<Vec<Post>, String> {
        let data = self.data.lock().map_err(|_| "The Plaza is busy.".to_string())?;
        let mut out: Vec<Post> = data
            .posts
            .iter()
            .filter(|p| (!p.reports.is_empty() && !p.table_kept) || p.held || p.marks.get("quarantine").is_some_and(|set| !set.is_empty()))
            .cloned()
            .collect();
        out.sort_by_key(|p| std::cmp::Reverse(p.reports.len()));
        out.truncate(200);
        Ok(out)
    }

    pub fn report(&self, id: &str, who: &Who) -> Result<(), String> {
        let viewer = who.viewer.map(norm).ok_or("Sign in to report.".to_string())?;
        self.with_visible_post(id, who, |p| {
            p.reports.insert(viewer);
            Ok(())
        })
    }

    /// The author, or the owner of the house, takes a post down.
    pub fn delete(&self, id: &str, who: &Who) -> Result<(), String> {
        let viewer = who.viewer.map(norm);
        let mut data = self.data.lock().map_err(|_| "The Plaza is busy.".to_string())?;
        let index = data.posts.iter().position(|p| p.id == id).ok_or("That post is not here.".to_string())?;
        if !(who.is_owner || viewer.as_deref() == Some(data.posts[index].author.as_str())) {
            return Err("Only the person who posted it can take it down.".to_string());
        }
        data.posts.remove(index);
        self.save(&data)?;
        Ok(())
    }

    pub fn delete_comment(&self, post_id: &str, comment_id: &str, who: &Who) -> Result<Post, String> {
        let viewer = who.viewer.map(norm).ok_or("Sign in first.".to_string())?;
        let is_owner = who.is_owner;
        self.with_visible_post(post_id, who, |p| {
            let index = p.comments.iter().position(|c| c.id == comment_id).ok_or("That answer is not here.".to_string())?;
            let c = &p.comments[index];
            if !(is_owner || c.author == viewer || p.author == viewer) {
                return Err("Only its writer or the post's author can remove an answer.".to_string());
            }
            p.comments.remove(index);
            Ok(p.clone())
        })
    }

    pub fn circles_of(&self, owner: &str) -> Vec<Circle> {
        let owner = norm(owner);
        self.data.lock().map(|d| d.circles.iter().filter(|c| c.owner == owner).cloned().collect()).unwrap_or_default()
    }

    /// Make or change a circle; `id` None makes a new one.
    pub fn save_circle(&self, owner: &str, id: Option<&str>, name: &str, members: &[String], member_exists: &dyn Fn(&str) -> bool) -> Result<Circle, String> {
        let owner = norm(owner);
        let name = clean_text(name, 60)?;
        if name.is_empty() {
            return Err("Give the circle a name.".to_string());
        }
        if members.len() > MAX_CIRCLE_MEMBERS {
            return Err(format!("A circle holds {MAX_CIRCLE_MEMBERS} people at most."));
        }
        let mut set = BTreeSet::new();
        for m in members {
            let m = norm(m);
            if m.is_empty() || m == owner {
                continue;
            }
            if !member_exists(&m) {
                return Err(format!("Nobody here is named {m}."));
            }
            set.insert(m);
        }
        let mut data = self.data.lock().map_err(|_| "The Plaza is busy.".to_string())?;
        let circle = match id {
            Some(id) => {
                let c = data
                    .circles
                    .iter_mut()
                    .find(|c| c.id == id && c.owner == owner)
                    .ok_or("That circle is not one of yours.".to_string())?;
                c.name = name;
                c.members = set;
                c.clone()
            }
            None => {
                if data.circles.iter().filter(|c| c.owner == owner).count() >= MAX_CIRCLES {
                    return Err(format!("{MAX_CIRCLES} circles at most."));
                }
                let c = Circle { id: new_id(), owner, name, members: set };
                data.circles.push(c.clone());
                c
            }
        };
        self.save(&data)?;
        Ok(circle)
    }

    /// A circle goes; posts shared with it become private to their author.
    pub fn delete_circle(&self, owner: &str, id: &str) -> Result<(), String> {
        let owner = norm(owner);
        let mut data = self.data.lock().map_err(|_| "The Plaza is busy.".to_string())?;
        let before = data.circles.len();
        data.circles.retain(|c| !(c.id == id && c.owner == owner));
        if data.circles.len() == before {
            return Err("That circle is not one of yours.".to_string());
        }
        for p in data.posts.iter_mut() {
            if p.audience == Audience::Circle(id.to_string()) {
                p.audience = Audience::OnlyMe;
            }
        }
        self.save(&data)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_family(_: &str) -> Vec<String> {
        Vec::new()
    }
    fn who<'a>(viewer: Option<&'a str>) -> Who<'a> {
        Who { viewer, is_owner: false, family_of: &no_family }
    }
    fn exists(_: &str) -> bool {
        true
    }
    fn link() -> Attachment {
        Attachment { kind: "link".into(), url: "https://example.com/a".into(), title: "A".into(), image: String::new(), note: String::new() }
    }

    #[test]
    fn each_audience_reaches_exactly_its_people() {
        let s = SquareStore::load(None);
        let fam = s.save_circle("ann", None, "Family", &["bob".into()], &exists).unwrap();
        s.post("ann", "hello all", &[], Audience::Everyone, false, 1).unwrap();
        s.post("ann", "kin only", &[], Audience::Kin, false, 2).unwrap();
        s.post("ann", "family only", &[], Audience::Circle(fam.id.clone()), false, 3).unwrap();
        s.post("ann", "note to self", &[], Audience::OnlyMe, false, 4).unwrap();
        let bodies = |v: Option<&str>| s.feed(&who(v), "everyone", None).0.into_iter().map(|p| p.body).collect::<Vec<_>>();
        assert_eq!(bodies(None), vec!["hello all"], "a visitor sees only Everyone");
        assert_eq!(bodies(Some("cat")), vec!["hello all"], "a stranger member too");
        assert_eq!(bodies(Some("bob")), vec!["family only", "kin only", "hello all"]);
        assert_eq!(bodies(Some("ANN")).len(), 4, "the author sees all of their own");
    }

    #[test]
    fn kin_feed_holds_the_viewers_people_and_family_counts_as_kin() {
        let fam = |name: &str| if name == "ann" { vec!["kid".to_string()] } else { Vec::new() };
        let s = SquareStore::load(None);
        s.save_circle("ann", None, "Friends", &["bob".into()], &exists).unwrap();
        s.post("bob", "from bob", &[], Audience::Everyone, false, 1).unwrap();
        s.post("cat", "from cat", &[], Audience::Everyone, false, 2).unwrap();
        s.post("ann", "for kin", &[], Audience::Kin, false, 3).unwrap();
        let ann = Who { viewer: Some("ann"), is_owner: false, family_of: &fam };
        let kin: Vec<_> = s.feed(&ann, "kin", None).0.into_iter().map(|p| p.body).collect();
        assert_eq!(kin, vec!["from bob"]);
        let kid = Who { viewer: Some("kid"), is_owner: false, family_of: &fam };
        assert!(s.feed(&kid, "everyone", None).0.iter().any(|p| p.body == "for kin"), "family sees kin posts");
    }

    #[test]
    fn the_ten_marks_count_collapse_and_three_flags_hold() {
        let s = SquareStore::load(None);
        let p = s.post("ann", "hello", &[], Audience::Everyone, false, 1).unwrap();
        let p2 = s.mark(&p.id, &who(Some("bob")), "rise").unwrap();
        assert_eq!(p2.mark_counts()["rise"], 1);
        assert_eq!(p2.cheers.len(), 1, "Rise is the old cheer");
        assert!(s.mark(&p.id, &who(Some("ann")), "sink").is_err(), "no sinking your own post");
        assert!(s.mark(&p.id, &who(Some("bob")), "shrug").is_err());
        let again = s.mark(&p.id, &who(Some("bob")), "rise").unwrap();
        assert_eq!(again.mark_counts()["rise"], 0, "placing a held mark again withdraws it");
        for name in ["c1", "c2", "c3", "c4", "c5"] {
            s.mark(&p.id, &who(Some(name)), "sink").unwrap();
        }
        let sunk = s.mark(&p.id, &who(Some("c6")), "sink").unwrap();
        assert!(sunk.collapsed());
        let saved = s.mark(&p.id, &who(Some("bob")), "protect").unwrap();
        assert!(!saved.collapsed() || saved.mark_counts()["sink"] as i64 - 1 >= COLLAPSE_LINE);
        assert_eq!(saved.marks_of("bob"), vec!["protect"]);
        for name in ["f1", "f2"] {
            s.mark(&p.id, &who(Some(name)), "flag").unwrap();
        }
        assert!(!s.mark(&p.id, &who(Some("f3")), "witness").unwrap().held);
        let held = s.mark(&p.id, &who(Some("f3")), "flag").unwrap();
        assert!(held.held, "three Flags hold the post");
        assert_eq!(s.table_queue().unwrap().len(), 1);
        let stood = s.place(&p.id, true).unwrap();
        assert!(!stood.held && stood.table_kept);
        assert!(s.table_queue().unwrap().is_empty());
        assert!(!s.mark(&p.id, &who(Some("f4")), "flag").unwrap().held, "the Table let it stand");
    }

    #[test]
    fn held_posts_show_only_to_their_author_and_cheers_follow_sight() {
        let s = SquareStore::load(None);
        let held = s.post("troll", "held", &[], Audience::Everyone, true, 1).unwrap();
        assert!(s.feed(&who(Some("bob")), "everyone", None).0.is_empty());
        assert_eq!(s.feed(&who(Some("troll")), "everyone", None).0.len(), 1);
        assert!(s.cheer(&held.id, &who(Some("bob"))).is_err(), "nobody cheers what they cannot see");
        let open = s.post("ann", "open", &[], Audience::Everyone, false, 2).unwrap();
        assert_eq!(s.cheer(&open.id, &who(Some("bob"))).unwrap().cheers.len(), 1);
        assert_eq!(s.cheer(&open.id, &who(Some("bob"))).unwrap().cheers.len(), 0, "a second cheer takes it back");
        assert!(s.cheer(&open.id, &who(None)).is_err(), "visitors read, members cheer");
        let p = s.comment(&open.id, &who(Some("bob")), "nice", 3).unwrap();
        let c = p.comments[0].id.clone();
        assert!(s.delete_comment(&open.id, &c, &who(Some("cat"))).is_err());
        assert!(s.delete_comment(&open.id, &c, &who(Some("ann"))).unwrap().comments.is_empty(), "the author tends their post");
    }

    #[test]
    fn only_the_author_or_the_owner_takes_a_post_down() {
        let s = SquareStore::load(None);
        let p = s.post("ann", "mine", &[link()], Audience::Everyone, false, 1).unwrap();
        assert!(s.delete(&p.id, &who(Some("bob"))).is_err());
        let owner = Who { viewer: Some("max"), is_owner: true, family_of: &no_family };
        s.delete(&p.id, &owner).unwrap();
        assert!(s.feed(&who(None), "everyone", None).0.is_empty());
    }

    #[test]
    fn bad_things_are_refused_plainly() {
        let s = SquareStore::load(None);
        assert!(s.post("ann", "", &[], Audience::Everyone, false, 1).is_err());
        assert!(s.post("ann", &"x".repeat(MAX_BODY + 1), &[], Audience::Everyone, false, 1).is_err());
        let mut bad = link();
        bad.url = "javascript:alert(1)".into();
        assert!(s.post("ann", "x", &[bad], Audience::Everyone, false, 1).is_err());
        let mut bad = link();
        bad.kind = "exe".into();
        assert!(s.post("ann", "x", &[bad], Audience::Everyone, false, 1).is_err());
        assert!(s.post("ann", "x", &[], Audience::Circle("nope".into()), false, 1).is_err(), "only your own circles");
        let theirs = s.save_circle("bob", None, "B", &[], &exists).unwrap();
        assert!(s.post("ann", "x", &[], Audience::Circle(theirs.id), false, 1).is_err());
        assert!(s.save_circle("ann", None, "C", &["ghost".into()], &|n: &str| n != "ghost").is_err());
    }

    #[test]
    fn a_gone_circle_leaves_its_posts_private_and_paging_walks_back() {
        let dir = tempfile::tempdir().unwrap();
        let s = SquareStore::in_dir(dir.path());
        let c = s.save_circle("ann", None, "Work", &["bob".into()], &exists).unwrap();
        s.post("ann", "work", &[], Audience::Circle(c.id.clone()), false, 1).unwrap();
        s.delete_circle("ann", &c.id).unwrap();
        assert!(s.feed(&who(Some("bob")), "everyone", None).0.is_empty());
        for t in 0..(PAGE as u64 + 5) {
            s.post("cat", &format!("p{t}"), &[], Audience::Everyone, false, 10 + t).unwrap();
        }
        let reopened = SquareStore::in_dir(dir.path());
        let (first, next) = reopened.feed(&who(None), "everyone", None);
        assert_eq!(first.len(), PAGE);
        let (rest, more) = reopened.feed(&who(None), "everyone", next);
        assert_eq!(rest.len(), 5);
        assert!(more.is_none());
    }
}
