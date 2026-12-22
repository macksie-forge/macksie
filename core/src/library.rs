//! THE LIBRARY (PHOTOS-AND-FILES.md): the node's own shelves —
//! the pictures root, the files root and the music root, three
//! plain folders of plain files — served to the node's OWNER
//! alone as one Library (security audit F1, 2026-12-01: the
//! shelves are one person's own pictures, music and files,
//! never a shelf shared by every account on the node; anyone
//! else sees a picture only by the owner's exact signed
//! grant on the Kin grant roads).
//! Files that arrive through the app land inside the roots, so
//! the node's own sync carries them onward; the app is a face
//! over the sync, never a second silo.
//!
//! The index is a metadata scan of each lit root, held in
//! memory: it rebuilds at boot, on the rescan road, on the
//! minute rescan sweep (so files that arrive on disk — the
//! sync's deliveries — appear on their own), and grows by one
//! entry on every upload. The scan reads metadata only, never
//! file bytes, and never writes to the roots. Albums and labels — the
//! members' own words about the files — rest in
//! `library-keepings.json` (0600) in the state dir, never in
//! the synced folders themselves.
//!
//! The Plaza wall (space 12) hangs off the keepings too: a
//! picture the node's owner picks is marked published there,
//! and at the moment of publishing its bytes pass through the
//! strip (§1's surgery) and the stripped copy alone rests in
//! the state dir's `plaza-pictures/` — the wall serves only
//! that copy. The original in the root is never modified and
//! never served by the wall roads, so a picture that arrived
//! by sync — never through the upload door — goes up with its
//! location and camera notes already gone.
//!
//! EXIF stripping lives here, at the door (§1, Teddy Quest
//! law): a JPEG loses its APP1 (EXIF + XMP) and COM segments, a
//! PNG loses its `eXIf`/`tEXt`/`zTXt`/`iTXt` chunks, everything
//! else passes byte-identical, and a malformed strippable image
//! is refused whole — never stored half-stripped. The stripping
//! is hand-rolled segment/chunk surgery so the rest of the
//! image passes through byte-exact.

use crate::{
    config::CoreConfig,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const KEEPINGS_FILE: &str = "library-keepings.json";

/// The Workbench versions index (W3, §4.4): the list of the
/// versions members have taken of library files. It rests in
/// the state dir beside the keepings, and the version bytes
/// rest under `versions/` in the state dir — never inside the
/// synced roots, so a version is the node's own keeping, not a
/// second copy riding the sync.
pub const VERSIONS_FILE: &str = "versions.json";
pub const VERSIONS_DIR: &str = "versions";

/// The one plain sentence a family account is answered with on
/// every Versions road (MEETINGS-AND-WORK §5: the Workbench is
/// a work room, and work rooms are absent in the family
/// version).
pub const VERSIONS_FAMILY_WORDS: &str =
    "A family member cannot use Versions. The family version has no Versions.";

/// The Plaza wall's stripped copies rest under this folder in
/// the state dir, beside the keepings — never inside the
/// synced roots, so a published picture's wall copy is the
/// node's own keeping, and taking the picture down deletes
/// the copy outright.
pub const PLAZA_DIR: &str = "plaza-pictures";

/// The one plain sentence a family account is answered with on
/// the Plaza publish roads (the Plaza is a grown-up room; the
/// family version has no wall to hang pictures on).
pub const PLAZA_FAMILY_WORDS: &str =
    "A family member cannot put a picture on the Plaza wall. The family version has no Plaza wall.";

/// The one plain sentence a member who is not the node's
/// owner is answered with on the Plaza publish roads: the
/// pictures on the shelf are the owner's, so the picks are
/// the owner's alone.
pub const PLAZA_OWNER_WORDS: &str =
    "Only the owner of this house can put a picture on the Plaza wall.";

/// The one plain sentence a member who is not the node's
/// owner is answered with on every Library road (security
/// audit F1, 2026-12-01): the shelves hold the owner's own
/// pictures, music and files, so the Library is the owner's
/// alone — anyone else ever sees a picture only by the
/// owner's exact signed grant (the Kin grant roads), never
/// by holding an account on this node.
pub const LIBRARY_OWNER_WORDS: &str = "Only the owner of this house can use the Library. Its shelves hold the owner's own pictures, music and files.";

/// The plain refusal for a picture kind the wall cannot make
/// safe: the strip (§1) covers JPEG and PNG only, and a kind
/// it cannot strip is never published as-is — its location
/// and camera notes would ride along untouched.
pub const PLAZA_UNSTRIPPABLE_WORDS: &str = "That kind of picture cannot be made safe for the Plaza wall. Only a JPEG or PNG can go up, with its location and camera notes stripped away.";

/// The plain answer when a picture named for the wall is not
/// standing on it.
pub const PLAZA_NOT_PUBLISHED_WORDS: &str = "That picture is not on the Plaza wall.";

/// A version note's bound: the maker's plain words for what
/// this version is.
pub const VERSION_NOTE_MAX_CHARS: usize = 120;

/// The upload caps (§2): a picture may be 100 MiB, a file 2 GiB.
pub const PICTURES_UPLOAD_CAP: u64 = 100 * 1024 * 1024;
pub const FILES_UPLOAD_CAP: u64 = 2 * 1024 * 1024 * 1024;

/// The plain words an unlit shelf is answered with (§0).
pub const UNLIT_WORDS: &str = "This shelf is not set on this house yet.";

/// One of the Library's three shelves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shelf {
    Pictures,
    Files,
    Music,
}

impl Shelf {
    pub fn parse(raw: &str) -> Option<Shelf> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "pictures" => Some(Shelf::Pictures),
            "files" => Some(Shelf::Files),
            "music" => Some(Shelf::Music),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Shelf::Pictures => "pictures",
            Shelf::Files => "files",
            Shelf::Music => "music",
        }
    }

    pub fn upload_cap(&self) -> u64 {
        match self {
            Shelf::Pictures => PICTURES_UPLOAD_CAP,
            Shelf::Files => FILES_UPLOAD_CAP,
            Shelf::Music => FILES_UPLOAD_CAP,
        }
    }
}

/// One file in the index: root-relative `/`-joined path, name,
/// size, modification time (unix seconds), and kind by
/// extension (§2).
#[derive(Clone, Debug, PartialEq)]
pub struct LibEntry {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified: u64,
    pub kind: &'static str,
}

pub fn kind_for(name: &str) -> &'static str {
    let extension = name
        .rsplit('.')
        .next()
        .filter(|_| name.contains('.'))
        .unwrap_or("")
        .to_ascii_lowercase();
    match extension.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "bmp" => "image",
        "mp4" | "mov" | "mkv" | "webm" | "ts" | "m4v" => "video",
        "mp3" | "m4a" | "ogg" | "opus" | "wav" | "flac" | "wma" => "audio",
        _ => "other",
    }
}

/// A hand-made album: a name and the pictures paths gathered
/// under it (§2).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Album {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub paths: Vec<String>,
}

impl Album {
    fn to_json(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "paths": self.paths })
    }
}

/// One picture standing on the Plaza wall: the copy's id,
/// when it went up, and who put it there. The mark rests in
/// the keepings under `pictures:<path>`; `id` names the
/// stripped copy resting in the state dir's `plaza-pictures/`
/// folder — the only bytes the wall ever serves.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PublishedMark {
    pub id: String,
    pub published_at: u64,
    pub by: String,
}

#[derive(Default, Deserialize, Serialize)]
struct Keepings {
    #[serde(default)]
    albums: Vec<Album>,
    /// `"shelf:path"` → the member's labels for that entry.
    #[serde(default)]
    labels: HashMap<String, Vec<String>>,
    /// `"pictures:<path>"` → the Plaza wall mark for that
    /// picture. The disk-scan index cannot hold this — a
    /// scan knows nothing of picks — so the keepings are
    /// its home, beside the albums and labels.
    #[serde(default)]
    published: HashMap<String, PublishedMark>,
}

/// One Workbench version of one library file (§4.4): a
/// snapshot of the file's bytes at one moment, named by its
/// maker in plain words, restorable. The bytes rest in the
/// state dir under `versions/<id>.bin`; this entry is the
/// index card. `shelf` names the shelf the path stands on —
/// library paths are shelf-relative, so the card must say
/// which shelf it means.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct FileVersion {
    pub id: String,
    #[serde(default = "default_version_shelf")]
    pub shelf: String,
    pub path: String,
    pub note: String,
    pub size: u64,
    pub sha256: String,
    pub taken_at: u64,
    pub by: String,
}

fn default_version_shelf() -> String {
    "files".to_string()
}

/// A version as the roads show it.
pub fn version_json(version: &FileVersion) -> Value {
    json!({
        "id": version.id,
        "shelf": version.shelf,
        "path": version.path,
        "note": version.note,
        "size": version.size,
        "sha256": version.sha256,
        "taken_at": version.taken_at,
        "by": version.by,
    })
}

#[derive(Default, Deserialize, Serialize)]
struct VersionsData {
    #[serde(default)]
    versions: Vec<FileVersion>,
}

/// The Library store: the three roots, the in-memory index,
/// and the keepings (albums + labels).
pub struct LibraryStore {
    pictures_root: Option<PathBuf>,
    files_root: Option<PathBuf>,
    music_root: Option<PathBuf>,
    index: Mutex<HashMap<Shelf, Vec<LibEntry>>>,
    /// Serializes the landing step of finish_upload: the
    /// collision-free name is claimed and the temp file moved
    /// onto it under this lock, so two uploads finishing
    /// together can never claim the same name and overwrite
    /// each other. Streaming to the temp file stays fully
    /// concurrent; only the instant of landing is serialized.
    landing_lock: Mutex<()>,
    keepings: Mutex<Keepings>,
    keepings_path: Option<PathBuf>,
    temp_dir: PathBuf,
    versions: Mutex<VersionsData>,
    versions_path: Option<PathBuf>,
    versions_dir: PathBuf,
    plaza_dir: PathBuf,
    owner_member: Option<String>,
    plaza_member: Option<String>,
}

fn lit_root(raw: Option<&String>) -> Option<PathBuf> {
    let path = PathBuf::from(raw?);
    if path.is_dir() {
        path.canonicalize().ok().or(Some(path))
    } else {
        None
    }
}

pub fn load_library_store(base_dir: Option<&Path>, config: &CoreConfig) -> LibraryStore {
    let pictures_root = lit_root(config.library_pictures_dir.as_ref());
    let files_root = lit_root(config.library_files_dir.as_ref());
    let music_root = lit_root(config.library_music_dir.as_ref());
    if config.library_pictures_dir.is_some() && pictures_root.is_none() {
        eprintln!(
            "library: the pictures shelf is not set — {} does not stand",
            config.library_pictures_dir.as_deref().unwrap_or("")
        );
    }
    if config.library_files_dir.is_some() && files_root.is_none() {
        eprintln!(
            "library: the files shelf is not set — {} does not stand",
            config.library_files_dir.as_deref().unwrap_or("")
        );
    }
    if config.library_music_dir.is_some() && music_root.is_none() {
        eprintln!(
            "library: the music shelf is not set — {} does not stand",
            config.library_music_dir.as_deref().unwrap_or("")
        );
    }
    let (keepings, keepings_path, temp_dir) = match state_dir(base_dir) {
        Ok(dir) => {
            let path = dir.join(KEEPINGS_FILE);
            let keepings = if path.exists() {
                crate::state_seal::read(&path)
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<Keepings>(&bytes).ok())
                    .unwrap_or_else(|| {
                        eprintln!(
                            "library: {} would not read — albums and labels start empty",
                            path.display()
                        );
                        Keepings::default()
                    })
            } else {
                Keepings::default()
            };
            (keepings, Some(path), dir)
        }
        Err(_) => (Keepings::default(), None, std::env::temp_dir()),
    };
    // The Workbench versions rest in the state dir beside the
    // keepings: the index at `versions.json`, the bytes under
    // `versions/`. When the state dir itself would not stand,
    // the versions fall back to the temp dir with the uploads.
    let (versions, versions_path, versions_dir) = {
        let state_base = keepings_path
            .as_ref()
            .and_then(|path| path.parent().map(|parent| parent.to_path_buf()))
            .unwrap_or_else(|| temp_dir.clone());
        let index_path = state_base.join(VERSIONS_FILE);
        let versions = if index_path.exists() {
            crate::state_seal::read(&index_path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<VersionsData>(&bytes).ok())
                .unwrap_or_else(|| {
                    eprintln!(
                        "library: {} would not read — versions start empty",
                        index_path.display()
                    );
                    VersionsData::default()
                })
        } else {
            VersionsData::default()
        };
        (versions, Some(index_path), state_base.join(VERSIONS_DIR))
    };
    // The Plaza wall's stripped copies rest in the state dir
    // beside the versions, under `plaza-pictures/`; when the
    // state dir itself would not stand, they fall back to the
    // temp dir with the uploads, like the versions do.
    let plaza_dir = keepings_path
        .as_ref()
        .and_then(|path| path.parent().map(|parent| parent.join(PLAZA_DIR)))
        .unwrap_or_else(|| temp_dir.join(PLAZA_DIR));
    // The node's owner member, named by the Core config the
    // way the member backup names its member
    // (`backup_member_name`): the publish picks are theirs,
    // and the Library's shelves are theirs alone (F1).
    let owner_member = config
        .backup_member_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| name.to_string());
    // The Plaza publisher (run #18 account split): a distinct
    // role from the shelf owner above. `plaza_member_name`
    // when set and non-blank (trimmed, lowercased) names the
    // publisher; otherwise the publisher IS the shelf owner,
    // so a node that never sets the new key behaves exactly
    // as before.
    let plaza_member = config
        .plaza_member_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| name.to_lowercase());
    let store = LibraryStore {
        pictures_root,
        files_root,
        music_root,
        index: Mutex::new(HashMap::new()),
        landing_lock: Mutex::new(()),
        keepings: Mutex::new(keepings),
        keepings_path,
        temp_dir,
        versions: Mutex::new(versions),
        versions_path,
        versions_dir,
        plaza_dir,
        owner_member,
        plaza_member,
    };
    store.rescan();
    store
}

impl LibraryStore {
    pub fn root(&self, shelf: Shelf) -> Option<&Path> {
        match shelf {
            Shelf::Pictures => self.pictures_root.as_deref(),
            Shelf::Files => self.files_root.as_deref(),
            Shelf::Music => self.music_root.as_deref(),
        }
    }

    pub fn is_lit(&self, shelf: Shelf) -> bool {
        self.root(shelf).is_some()
    }

    /// Where an upload's bytes rest while they stream in.
    pub fn new_upload_temp(&self) -> PathBuf {
        self.temp_dir
            .join(format!("library-upload-{}.tmp", uuid::Uuid::new_v4()))
    }

    // ----- the index -----

    /// Scan every lit root into a fresh index (metadata only —
    /// names, sizes, mtimes; never a file's bytes, never a
    /// write to the roots).
    fn scan_all(&self) -> HashMap<Shelf, Vec<LibEntry>> {
        let mut fresh = HashMap::new();
        for shelf in [Shelf::Pictures, Shelf::Files, Shelf::Music] {
            if let Some(root) = self.root(shelf) {
                let mut entries = Vec::new();
                scan_dir(root, root, &mut entries);
                entries.sort_by(|a, b| a.path.cmp(&b.path));
                fresh.insert(shelf, entries);
            }
        }
        fresh
    }

    /// Rebuild the whole index from the roots (boot, rescan).
    pub fn rescan(&self) {
        let fresh = self.scan_all();
        if let Ok(mut index) = self.index.lock() {
            *index = fresh;
        }
    }

    /// The sweep's step: rescan only when the shelves on disk
    /// no longer match the index — a file arrived, left, or
    /// changed size or mtime. Answers whether anything moved.
    /// An unlit house scans to the same empty index it holds,
    /// so the sweep is a no-op there.
    pub fn rescan_if_changed(&self) -> bool {
        let fresh = self.scan_all();
        if let Ok(mut index) = self.index.lock() {
            if *index == fresh {
                return false;
            }
            *index = fresh;
            return true;
        }
        false
    }

    fn entries(&self, shelf: Shelf) -> Vec<LibEntry> {
        self.index
            .lock()
            .map(|index| index.get(&shelf).cloned().unwrap_or_default())
            .unwrap_or_default()
    }

