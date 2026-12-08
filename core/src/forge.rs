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
//!
//! Git tokens: a member may mint long-lived tokens scoped to
//! Forge git transport only, so a git client is not handed the
//! member's expiring session token. Only the token's SHA-256
//! hash rests in the ledger — the plain token is shown once,
//! at minting. A git token authenticates nothing else: the
//! general API roads resolve members from the accounts store
//! alone, so a git token presented there is refused like any
//! other unknown token. Revoking a token stops it at once.
//!
//! A token may also be limited to named repos of its owner:
//! outside that list it answers exactly like a token that does
//! not exist, so the transport never says why it refused. A
//! token with no repo list stands as before — every repo its
//! owner may reach. A token can never be scoped to a repo its
//! owner does not own.

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use getrandom::fill;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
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
/// The total-size cap for one repo, on disk (run #9, lane E).
/// This is a product limit, not a technical one: 1 GiB holds a
/// generous personal project — code, history and all — while
/// keeping one repo from eating a personal node's disk whole.
/// A push that would take a repo past it is refused with a
/// plain error and rolled back, so the repo stands exactly as
/// it was (see `receive_pack`).
pub const MAX_REPO_BYTES: u64 = 1024 * 1024 * 1024;
const BINARY_SNIFF_BYTES: usize = 8192;

/// Git tokens carry this prefix, so a leaked string names
/// itself and the transport can refuse non-git tokens early.
pub const GIT_TOKEN_PREFIX: &str = "mgt_";
pub const MAX_GIT_TOKEN_LABEL_CHARS: usize = 80;
pub const MAX_GIT_TOKENS_PER_MEMBER: usize = 20;
/// One no-oracle sentence for an unknown git token id and
/// another member's git token id alike.
pub const NO_SUCH_GIT_TOKEN: &str = "No such git token stands in the Forge.";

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

/// A minted git token as it rests in the ledger: the hash of
/// the plain token, never the token itself (the accounts
/// store's shape for its session tokens, kept here because the
/// scope is Forge-only).
#[derive(Clone, Debug, Deserialize, Serialize)]
struct GitTokenRecord {
    id: String,
    owner: String,
    label: String,
    token_hash: String,
    created_at: u64,
    #[serde(default)]
    last_used_at: Option<u64>,
    /// The repos this token is limited to, by their standing
    /// names. Empty — including every ledger written before
    /// repo scoping — means the token is not repo-scoped and
    /// stands exactly as tokens always have.
    #[serde(default)]
    repos: Vec<String>,
}

/// A git token as its owner may see it after minting: no hash,
/// no secret — those never leave the store again.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GitTokenView {
    pub id: String,
    pub owner: String,
    pub label: String,
    pub created_at: u64,
    pub last_used_at: Option<u64>,
    /// The repos this token is limited to (empty = not
    /// repo-scoped). Names are not secrets, so the owner may
    /// see them in the token list like the label.
    pub repos: Vec<String>,
}

