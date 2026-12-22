//! Sentry's event/clip engine and clip index (Phase 7, lane 6).
//!
//! The law this file carries out (plan §2, §5, §7):
//! - Nothing is ever written to the clip folder outside an event.
//!   The only continuous footage is the ~30 s tmpfs ring.
//! - An event copies the ring's pre-roll (the last two finished
//!   2-second segments) into a private staging directory, keeps
//!   copying finished segments while motion lasts, and on its end
//!   remuxes them (no re-encode) into one MP4 plus a poster JPEG,
//!   then records the event in the camera's `index.json`.
//! - Switching a camera off mid-event FINALISES and KEEPS the clip
//!   (decision D10): the member would have kept it, and Off must not
//!   silently throw evidence away.
//! - Ids in the index are the only handle a route ever takes: a
//!   request never supplies a path, and ids that are not plain
//!   `[A-Za-z0-9_-]` words are refused (no traversal).
//! - Directories are 0700, the index and the clips 0600.

use crate::camera_ingest::{finished_segments, ring_segments};
use crate::camera_motion::{Beat, Detector, MotionConfig, Tracker};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// The big-blob root: clips do NOT live in the small-JSON state dir.
/// `MACKSIE_SENTRY_DIR` overrides; an embedding host's base dir keeps
/// them in its own private `sentry/`; the standalone default is
/// `~/.local/share/macksie/sentry`.
pub fn clips_root(state_dir: Option<&Path>) -> PathBuf {
    if let Some(dir) = std::env::var_os("MACKSIE_SENTRY_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = state_dir {
        return dir.join("sentry");
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    home.join(".local/share/macksie/sentry")
}

/// A plain id word: no separators, no dots, bounded. The only shape
/// of id any path is ever built from.
pub fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    pub camera_id: String,
    pub started_at: u64,
    pub ended_at: u64,
    /// `motion` or `manual`.
    pub trigger: String,
    /// Paths relative to the camera's folder; never shown to a route.
    pub poster: Option<String>,
    pub clip: Option<String>,
    /// New events are KEPT by default (nothing is deleted behind the
    /// member's back); `pinned` clips are never aged away.
    #[serde(default = "yes")]
    pub kept: bool,
    #[serde(default)]
    pub pinned: bool,
    pub size_bytes: u64,
    /// Set when motion ran past the hard cap and the clip was split.
    #[serde(default)]
    pub linked_to: Option<String>,
    /// Finalised early because the camera was switched off mid-event.
    #[serde(default)]
    pub partial: bool,
}

fn yes() -> bool {
    true
}

