//! Sentry ingest (Phase 7, lane 3): one supervised ffmpeg per
//! watched camera.
//!
//! The law this file carries out (plan §1 and §5):
//! - Ingest runs ONLY while the owner's watching switch stands on.
//!   Turning it off kills the ffmpeg child and does not return
//!   until the process is confirmed gone; the ring buffer and the
//!   snapshot are wiped in the same call.
//! - The ring buffer (the only continuous footage, ~30 s) lives
//!   on tmpfs (`$XDG_RUNTIME_DIR`), never in the clip folder. It
//!   is wiped on off, on restart of a run, on Core start and on
//!   Core exit.
//! - Audio is dropped (`-an`) unless that camera's own audio
//!   switch is on.
//! - The camera's password reaches ffmpeg only inside its `-i`
//!   address and is redacted from every line of ffmpeg's stderr
//!   before it is kept or shown. (Accepted v1 risk, written in
//!   the plan: argv is visible to the same user's other
//!   processes on this machine.)
//!
//! The supervisor talks to an `IngestDriver`, so the store/route
//! tests need no ffmpeg (a fake driver stands in) and a go2rtc-
//! class driver could replace `FfmpegDriver` later.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The motion pipe's frame: gray, 160x90, 5 frames a second.
pub const MOTION_W: usize = 160;
pub const MOTION_H: usize = 90;
pub const MOTION_FRAME_BYTES: usize = MOTION_W * MOTION_H;
pub const SEGMENT_SECONDS: u64 = 2;
/// Segments kept in the ring (≈30 s of pre-roll and live view).
pub const RING_SEGMENTS: usize = 15;

pub const FFMPEG_MISSING_WORDS: &str = "Sentry needs the free program ffmpeg to watch a camera, and it is not installed on this computer. Install ffmpeg, then turn watching on again.";

/// Is ffmpeg here? Ok(version line) or the plain-words absence.
pub fn detect_ffmpeg() -> Result<String, String> {
    match Command::new("ffmpeg")
        .arg("-version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        Ok(output) if output.status.success() => Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .next()
            .unwrap_or("ffmpeg")
            .to_string()),
        _ => Err(FFMPEG_MISSING_WORDS.to_string()),
    }
}

/// Which H.264 encoder this ffmpeg has (only needed when a camera
/// speaks MJPEG over HTTP and the ring must hold H.264).
fn h264_encoder() -> &'static str {
    static CHOICE: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    CHOICE.get_or_init(|| {
        let listing = Command::new("ffmpeg")
            .args(["-hide_banner", "-encoders"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        if listing.contains("libx264") {
            "libx264"
        } else if listing.contains("libopenh264") {
            "libopenh264"
        } else {
            "h264"
        }
    })
}

// ---------------------------------------------------------------- paths

/// The ring root for one Core: tmpfs only. `$XDG_RUNTIME_DIR` when
/// it is there, else `/dev/shm`, else the OS temp dir (last resort,
/// still wiped on start/exit). One subdirectory per state dir, so
/// two Cores on one machine never share or wipe each other's ring.
pub fn ring_root(state_dir: Option<&Path>) -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(|| Some(PathBuf::from("/dev/shm")).filter(|p| p.is_dir()))
        .unwrap_or_else(std::env::temp_dir);
    let tag = {
        let seed = state_dir
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "default".to_string());
        let hash = blake3::hash(seed.as_bytes());
        hash.to_hex()[..10].to_string()
    };
    base.join(format!("macksie-sentry-{tag}"))
}

fn private_dir(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
}

/// Remove everything inside a directory (the directory stays).
pub fn wipe_dir_contents(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let _ = std::fs::remove_dir_all(&path);
            } else {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}

/// Wipe a whole ring root (Core start and exit).
pub fn wipe_ring_root(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
}

/// The ring segments on disk, oldest first, as (sequence, path).
/// The newest file may still be being written; callers that need
/// finished segments use `finished_segments`.
pub fn ring_segments(ring_dir: &Path) -> Vec<(u64, PathBuf)> {
    let mut found: Vec<(u64, PathBuf)> = std::fs::read_dir(ring_dir)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let number = name.strip_prefix("seg-")?.strip_suffix(".ts")?;
                    Some((number.parse::<u64>().ok()?, entry.path()))
                })
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    found
}

/// Segments ffmpeg has finished (all but the newest).
pub fn finished_segments(ring_dir: &Path) -> Vec<(u64, PathBuf)> {
    let mut all = ring_segments(ring_dir);
    all.pop();
    all
}

/// Keep the ring bounded: delete all but the newest `keep` segments.
pub fn prune_ring(ring_dir: &Path, keep: usize) {
    let all = ring_segments(ring_dir);
    if all.len() > keep {
        for (_, path) in &all[..all.len() - keep] {
            let _ = std::fs::remove_file(path);
        }
    }
}

// ------------------------------------------------------------ redaction