    fn labels_for(&self, shelf: Shelf, path: &str) -> Vec<String> {
        let key = format!("{}:{path}", shelf.as_str());
        self.keepings
            .lock()
            .map(|keepings| keepings.labels.get(&key).cloned().unwrap_or_default())
            .unwrap_or_default()
    }

    fn entry_json(&self, shelf: Shelf, entry: &LibEntry) -> Value {
        json!({
            "path": entry.path,
            "name": entry.name,
            "size": entry.size,
            "modified": entry.modified,
            "kind": entry.kind,
            "labels": self.labels_for(shelf, &entry.path),
        })
    }

    /// `GET /api/v1/library`: each shelf's standing — lit, with
    /// its count and byte total, or honestly unlit.
    pub fn summary_json(&self) -> Value {
        let shelf_json = |shelf: Shelf| -> Value {
            if !self.is_lit(shelf) {
                return json!({ "lit": false });
            }
            let entries = self.entries(shelf);
            let bytes: u64 = entries.iter().map(|entry| entry.size).sum();
            json!({ "lit": true, "count": entries.len(), "bytes": bytes })
        };
        json!({
            "pictures": shelf_json(Shelf::Pictures),
            "files": shelf_json(Shelf::Files),
            "music": shelf_json(Shelf::Music),
        })
    }

    /// The pictures shelf as a timeline (modified desc), with
    /// the member's words searched (`q` over name, folder, and
    /// labels) and an album's gathering applied when one is
    /// named. Returns the page and the full count.
    pub fn photos(
        &self,
        offset: usize,
        limit: usize,
        q: &str,
        album_paths: Option<&[String]>,
    ) -> (Vec<Value>, usize) {
        let needle = q.trim().to_ascii_lowercase();
        let mut matched: Vec<LibEntry> = self
            .entries(Shelf::Pictures)
            .into_iter()
            .filter(|entry| {
                if let Some(paths) = album_paths
                    && !paths.iter().any(|path| path == &entry.path)
                {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                if entry.name.to_ascii_lowercase().contains(&needle) {
                    return true;
                }
                let folder = entry.path.rsplit_once('/').map(|(f, _)| f).unwrap_or("");
                if folder.to_ascii_lowercase().contains(&needle) {
                    return true;
                }
                self.labels_for(Shelf::Pictures, &entry.path)
                    .iter()
                    .any(|label| label.to_ascii_lowercase().contains(&needle))
            })
            .collect();
        matched.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.path.cmp(&b.path)));
        let total = matched.len();
        let page = matched
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(|entry| self.entry_json(Shelf::Pictures, &entry))
            .collect();
        (page, total)
    }

    /// One folder of the files shelf: its folders first (each
    /// with its file count as its size), then its files newest
    /// first (§2). `folder` is root-relative; empty is the root.
    pub fn files_listing(&self, folder: &str) -> Result<(Vec<Value>, usize), String> {
        self.shelf_listing(Shelf::Files, folder)
    }

    /// One folder of a folder-walked shelf (files, music): its
    /// folders first (each with its file count as its size),
    /// then its files newest first (§2). `folder` is
    /// root-relative; empty is the root.
    pub fn shelf_listing(&self, shelf: Shelf, folder: &str) -> Result<(Vec<Value>, usize), String> {
        let root = self.root(shelf).ok_or_else(|| UNLIT_WORDS.to_string())?;
        let folder = clean_folder(folder)?;
        // The folder must stand inside the root (a symlink may
        // not carry the listing out of the house).
        let on_disk = if folder.is_empty() {
            root.to_path_buf()
        } else {
            root.join(&folder)
        };
        let canonical = on_disk
            .canonicalize()
            .map_err(|_| "No such folder on that shelf.".to_string())?;
        if !canonical.starts_with(root) || !canonical.is_dir() {
            return Err("No such folder on that shelf.".to_string());
        }
        let prefix = if folder.is_empty() {
            String::new()
        } else {
            format!("{folder}/")
        };
        let entries = self.entries(shelf);
        let mut folder_counts: HashMap<String, (String, u64, u64)> = HashMap::new();
        let mut files: Vec<LibEntry> = Vec::new();
        for entry in &entries {
            let Some(rest) = entry.path.strip_prefix(&prefix) else {
                continue;
            };
            match rest.split_once('/') {
                Some((head, _)) => {
                    let slot = folder_counts
                        .entry(head.to_string())
                        .or_insert_with(|| (format!("{prefix}{head}"), 0, 0));
                    slot.1 += 1;
                    slot.2 = slot.2.max(entry.modified);
                }
                None => files.push(entry.clone()),
            }
        }
        let mut folders: Vec<(String, String, u64, u64)> = folder_counts
            .into_iter()
            .map(|(name, (path, count, modified))| (name, path, count, modified))
            .collect();
        folders.sort_by_key(|a| a.0.to_ascii_lowercase());
        files.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.path.cmp(&b.path)));
        let mut items: Vec<Value> = Vec::new();
        for (name, path, count, modified) in folders {
            items.push(json!({
                "path": path,
                "name": name,
                "size": count,
                "modified": modified,
                "kind": "other",
                "folder": true,
                "labels": [],
            }));
        }
        for entry in &files {
            items.push(self.entry_json(shelf, entry));
        }
        let total = items.len();
        Ok((items, total))
    }

    /// The bytes road's gate (§2): the path must name an indexed
    /// entry and canonicalize inside the shelf's root. Anything
    /// else is refused in plain words.
    pub fn resolve_bytes(&self, shelf: Shelf, rel: &str) -> Result<PathBuf, String> {
        let root = self.root(shelf).ok_or_else(|| UNLIT_WORDS.to_string())?;
        let rel = rel.trim();
        if rel.is_empty() || rel.starts_with('/') || rel.contains('\\') {
            return Err("That path steps outside the shelf.".to_string());
        }
        if !self.entries(shelf).iter().any(|entry| entry.path == rel) {
            return Err("No such file stands on that shelf.".to_string());
        }
        let canonical = root
            .join(rel)
            .canonicalize()
            .map_err(|_| "No such file stands on that shelf.".to_string())?;
        if !canonical.starts_with(root) || !canonical.is_file() {
            return Err("That path steps outside the shelf.".to_string());
        }
        Ok(canonical)
    }

    // ----- albums + labels (the keepings) -----

    fn save_keepings(&self, keepings: &Keepings) -> Result<(), String> {
        let Some(path) = &self.keepings_path else {
            return Ok(());
        };
        let text = serde_json::to_string_pretty(keepings)
            .map_err(|error| format!("Could not serialize the library keepings: {error}"))?;
        write_private_file_atomic(path, format!("{text}\n"))
    }

    pub fn albums(&self) -> Vec<Value> {
        self.keepings
            .lock()
            .map(|keepings| keepings.albums.iter().map(Album::to_json).collect())
            .unwrap_or_default()
    }

    pub fn album_paths(&self, album_id: &str) -> Result<Vec<String>, String> {
        let keepings = self
            .keepings
            .lock()
            .map_err(|_| "The library keepings are tangled.".to_string())?;
        keepings
            .albums
            .iter()
            .find(|album| album.id == album_id)
            .map(|album| album.paths.clone())
            .ok_or_else(|| "No album stands under that name.".to_string())
    }

    pub fn make_album(&self, name: &str) -> Result<Value, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("An album needs a name.".to_string());
        }
        if name.chars().count() > 80 {
            return Err("An album's name is at most 80 letters.".to_string());
        }
        let mut keepings = self
            .keepings
            .lock()
            .map_err(|_| "The library keepings are tangled.".to_string())?;
        let album = Album {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            paths: Vec::new(),
        };
        keepings.albums.push(album.clone());
        self.save_keepings(&keepings)?;
        Ok(album.to_json())
    }

    pub fn album_add(&self, album_id: &str, path: &str) -> Result<Value, String> {
        // An album gathers pictures: the path must stand on the
        // pictures shelf.
        if !self
            .entries(Shelf::Pictures)
            .iter()
            .any(|entry| entry.path == path)
        {
            return Err("No such picture stands in the library.".to_string());
        }
        let mut keepings = self
            .keepings
            .lock()
            .map_err(|_| "The library keepings are tangled.".to_string())?;
        let album = keepings
            .albums
            .iter_mut()
            .find(|album| album.id == album_id)
            .ok_or_else(|| "No album stands under that name.".to_string())?;
        if !album.paths.iter().any(|held| held == path) {
            album.paths.push(path.to_string());
        }
        let answer = album.to_json();
        self.save_keepings(&keepings)?;
        Ok(answer)
    }

    pub fn album_remove(&self, album_id: &str, path: &str) -> Result<Value, String> {
        let mut keepings = self
            .keepings
            .lock()
            .map_err(|_| "The library keepings are tangled.".to_string())?;
        let album = keepings
            .albums
            .iter_mut()
            .find(|album| album.id == album_id)
            .ok_or_else(|| "No album stands under that name.".to_string())?;
        album.paths.retain(|held| held != path);
        let answer = album.to_json();
        self.save_keepings(&keepings)?;
        Ok(answer)
    }

    pub fn album_drop(&self, album_id: &str) -> Result<(), String> {
        let mut keepings = self
            .keepings
            .lock()
            .map_err(|_| "The library keepings are tangled.".to_string())?;
        let before = keepings.albums.len();
        keepings.albums.retain(|album| album.id != album_id);
        if keepings.albums.len() == before {
            return Err("No album stands under that name.".to_string());
        }
        self.save_keepings(&keepings)
    }

    /// Set the whole label set for one entry (§2). The entry
    /// must stand on the named shelf.
    pub fn set_labels(
        &self,
        shelf: Shelf,
        path: &str,
        labels: Vec<String>,
    ) -> Result<Vec<String>, String> {
        if !self.entries(shelf).iter().any(|entry| entry.path == path) {
            return Err("No such file stands on that shelf.".to_string());
        }
        let mut cleaned: Vec<String> = Vec::new();
        for label in labels {
            let label = label.trim().to_string();
            if label.is_empty() {
                continue;
            }
            if label.chars().count() > 60 {
                return Err("A label is at most 60 letters.".to_string());
            }
            if !cleaned.contains(&label) {
                cleaned.push(label);
            }
        }
        if cleaned.len() > 20 {
            return Err("One picture carries at most 20 labels.".to_string());
        }
        let mut keepings = self
            .keepings
            .lock()
            .map_err(|_| "The library keepings are tangled.".to_string())?;
        let key = format!("{}:{path}", shelf.as_str());
        if cleaned.is_empty() {
            keepings.labels.remove(&key);
        } else {
            keepings.labels.insert(key, cleaned.clone());
        }
        self.save_keepings(&keepings)?;
        Ok(cleaned)
    }

    // ----- uploads -----

    /// Place a streamed upload (§2): strip it at the door when
    /// it is a picture (§1), land it in `folder` when one is
    /// named and stands inside the root, else in
    /// `Inbox/<yyyy-mm>`; never overwrite — a collision earns
    /// ` (2)`, ` (3)`… Returns (root-relative path, size,
    /// stripped word).
    pub fn finish_upload(
        &self,
        shelf: Shelf,
        name: &str,
        folder: Option<&str>,
        temp: &Path,
        now: u64,
    ) -> Result<(String, u64, &'static str), String> {
        // A refused upload takes its temp with it, whoever called.
        let landed = self.finish_upload_inner(shelf, name, folder, temp, now);
        if landed.is_err() {
            let _ = std::fs::remove_file(temp);
        }
        landed
    }

    fn finish_upload_inner(
        &self,
        shelf: Shelf,
        name: &str,
        folder: Option<&str>,
        temp: &Path,
        now: u64,
    ) -> Result<(String, u64, &'static str), String> {
        let root = self.root(shelf).ok_or_else(|| UNLIT_WORDS.to_string())?;
        let name = clean_upload_name(name)?;
        // §1c: the name is a claim; the first bytes must wear
        // that kind's shape before anything lands (run #9).
        verify_upload_header_file(temp, &name)?;
        // §1: the strip happens before the bytes rest.
        let stripped = if shelf == Shelf::Pictures {
            strip_picture_file(temp, &name)?
        } else {
            "not-applicable"
        };
        let landing = match folder {
            Some(folder) if !folder.trim().is_empty() => clean_folder(folder)?,
            _ => format!("Inbox/{}", year_month(now)),
        };
        let dir = if landing.is_empty() {
            root.to_path_buf()
        } else {
            root.join(&landing)
        };
        std::fs::create_dir_all(&dir)
            .map_err(|error| format!("The landing folder would not open: {error}"))?;
        let canonical_dir = dir
            .canonicalize()
            .map_err(|_| "That folder steps outside the shelf.".to_string())?;
        if !canonical_dir.starts_with(root) {
            return Err("That folder steps outside the shelf.".to_string());
        }
        // The name claim and the landing move are one atomic
        // step under the landing lock: without it, two uploads
        // finishing together could both find the same name
        // free, and the second rename would silently
        // overwrite the first (run #5 lane D — the race
        // behind the sync_matrix_concurrent_uploads flake).
        // The guard rides to the end of the function, past
        // the index update.
        let _landing_guard = self
            .landing_lock
            .lock()
            .map_err(|_| "The library landing is tangled.".to_string())?;
        let final_name = collision_free_name(&dir, &name);
        let dest = dir.join(&final_name);
        if std::fs::rename(temp, &dest).is_err() {
            // The temp dir and the root may live on different
            // disks; a copy is the same landing, honestly made.
            std::fs::copy(temp, &dest)
                .map_err(|error| format!("The upload would not land: {error}"))?;
            let _ = std::fs::remove_file(temp);
        }
        let metadata = std::fs::metadata(&dest)
            .map_err(|error| format!("The landed upload would not speak: {error}"))?;
        let rel = if landing.is_empty() {
            final_name.clone()
        } else {
            format!("{landing}/{final_name}")
        };
        let entry = LibEntry {
            path: rel.clone(),
            name: final_name,
            size: metadata.len(),
            modified: metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0),
            kind: kind_for(&rel),
        };
        if let Ok(mut index) = self.index.lock() {
            let entries = index.entry(shelf).or_default();
            entries.retain(|held| held.path != entry.path);
            entries.push(entry);
        }
        Ok((rel, metadata.len(), stripped))
    }
}

// ----- the Workbench versions (§4.4, W3) -----

impl LibraryStore {
    fn save_versions(&self, data: &VersionsData) -> Result<(), String> {
        let Some(path) = &self.versions_path else {
            return Ok(());
        };
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the versions index: {error}"))?;
        write_private_file_atomic(path, format!("{text}\n"))
    }

    fn snapshot_path(&self, id: &str) -> PathBuf {
        self.versions_dir.join(format!("{id}.bin"))
    }

    /// Which shelf a path stands on, for a version: the named
    /// shelf when one is named; else the one shelf whose index
    /// holds the path. A path on both shelves refuses plainly
    /// and asks for the shelf to be named; a path on neither is
    /// answered by the files shelf's own confinement words.
    fn version_shelf(&self, shelf: Option<Shelf>, path: &str) -> Result<Shelf, String> {
        if let Some(shelf) = shelf {
            return Ok(shelf);
        }
        let mut standing: Vec<Shelf> = Vec::new();
        for shelf in [Shelf::Files, Shelf::Pictures, Shelf::Music] {
            if self.entries(shelf).iter().any(|entry| entry.path == path) {
                standing.push(shelf);
            }
        }
        match standing.len() {
            1 => Ok(standing[0]),
            0 => Ok(Shelf::Files),
            _ => Err(
                "That name stands on more than one shelf. Say which shelf the version is of."
                    .to_string(),
            ),
        }
    }

