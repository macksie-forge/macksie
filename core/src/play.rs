//! Play — the Melee Arcade's librarian (design: `MELEE-ARCADE.md`).
//!
//! The home Core serves the node's own game library to the member's
//! app, RetroDECK-style: systems are shelves, and an entry is a
//! promise — if it stands on a shelf the app can see, this node can
//! launch it. The library of record is the node's *existing*
//! RetroDECK tree (roms, ES-DE gamelists, downloaded media); nothing
//! here migrates, re-scrapes, or keeps a second database. The index
//! is a disposable cache over that tree, rebuilt on a short TTL.
//!
//! DP2 — the Core owns the launch contract. System definitions
//! (shelf shape, extensions, find rules, launch command per system)
//! are Core data now: seeded ONCE from the installed ES-DE data
//! (the bundled Linux set inside the RetroDECK flatpak, overridden
//! by the library's own `custom_systems` — every custom block
//! preserved, pcgames included) into the state dir's
//! `play/systems.json` (mode 0600), then owned and edited as
//! kingdom data (see the table roads in `routes::play`). The Play
//! API reads systems FROM THE TABLE, never from ES-DE's files,
//! after the seed. Each definition carries a `route`: `direct`
//! systems (pcgames, wiiu/Cemu, switch/Eden — everything that
//! already stands alone) launch on the host with no RetroDECK
//! sandbox entry; `retrodeck` systems (the bundled-emulator
//! families) keep speaking their ES-DE command inside the
//! RetroDECK sandbox exactly as before, until DP3 moves them.
//!
//! The shelf rule (MELEE-ARCADE §3.4): an entry is `ready` only when
//! the node verifies it — the file exists, its system's definition
//! exists, the emulator/core the launch command names is present on
//! this node, any BIOS the system needs is present, and (PC games)
//! the per-machine launcher the entry leans on exists. An entry that
//! fails a check it could pass elsewhere is `dim`, with its reason in
//! plain words. An entry ES-DE lists whose file is gone is struck:
//! it never reaches the app at all.
//!
//! Uploads are the member's own roms arriving for their own shelf
//! (MELEE-ARCADE §3): chunked and resumable into a staging area in
//! the state directory, then shelved into the same rom tree
//! RetroDECK reads — one library, two doors. A file whose shelf
//! cannot be told from its name waits in the doorstep tray instead
//! of being guessed onto the wrong shelf. Nothing here moves a file
//! off the node, and there is deliberately no route that serves a
//! rom's bytes to anyone: the owner's access to their files is their
//! node's filesystem and the backup restore, which already exist.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long a scanned index may be served before the tree is read
/// again. Shelving and tray actions invalidate immediately; the TTL
/// only covers changes made behind the Core's back (a hand copying
/// roms into the tree, RetroDECK itself moving things).
const INDEX_TTL: Duration = Duration::from_secs(30);

/// One game on a shelf, as the shelf routes speak of it.
#[derive(Clone, Debug, Serialize)]
pub struct PlayEntry {
    /// `{system}/{path under the system's rom folder}` — unique
    /// across the whole library, which is all a launch or a media
    /// read ever needs to name.
    pub id: String,
    pub system: String,
    /// The title ES-DE knows, or the file's own stem when no
    /// gamelist speaks for it.
    pub title: String,
    /// `ready` or `dim` — struck entries never appear at all.
    pub state: String,
    /// Why a dim entry cannot be played on this node, in plain
    /// words. Absent for ready entries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dim_reason: Option<String>,
    /// The node holds art for this entry (cover first, then
    /// marquee, miximage, screenshot) at the media route.
    pub has_media: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_played_unix: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub play_count: Option<u64>,
}

/// One shelf: a system and the entries this node verified for it.
#[derive(Clone, Debug)]
pub struct PlayShelf {
    pub system: String,
    pub name: String,
    pub entries: Vec<PlayEntry>,
}

/// The whole scanned library — shelves in ES-DE's own order.
#[derive(Clone, Debug)]
pub struct Library {
    pub root: PathBuf,
    pub shelves: Vec<PlayShelf>,
}

impl Library {
    pub fn shelf(&self, system: &str) -> Option<&PlayShelf> {
        self.shelves.iter().find(|shelf| shelf.system == system)
    }

    pub fn entry(&self, entry_id: &str) -> Option<&PlayEntry> {
        self.shelves
            .iter()
            .flat_map(|shelf| &shelf.entries)
            .find(|entry| entry.id == entry_id)
    }
}

/// The Play store: the resolved library root, the disposable index
/// cache, and the upload/tray staging in the state directory.
pub struct PlayStore {
    root: Option<PathBuf>,
    state_dir: Option<PathBuf>,
    cache: Mutex<Option<(Instant, Arc<Library>)>>,
}

impl PlayStore {
    pub fn load(state_dir: Option<&Path>, configured_root: Option<&str>) -> PlayStore {
        PlayStore {
            root: resolve_root(configured_root),
            state_dir: state_dir.map(Path::to_path_buf),
            cache: Mutex::new(None),
        }
    }

    /// The node's RetroDECK home, when this node has one.
    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// The library index, scanned fresh when the cache is cold or
    /// stale. `None` when this node has no library to serve.
    pub fn library(&self) -> Option<Arc<Library>> {
        let root = self.root.clone()?;
        if let Ok(cache) = self.cache.lock()
            && let Some((scanned_at, library)) = &*cache
            && scanned_at.elapsed() < INDEX_TTL
        {
            return Some(library.clone());
        }
        let table = self.load_table(&root);
        let library = Arc::new(scan_library(&root, &table));
        if let Ok(mut cache) = self.cache.lock() {
            *cache = Some((Instant::now(), library.clone()));
        }
        Some(library)
    }

    /// Forget the scanned index — the next read re-scans the tree.
    pub fn invalidate(&self) {
        if let Ok(mut cache) = self.cache.lock() {
            *cache = None;
        }
    }

    fn play_dir(&self) -> Option<PathBuf> {
        self.state_dir.as_ref().map(|dir| dir.join("play"))
    }

    fn uploads_dir(&self) -> Option<PathBuf> {
        self.play_dir().map(|dir| dir.join("uploads"))
    }

    fn tray_dir(&self) -> Option<PathBuf> {
        self.play_dir().map(|dir| dir.join("tray"))
    }

    // -- uploads ---------------------------------------------------

    /// Begin (or resume naming) an upload. The id is a staging name,
    /// not a credential — every route is session-bound already.
    pub fn begin_upload(
        &self,
        filename: &str,
        size: Option<u64>,
        system_hint: Option<&str>,
    ) -> Result<UploadMeta, String> {
        let dir = self
            .uploads_dir()
            .ok_or("This node keeps no staging area for uploads.")?;
        std::fs::create_dir_all(&dir)
            .map_err(|error| format!("Could not open staging: {error}"))?;
        let meta = UploadMeta {
            id: staging_id(),
            filename: sanitize_filename(filename)?,
            size,
            system_hint: system_hint.map(str::to_string),
            received: 0,
        };
        std::fs::write(dir.join(format!("{}.part", meta.id)), [])
            .map_err(|error| format!("Could not open staging: {error}"))?;
        write_meta(&dir.join(format!("{}.json", meta.id)), &meta)?;
        Ok(meta)
    }

    pub fn upload_status(&self, id: &str) -> Result<UploadMeta, String> {
        let dir = self
            .uploads_dir()
            .ok_or("This node keeps no staging area for uploads.")?;
        read_meta(&dir.join(format!("{id}.json")))
    }