/// Civil UTC parts of a unix time: (year, month, day, hour, min, sec).
pub fn utc_parts(unix: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (unix / 86_400) as i64;
    let secs = unix % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (
        y,
        m,
        d,
        (secs / 3600) as u32,
        (secs % 3600 / 60) as u32,
        (secs % 60) as u32,
    )
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn new_event_id() -> String {
    let mut bytes = [0u8; 6];
    getrandom::fill(&mut bytes).expect("randomness for event ids");
    format!(
        "ev-{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    )
}

fn private_dir(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
}

fn private_file(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

// ------------------------------------------------------------ clip store

/// The clips on disk and each camera's `index.json`.
pub struct ClipStore {
    pub root: PathBuf,
    lock: Mutex<()>,
}

impl ClipStore {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            lock: Mutex::new(()),
        }
    }

    /// `<root>/<camera-id>`, only for a plain-word id.
    pub fn camera_dir(&self, camera_id: &str) -> Option<PathBuf> {
        safe_id(camera_id).then(|| self.root.join(camera_id))
    }

    fn index_path(&self, camera_id: &str) -> Option<PathBuf> {
        self.camera_dir(camera_id).map(|d| d.join("index.json"))
    }

    fn read_index(&self, camera_id: &str) -> Vec<Event> {
        let Some(path) = self.index_path(camera_id) else {
            return Vec::new();
        };
        match crate::state_seal::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|error| {
                eprintln!(
                    "sentry: {} would not parse ({error}); rebuilding from the clip files",
                    path.display()
                );
                self.rebuild(camera_id)
            }),
            Err(_) => self.rebuild(camera_id),
        }
    }

    /// The index is the source of truth, but a lost one is rebuilt from
    /// the clip filenames (`HHMMSS-<event-id>.mp4` under `YYYY/MM/DD`),
    /// so a clip never becomes an orphan the member cannot reach.
    fn rebuild(&self, camera_id: &str) -> Vec<Event> {
        let Some(dir) = self.camera_dir(camera_id) else {
            return Vec::new();
        };
        let mut events = Vec::new();
        let walk = |p: &Path| -> Vec<PathBuf> {
            std::fs::read_dir(p)
                .map(|e| e.flatten().map(|e| e.path()).collect())
                .unwrap_or_default()
        };
        for year in walk(&dir.join("clips")) {
            for month in walk(&year) {
                for day in walk(&month) {
                    for file in walk(&day) {
                        let name = file
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let Some(stem) = name.strip_suffix(".mp4") else {
                            continue;
                        };
                        let Some((hms, id)) = stem.split_once('-') else {
                            continue;
                        };
                        if hms.len() != 6 || !safe_id(id) {
                            continue;
                        }
                        let parse = |p: &Path| {
                            p.file_name()
                                .and_then(|n| n.to_string_lossy().parse::<u32>().ok())
                        };
                        let (Some(y), Some(mo), Some(d)) =
                            (parse(&year), parse(&month), parse(&day))
                        else {
                            continue;
                        };
                        let t: u32 = hms.parse().unwrap_or(0);
                        let started = days_from_civil(i64::from(y), mo, d) as u64 * 86_400
                            + u64::from(t / 10_000 * 3600 + t / 100 % 100 * 60 + t % 100);
                        let rel = |p: &Path| {
                            p.strip_prefix(&dir)
                                .ok()
                                .map(|r| r.to_string_lossy().into_owned())
                        };
                        let poster = file.with_extension("jpg");
                        events.push(Event {
                            id: id.to_string(),
                            camera_id: camera_id.to_string(),
                            started_at: started,
                            ended_at: started,
                            trigger: "motion".into(),
                            poster: poster.is_file().then(|| rel(&poster)).flatten(),
                            clip: rel(&file),
                            kept: true,
                            pinned: false,
                            size_bytes: std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0),
                            linked_to: None,
                            partial: false,
                        });
                    }
                }
            }
        }
        events.sort_by_key(|e| e.started_at);
        events
    }

    fn write_index(&self, camera_id: &str, events: &[Event]) -> Result<(), String> {
        let path = self.index_path(camera_id).ok_or("bad camera id")?;
        if let Some(dir) = path.parent() {
            private_dir(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(events).map_err(|e| e.to_string())?;
        crate::paths::write_private_file_atomic(&path, text)
    }

    /// Events, newest first.
    pub fn list(&self, camera_id: &str) -> Vec<Event> {
        let _guard = self.lock.lock().expect("clip store lock");
        let mut events = self.read_index(camera_id);
        events.sort_by_key(|e| std::cmp::Reverse(e.started_at));
        events
    }

    pub fn get(&self, camera_id: &str, event_id: &str) -> Option<Event> {
        if !safe_id(event_id) {
            return None;
        }
        self.list(camera_id).into_iter().find(|e| e.id == event_id)
    }

    pub fn append(&self, event: Event) -> Result<(), String> {
        let _guard = self.lock.lock().expect("clip store lock");
        let mut events = self.read_index(&event.camera_id);
        events.retain(|e| e.id != event.id);
        events.push(event.clone());
        self.write_index(&event.camera_id, &events)
    }

    /// Read-modify-write one event under the store lock.
    pub fn update(
        &self,
        camera_id: &str,
        event_id: &str,
        change: impl FnOnce(&mut Event),
    ) -> Result<Option<Event>, String> {
        let _guard = self.lock.lock().expect("clip store lock");
        let mut events = self.read_index(camera_id);
        let Some(found) = events.iter_mut().find(|e| e.id == event_id) else {
            return Ok(None);
        };
        change(found);
        let updated = found.clone();
        self.write_index(camera_id, &events)?;
        Ok(Some(updated))
    }

    /// Resolve an event's clip or poster to a file under the camera's
    /// folder. The path comes from the INDEX, never from a request; and
    /// it is checked to stay inside the camera's folder.
    pub fn file_for(&self, camera_id: &str, event_id: &str, poster: bool) -> Option<PathBuf> {
        let event = self.get(camera_id, event_id)?;
        let rel = if poster { event.poster? } else { event.clip? };
        let dir = self.camera_dir(camera_id)?;
        let full = dir.join(&rel);
        let (canon_dir, canon_full) = (dir.canonicalize().ok()?, full.canonicalize().ok()?);
        canon_full.starts_with(&canon_dir).then_some(canon_full)
    }

    /// Really delete an event: the clip bytes, the poster, and the
    /// index entry, then fsync the directories. Returns whether the
    /// event existed.
    pub fn delete_event(&self, camera_id: &str, event_id: &str) -> Result<bool, String> {
        let _guard = self.lock.lock().expect("clip store lock");
        let mut events = self.read_index(camera_id);
        let Some(at) = events.iter().position(|e| e.id == event_id) else {
            return Ok(false);
        };
        let event = events.remove(at);
        if let Some(dir) = self.camera_dir(camera_id) {
            for rel in [event.clip.as_deref(), event.poster.as_deref()]
                .into_iter()
                .flatten()
            {
                let path = dir.join(rel);
                // Only ever a file inside this camera's folder.
                if path.starts_with(&dir) && !rel.contains("..") {
                    let _ = std::fs::remove_file(&path);
                    if let Some(parent) = path.parent() {
                        sync_dir(parent);
                        prune_empty_dirs(parent, &dir.join("clips"));
                    }
                }
            }
        }
        self.write_index(camera_id, &events)?;
        if let Some(dir) = self.camera_dir(camera_id) {
            sync_dir(&dir);
        }
        Ok(true)
    }

    /// Remove every clip and the index of one camera (the Remove dialog's
    /// "delete its clips too"). The camera's folder disappears.
    pub fn delete_camera(&self, camera_id: &str) -> Result<(), String> {
        let _guard = self.lock.lock().expect("clip store lock");
        if let Some(dir) = self.camera_dir(camera_id)
            && dir.exists()
        {
            std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
            sync_dir(&self.root);
        }
        Ok(())
    }
}

/// A removed camera whose clips the owner chose to KEEP. The clips stay
/// on disk and stay reachable by the same owner, and by no one else.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Archive {
    pub camera_id: String,
    pub owner: String,
    pub name: String,
    pub removed_at: u64,
}