    /// Take a version of one library file (§4.4): the file's
    /// current bytes are copied into the state dir's versions
    /// folder, hashed as they pass, and the index card is
    /// written. The path must resolve inside a library root by
    /// this store's own confinement (`resolve_bytes`) — the
    /// same gate the bytes road uses, not a second, looser one.
    /// A file larger than the files shelf's upload cap refuses
    /// plainly: a version holds no more than an upload may land.
    pub fn snapshot_version(
        &self,
        by: &str,
        shelf: Option<Shelf>,
        path: &str,
        note: &str,
        now: u64,
    ) -> Result<FileVersion, String> {
        let note = note.trim().to_string();
        if note.is_empty() || note.chars().count() > VERSION_NOTE_MAX_CHARS {
            return Err("A version's note is 1 to 120 letters.".to_string());
        }
        let path = path.trim().to_string();
        let shelf = self.version_shelf(shelf, &path)?;
        let source = self.resolve_bytes(shelf, &path)?;
        let size = std::fs::metadata(&source)
            .map_err(|error| format!("That file would not speak: {error}"))?
            .len();
        if size > FILES_UPLOAD_CAP {
            return Err("That file is larger than a version can hold.".to_string());
        }
        std::fs::create_dir_all(&self.versions_dir)
            .map_err(|error| format!("The versions folder would not open: {error}"))?;
        let id = uuid::Uuid::new_v4().to_string();
        let dest = self.snapshot_path(&id);
        let (written, sha256) = copy_and_hash(&source, &dest)?;
        if written != size {
            let _ = std::fs::remove_file(&dest);
            return Err("That file changed while its version was taken.".to_string());
        }
        let version = FileVersion {
            id,
            shelf: shelf.as_str().to_string(),
            path,
            note,
            size: written,
            sha256,
            taken_at: now,
            by: by.trim().to_lowercase(),
        };
        let mut data = self
            .versions
            .lock()
            .map_err(|_| "The versions index is tangled.".to_string())?;
        data.versions.push(version.clone());
        if let Err(error) = self.save_versions(&data) {
            let _ = std::fs::remove_file(self.snapshot_path(&version.id));
            return Err(error);
        }
        Ok(version)
    }

    /// One file's versions, newest first.
    pub fn versions_for(&self, path: &str) -> Vec<FileVersion> {
        let path = path.trim();
        let mut versions: Vec<FileVersion> = self
            .versions
            .lock()
            .map(|data| {
                data.versions
                    .iter()
                    .filter(|version| version.path == path)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        versions.reverse();
        versions
    }

    /// Restore one version (§4.4): its bytes are written back
    /// over the file it was taken from. The write lands through
    /// the same root the upload machinery writes into; if the
    /// file's folder no longer stands, the restore refuses
    /// plainly and writes nothing.
    pub fn restore_version(&self, id: &str) -> Result<FileVersion, String> {
        let version = self
            .versions
            .lock()
            .map_err(|_| "The versions index is tangled.".to_string())?
            .versions
            .iter()
            .find(|version| version.id == id)
            .cloned()
            .ok_or_else(|| "No such version.".to_string())?;
        let shelf = Shelf::parse(&version.shelf).ok_or_else(|| "No such version.".to_string())?;
        let root = self.root(shelf).ok_or_else(|| UNLIT_WORDS.to_string())?;
        let snapshot = self.snapshot_path(&version.id);
        if !snapshot.is_file() {
            return Err("That version's bytes no longer stand.".to_string());
        }
        let dest = root.join(&version.path);
        let folder = dest
            .parent()
            .ok_or_else(|| "The file's folder no longer stands.".to_string())?;
        if !folder.is_dir() {
            return Err("The file's folder no longer stands.".to_string());
        }
        let canonical_folder = folder
            .canonicalize()
            .map_err(|_| "The file's folder no longer stands.".to_string())?;
        if !canonical_folder.starts_with(root) {
            return Err("That path steps outside the shelf.".to_string());
        }
        std::fs::copy(&snapshot, &dest)
            .map_err(|error| format!("The version would not land: {error}"))?;
        self.refresh_entry(shelf, &dest, &version.path);
        Ok(version)
    }

    /// Forget one version: its index card and its bytes both
    /// go. The library file itself is untouched.
    pub fn forget_version(&self, id: &str) -> Result<FileVersion, String> {
        let mut data = self
            .versions
            .lock()
            .map_err(|_| "The versions index is tangled.".to_string())?;
        let position = data
            .versions
            .iter()
            .position(|version| version.id == id)
            .ok_or_else(|| "No such version.".to_string())?;
        let version = data.versions.remove(position);
        self.save_versions(&data)?;
        let _ = std::fs::remove_file(self.snapshot_path(&version.id));
        Ok(version)
    }

    // ----- the Plaza wall (published pictures) -----

    /// The node's shelf owner (served member), named in the
    /// Core config by `backup_member_name`: the only member
    /// the Library's private shelves are served to. No name
    /// in the config, no owner — the gate fails closed
    /// rather than guess.
    pub fn shelf_owner(&self) -> Option<&str> {
        self.owner_member.as_deref()
    }

    /// Historical name for [`Self::shelf_owner`]: the served
    /// member (`backup_member_name`). The sync layer, the
    /// Vault, and sanctuary read the SERVED member through
    /// this accessor — that resolution is unchanged by the
    /// run #18 Plaza split and must NOT be repointed at the
    /// Plaza publisher. Prefer `shelf_owner` in new code.
    pub fn plaza_owner(&self) -> Option<&str> {
        self.shelf_owner()
    }

    /// The Plaza publisher: `plaza_member_name` when set and
    /// non-blank (stored trimmed/lowercased at load), else
    /// the shelf owner. This is the only member who may
    /// publish/unpublish Plaza pictures on this node.
    pub fn plaza_publisher(&self) -> Option<&str> {
        self.plaza_member
            .as_deref()
            .or(self.owner_member.as_deref())
    }

    /// Whether `member` is the shelf owner (private shelves).
    pub fn is_shelf_owner(&self, member: &str) -> bool {
        self.shelf_owner()
            .map(|owner| member.eq_ignore_ascii_case(owner))
            .unwrap_or(false)
    }

    /// Whether `member` is the Plaza publisher.
    pub fn is_plaza_publisher(&self, member: &str) -> bool {
        self.plaza_publisher()
            .map(|publisher| member.eq_ignore_ascii_case(publisher))
            .unwrap_or(false)
    }

    fn plaza_key(path: &str) -> String {
        format!("pictures:{path}")
    }

    /// Where one wall copy rests: the mark's id under
    /// `plaza-pictures/`, wearing the picture's own extension
    /// so its kind speaks plainly.
    fn plaza_copy_path(&self, mark: &PublishedMark, path: &str) -> PathBuf {
        let extension = path
            .rsplit('.')
            .next()
            .filter(|_| path.contains('.'))
            .unwrap_or("")
            .to_ascii_lowercase();
        self.plaza_dir.join(format!("{}.{extension}", mark.id))
    }

    /// A wall entry as the roads show it.
    fn published_json(&self, path: &str, mark: &PublishedMark) -> Value {
        let name = path.rsplit('/').next().unwrap_or(path);
        let size = std::fs::metadata(self.plaza_copy_path(mark, path))
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        json!({
            "id": mark.id,
            "path": path,
            "name": name,
            "published_at": mark.published_at,
            "by": mark.by,
            "size": size,
        })
    }

    /// Put one pictures-shelf picture on the Plaza wall
    /// (founder order 2026-12-01, audit F4's binding
    /// condition): the original's bytes are read, stripped in
    /// memory by §1's surgery, and the STRIPPED COPY alone is
    /// written to the state dir and marked in the keepings.
    /// The original is never modified and never served by the
    /// wall. A kind the strip cannot cover (HEIC, WebP, GIF —
    /// anything that would pass untouched) is refused in plain
    /// words, and a malformed strippable picture refuses whole
    /// with the strip's own words. A picture already standing
    /// on the wall answers with its standing mark — no second
    /// copy is made.
    pub fn publish_picture(&self, by: &str, path: &str, now: u64) -> Result<Value, String> {
        let path = path.trim().to_string();
        if path.is_empty() {
            return Err("Say which picture to put on the Plaza wall.".to_string());
        }
        let source = self.resolve_bytes(Shelf::Pictures, &path)?;
        let bytes = crate::state_seal::read(&source)
            .map_err(|error| format!("That picture would not read: {error}"))?;
        if bytes.len() as u64 > PICTURES_UPLOAD_CAP {
            return Err("That picture is larger than the Plaza wall can hold.".to_string());
        }
        let (stripped, outcome) = strip_image_bytes(&path, &bytes)?;
        if outcome == StripOutcome::NotApplicable {
            return Err(PLAZA_UNSTRIPPABLE_WORDS.to_string());
        }
        let key = Self::plaza_key(&path);
        let mut keepings = self
            .keepings
            .lock()
            .map_err(|_| "The library keepings are tangled.".to_string())?;
        if let Some(mark) = keepings.published.get(&key) {
            return Ok(self.published_json(&path, mark));
        }
        let mark = PublishedMark {
            id: uuid::Uuid::new_v4().to_string(),
            published_at: now,
            by: by.trim().to_lowercase(),
        };
        std::fs::create_dir_all(&self.plaza_dir)
            .map_err(|error| format!("The Plaza wall's folder would not open: {error}"))?;
        write_private_file_atomic(&self.plaza_copy_path(&mark, &path), &stripped)
            .map_err(|error| format!("The stripped copy would not rest: {error}"))?;
        keepings.published.insert(key, mark.clone());
        if let Err(error) = self.save_keepings(&keepings) {
            let _ = std::fs::remove_file(self.plaza_copy_path(&mark, &path));
            return Err(error);
        }
        Ok(self.published_json(&path, &mark))
    }

    /// Take one picture down from the Plaza wall: the mark
    /// goes from the keepings and the stripped copy is
    /// deleted. The original in the root is untouched — it
    /// was never the wall's to touch.
    pub fn unpublish_picture(&self, path: &str) -> Result<Value, String> {
        let path = path.trim().to_string();
        let key = Self::plaza_key(&path);
        let mut keepings = self
            .keepings
            .lock()
            .map_err(|_| "The library keepings are tangled.".to_string())?;
        let mark = keepings
            .published
            .remove(&key)
            .ok_or_else(|| PLAZA_NOT_PUBLISHED_WORDS.to_string())?;
        let entry = self.published_json(&path, &mark);
        self.save_keepings(&keepings)?;
        let _ = std::fs::remove_file(self.plaza_copy_path(&mark, &path));
        Ok(entry)
    }

    /// The wall as it stands: every published picture, newest
    /// first. Readable by the node's members — that is v1's
    /// honest reach of "public": everyone in this house's
    /// Macksie world.
    pub fn plaza_wall(&self) -> Vec<Value> {
        let mut marks: Vec<(String, PublishedMark)> = self
            .keepings
            .lock()
            .map(|keepings| {
                keepings
                    .published
                    .iter()
                    .map(|(key, mark)| {
                        (
                            key.strip_prefix("pictures:").unwrap_or(key).to_string(),
                            mark.clone(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        marks.sort_by(|a, b| {
            b.1.published_at
                .cmp(&a.1.published_at)
                .then_with(|| a.0.cmp(&b.0))
        });
        marks
            .iter()
            .map(|(path, mark)| self.published_json(path, mark))
            .collect()
    }

    /// The stripped copy's resting place for one wall id, with
    /// the picture's own name for its content type — the only
    /// bytes the wall bytes road may serve. Nothing stands for
    /// an id no mark carries, so a guessed id finds no door.
    pub fn plaza_copy_for(&self, id: &str) -> Option<(PathBuf, String)> {
        let keepings = self.keepings.lock().ok()?;
        let (key, mark) = keepings.published.iter().find(|(_, mark)| mark.id == id)?;
        let path = key.strip_prefix("pictures:").unwrap_or(key);
        let copy = self.plaza_copy_path(mark, path);
        if !copy.is_file() {
            return None;
        }
        let name = path.rsplit('/').next().unwrap_or(path).to_string();
        Some((copy, name))
    }

    /// The source pictures-shelf path standing behind one
    /// wall id, if a mark carries that id. The wall bytes
    /// road asks this so a wall picture that is also a
    /// member's Meet photo can be held to the Meet ladder
    /// (see `crate::meet_photo`) even on the Plaza.
    pub fn plaza_source_path(&self, id: &str) -> Option<String> {
        let keepings = self.keepings.lock().ok()?;
        let (key, _) = keepings.published.iter().find(|(_, mark)| mark.id == id)?;
        Some(key.strip_prefix("pictures:").unwrap_or(key).to_string())
    }

    /// Bring the in-memory index back in step for one file
    /// after a write landed on it outside the upload road (a
    /// version restore): the entry is rebuilt from the file on
    /// disk, in the shape `finish_upload` leaves behind.
    fn refresh_entry(&self, shelf: Shelf, dest: &Path, rel: &str) {
        let Ok(metadata) = std::fs::metadata(dest) else {
            return;
        };
        let name = dest
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let entry = LibEntry {
            path: rel.to_string(),
            name,
            size: metadata.len(),
            modified: metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0),
            kind: kind_for(rel),
        };
        if let Ok(mut index) = self.index.lock() {
            let entries = index.entry(shelf).or_default();
            entries.retain(|held| held.path != entry.path);
            entries.push(entry);
        }
    }
}

/// How often the rescan sweep looks at the shelves: the
/// house minute, beside the planner and vanishing sweeps.
pub const RESCAN_SWEEP_SECONDS: u64 = 60;

/// The rescan sweep, spawned at boot beside the other sweeps:
/// files that arrive in a root ON DISK — which is exactly how
/// the node's own sync delivers them — appear in the Library
/// on their own, with no member asking for a rescan. The step
/// is a metadata scan compared against the standing index;
/// when nothing moved it costs the walk alone and changes
/// nothing, and it never writes to the roots, so it cannot
/// fight the sync that carries the files.
pub(crate) fn spawn_rescan_sweep(state: std::sync::Arc<crate::server::AppState>) {
    println!("library: the rescan sweep wakes every {RESCAN_SWEEP_SECONDS}s");
    tokio::spawn(async move {
        let mut ticker =
            tokio::time::interval(std::time::Duration::from_secs(RESCAN_SWEEP_SECONDS));
        loop {
            ticker.tick().await;
            if state.library.rescan_if_changed() {
                println!("library: the shelves moved on disk — the index is rebuilt");
            }
        }
    });
}

/// Copy a file while hashing it: the version's bytes and its
/// SHA-256 in one pass, in plain chunks.
fn copy_and_hash(source: &Path, dest: &Path) -> Result<(u64, String), String> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    let mut input = std::fs::File::open(source)
        .map_err(|error| format!("That file would not open: {error}"))?;
    let mut output = std::fs::File::create(dest)
        .map_err(|error| format!("The version would not rest: {error}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut written: u64 = 0;
    loop {
        let read = input
            .read(&mut buffer)
            .map_err(|error| format!("That file would not read: {error}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        output
            .write_all(&buffer[..read])
            .map_err(|error| format!("The version would not rest: {error}"))?;
        written += read as u64;
    }
    output
        .sync_all()
        .map_err(|error| format!("The version would not rest: {error}"))?;
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    Ok((written, hex))
}

/// One shelf's recursive scan (§2): dot-directories and
/// `.stversions` are skipped, as are Syncthing's temp files.
fn scan_dir(root: &Path, dir: &Path, out: &mut Vec<LibEntry>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if name.starts_with('.') {
                continue;
            }
            scan_dir(root, &path, out);
        } else if file_type.is_file() {
            if name.starts_with(".syncthing.") {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            let rel = path
                .strip_prefix(root)
                .map(|rel| rel.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| name.clone());
            out.push(LibEntry {
                path: rel,
                name,
                size: metadata.len(),
                modified: metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|duration| duration.as_secs())
                    .unwrap_or(0),
                kind: kind_for(&path.to_string_lossy()),
            });
        }
    }
}

/// A folder named on a road must stay a plain relative folder:
/// no leading slash, no `..`, no empty or dotted steps.
fn clean_folder(folder: &str) -> Result<String, String> {
    let folder = folder.trim().trim_matches('/');
    if folder.is_empty() {
        return Ok(String::new());
    }
    if folder.contains('\\') || folder.contains('\0') {
        return Err("That folder steps outside the shelf.".to_string());
    }
    let mut parts = Vec::new();
    for part in folder.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.starts_with('.') {
            return Err("That folder steps outside the shelf.".to_string());
        }
        parts.push(part);
    }
    Ok(parts.join("/"))
}

/// An upload's name is a plain file name — never a path.
fn clean_upload_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
        || name == "."
        || name == ".."
        || name.starts_with('.')
    {
        return Err("That name cannot stand on a shelf.".to_string());
    }
    if name.chars().count() > 200 {
        return Err("That name is longer than a shelf allows.".to_string());
    }
    Ok(name.to_string())
}

/// `name`, or `name (2)`, `name (3)`… — an upload never
/// overwrites (§2). The number rides before the extension.
fn collision_free_name(dir: &Path, name: &str) -> String {
    if !dir.join(name).exists() {
        return name.to_string();
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem.to_string(), format!(".{extension}")),
        _ => (name.to_string(), String::new()),
    };
    for n in 2..u64::MAX {
        let candidate = format!("{stem} ({n}){extension}");
        if !dir.join(&candidate).exists() {
            return candidate;
        }
    }
    name.to_string()
}

/// `<yyyy-mm>` for the Inbox landing, from unix seconds — the
/// civil calendar worked by hand (Howard Hinnant's algorithm),
/// so the Core grows no date dependency for one folder name.
fn year_month(now: u64) -> String {
    let days = (now / 86_400) as i64 + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    let year = if month <= 2 { year + 1 } else { year };
    format!("{year:04}-{month:02}")
}

// ----- §1: EXIF stripping at entry, built first -----

/// What the strip did, in the upload answer's own words (§1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripOutcome {
    /// Metadata stood there and is gone.
    Stripped,
    /// A strippable kind, but no metadata stood in it.
    NoMetadata,
    /// Not a kind the door strips; the bytes passed untouched.
    NotApplicable,
}

impl StripOutcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            StripOutcome::Stripped => "yes",
            StripOutcome::NoMetadata => "no-metadata",
            StripOutcome::NotApplicable => "not-applicable",
        }
    }
}

/// Strip a picture's bytes in memory, by extension. JPEG and
/// PNG are the strippable kinds; anything else passes through
/// untouched and says so. A malformed JPEG/PNG is refused
/// whole — the caller stores nothing.
pub fn strip_image_bytes(name: &str, bytes: &[u8]) -> Result<(Vec<u8>, StripOutcome), String> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        let (out, changed) = strip_jpeg(bytes)?;
        Ok((
            out,
            if changed {
                StripOutcome::Stripped
            } else {
                StripOutcome::NoMetadata
            },
        ))
    } else if lower.ends_with(".png") {
        let (out, changed) = strip_png(bytes)?;
        Ok((
            out,
            if changed {
                StripOutcome::Stripped
            } else {
                StripOutcome::NoMetadata
            },
        ))
    } else {
        Ok((bytes.to_vec(), StripOutcome::NotApplicable))
    }
}