fn percent_encode_userinfo(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Put the camera's credentials into its address — for ffmpeg's
/// argv only; the result must never be stored, shown or logged.
pub fn address_with_credentials(
    url: &str,
    username: Option<&str>,
    password: Option<&str>,
) -> String {
    let Some(user) = username.filter(|u| !u.is_empty()) else {
        return url.to_string();
    };
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let userinfo = match password.filter(|p| !p.is_empty()) {
        Some(pass) => format!(
            "{}:{}",
            percent_encode_userinfo(user),
            percent_encode_userinfo(pass)
        ),
        None => percent_encode_userinfo(user),
    };
    format!("{scheme}://{userinfo}@{rest}")
}

/// Strip every secret from a line before it is kept or shown: the
/// password itself (raw and percent-encoded) and any `://user:pass@`
/// userinfo, whatever it is.
pub fn redact(line: &str, secrets: &[String]) -> String {
    let mut text = line.to_string();
    for secret in secrets.iter().filter(|s| s.len() >= 3) {
        text = text.replace(secret.as_str(), "•••");
        text = text.replace(&percent_encode_userinfo(secret), "•••");
    }
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("://") {
        out.push_str(&rest[..at + 3]);
        let after = &rest[at + 3..];
        let authority_end = after
            .find(|c: char| c == '/' || c.is_whitespace() || c == '"' || c == '\'')
            .unwrap_or(after.len());
        match after[..authority_end].rfind('@') {
            Some(i) => {
                out.push_str("•••@");
                rest = &after[i + 1..];
            }
            None => rest = after,
        }
    }
    out.push_str(rest);
    out
}

/// Turn ffmpeg's English into a sentence the member can act on.
pub fn plain_words(stderr_tail: &[String]) -> String {
    let all = stderr_tail.join(" ").to_lowercase();
    if all.contains("401") || all.contains("unauthorized") || all.contains("authentication") {
        "The camera did not accept the name and password.".to_string()
    } else if all.contains("connection refused") {
        "The camera refused the connection — check its address and that its stream is switched on."
            .to_string()
    } else if all.contains("timed out")
        || all.contains("no route")
        || all.contains("unreachable")
        || all.contains("network is down")
    {
        "The camera could not be reached on the network.".to_string()
    } else if all.contains("404") || all.contains("not found") {
        "The camera has no stream at that address.".to_string()
    } else if all.contains("invalid data") || all.contains("could not find codec") {
        "The camera answered, but not with a picture Sentry can read.".to_string()
    } else {
        "The camera stopped sending; Sentry will try again.".to_string()
    }
}

// --------------------------------------------------------------- driver

/// Everything a driver needs to ingest one camera.
#[derive(Clone)]
pub struct IngestSpec {
    pub camera_id: String,
    pub main_url: String,
    pub sub_url: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub audio: bool,
    pub ring_dir: PathBuf,
    pub snapshot_path: PathBuf,
}

impl std::fmt::Debug for IngestSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IngestSpec")
            .field("camera_id", &self.camera_id)
            .field("audio", &self.audio)
            .finish_non_exhaustive()
    }
}

/// Receives each gray motion frame (160x90 bytes).
pub type FrameSink = Arc<dyn Fn(&[u8]) + Send + Sync>;

/// One running ingest.
pub trait IngestRun: Send {
    fn pid(&self) -> Option<u32>;
    /// `Some(plain-words reason)` once the run has ended by itself.
    fn exited(&mut self) -> Option<String>;
    /// Has the run produced a first picture?
    fn is_live(&self) -> bool;
    /// Kill and confirm exit. Returns only when the process is
    /// reaped (or never was).
    fn stop(&mut self) -> Result<(), String>;
}

pub trait IngestDriver: Send + Sync {
    fn start(&self, spec: &IngestSpec, sink: FrameSink) -> Result<Box<dyn IngestRun>, String>;
}

pub struct FfmpegDriver;

fn push(args: &mut Vec<String>, items: &[&str]) {
    args.extend(items.iter().map(|s| s.to_string()));
}

/// The ffmpeg arguments for one camera (pure, so tests can read
/// them): one process, three outputs — the ring (video copied,
/// audio dropped unless asked for), the gray motion pipe, and a
/// refreshed snapshot.
pub fn ffmpeg_args(spec: &IngestSpec) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    push(&mut a, &["-hide_banner", "-nostdin", "-loglevel", "error"]);
    let main = address_with_credentials(
        &spec.main_url,
        spec.username.as_deref(),
        spec.password.as_deref(),
    );
    let inputs: Vec<(String, bool)> = {
        let mut v = vec![(main, spec.main_url.starts_with("rtsp"))];
        if let Some(sub) = &spec.sub_url {
            v.push((
                address_with_credentials(sub, spec.username.as_deref(), spec.password.as_deref()),
                sub.starts_with("rtsp"),
            ));
        }
        v
    };
    for (url, is_rtsp) in &inputs {
        if *is_rtsp {
            // TCP, and a socket timeout so a dead camera never hangs us.
            push(&mut a, &["-rtsp_transport", "tcp", "-timeout", "8000000"]);
        } else {
            push(&mut a, &["-rw_timeout", "8000000"]);
        }
        a.push("-i".to_string());
        a.push(url.clone());
    }
    let sub_index = if inputs.len() > 1 { "1" } else { "0" };
    let map_sub = format!("{sub_index}:v:0");
    let main_is_rtsp = spec.main_url.starts_with("rtsp");

    // Output 1: the ring (main stream).
    push(&mut a, &["-map", "0:v:0"]);
    if main_is_rtsp {
        push(&mut a, &["-c:v", "copy"]);
    } else {
        // An HTTP (MJPEG) camera has no H.264: the ring must hold it.
        push(
            &mut a,
            &[
                "-c:v",
                h264_encoder(),
                "-g",
                "10",
                "-b:v",
                "1500k",
                "-pix_fmt",
                "yuv420p",
            ],
        );
    }
    if spec.audio {
        push(&mut a, &["-map", "0:a:0?", "-c:a", "aac"]);
    } else {
        push(&mut a, &["-an"]);
    }
    let segment_pattern = spec.ring_dir.join("seg-%06d.ts");
    push(
        &mut a,
        &[
            "-f",
            "segment",
            "-segment_time",
            &SEGMENT_SECONDS.to_string(),
            "-segment_format",
            "mpegts",
        ],
    );
    a.push(segment_pattern.to_string_lossy().into_owned());

    // Output 2: gray motion frames on stdout.
    push(&mut a, &["-map", &map_sub, "-an", "-vf"]);
    a.push(format!("fps=5,scale={MOTION_W}:{MOTION_H},format=gray"));
    push(&mut a, &["-f", "rawvideo", "pipe:1"]);

    // Output 3: the snapshot, rewritten atomically about once a second.
    push(
        &mut a,
        &["-map", &map_sub, "-an", "-vf", "fps=1,scale=640:-2"],
    );
    push(
        &mut a,
        &[
            "-q:v",
            "5",
            "-f",
            "image2",
            "-update",
            "1",
            "-atomic_writing",
            "1",
        ],
    );
    a.push(spec.snapshot_path.to_string_lossy().into_owned());
    a
}

