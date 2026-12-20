//! Sentry's camera store (Phase 7, lane 1: the store + the law).
//!
//! The law, from the Sentry plan:
//! - A camera is watched only when its member-owner has turned
//!   watching ON (the flag defaults off, and an add flow starts
//!   off). While off, every data operation refuses with
//!   `NotWatching` — the refusal lives here in the store, not in
//!   the routes, so no road can forget it.
//! - Turning watching off keeps the member's clips (they are the
//!   member's record) and drops live state; a hand-edited file
//!   that claims live state while the flag is off is dropped on
//!   load, never trusted.
//! - A camera's password is a credential of the member's own
//!   house: it is stored only in this store's file (0600), is
//!   never returned by any view (views carry `has_password`),
//!   and is never logged.
//! - Cameras belong to one member. Another member — even one in
//!   the owner's invite circle — sees nothing: not the camera,
//!   not its clips, not its name.
//!
//! Ingest (ffmpeg drivers, ring buffers, motion) lands in later
//! lanes behind the IngestDriver trait; this lane is the store
//! and the law it enforces.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

pub const CAMERAS_FILE: &str = "cameras.json";

#[derive(Clone, Debug, PartialEq)]
pub enum CameraError {
    /// The camera's watching switch is off; data operations refuse.
    NotWatching,
    /// No camera by that id stands for this owner (another
    /// owner's camera reads exactly the same — it is not there).
    NotFound,
    /// A spoken refusal in plain words (validation).
    Words(String),
}

impl std::fmt::Display for CameraError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CameraError::NotWatching => write!(f, "That camera is not being watched."),
            CameraError::NotFound => write!(f, "No camera by that name stands here."),
            CameraError::Words(words) => write!(f, "{words}"),
        }
    }
}

impl std::error::Error for CameraError {}

type CameraResult<T> = Result<T, CameraError>;

/// One camera as the store keeps it. The password field never
/// leaves this struct through a view — see `CameraView`.
/// Auto-age policy. Both off by default: nothing is deleted without
/// a rule the owner turned on or a button the owner pressed.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Retention {
    /// Delete unpinned clips older than this many days.
    #[serde(default)]
    pub age_days: Option<u32>,
    /// Keep this camera's clips under this many GB, oldest unpinned first.
    #[serde(default)]
    pub max_gb: Option<u32>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Camera {
    pub id: String,
    pub owner: String,
    pub name: String,
    /// The main stream address (may carry no credentials; the
    /// user/password below are presented separately).
    pub rtsp_url: String,
    /// The low-resolution sub-stream, when the camera offers one
    /// (motion detection and grid snapshots ride it).
    #[serde(default)]
    pub sub_url: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
    /// The camera password. Stored only here, never serialized
    /// into a view, never logged.
    #[serde(default)]
    pub password: Option<String>,
    /// The watching switch. Defaults off; an add starts off.
    #[serde(default)]
    pub watching: bool,
    /// Listening is a separate consent from watching: audio is
    /// dropped (`-an`) unless the owner turns this on, per
    /// camera. Defaults off.
    #[serde(default)]
    pub audio: bool,
    /// Motion sensitivity 1..=10 (5 = default) and the rectangles to
    /// ignore (160x90 picture coordinates).
    #[serde(default = "default_sensitivity")]
    pub sensitivity: u8,
    #[serde(default)]
    pub mask: Vec<crate::camera_motion::MaskRect>,
    #[serde(default)]
    pub retention: Retention,
    pub created_at: u64,
}

fn default_sensitivity() -> u8 {
    5
}

// A hand-written Debug so a stray `{:?}` can never log the password.
impl std::fmt::Debug for Camera {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Camera")
            .field("id", &self.id)
            .field("owner", &self.owner)
            .field("name", &self.name)
            .field("watching", &self.watching)
            .field("audio", &self.audio)
            .field(
                "password",
                &if self.password.is_some() {
                    "<redacted>"
                } else {
                    "<none>"
                },
            )
            .finish_non_exhaustive()
    }
}