impl ClipStore {
    pub fn archive(&self, archive: &Archive) -> Result<(), String> {
        let dir = self.camera_dir(&archive.camera_id).ok_or("bad camera id")?;
        if !dir.exists() {
            return Ok(()); // no clips were ever made: nothing to keep
        }
        let text = serde_json::to_string_pretty(archive).map_err(|e| e.to_string())?;
        crate::paths::write_private_file_atomic(&dir.join("archive.json"), text)
    }

    pub fn archive_of(&self, camera_id: &str) -> Option<Archive> {
        let dir = self.camera_dir(camera_id)?;
        serde_json::from_str(&crate::state_seal::read_to_string(dir.join("archive.json")).ok()?)
            .ok()
    }

    /// The owner's archived (removed-but-kept) cameras.
    pub fn archives_of(&self, owner: &str) -> Vec<Archive> {
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return Vec::new();
        };
        let mut found: Vec<Archive> = entries
            .flatten()
            .filter_map(|e| self.archive_of(&e.file_name().to_string_lossy()))
            .filter(|a| a.owner == owner)
            .collect();
        found.sort_by_key(|a| std::cmp::Reverse(a.removed_at));
        found
    }

    /// Total bytes the index says this camera's clips occupy.
    pub fn bytes_used(&self, camera_id: &str) -> u64 {
        self.list(camera_id).iter().map(|e| e.size_bytes).sum()
    }

    /// Apply the owner's auto-age policy. PINNED clips are never touched;
    /// with no policy set (the default) nothing is ever deleted. Returns
    /// how many clips were deleted.
    pub fn apply_retention(
        &self,
        camera_id: &str,
        policy: &crate::camera::Retention,
        now: u64,
    ) -> usize {
        let mut deleted = 0;
        if let Some(days) = policy.age_days {
            let cutoff = now.saturating_sub(u64::from(days) * 86_400);
            for event in self.list(camera_id) {
                if !event.pinned
                    && event.started_at < cutoff
                    && self.delete_event(camera_id, &event.id).unwrap_or(false)
                {
                    deleted += 1;
                }
            }
        }
        if let Some(gb) = policy.max_gb {
            let limit = u64::from(gb) * 1_000_000_000;
            // Oldest first; clips the owner un-kept go before kept ones.
            let mut candidates: Vec<Event> = self
                .list(camera_id)
                .into_iter()
                .filter(|e| !e.pinned)
                .collect();
            candidates.sort_by_key(|e| (e.kept, e.started_at));
            for event in candidates {
                if self.bytes_used(camera_id) <= limit {
                    break;
                }
                if self.delete_event(camera_id, &event.id).unwrap_or(false) {
                    deleted += 1;
                }
            }
        }
        deleted
    }
}

/// (free bytes, total bytes) of the filesystem holding `path`, via df.
pub fn disk_space(path: &Path) -> Option<(u64, u64)> {
    let mut probe = path;
    while !probe.exists() {
        probe = probe.parent()?;
    }
    let out = Command::new("df")
        .args(["-B1", "--output=avail,size"])
        .arg(probe)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    parse_df(&String::from_utf8_lossy(&out.stdout))
}