struct FfmpegRun {
    child: Child,
    live: Arc<AtomicBool>,
    stderr_tail: Arc<Mutex<VecDeque<String>>>,
    reader: Option<JoinHandle<()>>,
    errer: Option<JoinHandle<()>>,
    reaped: bool,
}

impl IngestDriver for FfmpegDriver {
    fn start(&self, spec: &IngestSpec, sink: FrameSink) -> Result<Box<dyn IngestRun>, String> {
        detect_ffmpeg()?;
        private_dir(&spec.ring_dir).map_err(|e| format!("Could not prepare the ring: {e}"))?;
        wipe_dir_contents(&spec.ring_dir);
        let _ = std::fs::remove_file(&spec.snapshot_path);
        let args = ffmpeg_args(spec);
        // Run politely: the same box may be playing a game.
        let mut command = if Command::new("nice").arg("true").output().is_ok() {
            let mut c = Command::new("nice");
            c.args(["-n", "10", "ffmpeg"]);
            c
        } else {
            Command::new("ffmpeg")
        };
        use std::os::unix::process::CommandExt;
        let mut child = command
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .map_err(|_| FFMPEG_MISSING_WORDS.to_string())?;
        let live = Arc::new(AtomicBool::new(false));
        let stderr_tail = Arc::new(Mutex::new(VecDeque::new()));
        let secrets: Vec<String> = spec.password.clone().into_iter().collect();

        let mut stdout = child.stdout.take().expect("piped stdout");
        let live_flag = live.clone();
        let reader = std::thread::spawn(move || {
            let mut frame = vec![0u8; MOTION_FRAME_BYTES];
            while stdout.read_exact(&mut frame).is_ok() {
                live_flag.store(true, Ordering::SeqCst);
                sink(&frame);
            }
        });
        let stderr = child.stderr.take().expect("piped stderr");
        let tail = stderr_tail.clone();
        let errer = std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let line = redact(&line, &secrets);
                let mut tail = tail.lock().expect("stderr tail");
                if tail.len() >= 20 {
                    tail.pop_front();
                }
                tail.push_back(line);
            }
        });
        Ok(Box::new(FfmpegRun {
            child,
            live,
            stderr_tail,
            reader: Some(reader),
            errer: Some(errer),
            reaped: false,
        }))
    }
}

impl FfmpegRun {
    fn join_readers(&mut self) {
        for handle in [self.reader.take(), self.errer.take()]
            .into_iter()
            .flatten()
        {
            let _ = handle.join();
        }
    }
}

impl IngestRun for FfmpegRun {
    fn pid(&self) -> Option<u32> {
        (!self.reaped).then(|| self.child.id())
    }

    fn exited(&mut self) -> Option<String> {
        if self.reaped {
            return Some("stopped".to_string());
        }
        match self.child.try_wait() {
            Ok(Some(_)) | Err(_) => {
                self.reaped = true;
                self.join_readers();
                let tail: Vec<String> = self
                    .stderr_tail
                    .lock()
                    .expect("stderr tail")
                    .iter()
                    .cloned()
                    .collect();
                Some(plain_words(&tail))
            }
            Ok(None) => None,
        }
    }

    fn is_live(&self) -> bool {
        self.live.load(Ordering::SeqCst)
    }

    fn stop(&mut self) -> Result<(), String> {
        if !self.reaped {
            // The process group dies with its leader: SIGKILL, then
            // wait() — the call does not return until it is reaped.
            let _ = self.child.kill();
            self.child
                .wait()
                .map_err(|e| format!("Could not confirm the camera process ended: {e}"))?;
            self.reaped = true;
        }
        self.join_readers();
        Ok(())
    }
}

impl Drop for FfmpegRun {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

// ----------------------------------------------------------- supervisor

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IngestState {
    Connecting,
    Live,
    Unreachable,
    Off,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct IngestStatus {
    pub state: IngestState,
    pub since_unix: u64,
    /// A plain-words reason while unreachable (already redacted).
    pub problem: Option<String>,
    pub restarts: u32,
    #[serde(skip)]
    pub pid: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Backoff {
    pub initial: Duration,
    pub max: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Self {
            initial: Duration::from_secs(1),
            max: Duration::from_secs(30),
        }
    }
}

struct Entry {
    stop: Arc<AtomicBool>,
    status: Arc<Mutex<IngestStatus>>,
    join: JoinHandle<()>,
    ring_dir: PathBuf,
    snapshot_path: PathBuf,
}

pub struct Supervisor {
    driver: Arc<dyn IngestDriver>,
    backoff: Backoff,
    entries: Mutex<HashMap<String, Entry>>,
    starts: AtomicU64,
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn sleep_unless_stopped(stop: &AtomicBool, total: Duration) {
    let end = Instant::now() + total;
    while Instant::now() < end && !stop.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(25).min(total));
    }
}

impl Supervisor {
    pub fn new(driver: Arc<dyn IngestDriver>, backoff: Backoff) -> Self {
        Self {
            driver,
            backoff,
            entries: Mutex::new(HashMap::new()),
            starts: AtomicU64::new(0),
        }
    }