/// Strip one picture resting in a temp file; rewrites the file
/// only when something was actually removed.
fn strip_picture_file(temp: &Path, name: &str) -> Result<&'static str, String> {
    let bytes = crate::state_seal::read(temp)
        .map_err(|error| format!("The upload would not read back: {error}"))?;
    let (stripped, outcome) = strip_image_bytes(name, &bytes)?;
    if outcome == StripOutcome::Stripped {
        std::fs::write(temp, &stripped)
            .map_err(|error| format!("The stripped picture would not rest: {error}"))?;
    }
    Ok(outcome.as_str())
}

// ----- §1b: video container metadata stripping at entry -----
//
// The video sibling of the picture strip above, built for Ivy's
// upload door: a phone or gallery video arrives carrying its
// container's diary — creation timestamps in the header boxes,
// the camera or encoder's name, and, worst of all, a location
// fix — inside MP4 `udta`/`meta` boxes or a WebM's `Tags`
// element and `Info` strings. Those bytes say where the filmer
// stood; they never ride into storage.
//
// The surgery is IN PLACE and size-preserving, the strongest
// shape of stream copy: a metadata box becomes a `free` box of
// the same size with its payload zeroed, a metadata element
// becomes an EBML `Void` of the same total length, and the
// header creation/modification times are zeroed where they
// stand. Nothing moves, so every chunk offset (`stco`/`co64`),
// every SeekHead entry and every Cue point stays true, the
// media payloads pass byte-identical, and the file keeps its
// exact length and duration. No re-encode, no external tool.
//
// A malformed MP4/WebM is refused whole, the picture strip's
// sentence: the caller stores nothing. Ogg is the honest gap:
// its comment headers are woven into the stream's own packets
// and page checksums, so there is no safe in-place cut; Ogg
// bytes pass untouched and say NotApplicable, and no words
// anywhere claim otherwise.

const VIDEO_REFUSAL: &str = "That video is not whole enough to strip safely, so it was not kept.";

/// Strip a video's container metadata in memory, by extension.
/// MP4-family (mp4/mov/m4v) and WebM/Matroska (webm/mkv) are
/// the strippable kinds; anything else passes through untouched
/// and says so. A malformed strippable video is refused whole.
pub fn strip_video_bytes(name: &str, bytes: &[u8]) -> Result<(Vec<u8>, StripOutcome), String> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".mp4") || lower.ends_with(".mov") || lower.ends_with(".m4v") {
        strip_mp4(bytes)
    } else if lower.ends_with(".webm") || lower.ends_with(".mkv") {
        strip_webm(bytes)
    } else if lower.ends_with(".ogv") || lower.ends_with(".ogg") {
        // The pinned Ogg decision stands — the bytes pass
        // unstripped — but sniffing (run #9, lane E, §1c below)
        // still confirms the file actually is Ogg: a non-Ogg
        // body wearing an Ogg name is refused whole.
        if bytes.starts_with(b"OggS") {
            Ok((bytes.to_vec(), StripOutcome::NotApplicable))
        } else {
            Err(VIDEO_REFUSAL.to_string())
        }
    } else {
        Ok((bytes.to_vec(), StripOutcome::NotApplicable))
    }
}

// ----- §1c: upload type sniffing (run #9, lane E) -----
//
// A file's name and its claimed content type are claims; the
// bytes are the truth. Before an upload rests — on the Vault
// road (`FileStore::save`, which calls `verify_upload_bytes`)
// and on this library's own landing road (`finish_upload`,
// which calls `verify_upload_header`) — the bytes must wear
// the shape of the kind they claim to be. A renamed executable
// or script claiming to be a picture is refused whole, and a
// header too short or broken to prove the kind is refused
// with it. Nothing here panics on short input: every check is
// a length-guarded prefix test.
//
// The deep checks reuse §1/§1b: a claimed JPEG/PNG must
// survive the strip parser's walk, and a claimed MP4/WebM
// must survive the container walk — the same parsers that
// already refuse a malformed file at the strip door. The
// strip itself is NOT applied by sniffing: sniffing only
// reads. (The Vault stores the member's own bytes untouched;
// stripping stays the library / Plaza rule.)
//
// Ogg is the pinned exception from §1b: its bytes are never
// stripped — but sniffing still confirms an `.ogv`/`.ogg`/
// `.opus` really is Ogg (`OggS`), here and in
// `strip_video_bytes`.
//
// An honest generic claim — no recognised extension and
// `application/octet-stream` — carries no shape to check
// against and passes: a `.bin` may be anything, including a
// program the member keeps on purpose. The refusal is for
// lying about a kind, not for keeping binaries.

/// The kinds of file a name or a content type can claim, at
/// the grain the bytes can prove. Formats whose containers
/// share one provable shape share one kind: the ISO-BMFF
/// family (mp4/mov/m4v/m4a) all open with an `ftyp` box, and
/// WebM/Matroska share the EBML header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClaimedKind {
    Jpeg,
    Png,
    Gif,
    Webp,
    Bmp,
    Heic,
    Ftyp,
    Ebml,
    Mp2t,
    Mp3,
    Ogg,
    Wav,
    Flac,
    Wma,
    Pdf,
    Zip,
    Gzip,
    Text,
}

fn kind_for_name(name: &str) -> Option<ClaimedKind> {
    let extension = name
        .rsplit('.')
        .next()
        .filter(|_| name.contains('.'))
        .unwrap_or("")
        .to_ascii_lowercase();
    kind_for_extension(&extension)
}

fn kind_for_extension(extension: &str) -> Option<ClaimedKind> {
    Some(match extension {
        "jpg" | "jpeg" => ClaimedKind::Jpeg,
        "png" => ClaimedKind::Png,
        "gif" => ClaimedKind::Gif,
        "webp" => ClaimedKind::Webp,
        "bmp" => ClaimedKind::Bmp,
        "heic" | "heif" => ClaimedKind::Heic,
        "mp4" | "mov" | "m4v" | "m4a" => ClaimedKind::Ftyp,
        "webm" | "mkv" => ClaimedKind::Ebml,
        "ts" => ClaimedKind::Mp2t,
        "mp3" => ClaimedKind::Mp3,
        "ogg" | "ogv" | "opus" => ClaimedKind::Ogg,
        "wav" => ClaimedKind::Wav,
        "flac" => ClaimedKind::Flac,
        "wma" => ClaimedKind::Wma,
        "pdf" => ClaimedKind::Pdf,
        "zip" => ClaimedKind::Zip,
        "gz" => ClaimedKind::Gzip,
        "txt" | "md" | "json" | "csv" => ClaimedKind::Text,
        _ => return None,
    })
}

/// The kind a claimed content type names, if it names one the
/// bytes can prove. Parameters (`; charset=…`) are not part of
/// the claim.
fn kind_for_content_type(content_type: &str) -> Option<ClaimedKind> {
    let main = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    Some(match main.as_str() {
        "image/jpeg" => ClaimedKind::Jpeg,
        "image/png" => ClaimedKind::Png,
        "image/gif" => ClaimedKind::Gif,
        "image/webp" => ClaimedKind::Webp,
        "image/bmp" | "image/x-ms-bmp" => ClaimedKind::Bmp,
        "image/heic" | "image/heif" => ClaimedKind::Heic,
        "video/mp4" | "video/quicktime" | "video/x-m4v" | "audio/mp4" => ClaimedKind::Ftyp,
        "video/webm" | "video/x-matroska" => ClaimedKind::Ebml,
        "video/mp2t" => ClaimedKind::Mp2t,
        "audio/mpeg" => ClaimedKind::Mp3,
        "audio/ogg" | "video/ogg" | "audio/opus" => ClaimedKind::Ogg,
        "audio/wav" | "audio/x-wav" | "audio/wave" => ClaimedKind::Wav,
        "audio/flac" | "audio/x-flac" => ClaimedKind::Flac,
        "audio/x-ms-wma" => ClaimedKind::Wma,
        "application/pdf" => ClaimedKind::Pdf,
        "application/zip" | "application/x-zip-compressed" => ClaimedKind::Zip,
        "application/gzip" | "application/x-gzip" => ClaimedKind::Gzip,
        "application/json" => ClaimedKind::Text,
        _ if main.starts_with("text/") => ClaimedKind::Text,
        _ => return None,
    })
}

fn sniff_refusal(name: &str) -> String {
    format!("Those bytes are not the kind of file '{name}' claims to be, so it was not kept.")
}

/// Does `bytes` (a whole file, or a prefix of one) wear
/// `kind`'s shape? Every arm is length-guarded, so a short or
/// truncated header simply answers no.
fn header_matches(kind: ClaimedKind, bytes: &[u8]) -> bool {
    match kind {
        ClaimedKind::Jpeg => bytes.len() >= 3 && bytes[..3] == [0xFF, 0xD8, 0xFF],
        ClaimedKind::Png => bytes.len() >= 8 && bytes[..8] == [137, 80, 78, 71, 13, 10, 26, 10],
        ClaimedKind::Gif => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        ClaimedKind::Webp => {
            bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
        }
        ClaimedKind::Bmp => bytes.len() >= 14 && bytes.starts_with(b"BM"),
        ClaimedKind::Heic => {
            bytes.len() >= 12
                && &bytes[4..8] == b"ftyp"
                && matches!(
                    &bytes[8..12],
                    b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"mif2" | b"msf1"
                )
        }
        ClaimedKind::Ftyp => {
            // An `ftyp` box whose size is 0 (to end of file), 1
            // (a largesize follows), or a real size >= its own
            // 8-byte header.
            bytes.len() >= 8
                && &bytes[4..8] == b"ftyp"
                && matches!(
                    u32::from_be_bytes(bytes[..4].try_into().unwrap()),
                    0 | 1 | 8..
                )
        }
        ClaimedKind::Ebml => bytes.len() >= 4 && bytes[..4] == [0x1A, 0x45, 0xDF, 0xA3],
        // MPEG-TS wears no magic beyond its sync byte, repeated
        // every 188 bytes; a second sync is required whenever
        // the file is long enough to hold one.
        ClaimedKind::Mp2t => {
            !bytes.is_empty() && bytes[0] == 0x47 && (bytes.len() <= 188 || bytes[188] == 0x47)
        }
        ClaimedKind::Mp3 => {
            bytes.starts_with(b"ID3")
                || (bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] & 0xE0 == 0xE0)
        }
        ClaimedKind::Ogg => bytes.starts_with(b"OggS"),
        ClaimedKind::Wav => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WAVE",
        ClaimedKind::Flac => bytes.starts_with(b"fLaC"),
        ClaimedKind::Wma => bytes.starts_with(&[
            0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62,
            0xCE, 0x6C,
        ]),
        ClaimedKind::Pdf => bytes.starts_with(b"%PDF-"),
        ClaimedKind::Zip => {
            bytes.starts_with(b"PK\x03\x04")
                || bytes.starts_with(b"PK\x05\x06")
                || bytes.starts_with(b"PK\x07\x08")
        }
        ClaimedKind::Gzip => bytes.len() >= 2 && bytes[..2] == [0x1F, 0x8B],
        // A text header: no NUL, and not wearing any binary
        // kind's shape. (Whole-file UTF-8 proof is the full
        // check's work, in `verify_upload_bytes`; a header may
        // end mid-character.)
        ClaimedKind::Text => {
            !bytes.contains(&0)
                && ![
                    ClaimedKind::Jpeg,
                    ClaimedKind::Png,
                    ClaimedKind::Gif,
                    ClaimedKind::Webp,
                    ClaimedKind::Heic,
                    ClaimedKind::Ftyp,
                    ClaimedKind::Ebml,
                    ClaimedKind::Mp3,
                    ClaimedKind::Ogg,
                    ClaimedKind::Flac,
                    ClaimedKind::Pdf,
                    ClaimedKind::Zip,
                    ClaimedKind::Gzip,
                ]
                .iter()
                .any(|other| header_matches(*other, bytes))
                && !bytes.starts_with(b"MZ")
                && !bytes.starts_with(&[0x7F, b'E', b'L', b'F'])
        }
    }
}

/// The header-level sniff, for a road that streams: `header`
/// is the file's first bytes (up to the caller's read), and
/// the name is the claim. A name claiming no provable kind
/// passes unchecked.
pub fn verify_upload_header(name: &str, header: &[u8]) -> Result<(), String> {
    let Some(kind) = kind_for_name(name) else {
        return Ok(());
    };
    if header_matches(kind, header) {
        Ok(())
    } else {
        Err(sniff_refusal(name))
    }
}

/// Read a temp file's first bytes and sniff them against its
/// name — `finish_upload`'s door check.
fn verify_upload_header_file(temp: &Path, name: &str) -> Result<(), String> {
    use std::io::Read as _;
    let file = std::fs::File::open(temp)
        .map_err(|error| format!("The upload would not read back: {error}"))?;
    let mut header = Vec::new();
    file.take(8192)
        .read_to_end(&mut header)
        .map_err(|error| format!("The upload would not read back: {error}"))?;
    verify_upload_header(name, &header)
}

/// The full sniff, for a road holding the whole file in
/// memory (the Vault, whose cap is 50 MiB): the name and the
/// claimed content type must agree with each other, and the
/// bytes must prove the kind — structurally, for the kinds
/// §1/§1b already parse. A claim of no provable kind (an
/// `.bin`, an octet stream) passes.
pub fn verify_upload_bytes(
    name: &str,
    content_type: Option<&str>,
    bytes: &[u8],
) -> Result<(), String> {
    let ext_kind = kind_for_name(name);
    let type_kind = content_type.and_then(kind_for_content_type);
    if let (Some(by_name), Some(by_type)) = (ext_kind, type_kind)
        && by_name != by_type
    {
        return Err(format!(
            "The name '{name}' and the claimed type '{}' name different kinds of file, so it was not kept.",
            content_type.unwrap_or("")
        ));
    }
    let Some(kind) = ext_kind.or(type_kind) else {
        return Ok(());
    };
    if bytes.is_empty() {
        return Err(sniff_refusal(name));
    }
    match kind {
        // The strip parsers are the proof: they walk the whole
        // structure and refuse anything malformed or truncated.
        ClaimedKind::Jpeg => strip_jpeg(bytes)
            .map(|_| ())
            .map_err(|_| sniff_refusal(name)),
        ClaimedKind::Png => strip_png(bytes)
            .map(|_| ())
            .map_err(|_| sniff_refusal(name)),
        ClaimedKind::Ftyp => strip_mp4(bytes)
            .map(|_| ())
            .map_err(|_| sniff_refusal(name)),
        ClaimedKind::Ebml => strip_webm(bytes)
            .map(|_| ())
            .map_err(|_| sniff_refusal(name)),
        ClaimedKind::Text => {
            if std::str::from_utf8(bytes).is_ok() && header_matches(ClaimedKind::Text, bytes) {
                Ok(())
            } else {
                Err(sniff_refusal(name))
            }
        }
        _ => {
            if header_matches(kind, bytes) {
                Ok(())
            } else {
                Err(sniff_refusal(name))
            }
        }
    }
}