/// One camera as any road may show it: everything except the
/// password itself.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CameraView {
    pub id: String,
    pub name: String,
    pub rtsp_url: String,
    pub sub_url: Option<String>,
    pub username: Option<String>,
    pub has_password: bool,
    pub watching: bool,
    pub audio: bool,
    pub sensitivity: u8,
    pub mask: Vec<crate::camera_motion::MaskRect>,
    pub retention: Retention,
    pub created_at: u64,
}

impl From<&Camera> for CameraView {
    fn from(camera: &Camera) -> Self {
        Self {
            id: camera.id.clone(),
            name: camera.name.clone(),
            rtsp_url: camera.rtsp_url.clone(),
            sub_url: camera.sub_url.clone(),
            username: camera.username.clone(),
            has_password: camera.password.as_deref().is_some_and(|p| !p.is_empty()),
            watching: camera.watching,
            audio: camera.audio,
            sensitivity: camera.sensitivity,
            mask: camera.mask.clone(),
            retention: camera.retention.clone(),
            created_at: camera.created_at,
        }
    }
}

/// Split `user:pass@` out of a camera address. Credentials live
/// only in the store's credential fields: an address that carries
/// them is cleaned before it is stored, so no view can ever echo
/// them. Returns the clean address and any (user, password) found.
pub fn split_url_credentials(url: &str) -> (String, Option<(String, String)>) {
    let Some((scheme, rest)) = url.split_once("://") else {
        return (url.to_string(), None);
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(authority_end);
    let Some((userinfo, host)) = authority.rsplit_once('@') else {
        return (url.to_string(), None);
    };
    let (user, pass) = userinfo.split_once(':').unwrap_or((userinfo, ""));
    (
        format!("{scheme}://{host}{tail}"),
        Some((percent_decode(user), percent_decode(pass))),
    )
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(byte) = u8::from_str_radix(&text[i + 1..i + 3], 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(Default)]
struct CameraData {
    cameras: Vec<Camera>,
    /// Live state per camera (ingest handles land here in later
    /// lanes). Never persisted as live: the load pass rebuilds
    /// it empty, and `watching: false` drops it on sight.
    live: HashMap<String, LiveState>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveState {
    pub since_unix: u64,
    pub viewers: u32,
}

pub struct CameraStore {
    path: Option<PathBuf>,
    inner: Mutex<CameraData>,
}

pub fn load_camera_store(state_dir: Option<&std::path::Path>) -> CameraStore {
    let Some(dir) = state_dir else {
        return CameraStore {
            path: None,
            inner: Mutex::new(CameraData::default()),
        };
    };
    let path = dir.join(CAMERAS_FILE);
    let mut cameras: Vec<Camera> = if path.is_file() {
        match crate::state_seal::read_to_string(&path) {
            Ok(text) => serde_json::from_str::<Vec<Camera>>(&text).unwrap_or_else(|error| {
                eprintln!(
                    "sentry: {} would not parse ({error}) — the camera bench starts empty",
                    path.display()
                );
                Vec::new()
            }),
            Err(error) => {
                eprintln!("sentry: could not read {} ({error})", path.display());
                Vec::new()
            }
        }
    } else {
        Vec::new()
    };
    // The load pass enforces the law on bytes a hand may have
    // edited: nothing about a camera is live on load, ever. Live
    // state is rebuilt by the ingest lane when — and only when —
    // a camera's watching flag stands on.
    for camera in &mut cameras {
        // (Live state is not part of the file shape at all; the
        // in-memory map starts empty regardless of the flag.)
        let _ = camera;
    }
    CameraStore {
        path: Some(path),
        inner: Mutex::new(CameraData {
            cameras,
            live: HashMap::new(),
        }),
    }
}

impl CameraStore {
    fn save(&self, data: &CameraData) -> CameraResult<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let text = serde_json::to_string_pretty(&data.cameras)
            .map_err(|error| CameraError::Words(format!("Could not write the cameras: {error}")))?;
        // Atomic, 0600 from the first byte (temp sibling + rename):
        // the camera passwords are never world-readable, not even
        // for an instant, and a crash never leaves half a file.
        crate::paths::write_private_file_atomic(path, text)
            .map_err(|error| CameraError::Words(format!("Could not write the cameras: {error}")))?;
        Ok(())
    }

    fn find<'a>(data: &'a CameraData, owner: &str, id: &str) -> CameraResult<&'a Camera> {
        data.cameras
            .iter()
            .find(|camera| camera.id == id && camera.owner == owner)
            .ok_or(CameraError::NotFound)
    }

    /// Add a camera for this owner. Starts with watching OFF —
    /// the member turns it on deliberately, per camera.
    pub fn add(
        &self,
        owner: &str,
        name: &str,
        rtsp_url: &str,
        sub_url: Option<String>,
        username: Option<String>,
        password: Option<String>,
        now: u64,
    ) -> CameraResult<CameraView> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 {
            return Err(CameraError::Words(
                "A camera is named in at most 60 letters.".to_string(),
            ));
        }
        let rtsp_url = rtsp_url.trim();
        if !(rtsp_url.starts_with("rtsp://")
            || rtsp_url.starts_with("http://")
            || rtsp_url.starts_with("https://"))
            || rtsp_url.len() > 500
        {
            return Err(CameraError::Words(
                "A camera's address begins rtsp:// (or http) and runs to at most 500 letters."
                    .to_string(),
            ));
        }
        // Credentials typed into the address move to the credential
        // fields; the stored address (and so every view) is clean.
        let (rtsp_url, main_creds) = split_url_credentials(rtsp_url);
        let (sub_url, sub_creds) = match sub_url.as_deref().map(str::trim) {
            Some(url) if !url.is_empty() => {
                if !(url.starts_with("rtsp://")
                    || url.starts_with("http://")
                    || url.starts_with("https://"))
                    || url.len() > 500
                {
                    return Err(CameraError::Words(
                        "A camera's sub-stream address begins rtsp:// (or http).".to_string(),
                    ));
                }
                let (clean, creds) = split_url_credentials(url);
                (Some(clean), creds)
            }
            _ => (None, None),
        };
        let (mut username, mut password) = (
            username.filter(|u| !u.is_empty()),
            password.filter(|p| !p.is_empty()),
        );
        if let Some((user, pass)) = main_creds.or(sub_creds) {
            username = username.or(Some(user).filter(|u| !u.is_empty()));
            password = password.or(Some(pass).filter(|p| !p.is_empty()));
        }
        let mut data = self.inner.lock().expect("camera store lock");
        let id = {
            use base64::Engine as _;
            let mut bytes = [0u8; 9];
            getrandom::fill(&mut bytes).expect("randomness for camera ids");
            format!(
                "cam-{}",
                base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
            )
        };
        let camera = Camera {
            id: id.clone(),
            owner: owner.to_string(),
            name: name.to_string(),
            rtsp_url,
            sub_url,
            username,
            password,
            watching: false,
            audio: false,
            sensitivity: default_sensitivity(),
            mask: Vec::new(),
            retention: Retention::default(),
            created_at: now,
        };
        data.cameras.push(camera);
        self.save(&data)?;
        Ok(CameraView::from(
            data.cameras
                .iter()
                .find(|c| c.id == id)
                .expect("just added"),
        ))
    }

    /// The owner's cameras, and only the owner's.
    pub fn list(&self, owner: &str) -> Vec<CameraView> {
        let data = self.inner.lock().expect("camera store lock");
        data.cameras
            .iter()
            .filter(|camera| camera.owner == owner)
            .map(CameraView::from)
            .collect()
    }

    /// One of the owner's cameras as a view.
    pub fn view(&self, owner: &str, id: &str) -> CameraResult<CameraView> {
        let data = self.inner.lock().expect("camera store lock");
        Ok(CameraView::from(Self::find(&data, owner, id)?))
    }

    /// The full record, for the node's own ingest only — the one
    /// road by which the password is read, and it never crosses
    /// a route.
    pub fn record_for_ingest(&self, owner: &str, id: &str) -> CameraResult<Camera> {
        let data = self.inner.lock().expect("camera store lock");
        Ok(Self::find(&data, owner, id)?.clone())
    }

    /// The watching switch. Turning off drops the camera's live
    /// state in the same motion; the clips on disk are the
    /// member's record and are NOT touched here.
    pub fn set_watching(&self, owner: &str, id: &str, on: bool) -> CameraResult<CameraView> {
        let mut data = self.inner.lock().expect("camera store lock");
        let index = data
            .cameras
            .iter()
            .position(|camera| camera.id == id && camera.owner == owner)
            .ok_or(CameraError::NotFound)?;
        data.cameras[index].watching = on;
        if !on {
            data.live.remove(id);
        }
        self.save(&data)?;
        Ok(CameraView::from(&data.cameras[index]))
    }

    /// Every camera whose owner left watching ON (for resuming at
    /// Core start). Full records: ingest-internal, never a route.
    pub fn watched_records(&self) -> Vec<Camera> {
        let data = self.inner.lock().expect("camera store lock");
        data.cameras
            .iter()
            .filter(|c| c.watching)
            .cloned()
            .collect()
    }

    /// The per-camera audio switch (default off). Its own consent,
    /// separate from watching.
    pub fn set_audio(&self, owner: &str, id: &str, on: bool) -> CameraResult<CameraView> {
        let mut data = self.inner.lock().expect("camera store lock");
        let index = data
            .cameras
            .iter()
            .position(|camera| camera.id == id && camera.owner == owner)
            .ok_or(CameraError::NotFound)?;
        data.cameras[index].audio = on;
        self.save(&data)?;
        Ok(CameraView::from(&data.cameras[index]))
    }

    /// Motion sensitivity and mask (the owner's tuning).
    pub fn set_motion(
        &self,
        owner: &str,
        id: &str,
        sensitivity: u8,
        mask: Vec<crate::camera_motion::MaskRect>,
    ) -> CameraResult<CameraView> {
        if !(1..=10).contains(&sensitivity) || mask.len() > 16 {
            return Err(CameraError::Words(
                "Sensitivity runs from 1 to 10, with at most 16 ignored areas.".to_string(),
            ));
        }
        let mut data = self.inner.lock().expect("camera store lock");
        let index = data
            .cameras
            .iter()
            .position(|camera| camera.id == id && camera.owner == owner)
            .ok_or(CameraError::NotFound)?;
        data.cameras[index].sensitivity = sensitivity;
        data.cameras[index].mask = mask;
        self.save(&data)?;
        Ok(CameraView::from(&data.cameras[index]))
    }

    pub fn set_retention(
        &self,
        owner: &str,
        id: &str,
        retention: Retention,
    ) -> CameraResult<CameraView> {
        if retention.age_days.is_some_and(|d| !(1..=3650).contains(&d))
            || retention
                .max_gb
                .is_some_and(|g| !(1..=100_000).contains(&g))
        {
            return Err(CameraError::Words(
                "Keep clips between 1 and 3650 days, or between 1 and 100000 GB.".to_string(),
            ));
        }
        let mut data = self.inner.lock().expect("camera store lock");
        let index = data
            .cameras
            .iter()
            .position(|camera| camera.id == id && camera.owner == owner)
            .ok_or(CameraError::NotFound)?;
        data.cameras[index].retention = retention;
        self.save(&data)?;
        Ok(CameraView::from(&data.cameras[index]))
    }

    /// Every camera record (id, owner, retention) — for the sweep.
    pub fn retention_targets(&self) -> Vec<(String, Retention)> {
        let data = self.inner.lock().expect("camera store lock");
        data.cameras
            .iter()
            .map(|c| (c.id.clone(), c.retention.clone()))
            .collect()
    }

    /// The gate every data operation passes: the camera must
    /// stand for this owner AND be watched.
    pub fn require_watching(&self, owner: &str, id: &str) -> CameraResult<Camera> {
        let data = self.inner.lock().expect("camera store lock");
        let camera = Self::find(&data, owner, id)?;
        if !camera.watching {
            return Err(CameraError::NotWatching);
        }
        Ok(camera.clone())
    }

    /// Mark a camera live (ingest lane). Refuses while off —
    /// the law is enforced here, not by callers remembering.
    pub fn mark_live(&self, owner: &str, id: &str, now: u64) -> CameraResult<()> {
        let mut data = self.inner.lock().expect("camera store lock");
        let camera = Self::find(&data, owner, id)?;
        if !camera.watching {
            return Err(CameraError::NotWatching);
        }
        data.live.insert(
            id.to_string(),
            LiveState {
                since_unix: now,
                viewers: 0,
            },
        );
        Ok(())
    }

    /// The live standing, for the status road.
    pub fn live_state(&self, owner: &str, id: &str) -> CameraResult<Option<LiveState>> {
        let data = self.inner.lock().expect("camera store lock");
        let camera = Self::find(&data, owner, id)?;
        if !camera.watching {
            return Ok(None);
        }
        Ok(data.live.get(id).cloned())
    }

    /// Remove a camera. `keep_clips` is the member's spoken
    /// choice about the clips on disk; the store returns the
    /// camera so the caller can honour it. Live state drops
    /// with the camera.
    pub fn remove(&self, owner: &str, id: &str) -> CameraResult<CameraView> {
        let mut data = self.inner.lock().expect("camera store lock");
        let index = data
            .cameras
            .iter()
            .position(|camera| camera.id == id && camera.owner == owner)
            .ok_or(CameraError::NotFound)?;
        let camera = data.cameras.remove(index);
        data.live.remove(id);
        self.save(&data)?;
        Ok(CameraView::from(&camera))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store() -> (tempfile::TempDir, CameraStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = load_camera_store(Some(dir.path()));
        (dir, store)
    }

    #[test]
    fn a_camera_starts_unwatched_and_data_refuses() {
        let (_dir, store) = temp_store();
        let view = store
            .add(
                "knight",
                "Porch",
                "rtsp://192.168.1.60:554/ch0",
                None,
                Some("admin".into()),
                Some("s3cret".into()),
                100,
            )
            .expect("add");
        assert!(!view.watching, "an add starts with watching off");
        assert!(view.has_password);
        assert_eq!(
            store.require_watching("knight", &view.id).unwrap_err(),
            CameraError::NotWatching
        );
        assert_eq!(
            store.mark_live("knight", &view.id, 100),
            Err(CameraError::NotWatching)
        );
        assert_eq!(store.live_state("knight", &view.id).expect("state"), None);
    }

    #[test]
    fn watching_on_opens_the_gate_and_off_drops_live_state() {
        let (_dir, store) = temp_store();
        let view = store
            .add(
                "knight",
                "Porch",
                "rtsp://192.168.1.60:554/ch0",
                None,
                None,
                None,
                100,
            )
            .expect("add");
        store.set_watching("knight", &view.id, true).expect("on");
        store.mark_live("knight", &view.id, 110).expect("live");
        assert!(
            store
                .live_state("knight", &view.id)
                .expect("state")
                .is_some()
        );
        store.set_watching("knight", &view.id, false).expect("off");
        assert_eq!(store.live_state("knight", &view.id).expect("state"), None);
        assert_eq!(
            store.require_watching("knight", &view.id).unwrap_err(),
            CameraError::NotWatching
        );
    }

    #[test]
    fn another_owner_sees_nothing() {
        let (_dir, store) = temp_store();
        let view = store
            .add(
                "knight",
                "Porch",
                "rtsp://192.168.1.60:554/ch0",
                None,
                None,
                None,
                100,
            )
            .expect("add");
        assert!(store.list("dame").is_empty());
        assert_eq!(store.view("dame", &view.id), Err(CameraError::NotFound));
        assert_eq!(
            store.set_watching("dame", &view.id, true),
            Err(CameraError::NotFound)
        );
        assert_eq!(store.remove("dame", &view.id), Err(CameraError::NotFound));
        // The owner's camera stands untouched.
        assert_eq!(store.list("knight").len(), 1);
    }

    #[test]
    fn the_password_never_rides_a_view() {
        let (_dir, store) = temp_store();
        let view = store
            .add(
                "knight",
                "Porch",
                "rtsp://192.168.1.60:554/ch0",
                None,
                Some("admin".into()),
                Some("s3cret".into()),
                100,
            )
            .expect("add");
        let text = serde_json::to_string(&view).expect("view json");
        assert!(!text.contains("s3cret"), "no password in the view: {text}");
        assert!(text.contains("\"has_password\":true"));
        // And the file itself is 0600.
        let path = _dir.path().join(CAMERAS_FILE);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).expect("meta").permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "the cameras file is 0600");
        }
    }

    #[test]
    fn load_drops_live_state_but_keeps_the_camera() {
        let (dir, store) = temp_store();
        let view = store
            .add(
                "knight",
                "Porch",
                "rtsp://192.168.1.60:554/ch0",
                None,
                None,
                None,
                100,
            )
            .expect("add");
        store.set_watching("knight", &view.id, true).expect("on");
        store.mark_live("knight", &view.id, 110).expect("live");
        drop(store);
        let store = load_camera_store(Some(dir.path()));
        assert_eq!(
            store.list("knight").len(),
            1,
            "the camera survives a restart"
        );
        assert_eq!(
            store.live_state("knight", &view.id).expect("state"),
            None,
            "live state never survives a load"
        );
    }

    #[test]
    fn credentials_typed_into_an_address_move_to_the_credential_fields() {
        let (_dir, store) = temp_store();
        let view = store
            .add(
                "knight",
                "Porch",
                "rtsp://admin:p%40ss@192.168.1.60:554/ch0",
                Some("rtsp://admin:p%40ss@192.168.1.60:554/ch1".into()),
                None,
                None,
                100,
            )
            .expect("add");
        assert_eq!(view.rtsp_url, "rtsp://192.168.1.60:554/ch0");
        assert_eq!(view.sub_url.as_deref(), Some("rtsp://192.168.1.60:554/ch1"));
        assert_eq!(view.username.as_deref(), Some("admin"));
        assert!(view.has_password);
        let record = store.record_for_ingest("knight", &view.id).expect("record");
        assert_eq!(record.password.as_deref(), Some("p@ss"));
        let shown = serde_json::to_string(&view).expect("json");
        assert!(
            !shown.contains("p%40ss") && !shown.contains("p@ss"),
            "{shown}"
        );
    }

    #[test]
    fn debug_never_prints_the_password_and_audio_defaults_off() {
        let (_dir, store) = temp_store();
        let view = store
            .add(
                "knight",
                "Porch",
                "rtsp://192.168.1.60/ch0",
                None,
                Some("admin".into()),
                Some("hunter2".into()),
                100,
            )
            .expect("add");
        assert!(!view.audio, "audio is a separate consent, default off");
        let record = store.record_for_ingest("knight", &view.id).expect("record");
        let shown = format!("{record:?}");
        assert!(!shown.contains("hunter2"), "Debug leaks: {shown}");
        let view = store.set_audio("knight", &view.id, true).expect("audio on");
        assert!(view.audio);
        assert_eq!(
            store.set_audio("dame", &view.id, true),
            Err(CameraError::NotFound)
        );
    }

    #[test]
    fn a_hand_edited_file_cannot_smuggle_live_state_or_a_view_of_the_password() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join(CAMERAS_FILE),
            r#"[{"id":"cam-x","owner":"knight","name":"Porch","rtsp_url":"rtsp://h/ch0",
                 "watching":false,"live":{"since_unix":5,"viewers":9},"password":"pw","created_at":1}]"#,
        )
        .expect("write");
        let store = load_camera_store(Some(dir.path()));
        assert_eq!(store.live_state("knight", "cam-x").expect("state"), None);
        assert_eq!(
            store.require_watching("knight", "cam-x").unwrap_err(),
            CameraError::NotWatching
        );
        let view = store.view("knight", "cam-x").expect("view");
        assert!(view.has_password && !view.audio);
    }

    #[test]
    fn the_save_leaves_no_temp_file_and_stays_0600_across_rewrites() {
        let (dir, store) = temp_store();
        let view = store
            .add(
                "knight",
                "Porch",
                "rtsp://h/ch0",
                None,
                None,
                Some("pw".into()),
                1,
            )
            .expect("add");
        for on in [true, false, true] {
            store.set_watching("knight", &view.id, on).expect("flip");
        }
        let names: Vec<String> = std::fs::read_dir(dir.path())
            .expect("dir")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec![CAMERAS_FILE.to_string()],
            "no stray temp files: {names:?}"
        );
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join(CAMERAS_FILE))
            .expect("meta")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