    /// Start supervising a camera (no-op if already supervised).
    pub fn start(&self, spec: IngestSpec, sink: FrameSink) {
        let mut entries = self.entries.lock().expect("supervisor lock");
        if entries.contains_key(&spec.camera_id) {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let status = Arc::new(Mutex::new(IngestStatus {
            state: IngestState::Connecting,
            since_unix: unix_now(),
            problem: None,
            restarts: 0,
            pid: None,
        }));
        let driver = self.driver.clone();
        let backoff = self.backoff;
        let ring_dir = spec.ring_dir.clone();
        let snapshot_path = spec.snapshot_path.clone();
        let id = spec.camera_id.clone();
        self.starts.fetch_add(1, Ordering::SeqCst);
        let (stop_t, status_t) = (stop.clone(), status.clone());
        let join = std::thread::Builder::new()
            .name(format!("sentry-ingest-{id}"))
            .spawn(move || supervise(driver, spec, sink, backoff, stop_t, status_t))
            .expect("spawn ingest supervisor");
        entries.insert(
            id,
            Entry {
                stop,
                status,
                join,
                ring_dir,
                snapshot_path,
            },
        );
    }

    /// Stop one camera: returns only after the ffmpeg process is
    /// confirmed gone, and the ring + snapshot are wiped. `false`
    /// if it was not being supervised.
    pub fn stop(&self, camera_id: &str) -> bool {
        let entry = self
            .entries
            .lock()
            .expect("supervisor lock")
            .remove(camera_id);
        let Some(entry) = entry else {
            return false;
        };
        entry.stop.store(true, Ordering::SeqCst);
        let _ = entry.join.join();
        wipe_dir_contents(&entry.ring_dir);
        let _ = std::fs::remove_dir(&entry.ring_dir);
        let _ = std::fs::remove_file(&entry.snapshot_path);
        // The camera's own scratch directory (ring + snapshot live in it).
        if let Some(parent) = entry.ring_dir.parent() {
            wipe_dir_contents(parent);
            let _ = std::fs::remove_dir(parent);
        }
        let mut status = entry.status.lock().expect("status");
        status.state = IngestState::Off;
        status.pid = None;
        true
    }

    pub fn stop_all(&self) {
        let ids: Vec<String> = self
            .entries
            .lock()
            .expect("supervisor lock")
            .keys()
            .cloned()
            .collect();
        for id in ids {
            self.stop(&id);
        }
    }

    pub fn status(&self, camera_id: &str) -> Option<IngestStatus> {
        let entries = self.entries.lock().expect("supervisor lock");
        entries
            .get(camera_id)
            .map(|e| e.status.lock().expect("status").clone())
    }

    pub fn is_supervised(&self, camera_id: &str) -> bool {
        self.entries
            .lock()
            .expect("supervisor lock")
            .contains_key(camera_id)
    }

    pub fn supervised_ids(&self) -> Vec<String> {
        self.entries
            .lock()
            .expect("supervisor lock")
            .keys()
            .cloned()
            .collect()
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        self.stop_all();
    }
}

fn supervise(
    driver: Arc<dyn IngestDriver>,
    spec: IngestSpec,
    sink: FrameSink,
    backoff: Backoff,
    stop: Arc<AtomicBool>,
    status: Arc<Mutex<IngestStatus>>,
) {
    let mut delay = backoff.initial;
    let set = |state: IngestState, problem: Option<String>, pid: Option<u32>| {
        let mut s = status.lock().expect("status");
        if s.state != state {
            s.since_unix = unix_now();
        }
        s.state = state;
        s.problem = problem;
        s.pid = pid;
    };
    'outer: while !stop.load(Ordering::SeqCst) {
        set(IngestState::Connecting, None, None);
        match driver.start(&spec, sink.clone()) {
            Err(words) => set(IngestState::Unreachable, Some(words), None),
            Ok(mut run) => {
                let mut live_since: Option<Instant> = None;
                loop {
                    if stop.load(Ordering::SeqCst) {
                        let _ = run.stop();
                        break 'outer;
                    }
                    if let Some(reason) = run.exited() {
                        set(IngestState::Unreachable, Some(reason), None);
                        break;
                    }
                    if run.is_live() {
                        set(IngestState::Live, None, run.pid());
                        let since = *live_since.get_or_insert_with(Instant::now);
                        if since.elapsed() > Duration::from_secs(10) {
                            delay = backoff.initial; // a healthy run earns a fresh start
                        }
                    } else {
                        set(IngestState::Connecting, None, run.pid());
                    }
                    prune_ring(&spec.ring_dir, RING_SEGMENTS);
                    std::thread::sleep(Duration::from_millis(50));
                }
                let mut s = status.lock().expect("status");
                s.restarts += 1;
            }
        }
        // Back off (interruptibly), then try again: 1 s, 2 s, ... 30 s.
        sleep_unless_stopped(&stop, delay);
        delay = (delay * 2).min(backoff.max);
    }
}

// -------------------------------------------------------------- runtime

/// What `AppState` holds: the supervisor plus where its scratch
/// lives. The only door by which ingest starts is `start_camera`,
/// and it refuses unless the store says the owner's switch is on.
pub struct SentryRuntime {
    pub supervisor: Supervisor,
    pub ring_root: PathBuf,
    /// Motion detection + the event/clip recorder (lane 6).
    pub clips: crate::camera_clips::ClipEngine,
    started: Mutex<HashMap<String, Instant>>,
    /// Live viewers per camera: viewer key -> last seen.
    viewers: Mutex<HashMap<String, HashMap<String, Instant>>>,
    /// Sliding-window request gate: "member|kind" -> request times.
    gates: Mutex<HashMap<String, VecDeque<Instant>>>,
}

/// At most this many devices may watch one camera's live view at once.
pub const MAX_VIEWERS: usize = 2;
/// A viewer is "watching" for this long after their last request.
pub const VIEWER_LEASE: Duration = Duration::from_secs(20);
/// A live segment (or any live-view body) must stay under the door's
/// small-body limit (4 MiB) so it rides a single tunnel frame.
pub const DOOR_SAFE_BYTES: u64 = 4 * 1024 * 1024 - 64 * 1024;

/// The motion tuning a camera record carries.
pub fn motion_config_for(camera: &crate::camera::Camera) -> crate::camera_motion::MotionConfig {
    crate::camera_motion::MotionConfig {
        sensitivity: camera.sensitivity,
        mask: camera.mask.clone(),
        ..Default::default()
    }
}

impl SentryRuntime {
    /// A runtime whose ring root starts EMPTY: anything a previous
    /// run (or crash) left in tmpfs is wiped before we begin.
    pub fn new(state_dir: Option<&Path>, driver: Arc<dyn IngestDriver>, backoff: Backoff) -> Self {
        let ring_root = ring_root(state_dir);
        wipe_ring_root(&ring_root);
        let store = Arc::new(crate::camera_clips::ClipStore::new(
            crate::camera_clips::clips_root(state_dir),
        ));
        Self {
            supervisor: Supervisor::new(driver, backoff),
            ring_root,
            // Footage a dead Core left half-recorded is finalised and kept.
            clips: crate::camera_clips::ClipEngine::new(store),
            started: Mutex::new(HashMap::new()),
            viewers: Mutex::new(HashMap::new()),
            gates: Mutex::new(HashMap::new()),
        }
    }