// ----- MP4-family surgery -----

/// One parsed MP4 box: where its header starts, where its
/// payload starts, and where the box ends.
#[derive(Clone, Copy)]
struct Mp4Box {
    start: usize,
    payload: usize,
    end: usize,
    kind: [u8; 4],
}

/// Walk the boxes that exactly tile `buf[start..end]`. A box
/// that does not fit — a size under its own header, a size
/// running past the end, trailing scraps — refuses the file.
fn mp4_boxes(buf: &[u8], start: usize, end: usize) -> Result<Vec<Mp4Box>, String> {
    let mut boxes = Vec::new();
    let mut pos = start;
    while pos < end {
        if end - pos < 8 {
            return Err(VIDEO_REFUSAL.to_string());
        }
        let size32 = u32::from_be_bytes(buf[pos..pos + 4].try_into().unwrap());
        let kind: [u8; 4] = buf[pos + 4..pos + 8].try_into().unwrap();
        let (header, size) = match size32 {
            1 => {
                if end - pos < 16 {
                    return Err(VIDEO_REFUSAL.to_string());
                }
                let large = u64::from_be_bytes(buf[pos + 8..pos + 16].try_into().unwrap());
                if large < 16 || large > (end - pos) as u64 {
                    return Err(VIDEO_REFUSAL.to_string());
                }
                (16usize, large as usize)
            }
            0 => (8usize, end - pos),
            _ => {
                let size = size32 as usize;
                if size < 8 || size > end - pos {
                    return Err(VIDEO_REFUSAL.to_string());
                }
                (8usize, size)
            }
        };
        boxes.push(Mp4Box {
            start: pos,
            payload: pos + header,
            end: pos + size,
            kind,
        });
        pos += size;
    }
    Ok(boxes)
}

/// Turn a box into a `free` box of the same size, its payload
/// zeroed: the metadata bytes are gone and every offset in the
/// file stays true.
fn mp4_free_box(out: &mut [u8], b: &Mp4Box) {
    out[b.start + 4..b.start + 8].copy_from_slice(b"free");
    out[b.payload..b.end].fill(0);
}

/// Zero a header box's creation/modification times where they
/// stand. mvhd, tkhd and mdhd share the layout: a version byte,
/// three flag bytes, then the two times — 4 bytes each in
/// version 0, 8 bytes each in version 1.
fn mp4_zero_times(out: &mut [u8], b: &Mp4Box) -> Result<(), String> {
    let payload_len = b.end - b.payload;
    if payload_len < 4 {
        return Err(VIDEO_REFUSAL.to_string());
    }
    let span = match out[b.payload] {
        0 => 4 + 8,
        1 => 4 + 16,
        _ => return Err(VIDEO_REFUSAL.to_string()),
    };
    if payload_len < span {
        return Err(VIDEO_REFUSAL.to_string());
    }
    out[b.payload + 4..b.payload + span].fill(0);
    Ok(())
}

/// The XMP usertype an MP4 `uuid` box carries when it holds an
/// XMP packet (the camera/GPS diary in its XML coat).
const XMP_USERTYPE: [u8; 16] = [
    0xBE, 0x7A, 0xCF, 0xCB, 0x97, 0xA9, 0x42, 0xE8, 0x9C, 0x71, 0x99, 0x94, 0x91, 0xE3, 0xAF, 0xAC,
];