pub fn parse_df(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().nth(1)?;
    let mut fields = line.split_whitespace();
    Some((fields.next()?.parse().ok()?, fields.next()?.parse().ok()?))
}

/// Warn (never silently delete) when the disk is under 10 % free.
pub fn disk_note(root: &Path) -> serde_json::Value {
    match disk_space(root) {
        Some((free, total)) if total > 0 => {
            let low = free.saturating_mul(10) < total;
            serde_json::json!({
                "free_bytes": free,
                "total_bytes": total,
                "low": low,
                "warning": low.then_some("The disk holding your clips is almost full. Delete clips you do not need, or make room — Sentry will not delete anything on its own unless you turn on a rule."),
            })
        }
        _ => serde_json::json!({ "low": false }),
    }
}

fn sync_dir(path: &Path) {
    if let Ok(dir) = std::fs::File::open(path) {
        let _ = dir.sync_all();
    }
}

fn prune_empty_dirs(mut from: &Path, stop_at: &Path) {
    while from != stop_at && from.starts_with(stop_at) {
        if std::fs::remove_dir(from).is_err() {
            break;
        }
        match from.parent() {
            Some(p) => from = p,
            None => break,
        }
    }
}

/// Days since 1970-01-01 for a civil date (Hinnant).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = i64::from((m + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

// ------------------------------------------------------------ finalising

#[derive(Serialize, Deserialize)]
struct StagingMeta {
    id: String,
    started_at: u64,
    trigger: String,
    linked_to: Option<String>,
}

