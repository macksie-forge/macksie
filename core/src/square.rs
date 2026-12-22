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
const KINDS: [&str; 9] = [
    "link", "photo", "story", "book", "track", "video", "live", "place", "app",
];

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
    /// When the author last changed the words (shown as "edited").
    #[serde(default)]
    pub edited_at_unix: Option<u64>,
    /// This post passes another (public) post along.
    #[serde(default)]
    pub repost_of: Option<String>,
    #[serde(default)]
    pub poll: Option<Poll>,
    /// Pinned to the top of its author's page (one at a time).
    #[serde(default)]
    pub pinned: bool,
}

/// A question with two to six answers; one vote each, changeable until
/// it closes. Who voted for what is never shown, only the counts.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Poll {
    pub options: Vec<String>,
    #[serde(default)]
    pub votes: BTreeMap<String, usize>,
    pub closes_at_unix: u64,
}

impl Poll {
    pub fn counts(&self) -> Vec<usize> {
        let mut out = vec![0; self.options.len()];
        for &i in self.votes.values() {
            if let Some(n) = out.get_mut(i) {
                *n += 1;
            }
        }
        out
    }
}

pub const MAX_POLL_OPTIONS: usize = 6;
pub const MAX_FOLLOWS: usize = 5000;

/// The #words in a post, lower-cased, without the #, at most ten.
pub fn tags_of(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in body.split(|c: char| c.is_whitespace() || ",.;:!?()[]{}\"'".contains(c)) {
        let Some(word) = part.strip_prefix('#') else {
            continue;
        };
        let word: String = word
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if word.is_empty() || word.chars().count() > 40 || word.chars().all(|c| c.is_ascii_digit())
        {
            continue;
        }
        let word = word.to_lowercase();
        if !out.contains(&word) {
            out.push(word);
        }
        if out.len() == 10 {
            break;
        }
    }
    out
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
                _ => self
                    .marks
                    .get(*word)
                    .map(|set| set.contains(viewer))
                    .unwrap_or(false),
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
    /// member -> the people they follow. Following is public; it only
    /// fills the Following feed, it never ranks anything.
    #[serde(default)]
    follows: BTreeMap<String, BTreeSet<String>>,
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
    Ok(text
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect())
}

fn clean_url(url: &str) -> Result<String, String> {
    let url = url.trim();
    if url.len() > 2000 {
        return Err("That link is too long.".to_string());
    }
    // Links out must be web links; links in are the house's own pages.
    if url.starts_with("https://")
        || url.starts_with("http://")
        || (url.starts_with('/') && !url.starts_with("//"))
        || url.starts_with("#/")
    {
        return Ok(url.to_string());
    }
    Err("A link starts with https:// (or is a Macksie page).".to_string())
}