    /// Append one chunk at exactly the offset the staging file has
    /// reached — a chunk that does not continue the file is refused,
    /// which is what makes a resumed upload safe to trust.
    pub fn append_chunk(&self, id: &str, offset: u64, bytes: &[u8]) -> Result<UploadMeta, String> {
        use std::io::Write;
        let dir = self
            .uploads_dir()
            .ok_or("This node keeps no staging area for uploads.")?;
        let mut meta = self.upload_status(id)?;
        if offset != meta.received {
            return Err(format!(
                "Chunk starts at {offset} but {} bytes stand staged — resume from there.",
                meta.received
            ));
        }
        let part_path = dir.join(format!("{id}.part"));
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&part_path)
            .map_err(|error| format!("Could not open staging: {error}"))?;
        file.write_all(bytes)
            .map_err(|error| format!("Could not stage the chunk: {error}"))?;
        meta.received += bytes.len() as u64;
        write_meta(&dir.join(format!("{id}.json")), &meta)?;
        Ok(meta)
    }

    /// Finish an upload: verify what arrived, tell its shelf, and
    /// shelve it — or set it in the tray with its reason.
    pub fn complete_upload(
        &self,
        id: &str,
        system_override: Option<&str>,
    ) -> Result<CompleteOutcome, String> {
        let dir = self
            .uploads_dir()
            .ok_or("This node keeps no staging area for uploads.")?;
        let meta = self.upload_status(id)?;
        if let Some(expected) = meta.size
            && expected != meta.received
        {
            return Err(format!(
                "The upload is not whole: {} of {} bytes stand staged.",
                meta.received, expected
            ));
        }
        let part_path = dir.join(format!("{id}.part"));
        let outcome = self.shelve_or_tray(
            &part_path,
            &meta.filename,
            system_override.or(meta.system_hint.as_deref()),
            meta.id.clone(),
        )?;
        // The staging copy is spent either way: shelving moved it,
        // the tray holds its own copy under the tray's name.
        let _ = std::fs::remove_file(&part_path);
        let _ = std::fs::remove_file(dir.join(format!("{id}.json")));
        self.invalidate();
        Ok(outcome)
    }

    /// The shared heart of completing an upload and shelving a tray
    /// item: decide the shelf from the name (or the member's word),
    /// move the file there, or explain the tray.
    fn shelve_or_tray(
        &self,
        source: &Path,
        filename: &str,
        system_word: Option<&str>,
        tray_id: String,
    ) -> Result<CompleteOutcome, String> {
        let root = self
            .root
            .clone()
            .ok_or("This node has no library to shelve into.")?;
        let table = self.load_table(&root);
        let defs = &table.systems;
        let extension = Path::new(filename)
            .extension()
            .map(|ext| format!(".{}", ext.to_string_lossy().to_lowercase()))
            .unwrap_or_default();

        let system = match system_word {
            Some(word) => {
                let def = defs.iter().find(|def| def.name == word);
                match def {
                    Some(def) if def.extensions.iter().any(|ext| ext == &extension) => {
                        def.name.clone()
                    }
                    Some(_) => {
                        return self.to_tray(
                            source,
                            filename,
                            tray_id,
                            format!("That shelf does not take {extension} files."),
                        );
                    }
                    None => {
                        return self.to_tray(
                            source,
                            filename,
                            tray_id,
                            format!("This desk has no shelf named {word}."),
                        );
                    }
                }
            }
            None => {
                let candidates: Vec<&SystemDef> = defs
                    .iter()
                    .filter(|def| def.extensions.iter().any(|ext| ext == &extension))
                    .collect();
                match candidates.len() {
                    1 => candidates[0].name.clone(),
                    0 => {
                        return self.to_tray(
                            source,
                            filename,
                            tray_id,
                            format!("No shelf on this desk takes {extension} files."),
                        );
                    }
                    _ => {
                        return self.to_tray(
                            source,
                            filename,
                            tray_id,
                            format!(
                                "More than one shelf takes {extension} files — name its shelf."
                            ),
                        );
                    }
                }
            }
        };

        let target_dir = root.join("roms").join(&system);
        std::fs::create_dir_all(&target_dir)
            .map_err(|error| format!("Could not open the shelf: {error}"))?;
        let target = target_dir.join(filename);
        if target.exists() {
            return self.to_tray(
                source,
                filename,
                tray_id,
                "One already stands on that shelf under that name.".to_string(),
            );
        }
        move_file(source, &target)?;
        Ok(CompleteOutcome::Shelved(system))
    }

    fn to_tray(
        &self,
        source: &Path,
        filename: &str,
        tray_id: String,
        reason: String,
    ) -> Result<CompleteOutcome, String> {
        let dir = self.tray_dir().ok_or("This node keeps no doorstep tray.")?;
        std::fs::create_dir_all(&dir)
            .map_err(|error| format!("Could not open the tray: {error}"))?;
        let held = dir.join(format!("{tray_id}.bin"));
        if source != held {
            move_file(source, &held)?;
        }
        let meta = TrayMeta {
            id: tray_id.clone(),
            filename: filename.to_string(),
            reason: reason.clone(),
        };
        write_meta(&dir.join(format!("{tray_id}.json")), &meta)?;
        Ok(CompleteOutcome::Tray {
            id: tray_id,
            reason,
        })
    }

    // -- the tray ----------------------------------------------------

    pub fn tray_list(&self) -> Vec<TrayMeta> {
        let Some(dir) = self.tray_dir() else {
            return Vec::new();
        };
        let mut items = Vec::new();
        if let Ok(read) = std::fs::read_dir(&dir) {
            for entry in read.flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "json")
                    && let Ok(meta) = read_meta::<TrayMeta>(&path)
                {
                    items.push(meta);
                }
            }
        }
        items.sort_by(|a, b| a.filename.cmp(&b.filename));
        items
    }

    pub fn tray_shelve(&self, id: &str, system: &str) -> Result<CompleteOutcome, String> {
        let dir = self.tray_dir().ok_or("This node keeps no doorstep tray.")?;
        let meta = read_meta::<TrayMeta>(&dir.join(format!("{id}.json")))?;
        let held = dir.join(format!("{id}.bin"));
        let outcome = self.shelve_or_tray(&held, &meta.filename, Some(system), id.to_string())?;
        if matches!(outcome, CompleteOutcome::Shelved(_)) {
            let _ = std::fs::remove_file(dir.join(format!("{id}.json")));
            // shelve_or_tray moved the held file onto the shelf.
            self.invalidate();
        } else if let CompleteOutcome::Tray { reason, .. } = &outcome {
            // Still in the tray, under a fresher reason.
            let updated = TrayMeta {
                reason: reason.clone(),
                ..meta
            };
            let _ = write_meta(&dir.join(format!("{id}.json")), &updated);
        }
        Ok(outcome)
    }

    /// Take a tray item back: it was never shelved, never backed
    /// up, and it stops being the node's business at all.
    pub fn tray_take_back(&self, id: &str) -> Result<(), String> {
        let dir = self.tray_dir().ok_or("This node keeps no doorstep tray.")?;
        let meta_path = dir.join(format!("{id}.json"));
        if !meta_path.exists() {
            return Err("Nothing waits in the tray under that name.".to_string());
        }
        let _ = std::fs::remove_file(dir.join(format!("{id}.bin")));
        std::fs::remove_file(&meta_path)
            .map_err(|error| format!("Could not clear the tray: {error}"))?;
        Ok(())
    }

    // -- media -------------------------------------------------------

    /// The art the node holds for an entry, when it holds any:
    /// cover first, then marquee, miximage, screenshot — ES-DE's
    /// own downloaded media, served as it lies.
    pub fn media_path(&self, entry_id: &str) -> Option<PathBuf> {
        let root = self.root.as_ref()?;
        let (system, rel) = entry_id.split_once('/')?;
        media_file(root, system, rel)
    }

    // -- launch ------------------------------------------------------

    /// Launch one ready entry on this node. A `direct` entry
    /// launches on the host — its per-machine launcher, its
    /// standalone emulator flatpak — and no RetroDECK process
    /// stands anywhere in its tree. A `retrodeck` entry speaks
    /// its ES-DE command inside the RetroDECK sandbox, as before.
    /// Answers the command that was spoken, for the record; a dim
    /// entry answers with its reason instead.
    pub fn launch(&self, entry_id: &str) -> Result<String, String> {
        let root = self
            .root
            .clone()
            .ok_or("This node has no library to launch from.")?;
        let library = self
            .library()
            .ok_or("This node has no library to launch from.")?;
        let entry = library
            .entry(entry_id)
            .ok_or("No game stands on the shelves under that name.")?;
        if entry.state != "ready" {
            return Err(entry
                .dim_reason
                .clone()
                .unwrap_or_else(|| "That game cannot be played on this desk.".to_string()));
        }
        let table = self.load_table(&root);
        let def = table
            .systems
            .iter()
            .find(|def| def.name == entry.system)
            .ok_or("Its shelf has no definition on this desk.")?;
        let rom_abs = root.join("roms").join(&entry.system).join(
            entry
                .id
                .split_once('/')
                .map(|(_, rel)| rel)
                .unwrap_or(&entry.id),
        );
        let plan = launch_plan(
            def,
            &table.find_rules,
            &rom_abs,
            &root.join("roms"),
            &flatpak_app_installed,
        )?;
        let command = match &plan {
            LaunchPlan::Direct(command) | LaunchPlan::Retrodeck(command) => command.clone(),
        };
        let mut process = match &plan {
            LaunchPlan::Direct(_) => {
                let mut process = std::process::Command::new("sh");
                process.args(["-c", &command]);
                process
            }
            LaunchPlan::Retrodeck(_) => {
                let mut process = std::process::Command::new("flatpak");
                process.args([
                    "run",
                    "--command=sh",
                    "net.retrodeck.retrodeck",
                    "-c",
                    &command,
                ]);
                process
            }
        };
        process.current_dir(rom_abs.parent().unwrap_or(&root));
        // flatpak finds the member's installation under the
        // account's home, not under whatever HOME the Core process
        // was started with — pin it, or a Core launched from a
        // borrowed shell swears RetroDECK is not installed.
        if let Some(home) = home_dir() {
            process.env("HOME", home);
        }
        for (key, value) in session_env() {
            process.env(key, value);
        }
        process.stdin(std::process::Stdio::null());
        if let Some(dir) = self.play_dir() {
            let _ = std::fs::create_dir_all(&dir);
            if let Ok(log) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("launch.log"))
                && let Ok(errors) = log.try_clone()
            {
                process.stdout(std::process::Stdio::from(log));
                process.stderr(std::process::Stdio::from(errors));
            }
        }
        use std::os::unix::process::CommandExt;
        process.process_group(0);
        process
            .spawn()
            .map_err(|error| format!("The desk could not start it: {error}"))?;
        Ok(command)
    }

    // -- the system table (DP2) -------------------------------------

    /// The Core-owned system table: seeded once from ES-DE, then
    /// the kingdom's own data. `None` when this node has no library.
    pub fn system_table(&self) -> Option<SystemTable> {
        let root = self.root.clone()?;
        Some(self.load_table(&root))
    }

    /// The table as it stands on this node: the stored table when
    /// one stands in the state dir (it is the truth from the seed
    /// on), else the seed itself — written to the state dir at
    /// 0600 the first time, so the flip happens exactly once.
    fn load_table(&self, root: &Path) -> SystemTable {
        if let Some(dir) = self.play_dir() {
            let path = dir.join("systems.json");
            if let Ok(text) = std::fs::read_to_string(&path)
                && let Ok(table) = serde_json::from_str::<SystemTable>(&text)
            {
                return table;
            }
            let table = seed_table(root);
            let _ = write_table_file(&path, &table);
            return table;
        }
        seed_table(root)
    }

    /// Replace (or add) one system definition in the owned table —
    /// the editing road's write. The table file is rewritten whole
    /// at 0600 and the scanned index forgotten, so the next read
    /// speaks the new words.
    pub fn update_system(&self, def: SystemDef) -> Result<SystemTable, String> {
        let root = self
            .root
            .clone()
            .ok_or("This node has no library whose table could be edited.")?;
        let mut table = self.load_table(&root);
        if let Some(slot) = table.systems.iter_mut().find(|d| d.name == def.name) {
            *slot = def;
        } else {
            table.systems.push(def);
        }
        let dir = self
            .play_dir()
            .ok_or("This node keeps no state dir for its table.")?;
        write_table_file(&dir.join("systems.json"), &table)?;
        self.invalidate();
        Ok(table)
    }
}

/// What finishing an upload (or shelving from the tray) came to.
#[derive(Clone, Debug)]
pub enum CompleteOutcome {
    Shelved(String),
    Tray { id: String, reason: String },
}

/// Staging record for one upload in flight.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UploadMeta {
    pub id: String,
    pub filename: String,
    pub size: Option<u64>,
    pub system_hint: Option<String>,
    pub received: u64,
}

/// One file waiting in the doorstep tray, and why.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrayMeta {
    pub id: String,
    pub filename: String,
    pub reason: String,
}

// ---------------------------------------------------------------------
// Library root resolution
// ---------------------------------------------------------------------

/// Where this node's RetroDECK home is: the environment first (the
/// lab's word), then the Core config's, then the places a RetroDECK
/// home is known to live. A candidate counts only when it holds a
/// `roms` folder — a directory named like a library is not one.
fn resolve_root(configured: Option<&str>) -> Option<PathBuf> {
    let candidates = [
        std::env::var("MACKSIE_PLAY_LIBRARY_ROOT").ok(),
        configured.map(str::to_string),
    ];
    for candidate in candidates.into_iter().flatten() {
        let path = PathBuf::from(candidate);
        if path.join("roms").is_dir() {
            return Some(path);
        }
    }
    let mut probes = vec![PathBuf::from("/mnt/STORAGE/Emulation/Retrodeck")];
    if let Some(home) = home_dir() {
        probes.push(home.join("Emulation").join("Retrodeck"));
        probes.push(home.join("Retrodeck"));
    }
    probes.into_iter().find(|path| path.join("roms").is_dir())
}

/// The desk owner's home, from the account record rather than
/// the process environment: everything this module asks about —
/// the flatpak's place, the per-machine launchers, the flatpak's
/// config tree — is a fact about the account, and a Core started
/// from a shell (or a lab) with a borrowed HOME would otherwise
/// swear the desk has no RetroDECK on it. $HOME is the fallback.
fn home_dir() -> Option<PathBuf> {
    if let Some(uid) = self_uid()
        && let Ok(passwd) = std::fs::read_to_string("/etc/passwd")
    {
        for line in passwd.lines() {
            let fields: Vec<&str> = line.split(':').collect();
            if fields.len() >= 6
                && let Ok(found) = fields[2].parse::<u32>()
                && found == uid
                && !fields[5].is_empty()
            {
                return Some(PathBuf::from(fields[5]));
            }
        }
    }
    std::env::var("HOME").ok().map(PathBuf::from)
}

// ---------------------------------------------------------------------
// ES-DE definitions (the node's own words for its shelves)
// ---------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SystemDef {
    pub name: String,
    pub fullname: String,
    pub extensions: HashSet<String>,
    pub commands: Vec<String>,
    /// `direct` — launched on the host, no RetroDECK sandbox;
    /// `retrodeck` — spoken inside the RetroDECK sandbox (the
    /// bundled-emulator families, until DP3 moves them).
    #[serde(default = "default_route")]
    pub route: String,
}

fn default_route() -> String {
    "retrodeck".to_string()
}

/// Which route a system takes at seed time: everything that
/// already stands alone launches direct; the bundled-emulator
/// families keep routing through RetroDECK.
fn route_for(name: &str) -> String {
    match name {
        "pcgames" | "wiiu" | "switch" => "direct".to_string(),
        _ => "retrodeck".to_string(),
    }
}

/// The Core-owned system table (DP2): every system definition plus
/// the find rules, as one stored record in the state dir.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SystemTable {
    pub systems: Vec<SystemDef>,
    pub find_rules: FindRules,
}

impl SystemTable {
    pub fn get(&self, name: &str) -> Option<&SystemDef> {
        self.systems.iter().find(|def| def.name == name)
    }
}

/// Seed the table ONCE from the installed ES-DE data — the bundled
/// set first, the library's custom_systems over it, ALL custom
/// blocks preserved (the Oct 9 lesson: a rewrite that dropped the
/// pcgames block hid a whole shelf; the seed is a transcription of
/// both files whole, never a hand-pruned list).
fn seed_table(root: &Path) -> SystemTable {
    SystemTable {
        systems: esde_system_definitions(root),
        find_rules: esde_find_rules(root),
    }
}