fn run_ffmpeg(args: &[&str], cwd_free: bool) -> bool {
    let _ = cwd_free;
    Command::new("ffmpeg")
        .args(["-hide_banner", "-nostdin", "-loglevel", "error", "-y"])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Remux the staged segments into one MP4 + poster and index it.
/// `Err` when ffmpeg could not make a clip (nothing is indexed).
fn finalise(
    store: &ClipStore,
    camera_id: &str,
    staging: &Path,
    meta: &StagingMeta,
    ended_at: u64,
    partial: bool,
) -> Result<Event, String> {
    let mut segments: Vec<PathBuf> = std::fs::read_dir(staging)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ts"))
        .collect();
    segments.sort();
    if segments.is_empty() {
        return Err("no footage staged".into());
    }
    let camera_dir = store.camera_dir(camera_id).ok_or("bad camera id")?;
    let (y, mo, d, h, mi, s) = utc_parts(meta.started_at);
    let rel_dir = format!("clips/{y:04}/{mo:02}/{d:02}");
    let stem = format!("{h:02}{mi:02}{s:02}-{}", meta.id);
    let out_dir = camera_dir.join(&rel_dir);
    private_dir(&out_dir).map_err(|e| e.to_string())?;
    let list = staging.join("list.txt");
    {
        let mut file = std::fs::File::create(&list).map_err(|e| e.to_string())?;
        for segment in &segments {
            writeln!(
                file,
                "file '{}'",
                segment.display().to_string().replace('\'', "'\\''")
            )
            .map_err(|e| e.to_string())?;
        }
    }
    let clip_path = out_dir.join(format!("{stem}.mp4"));
    let ok = run_ffmpeg(
        &[
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
            &list.to_string_lossy(),
            "-c",
            "copy",
            "-movflags",
            "+faststart",
            &clip_path.to_string_lossy(),
        ],
        true,
    );
    if !ok || !clip_path.is_file() {
        let _ = std::fs::remove_file(&clip_path);
        return Err("ffmpeg could not remux the clip".into());
    }
    private_file(&clip_path);
    let poster_path = out_dir.join(format!("{stem}.jpg"));
    for seek in ["5", "1", "0"] {
        let _ = std::fs::remove_file(&poster_path);
        run_ffmpeg(
            &[
                "-ss",
                seek,
                "-i",
                &clip_path.to_string_lossy(),
                "-frames:v",
                "1",
                "-vf",
                "scale=320:-2",
                "-q:v",
                "5",
                &poster_path.to_string_lossy(),
            ],
            true,
        );
        if poster_path
            .metadata()
            .map(|m| m.len() > 100)
            .unwrap_or(false)
        {
            break;
        }
    }
    let has_poster = poster_path.is_file();
    if has_poster {
        private_file(&poster_path);
    }
    let size = clip_path.metadata().map(|m| m.len()).unwrap_or(0)
        + if has_poster {
            poster_path.metadata().map(|m| m.len()).unwrap_or(0)
        } else {
            0
        };
    let event = Event {
        id: meta.id.clone(),
        camera_id: camera_id.to_string(),
        started_at: meta.started_at,
        ended_at: ended_at.max(meta.started_at),
        trigger: meta.trigger.clone(),
        poster: has_poster.then(|| format!("{rel_dir}/{stem}.jpg")),
        clip: Some(format!("{rel_dir}/{stem}.mp4")),
        kept: true,
        pinned: false,
        size_bytes: size,
        linked_to: meta.linked_to.clone(),
        partial,
    };
    store.append(event.clone())?;
    let _ = std::fs::remove_dir_all(staging);
    Ok(event)
}

// ---------------------------------------------------------------- engine

struct Active {
    meta: StagingMeta,
    staging: PathBuf,
    copied_upto: Option<u64>,
}

struct Inner {
    detector: Detector,
    tracker: Tracker,
    event: Option<Active>,
}

struct Session {
    camera_id: String,
    ring_dir: PathBuf,
    store: Arc<ClipStore>,
    active: AtomicBool,
    inner: Mutex<Inner>,
    pending: Arc<Mutex<Vec<JoinHandle<()>>>>,
}

/// One detector + tracker + recorder per watched camera.
pub struct ClipEngine {
    pub store: Arc<ClipStore>,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    pending: Arc<Mutex<Vec<JoinHandle<()>>>>,
}

fn copy_file(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::copy(from, to)?;
    private_file(to);
    Ok(())
}

impl Session {
    fn staging_root(&self) -> Option<PathBuf> {
        self.store
            .camera_dir(&self.camera_id)
            .map(|d| d.join(".staging"))
    }

    fn begin_event(&self, inner: &mut Inner, linked_to: Option<String>, trigger: &str) {
        let Some(root) = self.staging_root() else {
            return;
        };
        let meta = StagingMeta {
            id: new_event_id(),
            started_at: unix_now(),
            trigger: trigger.to_string(),
            linked_to,
        };
        let staging = root.join(&meta.id);
        if private_dir(&staging).is_err() {
            return;
        }
        let mut active = Active {
            meta,
            staging,
            copied_upto: None,
        };
        // Pre-roll: the last two finished segments (~4 s) before now.
        let finished = finished_segments(&self.ring_dir);
        let from = finished.len().saturating_sub(2);
        for (seq, path) in &finished[from..] {
            if copy_file(path, &active.staging.join(format!("{seq:010}.ts"))).is_ok() {
                active.copied_upto = Some(*seq);
            }
        }
        // Remember what we are recording, in case the Core dies mid-event.
        if let Ok(text) = serde_json::to_string(&active.meta) {
            let _ = std::fs::write(active.staging.join("meta.json"), text);
        }
        // Segments that finished before the pre-roll window are not copied.
        if active.copied_upto.is_none() {
            active.copied_upto = finished.last().map(|(s, _)| *s);
        }
        inner.event = Some(active);
    }

    fn copy_new(&self, active: &mut Active, include_unfinished: bool) {
        let list = if include_unfinished {
            ring_segments(&self.ring_dir)
        } else {
            finished_segments(&self.ring_dir)
        };
        for (seq, path) in list {
            if active.copied_upto.is_some_and(|c| seq <= c) {
                continue;
            }
            if copy_file(&path, &active.staging.join(format!("{seq:010}.ts"))).is_ok() {
                active.copied_upto = Some(seq);
            }
        }
    }

    fn end_event(&self, inner: &mut Inner, partial: bool, background: bool) {
        let Some(mut active) = inner.event.take() else {
            return;
        };
        self.copy_new(&mut active, partial);
        let store = self.store.clone();
        let camera_id = self.camera_id.clone();
        let job = move || {
            let ended = unix_now();
            if let Err(error) = finalise(
                &store,
                &camera_id,
                &active.staging,
                &active.meta,
                ended,
                partial,
            ) {
                eprintln!("sentry: could not finish a clip for {camera_id}: {error}");
                let _ = std::fs::remove_dir_all(&active.staging);
            }
        };
        if background {
            let handle = std::thread::spawn(job);
            let mut pending = self.pending.lock().expect("pending clips");
            pending.retain(|h| !h.is_finished());
            pending.push(handle);
        } else {
            job();
        }
    }

    fn on_frame(&self, frame: &[u8]) {
        if !self.active.load(Ordering::SeqCst) {
            return;
        }
        let mut inner = self.inner.lock().expect("session lock");
        if !self.active.load(Ordering::SeqCst) {
            return;
        }
        let sample = inner.detector.feed(frame);
        let beat = inner.tracker.step(sample);
        if inner.event.is_some() {
            let mut active = inner.event.take().expect("checked");
            self.copy_new(&mut active, false);
            inner.event = Some(active);
        }
        match beat {
            Beat::Nothing => {}
            Beat::Start => self.begin_event(&mut inner, None, "motion"),
            Beat::End => self.end_event(&mut inner, false, true),
            Beat::Split => {
                let previous = inner.event.as_ref().map(|a| a.meta.id.clone());
                self.end_event(&mut inner, false, true);
                self.begin_event(&mut inner, previous, "motion");
            }
        }
    }
}

impl ClipEngine {
    pub fn new(store: Arc<ClipStore>) -> Self {
        let engine = Self {
            store,
            sessions: Mutex::new(HashMap::new()),
            pending: Arc::new(Mutex::new(Vec::new())),
        };
        engine.recover_staging();
        engine
    }

    /// A Core that died mid-event leaves staged footage: finalise it as
    /// a partial clip and keep it (the same rule as Off mid-event).
    fn recover_staging(&self) {
        let Ok(cameras) = std::fs::read_dir(&self.store.root) else {
            return;
        };
        for camera in cameras.flatten() {
            let camera_id = camera.file_name().to_string_lossy().into_owned();
            if !safe_id(&camera_id) {
                continue;
            }
            let Ok(events) = std::fs::read_dir(camera.path().join(".staging")) else {
                continue;
            };
            for staged in events.flatten() {
                let dir = staged.path();
                let meta = crate::state_seal::read_to_string(dir.join("meta.json"))
                    .ok()
                    .and_then(|t| serde_json::from_str::<StagingMeta>(&t).ok());
                match meta {
                    Some(meta) if safe_id(&meta.id) => {
                        let ended = unix_now();
                        if finalise(&self.store, &camera_id, &dir, &meta, ended, true).is_err() {
                            let _ = std::fs::remove_dir_all(&dir);
                        }
                    }
                    _ => {
                        let _ = std::fs::remove_dir_all(&dir);
                    }
                }
            }
            let _ = std::fs::remove_dir(camera.path().join(".staging"));
        }
    }

    /// Begin recording events for a camera that has just gone live.
    /// The returned sink receives every gray motion frame.
    pub fn begin(
        &self,
        camera_id: &str,
        ring_dir: &Path,
        config: MotionConfig,
    ) -> crate::camera_ingest::FrameSink {
        let session = Arc::new(Session {
            camera_id: camera_id.to_string(),
            ring_dir: ring_dir.to_path_buf(),
            store: self.store.clone(),
            active: AtomicBool::new(true),
            inner: Mutex::new(Inner {
                detector: Detector::new(config.clone()),
                tracker: Tracker::new(config),
                event: None,
            }),
            pending: self.pending.clone(),
        });
        self.sessions
            .lock()
            .expect("sessions")
            .insert(camera_id.to_string(), session.clone());
        Arc::new(move |frame: &[u8]| session.on_frame(frame))
    }

    pub fn update_config(&self, camera_id: &str, config: MotionConfig) {
        if let Some(session) = self.sessions.lock().expect("sessions").get(camera_id) {
            let mut inner = session.inner.lock().expect("session lock");
            inner.detector.set_config(config.clone());
            inner.tracker.set_config(config);
        }
    }

    pub fn is_recording(&self, camera_id: &str) -> bool {
        self.sessions
            .lock()
            .expect("sessions")
            .get(camera_id)
            .is_some_and(|s| s.inner.lock().expect("session lock").event.is_some())
    }

    /// The camera is going off (or away): no more frames are accepted,
    /// and an event in progress is FINALISED AND KEPT. Returns once the
    /// clip is on disk. Must run before the ring is wiped.
    pub fn stop_camera(&self, camera_id: &str) {
        let session = self.sessions.lock().expect("sessions").remove(camera_id);
        if let Some(session) = session {
            let mut inner = session.inner.lock().expect("session lock");
            session.active.store(false, Ordering::SeqCst);
            inner.tracker.abort();
            session.end_event(&mut inner, true, false);
        }
        self.flush();
    }

    pub fn stop_all(&self) {
        let ids: Vec<String> = self
            .sessions
            .lock()
            .expect("sessions")
            .keys()
            .cloned()
            .collect();
        for id in ids {
            self.stop_camera(&id);
        }
        self.flush();
    }

    /// Wait for background clip finalisers.
    pub fn flush(&self) {
        let handles: Vec<JoinHandle<()>> =
            std::mem::take(&mut *self.pending.lock().expect("pending clips"));
        for handle in handles {
            let _ = handle.join();
        }
    }

    /// "Save the last 30 seconds": the member's own hand pulling from the
    /// ring. Only while the camera is live.
    pub fn save_last(&self, camera_id: &str) -> Result<Event, String> {
        let session = self
            .sessions
            .lock()
            .expect("sessions")
            .get(camera_id)
            .cloned()
            .ok_or("That camera is not being watched.")?;
        let root = session.staging_root().ok_or("bad camera id")?;
        let meta = StagingMeta {
            id: new_event_id(),
            started_at: unix_now(),
            trigger: "manual".into(),
            linked_to: None,
        };
        let staging = root.join(&meta.id);
        private_dir(&staging).map_err(|e| e.to_string())?;
        let segments = finished_segments(&session.ring_dir);
        if segments.is_empty() {
            let _ = std::fs::remove_dir_all(&staging);
            return Err("There is no footage to save yet.".into());
        }
        for (seq, path) in &segments {
            copy_file(path, &staging.join(format!("{seq:010}.ts"))).map_err(|e| e.to_string())?;
        }
        let started = meta.started_at;
        let result = finalise(
            &self.store,
            camera_id,
            &staging,
            &StagingMeta {
                started_at: started,
                ..meta
            },
            started,
            false,
        );
        if result.is_err() {
            let _ = std::fs::remove_dir_all(&staging);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(camera: &str, id: &str, at: u64) -> Event {
        Event {
            id: id.into(),
            camera_id: camera.into(),
            started_at: at,
            ended_at: at + 10,
            trigger: "motion".into(),
            poster: None,
            clip: None,
            kept: true,
            pinned: false,
            size_bytes: 1,
            linked_to: None,
            partial: false,
        }
    }

    #[test]
    fn delete_really_unlinks_bytes_poster_and_index_and_pins_survive_retention() {
        let dir = tempfile::tempdir().expect("dir");
        let store = ClipStore::new(dir.path().to_path_buf());
        let day = dir.path().join("cam-a/clips/2026/01/02");
        std::fs::create_dir_all(&day).unwrap();
        let mut ids = Vec::new();
        for (n, at) in [(1u32, 1_000u64), (2, 2_000), (3, 3_000)] {
            std::fs::write(day.join(format!("00000{n}-ev-{n}.mp4")), vec![7u8; 1000]).unwrap();
            std::fs::write(day.join(format!("00000{n}-ev-{n}.jpg")), vec![8u8; 10]).unwrap();
            let mut e = event("cam-a", &format!("ev-{n}"), at);
            e.clip = Some(format!("clips/2026/01/02/00000{n}-ev-{n}.mp4"));
            e.poster = Some(format!("clips/2026/01/02/00000{n}-ev-{n}.jpg"));
            e.size_bytes = 1010;
            store.append(e).unwrap();
            ids.push(format!("ev-{n}"));
        }
        // No policy: nothing is deleted, ever.
        assert_eq!(
            store.apply_retention("cam-a", &crate::camera::Retention::default(), 10_000_000),
            0
        );
        assert_eq!(store.list("cam-a").len(), 3);
        // Pin the oldest; age everything older than a day: the pin survives.
        store.update("cam-a", "ev-1", |e| e.pinned = true).unwrap();
        let policy = crate::camera::Retention {
            age_days: Some(1),
            max_gb: None,
        };
        assert_eq!(
            store.apply_retention("cam-a", &policy, 3_000 + 86_400 * 2),
            2
        );
        let left: Vec<String> = store.list("cam-a").into_iter().map(|e| e.id).collect();
        assert_eq!(left, vec!["ev-1"]);
        assert!(day.join("000001-ev-1.mp4").exists());
        // Bytes, poster and index entry are gone for the others.
        for n in [2, 3] {
            assert!(!day.join(format!("00000{n}-ev-{n}.mp4")).exists());
            assert!(!day.join(format!("00000{n}-ev-{n}.jpg")).exists());
        }
        let index = crate::state_seal::read_to_string(dir.path().join("cam-a/index.json")).unwrap();
        assert!(!index.contains("ev-2") && !index.contains("ev-3"));
        // An explicit delete of the pinned one empties the day directory too.
        assert!(store.delete_event("cam-a", "ev-1").unwrap());
        assert!(
            !dir.path().join("cam-a/clips").exists()
                || std::fs::read_dir(dir.path().join("cam-a/clips"))
                    .unwrap()
                    .count()
                    == 0
        );
        assert!(
            !store.delete_event("cam-a", "ev-1").unwrap(),
            "already gone"
        );
    }

    #[test]
    fn size_cap_deletes_oldest_unpinned_first_and_unkept_before_kept() {
        let dir = tempfile::tempdir().expect("dir");
        let store = ClipStore::new(dir.path().to_path_buf());
        for (id, at, kept, pinned) in [
            ("ev-a", 100u64, true, false),
            ("ev-b", 200, false, false),
            ("ev-c", 300, true, true),
            ("ev-d", 400, true, false),
        ] {
            let mut e = event("cam-a", id, at);
            e.size_bytes = 600_000_000;
            e.kept = kept;
            e.pinned = pinned;
            store.append(e).unwrap();
        }
        // 4 x 0.6 GB = 2.4 GB; cap 1 GB: ev-b (un-kept) goes first, then the oldest kept ev-a, then ev-d.
        let policy = crate::camera::Retention {
            age_days: None,
            max_gb: Some(1),
        };
        store.apply_retention("cam-a", &policy, 1_000);
        let left: Vec<String> = store.list("cam-a").into_iter().map(|e| e.id).collect();
        assert_eq!(left, vec!["ev-c"], "only the pinned clip is safe");
    }

    #[test]
    fn archives_belong_to_their_owner_and_df_parses() {
        let dir = tempfile::tempdir().expect("dir");
        let store = ClipStore::new(dir.path().to_path_buf());
        std::fs::create_dir_all(dir.path().join("cam-a")).unwrap();
        store
            .archive(&Archive {
                camera_id: "cam-a".into(),
                owner: "knight".into(),
                name: "Porch".into(),
                removed_at: 5,
            })
            .unwrap();
        assert_eq!(store.archives_of("knight").len(), 1);
        assert!(store.archives_of("dame").is_empty());
        assert_eq!(
            parse_df("     Avail      1B-blocks\n 12345678  98765432\n"),
            Some((12_345_678, 98_765_432))
        );
        assert_eq!(parse_df("garbage"), None);
        assert_eq!(
            disk_note(Path::new("/definitely/not/here/yet"))["low"].is_boolean(),
            true
        );
    }

    #[test]
    fn ids_are_plain_words_only() {
        assert!(safe_id("cam-AbC_123"));
        for bad in [
            "",
            "..",
            "../x",
            "a/b",
            "a\\b",
            "a.b",
            "a b",
            "ev-\u{e9}",
            &"x".repeat(65),
        ] {
            assert!(!safe_id(bad), "{bad:?} must be refused");
        }
    }

    #[test]
    fn the_index_round_trips_lists_newest_first_and_is_0600() {
        let dir = tempfile::tempdir().expect("dir");
        let store = ClipStore::new(dir.path().to_path_buf());
        store.append(event("cam-a", "ev-1", 100)).unwrap();
        store.append(event("cam-a", "ev-2", 200)).unwrap();
        let ids: Vec<String> = store.list("cam-a").into_iter().map(|e| e.id).collect();
        assert_eq!(ids, vec!["ev-2", "ev-1"]);
        assert!(store.list("cam-b").is_empty());
        assert!(store.get("cam-a", "../ev-1").is_none());
        use std::os::unix::fs::PermissionsExt;
        let index = dir.path().join("cam-a/index.json");
        assert_eq!(
            index.metadata().unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            dir.path()
                .join("cam-a")
                .metadata()
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        // An unsafe camera id never touches the filesystem.
        assert!(store.camera_dir("../etc").is_none());
        assert!(store.append(event("../etc", "ev-9", 1)).is_err());
    }

    #[test]
    fn a_lost_index_is_rebuilt_from_the_clip_filenames() {
        let dir = tempfile::tempdir().expect("dir");
        let store = ClipStore::new(dir.path().to_path_buf());
        let day = dir.path().join("cam-a/clips/2026/12/09");
        std::fs::create_dir_all(&day).unwrap();
        std::fs::write(day.join("143502-ev-abc123.mp4"), b"mp4").unwrap();
        std::fs::write(day.join("143502-ev-abc123.jpg"), b"jpg").unwrap();
        std::fs::write(day.join("junk.txt"), b"x").unwrap();
        let events = store.list("cam-a");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].id, "ev-abc123");
        assert_eq!(utc_parts(events[0].started_at), (2026, 12, 9, 14, 35, 2));
        assert!(events[0].poster.is_some() && events[0].kept);
    }

    #[test]
    fn utc_parts_and_the_inverse_agree() {
        assert_eq!(utc_parts(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(utc_parts(1_700_000_000), (2023, 11, 14, 22, 13, 20));
        assert_eq!(
            days_from_civil(2023, 11, 14) as u64 * 86_400 + 22 * 3600 + 13 * 60 + 20,
            1_700_000_000
        );
    }

    #[test]
    fn clips_root_never_lands_in_the_small_json_state_dir_by_default() {
        if std::env::var_os("MACKSIE_SENTRY_DIR").is_none() {
            assert!(clips_root(None).ends_with(".local/share/macksie/sentry"));
            assert_eq!(
                clips_root(Some(Path::new("/x/state"))),
                PathBuf::from("/x/state/sentry")
            );
        }
    }
}