pub fn clean_attachment(a: &Attachment) -> Result<Attachment, String> {
    if !KINDS.contains(&a.kind.as_str()) {
        return Err("That kind of thing cannot be shared here.".to_string());
    }
    let image = if a.image.trim().is_empty() {
        String::new()
    } else {
        clean_url(&a.image)?
    };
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
            .and_then(|p| crate::state_seal::read(p).ok())
            .and_then(|b| serde_json::from_slice::<Data>(&b).ok())
            .unwrap_or_default();
        Self {
            path,
            data: Mutex::new(data),
        }
    }

    pub fn in_dir(dir: &Path) -> Self {
        Self::load(Some(dir.join("square.json")))
    }

    fn save(&self, data: &Data) -> AppResult<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let bytes =
            serde_json::to_vec(data).map_err(|e| format!("Could not shape the Plaza: {e}"))?;
        let bytes = crate::state_seal::seal_for(path, &bytes)?; // sealed at rest (state_seal)
        let tmp = path.with_extension("json.tmp");
        {
            let mut f = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&tmp)
                .map_err(|e| format!("Could not save the Plaza: {e}"))?;
            f.write_all(&bytes)
                .map_err(|e| format!("Could not save the Plaza: {e}"))?;
            f.sync_all()
                .map_err(|e| format!("Could not save the Plaza: {e}"))?;
        }
        fs::rename(&tmp, path).map_err(|e| format!("Could not save the Plaza: {e}"))?;
        Ok(())
    }

    fn kin_of(
        data: &Data,
        author: &str,
        family_of: &dyn Fn(&str) -> Vec<String>,
    ) -> BTreeSet<String> {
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
            Audience::Kin => {
                viewer.is_some_and(|v| Self::kin_of(data, &post.author, who.family_of).contains(&v))
            }
            Audience::Circle(id) => viewer.is_some_and(|v| {
                data.circles
                    .iter()
                    .any(|c| &c.id == id && c.owner == post.author && c.members.contains(&v))
            }),
        }
    }

    /// The feed, newest first. `view`: "everyone" (all the viewer may
    /// see), "kin" (posts from people in the viewer's circles), "mine",
    /// "following" (people the viewer follows, and the viewer),
    /// "circle:<id>" (posts from that circle's people), "author:<name>"
    /// (pinned post first), "tag:<word>", "search:<words>".
    pub fn feed(&self, who: &Who, view: &str, before: Option<u64>) -> (Vec<Post>, Option<u64>) {
        let Ok(data) = self.data.lock() else {
            return (Vec::new(), None);
        };
        let viewer = who.viewer.map(norm);
        let my_people: BTreeSet<String> = match (&viewer, view) {
            (Some(v), "kin") => Self::kin_of(&data, v, who.family_of),
            (Some(v), "following") => {
                let mut people = data.follows.get(v).cloned().unwrap_or_default();
                people.insert(v.clone());
                people
            }
            (Some(v), view) if view.starts_with("circle:") => data
                .circles
                .iter()
                .find(|c| c.id == view[7..] && &c.owner == v)
                .map(|c| c.members.clone())
                .unwrap_or_default(),
            _ => BTreeSet::new(),
        };
        let words: Vec<String> = view
            .strip_prefix("search:")
            .map(|q| {
                q.split_whitespace()
                    .map(str::to_lowercase)
                    .filter(|w| !w.is_empty())
                    .take(8)
                    .collect()
            })
            .unwrap_or_default();
        let tag = view
            .strip_prefix("tag:")
            .map(|t| t.trim_start_matches('#').to_lowercase());
        let author_page = view.strip_prefix("author:").map(norm);
        let mut out = Vec::new();
        let mut next = None;
        // An author's pinned post leads their page (first page only).
        if let (Some(a), None) = (&author_page, before) {
            if let Some(pin) = data
                .posts
                .iter()
                .rev()
                .find(|p| p.pinned && &p.author == a && Self::can_see(&data, p, who))
            {
                out.push(pin.clone());
            }
        }
        for post in data.posts.iter().rev() {
            if before.is_some_and(|b| post.created_at_unix >= b) {
                continue;
            }
            if author_page.is_some() && post.pinned && before.is_none() {
                continue;
            }
            let wanted = match view {
                "mine" => viewer.as_deref() == Some(post.author.as_str()),
                "kin" | "following" => my_people.contains(&post.author),
                v if v.starts_with("tag:") => tag
                    .as_ref()
                    .is_some_and(|t| tags_of(&post.body).contains(t)),
                v if v.starts_with("search:") => {
                    let hay = format!(
                        "{} {} {}",
                        post.body.to_lowercase(),
                        post.author,
                        post.attachments
                            .iter()
                            .map(|a| a.title.to_lowercase())
                            .collect::<Vec<_>>()
                            .join(" ")
                    );
                    !words.is_empty() && words.iter().all(|w| hay.contains(w.as_str()))
                }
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

    pub fn post(
        &self,
        author: &str,
        body: &str,
        attachments: &[Attachment],
        audience: Audience,
        held: bool,
        now: u64,
    ) -> Result<Post, String> {
        let author = norm(author);
        let body = clean_text(body, MAX_BODY)?;
        if attachments.len() > MAX_ATTACHMENTS {
            return Err(format!("At most {MAX_ATTACHMENTS} things in one post."));
        }
        let attachments = attachments
            .iter()
            .map(clean_attachment)
            .collect::<Result<Vec<_>, _>>()?;
        if body.is_empty() && attachments.is_empty() {
            return Err("Write something, or share something.".to_string());
        }
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The Plaza is busy.".to_string())?;
        if let Audience::Circle(id) = &audience {
            if !data
                .circles
                .iter()
                .any(|c| &c.id == id && c.owner == author)
            {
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
            edited_at_unix: None,
            repost_of: None,
            poll: None,
            pinned: false,
        };
        data.posts.push(post.clone());
        if data.posts.len() > MAX_POSTS {
            let extra = data.posts.len() - MAX_POSTS;
            data.posts.drain(..extra);
        }
        self.save(&data)?;
        Ok(post)
    }

    fn with_visible_post<T>(
        &self,
        id: &str,
        who: &Who,
        act: impl FnOnce(&mut Post) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The Plaza is busy.".to_string())?;
        let index = data
            .posts
            .iter()
            .position(|p| p.id == id)
            .ok_or("That post is not here.".to_string())?;
        if !Self::can_see(&data, &data.posts[index], who) {
            return Err("That post is not here.".to_string());
        }
        let result = act(&mut data.posts[index])?;
        self.save(&data)?;
        Ok(result)
    }

    /// A post with a poll: two to six answers, open for one to fourteen days.
    pub fn post_poll(
        &self,
        author: &str,
        body: &str,
        options: &[String],
        days: u64,
        audience: Audience,
        held: bool,
        now: u64,
    ) -> Result<Post, String> {
        let options = options
            .iter()
            .map(|o| clean_text(o, 80))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|o| !o.is_empty())
            .collect::<Vec<_>>();
        if options.len() < 2 || options.len() > MAX_POLL_OPTIONS {
            return Err(format!("A poll needs 2 to {MAX_POLL_OPTIONS} answers."));
        }
        if body.trim().is_empty() {
            return Err("Ask the question first.".to_string());
        }
        let post = self.post(author, body, &[], audience, held, now)?;
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The Plaza is busy.".to_string())?;
        let p = data
            .posts
            .iter_mut()
            .find(|p| p.id == post.id)
            .ok_or("That post is not here.".to_string())?;
        p.poll = Some(Poll {
            options,
            votes: BTreeMap::new(),
            closes_at_unix: now + days.clamp(1, 14) * 86_400,
        });
        let p = p.clone();
        self.save(&data)?;
        Ok(p)
    }

    /// Pass a public post along, with words of your own if you like.
    pub fn repost(
        &self,
        id: &str,
        who: &Who,
        body: &str,
        audience: Audience,
        held: bool,
        now: u64,
    ) -> Result<Post, String> {
        let viewer = who
            .viewer
            .map(norm)
            .ok_or("Sign in to pass a post along.".to_string())?;
        let original = {
            let data = self
                .data
                .lock()
                .map_err(|_| "The Plaza is busy.".to_string())?;
            let p = data
                .posts
                .iter()
                .find(|p| p.id == id)
                .ok_or("That post is not here.".to_string())?;
            if !Self::can_see(&data, p, who) {
                return Err("That post is not here.".to_string());
            }
            if p.audience != Audience::Everyone || p.held {
                return Err("Only posts shared with everyone can be passed along.".to_string());
            }
            // Passing along a pass-along passes along the first post.
            p.repost_of.clone().unwrap_or_else(|| p.id.clone())
        };
        let body = clean_text(body, MAX_BODY)?;
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The Plaza is busy.".to_string())?;
        if let Audience::Circle(cid) = &audience {
            if !data
                .circles
                .iter()
                .any(|c| &c.id == cid && c.owner == viewer)
            {
                return Err("That circle is not one of yours.".to_string());
            }
        }
        let post = Post {
            id: new_id(),
            author: viewer,
            body,
            attachments: Vec::new(),
            audience,
            created_at_unix: now,
            cheers: BTreeSet::new(),
            comments: Vec::new(),
            held,
            reports: BTreeSet::new(),
            marks: BTreeMap::new(),
            table_kept: false,
            edited_at_unix: None,
            repost_of: Some(original),
            poll: None,
            pinned: false,
        };
        data.posts.push(post.clone());
        if data.posts.len() > MAX_POSTS {
            let extra = data.posts.len() - MAX_POSTS;
            data.posts.drain(..extra);
        }
        self.save(&data)?;
        Ok(post)
    }

    /// The post a pass-along carries, if the viewer may still see it.
    pub fn original_of(&self, post: &Post, who: &Who) -> Option<Post> {
        let id = post.repost_of.as_ref()?;
        let data = self.data.lock().ok()?;
        data.posts
            .iter()
            .find(|p| &p.id == id)
            .filter(|p| Self::can_see(&data, p, who))
            .cloned()
    }

    /// The author changes their words (attachments stay as they were).
    pub fn edit(&self, id: &str, who: &Who, body: &str, now: u64) -> Result<Post, String> {
        let viewer = who
            .viewer
            .map(norm)
            .ok_or("Sign in to change a post.".to_string())?;
        let body = clean_text(body, MAX_BODY)?;
        self.with_visible_post(id, who, |p| {
            if p.author != viewer {
                return Err("Only the person who posted it can change it.".to_string());
            }
            if body.is_empty() && p.attachments.is_empty() && p.repost_of.is_none() {
                return Err("Write something, or remove the post instead.".to_string());
            }
            if p.poll.as_ref().is_some_and(|poll| !poll.votes.is_empty()) && body != p.body {
                return Err("People have voted, so the question stays as it was.".to_string());
            }
            p.body = body;
            p.edited_at_unix = Some(now);
            Ok(p.clone())
        })
    }

    /// One vote per person, changeable until the poll closes.
    pub fn vote(&self, id: &str, who: &Who, option: usize, now: u64) -> Result<Post, String> {
        let viewer = who.viewer.map(norm).ok_or("Sign in to vote.".to_string())?;
        self.with_visible_post(id, who, |p| {
            let poll = p
                .poll
                .as_mut()
                .ok_or("That post has no poll.".to_string())?;
            if now >= poll.closes_at_unix {
                return Err("That poll has closed.".to_string());
            }
            if option >= poll.options.len() {
                return Err("That is not one of the answers.".to_string());
            }
            poll.votes.insert(viewer, option);
            Ok(p.clone())
        })
    }

    /// Pin one of your posts to the top of your page (unpins the others).
    pub fn pin(&self, id: &str, who: &Who, on: bool) -> Result<Post, String> {
        let viewer = who
            .viewer
            .map(norm)
            .ok_or("Sign in to pin a post.".to_string())?;
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The Plaza is busy.".to_string())?;
        let index = data
            .posts
            .iter()
            .position(|p| p.id == id)
            .ok_or("That post is not here.".to_string())?;
        if data.posts[index].author != viewer {
            return Err("Only the person who posted it can pin it.".to_string());
        }
        if on {
            for p in data.posts.iter_mut().filter(|p| p.author == viewer) {
                p.pinned = false;
            }
        }
        data.posts[index].pinned = on;
        let p = data.posts[index].clone();
        self.save(&data)?;
        Ok(p)
    }

    /// Follow or stop following someone; returns whether you now follow.
    pub fn follow(
        &self,
        viewer: &str,
        name: &str,
        on: bool,
        member_exists: &dyn Fn(&str) -> bool,
    ) -> Result<bool, String> {
        let viewer = norm(viewer);
        let name = norm(name);
        if name == viewer {
            return Err("You are always in your own Following feed.".to_string());
        }
        if on && !member_exists(&name) {
            return Err("There is nobody here by that name.".to_string());
        }
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The Plaza is busy.".to_string())?;
        let set = data.follows.entry(viewer.clone()).or_default();
        if on {
            if set.len() >= MAX_FOLLOWS && !set.contains(&name) {
                return Err(format!("You can follow up to {MAX_FOLLOWS} people."));
            }
            set.insert(name);
        } else {
            set.remove(&name);
        }
        if set.is_empty() {
            data.follows.remove(&viewer);
        }
        self.save(&data)?;
        Ok(on)
    }

    pub fn following_of(&self, viewer: &str) -> Vec<String> {
        let Ok(data) = self.data.lock() else {
            return Vec::new();
        };
        data.follows
            .get(&norm(viewer))
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// A person's page: their counts, and whether the viewer follows them.
    pub fn person(&self, name: &str, who: &Who) -> (usize, usize, usize, bool) {
        let name = norm(name);
        let Ok(data) = self.data.lock() else {
            return (0, 0, 0, false);
        };
        let posts = data
            .posts
            .iter()
            .filter(|p| p.author == name && Self::can_see(&data, p, who))
            .count();
        let followers = data.follows.values().filter(|s| s.contains(&name)).count();
        let following = data.follows.get(&name).map(|s| s.len()).unwrap_or(0);
        let followed = who
            .viewer
            .map(norm)
            .is_some_and(|v| data.follows.get(&v).is_some_and(|s| s.contains(&name)));
        (posts, followers, following, followed)
    }

    /// The #words most used in public posts over the last week, with
    /// how many people used each (one person counts once per word).
    pub fn trending(&self, now: u64) -> Vec<(String, usize)> {
        let Ok(data) = self.data.lock() else {
            return Vec::new();
        };
        let since = now.saturating_sub(7 * 86_400);
        let mut people: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
        for p in data
            .posts
            .iter()
            .filter(|p| p.created_at_unix >= since && p.audience == Audience::Everyone && !p.held)
        {
            for t in tags_of(&p.body) {
                people.entry(t).or_default().insert(p.author.as_str());
            }
        }
        let mut out: Vec<(String, usize)> = people.into_iter().map(|(t, s)| (t, s.len())).collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        out.truncate(12);
        out
    }

    pub fn cheer(&self, id: &str, who: &Who) -> Result<Post, String> {
        let viewer = who
            .viewer
            .map(norm)
            .ok_or("Sign in to cheer.".to_string())?;
        self.with_visible_post(id, who, |p| {
            if !p.cheers.remove(&viewer) {
                p.cheers.insert(viewer);
            }
            Ok(p.clone())
        })
    }

    pub fn comment(&self, id: &str, who: &Who, body: &str, now: u64) -> Result<Post, String> {
        let viewer = who
            .viewer
            .map(norm)
            .ok_or("Sign in to answer.".to_string())?;
        let body = clean_text(body, MAX_COMMENT)?;
        if body.is_empty() {
            return Err("Write something first.".to_string());
        }
        self.with_visible_post(id, who, |p| {
            if p.comments.len() >= 1000 {
                return Err("This post has all the answers it can hold.".to_string());
            }
            p.comments.push(Comment {
                id: new_id(),
                author: viewer,
                body,
                created_at_unix: now,
            });
            Ok(p.clone())
        })
    }

    /// Place or withdraw one of the Ten Marks. Rise is the old cheer and
    /// Flag the old report. Nobody Sinks, Flags or Quarantines their own
    /// post. Three Flags hold the post for the Table unless the Table
    /// already let it stand.
    pub fn mark(&self, id: &str, who: &Who, word: &str) -> Result<Post, String> {
        let viewer = who
            .viewer
            .map(norm)
            .ok_or("Sign in to mark a post.".to_string())?;
        let mark = crate::table::Mark::parse(word)
            .ok_or("That is not one of the Ten Marks.".to_string())?;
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
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The Plaza is busy.".to_string())?;
        let post = data
            .posts
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or("That post is not here.".to_string())?;
        post.held = !stand;
        post.table_kept = stand;
        let post = post.clone();
        self.save(&data)?;
        Ok(post)
    }

    /// Posts people reported, or that are held, most reported first: the
    /// Round Table's Plaza queue.
    pub fn table_queue(&self) -> Result<Vec<Post>, String> {
        let data = self
            .data
            .lock()
            .map_err(|_| "The Plaza is busy.".to_string())?;
        let mut out: Vec<Post> = data
            .posts
            .iter()
            .filter(|p| {
                (!p.reports.is_empty() && !p.table_kept)
                    || p.held
                    || p.marks.get("quarantine").is_some_and(|set| !set.is_empty())
            })
            .cloned()
            .collect();
        out.sort_by_key(|p| std::cmp::Reverse(p.reports.len()));
        out.truncate(200);
        Ok(out)
    }

    pub fn report(&self, id: &str, who: &Who) -> Result<(), String> {
        let viewer = who
            .viewer
            .map(norm)
            .ok_or("Sign in to report.".to_string())?;
        self.with_visible_post(id, who, |p| {
            p.reports.insert(viewer);
            Ok(())
        })
    }

    /// The author, or the owner of the house, takes a post down.
    pub fn delete(&self, id: &str, who: &Who) -> Result<(), String> {
        let viewer = who.viewer.map(norm);
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The Plaza is busy.".to_string())?;
        let index = data
            .posts
            .iter()
            .position(|p| p.id == id)
            .ok_or("That post is not here.".to_string())?;
        if !(who.is_owner || viewer.as_deref() == Some(data.posts[index].author.as_str())) {
            return Err("Only the person who posted it can take it down.".to_string());
        }
        data.posts.remove(index);
        self.save(&data)?;
        Ok(())
    }

    pub fn delete_comment(
        &self,
        post_id: &str,
        comment_id: &str,
        who: &Who,
    ) -> Result<Post, String> {
        let viewer = who.viewer.map(norm).ok_or("Sign in first.".to_string())?;
        let is_owner = who.is_owner;
        self.with_visible_post(post_id, who, |p| {
            let index = p
                .comments
                .iter()
                .position(|c| c.id == comment_id)
                .ok_or("That answer is not here.".to_string())?;
            let c = &p.comments[index];
            if !(is_owner || c.author == viewer || p.author == viewer) {
                return Err(
                    "Only its writer or the post's author can remove an answer.".to_string()
                );
            }
            p.comments.remove(index);
            Ok(p.clone())
        })
    }

    pub fn circles_of(&self, owner: &str) -> Vec<Circle> {
        let owner = norm(owner);
        self.data
            .lock()
            .map(|d| {
                d.circles
                    .iter()
                    .filter(|c| c.owner == owner)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Make or change a circle; `id` None makes a new one.
    pub fn save_circle(
        &self,
        owner: &str,
        id: Option<&str>,
        name: &str,
        members: &[String],
        member_exists: &dyn Fn(&str) -> bool,
    ) -> Result<Circle, String> {
        let owner = norm(owner);
        let name = clean_text(name, 60)?;
        if name.is_empty() {
            return Err("Give the circle a name.".to_string());
        }
        if members.len() > MAX_CIRCLE_MEMBERS {
            return Err(format!(
                "A circle holds {MAX_CIRCLE_MEMBERS} people at most."
            ));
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
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The Plaza is busy.".to_string())?;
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
                let c = Circle {
                    id: new_id(),
                    owner,
                    name,
                    members: set,
                };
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
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The Plaza is busy.".to_string())?;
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
        Who {
            viewer,
            is_owner: false,
            family_of: &no_family,
        }
    }
    fn exists(_: &str) -> bool {
        true
    }
    fn link() -> Attachment {
        Attachment {
            kind: "link".into(),
            url: "https://example.com/a".into(),
            title: "A".into(),
            image: String::new(),
            note: String::new(),
        }
    }

    #[test]
    fn following_feed_holds_who_you_follow_and_you() {
        let s = SquareStore::load(None);
        s.post("bob", "from bob", &[], Audience::Everyone, false, 1)
            .unwrap();
        s.post("cat", "from cat", &[], Audience::Everyone, false, 2)
            .unwrap();
        s.post("ann", "from ann", &[], Audience::Everyone, false, 3)
            .unwrap();
        assert!(s.follow("ann", "bob", true, &exists).unwrap());
        assert!(s.follow("ann", "ann", true, &exists).is_err());
        let feed: Vec<_> = s
            .feed(&who(Some("ann")), "following", None)
            .0
            .into_iter()
            .map(|p| p.body)
            .collect();
        assert_eq!(feed, vec!["from ann", "from bob"]);
        assert_eq!(s.person("bob", &who(None)), (1, 1, 0, false));
        assert_eq!(s.person("bob", &who(Some("ann"))).3, true);
        s.follow("ann", "bob", false, &exists).unwrap();
        assert!(s.following_of("ann").is_empty());
    }

    #[test]
    fn pass_along_only_public_posts_and_always_the_first() {
        let s = SquareStore::load(None);
        let open = s
            .post(
                "ann",
                "for all #Butterflies",
                &[],
                Audience::Everyone,
                false,
                1,
            )
            .unwrap();
        let kin = s.post("ann", "kin", &[], Audience::Kin, false, 2).unwrap();
        let r1 = s
            .repost(
                &open.id,
                &who(Some("bob")),
                "look",
                Audience::Everyone,
                false,
                3,
            )
            .unwrap();
        assert_eq!(r1.repost_of.as_deref(), Some(open.id.as_str()));
        let r2 = s
            .repost(&r1.id, &who(Some("cat")), "", Audience::Everyone, false, 4)
            .unwrap();
        assert_eq!(
            r2.repost_of.as_deref(),
            Some(open.id.as_str()),
            "a pass-along of a pass-along carries the first"
        );
        assert!(
            s.repost(&kin.id, &who(Some("ann")), "", Audience::Everyone, false, 5)
                .is_err()
        );
        assert_eq!(s.original_of(&r2, &who(None)).unwrap().id, open.id);
        assert_eq!(
            tags_of("for all #Butterflies and #butterflies, #2026 #ok_go"),
            vec!["butterflies", "ok_go"]
        );
        let tagged: Vec<_> = s
            .feed(&who(None), "tag:butterflies", None)
            .0
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(tagged, vec![open.id.clone()]);
        let found: Vec<_> = s
            .feed(&who(None), "search:ALL butter", None)
            .0
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(found, vec![open.id.clone()]);
        assert_eq!(s.trending(10), vec![("butterflies".to_string(), 1)]);
    }

    #[test]
    fn edits_pins_and_polls_belong_to_their_author() {
        let s = SquareStore::load(None);
        let p = s
            .post("ann", "frist", &[], Audience::Everyone, false, 1)
            .unwrap();
        assert!(s.edit(&p.id, &who(Some("bob")), "mine now", 2).is_err());
        let e = s.edit(&p.id, &who(Some("ann")), "first", 2).unwrap();
        assert_eq!((e.body.as_str(), e.edited_at_unix), ("first", Some(2)));
        let q = s
            .post_poll(
                "ann",
                "Tea or ale?",
                &["Tea".into(), "Ale".into(), " ".into()],
                1,
                Audience::Everyone,
                false,
                3,
            )
            .unwrap();
        assert_eq!(q.poll.as_ref().unwrap().options.len(), 2);
        assert!(
            s.post_poll(
                "ann",
                "One?",
                &["Only".into()],
                1,
                Audience::Everyone,
                false,
                3
            )
            .is_err()
        );
        s.vote(&q.id, &who(Some("bob")), 1, 4).unwrap();
        let v = s.vote(&q.id, &who(Some("bob")), 0, 5).unwrap();
        assert_eq!(
            v.poll.as_ref().unwrap().counts(),
            vec![1, 0],
            "one vote each, changeable"
        );
        assert!(s.vote(&q.id, &who(None), 0, 5).is_err());
        assert!(
            s.vote(&q.id, &who(Some("cat")), 0, 3 + 86_400).is_err(),
            "closed"
        );
        assert!(
            s.edit(&q.id, &who(Some("ann")), "Wine?", 6).is_err(),
            "the question stays once voted"
        );
        assert!(s.pin(&p.id, &who(Some("bob")), true).is_err());
        s.pin(&p.id, &who(Some("ann")), true).unwrap();
        s.post("ann", "newest", &[], Audience::Everyone, false, 9)
            .unwrap();
        let page: Vec<_> = s
            .feed(&who(None), "author:ann", None)
            .0
            .into_iter()
            .map(|p| p.body)
            .collect();
        assert_eq!(
            page,
            vec!["first", "newest", "Tea or ale?"],
            "the pinned post leads, and only once"
        );
        s.pin(&q.id, &who(Some("ann")), true).unwrap();
        assert!(
            !s.feed(&who(None), "author:ann", None)
                .0
                .iter()
                .any(|x| x.id == p.id && x.pinned),
            "one pin at a time"
        );
    }

    #[test]
    fn each_audience_reaches_exactly_its_people() {
        let s = SquareStore::load(None);
        let fam = s
            .save_circle("ann", None, "Family", &["bob".into()], &exists)
            .unwrap();
        s.post("ann", "hello all", &[], Audience::Everyone, false, 1)
            .unwrap();
        s.post("ann", "kin only", &[], Audience::Kin, false, 2)
            .unwrap();
        s.post(
            "ann",
            "family only",
            &[],
            Audience::Circle(fam.id.clone()),
            false,
            3,
        )
        .unwrap();
        s.post("ann", "note to self", &[], Audience::OnlyMe, false, 4)
            .unwrap();
        let bodies = |v: Option<&str>| {
            s.feed(&who(v), "everyone", None)
                .0
                .into_iter()
                .map(|p| p.body)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            bodies(None),
            vec!["hello all"],
            "a visitor sees only Everyone"
        );
        assert_eq!(
            bodies(Some("cat")),
            vec!["hello all"],
            "a stranger member too"
        );
        assert_eq!(
            bodies(Some("bob")),
            vec!["family only", "kin only", "hello all"]
        );
        assert_eq!(
            bodies(Some("ANN")).len(),
            4,
            "the author sees all of their own"
        );
    }

    #[test]
    fn kin_feed_holds_the_viewers_people_and_family_counts_as_kin() {
        let fam = |name: &str| {
            if name == "ann" {
                vec!["kid".to_string()]
            } else {
                Vec::new()
            }
        };
        let s = SquareStore::load(None);
        s.save_circle("ann", None, "Friends", &["bob".into()], &exists)
            .unwrap();
        s.post("bob", "from bob", &[], Audience::Everyone, false, 1)
            .unwrap();
        s.post("cat", "from cat", &[], Audience::Everyone, false, 2)
            .unwrap();
        s.post("ann", "for kin", &[], Audience::Kin, false, 3)
            .unwrap();
        let ann = Who {
            viewer: Some("ann"),
            is_owner: false,
            family_of: &fam,
        };
        let kin: Vec<_> = s
            .feed(&ann, "kin", None)
            .0
            .into_iter()
            .map(|p| p.body)
            .collect();
        assert_eq!(kin, vec!["from bob"]);
        let kid = Who {
            viewer: Some("kid"),
            is_owner: false,
            family_of: &fam,
        };
        assert!(
            s.feed(&kid, "everyone", None)
                .0
                .iter()
                .any(|p| p.body == "for kin"),
            "family sees kin posts"
        );
    }

    #[test]
    fn the_ten_marks_count_collapse_and_three_flags_hold() {
        let s = SquareStore::load(None);
        let p = s
            .post("ann", "hello", &[], Audience::Everyone, false, 1)
            .unwrap();
        let p2 = s.mark(&p.id, &who(Some("bob")), "rise").unwrap();
        assert_eq!(p2.mark_counts()["rise"], 1);
        assert_eq!(p2.cheers.len(), 1, "Rise is the old cheer");
        assert!(
            s.mark(&p.id, &who(Some("ann")), "sink").is_err(),
            "no sinking your own post"
        );
        assert!(s.mark(&p.id, &who(Some("bob")), "shrug").is_err());
        let again = s.mark(&p.id, &who(Some("bob")), "rise").unwrap();
        assert_eq!(
            again.mark_counts()["rise"],
            0,
            "placing a held mark again withdraws it"
        );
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
        assert!(
            !s.mark(&p.id, &who(Some("f4")), "flag").unwrap().held,
            "the Table let it stand"
        );
    }

    #[test]
    fn held_posts_show_only_to_their_author_and_cheers_follow_sight() {
        let s = SquareStore::load(None);
        let held = s
            .post("troll", "held", &[], Audience::Everyone, true, 1)
            .unwrap();
        assert!(s.feed(&who(Some("bob")), "everyone", None).0.is_empty());
        assert_eq!(s.feed(&who(Some("troll")), "everyone", None).0.len(), 1);
        assert!(
            s.cheer(&held.id, &who(Some("bob"))).is_err(),
            "nobody cheers what they cannot see"
        );
        let open = s
            .post("ann", "open", &[], Audience::Everyone, false, 2)
            .unwrap();
        assert_eq!(
            s.cheer(&open.id, &who(Some("bob"))).unwrap().cheers.len(),
            1
        );
        assert_eq!(
            s.cheer(&open.id, &who(Some("bob"))).unwrap().cheers.len(),
            0,
            "a second cheer takes it back"
        );
        assert!(
            s.cheer(&open.id, &who(None)).is_err(),
            "visitors read, members cheer"
        );
        let p = s.comment(&open.id, &who(Some("bob")), "nice", 3).unwrap();
        let c = p.comments[0].id.clone();
        assert!(s.delete_comment(&open.id, &c, &who(Some("cat"))).is_err());
        assert!(
            s.delete_comment(&open.id, &c, &who(Some("ann")))
                .unwrap()
                .comments
                .is_empty(),
            "the author tends their post"
        );
    }

    #[test]
    fn only_the_author_or_the_owner_takes_a_post_down() {
        let s = SquareStore::load(None);
        let p = s
            .post("ann", "mine", &[link()], Audience::Everyone, false, 1)
            .unwrap();
        assert!(s.delete(&p.id, &who(Some("bob"))).is_err());
        let owner = Who {
            viewer: Some("max"),
            is_owner: true,
            family_of: &no_family,
        };
        s.delete(&p.id, &owner).unwrap();
        assert!(s.feed(&who(None), "everyone", None).0.is_empty());
    }

    #[test]
    fn bad_things_are_refused_plainly() {
        let s = SquareStore::load(None);
        assert!(
            s.post("ann", "", &[], Audience::Everyone, false, 1)
                .is_err()
        );
        assert!(
            s.post(
                "ann",
                &"x".repeat(MAX_BODY + 1),
                &[],
                Audience::Everyone,
                false,
                1
            )
            .is_err()
        );
        let mut bad = link();
        bad.url = "javascript:alert(1)".into();
        assert!(
            s.post("ann", "x", &[bad], Audience::Everyone, false, 1)
                .is_err()
        );
        let mut bad = link();
        bad.kind = "exe".into();
        assert!(
            s.post("ann", "x", &[bad], Audience::Everyone, false, 1)
                .is_err()
        );
        assert!(
            s.post("ann", "x", &[], Audience::Circle("nope".into()), false, 1)
                .is_err(),
            "only your own circles"
        );
        let theirs = s.save_circle("bob", None, "B", &[], &exists).unwrap();
        assert!(
            s.post("ann", "x", &[], Audience::Circle(theirs.id), false, 1)
                .is_err()
        );
        assert!(
            s.save_circle("ann", None, "C", &["ghost".into()], &|n: &str| n != "ghost")
                .is_err()
        );
    }

    #[test]
    fn a_gone_circle_leaves_its_posts_private_and_paging_walks_back() {
        let dir = tempfile::tempdir().unwrap();
        let s = SquareStore::in_dir(dir.path());
        let c = s
            .save_circle("ann", None, "Work", &["bob".into()], &exists)
            .unwrap();
        s.post("ann", "work", &[], Audience::Circle(c.id.clone()), false, 1)
            .unwrap();
        s.delete_circle("ann", &c.id).unwrap();
        assert!(s.feed(&who(Some("bob")), "everyone", None).0.is_empty());
        for t in 0..(PAGE as u64 + 5) {
            s.post(
                "cat",
                &format!("p{t}"),
                &[],
                Audience::Everyone,
                false,
                10 + t,
            )
            .unwrap();
        }
        let reopened = SquareStore::in_dir(dir.path());
        let (first, next) = reopened.feed(&who(None), "everyone", None);
        assert_eq!(first.len(), PAGE);
        let (rest, more) = reopened.feed(&who(None), "everyone", next);
        assert_eq!(rest.len(), 5);
        assert!(more.is_none());
    }
}