/// Write the table file whole, at mode 0600 where the platform
/// allows — it is the node's own kingdom data, kept like the
/// other state-dir records.
fn write_table_file(path: &Path, table: &SystemTable) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Could not open the table's home: {error}"))?;
    }
    let text = serde_json::to_string_pretty(table).map_err(|error| error.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|error| format!("Could not write the table: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp, path).map_err(|error| format!("Could not write the table: {error}"))?;
    Ok(())
}

/// Every system definition this node speaks: the bundled Linux set
/// inside the installed RetroDECK flatpak first, then the library's
/// own `custom_systems` over it (a custom system of the same name
/// replaces the bundled one whole — the Oct 9 lesson is that the
/// custom file is load-bearing, so it wins where it speaks).
fn esde_system_definitions(root: &Path) -> Vec<SystemDef> {
    let mut order: Vec<String> = Vec::new();
    let mut by_name: HashMap<String, SystemDef> = HashMap::new();
    let mut take = |defs: Vec<SystemDef>| {
        for def in defs {
            if !by_name.contains_key(&def.name) {
                order.push(def.name.clone());
            }
            by_name.insert(def.name.clone(), def);
        }
    };
    if let Some(path) = bundled_file("es_systems.xml")
        && let Ok(text) = std::fs::read_to_string(&path)
    {
        take(parse_systems(&text));
    }
    let custom = root
        .join("ES-DE")
        .join("custom_systems")
        .join("es_systems.xml");
    if let Ok(text) = std::fs::read_to_string(&custom) {
        take(parse_systems(&text));
    }
    order
        .into_iter()
        .filter_map(|name| by_name.remove(&name))
        .collect()
}

/// A file from the installed RetroDECK flatpak's ES-DE resources
/// (`resources/systems/linux/<name>`), wherever the flatpak lives.
fn bundled_file(name: &str) -> Option<PathBuf> {
    let mut bases: Vec<PathBuf> = Vec::new();
    if let Some(home) = home_dir() {
        bases.push(home.join(".local/share/flatpak/app/net.retrodeck.retrodeck"));
    }
    bases.push(PathBuf::from(
        "/var/lib/flatpak/app/net.retrodeck.retrodeck",
    ));
    for base in bases {
        // <base>/x86_64/stable/<hash>/files/retrodeck/components/es-de/share/es-de/resources/systems/linux/<name>
        let arch_dir = base.join("x86_64").join("stable");
        if let Ok(read) = std::fs::read_dir(&arch_dir) {
            for entry in read.flatten() {
                let candidate = entry
                    .path()
                    .join("files/retrodeck/components/es-de/share/es-de/resources/systems/linux")
                    .join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// ES-DE's files carry whole example systems and rules inside
/// XML comments (RetroDECK's shipped custom_systems files are
/// mostly that). A comment speaks for nobody: strip them before
/// any parse, or the examples would stand as shelves.
fn strip_comments(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 4..];
        match after.find("-->") {
            Some(end) => rest = &after[end + 3..],
            None => {
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Parse `es_systems.xml` — a tolerant hand parse of a regular,
/// machine-written shape: `<system>` blocks carrying one `<name>`,
/// `<fullname>`, `<extension>` and any number of `<command>`s.
fn parse_systems(xml: &str) -> Vec<SystemDef> {
    let stripped = strip_comments(xml);
    let xml = stripped.as_str();
    let mut defs = Vec::new();
    for block in blocks(xml, "system") {
        let Some(name) = tag_text(block, "name") else {
            continue;
        };
        let fullname = tag_text(block, "fullname").unwrap_or_else(|| name.clone());
        let extensions = tag_text(block, "extension")
            .map(|text| {
                text.split_whitespace()
                    .map(|ext| ext.to_lowercase())
                    .collect()
            })
            .unwrap_or_default();
        let commands = all_tag_texts(block, "command");
        let route = route_for(&name);
        defs.push(SystemDef {
            name,
            fullname,
            extensions,
            commands,
            route,
        });
    }
    defs
}

// ---------------------------------------------------------------------
// Find rules (how ES-DE resolves %EMULATOR_X% and %CORE_X%)
// ---------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FindRules {
    /// Emulator name → its rule entries in order: (kind, entry) with
    /// kind `systempath` or `staticpath`.
    emulators: HashMap<String, Vec<(String, String)>>,
    /// Core-set name → its corepath entries in order.
    core_paths: HashMap<String, Vec<String>>,
}

fn esde_find_rules(root: &Path) -> FindRules {
    let mut rules = FindRules::default();
    let mut take = |text: &str| {
        let stripped = strip_comments(text);
        let text = stripped.as_str();
        for (opening, block) in tagged_blocks(text, "emulator") {
            if let Some(name) = attr(&opening, "name") {
                let entries = parse_rule_entries(block);
                rules.emulators.entry(name).or_default().extend(entries);
            }
        }
        for (opening, block) in tagged_blocks(text, "core") {
            if let Some(name) = attr(&opening, "name") {
                let entries = parse_rule_entries(block)
                    .into_iter()
                    .filter(|(kind, _)| kind == "corepath")
                    .map(|(_, entry)| entry)
                    .collect::<Vec<_>>();
                rules.core_paths.entry(name).or_default().extend(entries);
            }
        }
    };
    // The library's own rules stand first: ES-DE lets a user's
    // find rules override the bundled set, and RetroDECK's desks
    // are entitled to the same precedence.
    let custom = root
        .join("ES-DE")
        .join("custom_systems")
        .join("es_find_rules.xml");
    if let Ok(text) = std::fs::read_to_string(&custom) {
        take(&text);
    }
    if let Some(path) = bundled_file("es_find_rules.xml")
        && let Ok(text) = std::fs::read_to_string(&path)
    {
        take(&text);
    }
    rules
}

fn parse_rule_entries(block: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    for (opening, rule) in tagged_blocks(block, "rule") {
        let Some(kind) = attr(&opening, "type") else {
            continue;
        };
        for entry in all_tag_texts(rule, "entry") {
            entries.push((kind.clone(), entry));
        }
    }
    entries
}

// ---------------------------------------------------------------------
// The scan — the shelf rule made code
// ---------------------------------------------------------------------

fn scan_library(root: &Path, table: &SystemTable) -> Library {
    scan_library_with(
        root,
        table,
        &ScanHost {
            flatpak_present: bundled_file("es_systems.xml").is_some(),
            core_present: &core_present,
        },
    )
}

/// What the scan asks of the machine it runs on: whether RetroDECK is
/// installed and whether a named emulator core stands. A test states
/// both itself, so it never depends on what the host has installed.
struct ScanHost<'a> {
    flatpak_present: bool,
    core_present: &'a dyn Fn(&str) -> bool,
}

fn scan_library_with(root: &Path, table: &SystemTable, host: &ScanHost) -> Library {
    let defs = &table.systems;
    let rules = &table.find_rules;
    let bios = bios_filenames(root);
    let avx2 = cpu_has_avx2();
    let mut shelves = Vec::new();
    for def in defs.iter() {
        let dir = root.join("roms").join(&def.name);
        if !dir.is_dir() {
            continue;
        }
        let gamelist = parse_gamelist(
            &root
                .join("ES-DE")
                .join("gamelists")
                .join(&def.name)
                .join("gamelist.xml"),
        );
        let mut entries = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        collect_entries(def, &dir, &dir, 0, &mut seen, &mut entries);
        // The gamelist speaks for titles and last-played; a gamelist
        // entry whose file is gone is struck — it is not collected
        // above (collection walks the disk), so it simply never
        // appears. Enrich what the disk offered.
        for entry in &mut entries {
            let rel = entry
                .id
                .split_once('/')
                .map(|(_, rel)| rel.to_string())
                .unwrap_or_default();
            if let Some(meta) = gamelist.get(&rel) {
                if !meta.name.is_empty() {
                    entry.title = meta.name.clone();
                }
                entry.last_played_unix = meta.last_played_unix;
                entry.play_count = meta.play_count;
            }
            entry.has_media = media_exists(root, &entry.system, &rel);
        }
        for entry in &mut entries {
            let reason = dim_reason(root, def, rules, entry, &bios, avx2, host);
            match reason {
                Some(reason) => {
                    entry.state = "dim".to_string();
                    entry.dim_reason = Some(reason);
                }
                None => {
                    entry.state = "ready".to_string();
                }
            }
        }
        entries.sort_by(|a, b| {
            b.last_played_unix
                .unwrap_or(0)
                .cmp(&a.last_played_unix.unwrap_or(0))
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        if !entries.is_empty() {
            shelves.push(PlayShelf {
                system: def.name.clone(),
                name: def.fullname.clone(),
                entries,
            });
        }
    }
    Library {
        root: root.to_path_buf(),
        shelves,
    }
}

/// Walk one system's rom folder the way ES-DE does — recursively,
/// quietly skipping dotfiles and empty files (a zero-byte rom is a
/// struck entry, not a dim one: there is nothing there to play).
fn collect_entries(
    def: &SystemDef,
    base: &Path,
    dir: &Path,
    depth: usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<PlayEntry>,
) {
    if depth > 4 {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = read.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect_entries(def, base, &path, depth + 1, seen, out);
            continue;
        }
        let extension = path
            .extension()
            .map(|ext| format!(".{}", ext.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        if !def.extensions.contains(&extension) {
            continue;
        }
        // A .bin standing beside its own .cue is the cue's shadow;
        // the shelf shows the cue, as ES-DE's shelf does.
        if extension == ".bin" {
            let cue = path.with_extension("cue");
            let cue_upper = path.with_extension("CUE");
            if cue.is_file() || cue_upper.is_file() {
                continue;
            }
        }
        if path.metadata().map(|meta| meta.len()).unwrap_or(0) == 0 {
            continue;
        }
        let rel = path
            .strip_prefix(base)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if !seen.insert(rel.clone()) {
            continue;
        }
        let stem = Path::new(&rel)
            .with_extension("")
            .file_name()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or_else(|| name.clone());
        out.push(PlayEntry {
            id: format!("{}/{}", def.name, rel),
            system: def.name.clone(),
            title: stem,
            state: "ready".to_string(),
            dim_reason: None,
            has_media: false,
            last_played_unix: None,
            play_count: None,
        });
    }
}

/// Why this entry cannot be played on this node — or `None`, and it
/// can. Every check is a fact about this desk, never a guess.
fn dim_reason(
    root: &Path,
    def: &SystemDef,
    rules: &FindRules,
    entry: &PlayEntry,
    bios: &HashSet<String>,
    avx2: bool,
    host: &ScanHost,
) -> Option<String> {
    // Hardware truth first: a shelf this desk's processor cannot
    // run at all (Eden and its kin want AVX2; an Ivy Bridge desk
    // dies with SIGILL instead — the shelf says so instead).
    if def.name == "switch" && !avx2 {
        return Some("This desk's processor cannot run it.".to_string());
    }
    // BIOS truth: a shelf whose firmware this desk does not hold.
    if let Some(missing) = bios_missing(&def.name, bios) {
        return Some(format!(
            "This shelf waits on its BIOS — {missing} is not on this desk."
        ));
    }
    // CD-i truth: same_cdi's machine ROMs live INSIDE the
    // cdimono1.zip set, so a filename check on the bios tree cannot
    // speak for it — the set can stand there holding another core
    // generation's ROMs while the servo and slave chips this core
    // loads are absent. Look inside the set (see cdimono1_missing).
    if def.name == "cdimono1"
        && let Some(missing) = cdimono1_missing(root)
    {
        return Some(format!(
            "This shelf waits on its BIOS — {missing} is not on this desk."
        ));
    }
    if def.name == "pcgames" {
        return pcgames_dim_reason(root, entry);
    }
    if def.route == "direct" {
        // A direct shelf never asks for RetroDECK: it asks for its
        // own standalone on this desk, and for a command the
        // direct resolver can build.
        match def.name.as_str() {
            "wiiu" if !flatpak_app_installed("info.cemu.Cemu") => {
                return Some("Cemu is not on this desk.".to_string());
            }
            "switch" if !flatpak_app_installed("dev.eden_emu.eden") => {
                return Some("Eden is not on this desk.".to_string());
            }
            _ => {}
        }
        let rel = entry.id.split_once('/').map(|(_, rel)| rel).unwrap_or("");
        let rom_abs = root.join("roms").join(&def.name).join(rel);
        if launch_plan(
            def,
            rules,
            &rom_abs,
            &root.join("roms"),
            &flatpak_app_installed,
        )
        .is_err()
        {
            return Some("Its launch path speaks a word this desk does not know yet.".to_string());
        }
        return None;
    }
    if !host.flatpak_present {
        return Some("RetroDECK is not on this desk.".to_string());
    }
    // The launch command must resolve and what it names must exist.
    let rel = entry.id.split_once('/').map(|(_, rel)| rel).unwrap_or("");
    let rom_abs = root.join("roms").join(&def.name).join(rel);
    let command = match build_command(def, rules, &rom_abs, &root.join("roms")) {
        Ok(command) => command,
        Err(_) => {
            return Some("Its launch path speaks a word this desk does not know yet.".to_string());
        }
    };
    if let Some(core) = core_named_by(&command)
        && !(host.core_present)(&core)
    {
        return Some("Its emulator core is not on this desk.".to_string());
    }
    None
}

/// PC games lean on per-machine launchers and host flatpaks; both
/// are facts about this desk that the synced tree cannot promise.
fn pcgames_dim_reason(root: &Path, entry: &PlayEntry) -> Option<String> {
    let rel = entry.id.split_once('/').map(|(_, rel)| rel).unwrap_or("");
    let script = root.join("roms").join("pcgames").join(rel);
    let Ok(text) = std::fs::read_to_string(&script) else {
        return Some("Its launcher cannot be read on this desk.".to_string());
    };
    // A $HOME/launch-<game>.sh the script calls must stand here.
    for token in text.split(|c: char| c.is_whitespace() || c == '"' || c == '\'') {
        let token = token
            .strip_prefix("$HOME/")
            .or_else(|| token.strip_prefix("~/"))
            .unwrap_or(token);
        if token.starts_with("launch-")
            && token.ends_with(".sh")
            && let Some(home) = home_dir()
            && !home.join(token).is_file()
        {
            return Some("Its launcher is not on this desk.".to_string());
        }
    }
    // A `flatpak run <id>` the script leans on must be installed.
    let words: Vec<&str> = text.split_whitespace().collect();
    for window in words.windows(3) {
        if window[0] == "flatpak" && window[1] == "run" {
            let app_id = window[2].trim_matches(|c| c == '"' || c == '\'');
            if !flatpak_app_installed(app_id) {
                return Some("Its launcher is not on this desk.".to_string());
            }
        }
    }
    None
}

fn flatpak_app_installed(app_id: &str) -> bool {
    let mut bases = vec![PathBuf::from("/var/lib/flatpak/app")];
    if let Some(home) = home_dir() {
        bases.push(home.join(".local/share/flatpak/app"));
    }
    bases.iter().any(|base| base.join(app_id).is_dir())
}

/// The BIOS files a system cannot start without, as (display name,
/// any-of candidates) groups — a group is missing when none of its
/// candidates stands in the node's bios tree. Only systems with a
/// well-known hard requirement are listed; the rest ask for none.
fn bios_missing(system: &str, bios: &HashSet<String>) -> Option<String> {
    let groups: &[(&str, &[&str])] = match system {
        "dreamcast" => &[
            ("dc_boot.bin", &["dc_boot.bin"]),
            ("dc_flash.bin", &["dc_flash.bin"]),
        ],
        // O2EM loads exactly this one file for Odyssey2 content
        // (its own log: "Error loading BIOS ROM (…/bios/o2rom.bin)").
        "odyssey2" => &[("o2rom.bin", &["o2rom.bin"])],
        "psx" => &[("a PlayStation BIOS", &["scph*.bin"])],
        "ps2" => &[("a PlayStation 2 BIOS", &["*.bin"])],
        "segacd" => &[("a Sega CD BIOS", &["bios_cd_*.bin"])],
        "3do" => &[(
            "a 3DO BIOS",
            &["panafz*.bin", "goldstar.bin", "sanyotry.bin"],
        )],
        "saturn" => &[(
            "a Saturn BIOS",
            &["sega_101.bin", "mpr-17933.bin", "saturn_bios.bin"],
        )],
        _ => &[],
    };
    for (display, candidates) in groups {
        let held = candidates.iter().any(|candidate| {
            if let Some(prefix) = candidate.strip_suffix("*.bin") {
                bios.iter()
                    .any(|name| name.starts_with(prefix) && name.ends_with(".bin"))
            } else {
                bios.contains(*candidate)
            }
        });
        if !held {
            return Some(display.to_string());
        }
    }
    None
}

/// The two machine ROMs the installed same_cdi core names when
/// they are absent (its own words, 2026-11-30, megadesk: both
/// "NOT FOUND (tried in cdimono1)" followed by "Fatal error:
/// Required files are missing, the machine cannot be run."). The
/// third file it mentions, vmpega.rom, is OPTIONAL and never dims.
const CDI_SERVO_ROM: &str =
    "zx405037p__cdi_servo_2.1__b43t__llek9215.mc68hc705c8a_withtestrom.7201";
const CDI_SLAVE_ROM: &str =
    "zx405042p__cdi_slave_2.0__b43t__zzmk9213.mc68hc705c8a_withtestrom.7206";

/// What the cdimono1 machine set on this desk is missing — or
/// `None`, and same_cdi would find its machine ROMs. The core
/// looks for the set (MAME-style) as `cdimono1.zip` or a loose
/// `cdimono1/` folder in the places this library keeps it: the
/// bios folder itself, the core's own firmware path under it
/// (`same_cdi/bios/`, per the core's .info), and beside the shelf's
/// content. Presence is judged by the set's CONTENTS: an entry
/// whose name carries the servo chip's name, and one for the
/// slave's. An archive that holds only the older cdi200/cdi220b
/// pair — what this library's set holds today — fails truthfully.
fn cdimono1_missing(root: &Path) -> Option<String> {
    let bios = root.join("bios");
    let shelf = root.join("roms").join("cdimono1");
    let archives = [
        bios.join("cdimono1.zip"),
        bios.join("same_cdi").join("bios").join("cdimono1.zip"),
        shelf.join("cdimono1.zip"),
    ];
    let folders = [
        bios.join("cdimono1"),
        bios.join("same_cdi").join("bios").join("cdimono1"),
        shelf.join("cdimono1"),
    ];
    let mut names: HashSet<String> = HashSet::new();
    let mut any_set = false;
    for archive in &archives {
        if archive.is_file() {
            any_set = true;
            names.extend(zip_entry_names(archive));
        }
    }
    for folder in &folders {
        if folder.is_dir() {
            any_set = true;
            if let Ok(read) = std::fs::read_dir(folder) {
                for entry in read.flatten() {
                    if let Some(name) = entry.path().file_name() {
                        names.insert(name.to_string_lossy().to_lowercase());
                    }
                }
            }
        }
    }
    if !any_set {
        return Some("cdimono1.zip".to_string());
    }
    let holds = |chip: &str| {
        names
            .iter()
            .any(|name| name.rsplit('/').next().unwrap_or(name).contains(chip))
    };
    if !holds("cdi_servo") {
        return Some(CDI_SERVO_ROM.to_string());
    }
    if !holds("cdi_slave") {
        return Some(CDI_SLAVE_ROM.to_string());
    }
    None
}

/// The entry names inside a zip archive, lowercased, read from its
/// central directory (names only — nothing is decompressed). An
/// unreadable or malformed archive yields no names, so a set built
/// on it fails its presence check rather than passing on a guess.
fn zip_entry_names(path: &Path) -> HashSet<String> {
    let mut names = HashSet::new();
    let Ok(data) = std::fs::read(path) else {
        return names;
    };
    // End-of-central-directory record: "PK\x05\x06", a 22-byte
    // fixed part plus an optional comment of up to 64 KiB.
    if data.len() < 22 {
        return names;
    }
    let scan_from = data.len().saturating_sub(22 + 65_536);
    let mut eocd = None;
    for i in (scan_from..=data.len() - 22).rev() {
        if &data[i..i + 4] == b"PK\x05\x06" {
            eocd = Some(i);
            break;
        }
    }
    let Some(eocd) = eocd else { return names };
    let count = u16::from_le_bytes([data[eocd + 10], data[eocd + 11]]) as usize;
    let mut pos = u32::from_le_bytes([
        data[eocd + 16],
        data[eocd + 17],
        data[eocd + 18],
        data[eocd + 19],
    ]) as usize;
    for _ in 0..count {
        if pos + 46 > data.len() || &data[pos..pos + 4] != b"PK\x01\x02" {
            break;
        }
        let name_len = u16::from_le_bytes([data[pos + 28], data[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([data[pos + 30], data[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([data[pos + 32], data[pos + 33]]) as usize;
        let name_start = pos + 46;
        if name_start + name_len > data.len() {
            break;
        }
        names.insert(
            String::from_utf8_lossy(&data[name_start..name_start + name_len]).to_lowercase(),
        );
        pos = name_start + name_len + extra_len + comment_len;
    }
    names
}

/// Every file name in the node's bios tree, lowercased, two levels
/// deep (RetroDECK keeps some systems' firmware in subfolders).
fn bios_filenames(root: &Path) -> HashSet<String> {
    let mut names = HashSet::new();
    let bios_dir = root.join("bios");
    let mut stack = vec![(bios_dir, 0)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > 2 {
            continue;
        }
        if let Ok(read) = std::fs::read_dir(&dir) {
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push((path, depth + 1));
                } else if let Some(name) = path.file_name() {
                    names.insert(name.to_string_lossy().to_lowercase());
                }
            }
        }
    }
    names
}

fn cpu_has_avx2() -> bool {
    std::fs::read_to_string("/proc/cpuinfo")
        .map(|text| text.split_whitespace().any(|word| word == "avx2"))
        .unwrap_or(true)
}

/// The libretro core a built command names, when it names one.
fn core_named_by(command: &str) -> Option<String> {
    for word in command.split_whitespace() {
        let word = word.trim_matches(|c| c == '"' || c == '\'');
        if let Some(name) = word.rsplit('/').next()
            && name.ends_with("_libretro.so")
        {
            return Some(name.to_string());
        }
    }
    None
}

/// A core is present when it stands where ES-DE's corepath points
/// (the RetroDECK config's cores, on the host side of the sandbox)
/// or in the bundle's own extras.
fn core_present(core: &str) -> bool {
    let mut dirs = Vec::new();
    if let Some(home) = home_dir() {
        dirs.push(home.join(".var/app/net.retrodeck.retrodeck/config/retroarch/cores"));
    }
    if let Some(path) = bundled_file("es_systems.xml") {
        // .../components/es-de/share/es-de/resources/systems/linux/<file>
        // — the retroarch component stands beside the es-de one.
        // ancestors() counts the file itself first, so the
        // components dir is the seventh ancestor, not the sixth.
        if let Some(components) = path.ancestors().nth(7) {
            dirs.push(components.join("retroarch/rd_extras/cores"));
        }
    }
    dirs.iter().any(|dir| dir.join(core).is_file())
}

fn media_exists(root: &Path, system: &str, rel: &str) -> bool {
    media_file(root, system, rel).is_some()
}

/// The media file ES-DE downloaded for one rom, when it did:
/// cover first, then marquee, miximage, screenshot.
fn media_file(root: &Path, system: &str, rel: &str) -> Option<PathBuf> {
    // ES-DE names a game's art by the file's own stem, however deep
    // in the shelf the rom itself stands.
    let stem = Path::new(rel)
        .file_name()
        .map(|name| {
            Path::new(name)
                .with_extension("")
                .to_string_lossy()
                .to_string()
        })
        .unwrap_or_default();
    let media_root = root.join("ES-DE").join("downloaded_media").join(system);
    for kind in ["covers", "marquees", "miximages", "screenshots"] {
        let dir = media_root.join(kind);
        // ES-DE sometimes keeps a stray space before the dot
        // ("007 - GoldenEye .png"); try the trimmed stem too.
        for stem in [stem.as_str(), stem.trim_end()] {
            for ext in ["png", "jpg", "jpeg"] {
                let candidate = dir.join(format!("{stem}.{ext}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------
// Gamelists (ES-DE's own record of titles and last-played)
// ---------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
struct GameMeta {
    name: String,
    last_played_unix: Option<u64>,
    play_count: Option<u64>,
}

fn parse_gamelist(path: &Path) -> HashMap<String, GameMeta> {
    let mut by_rel: HashMap<String, GameMeta> = HashMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return by_rel;
    };
    for block in blocks(&text, "game") {
        let Some(raw_path) = tag_text(block, "path") else {
            continue;
        };
        if tag_text(block, "hidden").as_deref() == Some("true") {
            continue;
        }
        let rel = raw_path.trim().trim_start_matches("./").replace('\\', "/");
        let meta = GameMeta {
            name: tag_text(block, "name").unwrap_or_default(),
            last_played_unix: tag_text(block, "lastplayed")
                .and_then(|text| parse_esde_datetime(&text)),
            play_count: tag_text(block, "playcount").and_then(|text| text.parse().ok()),
        };
        by_rel.insert(rel, meta);
    }
    by_rel
}

/// ES-DE writes last-played as `20231128T123456` (local wall time);
/// read as UTC, which is close enough for ordering a man's own
/// shelf and honest as a display of when he last played.
fn parse_esde_datetime(text: &str) -> Option<u64> {
    let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() != 14 {
        return None;
    }
    let field = |from: usize, to: usize| digits[from..to].parse::<i64>().ok();
    let (year, month, day) = (field(0, 4)?, field(4, 6)?, field(6, 8)?);
    let (hour, min, sec) = (field(8, 10)?, field(10, 12)?, field(12, 14)?);
    // Days from civil (Howard Hinnant's algorithm), no calendar crate.
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let seconds = days * 86400 + hour * 3600 + min * 60 + sec;
    if seconds < 0 {
        None
    } else {
        Some(seconds as u64)
    }
}

// ---------------------------------------------------------------------
// Command building (ES-DE's template, spoken back)
// ---------------------------------------------------------------------

/// Speak a system's default ES-DE command for one rom: substitute
/// the placeholders ES-DE itself substitutes, resolving emulators
/// and core paths through the find rules. A template carrying a
/// placeholder this desk cannot resolve is an error, never a guess.
fn build_command(
    def: &SystemDef,
    rules: &FindRules,
    rom_abs: &Path,
    roms_root: &Path,
) -> Result<String, String> {
    build_command_inner(
        def,
        rules,
        rom_abs,
        roms_root,
        false,
        &flatpak_app_installed,
    )
}

/// The direct build: the same template, resolved for the HOST —
/// an emulator word that names an installed flatpak runs through
/// `flatpak run`, and the per-machine Eden wrapper (whose whole
/// host act is `flatpak run dev.eden_emu.eden`) is spoken as that
/// flatpak run directly, since the wrapper's `flatpak-spawn
/// --host` escape only exists inside a sandbox.
fn build_command_direct(
    def: &SystemDef,
    rules: &FindRules,
    rom_abs: &Path,
    roms_root: &Path,
    installed: &dyn Fn(&str) -> bool,
) -> Result<String, String> {
    let mut command = build_command_inner(def, rules, rom_abs, roms_root, true, installed)?;
    if let Some(home) = home_dir() {
        let wrapper = home.join(".local/bin/eden").to_string_lossy().to_string();
        if (command == wrapper || command.starts_with(&format!("{wrapper} ")))
            && installed("dev.eden_emu.eden")
        {
            command = format!("flatpak run dev.eden_emu.eden{}", &command[wrapper.len()..]);
        }
    }
    Ok(command)
}

/// Resolve an emulator for a host launch: ES-DE's rules first;
/// a resolved word that is an installed flatpak's id runs through
/// `flatpak run`; a word the rules cannot resolve falls back to
/// the standalone flatpak the house actually installs for the
/// two standalone shelves (Cemu, Eden).
fn resolve_emulator_direct(
    rules: &FindRules,
    name: &str,
    installed: &dyn Fn(&str) -> bool,
) -> Result<String, String> {
    match resolve_emulator(rules, name) {
        Ok(word) => {
            if word.contains('.') && installed(&word) {
                Ok(format!("flatpak run {word}"))
            } else {
                Ok(word)
            }
        }
        Err(error) => {
            let fallback = match name {
                "CEMU" => "info.cemu.Cemu",
                "EDEN" => "dev.eden_emu.eden",
                _ => return Err(error),
            };
            if installed(fallback) {
                Ok(format!("flatpak run {fallback}"))
            } else {
                Err(error)
            }
        }
    }
}

/// Where one entry's launch goes: the host, direct — or the
/// RetroDECK sandbox, as the bundled families still go.
#[derive(Clone, Debug, PartialEq, Eq)]
enum LaunchPlan {
    Direct(String),
    Retrodeck(String),
}

/// Build the launch plan for one entry from its table definition.
/// Script entries (`.sh` — the pcgames and ports shelves) ARE
/// their launchers: the script runs on the host with bash, which
/// is exactly what the scripts were written to do from a shell
/// (their flatpak-spawn escape only fires inside a sandbox, and
/// is absent on the host). The two ECWolf scripts name
/// RetroDECK-internal `/app/` paths, so they keep the sandbox
/// until DP3 — the resolver reads the script and says so.
fn launch_plan(
    def: &SystemDef,
    rules: &FindRules,
    rom_abs: &Path,
    roms_root: &Path,
    installed: &dyn Fn(&str) -> bool,
) -> Result<LaunchPlan, String> {
    let extension = rom_abs
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if extension == "sh" {
        let text = std::fs::read_to_string(rom_abs).unwrap_or_default();
        if text.contains("/app/") {
            return Ok(LaunchPlan::Retrodeck(build_command(
                def, rules, rom_abs, roms_root,
            )?));
        }
        return Ok(LaunchPlan::Direct(format!(
            "bash {}",
            shell_quote(&rom_abs.to_string_lossy())
        )));
    }
    if def.route == "direct" {
        return Ok(LaunchPlan::Direct(build_command_direct(
            def, rules, rom_abs, roms_root, installed,
        )?));
    }
    Ok(LaunchPlan::Retrodeck(build_command(
        def, rules, rom_abs, roms_root,
    )?))
}

fn build_command_inner(
    def: &SystemDef,
    rules: &FindRules,
    rom_abs: &Path,
    roms_root: &Path,
    direct: bool,
    installed: &dyn Fn(&str) -> bool,
) -> Result<String, String> {
    let template = def
        .commands
        .first()
        .ok_or("Its shelf has no launch command on this desk.")?;
    let rom = rom_abs.to_string_lossy().to_string();
    let dir = rom_abs
        .parent()
        .map(|parent| parent.to_string_lossy().to_string())
        .unwrap_or_default();
    let stem = rom_abs
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_default();
    let file_name = rom_abs
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let home = home_dir()
        .map(|home| home.to_string_lossy().to_string())
        .unwrap_or_default();

    let mut out = String::with_capacity(template.len() + rom.len());
    let mut rest = template.as_str();
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            return Err("Its launch command is malformed.".to_string());
        };
        let token = &after[..end];
        rest = &after[end + 1..];
        match token {
            "ROM" => out.push_str(&shell_quote(&rom)),
            "ROMRAW" => out.push_str(&rom),
            "BASENAME" => out.push_str(&shell_quote(&stem)),
            "FILENAME" => out.push_str(&shell_quote(&file_name)),
            "GAMEDIR" => out.push_str(&shell_quote(&dir)),
            "GAMEDIRRAW" => out.push_str(&dir),
            "ROMPATH" => out.push_str(&shell_quote(&roms_root.to_string_lossy())),
            "STARTDIR" => out.push_str(&shell_quote(&dir)),
            "HOME" => out.push_str(&home),
            // ES-DE's inject directory — per-game prefix scripts
            // (the Xbox command opens with %INJECT%=%BASENAME%.esprefix).
            // It always expands, file or no file, exactly as ES-DE
            // expands it; the library's ES-DE tree is its home here.
            "INJECT" => out.push_str(
                &roms_root
                    .parent()
                    .map(|root| {
                        root.join("ES-DE")
                            .join("inject")
                            .to_string_lossy()
                            .to_string()
                    })
                    .unwrap_or_default(),
            ),
            "ENABLESHORTCUTS" | "RUNINBACKGROUND" => {}
            _ => {
                if let Some(name) = token.strip_prefix("EMULATOR_") {
                    if direct {
                        out.push_str(&resolve_emulator_direct(rules, name, installed)?);
                    } else {
                        out.push_str(&resolve_emulator(rules, name)?);
                    }
                } else if let Some(name) = token.strip_prefix("CORE_") {
                    let paths = rules
                        .core_paths
                        .get(name)
                        .filter(|paths| !paths.is_empty())
                        .ok_or_else(|| {
                            "Its launch command names a core set this desk cannot find.".to_string()
                        })?;
                    out.push_str(&paths[0]);
                } else {
                    return Err(format!(
                        "Its launch command carries %{token}%, which this desk does not know."
                    ));
                }
            }
        }
    }
    out.push_str(rest);
    Ok(out.trim().to_string())
}

/// Resolve an emulator the way ES-DE's find rules read, with
/// ES-DE's own test for each step: a systempath word counts only
/// when it is actually found (on this desk's PATH, or in the
/// flatpak's own bin — the sandbox's `/app/bin`), and a
/// staticpath counts only when the file it names stands where it
/// says. The order matters on a real RetroDECK desk: `retroarch`
/// is NOT on the sandbox PATH, so ES-DE falls through to the
/// bundle's `/app/retrodeck/components/retroarch/component_launcher.sh`
/// — and so does this, or the launch it builds names a binary
/// that is not there.
fn resolve_emulator(rules: &FindRules, name: &str) -> Result<String, String> {
    let entries = rules
        .emulators
        .get(name)
        .filter(|entries| !entries.is_empty())
        .ok_or_else(|| "Its launch command names an emulator this desk cannot find.".to_string())?;
    for (kind, entry) in entries {
        if kind == "systempath" && on_path(entry) {
            return Ok(entry.clone());
        }
    }
    for (kind, entry) in entries {
        if kind == "staticpath" && static_entry_exists(entry) {
            if let Some(stripped) = entry.strip_prefix("~/")
                && let Some(home) = home_dir()
            {
                return Ok(home.join(stripped).to_string_lossy().to_string());
            }
            return Ok(entry.clone());
        }
    }
    Err("Its launch command names an emulator this desk cannot find.".to_string())
}

/// The flatpak's files root on this host — the tree the sandbox
/// mounts at `/app`. None when RetroDECK is not installed here.
fn flatpak_files_dir() -> Option<PathBuf> {
    let mut bases: Vec<PathBuf> = Vec::new();
    if let Some(home) = home_dir() {
        bases.push(home.join(".local/share/flatpak/app/net.retrodeck.retrodeck"));
    }
    bases.push(PathBuf::from(
        "/var/lib/flatpak/app/net.retrodeck.retrodeck",
    ));
    for base in bases {
        let files = base.join("current").join("active").join("files");
        if files.is_dir() {
            return Some(files);
        }
    }
    None
}

/// Would this desk find `word` on a PATH? Its own PATH, plus the
/// flatpak's bin — the sandbox's `/app/bin` seen from the host.
fn on_path(word: &str) -> bool {
    if word.contains('/') {
        return Path::new(word).exists();
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            if dir.join(word).is_file() {
                return true;
            }
        }
    }
    if let Some(files) = flatpak_files_dir()
        && files.join("bin").join(word).is_file()
    {
        return true;
    }
    false
}

/// A sandbox-spelled path as the host sees it, for existence
/// checks only — the launch keeps the sandbox spelling, which is
/// the true one where it runs. `/app/…` is the flatpak's files
/// root; `/var/config` and `/var/data` are the flatpak's own
/// config and data trees.
fn sandbox_host_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix("/app/")
        && let Some(files) = flatpak_files_dir()
    {
        return files.join(rest);
    }
    if let Some(home) = home_dir() {
        if let Some(rest) = text.strip_prefix("/var/config/") {
            return home
                .join(".var/app/net.retrodeck.retrodeck/config")
                .join(rest);
        }
        if let Some(rest) = text.strip_prefix("/var/data/") {
            return home
                .join(".var/app/net.retrodeck.retrodeck/data")
                .join(rest);
        }
    }
    path.to_path_buf()
}

/// Does a find-rules staticpath entry name something real? The
/// entry may carry a `*` glob (AppImage names do) — then any
/// matching name in the translated parent directory counts.
fn static_entry_exists(entry: &str) -> bool {
    let expanded = if let Some(rest) = entry.strip_prefix("~/") {
        home_dir()
            .map(|home| home.join(rest))
            .unwrap_or_else(|| PathBuf::from(entry))
    } else {
        PathBuf::from(entry)
    };
    let host = sandbox_host_path(&expanded);
    if !entry.contains('*') {
        return host.exists();
    }
    let Some(parent) = host.parent() else {
        return false;
    };
    let pattern = host
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Ok(read) = std::fs::read_dir(parent) else {
        return false;
    };
    read.flatten()
        .any(|item| wildcard_match(&pattern, &item.file_name().to_string_lossy()))
}

/// The one-star matcher the AppImage globs need.
fn wildcard_match(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((head, tail)) => {
            name.len() >= head.len() + tail.len() && name.starts_with(head) && name.ends_with(tail)
        }
    }
}

/// Single-quote a value for the shell that will speak the command.
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

// ---------------------------------------------------------------------
// The desktop session's environment (the house lesson, codified)
// ---------------------------------------------------------------------

/// The graphical session's environment for a launch: this process's
/// own first (a user-service Core already breathes it), else
/// harvested from the session's own processes — the Core may have
/// been started from a shell that never saw the desktop.
fn session_env() -> Vec<(String, String)> {
    const KEYS: [&str; 5] = [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "XAUTHORITY",
        "XDG_RUNTIME_DIR",
        "DBUS_SESSION_BUS_ADDRESS",
    ];
    let mut env: HashMap<String, String> = std::env::vars()
        .filter(|(key, _)| KEYS.contains(&key.as_str()))
        .collect();
    if env.contains_key("DISPLAY") || env.contains_key("WAYLAND_DISPLAY") {
        return env.into_iter().collect();
    }
    let my_uid = self_uid();
    for name in [
        "plasmashell",
        "kwin_wayland",
        "gnome-shell",
        "xfce4-session",
        "Xorg",
    ] {
        if let Some(found) = harvest_env(name, my_uid, &KEYS) {
            env.extend(found);
            break;
        }
    }
    env.into_iter().collect()
}

fn self_uid() -> Option<u32> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            return rest.split_whitespace().next()?.parse().ok();
        }
    }
    None
}

fn harvest_env(
    process_name: &str,
    uid: Option<u32>,
    keys: &[&str; 5],
) -> Option<HashMap<String, String>> {
    let read = std::fs::read_dir("/proc").ok()?;
    let mut pids: Vec<u32> = read
        .flatten()
        .filter_map(|entry| entry.file_name().to_string_lossy().parse::<u32>().ok())
        .collect();
    pids.sort_unstable();
    for pid in pids {
        let base = PathBuf::from(format!("/proc/{pid}"));
        let comm = std::fs::read_to_string(base.join("comm"))
            .map(|text| text.trim().to_string())
            .unwrap_or_default();
        if comm != process_name {
            continue;
        }
        if let Some(uid) = uid {
            let owner = std::fs::read_to_string(base.join("status"))
                .ok()
                .and_then(|status| {
                    status
                        .lines()
                        .find(|line| line.starts_with("Uid:"))
                        .and_then(|line| line.split_whitespace().nth(1))
                        .and_then(|value| value.parse::<u32>().ok())
                });
            if owner != Some(uid) {
                continue;
            }
        }
        let raw = std::fs::read(base.join("environ")).ok()?;
        let mut found = HashMap::new();
        for part in raw.split(|byte| *byte == 0) {
            let Ok(text) = std::str::from_utf8(part) else {
                continue;
            };
            if let Some((key, value)) = text.split_once('=')
                && keys.contains(&key)
            {
                found.insert(key.to_string(), value.to_string());
            }
        }
        if !found.is_empty() {
            return Some(found);
        }
    }
    None
}

// ---------------------------------------------------------------------
// Small shared helpers
// ---------------------------------------------------------------------

fn staging_id() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("{:x}-{:x}", now, std::process::id())
}

fn sanitize_filename(name: &str) -> Result<String, String> {
    let base = Path::new(name)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    if base.is_empty() || base.starts_with('.') {
        return Err("The file needs a plain name.".to_string());
    }
    Ok(base)
}

fn move_file(source: &Path, target: &Path) -> Result<(), String> {
    match std::fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(_) => {
            // Across filesystems a rename is a copy that forgot the
            // second half; finish it by hand.
            std::fs::copy(source, target)
                .map_err(|error| format!("Could not move the file: {error}"))?;
            std::fs::remove_file(source)
                .map_err(|error| format!("Could not move the file: {error}"))?;
            Ok(())
        }
    }
}

fn write_meta<T: Serialize>(path: &Path, meta: &T) -> Result<(), String> {
    let text = serde_json::to_string(meta).map_err(|error| error.to_string())?;
    std::fs::write(path, text).map_err(|error| format!("Could not write the record: {error}"))
}

fn read_meta<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|_| {
        "No game with that name was found. Check the name and try again.".to_string()
    })?;
    serde_json::from_str(&text).map_err(|error| format!("The record cannot be read: {error}"))
}

// -- a tolerant hand parse of ES-DE's machine-written XML -----------

/// The inner text of every `<tag>...</tag>` block in `xml`.
fn blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let after_open = &rest[start..];
        // The opening tag may carry attributes; the block starts
        // after its '>'.
        let Some(gt) = after_open.find('>') else {
            break;
        };
        let inner_start = start + gt + 1;
        let Some(end_offset) = rest[inner_start..].find(&close) else {
            break;
        };
        out.push(&rest[inner_start..inner_start + end_offset]);
        rest = &rest[inner_start + end_offset + close.len()..];
    }
    out
}

/// The text of the first `<tag>` inside a block, entities decoded.
fn tag_text(block: &str, tag: &str) -> Option<String> {
    blocks(block, tag)
        .first()
        .map(|text| decode_entities(text.trim()))
}

/// The texts of every `<tag>` inside a block, entities decoded.
fn all_tag_texts(block: &str, tag: &str) -> Vec<String> {
    blocks(block, tag)
        .iter()
        .map(|text| decode_entities(text.trim()))
        .collect()
}

/// Like `blocks`, but each block arrives with its opening tag's
/// own text — find-rules carry their names as attributes on the
/// `<emulator>`, `<core>` and `<rule>` tags themselves.
fn tagged_blocks<'a>(xml: &'a str, tag: &str) -> Vec<(String, &'a str)> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let after_open = &rest[start..];
        let Some(gt) = after_open.find('>') else {
            break;
        };
        let opening = after_open[..gt].to_string();
        let inner_start = start + gt + 1;
        let Some(end_offset) = rest[inner_start..].find(&close) else {
            break;
        };
        out.push((opening, &rest[inner_start..inner_start + end_offset]));
        rest = &rest[inner_start + end_offset + close.len()..];
    }
    out
}

/// One `name="value"` attribute out of an opening tag's text.
fn attr(opening: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let value_start = opening.find(&needle)? + needle.len();
    let value_end = opening[value_start..].find('"')? + value_start;
    Some(opening[value_start..value_end].to_string())
}

fn decode_entities(text: &str) -> String {
    // ES-DE's &dash; is a single dash (the bundled commands write
    // &dash;&dash;nogui to mean --nogui).
    text.replace("&dash;", "-")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_library() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("play-test-{}", staging_id()));
        let roms = dir.join("roms");
        // n64: one real game. dreamcast: one game, no BIOS anywhere.
        std::fs::create_dir_all(roms.join("n64")).unwrap();
        std::fs::write(roms.join("n64").join("Test Kart.z64"), b"rom-bytes").unwrap();
        std::fs::create_dir_all(roms.join("dreamcast")).unwrap();
        std::fs::write(roms.join("dreamcast").join("Test Racer.cdi"), b"rom-bytes").unwrap();
        std::fs::create_dir_all(dir.join("bios")).unwrap();
        // ES-DE's own words for the shelves, as a custom_systems file.
        let custom = dir.join("ES-DE").join("custom_systems");
        std::fs::create_dir_all(&custom).unwrap();
        std::fs::write(
            custom.join("es_systems.xml"),
            r#"<?xml version="1.0"?>
<systemList>
  <system>
    <name>n64</name>
    <fullname>Nintendo 64</fullname>
    <extension>.z64 .n64</extension>
    <command>%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/mupen64plus_next_libretro.so %ROM%</command>
  </system>
  <system>
    <name>dreamcast</name>
    <fullname>Dreamcast</fullname>
    <extension>.cdi .chd</extension>
    <command>%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/flycast_libretro.so %ROM%</command>
  </system>
  <system>
    <name>gb</name>
    <fullname>Game Boy</fullname>
    <extension>.gb .gbx</extension>
    <command>%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/gambatte_libretro.so %ROM%</command>
  </system>
  <system>
    <name>testboy</name>
    <fullname>Test Boy</fullname>
    <extension>.tb .gbx</extension>
    <command>%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/gambatte_libretro.so %ROM%</command>
  </system>
</systemList>"#,
        )
        .unwrap();
        std::fs::write(
            custom.join("es_find_rules.xml"),
            r#"<?xml version="1.0"?>
<findRules>
  <emulator name="RETROARCH">
    <rule type="systempath"><entry>retroarch</entry></rule>
  </emulator>
  <core name="RETROARCH">
    <rule type="corepath"><entry>/var/config/retroarch/cores</entry></rule>
  </core>
</findRules>"#,
        )
        .unwrap();
        dir
    }

    #[test]
    fn parses_systems_and_rules() {
        let defs = parse_systems(
            "<systemList><system><name>n64</name><fullname>Nintendo 64</fullname>\
             <extension>.z64 .N64</extension>\
             <command label=\"x\">run &dash;&dash;nogui %ROM%</command></system></systemList>",
        );
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0].name, "n64");
        assert!(defs[0].extensions.contains(".z64"));
        assert_eq!(defs[0].commands[0], "run --nogui %ROM%");
    }

    #[test]
    fn scan_marks_dreamcast_dim_for_its_bios() {
        let root = fixture_library();
        let library = scan_library(&root, &seed_table(&root));
        let n64 = library.shelf("n64").expect("n64 shelf");
        assert_eq!(n64.entries.len(), 1);
        // The BIOS check speaks before any emulator check, so this
        // holds on any host: no dc_boot.bin anywhere in the fixture,
        // so the Dreamcast shelf is dim and says why.
        let dc = library.shelf("dreamcast").expect("dreamcast shelf");
        assert_eq!(dc.entries[0].state, "dim");
        assert!(
            dc.entries[0]
                .dim_reason
                .as_deref()
                .unwrap_or_default()
                .contains("BIOS"),
            "dreamcast must name its BIOS: {:?}",
            dc.entries[0].dim_reason
        );
        std::fs::remove_dir_all(&root).ok();
    }

    /// A stored-entry zip with the given entry names — just enough
    /// of the format for the shelf's own central-directory reader.
    fn write_zip(path: &Path, entries: &[&str]) {
        let mut out: Vec<u8> = Vec::new();
        let mut central: Vec<u8> = Vec::new();
        for name in entries {
            let offset = out.len() as u32;
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&4u32.to_le_bytes());
            out.extend_from_slice(&4u32.to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(b"data");
            central.extend_from_slice(b"PK\x01\x02");
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&4u32.to_le_bytes());
            central.extend_from_slice(&4u32.to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let cd_offset = out.len() as u32;
        let cd_size = central.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        std::fs::write(path, out).unwrap();
    }

    /// gb (no BIOS need), dreamcast (the standing BIOS rule),
    /// odyssey2 (o2rom.bin), cdimono1 (the same_cdi machine set).
    /// The bios tree starts out holding the library's real trap: a
    /// cdimono1.zip whose contents are the older cdi200/cdi220b pair.
    /// The emulator cores the honesty fixture's desk is said to hold.
    fn honesty_cores() -> [&'static str; 3] {
        [
            "gambatte_libretro.so",
            "o2em_libretro.so",
            "same_cdi_libretro.so",
        ]
    }

    fn honesty_library() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("play-honesty-{}", staging_id()));
        let roms = dir.join("roms");
        for (system, file) in [
            ("gb", "Test.gb"),
            ("dreamcast", "Test.cdi"),
            ("odyssey2", "Test.zip"),
            ("cdimono1", "Test.chd"),
        ] {
            std::fs::create_dir_all(roms.join(system)).unwrap();
            std::fs::write(roms.join(system).join(file), b"rom-bytes").unwrap();
        }
        let bios = dir.join("bios");
        std::fs::create_dir_all(&bios).unwrap();
        write_zip(&bios.join("cdimono1.zip"), &["cdi200.rom", "cdi220b.rom"]);
        let custom = dir.join("ES-DE").join("custom_systems");
        std::fs::create_dir_all(&custom).unwrap();
        // A stand-in emulator the find rules name by absolute path, so the
        // scan never depends on what the machine running the test has installed.
        let retroarch = dir.join("bin").join("retroarch");
        std::fs::create_dir_all(retroarch.parent().unwrap()).unwrap();
        std::fs::write(&retroarch, b"#!/bin/sh\n").unwrap();
        std::fs::write(
            custom.join("es_systems.xml"),
            r#"<?xml version="1.0"?>
<systemList>
  <system>
    <name>gb</name>
    <fullname>Game Boy</fullname>
    <extension>.gb</extension>
    <command>%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/gambatte_libretro.so %ROM%</command>
  </system>
  <system>
    <name>dreamcast</name>
    <fullname>Dreamcast</fullname>
    <extension>.cdi .chd</extension>
    <command>%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/flycast_libretro.so %ROM%</command>
  </system>
  <system>
    <name>odyssey2</name>
    <fullname>Odyssey 2</fullname>
    <extension>.zip .bin</extension>
    <command>%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/o2em_libretro.so %ROM%</command>
  </system>
  <system>
    <name>cdimono1</name>
    <fullname>Philips CD-i</fullname>
    <extension>.chd</extension>
    <command>%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/same_cdi_libretro.so %ROM%</command>
  </system>
</systemList>"#,
        )
        .unwrap();
        std::fs::write(
            custom.join("es_find_rules.xml"),
            r#"<?xml version="1.0"?>
<findRules>
  <emulator name="RETROARCH">
    <rule type="staticpath"><entry>@RETROARCH@</entry></rule>
  </emulator>
  <core name="RETROARCH">
    <rule type="corepath"><entry>/var/config/retroarch/cores</entry></rule>
  </core>
</findRules>"#
                .replace("@RETROARCH@", &retroarch.to_string_lossy()),
        )
        .unwrap();
        dir
    }

    #[test]
    fn scan_dims_odyssey2_and_cdimono1_for_their_missing_roms() {
        let root = honesty_library();
        let library = scan_library_with(
            &root,
            &seed_table(&root),
            &ScanHost {
                flatpak_present: true,
                core_present: &|core| honesty_cores().contains(&core),
            },
        );
        // Odyssey2: o2rom.bin is nowhere in the fixture bios tree.
        let o2 = library.shelf("odyssey2").expect("odyssey2 shelf");
        assert_eq!(o2.entries[0].state, "dim");
        assert_eq!(
            o2.entries[0].dim_reason.as_deref(),
            Some("This shelf waits on its BIOS — o2rom.bin is not on this desk.")
        );
        // CD-i: the set stands in the bios tree but holds only the
        // older pair — the servo ROM the core loads is not in it.
        let cdi = library.shelf("cdimono1").expect("cdimono1 shelf");
        assert_eq!(cdi.entries[0].state, "dim");
        assert_eq!(
            cdi.entries[0].dim_reason.as_deref(),
            Some(
                "This shelf waits on its BIOS — \
                 zx405037p__cdi_servo_2.1__b43t__llek9215.mc68hc705c8a_withtestrom.7201 \
                 is not on this desk."
            )
        );
        // The standing Dreamcast rule is unchanged, word for word.
        let dc = library.shelf("dreamcast").expect("dreamcast shelf");
        assert_eq!(dc.entries[0].state, "dim");
        assert_eq!(
            dc.entries[0].dim_reason.as_deref(),
            Some("This shelf waits on its BIOS — dc_boot.bin is not on this desk.")
        );
        // An unrelated ready system is unaffected.
        let gb = library.shelf("gb").expect("gb shelf");
        assert_eq!(gb.entries[0].state, "ready");
        assert_eq!(gb.entries[0].dim_reason, None);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn scan_readies_odyssey2_and_cdimono1_when_their_roms_stand() {
        let root = honesty_library();
        // o2rom.bin lands in the bios folder.
        std::fs::write(root.join("bios").join("o2rom.bin"), b"bios-bytes").unwrap();
        // The current machine set lands on the core's own firmware
        // path, holding the servo and slave ROMs by name.
        let fw = root.join("bios").join("same_cdi").join("bios");
        std::fs::create_dir_all(&fw).unwrap();
        write_zip(
            &fw.join("cdimono1.zip"),
            &[CDI_SERVO_ROM, CDI_SLAVE_ROM, "cdi220b.rom"],
        );
        let library = scan_library_with(
            &root,
            &seed_table(&root),
            &ScanHost {
                flatpak_present: true,
                core_present: &|core| honesty_cores().contains(&core),
            },
        );
        let o2 = library.shelf("odyssey2").expect("odyssey2 shelf");
        assert_eq!(
            o2.entries[0].state, "ready",
            "{:?}",
            o2.entries[0].dim_reason
        );
        let cdi = library.shelf("cdimono1").expect("cdimono1 shelf");
        assert_eq!(
            cdi.entries[0].state, "ready",
            "{:?}",
            cdi.entries[0].dim_reason
        );
        // Neighbours do not move: gb stays ready, Dreamcast stays dim.
        assert_eq!(library.shelf("gb").unwrap().entries[0].state, "ready");
        assert_eq!(library.shelf("dreamcast").unwrap().entries[0].state, "dim");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn cdimono1_set_judged_by_its_contents() {
        // No set anywhere: the archive itself is what is missing.
        let dir = std::env::temp_dir().join(format!("play-cdi-{}", staging_id()));
        std::fs::create_dir_all(dir.join("bios")).unwrap();
        assert_eq!(cdimono1_missing(&dir).as_deref(), Some("cdimono1.zip"));
        // A set with the servo but not the slave names the slave.
        write_zip(
            &dir.join("bios").join("cdimono1.zip"),
            &[CDI_SERVO_ROM, "cdi200.rom"],
        );
        assert_eq!(cdimono1_missing(&dir).as_deref(), Some(CDI_SLAVE_ROM));
        // A loose folder holding both chips also satisfies the core.
        std::fs::remove_file(dir.join("bios").join("cdimono1.zip")).unwrap();
        let loose = dir.join("bios").join("cdimono1");
        std::fs::create_dir_all(&loose).unwrap();
        std::fs::write(loose.join(CDI_SERVO_ROM), b"x").unwrap();
        std::fs::write(loose.join(CDI_SLAVE_ROM), b"x").unwrap();
        assert_eq!(cdimono1_missing(&dir), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn struck_entries_never_appear() {
        let root = fixture_library();
        // A gamelist entry whose file is gone.
        let gl_dir = root.join("ES-DE").join("gamelists").join("n64");
        std::fs::create_dir_all(&gl_dir).unwrap();
        std::fs::write(
            gl_dir.join("gamelist.xml"),
            "<gameList><game><path>./Ghost.z64</path><name>Ghost Game</name></game>\
             <game><path>./Test Kart.z64</path><name>Test Kart 64</name>\
             <lastplayed>20261128T120000</lastplayed><playcount>3</playcount></game></gameList>",
        )
        .unwrap();
        let library = scan_library(&root, &seed_table(&root));
        let n64 = library.shelf("n64").expect("n64 shelf");
        assert_eq!(n64.entries.len(), 1, "the ghost must not stand");
        assert_eq!(n64.entries[0].title, "Test Kart 64");
        assert_eq!(n64.entries[0].play_count, Some(3));
        assert!(n64.entries[0].last_played_unix.is_some());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn builds_the_esde_command() {
        let defs = parse_systems(
            "<systemList><system><name>n64</name><extension>.z64</extension>\
             <command>%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/mupen64plus_next_libretro.so %ROM%</command>\
             </system></systemList>",
        );
        let mut rules = FindRules::default();
        rules.emulators.insert(
            "RETROARCH".to_string(),
            vec![("systempath".to_string(), "sh".to_string())],
        );
        rules.core_paths.insert(
            "RETROARCH".to_string(),
            vec!["/var/config/retroarch/cores".to_string()],
        );
        let command = build_command(
            &defs[0],
            &rules,
            Path::new("/roms/n64/Test Kart.z64"),
            Path::new("/roms"),
        )
        .expect("command builds");
        assert_eq!(
            command,
            "sh -L /var/config/retroarch/cores/mupen64plus_next_libretro.so '/roms/n64/Test Kart.z64'"
        );
    }

    #[test]
    fn emulator_resolution_falls_through_to_a_real_staticpath() {
        // ES-DE's test, not the rules' hope: a systempath word that
        // is not on any PATH does not resolve, and resolution falls
        // through to the first staticpath that names a real file —
        // the RetroDECK shape, where retroarch is reached through
        // its component launcher, never by name.
        let dir = std::env::temp_dir().join(format!("play-emu-{}", staging_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let launcher = dir.join("component_launcher.sh");
        std::fs::write(&launcher, b"#!/bin/sh\n").unwrap();
        let defs = parse_systems(
            "<systemList><system><name>n64</name><extension>.z64</extension>\
             <command>%EMULATOR_TESTEMU% %ROM%</command>\
             </system></systemList>",
        );
        let mut rules = FindRules::default();
        rules.emulators.insert(
            "TESTEMU".to_string(),
            vec![
                (
                    "systempath".to_string(),
                    "macksie-no-such-binary".to_string(),
                ),
                (
                    "staticpath".to_string(),
                    launcher.to_string_lossy().to_string(),
                ),
            ],
        );
        let command = build_command(
            &defs[0],
            &rules,
            Path::new("/roms/n64/Test Kart.z64"),
            Path::new("/roms"),
        )
        .expect("the staticpath resolves");
        assert!(
            command.starts_with(&launcher.to_string_lossy().to_string()),
            "command: {command}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn inject_token_expands_to_the_librarys_inject_dir() {
        // The bundled Xbox command opens with
        // %INJECT%=%BASENAME%.esprefix — the token must expand or
        // the whole shelf dims on a word the desk does know.
        let defs = parse_systems(
            "<systemList><system><name>xbox</name><extension>.iso</extension>\
             <command>%INJECT%=%BASENAME%.esprefix emu -dvd_path %ROM%</command>\
             </system></systemList>",
        );
        let rules = FindRules::default();
        let command = build_command(
            &defs[0],
            &rules,
            Path::new("/library/roms/xbox/Game.iso"),
            Path::new("/library/roms"),
        )
        .expect("command builds");
        assert_eq!(
            command,
            "/library/ES-DE/inject='Game'.esprefix emu -dvd_path '/library/roms/xbox/Game.iso'"
        );
    }

    #[test]
    fn commented_rules_do_not_speak() {
        // RetroDECK ships its custom_systems rules as commented
        // examples; a parse that hears them invents emulators.
        let dir = std::env::temp_dir().join(format!("play-comments-{}", staging_id()));
        let custom = dir.join("ES-DE").join("custom_systems");
        std::fs::create_dir_all(&custom).unwrap();
        std::fs::write(
            custom.join("es_find_rules.xml"),
            "<ruleList><!-- <emulator name=\"COMMENTED_EMU\">\
             <rule type=\"systempath\"><entry>sh</entry></rule></emulator> -->\
             </ruleList>",
        )
        .unwrap();
        let rules = esde_find_rules(&dir);
        assert!(
            !rules.emulators.contains_key("COMMENTED_EMU"),
            "a commented emulator must not resolve"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    fn table_fixture() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("play-table-{}", staging_id()));
        std::fs::create_dir_all(dir.join("roms")).unwrap();
        let custom = dir.join("ES-DE").join("custom_systems");
        std::fs::create_dir_all(&custom).unwrap();
        std::fs::write(
            custom.join("es_systems.xml"),
            r#"<?xml version="1.0"?>
<systemList>
  <system>
    <name>pcgames</name>
    <fullname>PC Games</fullname>
    <extension>.sh .SH</extension>
    <command>%ENABLESHORTCUTS% %EMULATOR_OS-SHELL% %ROM%</command>
  </system>
  <system>
    <name>switch</name>
    <fullname>Nintendo Switch</fullname>
    <extension>.nsp .xci</extension>
    <command>/home/member/.local/bin/eden -f -g %ROM%</command>
  </system>
  <system>
    <name>gb</name>
    <fullname>Game Boy</fullname>
    <extension>.gb</extension>
    <command>%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/gambatte_libretro.so %ROM%</command>
  </system>
</systemList>"#,
        )
        .unwrap();
        dir
    }

    #[test]
    fn seed_preserves_every_custom_block() {
        // The Oct 9 lesson, as a test: the seed is a transcription
        // of the ES-DE files whole — the custom pcgames and switch
        // blocks stand in the table with their words intact, and
        // the standalone classes are routed direct while a bundled
        // family stays on RetroDECK.
        let root = table_fixture();
        let table = seed_table(&root);
        let pcgames = table.get("pcgames").expect("pcgames stands in the table");
        assert!(pcgames.extensions.contains(".sh"));
        assert!(pcgames.commands[0].contains("OS-SHELL"));
        assert_eq!(pcgames.route, "direct");
        let switch = table.get("switch").expect("switch stands in the table");
        assert_eq!(switch.route, "direct");
        assert!(switch.commands[0].contains("eden"));
        let gb = table.get("gb").expect("gb stands in the table");
        assert_eq!(gb.route, "retrodeck");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn table_is_seeded_once_then_owned() {
        use std::os::unix::fs::PermissionsExt;
        let root = table_fixture();
        let state = std::env::temp_dir().join(format!("play-table-state-{}", staging_id()));
        let store = PlayStore {
            root: Some(root.clone()),
            state_dir: Some(state.clone()),
            cache: Mutex::new(None),
        };
        let table = store.system_table().expect("table");
        assert!(table.get("pcgames").is_some());
        let file = state.join("play").join("systems.json");
        assert!(file.is_file(), "the seed wrote the table file");
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600,
            "the table file is 0600"
        );
        // The custom file changes behind the Core's back: the
        // owned table does NOT re-seed — the kingdom's data wins.
        let custom = root
            .join("ES-DE")
            .join("custom_systems")
            .join("es_systems.xml");
        let mut text = std::fs::read_to_string(&custom).unwrap();
        text = text.replace("<name>gb</name>", "<name>gbx</name>");
        std::fs::write(&custom, text).unwrap();
        let table = store.system_table().expect("table again");
        assert!(table.get("gb").is_some(), "the owned table stands");
        assert!(table.get("gbx").is_none(), "no silent re-seed");
        // The editing road's write lands and persists.
        let mut def = table.get("gb").unwrap().clone();
        def.route = "direct".to_string();
        let updated = store.update_system(def).unwrap();
        assert_eq!(updated.get("gb").unwrap().route, "direct");
        let reread = store.system_table().expect("table thrice");
        assert_eq!(reread.get("gb").unwrap().route, "direct");
        std::fs::remove_dir_all(&root).ok();
        std::fs::remove_dir_all(&state).ok();
    }

    #[test]
    fn resolver_shapes_per_class() {
        let installed = |id: &str| matches!(id, "info.cemu.Cemu" | "dev.eden_emu.eden");
        let rules = FindRules::default();
        let roms = Path::new("/library/roms");
        // PC games: the script is the launcher, spoken to bash on
        // the host — no sandbox anywhere in the shape.
        let dir = std::env::temp_dir().join(format!("play-plan-{}", staging_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("Portal 2.sh");
        std::fs::write(
            &script,
            "#!/bin/bash\nexec bash \"$HOME/launch-portal2.sh\"\n",
        )
        .unwrap();
        let pcgames = parse_systems(
            "<systemList><system><name>pcgames</name><extension>.sh</extension>\
             <command>%EMULATOR_OS-SHELL% %ROM%</command></system></systemList>",
        );
        match launch_plan(&pcgames[0], &rules, &script, roms, &installed).unwrap() {
            LaunchPlan::Direct(command) => {
                assert_eq!(command, format!("bash '{}'", script.to_string_lossy()))
            }
            other => panic!("pcgames must be direct, got {other:?}"),
        }
        // An ECWolf script naming /app/ paths keeps the sandbox.
        let wolf = dir.join("Wolfenstein 3D.sh");
        std::fs::write(
            &wolf,
            "#!/bin/bash\nexec /app/retrodeck/components/retroarch/bin/retroarch\n",
        )
        .unwrap();
        let mut shell_rules = FindRules::default();
        shell_rules.emulators.insert(
            "OS-SHELL".to_string(),
            vec![("systempath".to_string(), "sh".to_string())],
        );
        match launch_plan(&pcgames[0], &shell_rules, &wolf, roms, &installed).unwrap() {
            LaunchPlan::Retrodeck(_) => {}
            other => panic!("an /app/ script must stay retrodeck, got {other:?}"),
        }
        // Cemu standalone: the find rules cannot resolve CEMU on
        // the host, so the resolver names the installed flatpak.
        let wiiu = parse_systems(
            "<systemList><system><name>wiiu</name><extension>.wux</extension>\
             <command>%EMULATOR_CEMU% -g %ROM%</command></system></systemList>",
        );
        match launch_plan(
            &wiiu[0],
            &rules,
            Path::new("/library/roms/wiiu/Game.wux"),
            roms,
            &installed,
        )
        .unwrap()
        {
            LaunchPlan::Direct(command) => assert_eq!(
                command,
                "flatpak run info.cemu.Cemu -g '/library/roms/wiiu/Game.wux'"
            ),
            other => panic!("wiiu must be direct, got {other:?}"),
        }
        // Eden: the per-machine wrapper is spoken as its own host
        // act — the flatpak run.
        let switch = parse_systems(
            "<systemList><system><name>switch</name><extension>.nsp</extension>\
             <command>/home/member/.local/bin/eden -f -g %ROM%</command></system></systemList>",
        );
        if let Some(home) = home_dir()
            && home == Path::new("/home/member")
        {
            match launch_plan(
                &switch[0],
                &rules,
                Path::new("/library/roms/switch/Game.nsp"),
                roms,
                &installed,
            )
            .unwrap()
            {
                LaunchPlan::Direct(command) => assert_eq!(
                    command,
                    "flatpak run dev.eden_emu.eden -f -g '/library/roms/switch/Game.nsp'"
                ),
                other => panic!("switch must be direct, got {other:?}"),
            }
        }
        // A bundled family still resolves through RetroDECK.
        let gb = parse_systems(
            "<systemList><system><name>gb</name><extension>.gb</extension>\
             <command>%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/gambatte_libretro.so %ROM%</command></system></systemList>",
        );
        let mut ra_rules = FindRules::default();
        ra_rules.emulators.insert(
            "RETROARCH".to_string(),
            vec![("systempath".to_string(), "sh".to_string())],
        );
        ra_rules.core_paths.insert(
            "RETROARCH".to_string(),
            vec!["/var/config/retroarch/cores".to_string()],
        );
        match launch_plan(
            &gb[0],
            &ra_rules,
            Path::new("/library/roms/gb/Game.gb"),
            roms,
            &installed,
        )
        .unwrap()
        {
            LaunchPlan::Retrodeck(command) => {
                assert!(
                    command.contains("gambatte_libretro.so"),
                    "command: {command}"
                )
            }
            other => panic!("gb must stay retrodeck, got {other:?}"),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn detection_tells_shelves_apart() {
        // .gb belongs to one shelf in the fixture; .chd to several
        // in the real world — here only dreamcast claims it, so the
        // fixture proves the unambiguous path, and .zzz proves the
        // tray.
        let root = fixture_library();
        let state = std::env::temp_dir().join(format!("play-state-{}", staging_id()));
        let store = PlayStore {
            root: Some(root.clone()),
            state_dir: Some(state.clone()),
            cache: Mutex::new(None),
        };
        // The member's word shelves it: gb takes .gb in the
        // fixture's own definition, whatever else the host's
        // bundled definitions claim.
        let meta = store
            .begin_upload("Pocket Game.gb", Some(3), Some("gb"))
            .unwrap();
        store.append_chunk(&meta.id, 0, b"rom").unwrap();
        match store.complete_upload(&meta.id, None).unwrap() {
            CompleteOutcome::Shelved(system) => assert_eq!(system, "gb"),
            other => panic!("expected shelving, got {other:?}"),
        }
        assert!(
            root.join("roms")
                .join("gb")
                .join("Pocket Game.gb")
                .is_file()
        );

        // Detection alone, unambiguous: only the fixture's testboy
        // takes .tb, on any host.
        let meta = store.begin_upload("Solo.tb", Some(3), None).unwrap();
        store.append_chunk(&meta.id, 0, b"rom").unwrap();
        match store.complete_upload(&meta.id, None).unwrap() {
            CompleteOutcome::Shelved(system) => assert_eq!(system, "testboy"),
            other => panic!("expected shelving, got {other:?}"),
        }
        assert!(root.join("roms").join("testboy").join("Solo.tb").is_file());

        // Detection alone, ambiguous: gb and testboy both take
        // .gbx in the fixture (and more may join them on a real
        // desk) — the file waits in the tray rather than guess.
        let meta = store.begin_upload("Shared.gbx", Some(3), None).unwrap();
        store.append_chunk(&meta.id, 0, b"rom").unwrap();
        match store.complete_upload(&meta.id, None).unwrap() {
            CompleteOutcome::Tray { reason, .. } => {
                assert!(reason.contains("More than one shelf"), "reason: {reason}")
            }
            other => panic!("expected the tray, got {other:?}"),
        }
        store
            .tray_take_back(&store.tray_list()[0].id.clone())
            .unwrap();

        let meta = store.begin_upload("Mystery.zzz", Some(3), None).unwrap();
        store.append_chunk(&meta.id, 0, b"rom").unwrap();
        match store.complete_upload(&meta.id, None).unwrap() {
            CompleteOutcome::Tray { reason, .. } => assert!(reason.contains(".zzz")),
            other => panic!("expected the tray, got {other:?}"),
        }
        assert_eq!(store.tray_list().len(), 1);
        let tray_id = store.tray_list()[0].id.clone();
        store.tray_take_back(&tray_id).unwrap();
        assert!(store.tray_list().is_empty());
        std::fs::remove_dir_all(&root).ok();
        std::fs::remove_dir_all(&state).ok();
    }
}