impl From<&GitTokenRecord> for GitTokenView {
    fn from(record: &GitTokenRecord) -> Self {
        Self {
            id: record.id.clone(),
            owner: record.owner.clone(),
            label: record.label.clone(),
            created_at: record.created_at,
            last_used_at: record.last_used_at,
            repos: record.repos.clone(),
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
struct ForgeData {
    repos: Vec<ForgeRepo>,
    #[serde(default)]
    git_tokens: Vec<GitTokenRecord>,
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

    // --- git tokens -------------------------------------------
    //
    // Long-lived, Forge-git-only credentials. Minting returns
    // the plain token exactly once; the ledger keeps only its
    // hash, so a read of forge.json yields nothing spendable.

    /// Mint a git token for `caller`, optionally limited to
    /// the named repos in `repos` (an empty list = not
    /// repo-scoped, the standing behaviour). Returns the public
    /// view and the plain token — the one and only time the
    /// plain token exists outside the member's own git client.
    pub fn create_git_token(
        &self,
        caller: &str,
        label: &str,
        repos: &[String],
        now: u64,
    ) -> AppResult<(GitTokenView, String)> {
        let owner = valid_owner(caller)?;
        let label = label.trim().to_string();
        if label.chars().count() > MAX_GIT_TOKEN_LABEL_CHARS {
            return Err(format!(
                "A git token's label is at most {MAX_GIT_TOKEN_LABEL_CHARS} letters."
            ));
        }
        // A scope can never name more repos than a member can
        // own; a longer list is refused whole rather than
        // walked entry by entry.
        if repos.len() > MAX_REPOS_PER_MEMBER {
            return Err(format!(
                "A git token's scope names at most {MAX_REPOS_PER_MEMBER} repos."
            ));
        }
        let plain = new_git_token()?;
        let mut data = self.lock()?;
        // Resolve the requested scope to the caller's own
        // repos, by their standing names. A name that is not
        // one of the caller's repos — another member's repo,
        // or no repo at all — answers the one no-oracle
        // sentence: a token can never be scoped to a repo its
        // owner does not own.
        let mut scoped: Vec<String> = Vec::new();
        for raw in repos {
            let name = valid_name(raw)?;
            let repo = data
                .repos
                .iter()
                .find(|repo| repo.owner == owner && repo.name.eq_ignore_ascii_case(&name))
                .ok_or_else(|| NO_SUCH_REPO.to_string())?;
            if !scoped
                .iter()
                .any(|standing| standing.eq_ignore_ascii_case(&repo.name))
            {
                scoped.push(repo.name.clone());
            }
        }
        if data
            .git_tokens
            .iter()
            .filter(|token| token.owner == owner)
            .count()
            >= MAX_GIT_TOKENS_PER_MEMBER
        {
            return Err(format!(
                "The Forge holds at most {MAX_GIT_TOKENS_PER_MEMBER} git tokens per member."
            ));
        }
        let record = GitTokenRecord {
            id: uuid::Uuid::new_v4().to_string(),
            owner,
            label,
            token_hash: sha256_hex(plain.as_bytes()),
            created_at: now,
            last_used_at: None,
            repos: scoped,
        };
        data.git_tokens.push(record.clone());
        self.save(&data)?;
        Ok((GitTokenView::from(&record), plain))
    }

    /// The caller's own git tokens, oldest first. Another
    /// member's tokens are simply not in this list.
    pub fn list_git_tokens(&self, caller: &str) -> AppResult<Vec<GitTokenView>> {
        let owner = valid_owner(caller)?;
        let data = self.lock()?;
        Ok(data
            .git_tokens
            .iter()
            .filter(|token| token.owner == owner)
            .map(GitTokenView::from)
            .collect())
    }

    /// Revoke one of the caller's own git tokens. An unknown id
    /// and another member's id answer the same sentence, so the
    /// road is not an oracle for other members' token ids.
    pub fn revoke_git_token(&self, caller: &str, id: &str) -> AppResult<GitTokenView> {
        let owner = valid_owner(caller)?;
        let mut data = self.lock()?;
        let position = data
            .git_tokens
            .iter()
            .position(|token| token.owner == owner && token.id == id)
            .ok_or_else(|| NO_SUCH_GIT_TOKEN.to_string())?;
        let record = data.git_tokens.remove(position);
        self.save(&data)?;
        Ok(GitTokenView::from(&record))
    }

    /// Resolve a presented git token to its owner, stamping
    /// its last use. Anything else — wrong prefix, unknown
    /// hash, a session token — resolves to nobody. This is the
    /// only road a git token opens; it is consulted by the git
    /// transport alone, never by the general API auth.
    pub fn authenticate_git_token(&self, presented: &str, now: u64) -> Option<String> {
        self.authenticate_git_token_scoped(presented, now, None)
    }

    /// Resolve a presented git token for transport against
    /// one named repo. A repo-scoped token resolves only for
    /// its own named repos; on any other repo it resolves to
    /// nobody, exactly like an unknown token, so the refusal
    /// carries no hint that the token exists at all. An
    /// unscoped token resolves exactly as
    /// `authenticate_git_token` always has.
    pub fn authenticate_git_token_for_repo(
        &self,
        presented: &str,
        repo_owner: &str,
        repo_name: &str,
        now: u64,
    ) -> Option<String> {
        self.authenticate_git_token_scoped(presented, now, Some((repo_owner, repo_name)))
    }

    fn authenticate_git_token_scoped(
        &self,
        presented: &str,
        now: u64,
        target: Option<(&str, &str)>,
    ) -> Option<String> {
        let presented = presented.trim();
        if !presented.starts_with(GIT_TOKEN_PREFIX) {
            return None;
        }
        let hash = sha256_hex(presented.as_bytes());
        let mut data = self.inner.lock().ok()?;
        let record = data
            .git_tokens
            .iter_mut()
            .find(|token| token.token_hash == hash)?;
        if let Some((repo_owner, repo_name)) = target {
            if !record.repos.is_empty() {
                // Scoped tokens name only their owner's repos
                // (minting enforces it), so the scope holds
                // only under the owner's name and only for a
                // listed repo.
                let in_scope = record.owner.eq_ignore_ascii_case(repo_owner)
                    && record
                        .repos
                        .iter()
                        .any(|name| name.eq_ignore_ascii_case(repo_name));
                if !in_scope {
                    return None;
                }
            }
        }
        record.last_used_at = Some(now);
        let owner = record.owner.clone();
        // Best effort: a failed stamp write must not refuse a
        // token that did authenticate.
        let _ = self.save(&data);
        Some(owner)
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

/// The size of one repo on disk: every file under its bare
/// directory, summed. This is the measure `MAX_REPO_BYTES`
/// caps.
pub fn repo_size_bytes(dir: &Path) -> u64 {
    fn walk(path: &Path) -> u64 {
        let Ok(metadata) = fs::metadata(path) else {
            return 0;
        };
        if metadata.is_file() {
            return metadata.len();
        }
        let Ok(entries) = fs::read_dir(path) else {
            return 0;
        };
        entries.flatten().map(|entry| walk(&entry.path())).sum()
    }
    walk(dir)
}

/// Every ref in a bare repo, name -> object id, as the
/// rollback snapshot for a capped write.
fn snapshot_refs(dir: &Path) -> Vec<(String, String)> {
    let Ok(out) = git_in(dir, &["for-each-ref", "--format=%(refname) %(objectname)"]) else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out)
        .lines()
        .filter_map(|line| {
            let (name, oid) = line.split_once(' ')?;
            Some((name.to_string(), oid.to_string()))
        })
        .collect()
}

/// Every file resting under a bare repo's `objects/` tree,
/// named relative to that tree — the weight snapshot for a
/// capped write.
fn snapshot_object_files(dir: &Path) -> std::collections::HashSet<PathBuf> {
    fn walk(base: &Path, path: &Path, out: &mut std::collections::HashSet<PathBuf>) {
        let Ok(entries) = fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            let entry_path = entry.path();
            if entry_path.is_dir() {
                walk(base, &entry_path, out);
            } else if let Ok(relative) = entry_path.strip_prefix(base) {
                out.insert(relative.to_path_buf());
            }
        }
    }
    let objects = dir.join("objects");
    let mut out = std::collections::HashSet::new();
    walk(&objects, &objects, &mut out);
    out
}

/// Put a bare repo's refs back to a snapshot and remove every
/// object file the write brought in, so a refused write
/// leaves neither new history nor its weight behind. The
/// removal is by file set, not by gc: gc would repack the
/// standing objects and leave pack indexes and a commit-graph
/// behind, and the repo would come back heavier than it
/// stood. Best effort per step — the refs are the correctness;
/// the sweep is the tidiness. A final `prune` drops any loose
/// unreachable objects the sweep's set arithmetic missed.
fn restore_refs(
    dir: &Path,
    snapshot: &[(String, String)],
    object_files: &std::collections::HashSet<PathBuf>,
) {
    for (name, _) in snapshot_refs(dir) {
        if !snapshot.iter().any(|(held, _)| held == &name) {
            let _ = git_in(dir, &["update-ref", "-d", &name]);
        }
    }
    for (name, oid) in snapshot {
        let _ = git_in(dir, &["update-ref", name, oid]);
    }
    let objects = dir.join("objects");
    for relative in snapshot_object_files(dir).difference(object_files) {
        let _ = fs::remove_file(objects.join(relative));
    }
    let _ = git_in(dir, &["prune", "--expire", "now"]);
}

/// Run one write against a repo under a total-size cap: the
/// write runs, the repo is measured, and a repo past the cap
/// is rolled back to its pre-write refs before the refusal is
/// returned — never a half-written repo. A write that lands
/// at or under the cap stands whole, so a shrinking push can
/// still rescue a repo already over the cap.
pub fn apply_capped_write<F>(dir: &Path, cap_bytes: u64, write: F) -> AppResult<Vec<u8>>
where
    F: FnOnce() -> AppResult<Vec<u8>>,
{
    // Keep git's own housekeeping out of the road: an auto-gc
    // mid-write would repack the standing objects and muddy
    // both the measurement and the rollback.
    let _ = git_in(dir, &["config", "gc.auto", "0"]);
    let snapshot = snapshot_refs(dir);
    let object_files = snapshot_object_files(dir);
    let out = write()?;
    if repo_size_bytes(dir) > cap_bytes {
        restore_refs(dir, &snapshot, &object_files);
        return Err(format!(
            "That push takes this repo past the Forge's repo size limit of {cap_bytes} bytes, so it was refused and the repo stands as it was."
        ));
    }
    Ok(out)
}

/// `git receive-pack`, capped at a named size — the push road
/// with the repo size limit enforced (see `apply_capped_write`).
pub fn receive_pack_with_cap(dir: &Path, body: &[u8], cap_bytes: u64) -> AppResult<Vec<u8>> {
    apply_capped_write(dir, cap_bytes, || {
        git_stateless(dir, "receive-pack", false, body)
    })
}

/// `git receive-pack` under the Forge's repo size limit
/// (`MAX_REPO_BYTES`): the road the git transport serves.
pub fn receive_pack(dir: &Path, body: &[u8]) -> AppResult<Vec<u8>> {
    receive_pack_with_cap(dir, body, MAX_REPO_BYTES)
}

/// One pkt-line, as the smart-HTTP advertisement opens with.
pub fn pkt_line(payload: &str) -> Vec<u8> {
    let len = payload.len() + 4;
    format!("{len:04x}{payload}").into_bytes()
}

/// 32 CSPRNG bytes, base64url, behind the git-token prefix —
/// the same shape the accounts store gives its secrets.
fn new_git_token() -> AppResult<String> {
    let mut bytes = [0_u8; 32];
    fill(&mut bytes).map_err(|error| format!("Could not draw randomness: {error}"))?;
    Ok(format!(
        "{GIT_TOKEN_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(bytes)
    ))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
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

    /// Land one more commit the member's way: clone the bare
    /// repo, write one file, commit, push back.
    fn push_file_commit(dir: &Path, name: &str, bytes: &[u8], message: &str) {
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
        fs::write(work.join(name), bytes).unwrap();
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
                message,
            ],
            &work,
        );
        run(&["push", "--quiet", "origin", "HEAD:main"], &work);
    }

    #[test]
    fn repo_size_bytes_counts_what_rests_on_disk() {
        let dir = tempdir().expect("tempdir");
        fs::write(dir.path().join("a"), vec![0u8; 100]).unwrap();
        fs::create_dir_all(dir.path().join("sub")).unwrap();
        fs::write(dir.path().join("sub/b"), vec![0u8; 50]).unwrap();
        assert_eq!(repo_size_bytes(dir.path()), 150);
        assert_eq!(repo_size_bytes(&dir.path().join("missing")), 0);
    }

    #[test]
    fn repo_size_cap_refuses_the_crossing_write_and_leaves_the_repo_intact() {
        // Run #9, lane E: the production cap is MAX_REPO_BYTES;
        // the boundary is exercised here through the same
        // capped-write road with a lab-sized cap.
        let (_dir, store) = store();
        let repo = store
            .create_repo("knight", "capped", "", RepoVisibility::Private, 10)
            .expect("create");
        let dir = store.repo_dir(&repo.owner, &repo.name);
        seed_commit(&store, &repo);
        let before = repo_size_bytes(&dir);
        assert!(before > 0);

        // Under the cap: a further write is accepted whole.
        apply_capped_write(&dir, before + 1_000_000, || {
            push_file_commit(&dir, "small.txt", b"small\n", "small");
            Ok(Vec::new())
        })
        .expect("under-cap write stands");
        assert!(
            store
                .read_file("knight", "knight", "capped", None, "small.txt")
                .is_ok()
        );

        // The crossing write: a cap a whisker above the current
        // size, then a push carrying ~200 KB of bytes git
        // cannot compress away.
        let cap = repo_size_bytes(&dir) + 1024;
        let big: Vec<u8> = (0..200_000u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
            .collect();
        let error = apply_capped_write(&dir, cap, || {
            push_file_commit(&dir, "big.bin", &big, "big");
            Ok(Vec::new())
        })
        .expect_err("the crossing write must refuse");
        assert!(error.contains("size limit"), "{error}");

        // The repo stands as it was: the big file never landed,
        // the earlier files still read, and the weight is gone.
        assert!(
            store
                .read_file("knight", "knight", "capped", None, "big.bin")
                .is_err()
        );
        let readme = store
            .read_file("knight", "knight", "capped", None, "README.md")
            .expect("readme still readable");
        assert!(
            readme.text.as_deref().unwrap_or("").contains("Hello Forge"),
            "{readme:?}"
        );
        assert!(
            repo_size_bytes(&dir) <= cap,
            "size {} must be back under the cap {cap}",
            repo_size_bytes(&dir)
        );
    }

    #[test]
    fn markdown_render_escapes_and_shapes() {
        let html = render_markdown_safe("# T\n\n- a\n- b\n\n```\n<x>\n```\n");
        assert!(html.contains("<h1>T</h1>"));
        assert!(html.contains("<li>a</li>"));
        assert!(html.contains("&lt;x&gt;"));
    }

    #[test]
    fn git_tokens_mint_list_revoke_and_authenticate() {
        let (_dir, store) = store();
        let (view, plain) = store
            .create_git_token("Knight", "laptop git", &[], 100)
            .expect("mint");
        assert!(plain.starts_with(GIT_TOKEN_PREFIX));
        assert_eq!(view.owner, "knight");
        assert_eq!(view.label, "laptop git");
        assert_eq!(view.last_used_at, None);

        // The plain token resolves to its owner, and using it
        // stamps the last use.
        assert_eq!(
            store.authenticate_git_token(&plain, 200).as_deref(),
            Some("knight")
        );
        let listed = store.list_git_tokens("knight").unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].last_used_at, Some(200));

        // Near-misses resolve to nobody: a wrong token, a
        // session-shaped token, an empty string.
        assert!(store.authenticate_git_token("mgt_wrong", 201).is_none());
        assert!(
            store
                .authenticate_git_token("some-session-token", 201)
                .is_none()
        );
        assert!(store.authenticate_git_token("", 201).is_none());

        // Another member sees none of it and cannot revoke it —
        // the same no-oracle sentence as an unknown id.
        assert!(store.list_git_tokens("dame-lab").unwrap().is_empty());
        assert_eq!(
            store.revoke_git_token("dame-lab", &view.id).unwrap_err(),
            NO_SUCH_GIT_TOKEN
        );
        assert_eq!(
            store.revoke_git_token("knight", "no-such-id").unwrap_err(),
            NO_SUCH_GIT_TOKEN
        );

        // Revocation stops the token at once.
        store.revoke_git_token("knight", &view.id).unwrap();
        assert!(store.authenticate_git_token(&plain, 300).is_none());
        assert!(store.list_git_tokens("knight").unwrap().is_empty());
    }

