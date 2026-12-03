//! The Forge (space 17) — in-Core code repositories.
//!
//! A member founds a repo, browses its tree and files in the
//! app, and clones / pushes it with real git over the Core's
//! own HTTP surface (smart-HTTP, stateless RPC, served by the
//! system `git` binary — the same git that stands on every
//! desk). The GitHub repo stays the public mirror; this is the
//! in-app face, not a replacement for it.
//!
//! Storage: the ledger rests in `forge.json` in the state dir
//! (0600, tmp+rename through the atomic private-file helper),
//! and each repo's bare git directory rests under
//! `forge-repos/<owner>/<name>.git` beside it — inside the
//! member's own Macksie storage area, nowhere else.
//!
//! Permissions, plainly: a private repo does not exist for
//! anyone but its owner (the one no-oracle sentence answers
//! every road). A public repo may be read and cloned by any
//! signed-in member, but only its owner may push to it or
//! delete it.

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
};

pub const FORGE_FILE: &str = "forge.json";
pub const FORGE_REPOS_DIR: &str = "forge-repos";

/// The one no-oracle sentence: an unknown repo and another
/// member's private repo answer exactly the same words.
pub const NO_SUCH_REPO: &str = "No such repo stands in the Forge.";

pub const MAX_NAME_CHARS: usize = 64;
pub const MAX_DESCRIPTION_CHARS: usize = 500;
pub const MAX_REPOS_PER_MEMBER: usize = 100;
/// A file read answers at most this many bytes; a bigger blob
/// is refused plainly rather than truncated silently.
pub const MAX_FILE_BYTES: u64 = 512 * 1024;
const BINARY_SNIFF_BYTES: usize = 8192;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RepoVisibility {
    #[default]
    Private,
    Public,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ForgeRepo {
    pub id: String,
    pub owner: String,
    pub name: String,
    pub description: String,
    pub visibility: RepoVisibility,
    pub created_at: u64,
    pub default_branch: String,
}

#[derive(Default, Deserialize, Serialize)]
struct ForgeData {
    repos: Vec<ForgeRepo>,
}

pub struct ForgeStore {
    path: PathBuf,
    repos_dir: PathBuf,
    inner: Mutex<ForgeData>,
}

pub fn load_forge_store(base_dir: Option<&Path>) -> AppResult<ForgeStore> {
    let dir = state_dir(base_dir)?;
    fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    ForgeStore::load_from_paths(dir.join(FORGE_FILE), dir.join(FORGE_REPOS_DIR))
}

impl ForgeStore {
    pub fn load_from_paths(path: PathBuf, repos_dir: PathBuf) -> AppResult<Self> {
        let data: ForgeData = if path.exists() {
            let bytes = fs::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the forge store: {error}"))?
        } else {
            ForgeData::default()
        };
        fs::create_dir_all(&repos_dir)
            .map_err(|error| format!("Could not create {}: {error}", repos_dir.display()))?;
        Ok(Self {
            path,
            repos_dir,
            inner: Mutex::new(data),
        })
    }

    fn save(&self, data: &ForgeData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the forge store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, ForgeData>> {
        self.inner
            .lock()
            .map_err(|_| "Forge lock failed".to_string())
    }

    /// The bare git directory for one repo. Owner and name are
    /// validated before they ever reach a path (see
    /// `valid_owner` / `valid_name`), so this join cannot walk.
    pub fn repo_dir(&self, owner: &str, name: &str) -> PathBuf {
        self.repos_dir.join(owner).join(format!("{name}.git"))
    }

    pub fn create_repo(
        &self,
        caller: &str,
        name: &str,
        description: &str,
        visibility: RepoVisibility,
        now: u64,
    ) -> AppResult<ForgeRepo> {
        let owner = valid_owner(caller)?;
        let name = valid_name(name)?;
        let description = description.trim().to_string();
        if description.chars().count() > MAX_DESCRIPTION_CHARS {
            return Err(format!(
                "A repo's description is at most {MAX_DESCRIPTION_CHARS} letters."
            ));
        }
        {
            let data = self.lock()?;
            if data.repos.iter().filter(|repo| repo.owner == owner).count() >= MAX_REPOS_PER_MEMBER
            {
                return Err(format!(
                    "The Forge holds at most {MAX_REPOS_PER_MEMBER} repos per member."
                ));
            }
            if data
                .repos
                .iter()
                .any(|repo| repo.owner == owner && repo.name.eq_ignore_ascii_case(&name))
            {
                return Err("You already keep a repo by that name.".to_string());
            }
        }
        let dir = self.repo_dir(&owner, &name);
        if dir.exists() {
            return Err("You already keep a repo by that name.".to_string());
        }
        if let Some(parent) = dir.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
        }
        let output = Command::new("git")
            .args(["init", "--bare", "-b", "main"])
            .arg(&dir)
            .output()
            .map_err(|error| format!("Could not run git init: {error}"))?;
        if !output.status.success() {
            let _ = fs::remove_dir_all(&dir);
            return Err(format!(
                "git init failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        // Smart-HTTP pushes run through `git receive-pack` in
        // stateless mode; a bare repo accepts them as-is. The
        // http-backend knobs are unnecessary on this road.
        let repo = ForgeRepo {
            id: uuid::Uuid::new_v4().to_string(),
            owner,
            name,
            description,
            visibility,
            created_at: now,
            default_branch: "main".to_string(),
        };
        let mut data = self.lock()?;
        data.repos.push(repo.clone());
        if let Err(error) = self.save(&data) {
            drop(data);
            let _ = fs::remove_dir_all(&dir);
            return Err(error);
        }
        Ok(repo)
    }

    pub fn list_mine(&self, caller: &str) -> AppResult<Vec<ForgeRepo>> {
        let owner = valid_owner(caller)?;
        let data = self.lock()?;
        Ok(data
            .repos
            .iter()
            .filter(|repo| repo.owner == owner)
            .cloned()
            .collect())
    }

    /// Every public repo, whoever owns it — the reading shelf.
    pub fn list_public(&self) -> AppResult<Vec<ForgeRepo>> {
        let data = self.lock()?;
        Ok(data
            .repos
            .iter()
            .filter(|repo| repo.visibility == RepoVisibility::Public)
            .cloned()
            .collect())
    }

    fn find(&self, owner: &str, name: &str) -> AppResult<ForgeRepo> {
        let owner = valid_owner(owner)?;
        let data = self.lock()?;
        data.repos
            .iter()
            .find(|repo| repo.owner == owner && repo.name.eq_ignore_ascii_case(name))
            .cloned()
            .ok_or_else(|| NO_SUCH_REPO.to_string())
    }

    /// A repo as `caller` may see it: their own, or a public one.
    pub fn get_repo(&self, caller: &str, owner: &str, name: &str) -> AppResult<ForgeRepo> {
        let caller = valid_owner(caller)?;
        let repo = self.find(owner, name)?;
        if repo.owner != caller && repo.visibility != RepoVisibility::Public {
            return Err(NO_SUCH_REPO.to_string());
        }
        Ok(repo)
    }

    /// Only the owner may read a repo for transport when it is
    /// private; public repos may be cloned by any member.
    pub fn can_read(&self, caller: &str, owner: &str, name: &str) -> bool {
        self.get_repo(caller, owner, name).is_ok()
    }

    pub fn delete_repo(&self, caller: &str, owner: &str, name: &str) -> AppResult<ForgeRepo> {
        let caller = valid_owner(caller)?;
        let repo = self.find(owner, name)?;
        if repo.owner != caller {
            return Err(NO_SUCH_REPO.to_string());
        }
        let dir = self.repo_dir(&repo.owner, &repo.name);
        let mut data = self.lock()?;
        data.repos.retain(|standing| standing.id != repo.id);
        self.save(&data)?;
        drop(data);
        if dir.exists() {
            fs::remove_dir_all(&dir)
                .map_err(|error| format!("Could not remove {}: {error}", dir.display()))?;
        }
        Ok(repo)
    }

    // --- browsing, through the system git binary -------------

    fn git(&self, repo: &ForgeRepo, args: &[&str]) -> AppResult<Vec<u8>> {
        git_in(&self.repo_dir(&repo.owner, &repo.name), args)
    }

    fn resolve_ref(&self, repo: &ForgeRepo, requested: Option<&str>) -> AppResult<String> {
        let requested = requested.map(str::trim).filter(|value| !value.is_empty());
        if let Some(reference) = requested {
            if reference.contains(|c: char| {
                c.is_whitespace() || c == '~' || c == '^' || c == ':' || c == '\\'
            }) {
                return Err("That ref does not stand in this repo.".to_string());
            }
            // Must resolve to a commit before it is used anywhere.
            self.git(
                repo,
                &["rev-parse", "--verify", &format!("{reference}^{{commit}}")],
            )
            .map_err(|_| "That ref does not stand in this repo.".to_string())?;
            return Ok(reference.to_string());
        }
        // No ref offered: HEAD, if the repo has any commit yet.
        self.git(repo, &["rev-parse", "--verify", "HEAD^{commit}"])
            .map(|_| "HEAD".to_string())
            .map_err(|_| "This repo has no commits yet.".to_string())
    }

    /// One level of the tree at `path` ("" = the root).
    pub fn list_tree(
        &self,
        caller: &str,
        owner: &str,
        name: &str,
        reference: Option<&str>,
        path: &str,
    ) -> AppResult<Vec<TreeEntry>> {
        let repo = self.get_repo(caller, owner, name)?;
        let path = clean_repo_path(path)?;
        let reference = match self.resolve_ref(&repo, reference) {
            Ok(reference) => reference,
            Err(error) if error == "This repo has no commits yet." => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let spec = if path.is_empty() {
            reference.clone()
        } else {
            format!("{reference}:{path}")
        };
        let out = self
            .git(&repo, &["ls-tree", "-z", &spec])
            .map_err(|_| "That path does not stand in this repo.".to_string())?;
        let mut entries = Vec::new();
        for record in out.split(|byte| *byte == 0) {
            if record.is_empty() {
                continue;
            }
            let record = String::from_utf8_lossy(record).to_string();
            // "<mode> <type> <sha>\t<name>"
            let (meta, entry_name) = record
                .split_once('\t')
                .ok_or_else(|| "Could not read the tree.".to_string())?;
            let mut parts = meta.split(' ');
            let _mode = parts.next();
            let kind = parts.next().unwrap_or("");
            let sha = parts.next().unwrap_or("").to_string();
            let size = if kind == "blob" {
                self.git(&repo, &["cat-file", "-s", &sha])
                    .ok()
                    .and_then(|bytes| String::from_utf8_lossy(&bytes).trim().parse::<u64>().ok())
            } else {
                None
            };
            entries.push(TreeEntry {
                name: entry_name.to_string(),
                path: if path.is_empty() {
                    entry_name.to_string()
                } else {
                    format!("{path}/{entry_name}")
                },
                kind: if kind == "tree" {
                    "dir".to_string()
                } else {
                    "file".to_string()
                },
                size,
                sha,
            });
        }
        Ok(entries)
    }

    /// A file's bytes at a ref, with the size cap and binary
    /// detection the face needs.
    pub fn read_file(
        &self,
        caller: &str,
        owner: &str,
        name: &str,
        reference: Option<&str>,
        path: &str,
    ) -> AppResult<FileRead> {
        let repo = self.get_repo(caller, owner, name)?;
        let path = clean_repo_path(path)?;
        if path.is_empty() {
            return Err("Name a file to read.".to_string());
        }
        let reference = self.resolve_ref(&repo, reference)?;
        let spec = format!("{reference}:{path}");
        let size_bytes = self
            .git(&repo, &["cat-file", "-s", &spec])
            .map_err(|_| "That file does not stand in this repo.".to_string())?;
        let size: u64 = String::from_utf8_lossy(&size_bytes)
            .trim()
            .parse()
            .map_err(|_| "Could not read that file.".to_string())?;
        if size > MAX_FILE_BYTES {
            return Err(format!(
                "That file is {size} bytes — the Forge face reads at most {MAX_FILE_BYTES} bytes at a time."
            ));
        }
        let bytes = self
            .git(&repo, &["cat-file", "-p", &spec])
            .map_err(|_| "That file does not stand in this repo.".to_string())?;
        Ok(file_read(path, bytes))
    }

    /// The README at the repo root, raw and rendered. The
    /// rendering is the Forge's own: markdown escaped first,
    /// then a small line-based shape (headings, lists, code
    /// fences, paragraphs) — no raw HTML from a repo ever
    /// reaches a face unescaped.
    pub fn readme(&self, caller: &str, owner: &str, name: &str) -> AppResult<ReadmeRead> {
        let repo = self.get_repo(caller, owner, name)?;
        for candidate in ["README.md", "readme.md", "README", "Readme.md"] {
            if let Ok(read) = self.read_file(caller, owner, name, None, candidate) {
                if read.binary {
                    return Err("The README is not plain text.".to_string());
                }
                let raw = read.text.clone().unwrap_or_default();
                return Ok(ReadmeRead {
                    path: candidate.to_string(),
                    raw: raw.clone(),
                    html: render_markdown_safe(&raw),
                });
            }
        }
        let _ = repo;
        Err("This repo has no README yet.".to_string())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TreeEntry {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub size: Option<u64>,
    pub sha: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FileRead {
    pub path: String,
    pub size: u64,
    pub binary: bool,
    pub text: Option<String>,
    pub content_base64: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ReadmeRead {
    pub path: String,
    pub raw: String,
    pub html: String,
}

fn file_read(path: String, bytes: Vec<u8>) -> FileRead {
    let size = bytes.len() as u64;
    let sniff = &bytes[..bytes.len().min(BINARY_SNIFF_BYTES)];
    let binary = sniff.contains(&0) || std::str::from_utf8(&bytes).is_err();
    if binary {
        FileRead {
            path,
            size,
            binary: true,
            text: None,
            content_base64: Some(STANDARD.encode(&bytes)),
        }
    } else {
        FileRead {
            path,
            size,
            binary: false,
            text: Some(String::from_utf8_lossy(&bytes).to_string()),
            content_base64: None,
        }
    }
}

/// Run git against one bare repo dir and return stdout, or a
/// plain error carrying stderr's first line.
pub fn git_in(dir: &Path, args: &[&str]) -> AppResult<Vec<u8>> {
    let output = Command::new("git")
        .arg("--git-dir")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|error| format!("Could not run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.first().copied().unwrap_or(""),
            String::from_utf8_lossy(&output.stderr)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
        ));
    }
    Ok(output.stdout)
}

/// Run a stateless smart-HTTP service (`git upload-pack` /
/// `git receive-pack`) for one repo: request body in, response
/// bytes out. This is the real git transport — the same
/// protocol a git client speaks to any host.
pub fn git_stateless(
    dir: &Path,
    service: &str,
    advertise: bool,
    body: &[u8],
) -> AppResult<Vec<u8>> {
    let mut command = Command::new("git");
    command.arg(service).arg("--stateless-rpc");
    if advertise {
        command.arg("--advertise-refs");
    }
    command
        .arg(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("Could not run git {service}: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        // A closed pipe on an empty-body advertise is fine.
        let _ = stdin.write_all(body);
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("Could not run git {service}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {service} failed: {}",
            String::from_utf8_lossy(&output.stderr)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
        ));
    }
    Ok(output.stdout)
}

/// One pkt-line, as the smart-HTTP advertisement opens with.
pub fn pkt_line(payload: &str) -> Vec<u8> {
    let len = payload.len() + 4;
    format!("{len:04x}{payload}").into_bytes()
}

pub fn valid_owner(raw: &str) -> AppResult<String> {
    let owner = raw.trim().to_lowercase();
    if owner.is_empty()
        || owner.len() > 64
        || !owner
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        || owner.starts_with('.')
        || owner.contains("..")
    {
        return Err("That member name cannot keep repos.".to_string());
    }
    Ok(owner)
}

pub fn valid_name(raw: &str) -> AppResult<String> {
    let name = raw.trim().to_string();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        || name.starts_with('.')
        || name.ends_with(".git")
        || name.contains("..")
    {
        return Err(
            "A repo's name is 1 to 64 letters, numbers, dashes, underscores, or dots.".to_string(),
        );
    }
    Ok(name)
}

/// A path inside a repo: relative, no walking out, no git
/// surprises. Empty means the root.
pub fn clean_repo_path(raw: &str) -> AppResult<String> {
    let path = raw.trim().trim_matches('/');
    if path.is_empty() {
        return Ok(String::new());
    }
    if path.contains('\\') || path.starts_with('/') {
        return Err("That path does not stand in this repo.".to_string());
    }
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err("That path does not stand in this repo.".to_string());
        }
    }
    Ok(path.to_string())
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// Minimal, safe markdown: escape everything first, then shape
/// headings, bullet lists, code fences, and paragraphs. Links
/// and emphasis are left as literal text — plain and honest
/// beats clever and unsafe for a first face.
pub fn render_markdown_safe(markdown: &str) -> String {
    let mut html = String::new();
    let mut in_code = false;
    let mut in_list = false;
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            if in_code {
                html.push_str("</code></pre>");
                in_code = false;
            } else {
                html.push_str("<pre><code>");
                in_code = true;
            }
            continue;
        }
        if in_code {
            html.push_str(&escape_html(line));
            html.push('\n');
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            continue;
        }
        if let Some((level, text)) = heading(trimmed) {
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            html.push_str(&format!("<h{level}>{}</h{level}>", escape_html(text)));
            continue;
        }
        if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            if !in_list {
                html.push_str("<ul>");
                in_list = true;
            }
            html.push_str(&format!("<li>{}</li>", escape_html(item)));
            continue;
        }
        if in_list {
            html.push_str("</ul>");
            in_list = false;
        }
        html.push_str(&format!("<p>{}</p>", escape_html(trimmed)));
    }
    if in_list {
        html.push_str("</ul>");
    }
    if in_code {
        html.push_str("</code></pre>");
    }
    html
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ') {
        Some((hashes, line[hashes + 1..].trim()))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn store() -> (tempfile::TempDir, ForgeStore) {
        let dir = tempdir().expect("temp dir");
        let store = ForgeStore::load_from_paths(
            dir.path().join("forge.json"),
            dir.path().join("forge-repos"),
        )
        .expect("forge store");
        (dir, store)
    }

    fn seed_commit(store: &ForgeStore, repo: &ForgeRepo) {
        // Land a commit the way a member would: clone the bare
        // repo, commit, push back.
        seed_commit_with_git(&store.repo_dir(&repo.owner, &repo.name));
    }

    fn seed_commit_with_git(dir: &Path) {
        let scratch = tempdir().expect("scratch");
        let work = scratch.path().join("work");
        let run = |args: &[&str], cwd: &Path| {
            let output = Command::new("git")
                .args(args)
                .current_dir(cwd)
                .output()
                .expect("git");
            assert!(
                output.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        };
        run(
            &[
                "clone",
                "--quiet",
                dir.to_str().unwrap(),
                work.to_str().unwrap(),
            ],
            scratch.path(),
        );
        fs::write(
            work.join("README.md"),
            "# Hello Forge\n\n- one\n- two\n\nSome <script>alert(1)</script> text.\n",
        )
        .unwrap();
        fs::write(work.join("code.rs"), "fn main() {}\n").unwrap();
        fs::create_dir_all(work.join("src")).unwrap();
        fs::write(work.join("src/lib.rs"), "pub fn x() {}\n").unwrap();
        run(&["add", "."], &work);
        run(
            &[
                "-c",
                "user.email=lab@macksie.test",
                "-c",
                "user.name=Lab",
                "commit",
                "--quiet",
                "-m",
                "seed",
            ],
            &work,
        );
        run(&["push", "--quiet", "origin", "HEAD:main"], &work);
    }

    #[test]
    fn create_list_and_permissions() {
        let (_dir, store) = store();
        let repo = store
            .create_repo("Knight", "demo", "a demo", RepoVisibility::Private, 10)
            .expect("create");
        assert_eq!(repo.owner, "knight");
        assert_eq!(store.list_mine("knight").unwrap().len(), 1);
        assert!(store.list_public().unwrap().is_empty());
        // Another member cannot see a private repo at all.
        assert_eq!(
            store.get_repo("dame-lab", "knight", "demo").unwrap_err(),
            NO_SUCH_REPO
        );
        // Public repos are readable by any member.
        store
            .create_repo("knight", "open", "", RepoVisibility::Public, 11)
            .expect("create public");
        assert!(store.get_repo("dame-lab", "knight", "open").is_ok());
        assert_eq!(store.list_public().unwrap().len(), 1);
        // Duplicate names refuse; bad names refuse.
        assert!(
            store
                .create_repo("knight", "demo", "", RepoVisibility::Private, 12)
                .is_err()
        );
        assert!(
            store
                .create_repo("knight", "../evil", "", RepoVisibility::Private, 12)
                .is_err()
        );
        assert!(
            store
                .create_repo("knight", "a/b", "", RepoVisibility::Private, 12)
                .is_err()
        );
        // Only the owner deletes.
        assert_eq!(
            store.delete_repo("dame-lab", "knight", "demo").unwrap_err(),
            NO_SUCH_REPO
        );
        assert!(store.delete_repo("knight", "knight", "demo").is_ok());
        assert!(
            store
                .list_mine("knight")
                .unwrap()
                .iter()
                .all(|r| r.name != "demo")
        );
    }

    #[test]
    fn tree_file_readme_and_caps() {
        let (_dir, store) = store();
        let repo = store
            .create_repo("knight", "demo", "", RepoVisibility::Private, 10)
            .expect("create");
        // Empty repo: tree is empty, file reads refuse plainly.
        assert!(
            store
                .list_tree("knight", "knight", "demo", None, "")
                .unwrap()
                .is_empty()
        );
        seed_commit(&store, &repo);
        let root = store
            .list_tree("knight", "knight", "demo", None, "")
            .unwrap();
        let names: Vec<&str> = root.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"README.md"));
        assert!(names.contains(&"src"));
        let src = store
            .list_tree("knight", "knight", "demo", None, "src")
            .unwrap();
        assert_eq!(src.len(), 1);
        assert_eq!(src[0].path, "src/lib.rs");
        let file = store
            .read_file("knight", "knight", "demo", None, "code.rs")
            .unwrap();
        assert!(!file.binary);
        assert_eq!(file.text.as_deref(), Some("fn main() {}\n"));
        // Path walking refuses.
        assert!(
            store
                .read_file("knight", "knight", "demo", None, "../secret")
                .is_err()
        );
        // Private repo: another member's reads hit the no-oracle sentence.
        assert_eq!(
            store
                .list_tree("dame-lab", "knight", "demo", None, "")
                .unwrap_err(),
            NO_SUCH_REPO
        );
        // README renders escaped.
        let readme = store.readme("knight", "knight", "demo").unwrap();
        assert!(readme.html.contains("<h1>Hello Forge</h1>"));
        assert!(readme.html.contains("&lt;script&gt;"));
        assert!(!readme.html.contains("<script>alert"));
    }

    #[test]
    fn binary_and_large_files() {
        let (_dir, store) = store();
        let repo = store
            .create_repo("knight", "bin", "", RepoVisibility::Private, 10)
            .expect("create");
        let dir = store.repo_dir(&repo.owner, &repo.name);
        let scratch = tempdir().expect("scratch");
        let work = scratch.path().join("w");
        let run = |args: &[&str], cwd: &Path| {
            let output = Command::new("git")
                .args(args)
                .current_dir(cwd)
                .output()
                .expect("git");
            assert!(
                output.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        };
        run(
            &[
                "clone",
                "--quiet",
                dir.to_str().unwrap(),
                work.to_str().unwrap(),
            ],
            scratch.path(),
        );
        fs::write(work.join("blob.bin"), vec![0u8, 1, 2, 0, 255]).unwrap();
        fs::write(
            work.join("big.txt"),
            vec![b'a'; (MAX_FILE_BYTES as usize) + 1],
        )
        .unwrap();
        run(&["add", "."], &work);
        run(
            &[
                "-c",
                "user.email=lab@macksie.test",
                "-c",
                "user.name=Lab",
                "commit",
                "--quiet",
                "-m",
                "bin",
            ],
            &work,
        );
        run(&["push", "--quiet", "origin", "HEAD:main"], &work);
        let bin = store
            .read_file("knight", "knight", "bin", None, "blob.bin")
            .unwrap();
        assert!(bin.binary);
        assert!(bin.text.is_none());
        assert!(bin.content_base64.is_some());
        let big = store.read_file("knight", "knight", "bin", None, "big.txt");
        assert!(big.is_err(), "oversize file must refuse, got {big:?}");
    }

    #[test]
    fn markdown_render_escapes_and_shapes() {
        let html = render_markdown_safe("# T\n\n- a\n- b\n\n```\n<x>\n```\n");
        assert!(html.contains("<h1>T</h1>"));
        assert!(html.contains("<li>a</li>"));
        assert!(html.contains("&lt;x&gt;"));
    }
}