    /// Register (or refresh) a live viewer. `false` when this camera
    /// already has `MAX_VIEWERS` other devices watching.
    pub fn viewer_lease(&self, camera_id: &str, viewer: &str) -> bool {
        let mut all = self.viewers.lock().expect("viewers");
        let leases = all.entry(camera_id.to_string()).or_default();
        leases.retain(|_, seen| seen.elapsed() < VIEWER_LEASE);
        if !leases.contains_key(viewer) && leases.len() >= MAX_VIEWERS {
            return false;
        }
        leases.insert(viewer.to_string(), Instant::now());
        true
    }

    pub fn viewer_count(&self, camera_id: &str) -> u32 {
        let mut all = self.viewers.lock().expect("viewers");
        match all.get_mut(camera_id) {
            Some(leases) => {
                leases.retain(|_, seen| seen.elapsed() < VIEWER_LEASE);
                leases.len() as u32
            }
            None => 0,
        }
    }

    /// Sliding-window rate limit: at most `limit` requests of one kind
    /// per member per `window`.
    pub fn rate_ok(&self, member: &str, kind: &str, limit: usize, window: Duration) -> bool {
        let mut gates = self.gates.lock().expect("gates");
        let times = gates.entry(format!("{member}|{kind}")).or_default();
        while times.front().is_some_and(|t| t.elapsed() > window) {
            times.pop_front();
        }
        if times.len() >= limit {
            return false;
        }
        times.push_back(Instant::now());
        true
    }

    pub fn with_ffmpeg(state_dir: Option<&Path>) -> Self {
        Self::new(state_dir, Arc::new(FfmpegDriver), Backoff::default())
    }

    pub fn camera_dir(&self, camera_id: &str) -> PathBuf {
        self.ring_root.join(camera_id)
    }
    pub fn ring_dir(&self, camera_id: &str) -> PathBuf {
        self.camera_dir(camera_id).join("ring")
    }
    pub fn snapshot_path(&self, camera_id: &str) -> PathBuf {
        self.camera_dir(camera_id).join("snapshot.jpg")
    }

    fn spec_for(&self, camera: &crate::camera::Camera) -> IngestSpec {
        IngestSpec {
            camera_id: camera.id.clone(),
            main_url: camera.rtsp_url.clone(),
            sub_url: camera.sub_url.clone(),
            username: camera.username.clone(),
            password: camera.password.clone(),
            audio: camera.audio,
            ring_dir: self.ring_dir(&camera.id),
            snapshot_path: self.snapshot_path(&camera.id),
        }
    }

    /// Begin ingest for a camera the OWNER has switched on. The
    /// store is asked first (`require_watching`), so no caller can
    /// start ingest for a camera whose switch is off.
    pub fn start_camera(
        &self,
        store: &crate::camera::CameraStore,
        owner: &str,
        camera_id: &str,
        now: u64,
    ) -> Result<(), crate::camera::CameraError> {
        let camera = store.require_watching(owner, camera_id)?;
        detect_ffmpeg().map_err(crate::camera::CameraError::Words)?;
        if self.supervisor.is_supervised(camera_id) {
            return Ok(());
        }
        let spec = self.spec_for(&camera);
        let sink = self
            .clips
            .begin(camera_id, &spec.ring_dir, motion_config_for(&camera));
        self.supervisor.start(spec, sink);
        self.started
            .lock()
            .expect("started")
            .insert(camera_id.to_string(), Instant::now());
        store.mark_live(owner, camera_id, now)?;
        Ok(())
    }