    #[test]
    fn git_tokens_rest_only_as_hashes_in_the_ledger() {
        let (dir, store) = store();
        let (_view, plain) = store
            .create_git_token("knight", "ci", &[], 100)
            .expect("mint");
        let ledger = fs::read_to_string(dir.path().join("forge.json")).expect("ledger");
        assert!(
            !ledger.contains(&plain),
            "the plain git token must never rest in the ledger"
        );
        assert!(
            ledger.contains(&sha256_hex(plain.as_bytes())),
            "only the token hash rests in the ledger"
        );
        // A fresh store over the same ledger still honours the
        // token — the hash is all it needs.
        let reopened = ForgeStore::load_from_paths(
            dir.path().join("forge.json"),
            dir.path().join("forge-repos"),
        )
        .expect("reopen");
        assert_eq!(
            reopened.authenticate_git_token(&plain, 101).as_deref(),
            Some("knight")
        );
    }

    #[test]
    fn git_tokens_scoped_to_named_repos() {
        let (_dir, store) = store();
        store
            .create_repo("knight", "alpha", "", RepoVisibility::Private, 10)
            .expect("alpha");
        store
            .create_repo("knight", "beta", "", RepoVisibility::Private, 11)
            .expect("beta");
        store
            .create_repo("dame-lab", "gamma", "", RepoVisibility::Private, 12)
            .expect("gamma");

        // A token can never be scoped to a repo its owner does
        // not own — another member's repo and a repo that does
        // not exist answer the same no-oracle sentence.
        assert_eq!(
            store
                .create_git_token("knight", "bad", &["gamma".to_string()], 100)
                .unwrap_err(),
            NO_SUCH_REPO
        );
        assert_eq!(
            store
                .create_git_token("knight", "bad", &["ghost".to_string()], 100)
                .unwrap_err(),
            NO_SUCH_REPO
        );
        assert!(store.list_git_tokens("knight").unwrap().is_empty());

        // Scope names resolve to the repos' standing names and
        // dedupe case-insensitively.
        let (view, plain) = store
            .create_git_token(
                "knight",
                "alpha only",
                &["ALPHA".to_string(), "alpha".to_string()],
                100,
            )
            .expect("scoped mint");
        assert_eq!(view.repos, vec!["alpha".to_string()]);
        let listed = store.list_git_tokens("knight").unwrap();
        assert_eq!(listed[0].repos, vec!["alpha".to_string()]);

        // The scoped token opens its own repo — and no other:
        // not the owner's other repo, not another member's
        // repo, not even its own repo under a foreign owner
        // name. Each refusal is the same silence as a bad token.
        assert_eq!(
            store
                .authenticate_git_token_for_repo(&plain, "knight", "alpha", 200)
                .as_deref(),
            Some("knight")
        );
        assert!(
            store
                .authenticate_git_token_for_repo(&plain, "knight", "beta", 200)
                .is_none()
        );
        assert!(
            store
                .authenticate_git_token_for_repo(&plain, "dame-lab", "gamma", 200)
                .is_none()
        );
        assert!(
            store
                .authenticate_git_token_for_repo(&plain, "dame-lab", "alpha", 200)
                .is_none()
        );

        // An unscoped token stands exactly as before on both
        // of its owner's repos.
        let (_open_view, open_plain) = store
            .create_git_token("knight", "open", &[], 100)
            .expect("unscoped mint");
        for name in ["alpha", "beta"] {
            assert_eq!(
                store
                    .authenticate_git_token_for_repo(&open_plain, "knight", name, 201)
                    .as_deref(),
                Some("knight")
            );
        }

        // Revoking the scoped token stops it at once, on the
        // very repo it was scoped to.
        store.revoke_git_token("knight", &view.id).unwrap();
        assert!(
            store
                .authenticate_git_token_for_repo(&plain, "knight", "alpha", 300)
                .is_none()
        );
    }
}