fn strip_mp4(bytes: &[u8]) -> Result<(Vec<u8>, StripOutcome), String> {
    let mut out = bytes.to_vec();
    let top = mp4_boxes(&out, 0, out.len())?;
    // The first box names the family (ftyp/styp) or is an old
    // QuickTime prelude; anything else is not the container its
    // name claims, and is refused rather than passed through.
    match top.first().map(|b| &b.kind) {
        Some(b"ftyp" | b"styp" | b"free" | b"skip" | b"wide" | b"pnot" | b"mdat" | b"moov") => {}
        _ => return Err(VIDEO_REFUSAL.to_string()),
    }
    // Every moov box is walked, not just the last one standing:
    // a file carrying two moovs (a fast-start copy plus the
    // original, say) must not keep a diary in the one the walk
    // skipped (run #5 lane E).
    let mut moovs: Vec<Mp4Box> = Vec::new();
    for b in &top {
        match &b.kind {
            b"udta" | b"meta" => mp4_free_box(&mut out, b),
            b"uuid" if out[b.payload..b.end].starts_with(&XMP_USERTYPE) => {
                mp4_free_box(&mut out, b)
            }
            b"moov" => moovs.push(*b),
            _ => {}
        }
    }
    if moovs.is_empty() {
        return Err(VIDEO_REFUSAL.to_string());
    }
    for moov in &moovs {
        for b in mp4_boxes(&out, moov.payload, moov.end)? {
            match &b.kind {
                b"udta" | b"meta" => mp4_free_box(&mut out, &b),
                b"uuid" if out[b.payload..b.end].starts_with(&XMP_USERTYPE) => {
                    mp4_free_box(&mut out, &b)
                }
                b"mvhd" => mp4_zero_times(&mut out, &b)?,
                b"trak" => {
                    for t in mp4_boxes(&out, b.payload, b.end)? {
                        match &t.kind {
                            b"udta" | b"meta" => mp4_free_box(&mut out, &t),
                            b"uuid" if out[t.payload..t.end].starts_with(&XMP_USERTYPE) => {
                                mp4_free_box(&mut out, &t)
                            }
                            b"tkhd" => mp4_zero_times(&mut out, &t)?,
                            b"mdia" => {
                                for m in mp4_boxes(&out, t.payload, t.end)? {
                                    match &m.kind {
                                        b"mdhd" => mp4_zero_times(&mut out, &m)?,
                                        b"udta" | b"meta" => mp4_free_box(&mut out, &m),
                                        b"uuid"
                                            if out[m.payload..m.end].starts_with(&XMP_USERTYPE) =>
                                        {
                                            mp4_free_box(&mut out, &m)
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let outcome = if out[..] != bytes[..] {
        StripOutcome::Stripped
    } else {
        StripOutcome::NoMetadata
    };
    Ok((out, outcome))
}

// ----- WebM / Matroska (EBML) surgery -----

/// One parsed EBML element: where its ID starts, where its
/// payload starts, and where the element ends. `size` is None
/// for the unknown-size form (legal for Segment and Cluster).
#[derive(Clone, Copy)]
struct EbmlElement {
    start: usize,
    payload: usize,
    end: usize,
    id: u32,
    size: Option<u64>,
}

/// Read an EBML element ID at `pos` (1–4 bytes, marker bits
/// kept — IDs are compared whole).
fn ebml_read_id(buf: &[u8], pos: usize, end: usize) -> Result<(u32, usize), String> {
    if pos >= end || buf[pos] == 0 {
        return Err(VIDEO_REFUSAL.to_string());
    }
    let len = buf[pos].leading_zeros() as usize + 1;
    if len > 4 || pos + len > end {
        return Err(VIDEO_REFUSAL.to_string());
    }
    let mut id: u32 = 0;
    for i in 0..len {
        id = (id << 8) | buf[pos + i] as u32;
    }
    Ok((id, len))
}

/// Read an EBML data size at `pos`: the vint beside the ID.
/// All-ones data bits are the unknown size, spoken as None.
fn ebml_read_size(buf: &[u8], pos: usize, end: usize) -> Result<(Option<u64>, usize), String> {
    if pos >= end || buf[pos] == 0 {
        return Err(VIDEO_REFUSAL.to_string());
    }
    let len = buf[pos].leading_zeros() as usize + 1;
    if len > 8 || pos + len > end {
        return Err(VIDEO_REFUSAL.to_string());
    }
    // The first byte's data bits sit under the marker; an
    // 8-wide vint has none at all (and shifting a byte by 8
    // would be a bug of its own).
    let mask: u8 = if len >= 8 { 0 } else { 0xFF >> len };
    let mut value: u64 = (buf[pos] & mask) as u64;
    for i in 1..len {
        value = (value << 8) | buf[pos + i] as u64;
    }
    if value == (1u64 << (7 * len)) - 1 {
        Ok((None, len))
    } else {
        Ok((Some(value), len))
    }
}

/// Read the whole element at `pos`, bounded by `end`. An
/// unknown-size element runs to its parent's end.
fn ebml_read_element(buf: &[u8], pos: usize, end: usize) -> Result<EbmlElement, String> {
    let (id, id_len) = ebml_read_id(buf, pos, end)?;
    let (size, size_len) = ebml_read_size(buf, pos + id_len, end)?;
    let payload = pos + id_len + size_len;
    let elem_end = match size {
        Some(s) => {
            let s = usize::try_from(s).map_err(|_| VIDEO_REFUSAL.to_string())?;
            let e = payload
                .checked_add(s)
                .ok_or_else(|| VIDEO_REFUSAL.to_string())?;
            if e > end {
                return Err(VIDEO_REFUSAL.to_string());
            }
            e
        }
        None => end,
    };
    Ok(EbmlElement {
        start: pos,
        payload,
        end: elem_end,
        id,
        size,
    })
}

/// Rewrite the element in place as an EBML Void (0xEC) of the
/// exact same total length, its payload zeroed: the metadata
/// bytes are gone and no offset anywhere in the file moves.
fn ebml_void(out: &mut [u8], e: &EbmlElement) -> Result<(), String> {
    let total = e.end - e.start;
    if total < 3 {
        return Err(VIDEO_REFUSAL.to_string());
    }
    // The smallest size-vint width whose field holds the Void's
    // payload (the whole element less its ID and size bytes).
    let mut width = 0usize;
    for w in 1..=8usize {
        if total - 1 - w <= ((1u64 << (7 * w)) - 2) as usize {
            width = w;
            break;
        }
    }
    if width == 0 {
        return Err(VIDEO_REFUSAL.to_string());
    }
    let payload_len = (total - 1 - width) as u64;
    let region = &mut out[e.start..e.end];
    region.fill(0);
    region[0] = 0xEC;
    let mut v = payload_len | (1u64 << (7 * width));
    for i in (0..width).rev() {
        region[1 + i] = (v & 0xFF) as u8;
        v >>= 8;
    }
    Ok(())
}

/// CRC-32 as Matroska speaks it (ISO 3309, the zip CRC), used
/// to keep a stripped file's own checksums true.
fn ebml_crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// Rest a parent's CRC-32 elements true after surgery inside
/// it: a CRC element holds the checksum of everything after it
/// in its parent, stored little-endian (Matroska's quirk).
fn ebml_rest_crc(out: &mut [u8], crcs: &[EbmlElement], parent_end: usize) -> Result<(), String> {
    for crc in crcs.iter().rev() {
        if crc.end - crc.payload != 4 {
            return Err(VIDEO_REFUSAL.to_string());
        }
        let value = ebml_crc32(&out[crc.end..parent_end]);
        out[crc.payload..crc.end].copy_from_slice(&value.to_le_bytes());
    }
    Ok(())
}

/// Strip one WebM Info element's diary strings in place:
/// the muxing/writing application names (the camera or
/// encoder's calling card), the segment's original file name,
/// and the DateUTC — never the Duration, the timecode scale,
/// or the title the creator chose.
fn strip_webm_info(out: &mut [u8], info: &EbmlElement) -> Result<(), String> {
    if info.size.is_none() {
        return Err(VIDEO_REFUSAL.to_string());
    }
    let before = out[info.start..info.end].to_vec();
    let mut crcs: Vec<EbmlElement> = Vec::new();
    let mut pos = info.payload;
    while pos < info.end {
        let el = ebml_read_element(out, pos, info.end)?;
        if el.size.is_none() {
            return Err(VIDEO_REFUSAL.to_string());
        }
        match el.id {
            // MuxingApp, WritingApp, SegmentFilename.
            0x4D80 | 0x5741 | 0x7384 => ebml_void(out, &el)?,
            // DateUTC — the segment's clock, not its film.
            // (The Duration, 0x4489, is the film's own length
            // and always stands.)
            0x4461 => ebml_void(out, &el)?,
            0xBF => crcs.push(el),
            _ => {}
        }
        pos = el.end;
    }
    if out[info.start..info.end] != before[..] {
        ebml_rest_crc(out, &crcs, info.end)?;
    }
    Ok(())
}

fn strip_webm(bytes: &[u8]) -> Result<(Vec<u8>, StripOutcome), String> {
    let mut out = bytes.to_vec();
    // The EBML header opens the file; its payload names the
    // document kind, never the filmer, and passes whole.
    let header = ebml_read_element(&out, 0, out.len())?;
    if header.id != 0x1A45_DFA3 || header.size.is_none() {
        return Err(VIDEO_REFUSAL.to_string());
    }
    let segment = ebml_read_element(&out, header.end, out.len())?;
    if segment.id != 0x1853_8067 {
        return Err(VIDEO_REFUSAL.to_string());
    }
    if segment.size.is_some() && segment.end != out.len() {
        return Err(VIDEO_REFUSAL.to_string());
    }
    let mut crcs: Vec<EbmlElement> = Vec::new();
    let mut pos = segment.payload;
    while pos < segment.end {
        let el = ebml_read_element(&out, pos, segment.end)?;
        if el.size.is_none() && el.id != 0x1F43_B675 {
            // Only a Cluster may stand unknown-sized beside the
            // header region; it runs to the segment's end and
            // the walk is done — the diary always stands before
            // the media.
            return Err(VIDEO_REFUSAL.to_string());
        }
        match el.id {
            // Tags: every tag the muxer wrote — location,
            // creation time, encoder — in one element.
            0x1254_C367 => ebml_void(&mut out, &el)?,
            0x1549_A966 => strip_webm_info(&mut out, &el)?,
            0xBF => crcs.push(el),
            _ => {}
        }
        pos = el.end;
    }
    if out[..] != bytes[..] {
        ebml_rest_crc(&mut out, &crcs, segment.end)?;
    }
    let outcome = if out[..] != bytes[..] {
        StripOutcome::Stripped
    } else {
        StripOutcome::NoMetadata
    };
    Ok((out, outcome))
}

/// JPEG surgery: walk the segments before the scan data; drop
/// APP1 (0xE1 — EXIF + XMP) and COM (0xFE); pass every other
/// segment and all of the image data through byte-identical.
/// Anything that does not parse as whole segments is refused.
fn strip_jpeg(bytes: &[u8]) -> Result<(Vec<u8>, bool), String> {
    const REFUSAL: &str = "That picture is not whole enough to strip safely, so it was not kept.";
    if bytes.len() < 2 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return Err(REFUSAL.to_string());
    }
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&bytes[..2]);
    let mut pos = 2usize;
    let mut changed = false;
    loop {
        // A marker: 0xFF, any padding 0xFFs, then the marker byte.
        if pos + 1 >= bytes.len() || bytes[pos] != 0xFF {
            return Err(REFUSAL.to_string());
        }
        let mut marker_at = pos + 1;
        while marker_at < bytes.len() && bytes[marker_at] == 0xFF {
            marker_at += 1;
        }
        if marker_at >= bytes.len() {
            return Err(REFUSAL.to_string());
        }
        let marker = bytes[marker_at];
        if marker == 0x00 || marker == 0xD8 {
            return Err(REFUSAL.to_string());
        }
        if marker == 0xDA {
            // Start of scan: the rest is image data, untouched.
            out.extend_from_slice(&bytes[pos..]);
            return Ok((out, changed));
        }
        if marker == 0xD9 {
            // End of image.
            out.extend_from_slice(&bytes[pos..]);
            return Ok((out, changed));
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            // Standalone markers carry no length.
            out.extend_from_slice(&bytes[pos..=marker_at]);
            pos = marker_at + 1;
            continue;
        }
        // A length-bearing segment: two length bytes (counting
        // themselves) then the payload.
        if marker_at + 3 > bytes.len() {
            return Err(REFUSAL.to_string());
        }
        let length = u16::from_be_bytes([bytes[marker_at + 1], bytes[marker_at + 2]]) as usize;
        if length < 2 {
            return Err(REFUSAL.to_string());
        }
        let end = marker_at + 1 + length;
        if end > bytes.len() {
            return Err(REFUSAL.to_string());
        }
        if marker == 0xE1 || marker == 0xFE {
            changed = true;
        } else {
            out.extend_from_slice(&bytes[pos..end]);
        }
        pos = end;
    }
}

/// PNG surgery: walk the chunks; drop `eXIf`, `tEXt`, `zTXt`,
/// and `iTXt`; pass every other chunk (and anything after
/// IEND) through byte-identical. A truncated chunk is refused.
fn strip_png(bytes: &[u8]) -> Result<(Vec<u8>, bool), String> {
    const REFUSAL: &str = "That picture is not whole enough to strip safely, so it was not kept.";
    const SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
    if bytes.len() < 8 || bytes[..8] != SIGNATURE {
        return Err(REFUSAL.to_string());
    }
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&SIGNATURE);
    let mut pos = 8usize;
    let mut changed = false;
    loop {
        if pos + 8 > bytes.len() {
            return Err(REFUSAL.to_string());
        }
        let length =
            u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
                as usize;
        let kind = &bytes[pos + 4..pos + 8];
        let end = pos + 8 + length + 4; // header + data + CRC
        if end > bytes.len() {
            return Err(REFUSAL.to_string());
        }
        let drop = matches!(kind, b"eXIf" | b"tEXt" | b"zTXt" | b"iTXt");
        if drop {
            changed = true;
        } else {
            out.extend_from_slice(&bytes[pos..end]);
        }
        let was_iend = kind == b"IEND";
        pos = end;
        if was_iend {
            out.extend_from_slice(&bytes[pos..]);
            return Ok((out, changed));
        }
    }
}

/// The content type the bytes road speaks for a name, by
/// extension; the unknown is honestly an octet stream.
pub fn content_type_for(name: &str) -> &'static str {
    let extension = name
        .rsplit('.')
        .next()
        .filter(|_| name.contains('.'))
        .unwrap_or("")
        .to_ascii_lowercase();
    match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "bmp" => "image/bmp",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "ts" => "video/mp2t",
        "m4v" => "video/x-m4v",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "ogg" => "audio/ogg",
        "opus" => "audio/opus",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "wma" => "audio/x-ms-wma",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "md" => "text/markdown",
        "json" => "application/json",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    /// A synthetic JPEG: SOI, an APP0, an APP1 carrying a fake
    /// EXIF header, a COM, a DQT-ish segment, then SOS + scan
    /// bytes + EOI (the tail after SOS is never parsed).
    fn jpeg_with_metadata() -> (Vec<u8>, Vec<u8>) {
        let mut full = vec![0xFF, 0xD8];
        let mut clean = vec![0xFF, 0xD8];
        let segment = |marker: u8, payload: &[u8]| -> Vec<u8> {
            let mut seg = vec![0xFF, marker];
            seg.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
            seg.extend_from_slice(payload);
            seg
        };
        let app0 = segment(0xE0, b"JFIF\0");
        full.extend_from_slice(&app0);
        clean.extend_from_slice(&app0);
        full.extend_from_slice(&segment(0xE1, b"Exif\0\0GPSDATA"));
        full.extend_from_slice(&segment(0xFE, b"a comment"));
        let dqt = segment(0xDB, &[7u8; 16]);
        full.extend_from_slice(&dqt);
        clean.extend_from_slice(&dqt);
        let tail = [0xFF, 0xDA, 0x00, 0x08, 1, 2, 3, 0xFF, 0x00, 9, 0xFF, 0xD9];
        full.extend_from_slice(&tail);
        clean.extend_from_slice(&tail);
        (full, clean)
    }

    #[test]
    fn jpeg_strip_removes_app1_and_com_byte_exact() {
        let (full, clean) = jpeg_with_metadata();
        let (out, outcome) = strip_image_bytes("photo.jpg", &full).expect("strip");
        assert_eq!(outcome, StripOutcome::Stripped);
        assert_eq!(out, clean, "everything else passes byte-identical");
    }

    #[test]
    fn jpeg_without_metadata_reports_no_metadata() {
        let (_, clean) = jpeg_with_metadata();
        let (out, outcome) = strip_image_bytes("photo.jpeg", &clean).expect("strip");
        assert_eq!(outcome, StripOutcome::NoMetadata);
        assert_eq!(out, clean);
    }

    #[test]
    fn malformed_jpeg_is_refused_whole() {
        // APP1 promises 40 bytes; the file ends long before.
        let bad = [0xFF, 0xD8, 0xFF, 0xE1, 0x00, 0x28, b'E', b'x'];
        assert!(strip_image_bytes("photo.jpg", &bad).is_err());
        // Not a JPEG at all.
        assert!(strip_image_bytes("photo.jpg", b"plain text").is_err());
        // Truncated before any scan.
        assert!(strip_image_bytes("photo.jpg", &[0xFF, 0xD8, 0xFF]).is_err());
    }

    fn png_chunk(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut chunk = Vec::new();
        chunk.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        chunk.extend_from_slice(kind);
        chunk.extend_from_slice(payload);
        chunk.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]); // CRC rides along
        chunk
    }

    #[test]
    fn png_strip_removes_metadata_chunks_byte_exact() {
        let signature = [137, 80, 78, 71, 13, 10, 26, 10];
        let ihdr = png_chunk(b"IHDR", &[0u8; 13]);
        let idat = png_chunk(b"IDAT", &[1, 2, 3, 4]);
        let iend = png_chunk(b"IEND", &[]);
        let mut full = signature.to_vec();
        full.extend_from_slice(&ihdr);
        full.extend_from_slice(&png_chunk(b"eXIf", &[9; 20]));
        full.extend_from_slice(&png_chunk(b"tEXt", b"GPS\0somewhere"));
        full.extend_from_slice(&idat);
        full.extend_from_slice(&png_chunk(b"iTXt", b"xmp"));
        full.extend_from_slice(&iend);
        let mut clean = signature.to_vec();
        clean.extend_from_slice(&ihdr);
        clean.extend_from_slice(&idat);
        clean.extend_from_slice(&iend);
        let (out, outcome) = strip_image_bytes("shot.png", &full).expect("strip");
        assert_eq!(outcome, StripOutcome::Stripped);
        assert_eq!(out, clean);
        // And the clean PNG reports no-metadata, unchanged.
        let (out, outcome) = strip_image_bytes("shot.png", &clean).expect("strip");
        assert_eq!(outcome, StripOutcome::NoMetadata);
        assert_eq!(out, clean);
    }

    #[test]
    fn malformed_png_is_refused_whole() {
        let mut bad = vec![137, 80, 78, 71, 13, 10, 26, 10];
        bad.extend_from_slice(&png_chunk(b"tEXt", b"hello"));
        bad.truncate(20); // the chunk's promised bytes are gone
        assert!(strip_image_bytes("shot.png", &bad).is_err());
        assert!(strip_image_bytes("shot.png", b"not a png at all").is_err());
    }

    #[test]
    fn other_kinds_pass_unstripped_and_say_so() {
        let bytes = b"a gif with secrets".to_vec();
        let (out, outcome) = strip_image_bytes("anim.gif", &bytes).expect("strip");
        assert_eq!(outcome, StripOutcome::NotApplicable);
        assert_eq!(out, bytes);
    }

    fn store_with_roots(pictures: &Path, files: &Path) -> LibraryStore {
        let config = CoreConfig {
            library_pictures_dir: Some(pictures.to_string_lossy().into_owned()),
            library_files_dir: Some(files.to_string_lossy().into_owned()),
            ..CoreConfig::default()
        };
        // State beside the roots, inside the test's own temp dir:
        // never the real ~/.config/macksie (tests once left 222
        // upload temps and could touch real keepings there).
        load_library_store(pictures.parent(), &config)
    }

    #[test]
    fn scan_skips_dotdirs_stversions_and_syncthing_temps() {
        let dir = tempdir().expect("tempdir");
        let pictures = dir.path().join("pics");
        let files = dir.path().join("docs");
        std::fs::create_dir_all(pictures.join("trip")).unwrap();
        std::fs::create_dir_all(pictures.join(".hidden")).unwrap();
        std::fs::create_dir_all(pictures.join(".stversions")).unwrap();
        std::fs::create_dir_all(&files).unwrap();
        std::fs::write(pictures.join("trip/a.jpg"), b"12345").unwrap();
        std::fs::write(pictures.join("b.png"), b"12").unwrap();
        std::fs::write(pictures.join(".hidden/secret.jpg"), b"x").unwrap();
        std::fs::write(pictures.join(".stversions/old.jpg"), b"x").unwrap();
        std::fs::write(pictures.join(".syncthing.a.jpg.tmp"), b"x").unwrap();
        std::fs::write(files.join("note.txt"), b"hello").unwrap();
        let store = store_with_roots(&pictures, &files);
        let summary = store.summary_json();
        assert_eq!(summary["pictures"]["lit"], true);
        assert_eq!(summary["pictures"]["count"], 2);
        assert_eq!(summary["pictures"]["bytes"], 7);
        assert_eq!(summary["files"]["count"], 1);
        let (photos, total) = store.photos(0, 60, "", None);
        assert_eq!(total, 2);
        assert!(
            photos
                .iter()
                .any(|p| p["path"] == "trip/a.jpg" && p["kind"] == "image")
        );
    }

    fn store_with_music(music: &Path) -> LibraryStore {
        let config = CoreConfig {
            library_music_dir: Some(music.to_string_lossy().into_owned()),
            ..CoreConfig::default()
        };
        load_library_store(music.parent(), &config)
    }

    #[test]
    fn wma_is_audio_and_served_as_wma() {
        assert_eq!(kind_for("track.wma"), "audio");
        assert_eq!(kind_for("TRACK.WMA"), "audio");
        assert_eq!(content_type_for("track.wma"), "audio/x-ms-wma");
    }

    #[test]
    fn music_shelf_stands_in_the_summary_and_lists() {
        let dir = tempdir().expect("tempdir");
        let music = dir.path().join("music");
        std::fs::create_dir_all(music.join("artist")).unwrap();
        std::fs::write(music.join("artist/song.wma"), b"wma-bytes").unwrap();
        std::fs::write(music.join("plain.mp3"), b"mp3").unwrap();
        let store = store_with_music(&music);
        // The summary carries the third shelf beside the two
        // the older faces read; they stand honestly unlit here.
        let summary = store.summary_json();
        assert_eq!(summary["music"]["lit"], true);
        assert_eq!(summary["music"]["count"], 2);
        assert_eq!(summary["pictures"], json!({ "lit": false }));
        assert_eq!(summary["files"], json!({ "lit": false }));
        // The folder walk speaks the files shelf's shape, and
        // the wma stands as kind audio.
        let (items, total) = store.shelf_listing(Shelf::Music, "artist").unwrap();
        assert_eq!(total, 1);
        assert_eq!(items[0]["path"], "artist/song.wma");
        assert_eq!(items[0]["kind"], "audio");
        assert!(store.resolve_bytes(Shelf::Music, "artist/song.wma").is_ok());
    }

    #[test]
    fn disk_arrivals_appear_on_the_sweeps_step() {
        let dir = tempdir().expect("tempdir");
        let music = dir.path().join("music");
        std::fs::create_dir_all(&music).unwrap();
        std::fs::write(music.join("first.mp3"), b"one").unwrap();
        let store = store_with_music(&music);
        assert_eq!(store.summary_json()["music"]["count"], 1);
        // Nothing moved: the sweep's step changes nothing.
        assert!(!store.rescan_if_changed());
        // A file lands on disk alone — the sync's way of
        // arriving — and the next step picks it up.
        std::fs::write(music.join("delivered.wma"), b"two-two").unwrap();
        assert!(store.rescan_if_changed());
        assert_eq!(store.summary_json()["music"]["count"], 2);
        // And a departure is seen the same way.
        std::fs::remove_file(music.join("first.mp3")).unwrap();
        assert!(store.rescan_if_changed());
        assert_eq!(store.summary_json()["music"]["count"], 1);
        assert!(!store.rescan_if_changed());
    }

    #[test]
    fn unlit_shelves_speak_plainly() {
        let config = CoreConfig::default();
        let dir = tempdir().expect("tempdir");
        let store = load_library_store(Some(dir.path()), &config);
        let summary = store.summary_json();
        assert_eq!(summary["pictures"], json!({ "lit": false }));
        assert_eq!(summary["files"], json!({ "lit": false }));
        assert_eq!(summary["music"], json!({ "lit": false }));
        assert_eq!(
            store.resolve_bytes(Shelf::Pictures, "a.jpg").unwrap_err(),
            UNLIT_WORDS
        );
        assert_eq!(store.files_listing("").unwrap_err(), UNLIT_WORDS);
    }

    #[test]
    fn bytes_path_must_stay_inside_the_root() {
        let dir = tempdir().expect("tempdir");
        let pictures = dir.path().join("pics");
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::write(pictures.join("a.jpg"), b"data").unwrap();
        std::fs::write(dir.path().join("outside.txt"), b"secret").unwrap();
        let store = store_with_roots(&pictures, &dir.path().join("docs"));
        assert!(store.resolve_bytes(Shelf::Pictures, "a.jpg").is_ok());
        assert!(
            store
                .resolve_bytes(Shelf::Pictures, "../outside.txt")
                .is_err()
        );
        assert!(store.resolve_bytes(Shelf::Pictures, "/etc/passwd").is_err());
        assert!(store.resolve_bytes(Shelf::Pictures, "missing.jpg").is_err());
        assert!(
            store
                .resolve_bytes(Shelf::Pictures, "..\\outside.txt")
                .is_err()
        );
    }

    #[test]
    fn collision_naming_never_overwrites() {
        let dir = tempdir().expect("tempdir");
        let pictures = dir.path().join("pics");
        let files = dir.path().join("docs");
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::create_dir_all(&files).unwrap();
        let store = store_with_roots(&pictures, &files);
        let upload = |store: &LibraryStore, bytes: &[u8]| {
            let temp = store.new_upload_temp();
            std::fs::write(&temp, bytes).unwrap();
            store.finish_upload(Shelf::Files, "note.txt", None, &temp, 1_700_000_000)
        };
        let (first, _, _) = upload(&store, b"one").expect("first");
        let (second, _, _) = upload(&store, b"two").expect("second");
        let (third, _, _) = upload(&store, b"three").expect("third");
        // 2023-11 is the yyyy-mm of 1_700_000_000.
        assert_eq!(first, "Inbox/2023-11/note.txt");
        assert_eq!(second, "Inbox/2023-11/note (2).txt");
        assert_eq!(third, "Inbox/2023-11/note (3).txt");
        assert_eq!(
            crate::state_seal::read(files.join("Inbox/2023-11/note.txt")).unwrap(),
            b"one"
        );
        assert_eq!(
            crate::state_seal::read(files.join("Inbox/2023-11/note (2).txt")).unwrap(),
            b"two"
        );
    }

    #[test]
    fn upload_strips_at_the_door_and_names_a_folder() {
        let dir = tempdir().expect("tempdir");
        let pictures = dir.path().join("pics");
        let files = dir.path().join("docs");
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::create_dir_all(&files).unwrap();
        let store = store_with_roots(&pictures, &files);
        let (full, clean) = jpeg_with_metadata();
        let temp = store.new_upload_temp();
        std::fs::write(&temp, &full).unwrap();
        let (path, size, stripped) = store
            .finish_upload(Shelf::Pictures, "gate.jpg", None, &temp, 1_700_000_000)
            .expect("upload");
        assert_eq!(stripped, "yes");
        assert_eq!(path, "Inbox/2023-11/gate.jpg");
        assert_eq!(size as usize, clean.len());
        assert_eq!(
            crate::state_seal::read(pictures.join(&path)).unwrap(),
            clean
        );
        // A named folder inside the root is honoured (the
        // recordings lift's road), and a folder that steps
        // outside is refused.
        let temp = store.new_upload_temp();
        // Two 188-byte TS packets, each opening with the sync
        // byte — the shape the run #9 header sniff asks of a
        // `.ts` claim.
        let ts: Vec<u8> = (0..376)
            .map(|i| if i % 188 == 0 { 0x47 } else { 0x11 })
            .collect();
        std::fs::write(&temp, &ts).unwrap();
        let (path, _, stripped) = store
            .finish_upload(
                Shelf::Files,
                "show.ts",
                Some("Recordings"),
                &temp,
                1_700_000_000,
            )
            .expect("lift");
        assert_eq!(path, "Recordings/show.ts");
        assert_eq!(stripped, "not-applicable");
        let temp = store.new_upload_temp();
        std::fs::write(&temp, b"x").unwrap();
        assert!(
            store
                .finish_upload(Shelf::Files, "x.txt", Some("../elsewhere"), &temp, 0)
                .is_err()
        );
        let _ = std::fs::remove_file(&temp);
    }

    #[test]
    fn upload_sniffing_refuses_renamed_and_truncated_files() {
        // Run #9, lane E: finish_upload sniffs the header
        // against the name's claim before anything lands.
        let dir = tempdir().expect("tempdir");
        let pictures = dir.path().join("pics");
        let files = dir.path().join("docs");
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::create_dir_all(&files).unwrap();
        let store = store_with_roots(&pictures, &files);
        let attempt = |store: &LibraryStore, shelf: Shelf, name: &str, bytes: &[u8]| {
            let temp = store.new_upload_temp();
            std::fs::write(&temp, bytes).unwrap();
            store.finish_upload(shelf, name, None, &temp, 1_700_000_000)
        };
        // An executable renamed to a picture, on either shelf.
        let mut exe = b"MZ".to_vec();
        exe.extend_from_slice(&[0x90; 32]);
        assert!(attempt(&store, Shelf::Pictures, "evil.jpg", &exe).is_err());
        assert!(attempt(&store, Shelf::Files, "evil.png", &exe).is_err());
        // A script claiming to be a song.
        assert!(attempt(&store, Shelf::Files, "song.mp3", b"#!/bin/sh\necho hi\n").is_err());
        // Refusals take their temp files with them.
        let stray: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("library-upload-")
            })
            .collect();
        assert!(
            stray.is_empty(),
            "refused uploads left {} temp files",
            stray.len()
        );
        // A truncated header is refused, not crashed on.
        assert!(attempt(&store, Shelf::Files, "half.jpg", &[0xFF, 0xD8]).is_err());
        assert!(attempt(&store, Shelf::Files, "half.png", &[137, 80, 78]).is_err());
        // An .ogv that is not Ogg is refused; a real one lands.
        assert!(attempt(&store, Shelf::Files, "clip.ogv", b"definitely not ogg").is_err());
        let (path, _, _) = attempt(&store, Shelf::Files, "clip.ogv", b"OggS\x00\x02theora")
            .expect("real ogg lands");
        assert!(path.ends_with("clip.ogv"));
        // Honest files of other kinds still land.
        let mp3 = b"ID3\x04\x00\x00\x00\x00\x00\x00\x00track";
        assert!(attempt(&store, Shelf::Files, "track.mp3", mp3).is_ok());
        assert!(attempt(&store, Shelf::Files, "notes.txt", b"words").is_ok());
        // And nothing from the refusals stands on any shelf.
        assert_eq!(store.entries(Shelf::Files).len(), 3);
        assert!(store.entries(Shelf::Pictures).is_empty());
    }

    #[test]
    fn sniff_full_check_uses_the_strip_parsers() {
        // The Vault-grade check: structural, not just magic.
        let (full, _clean) = jpeg_with_metadata();
        assert!(verify_upload_bytes("a.jpg", Some("image/jpeg"), &full).is_ok());
        // Magic alone would pass this; the JPEG walk refuses it
        // (a segment promising bytes the file does not hold).
        let bad = [0xFF, 0xD8, 0xFF, 0xE1, 0x00, 0x28, b'E', b'x'];
        assert!(verify_upload_bytes("a.jpg", Some("image/jpeg"), &bad).is_err());
        // Name and type naming different kinds refuses.
        assert!(verify_upload_bytes("a.png", Some("image/jpeg"), &full).is_err());
        // No provable claim: an octet-stream .bin passes as-is.
        assert!(verify_upload_bytes("a.bin", Some("application/octet-stream"), b"MZ\x90").is_ok());
    }

    #[test]
    fn ogv_that_is_not_ogg_is_refused_by_the_video_strip_door() {
        // The strip behaviour for real Ogg is unchanged (see
        // ogg_video_is_the_documented_gap); a non-Ogg body under
        // an Ogg name now refuses instead of passing.
        assert!(strip_video_bytes("clip.ogv", b"not ogg at all").is_err());
        assert!(strip_video_bytes("clip.ogg", b"RIFF\x00\x00\x00\x00WAVE").is_err());
    }

    #[test]
    fn concurrent_finish_upload_never_overwrites() {
        // Regression (run #5 lane D): finish_upload chose a
        // collision-free name by an exists() check and then
        // renamed onto it with no lock, so uploads finishing
        // together could claim the same name and the later
        // rename silently overwrote the earlier file — the
        // store-level race behind the one-off
        // sync_matrix_concurrent_uploads failure under
        // full-suite load. Barrier-released threads make the
        // overlap deterministic: before the landing lock this
        // test failed every round. Every racer must land whole
        // under its own distinct path, every round.
        for _round in 0..60 {
            let dir = tempdir().expect("tempdir");
            let pictures = dir.path().join("pics");
            let files = dir.path().join("docs");
            std::fs::create_dir_all(&pictures).unwrap();
            std::fs::create_dir_all(&files).unwrap();
            let store = std::sync::Arc::new(store_with_roots(&pictures, &files));
            let n = 8u64;
            let barrier = std::sync::Arc::new(std::sync::Barrier::new(n as usize));
            let mut handles = Vec::new();
            for i in 0..n {
                let store = store.clone();
                let barrier = barrier.clone();
                handles.push(std::thread::spawn(move || {
                    let bytes = vec![(i + 1) as u8; 50_000];
                    let temp = store.new_upload_temp();
                    std::fs::write(&temp, &bytes).unwrap();
                    barrier.wait();
                    let (path, _, _) = store
                        .finish_upload(
                            Shelf::Files,
                            "raced.bin",
                            Some("race"),
                            &temp,
                            1_700_000_000,
                        )
                        .expect("finish_upload");
                    (path, bytes)
                }));
            }
            let mut results = Vec::new();
            for handle in handles {
                results.push(handle.join().expect("join"));
            }
            let mut paths: Vec<String> = results.iter().map(|(path, _)| path.clone()).collect();
            paths.sort();
            paths.dedup();
            assert_eq!(
                paths.len(),
                n as usize,
                "concurrent uploads must land under distinct paths, got {paths:?}"
            );
            for (path, bytes) in &results {
                assert_eq!(
                    &crate::state_seal::read(files.join(path)).expect("landed file"),
                    bytes,
                    "a concurrent upload was overwritten or mixed at {path}"
                );
            }
        }
    }

    fn plaza_store(dir: &tempfile::TempDir, pictures: &Path) -> LibraryStore {
        let config = CoreConfig {
            library_pictures_dir: Some(pictures.to_string_lossy().into_owned()),
            backup_member_name: Some("knight".to_string()),
            ..CoreConfig::default()
        };
        load_library_store(Some(dir.path()), &config)
    }

    fn plaza_store_split(dir: &tempfile::TempDir, pictures: &Path) -> LibraryStore {
        let config = CoreConfig {
            library_pictures_dir: Some(pictures.to_string_lossy().into_owned()),
            backup_member_name: Some("maxwell".to_string()),
            plaza_member_name: Some(" Knight ".to_string()),
            ..CoreConfig::default()
        };
        load_library_store(Some(dir.path()), &config)
    }

    #[test]
    fn plaza_split_publisher_is_distinct_from_shelf_owner() {
        let dir = tempdir().expect("tempdir");
        let pictures = dir.path().join("pics");
        std::fs::create_dir_all(&pictures).unwrap();
        let (full, _) = jpeg_with_metadata();
        std::fs::write(pictures.join("trip.jpg"), &full).unwrap();
        let store = plaza_store_split(&dir, &pictures);
        // Shelf owner is the served member; sync still reads it.
        assert_eq!(store.shelf_owner(), Some("maxwell"));
        assert_eq!(store.plaza_owner(), Some("maxwell"));
        // Publisher is plaza_member_name, trimmed/lowercased.
        assert_eq!(store.plaza_publisher(), Some("knight"));
        assert!(store.is_shelf_owner("maxwell"));
        assert!(!store.is_shelf_owner("knight"));
        assert!(store.is_plaza_publisher("knight"));
        assert!(store.is_plaza_publisher("Knight"));
        assert!(!store.is_plaza_publisher("maxwell"));
        // The publisher publishes, and the mark says so.
        let entry = store
            .publish_picture("knight", "trip.jpg", 1_700_000_000)
            .expect("publisher publishes");
        assert_eq!(entry["by"], "knight");
        store.unpublish_picture("trip.jpg").expect("unpublish");
        assert!(store.plaza_wall().is_empty());
    }

    #[test]
    fn plaza_split_unset_or_blank_key_single_owner_does_both() {
        let dir = tempdir().expect("tempdir");
        let pictures = dir.path().join("pics");
        std::fs::create_dir_all(&pictures).unwrap();
        // Unset: the existing plaza_store (owner knight, no plaza key).
        let store = plaza_store(&dir, &pictures);
        assert_eq!(store.shelf_owner(), Some("knight"));
        assert_eq!(store.plaza_publisher(), Some("knight"));
        assert!(store.is_shelf_owner("knight"));
        assert!(store.is_plaza_publisher("knight"));
        // Blank: falls back to the shelf owner exactly the same.
        let config = CoreConfig {
            library_pictures_dir: Some(pictures.to_string_lossy().into_owned()),
            backup_member_name: Some("maxwell".to_string()),
            plaza_member_name: Some("  ".to_string()),
            ..CoreConfig::default()
        };
        let store = load_library_store(Some(dir.path()), &config);
        assert_eq!(store.plaza_publisher(), Some("maxwell"));
        assert!(store.is_plaza_publisher("maxwell"));
    }

    #[test]
    fn plaza_publish_strips_the_copy_and_never_touches_the_original() {
        let dir = tempdir().expect("tempdir");
        let pictures = dir.path().join("pics");
        std::fs::create_dir_all(&pictures).unwrap();
        let (full, clean) = jpeg_with_metadata();
        std::fs::write(pictures.join("trip.jpg"), &full).unwrap();
        let store = plaza_store(&dir, &pictures);
        assert_eq!(store.plaza_owner(), Some("knight"));
        let entry = store
            .publish_picture("knight", "trip.jpg", 1_700_000_000)
            .expect("publish");
        assert_eq!(entry["by"], "knight");
        assert_eq!(entry["published_at"], 1_700_000_000);
        assert_eq!(entry["size"].as_u64().expect("size"), clean.len() as u64);
        // The wall serves the stripped copy and only that copy.
        let wall = store.plaza_wall();
        assert_eq!(wall.len(), 1);
        let id = entry["id"].as_str().expect("id").to_string();
        let (copy, name) = store.plaza_copy_for(&id).expect("copy stands");
        assert_eq!(name, "trip.jpg");
        assert_eq!(crate::state_seal::read(&copy).unwrap(), clean);
        assert!(store.plaza_copy_for("no-such-id").is_none());
        // The original in the root is byte-identical.
        assert_eq!(
            crate::state_seal::read(pictures.join("trip.jpg")).unwrap(),
            full
        );
        // Publishing again answers with the standing mark.
        let again = store
            .publish_picture("knight", "trip.jpg", 1_700_000_100)
            .expect("republish");
        assert_eq!(again["id"], entry["id"]);
        assert_eq!(store.plaza_wall().len(), 1);
    }

    #[test]
    fn plaza_refuses_kinds_the_strip_cannot_cover() {
        let dir = tempdir().expect("tempdir");
        let pictures = dir.path().join("pics");
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::write(pictures.join("phone.heic"), b"heic-bytes").unwrap();
        std::fs::write(pictures.join("anim.gif"), b"GIF89a").unwrap();
        std::fs::write(pictures.join("clip.webp"), b"RIFFwebp").unwrap();
        std::fs::write(pictures.join("broken.jpg"), b"not a jpeg").unwrap();
        let store = plaza_store(&dir, &pictures);
        for path in ["phone.heic", "anim.gif", "clip.webp"] {
            assert_eq!(
                store.publish_picture("knight", path, 1).unwrap_err(),
                PLAZA_UNSTRIPPABLE_WORDS,
                "{path}"
            );
        }
        // A malformed JPEG refuses whole, in the strip's words.
        assert!(store.publish_picture("knight", "broken.jpg", 1).is_err());
        assert!(store.plaza_wall().is_empty());
    }

    #[test]
    fn plaza_unpublish_takes_the_mark_and_the_copy_down() {
        let dir = tempdir().expect("tempdir");
        let pictures = dir.path().join("pics");
        std::fs::create_dir_all(&pictures).unwrap();
        let (full, _) = jpeg_with_metadata();
        std::fs::write(pictures.join("trip.jpg"), &full).unwrap();
        let store = plaza_store(&dir, &pictures);
        let entry = store
            .publish_picture("knight", "trip.jpg", 1_700_000_000)
            .expect("publish");
        let id = entry["id"].as_str().expect("id").to_string();
        let (copy, _) = store.plaza_copy_for(&id).expect("copy stands");
        assert!(copy.is_file());
        store.unpublish_picture("trip.jpg").expect("unpublish");
        assert!(store.plaza_wall().is_empty());
        assert!(store.plaza_copy_for(&id).is_none());
        assert!(!copy.exists(), "the stripped copy is deleted");
        // The original still stands, byte-identical.
        assert_eq!(
            crate::state_seal::read(pictures.join("trip.jpg")).unwrap(),
            full
        );
        assert_eq!(
            store.unpublish_picture("trip.jpg").unwrap_err(),
            PLAZA_NOT_PUBLISHED_WORDS
        );
    }

    // ----- §1b: the video strip's fixtures and proofs -----

    fn mp4_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut b = Vec::with_capacity(payload.len() + 8);
        b.extend_from_slice(&((payload.len() + 8) as u32).to_be_bytes());
        b.extend_from_slice(kind);
        b.extend_from_slice(payload);
        b
    }

    /// A whole small MP4, built box by box: ftyp, a moov (mvhd,
    /// one trak with tkhd/mdhd, an stbl whose stco names the
    /// mdat payload), then the mdat itself. With `diary` set,
    /// the header times stand at a distinctive capture moment
    /// and udta/meta boxes carry the camera's name and a
    /// location fix; without it, the file is already clean.
    fn mp4_fixture(diary: bool) -> Vec<u8> {
        let media: &[u8] = b"MEDIAPAYLOAD-0123456789";
        let times: u32 = if diary { 0xE20B_073F } else { 0 };
        let mut mvhd = vec![0u8; 100];
        mvhd[4..8].copy_from_slice(&times.to_be_bytes());
        mvhd[8..12].copy_from_slice(&times.to_be_bytes());
        mvhd[12..16].copy_from_slice(&1000u32.to_be_bytes());
        mvhd[16..20].copy_from_slice(&5000u32.to_be_bytes());
        let mut tkhd = vec![0u8; 84];
        tkhd[4..8].copy_from_slice(&times.to_be_bytes());
        tkhd[8..12].copy_from_slice(&times.to_be_bytes());
        let mut mdhd = vec![0u8; 24];
        mdhd[4..8].copy_from_slice(&times.to_be_bytes());
        mdhd[8..12].copy_from_slice(&times.to_be_bytes());
        mdhd[12..16].copy_from_slice(&30000u32.to_be_bytes());
        let mut stsd = Vec::new();
        stsd.extend_from_slice(&[0u8; 4]);
        stsd.extend_from_slice(&0u32.to_be_bytes());
        let stts = stsd.clone();
        let stsc = stsd.clone();
        let mut stsz = Vec::new();
        stsz.extend_from_slice(&[0u8; 4]);
        stsz.extend_from_slice(&0u32.to_be_bytes());
        stsz.extend_from_slice(&1u32.to_be_bytes());
        stsz.extend_from_slice(&(media.len() as u32).to_be_bytes());
        let mut stco = Vec::new();
        stco.extend_from_slice(&[0u8; 4]);
        stco.extend_from_slice(&1u32.to_be_bytes());
        stco.extend_from_slice(&0u32.to_be_bytes()); // patched below
        let build = |stco_entry: u32| -> Vec<u8> {
            let mut stco = stco.clone();
            stco[8..12].copy_from_slice(&stco_entry.to_be_bytes());
            let stbl = [
                mp4_box(b"stsd", &stsd),
                mp4_box(b"stts", &stts),
                mp4_box(b"stsc", &stsc),
                mp4_box(b"stsz", &stsz),
                mp4_box(b"stco", &stco),
            ]
            .concat();
            let minf = mp4_box(b"minf", &mp4_box(b"stbl", &stbl));
            let mdia = mp4_box(b"mdia", &[mp4_box(b"mdhd", &mdhd), minf].concat());
            let trak = mp4_box(b"trak", &[mp4_box(b"tkhd", &tkhd), mdia].concat());
            let mut moov_parts = vec![mp4_box(b"mvhd", &mvhd), trak];
            if diary {
                let udta = mp4_box(
                    b"udta",
                    &[
                        mp4_box(b"\xa9too", b"SecretCam 3000"),
                        mp4_box(b"\xa9xyz", b"+51.5007-0.1246/"),
                        mp4_box(b"loci", b"the pier"),
                    ]
                    .concat(),
                );
                let mut meta_payload = vec![0u8; 4];
                meta_payload.extend_from_slice(&mp4_box(
                    b"ilst",
                    &mp4_box(b"\xa9day", b"2024-03-04T05:06:07Z"),
                ));
                moov_parts.push(udta);
                moov_parts.push(mp4_box(b"meta", &meta_payload));
            }
            let moov = mp4_box(b"moov", &moov_parts.concat());
            let ftyp = mp4_box(b"ftyp", b"isom\x00\x00\x02\x00isomiso2");
            let mdat = mp4_box(b"mdat", media);
            [ftyp, moov, mdat].concat()
        };
        // stco must name the mdat payload's true offset; the box
        // sizes do not depend on the entry's value, so a second
        // pass with the measured offset is exact.
        let draft = build(0);
        let mdat_at = draft.windows(4).position(|w| w == b"mdat").expect("mdat") - 4;
        build((mdat_at + 8) as u32)
    }

    #[test]
    fn mp4_strip_empties_the_diary_and_keeps_the_film() {
        let full = mp4_fixture(true);
        let (out, outcome) = strip_video_bytes("clip.mp4", &full).expect("strip");
        assert_eq!(outcome, StripOutcome::Stripped);
        // In place: the file keeps its exact length.
        assert_eq!(out.len(), full.len());
        // The diary strings are gone from every corner.
        for needle in [&b"SecretCam"[..], b"+51.5007", b"2024-03-04", b"the pier"] {
            assert!(
                !out.windows(needle.len()).any(|w| w == needle),
                "diary string survived: {}",
                String::from_utf8_lossy(needle)
            );
        }
        // The header times stand zeroed (mvhd, tkhd, mdhd alike).
        for kind in [&b"mvhd"[..], b"tkhd", b"mdhd"] {
            let at = out.windows(4).position(|w| w == kind).expect("header box") + 4;
            assert_eq!(&out[at + 4..at + 12], &[0u8; 8], "times zeroed in {kind:?}");
        }
        // udta and meta stand as free boxes with zeroed payloads.
        let top = mp4_boxes(&out, 0, out.len()).expect("top boxes");
        let moov = top.iter().find(|b| &b.kind == b"moov").expect("moov");
        let children = mp4_boxes(&out, moov.payload, moov.end).expect("moov boxes");
        let freed: Vec<&Mp4Box> = children.iter().filter(|b| &b.kind == b"free").collect();
        assert_eq!(freed.len(), 2, "udta and meta both freed");
        for b in freed {
            assert!(
                out[b.payload..b.end].iter().all(|&x| x == 0),
                "free payload zeroed"
            );
        }
        // The film itself: stco still names the payload, and the
        // payload bytes are the very bytes that arrived.
        let stco_at = out.windows(4).position(|w| w == b"stco").expect("stco") + 4;
        let count = u32::from_be_bytes(out[stco_at + 4..stco_at + 8].try_into().unwrap());
        assert_eq!(count, 1);
        let offset =
            u32::from_be_bytes(out[stco_at + 8..stco_at + 12].try_into().unwrap()) as usize;
        let media: &[u8] = b"MEDIAPAYLOAD-0123456789";
        assert_eq!(&out[offset..offset + media.len()], media);
        // And the whole file still walks as whole boxes.
        assert!(mp4_boxes(&out, 0, out.len()).is_ok());
    }

    #[test]
    fn mp4_without_a_diary_passes_byte_identical() {
        let clean = mp4_fixture(false);
        let (out, outcome) = strip_video_bytes("clip.mp4", &clean).expect("strip");
        assert_eq!(outcome, StripOutcome::NoMetadata);
        assert_eq!(out, clean);
    }

    #[test]
    fn mp4_malformed_is_refused_whole() {
        let full = mp4_fixture(true);
        assert!(strip_video_bytes("clip.mp4", &full[..full.len() - 3]).is_err());
        assert!(strip_video_bytes("clip.mp4", b"not a video at all, honestly").is_err());
        assert!(strip_video_bytes("clip.mp4", &[]).is_err());
        // A WebM wearing an .mp4 name is refused, not passed.
        let webm = webm_fixture(true);
        assert!(strip_video_bytes("clip.mp4", &webm).is_err());
    }

    fn ebml_id_bytes(id: u32) -> Vec<u8> {
        let len = if id <= 0xFF {
            1
        } else if id <= 0xFFFF {
            2
        } else if id <= 0xFF_FFFF {
            3
        } else {
            4
        };
        id.to_be_bytes()[4 - len..].to_vec()
    }

    fn ebml_size_bytes(value: u64) -> Vec<u8> {
        for w in 1..=8usize {
            if value <= (1u64 << (7 * w)) - 2 {
                let v = value | (1u64 << (7 * w));
                return v.to_be_bytes()[8 - w..].to_vec();
            }
        }
        panic!("size too large");
    }

    fn ebml_elem(id: u32, payload: &[u8]) -> Vec<u8> {
        let mut e = ebml_id_bytes(id);
        e.extend_from_slice(&ebml_size_bytes(payload.len() as u64));
        e.extend_from_slice(payload);
        e
    }

    fn ebml_uint(id: u32, value: u64, width: usize) -> Vec<u8> {
        ebml_elem(id, &value.to_be_bytes()[8 - width..])
    }

    fn ebml_str(id: u32, text: &str) -> Vec<u8> {
        ebml_elem(id, text.as_bytes())
    }

    /// A whole small WebM, element by element: an EBML header,
    /// then a Segment holding Info, Tracks, (the diary: Info
    /// strings, a DateUTC, and a Tags element) and one Cluster
    /// whose SimpleBlock carries a distinctive frame payload.
    fn webm_fixture(diary: bool) -> Vec<u8> {
        let header = ebml_elem(
            0x1A45_DFA3,
            &[
                ebml_uint(0x4286, 1, 1),
                ebml_uint(0x42F7, 1, 1),
                ebml_uint(0x42F2, 4, 1),
                ebml_uint(0x42F3, 8, 1),
                ebml_str(0x4282, "webm"),
                ebml_uint(0x4287, 2, 1),
                ebml_uint(0x4285, 2, 1),
            ]
            .concat(),
        );
        let mut info_parts = vec![ebml_uint(0x2A_D7_B1, 1_000_000, 3)];
        if diary {
            info_parts.push(ebml_str(0x4D80, "SecretMux 9"));
            info_parts.push(ebml_str(0x5741, "SecretCam 3000"));
            info_parts.push(ebml_elem(0x4461, &731_000_000_000_000_000i64.to_be_bytes()));
        }
        // The Duration stands either way — the strip must keep it.
        info_parts.push(ebml_elem(0x4489, &2000f64.to_be_bytes()));
        let info = ebml_elem(0x1549_A966, &info_parts.concat());
        let video = ebml_elem(
            0xE0,
            &[ebml_uint(0xB0, 320, 2), ebml_uint(0xBA, 240, 2)].concat(),
        );
        let track = ebml_elem(
            0xAE,
            &[
                ebml_uint(0xD7, 1, 1),
                ebml_uint(0x73C5, 7, 1),
                ebml_uint(0x83, 1, 1),
                ebml_str(0x86, "V_VP9"),
                video,
            ]
            .concat(),
        );
        let tracks = ebml_elem(0x1654_AE6B, &track);
        let mut segment_parts = vec![info, tracks];
        if diary {
            let simple = |name: &str, value: &str| {
                ebml_elem(
                    0x67C8,
                    &[ebml_str(0x45A3, name), ebml_str(0x4487, value)].concat(),
                )
            };
            let tag = ebml_elem(
                0x7373,
                &[
                    ebml_elem(0x63C0, &[]),
                    simple("LOCATION", "+51.5007-0.1246/"),
                    simple("ENCODER", "SecretCam 3000"),
                    simple("CREATION_TIME", "2024-03-04T05:06:07Z"),
                ]
                .concat(),
            );
            segment_parts.push(ebml_elem(0x1254_C367, &tag));
        }
        let mut block = vec![0x81u8, 0x00, 0x00, 0x80];
        block.extend_from_slice(b"FRAMEDATA-xyz");
        let cluster = ebml_elem(
            0x1F43_B675,
            &[ebml_uint(0xE7, 0, 1), ebml_elem(0xA3, &block)].concat(),
        );
        segment_parts.push(cluster);
        let segment = ebml_elem(0x1853_8067, &segment_parts.concat());
        [header, segment].concat()
    }

    #[test]
    fn webm_strip_empties_the_diary_and_keeps_the_film() {
        let full = webm_fixture(true);
        let (out, outcome) = strip_video_bytes("clip.webm", &full).expect("strip");
        assert_eq!(outcome, StripOutcome::Stripped);
        assert_eq!(out.len(), full.len(), "in place: length kept");
        for needle in [
            &b"SecretCam"[..],
            b"SecretMux",
            b"+51.5007",
            b"LOCATION",
            b"2024-03-04",
        ] {
            assert!(
                !out.windows(needle.len()).any(|w| w == needle),
                "diary string survived: {}",
                String::from_utf8_lossy(needle)
            );
        }
        // The Duration and the timecode scale stand untouched,
        // and the date's bytes stand nowhere.
        assert!(
            out.windows(8).any(|w| w == 2000f64.to_be_bytes()),
            "duration kept"
        );
        assert!(
            !out.windows(8)
                .any(|w| w == 731_000_000_000_000_000i64.to_be_bytes()),
            "the DateUTC itself is gone"
        );
        assert!(
            out.windows(3).any(|w| w == [0x0F, 0x42, 0x40]),
            "timecode scale kept"
        );
        // The frame payload stands at the very offset it arrived at.
        let at = full
            .windows(9)
            .position(|w| w == b"FRAMEDATA")
            .expect("frame");
        assert_eq!(&out[at..at + 13], b"FRAMEDATA-xyz");
        // The Tags element now stands as a Void of the same span,
        // and the whole segment still walks element by element.
        let header = ebml_read_element(&out, 0, out.len()).expect("header");
        let segment = ebml_read_element(&out, header.end, out.len()).expect("segment");
        let mut pos = segment.payload;
        let mut saw_void = false;
        let mut saw_cluster = false;
        while pos < segment.end {
            let el = ebml_read_element(&out, pos, segment.end).expect("child");
            if el.id == 0xEC {
                saw_void = true;
            }
            if el.id == 0x1F43_B675 {
                saw_cluster = true;
            }
            pos = el.end;
        }
        assert!(saw_void && saw_cluster, "tags voided, cluster stands");
    }

    #[test]
    fn webm_without_a_diary_passes_byte_identical() {
        let clean = webm_fixture(false);
        let (out, outcome) = strip_video_bytes("clip.webm", &clean).expect("strip");
        assert_eq!(outcome, StripOutcome::NoMetadata);
        assert_eq!(out, clean);
    }

    #[test]
    fn webm_malformed_is_refused_whole() {
        let full = webm_fixture(true);
        assert!(strip_video_bytes("clip.webm", &full[..full.len() - 5]).is_err());
        assert!(strip_video_bytes("clip.webm", b"not a video at all, honestly").is_err());
        assert!(strip_video_bytes("clip.webm", &[]).is_err());
    }

    #[test]
    fn ogg_video_is_the_documented_gap() {
        // Ogg's comment headers ride inside the stream's own
        // packets and page checksums; there is no safe in-place
        // cut, so the bytes pass untouched and say so — and no
        // words anywhere claim Ogg is stripped.
        let ogg: &[u8] = b"OggS\x00\x02fake-theora-bytes";
        let (out, outcome) = strip_video_bytes("clip.ogv", ogg).expect("strip");
        assert_eq!(outcome, StripOutcome::NotApplicable);
        assert_eq!(out, ogg);
    }

    // ----- Run #5 lane E adversarial tests (hardening) -----

    fn xmp_uuid_box(secret: &[u8]) -> Vec<u8> {
        let mut payload = XMP_USERTYPE.to_vec();
        payload.extend_from_slice(secret);
        mp4_box(b"uuid", &payload)
    }

    #[test]
    fn mp4_uuid_xmp_inside_moov_is_freed() {
        let ftyp = mp4_box(b"ftyp", b"isom\x00\x00\x02\x00isomiso2");
        let mvhd = mp4_box(b"mvhd", &[0u8; 100]);
        let moov = mp4_box(b"moov", &[mvhd, xmp_uuid_box(b"SECRETXMP-DIARY")].concat());
        let file = [ftyp, moov].concat();
        let (out, _) = strip_video_bytes("clip.mp4", &file).expect("strip");
        assert!(
            !out.windows(9).any(|w| w == b"SECRETXMP"),
            "XMP diary inside a moov-level uuid survived the strip"
        );
    }

    #[test]
    fn mp4_uuid_xmp_inside_trak_is_freed() {
        let ftyp = mp4_box(b"ftyp", b"isom\x00\x00\x02\x00isomiso2");
        let mvhd = mp4_box(b"mvhd", &[0u8; 100]);
        let trak = mp4_box(b"trak", &xmp_uuid_box(b"SECRETXMP-DIARY"));
        let moov = mp4_box(b"moov", &[mvhd, trak].concat());
        let file = [ftyp, moov].concat();
        let (out, _) = strip_video_bytes("clip.mp4", &file).expect("strip");
        assert!(
            !out.windows(9).any(|w| w == b"SECRETXMP"),
            "XMP diary inside a trak-level uuid survived the strip"
        );
    }

    #[test]
    fn mp4_first_of_two_moov_boxes_is_stripped() {
        let ftyp = mp4_box(b"ftyp", b"isom\x00\x00\x02\x00isomiso2");
        let udta = mp4_box(b"udta", &mp4_box(b"loci", b"the secret pier"));
        let moov1 = mp4_box(b"moov", &udta);
        let mvhd = mp4_box(b"mvhd", &[0u8; 100]);
        let moov2 = mp4_box(b"moov", &mvhd);
        let file = [ftyp, moov1, moov2].concat();
        let (out, _) = strip_video_bytes("clip.mp4", &file).expect("strip");
        assert!(
            !out.windows(6).any(|w| w == b"secret"),
            "diary in the first of two moov boxes survived the strip"
        );
    }

    #[test]
    fn webm_tags_after_a_sized_cluster_are_voided() {
        // Rebuild a WebM whose Tags stand AFTER a sized Cluster:
        // the segment walk must still reach and void them.
        let header = ebml_elem(
            0x1A45_DFA3,
            &[ebml_uint(0x4286, 1, 1), ebml_str(0x4282, "webm")].concat(),
        );
        let mut block = vec![0x81u8, 0x00, 0x00, 0x80];
        block.extend_from_slice(b"FRAMEDATA-xyz");
        let cluster = ebml_elem(
            0x1F43_B675,
            &[ebml_uint(0xE7, 0, 1), ebml_elem(0xA3, &block)].concat(),
        );
        let simple = ebml_elem(
            0x67C8,
            &[
                ebml_str(0x45A3, "LOCATION"),
                ebml_str(0x4487, "+51.5007-0.1246/"),
            ]
            .concat(),
        );
        let tag = ebml_elem(0x7373, &[ebml_elem(0x63C0, &[]), simple].concat());
        let tags = ebml_elem(0x1254_C367, &tag);
        let segment = ebml_elem(0x1853_8067, &[cluster, tags].concat());
        let file = [header, segment].concat();
        let (out, _) = strip_video_bytes("clip.webm", &file).expect("strip");
        assert!(
            !out.windows(8).any(|w| w == b"+51.5007"),
            "Tags standing after a sized Cluster survived the strip"
        );
        assert!(out.windows(9).any(|w| w == b"FRAMEDATA"), "frame kept");
    }

    #[test]
    fn year_month_names_the_inbox() {
        assert_eq!(year_month(0), "1970-01");
        assert_eq!(year_month(1_700_000_000), "2023-11");
        assert_eq!(year_month(1_767_225_600), "2026-01");
    }
}