    /// Stop one camera's ingest: returns only after the process is
    /// confirmed gone and the ring + snapshot are wiped.
    pub fn stop_camera(&self, camera_id: &str) {
        // An event in progress is finalised AND KEPT while the ring
        // still holds its footage; only then is the process killed
        // and the ring wiped.
        self.clips.stop_camera(camera_id);
        self.supervisor.stop(camera_id);
        self.started.lock().expect("started").remove(camera_id);
        self.viewers.lock().expect("viewers").remove(camera_id);
    }

    /// Mean CPU use of this camera's ffmpeg since it started, in
    /// percent of one core (the plan's measurement hook).
    pub fn cpu_percent(&self, camera_id: &str) -> Option<f32> {
        let pid = self.supervisor.status(camera_id)?.pid?;
        let began = *self.started.lock().expect("started").get(camera_id)?;
        let stat = crate::state_seal::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let after_name = stat.rsplit_once(')')?.1;
        let fields: Vec<&str> = after_name.split_whitespace().collect();
        let ticks: f64 =
            fields.get(11)?.parse::<f64>().ok()? + fields.get(12)?.parse::<f64>().ok()?;
        let seconds = began.elapsed().as_secs_f64().max(0.001);
        Some((ticks / 100.0 / seconds * 100.0) as f32)
    }

    /// Core start: resume cameras whose owner left them ON (a
    /// reboot is not a revoke). Cameras that are off are never
    /// touched. Returns how many were resumed.
    pub fn resume_all(&self, store: &crate::camera::CameraStore) -> usize {
        if detect_ffmpeg().is_err() {
            return 0;
        }
        let mut resumed = 0;
        for camera in store.watched_records() {
            if self
                .start_camera(store, &camera.owner, &camera.id, unix_now())
                .is_ok()
            {
                resumed += 1;
            }
        }
        resumed
    }

    /// Core exit: stop every ingest and wipe the whole ring root.
    pub fn shutdown(&self) {
        self.clips.stop_all();
        self.supervisor.stop_all();
        wipe_ring_root(&self.ring_root);
    }

    /// The member-facing state word for one camera.
    pub fn state_of(&self, camera_id: &str) -> (IngestState, Option<String>) {
        match self.supervisor.status(camera_id) {
            Some(s) => (s.state, s.problem),
            None => (IngestState::Off, None),
        }
    }
}

impl Drop for SentryRuntime {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn the_playlist_lists_only_finished_door_safe_segments() {
        let dir = tempfile::tempdir().expect("dir");
        assert!(build_playlist(dir.path(), 5).is_none());
        for n in 1..=9u64 {
            std::fs::write(dir.path().join(format!("seg-{n:06}.ts")), vec![1u8; 1000]).unwrap();
        }
        // Segment 5 is too big for one door frame: skipped, with a discontinuity.
        std::fs::write(
            dir.path().join("seg-000005.ts"),
            vec![1u8; (DOOR_SAFE_BYTES + 1) as usize],
        )
        .unwrap();
        let list = build_playlist(dir.path(), 8).expect("playlist");
        assert!(list.starts_with("#EXTM3U\n#EXT-X-VERSION:3\n"));
        assert!(list.contains("#EXT-X-MEDIA-SEQUENCE:1\n"));
        assert!(!list.contains("seg-5.ts"), "oversize skipped: {list}");
        assert!(
            !list.contains("seg-9.ts"),
            "the unfinished newest is never listed: {list}"
        );
        assert!(list.contains("seg-8.ts") && list.contains("#EXT-X-DISCONTINUITY"));
        // The window keeps it short.
        let short = build_playlist(dir.path(), 2).unwrap();
        assert_eq!(short.matches("#EXTINF").count(), 2);
    }

    #[test]
    fn viewers_are_capped_and_requests_are_rate_limited() {
        let dir = tempfile::tempdir().expect("dir");
        let rt = SentryRuntime::new(Some(dir.path()), Arc::new(FfmpegDriver), Backoff::default());
        assert!(rt.viewer_lease("cam", "phone"));
        assert!(rt.viewer_lease("cam", "desk"));
        assert!(
            !rt.viewer_lease("cam", "tablet"),
            "a third device is refused"
        );
        assert!(
            rt.viewer_lease("cam", "phone"),
            "an existing viewer refreshes"
        );
        assert_eq!(rt.viewer_count("cam"), 2);
        assert!(rt.viewer_lease("other", "tablet"), "caps are per camera");
        let window = Duration::from_secs(10);
        assert!((0..3).all(|_| rt.rate_ok("knight", "playlist", 3, window)));
        assert!(!rt.rate_ok("knight", "playlist", 3, window));
        assert!(
            rt.rate_ok("dame", "playlist", 3, window),
            "limits are per member"
        );
    }

    fn spec(dir: &Path) -> IngestSpec {
        IngestSpec {
            camera_id: "cam-t".into(),
            main_url: "rtsp://10.0.0.5:554/ch0".into(),
            sub_url: Some("rtsp://10.0.0.5:554/ch1".into()),
            username: Some("admin".into()),
            password: Some("p@ss w0rd".into()),
            audio: false,
            ring_dir: dir.join("ring"),
            snapshot_path: dir.join("snapshot.jpg"),
        }
    }

    #[test]
    fn credentials_go_into_the_address_encoded_and_nowhere_else() {
        let url = address_with_credentials("rtsp://h/ch0", Some("admin"), Some("p@ss w0rd"));
        assert_eq!(url, "rtsp://admin:p%40ss%20w0rd@h/ch0");
        assert_eq!(
            address_with_credentials("rtsp://h/ch0", None, Some("x")),
            "rtsp://h/ch0"
        );
    }

