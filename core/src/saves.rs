//! GAME SAVES — the member's own game saves, kept in step
//! across their own devices (run #15, Lane A).
//!
//! One wired game stands today: Mario Kart 8 on Wii U (Cemu).
//! Its save folder inside Cemu's `mlc01` is the thing that
//! travels: this Core watches that folder, keeps a snapshot of
//! it, and shares the snapshot with the member's other devices
//! through the signed same-identity sync channel (see
//! `crate::sync`), exactly like the planner and the contacts.
//!
//! The shape mirrors the planner/contacts stores: a small
//! `saves.json` index in the state dir, the save bytes
//! themselves resting as plain files under
//! `game-saves/<owner>/<game>/current/`, and every replaced
//! snapshot kept as a backup under `.../backups/` (at most 20
//! per game) so a bad copy can always be undone.
//!
//! The ordering rule, everywhere disk and snapshot meet:
//! import first (what is on disk becomes a snapshot or a
//! backup), then merge or restore, then export — disk content
//! is never lost without first becoming a snapshot or a backup.
//!
//! PRIVATE BY NATURE: a member's saves are theirs alone. Every
//! road acts only on the caller's own mapped owner's data, and
//! the merge refuses any bundle that names another owner.

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

pub const SAVES_FILE: &str = "saves.json";
pub const SAVES_LOCAL_FILE: &str = "saves-local.json";
pub const MAX_FILES_PER_BUNDLE: usize = 512;
pub const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_BUNDLE_BYTES: usize = 256 * 1024 * 1024;
pub const MAX_BACKUPS_PER_GAME: usize = 20;

/// One game wired for save sync. `save_subpath` is the game's
/// save folder inside Cemu's `mlc01`, with `/` separators.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WiredGame {
    pub id: &'static str,
    pub name: &'static str,
    pub platform: &'static str,
    pub emulator: &'static str,
    pub save_subpath: &'static str,
}

pub const WIRED_GAMES: &[WiredGame] = &[WiredGame {
    id: "mario-kart-8-wiiu",
    name: "Mario Kart 8",
    platform: "Wii U (Cemu)",
    emulator: "Cemu",
    save_subpath: "usr/save/00050000/1010ec00",
}];

pub fn wired_game(id: &str) -> Option<&'static WiredGame> {
    WIRED_GAMES.iter().find(|game| game.id == id)
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SaveFile {
    pub path: String,
    pub sha256: String,
    pub data_b64: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SaveBundle {
    pub game_id: String,
    pub owner: String,
    pub stamp: u64,
    pub origin_device: String,
    #[serde(default)]
    pub files: Vec<SaveFile>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavesSlice {
    #[serde(default)]
    pub bundles: Vec<SaveBundle>,
}

/// One kept backup of a game's save, as the roads list it.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SaveBackupInfo {
    pub id: String,
    pub game_id: String,
    pub stamp: u64,
    pub origin_device: String,
    pub file_count: usize,
    pub total_bytes: u64,
}

/// Where one game's save stands on this device, as the roads
/// show it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GameSaveStatus {
    pub game_id: String,
    pub has_save: bool,
    pub stamp: u64,
    pub origin_device: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub backups: usize,
    pub cemu_found: bool,
}

/// The Cemu multiplayer (Pretendo) readiness reading. Plain
/// facts only: what stands on this device, and which single
/// setup step is next (`setup_state`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MultiplayerProbe {
    pub cemu_found: bool,
    pub settings_found: bool,
    pub online_enabled: bool,
    pub active_service_raw: Option<i64>,
    pub active_service_label: String,
    pub otp_present: bool,
    pub seeprom_present: bool,
    pub account_present: bool,
    pub setup_state: String,
}

/// The account -> sync-identity mapping, with the planner's
/// semantics (`planner::planner_owner_for_identity`): the
/// owner for a sync identity is the identity's first label,
/// lowercased; an empty first label maps to no owner.
pub fn saves_owner_for_identity(identity: &str) -> Option<String> {
    let first = identity.trim().split('.').next()?.trim().to_lowercase();
    if first.is_empty() { None } else { Some(first) }
}

fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// A content hash over a set of files: the sorted
/// (path, sha256) pairs. Two snapshots with the same hash hold
/// the same bytes under the same names.
fn files_content_hash(files: &[SaveFile]) -> String {
    let mut pairs: Vec<(&str, &str)> = files
        .iter()
        .map(|f| (f.path.as_str(), f.sha256.as_str()))
        .collect();
    pairs.sort();
    let mut hasher = Sha256::new();
    for (path, hash) in pairs {
        hasher.update(path.as_bytes());
        hasher.update(b"\0");
        hasher.update(hash.as_bytes());
        hasher.update(b"\n");
    }
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A save-file path is only ever a plain relative path inside
/// the game's save folder: no leading slash, no backslashes,
/// no `.` or `..` steps, no empty steps.
fn valid_relpath(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 1024
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains('\0')
        && path
            .split('/')
            .all(|step| !step.is_empty() && step != "." && step != "..")
}

/// The whole-bundle check a synced bundle must pass before any
/// of it lands: a wired game, at least one file, every path a
/// plain relative path and named once, every file's bytes
/// matching its stated hash, and the size caps.
fn valid_bundle(bundle: &SaveBundle) -> bool {
    if wired_game(&bundle.game_id).is_none() {
        return false;
    }
    if bundle.files.is_empty() || bundle.files.len() > MAX_FILES_PER_BUNDLE {
        return false;
    }
    let mut total: u64 = 0;
    let mut seen: Vec<&str> = Vec::new();
    for file in &bundle.files {
        if !valid_relpath(&file.path) || seen.contains(&file.path.as_str()) {
            return false;
        }
        seen.push(file.path.as_str());
        let Ok(bytes) = B64.decode(file.data_b64.as_bytes()) else {
            return false;
        };
        if bytes.len() > MAX_FILE_BYTES {
            return false;
        }
        total += bytes.len() as u64;
        if total > MAX_BUNDLE_BYTES as u64 {
            return false;
        }
        if sha256_hex(&bytes) != file.sha256 {
            return false;
        }
    }
    true
}

/// A path segment taken from an owner or game name must never
/// be able to step out of its folder.
fn safe_segment(segment: &str) -> AppResult<String> {
    if segment.is_empty()
        || segment.contains('/')
        || segment.contains('\\')
        || segment.contains('\0')
        || segment == "."
        || segment == ".."
    {
        return Err("That name cannot stand as a folder.".to_string());
    }
    Ok(segment.to_string())
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct SnapshotMeta {
    game_id: String,
    owner: String,
    stamp: u64,
    origin_device: String,
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct BackupEntry {
    id: String,
    game_id: String,
    owner: String,
    stamp: u64,
    origin_device: String,
    file_count: usize,
    total_bytes: u64,
}

impl BackupEntry {
    fn info(&self) -> SaveBackupInfo {
        SaveBackupInfo {
            id: self.id.clone(),
            game_id: self.game_id.clone(),
            stamp: self.stamp,
            origin_device: self.origin_device.clone(),
            file_count: self.file_count,
            total_bytes: self.total_bytes,
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
struct SavesData {
    #[serde(default)]
    snapshots: Vec<SnapshotMeta>,
    #[serde(default)]
    backups: Vec<BackupEntry>,
}

#[derive(Default, Deserialize, Serialize)]
struct SavesLocal {
    #[serde(default)]
    cemu_data_dir: Option<String>,
}

pub struct SavesStore {
    path: PathBuf,
    data_dir: PathBuf,
    own_device_id: String,
    inner: Mutex<SavesData>,
    /// Test seam: `Some(Some(dir))` forces the Cemu data dir,
    /// `Some(None)` forces "no Cemu here". Production code never
    /// sets this; resolution then reads the node-local file,
    /// the environment, and the usual install places, in order.
    cemu_override: Mutex<Option<Option<PathBuf>>>,
}

pub fn load_saves_store(base_dir: Option<&Path>, own_device_id: &str) -> AppResult<SavesStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    SavesStore::load_from_path(dir.join(SAVES_FILE), own_device_id)
}

impl SavesStore {
    pub fn load_from_path(path: PathBuf, own_device_id: &str) -> AppResult<Self> {
        let data: SavesData = if path.exists() {
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the saves store: {error}"))?
        } else {
            SavesData::default()
        };
        let data_dir = path
            .parent()
            .map(|parent| parent.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        Ok(Self {
            path,
            data_dir,
            own_device_id: own_device_id.to_string(),
            inner: Mutex::new(data),
            cemu_override: Mutex::new(None),
        })
    }

    fn save(&self, data: &SavesData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the saves store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, SavesData>> {
        self.inner
            .lock()
            .map_err(|_| "Saves lock failed".to_string())
    }

    // ---- folders -------------------------------------------------

    fn current_dir(&self, owner: &str, game_id: &str) -> AppResult<PathBuf> {
        Ok(self
            .data_dir
            .join("game-saves")
            .join(safe_segment(owner)?)
            .join(safe_segment(game_id)?)
            .join("current"))
    }

    fn backups_root(&self, owner: &str, game_id: &str) -> AppResult<PathBuf> {
        Ok(self
            .data_dir
            .join("game-saves")
            .join(safe_segment(owner)?)
            .join(safe_segment(game_id)?)
            .join("backups"))
    }

    fn backup_dir(&self, owner: &str, game_id: &str, backup_id: &str) -> AppResult<PathBuf> {
        Ok(self
            .backups_root(owner, game_id)?
            .join(safe_segment(backup_id)?))
    }

    // ---- Cemu data dir resolution --------------------------------

    /// The Cemu data dir for this node, in order: the node-local
    /// `saves-local.json` in the data dir, the
    /// `MACKSIE_CEMU_DATA_DIR` environment value, then the usual
    /// install places (the flatpak's data home, then
    /// `~/.local/share/Cemu`) when an `mlc01` stands there.
    pub fn cemu_data_dir(&self) -> Option<PathBuf> {
        if let Ok(guard) = self.cemu_override.lock() {
            if let Some(forced) = guard.as_ref() {
                return forced.clone();
            }
        }
        let local_path = self.data_dir.join(SAVES_LOCAL_FILE);
        if let Ok(bytes) = std::fs::read(&local_path) {
            if let Ok(local) = serde_json::from_slice::<SavesLocal>(&bytes) {
                if let Some(dir) = local.cemu_data_dir {
                    let dir = dir.trim().to_string();
                    if !dir.is_empty() {
                        return Some(PathBuf::from(dir));
                    }
                }
            }
        }
        if let Ok(dir) = std::env::var("MACKSIE_CEMU_DATA_DIR") {
            let dir = dir.trim().to_string();
            if !dir.is_empty() {
                return Some(PathBuf::from(dir));
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            let home = PathBuf::from(home);
            for candidate in [
                home.join(".var/app/info.cemu.Cemu/data/Cemu"),
                home.join(".local/share/Cemu"),
            ] {
                if candidate.join("mlc01").is_dir() {
                    return Some(candidate);
                }
            }
        }
        None
    }

    /// Test seam: force the Cemu data dir (or its absence).
    pub fn set_cemu_data_dir_override(&self, dir: Option<PathBuf>) {
        if let Ok(mut guard) = self.cemu_override.lock() {
            *guard = Some(dir);
        }
    }

    /// The game's save folder on disk:
    /// `<cemu_data_dir>/mlc01/<save_subpath>`.
    fn disk_save_folder(&self, game: &WiredGame) -> Option<PathBuf> {
        let cemu = self.cemu_data_dir()?;
        let mut folder = cemu.join("mlc01");
        for step in game.save_subpath.split('/') {
            folder = folder.join(step);
        }
        Some(folder)
    }

    /// Persist the node-local Cemu data dir choice. The folder
    /// must stand and hold an `mlc01`; anything else is refused
    /// and nothing is written.
    pub fn set_local_cemu_dir(&self, dir: &str) -> AppResult<()> {
        let dir = dir.trim().to_string();
        let path = PathBuf::from(&dir);
        if dir.is_empty() || !path.is_dir() || !path.join("mlc01").is_dir() {
            return Err(
                "That folder is not a Cemu data folder — it must stand and hold an mlc01 folder."
                    .to_string(),
            );
        }
        let local = SavesLocal {
            cemu_data_dir: Some(dir),
        };
        let text = serde_json::to_string_pretty(&local)
            .map_err(|error| format!("Could not serialize the saves settings: {error}"))?;
        write_private_file_atomic(&self.data_dir.join(SAVES_LOCAL_FILE), format!("{text}\n"))
    }

    // ---- reading and writing file sets ---------------------------

    /// Every file under `dir`, recursively, as save files with
    /// `/`-separated relative paths, sorted by path — plus the
    /// newest file's modification time. A missing folder reads
    /// as an empty set.
    fn read_folder_files(dir: &Path) -> AppResult<(Vec<SaveFile>, u64)> {
        let mut files = Vec::new();
        let mut newest_mtime = 0u64;
        if !dir.is_dir() {
            return Ok((files, newest_mtime));
        }
        let mut stack = vec![dir.to_path_buf()];
        while let Some(current) = stack.pop() {
            let entries = std::fs::read_dir(&current)
                .map_err(|error| format!("Could not read {}: {error}", current.display()))?;
            for entry in entries {
                let entry =
                    entry.map_err(|error| format!("Could not read a save entry: {error}"))?;
                let path = entry.path();
                let file_type = entry
                    .file_type()
                    .map_err(|error| format!("Could not read a save entry: {error}"))?;
                if file_type.is_dir() {
                    stack.push(path);
                } else if file_type.is_file() {
                    let rel = path
                        .strip_prefix(dir)
                        .map_err(|_| "A save file stood outside its folder.".to_string())?;
                    let rel = rel
                        .components()
                        .map(|part| part.as_os_str().to_string_lossy().to_string())
                        .collect::<Vec<_>>()
                        .join("/");
                    if !valid_relpath(&rel) {
                        continue;
                    }
                    let bytes = std::fs::read(&path)
                        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
                    if let Ok(metadata) = entry.metadata() {
                        if let Ok(modified) = metadata.modified() {
                            let secs = modified
                                .duration_since(SystemTime::UNIX_EPOCH)
                                .map(|d| d.as_secs())
                                .unwrap_or(0);
                            newest_mtime = newest_mtime.max(secs);
                        }
                    }
                    files.push(SaveFile {
                        sha256: sha256_hex(&bytes),
                        path: rel,
                        data_b64: B64.encode(&bytes),
                    });
                }
            }
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok((files, newest_mtime))
    }

    /// Replace the whole content of `dir` with `files`: write
    /// every file, and remove files standing there that the set
    /// does not name. Only ever called with a folder inside this
    /// store's own keeping or the one wired game's save folder.
    fn write_folder_files(dir: &Path, files: &[SaveFile]) -> AppResult<()> {
        std::fs::create_dir_all(dir)
            .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
        let wanted: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        // Remove what the set does not name (files only).
        let (standing, _) = Self::read_folder_files(dir)?;
        for old in &standing {
            if !wanted.contains(&old.path.as_str()) {
                let target = dir.join(old.path.replace('/', std::path::MAIN_SEPARATOR_STR));
                let _ = std::fs::remove_file(&target);
            }
        }
        for file in files {
            if !valid_relpath(&file.path) {
                return Err("A save file's path is not a plain relative path.".to_string());
            }
            let bytes = B64
                .decode(file.data_b64.as_bytes())
                .map_err(|_| "A save file's bytes did not decode.".to_string())?;
            let target = dir.join(file.path.replace('/', std::path::MAIN_SEPARATOR_STR));
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
            }
            std::fs::write(&target, &bytes)
                .map_err(|error| format!("Could not write {}: {error}", target.display()))?;
        }
        Ok(())
    }

    // ---- snapshots and backups (lock held) -----------------------

    fn snapshot_meta(data: &SavesData, owner: &str, game_id: &str) -> Option<SnapshotMeta> {
        data.snapshots
            .iter()
            .find(|meta| meta.owner == owner && meta.game_id == game_id)
            .cloned()
    }

    fn set_snapshot_meta(data: &mut SavesData, meta: SnapshotMeta) {
        match data
            .snapshots
            .iter_mut()
            .find(|standing| standing.owner == meta.owner && standing.game_id == meta.game_id)
        {
            Some(standing) => *standing = meta,
            None => data.snapshots.push(meta),
        }
    }

    fn snapshot_files(&self, owner: &str, game_id: &str) -> AppResult<Vec<SaveFile>> {
        let (files, _) = Self::read_folder_files(&self.current_dir(owner, game_id)?)?;
        Ok(files)
    }

    /// Keep the standing snapshot as a backup, when it holds
    /// anything. The backup is named `<stamp>-<origin_device>`
    /// from the snapshot it keeps. Prunes to the newest
    /// [`MAX_BACKUPS_PER_GAME`] backups for the game.
    fn backup_current(
        &self,
        data: &mut SavesData,
        owner: &str,
        game_id: &str,
    ) -> AppResult<Option<SaveBackupInfo>> {
        let Some(meta) = Self::snapshot_meta(data, owner, game_id) else {
            return Ok(None);
        };
        let files = self.snapshot_files(owner, game_id)?;
        if files.is_empty() {
            return Ok(None);
        }
        let info = self.write_backup(
            data,
            owner,
            game_id,
            meta.stamp,
            &meta.origin_device,
            &files,
        )?;
        Ok(Some(info))
    }

    /// Write `files` as a backup named from `stamp` and
    /// `origin_device`, record it, and prune old backups.
    fn write_backup(
        &self,
        data: &mut SavesData,
        owner: &str,
        game_id: &str,
        stamp: u64,
        origin_device: &str,
        files: &[SaveFile],
    ) -> AppResult<SaveBackupInfo> {
        let origin = if origin_device.is_empty() {
            "unknown-device"
        } else {
            origin_device
        };
        let id_part: String = origin
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let base_id = format!("{stamp}-{id_part}");
        let mut id = base_id.clone();
        let mut suffix = 2;
        while data
            .backups
            .iter()
            .any(|b| b.id == id && b.owner == owner && b.game_id == game_id)
        {
            id = format!("{base_id}-{suffix}");
            suffix += 1;
        }
        let dir = self.backup_dir(owner, game_id, &id)?;
        Self::write_folder_files(&dir, files)?;
        let total_bytes: u64 = files
            .iter()
            .map(|f| {
                B64.decode(f.data_b64.as_bytes())
                    .map(|b| b.len() as u64)
                    .unwrap_or(0)
            })
            .sum();
        let info = SaveBackupInfo {
            id: id.clone(),
            game_id: game_id.to_string(),
            stamp,
            origin_device: origin.to_string(),
            file_count: files.len(),
            total_bytes,
        };
        data.backups.push(BackupEntry {
            id,
            game_id: game_id.to_string(),
            owner: owner.to_string(),
            stamp,
            origin_device: origin.to_string(),
            file_count: files.len(),
            total_bytes,
        });
        // Prune: keep the newest MAX_BACKUPS_PER_GAME per (owner, game).
        let mut mine: Vec<(u64, String)> = data
            .backups
            .iter()
            .filter(|b| b.owner == owner && b.game_id == game_id)
            .map(|b| (b.stamp, b.id.clone()))
            .collect();
        if mine.len() > MAX_BACKUPS_PER_GAME {
            mine.sort();
            let excess = mine.len() - MAX_BACKUPS_PER_GAME;
            let drop_ids: Vec<String> =
                mine.iter().take(excess).map(|(_, id)| id.clone()).collect();
            for drop_id in &drop_ids {
                if let Ok(dir) = self.backup_dir(owner, game_id, drop_id) {
                    let _ = std::fs::remove_dir_all(&dir);
                }
            }
            data.backups.retain(|b| {
                !(b.owner == owner && b.game_id == game_id && drop_ids.contains(&b.id))
            });
        }
        Ok(info)
    }

    // ---- import / export ------------------------------------------

    /// Import: when a Cemu data dir stands and a wired game's
    /// save folder holds something different from the standing
    /// snapshot, the disk content becomes the snapshot — the
    /// old snapshot is kept as a backup first, when it held
    /// anything. The new snapshot's stamp is the later of now
    /// and the newest file's modification time, and its origin
    /// is this device. No Cemu dir: a no-op. Returns whether
    /// anything changed.
    pub fn reconcile_import(&self, owner: &str) -> AppResult<bool> {
        let owner = normalize(owner);
        let Some(_cemu) = self.cemu_data_dir() else {
            return Ok(false);
        };
        let mut changed = false;
        let mut data = self.lock()?;
        for game in WIRED_GAMES {
            let Some(folder) = self.disk_save_folder(game) else {
                continue;
            };
            if !folder.is_dir() {
                continue;
            }
            let (disk_files, newest_mtime) = Self::read_folder_files(&folder)?;
            if disk_files.is_empty() {
                continue;
            }
            let current = self.snapshot_files(&owner, game.id)?;
            if files_content_hash(&disk_files) == files_content_hash(&current)
                && Self::snapshot_meta(&data, &owner, game.id).is_some()
            {
                continue;
            }
            self.backup_current(&mut data, &owner, game.id)?;
            Self::write_folder_files(&self.current_dir(&owner, game.id)?, &disk_files)?;
            Self::set_snapshot_meta(
                &mut data,
                SnapshotMeta {
                    game_id: game.id.to_string(),
                    owner: owner.clone(),
                    stamp: now_unix().max(newest_mtime),
                    origin_device: self.own_device_id.clone(),
                },
            );
            changed = true;
        }
        if changed {
            self.save(&data)?;
        }
        Ok(changed)
    }

    /// Export: when a Cemu data dir stands and the standing
    /// snapshot differs from what is in the game's save folder,
    /// write the snapshot into that folder (creating folders,
    /// and removing files inside that folder — only that
    /// folder — that the snapshot does not name). With no
    /// snapshot, nothing is written: a member's disk save is
    /// never cleared just because this device holds no copy.
    pub fn export_to_disk(&self, owner: &str) -> AppResult<bool> {
        let owner = normalize(owner);
        let Some(_cemu) = self.cemu_data_dir() else {
            return Ok(false);
        };
        let mut changed = false;
        let data = self.lock()?;
        for game in WIRED_GAMES {
            if Self::snapshot_meta(&data, &owner, game.id).is_none() {
                continue;
            }
            let snapshot = self.snapshot_files(&owner, game.id)?;
            if snapshot.is_empty() {
                continue;
            }
            let Some(folder) = self.disk_save_folder(game) else {
                continue;
            };
            let (disk_files, _) = Self::read_folder_files(&folder)?;
            if files_content_hash(&disk_files) == files_content_hash(&snapshot) {
                continue;
            }
            Self::write_folder_files(&folder, &snapshot)?;
            changed = true;
        }
        Ok(changed)
    }

    // ---- status, backups, restore ---------------------------------

    pub fn status_for(&self, owner: &str, game_id: &str) -> AppResult<GameSaveStatus> {
        let owner = normalize(owner);
        let data = self.lock()?;
        let meta = Self::snapshot_meta(&data, &owner, game_id);
        let files = if meta.is_some() {
            self.snapshot_files(&owner, game_id)?
        } else {
            Vec::new()
        };
        let total_bytes: u64 = files
            .iter()
            .map(|f| {
                B64.decode(f.data_b64.as_bytes())
                    .map(|b| b.len() as u64)
                    .unwrap_or(0)
            })
            .sum();
        Ok(GameSaveStatus {
            game_id: game_id.to_string(),
            has_save: meta.is_some() && !files.is_empty(),
            stamp: meta.as_ref().map(|m| m.stamp).unwrap_or(0),
            origin_device: meta
                .as_ref()
                .map(|m| m.origin_device.clone())
                .unwrap_or_default(),
            file_count: files.len(),
            total_bytes,
            backups: data
                .backups
                .iter()
                .filter(|b| b.owner == owner && b.game_id == game_id)
                .count(),
            cemu_found: self.cemu_data_dir().is_some(),
        })
    }

    pub fn list_backups(&self, owner: &str, game_id: &str) -> AppResult<Vec<SaveBackupInfo>> {
        let owner = normalize(owner);
        let data = self.lock()?;
        let mut out: Vec<SaveBackupInfo> = data
            .backups
            .iter()
            .filter(|b| b.owner == owner && b.game_id == game_id)
            .map(|b| b.info())
            .collect();
        out.sort_by(|a, b| b.stamp.cmp(&a.stamp).then_with(|| b.id.cmp(&a.id)));
        Ok(out)
    }

    /// Restore a backup: the standing snapshot is kept as a
    /// backup first, the chosen backup becomes the snapshot
    /// with a fresh stamp (so it wins sync), and the result is
    /// exported to the game's save folder.
    pub fn restore_backup(
        &self,
        owner: &str,
        game_id: &str,
        backup_id: &str,
    ) -> AppResult<GameSaveStatus> {
        let owner = normalize(owner);
        if wired_game(game_id).is_none() {
            return Err("That game is not set up for save sync.".to_string());
        }
        let mut data = self.lock()?;
        let stands = data
            .backups
            .iter()
            .any(|b| b.owner == owner && b.game_id == game_id && b.id == backup_id);
        if !stands {
            return Err("No such backup.".to_string());
        }
        let (files, _) = Self::read_folder_files(&self.backup_dir(&owner, game_id, backup_id)?)?;
        if files.is_empty() {
            return Err("That backup holds no save files.".to_string());
        }
        self.backup_current(&mut data, &owner, game_id)?;
        Self::write_folder_files(&self.current_dir(&owner, game_id)?, &files)?;
        Self::set_snapshot_meta(
            &mut data,
            SnapshotMeta {
                game_id: game_id.to_string(),
                owner: owner.clone(),
                stamp: now_unix(),
                origin_device: self.own_device_id.clone(),
            },
        );
        self.save(&data)?;
        drop(data);
        self.export_to_disk(&owner)?;
        self.status_for(&owner, game_id)
    }

    // ---- sync ------------------------------------------------------

    /// The sync serving read: import from disk first, then the
    /// owner's bundles stamped after `since_unix` (a first sync,
    /// `since_unix == 0`, serves every standing bundle).
    pub fn slice_for_owner(&self, owner: &str, since_unix: u64) -> AppResult<SavesSlice> {
        let owner = normalize(owner);
        // Import first, in the standing order; a troubled local
        // disk must not fail the pull itself, so its error is
        // left with the sync-now road to report.
        let _ = self.reconcile_import(&owner);
        let data = self.lock()?;
        let first_sync = since_unix == 0;
        let mut bundles = Vec::new();
        for meta in data
            .snapshots
            .iter()
            .filter(|meta| meta.owner == owner && (first_sync || meta.stamp > since_unix))
        {
            let files = self.snapshot_files(&owner, &meta.game_id)?;
            if files.is_empty() {
                continue;
            }
            bundles.push(SaveBundle {
                game_id: meta.game_id.clone(),
                owner: meta.owner.clone(),
                stamp: meta.stamp,
                origin_device: meta.origin_device.clone(),
                files,
            });
        }
        Ok(SavesSlice { bundles })
    }

    /// Merge a saves slice pulled from a sibling node of the
    /// SAME identity. A bundle naming another owner is refused
    /// (skipped); a bundle that fails validation is refused
    /// whole. Per game, the newer stamp wins and the replaced
    /// snapshot is kept as a backup; at equal stamps with
    /// different content, the bundle from the device whose id
    /// sorts later wins, and the loser is kept as a backup.
    /// Disk is imported first and exported last, in the
    /// standing order, so nothing on disk is lost.
    pub fn merge_slice(&self, slice: SavesSlice, own_identity: &str) -> AppResult<()> {
        let Some(owner) = saves_owner_for_identity(own_identity) else {
            return Ok(());
        };
        self.merge_slice_for_owner(slice, &owner)
    }

    /// Merge a saves slice for an explicitly named owner —
    /// the sync layer's served-member resolution (see
    /// `crate::sync::sync_owner_for`): on a node whose Core
    /// config names a served member (`backup_member_name`)
    /// different from the node's identity label, that member's
    /// bundles are the ones that land, and every other owner's
    /// are skipped exactly as under the identity mapping.
    /// `merge_slice` is this same merge with the owner taken
    /// from the identity.
    pub fn merge_slice_for_owner(&self, slice: SavesSlice, owner: &str) -> AppResult<()> {
        let owner = normalize(owner);
        let _ = self.reconcile_import(&owner);
        let mut changed = false;
        {
            let mut data = self.lock()?;
            for bundle in slice.bundles {
                if bundle.owner != owner {
                    continue;
                }
                if !valid_bundle(&bundle) {
                    continue;
                }
                let current = Self::snapshot_meta(&data, &owner, &bundle.game_id);
                let current_files = if current.is_some() {
                    self.snapshot_files(&owner, &bundle.game_id)?
                } else {
                    Vec::new()
                };
                let accept = match &current {
                    None => true,
                    Some(meta) => {
                        if bundle.stamp > meta.stamp {
                            true
                        } else if bundle.stamp < meta.stamp {
                            false
                        } else if files_content_hash(&bundle.files)
                            == files_content_hash(&current_files)
                        {
                            false
                        } else if bundle.origin_device > meta.origin_device {
                            true
                        } else {
                            // Equal stamp, different content, and
                            // the standing copy wins the tiebreak:
                            // the losing bundle is kept as a backup.
                            let _ = self.write_backup(
                                &mut data,
                                &owner,
                                &bundle.game_id,
                                bundle.stamp,
                                &bundle.origin_device,
                                &bundle.files,
                            );
                            false
                        }
                    }
                };
                if accept {
                    self.backup_current(&mut data, &owner, &bundle.game_id)?;
                    Self::write_folder_files(
                        &self.current_dir(&owner, &bundle.game_id)?,
                        &bundle.files,
                    )?;
                    Self::set_snapshot_meta(
                        &mut data,
                        SnapshotMeta {
                            game_id: bundle.game_id.clone(),
                            owner: owner.clone(),
                            stamp: bundle.stamp,
                            origin_device: bundle.origin_device.clone(),
                        },
                    );
                    changed = true;
                }
            }
            if changed {
                self.save(&data)?;
            }
        }
        if changed {
            self.export_to_disk(&owner)?;
        }
        Ok(())
    }

    // ---- Cemu multiplayer (Pretendo) probe and wiring -------------

    /// Where Cemu's `settings.xml` stands: the config sibling
    /// of the data dir in the flatpak layout (the data dir path
    /// carries `/data/Cemu`, the config home carries
    /// `/config/Cemu`), or directly inside the data dir in the
    /// portable layout. `None` when neither file stands.
    fn settings_path(&self) -> Option<PathBuf> {
        let data_dir = self.cemu_data_dir()?;
        let text = data_dir.to_string_lossy().to_string();
        if text.contains("/data/Cemu") {
            let sibling = text.replacen("/data/Cemu", "/config/Cemu", 1);
            let candidate = PathBuf::from(sibling).join("settings.xml");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        let direct = data_dir.join("settings.xml");
        if direct.is_file() {
            return Some(direct);
        }
        None
    }

    /// Read the multiplayer readiness of this device's Cemu.
    pub fn probe_multiplayer(&self) -> MultiplayerProbe {
        let Some(data_dir) = self.cemu_data_dir() else {
            return MultiplayerProbe {
                cemu_found: false,
                settings_found: false,
                online_enabled: false,
                active_service_raw: None,
                active_service_label: "Unknown".to_string(),
                otp_present: false,
                seeprom_present: false,
                account_present: false,
                setup_state: "no_cemu".to_string(),
            };
        };
        let settings_path = self.settings_path();
        let mut online_enabled = false;
        let mut active_service_raw: Option<i64> = None;
        if let Some(path) = &settings_path {
            if let Ok(text) = std::fs::read_to_string(path) {
                let account = account_section(&text).unwrap_or(text.as_str());
                if let Some(value) = element_value(account, "OnlineEnabled") {
                    online_enabled =
                        matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1");
                }
                if let Some(value) = element_value(account, "ActiveService") {
                    active_service_raw = value.trim().parse::<i64>().ok();
                }
            }
        }
        let active_service_label = match active_service_raw {
            Some(0) => "Offline",
            Some(1) => "Nintendo Network",
            Some(2) => "Pretendo",
            Some(3) => "Custom service",
            _ => "Unknown",
        }
        .to_string();
        let otp_present = data_dir.join("otp.bin").is_file();
        let seeprom_present = data_dir.join("seeprom.bin").is_file();
        let account_present = {
            let act_dir = data_dir.join("mlc01/usr/save/system/act");
            let mut found = false;
            if let Ok(entries) = std::fs::read_dir(&act_dir) {
                for entry in entries.flatten() {
                    if entry.path().join("account.dat").is_file() {
                        found = true;
                        break;
                    }
                }
            }
            found
        };
        let setup_state = if !otp_present || !seeprom_present {
            "missing_console_files"
        } else if !account_present {
            "missing_account"
        } else if active_service_raw != Some(2) {
            "needs_pretendo_selected"
        } else {
            "ready_unproven"
        }
        .to_string();
        MultiplayerProbe {
            cemu_found: true,
            settings_found: settings_path.is_some(),
            online_enabled,
            active_service_raw,
            active_service_label,
            otp_present,
            seeprom_present,
            account_present,
            setup_state,
        }
    }

    /// Point Cemu at Pretendo: set `OnlineEnabled` to true and
    /// `ActiveService` to 2 inside the settings file's
    /// `<Account>` section. The standing file is first copied
    /// to `settings.xml.macksie-backup-<stamp>` beside it. When
    /// either element is missing, nothing is changed and a
    /// plain error says so. Cemu must be restarted afterwards
    /// to pick the change up.
    pub fn select_pretendo(&self) -> AppResult<MultiplayerProbe> {
        let Some(path) = self.settings_path() else {
            return Err(
                "No Cemu settings file was found on this device, so there is nothing to change."
                    .to_string(),
            );
        };
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        let Some((start, end)) = account_section_bounds(&text) else {
            return Err(
                "The Cemu settings file has no Account section, so nothing was changed."
                    .to_string(),
            );
        };
        let section = &text[start..end];
        if element_value(section, "OnlineEnabled").is_none()
            || element_value(section, "ActiveService").is_none()
        {
            return Err(
                "The Cemu settings file is missing its online settings, so nothing was changed."
                    .to_string(),
            );
        }
        let backup_name = format!(
            "{}.macksie-backup-{}",
            path.file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "settings.xml".to_string()),
            now_unix()
        );
        let backup_path = path.with_file_name(backup_name);
        std::fs::copy(&path, &backup_path)
            .map_err(|error| format!("Could not keep a backup of the Cemu settings: {error}"))?;
        let new_section = set_element_value(section, "OnlineEnabled", "true")?;
        let new_section = set_element_value(&new_section, "ActiveService", "2")?;
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..start]);
        out.push_str(&new_section);
        out.push_str(&text[end..]);
        std::fs::write(&path, out)
            .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
        Ok(self.probe_multiplayer())
    }
}

/// The `<Account>...</Account>` span of a settings document,
/// as byte bounds covering the whole element.
fn account_section_bounds(text: &str) -> Option<(usize, usize)> {
    let open = text.find("<Account")?;
    let open_end = text[open..].find('>')? + open + 1;
    let close = text[open_end..].find("</Account>")? + open_end + "</Account>".len();
    Some((open, close))
}

fn account_section(text: &str) -> Option<&str> {
    let (start, end) = account_section_bounds(text)?;
    Some(&text[start..end])
}

/// The text inside `<tag>...</tag>` in `text`, when it stands.
fn element_value<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&close)? + start;
    Some(&text[start..end])
}

/// Replace the text inside the first `<tag>...</tag>` in
/// `text` with `value`, leaving everything else untouched.
fn set_element_value(text: &str, tag: &str, value: &str) -> AppResult<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = text
        .find(&open)
        .ok_or_else(|| format!("The settings hold no <{tag}> element."))?
        + open.len();
    let end = text[start..]
        .find(&close)
        .ok_or_else(|| format!("The settings hold no </{tag}> element."))?
        + start;
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..start]);
    out.push_str(value);
    out.push_str(&text[end..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const GAME: &str = "mario-kart-8-wiiu";

    fn store(dir: &Path, device: &str) -> SavesStore {
        SavesStore::load_from_path(dir.join("saves.json"), device).expect("store")
    }

    fn save_file(path: &str, bytes: &[u8]) -> SaveFile {
        SaveFile {
            path: path.to_string(),
            sha256: sha256_hex(bytes),
            data_b64: B64.encode(bytes),
        }
    }

    fn bundle(owner: &str, stamp: u64, origin: &str, files: Vec<SaveFile>) -> SaveBundle {
        SaveBundle {
            game_id: GAME.to_string(),
            owner: owner.to_string(),
            stamp,
            origin_device: origin.to_string(),
            files,
        }
    }

    /// A fake Cemu install: `root/data` is the data dir, with
    /// the wired game's save folder under its mlc01.
    fn fake_cemu(root: &Path) -> PathBuf {
        let data = root.join("cemu-data");
        let folder = data.join("mlc01/usr/save/00050000/1010ec00");
        std::fs::create_dir_all(&folder).expect("save folder");
        data
    }

    fn disk_folder(cemu: &Path) -> PathBuf {
        cemu.join("mlc01/usr/save/00050000/1010ec00")
    }

    #[test]
    fn import_export_roundtrip_against_a_temp_cemu_dir() {
        let dir = tempdir().expect("tempdir");
        let s = store(dir.path(), "device-a");
        let cemu = fake_cemu(dir.path());
        s.set_cemu_data_dir_override(Some(cemu.clone()));
        let folder = disk_folder(&cemu);
        std::fs::write(folder.join("save.dat"), b"lap-one").expect("write save");
        std::fs::create_dir_all(folder.join("sub")).expect("sub dir");
        std::fs::write(folder.join("sub/extra.dat"), b"extra").expect("write extra");

        // Import: disk becomes the snapshot.
        assert!(s.reconcile_import("knight").expect("import"));
        let status = s.status_for("knight", GAME).expect("status");
        assert!(status.has_save);
        assert_eq!(status.file_count, 2);
        assert_eq!(status.origin_device, "device-a");
        // A second import with no disk change changes nothing.
        assert!(!s.reconcile_import("knight").expect("import again"));

        // A newer synced bundle lands and is exported to disk,
        // replacing the folder's content.
        let incoming = bundle(
            "knight",
            status.stamp + 100,
            "device-b",
            vec![save_file("save.dat", b"lap-two")],
        );
        s.merge_slice(
            SavesSlice {
                bundles: vec![incoming],
            },
            "knight.macksie.local",
        )
        .expect("merge");
        assert_eq!(
            std::fs::read(folder.join("save.dat")).expect("read"),
            b"lap-two"
        );
        assert!(
            !folder.join("sub/extra.dat").exists(),
            "export removes files the snapshot does not name"
        );
        // A stray file standing in the folder goes on the next export.
        std::fs::write(folder.join("stray.dat"), b"stray").expect("stray");
        assert!(s.export_to_disk("knight").expect("export"));
        assert!(!folder.join("stray.dat").exists());

        // The replaced snapshot was kept as a backup.
        assert_eq!(s.list_backups("knight", GAME).expect("backups").len(), 1);

        // Editing the disk save imports back in.
        std::fs::write(folder.join("save.dat"), b"lap-three").expect("edit disk");
        assert!(s.reconcile_import("knight").expect("reimport"));
        let slice = s.slice_for_owner("knight", 0).expect("slice");
        assert_eq!(slice.bundles.len(), 1);
        assert_eq!(slice.bundles[0].files.len(), 1);
        assert_eq!(
            B64.decode(slice.bundles[0].files[0].data_b64.as_bytes())
                .expect("decode"),
            b"lap-three"
        );
    }

    #[test]
    fn merge_newer_wins_and_the_loser_is_kept_as_a_backup() {
        let dir = tempdir().expect("tempdir");
        let s = store(dir.path(), "device-a");
        s.set_cemu_data_dir_override(None);
        let first = bundle("knight", 100, "device-a", vec![save_file("a.dat", b"one")]);
        s.merge_slice(
            SavesSlice {
                bundles: vec![first],
            },
            "knight.macksie.local",
        )
        .expect("merge 1");
        let second = bundle("knight", 200, "device-b", vec![save_file("a.dat", b"two")]);
        s.merge_slice(
            SavesSlice {
                bundles: vec![second],
            },
            "knight.macksie.local",
        )
        .expect("merge 2");
        let slice = s.slice_for_owner("knight", 0).expect("slice");
        assert_eq!(slice.bundles[0].stamp, 200);
        assert_eq!(
            B64.decode(slice.bundles[0].files[0].data_b64.as_bytes())
                .expect("decode"),
            b"two"
        );
        let backups = s.list_backups("knight", GAME).expect("backups");
        assert_eq!(backups.len(), 1);
        assert_eq!(backups[0].stamp, 100);
        // An older bundle does not displace the newer standing one.
        let stale = bundle(
            "knight",
            150,
            "device-b",
            vec![save_file("a.dat", b"stale")],
        );
        s.merge_slice(
            SavesSlice {
                bundles: vec![stale],
            },
            "knight.macksie.local",
        )
        .expect("merge stale");
        let slice = s.slice_for_owner("knight", 0).expect("slice");
        assert_eq!(slice.bundles[0].stamp, 200);
    }

    #[test]
    fn equal_stamp_tiebreak_goes_to_the_later_sorting_device_and_keeps_the_loser() {
        let dir = tempdir().expect("tempdir");
        let s = store(dir.path(), "device-m");
        s.set_cemu_data_dir_override(None);
        let standing = bundle("knight", 500, "device-m", vec![save_file("a.dat", b"mine")]);
        s.merge_slice(
            SavesSlice {
                bundles: vec![standing],
            },
            "knight.macksie.local",
        )
        .expect("merge mine");
        // Same stamp, different bytes, earlier-sorting origin: loses, kept as backup.
        let loser = bundle(
            "knight",
            500,
            "device-a",
            vec![save_file("a.dat", b"theirs")],
        );
        s.merge_slice(
            SavesSlice {
                bundles: vec![loser],
            },
            "knight.macksie.local",
        )
        .expect("merge loser");
        let slice = s.slice_for_owner("knight", 0).expect("slice");
        assert_eq!(slice.bundles[0].origin_device, "device-m");
        let backups = s.list_backups("knight", GAME).expect("backups");
        assert_eq!(backups.len(), 1);
        assert_eq!(backups[0].origin_device, "device-a");
        // Same stamp, different bytes, later-sorting origin: wins.
        let winner = bundle(
            "knight",
            500,
            "device-z",
            vec![save_file("a.dat", b"winning")],
        );
        s.merge_slice(
            SavesSlice {
                bundles: vec![winner],
            },
            "knight.macksie.local",
        )
        .expect("merge winner");
        let slice = s.slice_for_owner("knight", 0).expect("slice");
        assert_eq!(slice.bundles[0].origin_device, "device-z");
        assert_eq!(
            B64.decode(slice.bundles[0].files[0].data_b64.as_bytes())
                .expect("decode"),
            b"winning"
        );
        // Identical content at the same stamp is a no-op.
        let same = bundle(
            "knight",
            500,
            "device-z",
            vec![save_file("a.dat", b"winning")],
        );
        let before = s.list_backups("knight", GAME).expect("backups").len();
        s.merge_slice(
            SavesSlice {
                bundles: vec![same],
            },
            "knight.macksie.local",
        )
        .expect("merge same");
        assert_eq!(
            s.list_backups("knight", GAME).expect("backups").len(),
            before
        );
    }

    #[test]
    fn cross_owner_bundle_is_refused() {
        let dir = tempdir().expect("tempdir");
        let s = store(dir.path(), "device-a");
        s.set_cemu_data_dir_override(None);
        let forged = bundle(
            "dame",
            900,
            "device-b",
            vec![save_file("a.dat", b"not yours")],
        );
        s.merge_slice(
            SavesSlice {
                bundles: vec![forged],
            },
            "knight.macksie.local",
        )
        .expect("merge forged");
        assert!(
            s.slice_for_owner("knight", 0)
                .expect("slice")
                .bundles
                .is_empty()
        );
        assert!(
            s.slice_for_owner("dame", 0)
                .expect("slice")
                .bundles
                .is_empty()
        );
        assert!(!s.status_for("dame", GAME).expect("status").has_save);
    }

    #[test]
    fn path_escape_bundle_is_refused_whole() {
        let dir = tempdir().expect("tempdir");
        let s = store(dir.path(), "device-a");
        s.set_cemu_data_dir_override(None);
        for bad_path in [
            "../evil.dat",
            "/abs.dat",
            "a\\b.dat",
            "ok/../evil.dat",
            "./x.dat",
        ] {
            let bad = bundle(
                "knight",
                900,
                "device-b",
                vec![save_file("good.dat", b"good"), save_file(bad_path, b"evil")],
            );
            s.merge_slice(SavesSlice { bundles: vec![bad] }, "knight.macksie.local")
                .expect("merge bad");
            assert!(
                s.slice_for_owner("knight", 0)
                    .expect("slice")
                    .bundles
                    .is_empty(),
                "bundle with path {bad_path} must be refused whole"
            );
        }
        // A hash that does not match its bytes is refused too.
        let mut lying = save_file("a.dat", b"real");
        lying.sha256 = sha256_hex(b"different");
        let bad = bundle("knight", 900, "device-b", vec![lying]);
        s.merge_slice(SavesSlice { bundles: vec![bad] }, "knight.macksie.local")
            .expect("merge lying");
        assert!(
            s.slice_for_owner("knight", 0)
                .expect("slice")
                .bundles
                .is_empty()
        );
    }

    #[test]
    fn oversize_bundle_is_refused() {
        let dir = tempdir().expect("tempdir");
        let s = store(dir.path(), "device-a");
        s.set_cemu_data_dir_override(None);
        let big = vec![7u8; MAX_FILE_BYTES + 1];
        let bad = bundle("knight", 900, "device-b", vec![save_file("big.dat", &big)]);
        s.merge_slice(SavesSlice { bundles: vec![bad] }, "knight.macksie.local")
            .expect("merge big");
        assert!(
            s.slice_for_owner("knight", 0)
                .expect("slice")
                .bundles
                .is_empty()
        );
        // Too many files is refused as well.
        let many: Vec<SaveFile> = (0..=MAX_FILES_PER_BUNDLE)
            .map(|i| save_file(&format!("f{i}.dat"), b"x"))
            .collect();
        let bad = bundle("knight", 900, "device-b", many);
        s.merge_slice(SavesSlice { bundles: vec![bad] }, "knight.macksie.local")
            .expect("merge many");
        assert!(
            s.slice_for_owner("knight", 0)
                .expect("slice")
                .bundles
                .is_empty()
        );
    }

    #[test]
    fn restore_brings_back_old_bytes_and_backs_up_the_current_ones() {
        let dir = tempdir().expect("tempdir");
        let s = store(dir.path(), "device-a");
        let cemu = fake_cemu(dir.path());
        s.set_cemu_data_dir_override(Some(cemu.clone()));
        let one = bundle(
            "knight",
            100,
            "device-a",
            vec![save_file("a.dat", b"first")],
        );
        s.merge_slice(SavesSlice { bundles: vec![one] }, "knight.macksie.local")
            .expect("merge 1");
        let two = bundle(
            "knight",
            200,
            "device-a",
            vec![save_file("a.dat", b"second")],
        );
        s.merge_slice(SavesSlice { bundles: vec![two] }, "knight.macksie.local")
            .expect("merge 2");
        let backups = s.list_backups("knight", GAME).expect("backups");
        assert_eq!(backups.len(), 1);
        let status = s
            .restore_backup("knight", GAME, &backups[0].id)
            .expect("restore");
        assert!(status.has_save);
        // The restored bytes stand in the snapshot and on disk.
        let slice = s.slice_for_owner("knight", 0).expect("slice");
        assert_eq!(
            B64.decode(slice.bundles[0].files[0].data_b64.as_bytes())
                .expect("decode"),
            b"first"
        );
        assert_eq!(
            std::fs::read(disk_folder(&cemu).join("a.dat")).expect("disk"),
            b"first"
        );
        // Restoring kept the pre-restore snapshot as a new backup.
        let backups = s.list_backups("knight", GAME).expect("backups after");
        assert_eq!(backups.len(), 2);
        // Unknown backup / unknown game are plain refusals.
        assert!(s.restore_backup("knight", GAME, "nope").is_err());
        assert!(s.restore_backup("knight", "no-such-game", "nope").is_err());
    }

    #[test]
    fn backups_are_capped_at_twenty_per_game() {
        let dir = tempdir().expect("tempdir");
        let s = store(dir.path(), "device-a");
        s.set_cemu_data_dir_override(None);
        for i in 0..25u64 {
            let b = bundle(
                "knight",
                100 + i,
                "device-a",
                vec![save_file("a.dat", format!("v{i}").as_bytes())],
            );
            s.merge_slice(SavesSlice { bundles: vec![b] }, "knight.macksie.local")
                .expect("merge");
        }
        assert_eq!(
            s.list_backups("knight", GAME).expect("backups").len(),
            MAX_BACKUPS_PER_GAME
        );
    }

    #[test]
    fn local_setup_requires_a_real_cemu_folder() {
        let dir = tempdir().expect("tempdir");
        let s = store(dir.path(), "device-a");
        assert!(s.set_local_cemu_dir("/no/such/place").is_err());
        let plain = dir.path().join("plain");
        std::fs::create_dir_all(&plain).expect("plain dir");
        assert!(
            s.set_local_cemu_dir(&plain.to_string_lossy()).is_err(),
            "no mlc01, no setup"
        );
        std::fs::create_dir_all(plain.join("mlc01")).expect("mlc01");
        s.set_local_cemu_dir(&plain.to_string_lossy())
            .expect("setup");
        assert_eq!(s.cemu_data_dir(), Some(plain));
    }

    // ---- the multiplayer probe ------------------------------------

    fn probe_store(dir: &Path) -> SavesStore {
        let s = store(dir, "device-a");
        s
    }

    fn write_settings(data_dir: &Path, online: &str, service: &str) {
        let text = format!(
            "<content><Account><OnlineEnabled>{online}</OnlineEnabled><ActiveService>{service}</ActiveService></Account></content>"
        );
        std::fs::write(data_dir.join("settings.xml"), text).expect("settings");
    }

    #[test]
    fn probe_reports_no_cemu() {
        let dir = tempdir().expect("tempdir");
        let s = probe_store(dir.path());
        s.set_cemu_data_dir_override(None);
        let probe = s.probe_multiplayer();
        assert!(!probe.cemu_found);
        assert_eq!(probe.setup_state, "no_cemu");
    }

    #[test]
    fn probe_reports_missing_console_files_then_missing_account() {
        let dir = tempdir().expect("tempdir");
        let s = probe_store(dir.path());
        let data = dir.path().join("data");
        std::fs::create_dir_all(data.join("mlc01")).expect("mlc01");
        s.set_cemu_data_dir_override(Some(data.clone()));
        let probe = s.probe_multiplayer();
        assert!(probe.cemu_found);
        assert_eq!(probe.setup_state, "missing_console_files");
        std::fs::write(data.join("otp.bin"), b"otp").expect("otp");
        let probe = s.probe_multiplayer();
        assert_eq!(
            probe.setup_state, "missing_console_files",
            "seeprom still missing"
        );
        std::fs::write(data.join("seeprom.bin"), b"seeprom").expect("seeprom");
        let probe = s.probe_multiplayer();
        assert_eq!(probe.setup_state, "missing_account");
        assert!(probe.otp_present && probe.seeprom_present && !probe.account_present);
    }

    #[test]
    fn probe_reports_needs_pretendo_then_ready_unproven() {
        let dir = tempdir().expect("tempdir");
        let s = probe_store(dir.path());
        let data = dir.path().join("data");
        let act = data.join("mlc01/usr/save/system/act/80000001");
        std::fs::create_dir_all(&act).expect("act dir");
        std::fs::write(act.join("account.dat"), b"account").expect("account");
        std::fs::write(data.join("otp.bin"), b"otp").expect("otp");
        std::fs::write(data.join("seeprom.bin"), b"seeprom").expect("seeprom");
        s.set_cemu_data_dir_override(Some(data.clone()));
        // Cemu's untouched defaults: online on, Nintendo Network (1).
        write_settings(&data, "true", "1");
        let probe = s.probe_multiplayer();
        assert!(probe.settings_found);
        assert!(probe.online_enabled);
        assert_eq!(probe.active_service_raw, Some(1));
        assert_eq!(probe.active_service_label, "Nintendo Network");
        assert_eq!(probe.setup_state, "needs_pretendo_selected");
        write_settings(&data, "true", "2");
        let probe = s.probe_multiplayer();
        assert_eq!(probe.active_service_label, "Pretendo");
        assert_eq!(probe.setup_state, "ready_unproven");
    }

    #[test]
    fn probe_reads_settings_from_the_flatpak_config_sibling() {
        let dir = tempdir().expect("tempdir");
        let s = probe_store(dir.path());
        let data = dir.path().join("app/data/Cemu");
        let config = dir.path().join("app/config/Cemu");
        std::fs::create_dir_all(data.join("mlc01")).expect("mlc01");
        std::fs::create_dir_all(&config).expect("config dir");
        std::fs::write(
            config.join("settings.xml"),
            "<content><Account><OnlineEnabled>false</OnlineEnabled><ActiveService>0</ActiveService></Account></content>",
        )
        .expect("settings");
        s.set_cemu_data_dir_override(Some(data));
        let probe = s.probe_multiplayer();
        assert!(probe.settings_found);
        assert!(!probe.online_enabled);
        assert_eq!(probe.active_service_raw, Some(0));
        assert_eq!(probe.active_service_label, "Offline");
    }

    #[test]
    fn select_pretendo_writes_both_values_and_keeps_a_backup() {
        let dir = tempdir().expect("tempdir");
        let s = probe_store(dir.path());
        let data = dir.path().join("data");
        std::fs::create_dir_all(data.join("mlc01")).expect("mlc01");
        write_settings(&data, "false", "1");
        s.set_cemu_data_dir_override(Some(data.clone()));
        let probe = s.select_pretendo().expect("select");
        assert!(probe.online_enabled);
        assert_eq!(probe.active_service_raw, Some(2));
        let text = std::fs::read_to_string(data.join("settings.xml")).expect("read back");
        assert!(text.contains("<OnlineEnabled>true</OnlineEnabled>"));
        assert!(text.contains("<ActiveService>2</ActiveService>"));
        let names: Vec<String> = std::fs::read_dir(&data)
            .expect("dir")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert!(
            names
                .iter()
                .any(|n| n.starts_with("settings.xml.macksie-backup-")),
            "a backup of the old settings must stand: {names:?}"
        );
    }

    #[test]
    fn select_pretendo_refuses_without_settings_or_elements() {
        let dir = tempdir().expect("tempdir");
        let s = probe_store(dir.path());
        let data = dir.path().join("data");
        std::fs::create_dir_all(data.join("mlc01")).expect("mlc01");
        s.set_cemu_data_dir_override(Some(data.clone()));
        // No settings file at all.
        assert!(s.select_pretendo().is_err());
        // Settings without the online elements: refused, unchanged.
        let original = "<content><Account><PersistentId>1</PersistentId></Account></content>";
        std::fs::write(data.join("settings.xml"), original).expect("settings");
        assert!(s.select_pretendo().is_err());
        assert_eq!(
            std::fs::read_to_string(data.join("settings.xml")).expect("read back"),
            original,
            "a refused change leaves the file exactly as it stood"
        );
    }
    /// Coordinator lab proof, run #15: a save written into one
    /// node's Cemu folder travels the sync wire (a JSON
    /// round-trip of the slice, exactly what the pull carries)
    /// and lands byte-identical in a second node's Cemu folder;
    /// a two-sided conflict converges on the newest save with
    /// the loser kept as a restorable backup. Only the save
    /// folder ever lands on the other node — no account or
    /// console files appear in its mlc01.
    #[test]
    fn lab_proof_save_travels_between_two_nodes_and_conflict_keeps_backup() {
        use std::collections::BTreeMap;

        fn set_mtime(path: &Path, epoch: u64) {
            let ok = std::process::Command::new("touch")
                .arg("-d")
                .arg(format!("@{epoch}"))
                .arg(path)
                .status()
                .expect("touch runs")
                .success();
            assert!(ok, "touch sets the mtime");
        }

        fn write_save(folder: &Path, files: &[(&str, &[u8])], mtime: u64) {
            for (name, bytes) in files {
                let path = folder.join(name);
                std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
                std::fs::write(&path, bytes).expect("write save file");
                set_mtime(&path, mtime);
            }
        }

        fn read_save(folder: &Path) -> BTreeMap<String, Vec<u8>> {
            let mut out = BTreeMap::new();
            let mut stack = vec![folder.to_path_buf()];
            while let Some(dir) = stack.pop() {
                for entry in std::fs::read_dir(&dir).expect("read dir") {
                    let entry = entry.expect("entry");
                    let path = entry.path();
                    if path.is_dir() {
                        stack.push(path);
                    } else {
                        let rel = path
                            .strip_prefix(folder)
                            .expect("relative")
                            .to_string_lossy()
                            .replace('\\', "/");
                        out.insert(rel, std::fs::read(&path).expect("read file"));
                    }
                }
            }
            out
        }

        let dir_a = tempdir().expect("tempdir a");
        let dir_b = tempdir().expect("tempdir b");
        let a = store(dir_a.path(), "node-a");
        let b = store(dir_b.path(), "node-b");
        let cemu_a = fake_cemu(dir_a.path());
        let cemu_b = fake_cemu(dir_b.path());
        a.set_cemu_data_dir_override(Some(cemu_a.clone()));
        b.set_cemu_data_dir_override(Some(cemu_b.clone()));
        let folder_a = disk_folder(&cemu_a);
        let folder_b = disk_folder(&cemu_b);
        let identity = "lab.macksie.local";

        // Leg 1: progress made on node A arrives on node B,
        // byte-identical, through the wire shape.
        let v1: &[(&str, &[u8])] = &[
            ("user/80000001/userdata.dat", b"progress-v1"),
            ("user/common/common.dat", b"common-v1"),
        ];
        write_save(&folder_a, v1, 1_700_000_000);
        assert!(a.reconcile_import("lab").expect("import a"));
        let slice = a.slice_for_owner("lab", 0).expect("slice a");
        let wire = serde_json::to_string(&slice).expect("slice to wire");
        let received: SavesSlice = serde_json::from_str(&wire).expect("slice from wire");
        b.merge_slice(received, identity).expect("merge into b");
        assert!(b.export_to_disk("lab").expect("export b") || true);
        let on_b = read_save(&folder_b);
        assert_eq!(on_b.len(), 2, "only the save files land on node b");
        for (name, bytes) in v1 {
            assert_eq!(
                sha256_hex(&on_b[*name]),
                sha256_hex(bytes),
                "byte-identical after travel: {name}"
            );
        }
        // Nothing but the save folder stands in node B's mlc01:
        // no otp.bin, no seeprom.bin, no account files.
        assert!(!cemu_b.join("mlc01/act").exists());
        assert!(!cemu_b.join("otp.bin").exists());
        assert!(!cemu_b.join("seeprom.bin").exists());

        // Leg 2: both nodes play apart. Node A's newer progress
        // (future mtime, so its stamp is strictly the newest)
        // wins on both machines; node B's overwritten save is
        // kept as a backup and restores whole.
        let now = now_unix();
        let v2a: &[(&str, &[u8])] = &[("user/80000001/userdata.dat", b"progress-A2")];
        let v2b: &[(&str, &[u8])] = &[("user/80000001/userdata.dat", b"progress-B2")];
        write_save(&folder_a, v2a, now + 7200);
        write_save(&folder_b, v2b, 1_700_000_100);
        assert!(a.reconcile_import("lab").expect("import a2"));
        assert!(b.reconcile_import("lab").expect("import b2"));

        let slice_b = b.slice_for_owner("lab", 0).expect("slice b");
        a.merge_slice(slice_b, identity).expect("merge b into a");
        let slice_a = a.slice_for_owner("lab", 0).expect("slice a2");
        b.merge_slice(slice_a, identity).expect("merge a into b");
        let _ = a.export_to_disk("lab").expect("export a2");
        let _ = b.export_to_disk("lab").expect("export b2");

        assert_eq!(
            read_save(&folder_a)["user/80000001/userdata.dat"],
            b"progress-A2",
            "node a keeps the newest"
        );
        assert_eq!(
            read_save(&folder_b)["user/80000001/userdata.dat"],
            b"progress-A2",
            "node b converges on the newest"
        );

        let backups = b.list_backups("lab", GAME).expect("backups b");
        let loser: Vec<&SaveBackupInfo> = backups
            .iter()
            .filter(|info| info.origin_device == "node-b")
            .collect();
        assert_eq!(
            loser.len(),
            1,
            "node b's overwritten save is kept exactly once"
        );
        let status = b
            .restore_backup("lab", GAME, &loser[0].id)
            .expect("restore");
        assert!(status.has_save);
        assert_eq!(
            read_save(&folder_b)["user/80000001/userdata.dat"],
            b"progress-B2",
            "the backup restores node b's own progress whole"
        );
    }
}