    #[test]
    fn redaction_removes_the_password_in_every_shape() {
        let secrets = vec!["p@ss w0rd".to_string()];
        let line = "Error opening rtsp://admin:p%40ss%20w0rd@10.0.0.5:554/ch0: 401 Unauthorized";
        let clean = redact(line, &secrets);
        assert!(
            !clean.contains("p%40ss") && !clean.contains("admin"),
            "{clean}"
        );
        assert!(clean.contains("401"));
        // The raw password and any other userinfo are caught too.
        let clean = redact("saw p@ss w0rd and http://bob:zzz@host/x", &secrets);
        assert!(!clean.contains("p@ss") && !clean.contains("bob") && !clean.contains("zzz"));
    }

    #[test]
    fn ffmpeg_args_drop_audio_by_default_copy_the_ring_and_keep_one_credential_site() {
        let dir = tempfile::tempdir().expect("dir");
        let mut s = spec(dir.path());
        let args = ffmpeg_args(&s);
        assert!(
            args.contains(&"-an".to_string()),
            "audio dropped by default"
        );
        assert!(!args.contains(&"aac".to_string()));
        let joined = args.join(" ");
        assert!(
            joined.contains("-c:v copy"),
            "the ring copies, not re-encodes"
        );
        assert!(joined.contains("-segment_time 2"));
        assert!(joined.contains("fps=5,scale=160:90,format=gray"));
        assert!(joined.contains("-rtsp_transport tcp"));
        // Credentials appear only inside the two -i addresses.
        for (i, arg) in args.iter().enumerate() {
            if arg.contains("p%40ss") {
                assert_eq!(args[i - 1], "-i", "password outside -i: {arg}");
            }
        }
        // Sub-stream feeds motion + snapshot.
        assert!(joined.contains("-map 1:v:0"));
        s.audio = true;
        let with_audio = ffmpeg_args(&s).join(" ");
        assert!(with_audio.contains("-c:a aac") && with_audio.contains("0:a:0?"));
    }

    #[test]
    fn plain_words_name_the_common_failures() {
        assert!(plain_words(&["401 Unauthorized".into()]).contains("name and password"));
        assert!(plain_words(&["Connection refused".into()]).contains("refused"));
        assert!(plain_words(&["Connection timed out".into()]).contains("reached"));
    }

    #[test]
    fn ring_listing_is_ordered_and_pruned_and_hides_the_unfinished_one() {
        let dir = tempfile::tempdir().expect("dir");
        for n in [3u64, 1, 2, 10] {
            std::fs::write(dir.path().join(format!("seg-{n:06}.ts")), b"x").expect("seg");
        }
        std::fs::write(dir.path().join("other.txt"), b"x").expect("other");
        let order: Vec<u64> = ring_segments(dir.path()).iter().map(|(n, _)| *n).collect();
        assert_eq!(order, vec![1, 2, 3, 10]);
        let finished: Vec<u64> = finished_segments(dir.path())
            .iter()
            .map(|(n, _)| *n)
            .collect();
        assert_eq!(finished, vec![1, 2, 3]);
        prune_ring(dir.path(), 2);
        let left: Vec<u64> = ring_segments(dir.path()).iter().map(|(n, _)| *n).collect();
        assert_eq!(left, vec![3, 10]);
    }

    #[test]
    fn ring_root_is_distinct_per_state_dir_and_on_tmpfs_when_available() {
        let a = ring_root(Some(Path::new("/tmp/a")));
        let b = ring_root(Some(Path::new("/tmp/b")));
        assert_ne!(a, b);
        assert!(a.to_string_lossy().contains("macksie-sentry-"));
        assert!(
            !a.starts_with("/home"),
            "never under the home/state tree: {a:?}"
        );
    }

    // ---- fake driver: supervisor behaviour without ffmpeg ----

    struct FakeRun {
        stopped: Arc<AtomicBool>,
        exit_after_polls: Option<usize>,
        polls: usize,
        live: bool,
    }
    impl IngestRun for FakeRun {
        fn pid(&self) -> Option<u32> {
            Some(4242)
        }
        fn exited(&mut self) -> Option<String> {
            self.polls += 1;
            match self.exit_after_polls {
                Some(n) if self.polls > n => {
                    Some("The camera stopped sending; Sentry will try again.".into())
                }
                _ => None,
            }
        }
        fn is_live(&self) -> bool {
            self.live
        }
        fn stop(&mut self) -> Result<(), String> {
            std::thread::sleep(Duration::from_millis(60)); // a slow exit
            self.stopped.store(true, Ordering::SeqCst);
            Ok(())
        }
    }
    struct FakeDriver {
        starts: AtomicUsize,
        stopped: Arc<AtomicBool>,
        fail_first: usize,
        exit_after_polls: Option<usize>,
        start_times: Mutex<Vec<Instant>>,
    }
    impl IngestDriver for FakeDriver {
        fn start(&self, spec: &IngestSpec, _sink: FrameSink) -> Result<Box<dyn IngestRun>, String> {
            let n = self.starts.fetch_add(1, Ordering::SeqCst);
            self.start_times.lock().unwrap().push(Instant::now());
            std::fs::create_dir_all(&spec.ring_dir).unwrap();
            std::fs::write(spec.ring_dir.join("seg-000000.ts"), b"x").unwrap();
            if n < self.fail_first {
                return Err("The camera could not be reached on the network.".into());
            }
            self.stopped.store(false, Ordering::SeqCst);
            Ok(Box::new(FakeRun {
                stopped: self.stopped.clone(),
                exit_after_polls: self.exit_after_polls,
                polls: 0,
                live: true,
            }))
        }
    }
    fn fake(fail_first: usize, exit_after_polls: Option<usize>) -> Arc<FakeDriver> {
        Arc::new(FakeDriver {
            starts: AtomicUsize::new(0),
            stopped: Arc::new(AtomicBool::new(false)),
            fail_first,
            exit_after_polls,
            start_times: Mutex::new(Vec::new()),
        })
    }
    fn noop_sink() -> FrameSink {
        Arc::new(|_| {})
    }
    fn wait_for(mut check: impl FnMut() -> bool) -> bool {
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            if check() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    #[test]
    fn off_returns_only_after_exit_and_wipes_the_ring_and_snapshot() {
        let dir = tempfile::tempdir().expect("dir");
        let driver = fake(0, None);
        let sup = Supervisor::new(driver.clone(), Backoff::default());
        let s = spec(dir.path());
        std::fs::write(&s.snapshot_path, b"jpg").unwrap();
        sup.start(s.clone(), noop_sink());
        assert!(wait_for(|| sup
            .status("cam-t")
            .is_some_and(|s| s.state == IngestState::Live)));
        assert!(s.ring_dir.join("seg-000000.ts").exists());
        assert!(sup.stop("cam-t"));
        // The moment stop() returned: the (slow) exit is confirmed and everything is wiped.
        assert!(
            driver.stopped.load(Ordering::SeqCst),
            "Off returned before the exit"
        );
        assert!(!s.ring_dir.exists() && !s.snapshot_path.exists());
        assert!(sup.status("cam-t").is_none());
        assert!(!sup.is_supervised("cam-t"));
    }

    #[test]
    fn a_dead_camera_backs_off_exponentially_and_reports_why() {
        let dir = tempfile::tempdir().expect("dir");
        let driver = fake(100, None);
        let sup = Supervisor::new(
            driver.clone(),
            Backoff {
                initial: Duration::from_millis(40),
                max: Duration::from_millis(200),
            },
        );
        sup.start(spec(dir.path()), noop_sink());
        assert!(wait_for(|| driver.starts.load(Ordering::SeqCst) >= 5));
        let status = sup.status("cam-t").expect("status");
        assert_eq!(status.state, IngestState::Unreachable);
        assert!(status.problem.expect("reason").contains("network"));
        sup.stop("cam-t");
        let times = driver.start_times.lock().unwrap().clone();
        let gaps: Vec<u128> = times
            .windows(2)
            .map(|w| (w[1] - w[0]).as_millis())
            .collect();
        assert!(gaps[1] > gaps[0], "backoff grows: {gaps:?}");
        assert!(gaps.iter().all(|g| *g < 600), "capped near max: {gaps:?}");
    }

    #[test]
    fn a_run_that_ends_by_itself_is_restarted() {
        let dir = tempfile::tempdir().expect("dir");
        let driver = fake(0, Some(2));
        let sup = Supervisor::new(
            driver.clone(),
            Backoff {
                initial: Duration::from_millis(20),
                max: Duration::from_millis(40),
            },
        );
        sup.start(spec(dir.path()), noop_sink());
        assert!(wait_for(|| driver.starts.load(Ordering::SeqCst) >= 3));
        sup.stop_all();
        assert_eq!(sup.supervised_ids().len(), 0);
    }

    #[test]
    fn dropping_the_supervisor_stops_everything() {
        let dir = tempfile::tempdir().expect("dir");
        let driver = fake(0, None);
        {
            let sup = Supervisor::new(driver.clone(), Backoff::default());
            sup.start(spec(dir.path()), noop_sink());
            assert!(wait_for(|| sup
                .status("cam-t")
                .is_some_and(|s| s.state == IngestState::Live)));
        }
        assert!(driver.stopped.load(Ordering::SeqCst));
        assert!(!dir.path().join("ring").exists());
    }

    #[test]
    fn ffmpeg_absence_reads_as_one_plain_sentence() {
        assert!(FFMPEG_MISSING_WORDS.starts_with("Sentry needs the free program ffmpeg"));
        assert!(detect_ffmpeg().is_ok() || detect_ffmpeg().unwrap_err() == FFMPEG_MISSING_WORDS);
    }
}

/// The HLS playlist for a camera's ring: the newest few FINISHED
/// segments (never the one ffmpeg is still writing), each under the
/// door-safe size. `None` until the ring holds a finished segment.
pub fn build_playlist(ring_dir: &Path, window: usize) -> Option<String> {
    let finished: Vec<(u64, PathBuf)> = finished_segments(ring_dir)
        .into_iter()
        .filter(|(_, p)| {
            p.metadata()
                .map(|m| m.len() > 0 && m.len() <= DOOR_SAFE_BYTES)
                .unwrap_or(false)
        })
        .collect();
    let from = finished.len().saturating_sub(window);
    let chosen = &finished[from..];
    let first = chosen.first()?.0;
    let mut text = format!(
        "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:{}\n#EXT-X-MEDIA-SEQUENCE:{first}\n",
        SEGMENT_SECONDS + 1
    );
    let mut previous: Option<u64> = None;
    for (seq, _) in chosen {
        // A gap (an oversize segment was skipped) is a discontinuity.
        if previous.is_some_and(|p| p + 1 != *seq) {
            text.push_str("#EXT-X-DISCONTINUITY\n");
        }
        text.push_str(&format!(
            "#EXTINF:{SEGMENT_SECONDS}.000,\nlive/seg-{seq}.ts\n"
        ));
        previous = Some(*seq);
    }
    Some(text)
}
