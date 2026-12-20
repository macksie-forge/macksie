//! THE ROAD — navigation, the kingdom's own way through the
//! world outside (founder's ask, widened 2026-11-29: *full
//! featured free navigation, worldwide*).
//!
//! The worldwide trick is the one the free maps proved: nobody
//! carries the whole planet — you carry **region packs**. A
//! pack is built on this node from an OpenStreetMap extract of
//! one region (any region on Earth the founder asks for) and
//! holds everything the road needs: vector map tiles, an
//! offline routing graph the phone itself drives, and a search
//! index of the region's named places and roads. Routing and
//! searching happen **on the phone, offline** — no Google, no
//! cloud, no signal required. This store is the node's half of
//! the bargain: it holds the packs and serves them to members.
//!
//! A pack on disk is two files in the packs directory:
//! `<id>.zip` (the pack itself) and `<id>.json` (its manifest —
//! the build script's word about what is inside: name, region,
//! build time, routing profiles, bounds). The list below reads
//! the manifests and takes sizes from the zips themselves, so
//! the Core never vouches for a byte count it did not measure.
//!
//! Navigating is **not** sharing: this module never touches the
//! Sentry's store. A member may drive unseen by anyone; the
//! road is a tool, not a beacon.

use crate::config::CoreConfig;
use std::path::{Path, PathBuf};

/// The packs directory's name inside the state directory, when
/// the config names no other home for them.
pub const PACKS_DIR_NAME: &str = "nav-packs";

/// The Road's pack store: where the packs live. Scanned fresh
/// on every list, so a pack built while the Core runs is served
/// without a restart — the founder builds, the member fetches.
pub struct NavStore {
    packs_dir: Option<PathBuf>,
    /// The traffic memory (see the TRAFFIC section below):
    /// anonymous segment speeds, held in memory only, behind
    /// a lock because the road is spoken to concurrently.
    traffic: std::sync::Mutex<TrafficState>,
    /// Region requests (see the REQUESTS section below): the
    /// asks members left for the founder's bench, kept in a
    /// small JSON file in the state directory — a request is a
    /// letter, not a metric, so it is allowed to persist.
    requests: std::sync::Mutex<Vec<RegionRequest>>,
    requests_path: Option<PathBuf>,
}

pub fn load_nav_store(state_dir: Option<&Path>, config: &CoreConfig) -> NavStore {
    let packs_dir = config
        .nav_packs_dir
        .as_ref()
        .map(PathBuf::from)
        .or_else(|| state_dir.map(|dir| dir.join(PACKS_DIR_NAME)));
    let (requests, requests_path) = load_requests(state_dir);
    match &packs_dir {
        Some(dir) if dir.is_dir() => {
            let store = NavStore {
                packs_dir: Some(dir.clone()),
                traffic: std::sync::Mutex::new(TrafficState::default()),
                requests: std::sync::Mutex::new(requests),
                requests_path,
            };
            eprintln!(
                "nav: the road's shelf holds {} pack(s) ({})",
                store.list().len(),
                dir.display()
            );
            store
        }
        Some(dir) => {
            eprintln!(
                "nav: no packs directory at {} — the road's shelf stands empty until one is built",
                dir.display()
            );
            NavStore {
                packs_dir: Some(dir.clone()),
                traffic: std::sync::Mutex::new(TrafficState::default()),
                requests: std::sync::Mutex::new(requests),
                requests_path,
            }
        }
        None => {
            eprintln!("nav: no state directory — the road's shelf stands empty");
            NavStore {
                packs_dir: None,
                traffic: std::sync::Mutex::new(TrafficState::default()),
                requests: std::sync::Mutex::new(requests),
                requests_path,
            }
        }
    }
}

/// A pack id is a file stem the founder's build chose: lowercase
/// letters, digits, and dashes (a region's plain name, e.g.
/// `florida`, `us-georgia`). Anything else — above all anything
/// that could climb out of the packs directory — is refused.
fn pack_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl NavStore {
    /// The packs on the shelf: each manifest, with `size_bytes`
    /// measured from the zip itself. A manifest whose zip is
    /// gone is not listed — the shelf never promises air.
    pub fn list(&self) -> Vec<serde_json::Value> {
        let Some(dir) = &self.packs_dir else {
            return Vec::new();
        };
        let mut packs = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return packs;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            if !pack_id_ok(stem) {
                continue;
            }
            let Ok(text) = crate::state_seal::read_to_string(&path) else {
                continue;
            };
            let Ok(mut manifest) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            if manifest.get("id").and_then(|id| id.as_str()) != Some(stem) {
                continue;
            }
            let zip_path = dir.join(format!("{stem}.zip"));
            let Ok(metadata) = std::fs::metadata(&zip_path) else {
                continue;
            };
            if let Some(object) = manifest.as_object_mut() {
                object.insert(
                    "size_bytes".to_string(),
                    serde_json::Value::from(metadata.len()),
                );
            }
            packs.push(manifest);
        }
        packs.sort_by(|a, b| {
            let name = |pack: &serde_json::Value| {
                pack.get("name")
                    .and_then(|name| name.as_str())
                    .unwrap_or("")
                    .to_string()
            };
            name(a).cmp(&name(b))
        });
        packs
    }

    /// The file behind a pack id, and its true size — the
    /// download's whole authority. `None` for an unknown id, a
    /// malformed one, or a manifest without its zip.
    pub fn pack_file(&self, id: &str) -> Option<(PathBuf, u64)> {
        if !pack_id_ok(id) {
            return None;
        }
        let dir = self.packs_dir.as_ref()?;
        let manifest = dir.join(format!("{id}.json"));
        if !manifest.is_file() {
            return None;
        }
        let zip_path = dir.join(format!("{id}.zip"));
        let metadata = std::fs::metadata(&zip_path).ok()?;
        if !metadata.is_file() {
            return None;
        }
        Some((zip_path, metadata.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shelf() -> (tempfile::TempDir, NavStore) {
        let dir = tempfile::tempdir().expect("temp shelf");
        std::fs::write(
            dir.path().join("florida.json"),
            r#"{"id":"florida","name":"Florida","profiles":["car","bike","foot"]}"#,
        )
        .expect("manifest");
        std::fs::write(dir.path().join("florida.zip"), b"pack-bytes").expect("zip");
        // A manifest without its zip must not be listed.
        std::fs::write(
            dir.path().join("georgia.json"),
            r#"{"id":"georgia","name":"Georgia","profiles":["car"]}"#,
        )
        .expect("orphan manifest");
        let store = NavStore {
            packs_dir: Some(dir.path().to_path_buf()),
            traffic: std::sync::Mutex::new(TrafficState::default()),
            requests: std::sync::Mutex::new(Vec::new()),
            requests_path: None,
        };
        (dir, store)
    }

    #[test]
    fn list_measures_the_zip_and_skips_orphans() {
        let (_dir, store) = shelf();
        let packs = store.list();
        assert_eq!(packs.len(), 1);
        assert_eq!(packs[0]["id"], "florida");
        assert_eq!(packs[0]["size_bytes"], 10);
        assert_eq!(packs[0]["profiles"][0], "car");
    }

    #[test]
    fn pack_file_refuses_climbs_and_ghosts() {
        let (_dir, store) = shelf();
        let (path, size) = store.pack_file("florida").expect("florida stands");
        assert!(path.ends_with("florida.zip"));
        assert_eq!(size, 10);
        assert!(store.pack_file("../florida").is_none());
        assert!(store.pack_file("..").is_none());
        assert!(store.pack_file("Florida").is_none());
        assert!(store.pack_file("georgia").is_none());
        assert!(store.pack_file("nowhere").is_none());
    }

    #[test]
    fn an_empty_shelf_lists_nothing() {
        let store = NavStore {
            packs_dir: None,
            traffic: std::sync::Mutex::new(TrafficState::default()),
            requests: std::sync::Mutex::new(Vec::new()),
            requests_path: None,
        };
        assert!(store.list().is_empty());
        assert!(store.pack_file("florida").is_none());
    }
}

// ----------------------------------------------------------------
// TRAFFIC — the road hears its own speed, anonymously.
//
// While navigating, a member whose traffic switch stands ON
// offers movement probes: a road segment's id, the speed on
// it, and a five-minute time bucket — nothing else. The probe
// channel carries NO credential by design (see routes::nav):
// the app sends it without its session, and each trip speaks
// under a random salt the phone hashes fresh per trip, so the
// Core can count *distinct trips* on a segment without ever
// knowing whose. There is no member-shaped field anywhere in
// this state — anonymity here is construction, not promise.
//
// Raw probes are never written anywhere: contributions live in
// this memory only, and only for the window below. A segment
// publishes a speed only when at least TRAFFIC_MIN_DISTINCT
// distinct trips contributed inside the window — one driver's
// road is never another driver's news.
// ----------------------------------------------------------------

/// Probes are bucketed into five-minute buckets by the phone;
/// the window keeps the current bucket and the two before it —
/// a contribution lives at most fifteen minutes, in memory.
pub const TRAFFIC_BUCKET_SECONDS: u64 = 300;
pub const TRAFFIC_WINDOW_BUCKETS: u64 = 3;
/// The k in k-anonymity: fewer distinct trips than this and
/// the segment simply has no traffic, honestly.
pub const TRAFFIC_MIN_DISTINCT: usize = 3;
/// Intake bound: batches per minute across the whole house.
/// The probe channel is unauthenticated on purpose, so its
/// flood gate is global, blunt, and stated.
pub const TRAFFIC_MAX_BATCHES_PER_MINUTE: u32 = 240;
/// Probes per batch, at most — a minute of one drive, batched.
pub const TRAFFIC_MAX_PROBES_PER_BATCH: usize = 60;

/// One probe as it arrives: a segment, a speed, a bucket, and
/// the trip's salt hash. There is deliberately no field here
/// that could hold a name, a token, or a place.
#[derive(Debug, Clone, PartialEq)]
pub struct ProbeIn {
    pub edge: i64,
    pub speed_kmh: u32,
    pub bucket: u64,
    pub salt: String,
}

/// One published segment speed: the segment, the median of its
/// distinct trips' speeds, and how many trips spoke. Nothing
/// else is ever published — above all, never who.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct TrafficSegment {
    pub edge: i64,
    pub speed_kmh: u32,
    pub probes: usize,
}

/// The traffic memory: per (pack, segment), per trip-salt, the
/// latest (bucket, speed) that trip offered. Plus the intake
/// counter. This is the whole of it — when the Core stops, the
/// road forgets, and nothing on disk ever knew.
#[derive(Default)]
pub struct TrafficState {
    contributions:
        std::collections::HashMap<(String, i64), std::collections::HashMap<String, (u64, u32)>>,
    intake_minute: u64,
    intake_count: u32,
}

impl TrafficState {
    /// Drop every contribution older than the window.
    fn sweep(&mut self, now_bucket: u64) {
        let oldest = now_bucket.saturating_sub(TRAFFIC_WINDOW_BUCKETS - 1);
        self.contributions.retain(|_, salts| {
            salts.retain(|_, (bucket, _)| *bucket >= oldest);
            !salts.is_empty()
        });
    }
}

/// A salt is the SHA-256 of a per-trip random secret: exactly
/// 64 lowercase hex characters. Anything else is not a salt.
fn salt_ok(salt: &str) -> bool {
    salt.len() == 64
        && salt
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

impl NavStore {
    /// Take one batch of anonymous probes for a pack. Every
    /// probe is validated on its own (a bad one poisons only
    /// itself); the batch as a whole must name a pack that
    /// stands on the shelf and stay within the intake bound.
    /// Returns how many probes were taken.
    pub fn take_probes(
        &self,
        pack: &str,
        probes: &[ProbeIn],
        now_bucket: u64,
    ) -> Result<usize, String> {
        if self.pack_file(pack).is_none() {
            return Err("No such pack stands on this node's shelf.".to_string());
        }
        if probes.len() > TRAFFIC_MAX_PROBES_PER_BATCH {
            return Err("That batch carries more probes than a minute of road.".to_string());
        }
        let mut state = self
            .traffic
            .lock()
            .map_err(|_| "The road's traffic memory is tangled.".to_string())?;
        let minute = now_bucket / 60;
        if state.intake_minute != minute {
            state.intake_minute = minute;
            state.intake_count = 0;
        }
        if state.intake_count >= TRAFFIC_MAX_BATCHES_PER_MINUTE {
            return Err("The road is hearing too much at once.".to_string());
        }
        state.intake_count += 1;
        state.sweep(now_bucket);
        let mut taken = 0;
        for probe in probes {
            // A probe from the current or previous bucket is
            // fresh; older is memory, newer is fiction.
            if probe.bucket > now_bucket || probe.bucket + 1 < now_bucket {
                continue;
            }
            if probe.edge < 0 || probe.edge > i64::from(i32::MAX) {
                continue;
            }
            if probe.speed_kmh > 250 {
                continue;
            }
            if !salt_ok(&probe.salt) {
                continue;
            }
            let salts = state
                .contributions
                .entry((pack.to_string(), probe.edge))
                .or_default();
            let entry = salts
                .entry(probe.salt.clone())
                .or_insert((probe.bucket, probe.speed_kmh));
            if probe.bucket >= entry.0 {
                *entry = (probe.bucket, probe.speed_kmh);
            }
            taken += 1;
        }
        Ok(taken)
    }

    /// The pack's live traffic: only the segments where at
    /// least TRAFFIC_MIN_DISTINCT distinct trips spoke inside
    /// the window, each at the median of their speeds.
    pub fn traffic(&self, pack: &str, now_bucket: u64) -> Vec<TrafficSegment> {
        let Ok(mut state) = self.traffic.lock() else {
            return Vec::new();
        };
        state.sweep(now_bucket);
        let mut segments: Vec<TrafficSegment> = state
            .contributions
            .iter()
            .filter(|((pack_id, _), _)| pack_id == pack)
            .filter_map(|((_, edge), salts)| {
                if salts.len() < TRAFFIC_MIN_DISTINCT {
                    return None;
                }
                let mut speeds: Vec<u32> = salts.values().map(|(_, speed)| *speed).collect();
                speeds.sort_unstable();
                Some(TrafficSegment {
                    edge: *edge,
                    speed_kmh: speeds[speeds.len() / 2],
                    probes: salts.len(),
                })
            })
            .collect();
        segments.sort_by_key(|segment| segment.edge);
        segments
    }
}

#[cfg(test)]
mod traffic_tests {
    use super::*;

    fn shelf() -> (tempfile::TempDir, NavStore) {
        let dir = tempfile::tempdir().expect("temp shelf");
        std::fs::write(
            dir.path().join("florida.json"),
            r#"{"id":"florida","name":"Florida","profiles":["car"]}"#,
        )
        .expect("manifest");
        std::fs::write(dir.path().join("florida.zip"), b"pack-bytes").expect("zip");
        let store = NavStore {
            packs_dir: Some(dir.path().to_path_buf()),
            traffic: std::sync::Mutex::new(TrafficState::default()),
            requests: std::sync::Mutex::new(Vec::new()),
            requests_path: None,
        };
        (dir, store)
    }

    fn salt(n: u8) -> String {
        format!("{:064x}", n)
    }

    fn probe(edge: i64, speed: u32, bucket: u64, salt: String) -> ProbeIn {
        ProbeIn {
            edge,
            speed_kmh: speed,
            bucket,
            salt,
        }
    }

    #[test]
    fn three_distinct_trips_publish_a_segment_two_do_not() {
        let (_dir, store) = shelf();
        let now = 100;
        // Two trips on segment 7: silence — k is not met.
        store
            .take_probes(
                "florida",
                &[probe(7, 30, now, salt(1)), probe(7, 40, now, salt(2))],
                now,
            )
            .expect("batch taken");
        assert!(store.traffic("florida", now).is_empty());
        // The same trip twice is still one trip.
        store
            .take_probes("florida", &[probe(7, 90, now, salt(1))], now)
            .expect("batch taken");
        assert!(store.traffic("florida", now).is_empty());
        // A third distinct trip: the segment speaks, at the median.
        store
            .take_probes("florida", &[probe(7, 50, now, salt(3))], now)
            .expect("batch taken");
        let segments = store.traffic("florida", now);
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].edge, 7);
        assert_eq!(segments[0].speed_kmh, 50);
        assert_eq!(segments[0].probes, 3);
    }

    #[test]
    fn the_window_forgets() {
        let (_dir, store) = shelf();
        let now = 100;
        let batch: Vec<ProbeIn> = (1..=3).map(|n| probe(9, 25, now, salt(n))).collect();
        store.take_probes("florida", &batch, now).expect("taken");
        assert_eq!(store.traffic("florida", now).len(), 1);
        // Three buckets later the window has slid past them.
        assert!(
            store
                .traffic("florida", now + TRAFFIC_WINDOW_BUCKETS)
                .is_empty()
        );
    }

    #[test]
    fn published_traffic_carries_no_salt_and_no_names() {
        let (_dir, store) = shelf();
        let now = 100;
        let batch: Vec<ProbeIn> = (1..=3).map(|n| probe(4, 33, now, salt(n))).collect();
        store.take_probes("florida", &batch, now).expect("taken");
        let published = serde_json::to_string(&store.traffic("florida", now)).expect("json");
        for n in 1..=3 {
            assert!(
                !published.contains(&salt(n)),
                "a trip salt leaked into published traffic: {published}"
            );
        }
        let value: serde_json::Value = serde_json::from_str(&published).expect("value");
        let mut keys: Vec<&str> = value[0]
            .as_object()
            .expect("object")
            .keys()
            .map(|k| k.as_str())
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, vec!["edge", "probes", "speed_kmh"]);
    }

    #[test]
    fn bad_probes_poison_only_themselves() {
        let (_dir, store) = shelf();
        let now = 100;
        let batch = vec![
            probe(5, 30, now, salt(1)),
            probe(5, 30, now, "not-a-salt".to_string()),
            probe(5, 999, now, salt(2)),    // impossible speed
            probe(5, 30, now - 5, salt(3)), // stale bucket
            probe(-1, 30, now, salt(4)),    // impossible segment
            probe(5, 30, now + 9, salt(5)), // future bucket
        ];
        let taken = store.take_probes("florida", &batch, now).expect("taken");
        assert_eq!(taken, 1);
        // A pack that does not stand is refused whole.
        assert!(store.take_probes("georgia", &batch, now).is_err());
        assert!(store.take_probes("nowhere", &batch, now).is_err());
    }
}

// ----------------------------------------------------------------
// REQUESTS — a member asks for a region; the founder's bench
// answers.
//
// Packs are founder-built (the pipeline is a bench tool, not a
// button), so the road grows by asking: a member names the
// region they need, the ask lands in a small file in the state
// directory where the founder's CLI reads it, and when a pack
// answering to that name stands on the shelf — or the founder
// marks the ask built — the member's shelf shows it answered.
// A request is a letter, not a metric: it names its writer
// (requests are not probes; anonymity would defeat them), it
// persists, and it is never shared beyond the house.
// ----------------------------------------------------------------

/// The requests file's name inside the state directory.
pub const REQUESTS_FILE_NAME: &str = "nav-requests.json";
/// A region is named in a breath, not an essay.
pub const REQUEST_REGION_MAX_CHARS: usize = 120;
pub const REQUEST_NOTE_MAX_CHARS: usize = 300;
/// Open asks per member: enough for a life's travels, few
/// enough that the bench list stays a list a human reads.
pub const REQUEST_OPEN_MAX_PER_MEMBER: usize = 10;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RegionRequest {
    pub id: String,
    pub member: String,
    pub region: String,
    #[serde(default)]
    pub note: String,
    pub created_at: u64,
    /// The founder's own mark, set from the bench CLI when a
    /// pack was built by hand under a name the shelf-match
    /// cannot see. A shelf match answers a request on its own;
    /// this flag is the second road to the same word.
    #[serde(default)]
    pub built: bool,
}

/// Read the standing requests from the state directory. A
/// missing file is an empty bench; a file that will not parse
/// is spoken about and set aside — never silently trusted.
fn load_requests(state_dir: Option<&Path>) -> (Vec<RegionRequest>, Option<PathBuf>) {
    let Some(dir) = state_dir else {
        return (Vec::new(), None);
    };
    let path = dir.join(REQUESTS_FILE_NAME);
    if !path.is_file() {
        return (Vec::new(), Some(path));
    }
    match crate::state_seal::read_to_string(&path) {
        Ok(text) => match serde_json::from_str::<Vec<RegionRequest>>(&text) {
            Ok(requests) => {
                eprintln!(
                    "nav: {} region request(s) stand at the bench",
                    requests.len()
                );
                (requests, Some(path))
            }
            Err(error) => {
                eprintln!(
                    "nav: {} would not parse ({error}) — the bench starts empty",
                    path.display()
                );
                (Vec::new(), Some(path))
            }
        },
        Err(error) => {
            eprintln!("nav: could not read {} ({error})", path.display());
            (Vec::new(), Some(path))
        }
    }
}

/// The pack-id shape a region's name would take on the shelf:
/// lowercased, every run of other characters folded to one
/// dash, no dash at either end ("Northern Georgia!" →
/// "northern-georgia").
fn region_slug(region: &str) -> String {
    let mut slug = String::new();
    let mut dashed = false;
    for ch in region.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            dashed = false;
        } else if !slug.is_empty() && !dashed {
            slug.push('-');
            dashed = true;
        }
    }
    slug.trim_matches('-').to_string()
}

impl NavStore {
    /// Re-read the bench from its file. The founder's CLI is a
    /// second pair of hands on the same list — it marks asks
    /// built while this Core runs — so the file, not memory, is
    /// the shared truth: reads refresh from it, and a write
    /// refreshes before it lands so a mark is never overwritten
    /// by a stale memory. The file is tiny; the honesty is
    /// worth more than the bytes.
    fn refresh_requests(&self, requests: &mut Vec<RegionRequest>) {
        let Some(path) = &self.requests_path else {
            return;
        };
        if let Ok(text) = crate::state_seal::read_to_string(path)
            && let Ok(parsed) = serde_json::from_str::<Vec<RegionRequest>>(&text)
        {
            *requests = parsed;
        }
    }

    /// Write the requests back, whole — the file is small, the
    /// write is atomic (tmp + rename), and the mode is 0600:
    /// who asked for which road is the house's own business.
    fn save_requests(&self, requests: &[RegionRequest]) -> Result<(), String> {
        let Some(path) = &self.requests_path else {
            return Ok(());
        };
        let text = serde_json::to_string_pretty(requests)
            .map_err(|error| format!("The bench list would not write: {error}"))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)
            .map_err(|error| format!("The bench list would not write: {error}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp, path)
            .map_err(|error| format!("The bench list would not land: {error}"))?;
        Ok(())
    }

    /// Does a pack on the shelf already answer to this region —
    /// by the id the name would take, or by the manifest's own
    /// name for itself?
    fn pack_answers(&self, region: &str) -> bool {
        let slug = region_slug(region);
        self.list().iter().any(|pack| {
            pack.get("id").and_then(|id| id.as_str()) == Some(slug.as_str())
                || pack
                    .get("name")
                    .and_then(|name| name.as_str())
                    .map(|name| name.eq_ignore_ascii_case(region.trim()))
                    .unwrap_or(false)
        })
    }

    /// One request as the wire shows it: the ask, and whether
    /// the shelf (or the founder's mark) has answered it.
    fn request_view(&self, request: &RegionRequest, with_member: bool) -> serde_json::Value {
        let built = request.built || self.pack_answers(&request.region);
        let mut view = serde_json::json!({
            "id": request.id,
            "region": request.region,
            "note": request.note,
            "created_at": request.created_at,
            "status": if built { "built" } else { "waiting" },
        });
        if with_member {
            view["member"] = serde_json::Value::from(request.member.clone());
        }
        view
    }

    /// Leave an ask at the bench. Refusals are plain: an empty
    /// or overlong ask, a region already standing on the shelf,
    /// the same ask twice, or a bench already full of one
    /// member's travels.
    pub fn add_request(
        &self,
        member: &str,
        region: &str,
        note: &str,
        now: u64,
    ) -> Result<RegionRequest, String> {
        let region = region.trim();
        if region.is_empty() || region.chars().count() > REQUEST_REGION_MAX_CHARS {
            return Err("Name the region in a breath — a place, not an essay.".to_string());
        }
        let note = note.trim();
        if note.chars().count() > REQUEST_NOTE_MAX_CHARS {
            return Err("The note outgrew its margin.".to_string());
        }
        if self.pack_answers(region) {
            return Err("That region already stands on the shelf.".to_string());
        }
        let mut requests = self
            .requests
            .lock()
            .map_err(|_| "The bench list is tangled.".to_string())?;
        self.refresh_requests(&mut requests);
        let open: Vec<&RegionRequest> = requests
            .iter()
            .filter(|request| request.member == member && !request.built)
            .collect();
        if open
            .iter()
            .any(|request| request.region.eq_ignore_ascii_case(region))
        {
            return Err("That ask already stands at the bench.".to_string());
        }
        if open.len() >= REQUEST_OPEN_MAX_PER_MEMBER {
            return Err(format!(
                "The bench already holds {REQUEST_OPEN_MAX_PER_MEMBER} of your asks — \
                 let some land before asking for more road."
            ));
        }
        let request = RegionRequest {
            id: uuid::Uuid::new_v4().to_string(),
            member: member.to_string(),
            region: region.to_string(),
            note: note.to_string(),
            created_at: now,
            built: false,
        };
        requests.push(request.clone());
        self.save_requests(&requests)?;
        Ok(request)
    }

    /// A member's own asks, oldest first, each with its word.
    pub fn requests_for(&self, member: &str) -> Vec<serde_json::Value> {
        let Ok(mut requests) = self.requests.lock() else {
            return Vec::new();
        };
        self.refresh_requests(&mut requests);
        requests
            .iter()
            .filter(|request| request.member == member)
            .map(|request| self.request_view(request, false))
            .collect()
    }

    /// Every ask at the bench, oldest first, writers named —
    /// the founder's reading, and no one else's (the CLI is a
    /// founder's-hands tool; no route serves this).
    pub fn all_requests(&self) -> Vec<serde_json::Value> {
        let Ok(mut requests) = self.requests.lock() else {
            return Vec::new();
        };
        self.refresh_requests(&mut requests);
        requests
            .iter()
            .map(|request| self.request_view(request, true))
            .collect()
    }

    /// The founder's mark: this ask has been answered by hand.
    /// Returns false for an id the bench does not hold.
    pub fn mark_request_built(&self, id: &str) -> Result<bool, String> {
        let mut requests = self
            .requests
            .lock()
            .map_err(|_| "The bench list is tangled.".to_string())?;
        self.refresh_requests(&mut requests);
        let Some(request) = requests.iter_mut().find(|request| request.id == id) else {
            return Ok(false);
        };
        request.built = true;
        self.save_requests(&requests)?;
        Ok(true)
    }
}

/// The bench CLI's road in: the same state directory and
/// config the server itself resolves, so `macksie-core nav …`
/// reads the world the house actually keeps.
pub fn load_nav_store_cli() -> Result<NavStore, String> {
    let dir = crate::paths::state_dir(None)?;
    let config = crate::config::load_core_config(None)?;
    Ok(load_nav_store(Some(&dir), &config))
}

#[cfg(test)]
mod requests_tests {
    use super::*;

    fn bench() -> (tempfile::TempDir, NavStore) {
        let dir = tempfile::tempdir().expect("temp bench");
        // The shelf: one pack, Florida by name and id.
        std::fs::write(
            dir.path().join("florida.json"),
            r#"{"id":"florida","name":"Florida","profiles":["car"]}"#,
        )
        .expect("manifest");
        std::fs::write(dir.path().join("florida.zip"), b"pack-bytes").expect("zip");
        let store = NavStore {
            packs_dir: Some(dir.path().to_path_buf()),
            traffic: std::sync::Mutex::new(TrafficState::default()),
            requests: std::sync::Mutex::new(Vec::new()),
            requests_path: Some(dir.path().join(REQUESTS_FILE_NAME)),
        };
        (dir, store)
    }

    #[test]
    fn asks_stand_and_are_the_askers_own() {
        let (_dir, store) = bench();
        let placed = store
            .add_request("knight", "Georgia", "for the spring drive", 100)
            .expect("ask placed");
        assert_eq!(placed.region, "Georgia");
        let mine = store.requests_for("knight");
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0]["region"], "Georgia");
        assert_eq!(mine[0]["note"], "for the spring drive");
        assert_eq!(mine[0]["status"], "waiting");
        assert!(mine[0].get("member").is_none());
        // Another member's bench is not knight's to read here.
        assert!(store.requests_for("dame").is_empty());
        // The founder's reading names the writer.
        let all = store.all_requests();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0]["member"], "knight");
    }

    #[test]
    fn refusals_are_plain() {
        let (_dir, store) = bench();
        assert!(store.add_request("knight", "  ", "", 1).is_err());
        assert!(
            store
                .add_request("knight", &"x".repeat(REQUEST_REGION_MAX_CHARS + 1), "", 1)
                .is_err()
        );
        assert!(
            store
                .add_request(
                    "knight",
                    "Georgia",
                    &"x".repeat(REQUEST_NOTE_MAX_CHARS + 1),
                    1
                )
                .is_err()
        );
        // Florida already stands on the shelf, by name and by slug.
        assert!(store.add_request("knight", "Florida", "", 1).is_err());
        assert!(store.add_request("knight", "florida", "", 1).is_err());
        // The same ask twice stands once.
        store
            .add_request("knight", "Georgia", "", 1)
            .expect("first");
        assert!(store.add_request("knight", "georgia", "", 2).is_err());
        // The bench has a size: ten open asks, no more.
        for n in 0..REQUEST_OPEN_MAX_PER_MEMBER - 1 {
            store
                .add_request("knight", &format!("Region {n}"), "", 3)
                .expect("within the cap");
        }
        assert!(store.add_request("knight", "One Too Many", "", 4).is_err());
        // …but the cap is per member.
        store
            .add_request("dame", "Alabama", "", 5)
            .expect("dame's own bench");
    }

    #[test]
    fn the_shelf_answers_and_the_mark_answers() {
        let (dir, store) = bench();
        store.add_request("knight", "Georgia", "", 10).expect("ask");
        assert_eq!(store.requests_for("knight")[0]["status"], "waiting");
        // A pack lands whose manifest names itself Georgia.
        std::fs::write(
            dir.path().join("us-georgia.json"),
            r#"{"id":"us-georgia","name":"Georgia","profiles":["car"]}"#,
        )
        .expect("manifest");
        std::fs::write(dir.path().join("us-georgia.zip"), b"pack-bytes").expect("zip");
        assert_eq!(store.requests_for("knight")[0]["status"], "built");
        // And the founder's mark answers an ask no name matches.
        let other = store
            .add_request("knight", "The Panhandle", "", 11)
            .expect("ask");
        assert_eq!(store.requests_for("knight")[1]["status"], "waiting");
        assert!(store.mark_request_built(&other.id).expect("marked"));
        assert_eq!(store.requests_for("knight")[1]["status"], "built");
        assert!(!store.mark_request_built("no-such-id").expect("unknown id"));
    }

    #[test]
    fn asks_survive_a_reload() {
        let (dir, store) = bench();
        store
            .add_request("knight", "Georgia", "spring", 42)
            .expect("ask");
        let (loaded, path) = load_requests(Some(dir.path()));
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].region, "Georgia");
        assert_eq!(loaded[0].created_at, 42);
        assert_eq!(path, Some(dir.path().join(REQUESTS_FILE_NAME)));
        // The file is the house's business only.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join(REQUESTS_FILE_NAME))
                .expect("file")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn the_cli_and_the_core_share_one_bench() {
        // Two store instances over one state directory stand
        // for the running Core and the founder's CLI: a mark
        // made by one pair of hands is read by the other,
        // without a restart and without being overwritten.
        let (dir, core_side) = bench();
        let placed = core_side
            .add_request("knight", "Georgia", "", 7)
            .expect("ask");
        let cli_side = NavStore {
            packs_dir: Some(dir.path().to_path_buf()),
            traffic: std::sync::Mutex::new(TrafficState::default()),
            requests: std::sync::Mutex::new(Vec::new()),
            requests_path: Some(dir.path().join(REQUESTS_FILE_NAME)),
        };
        assert_eq!(cli_side.all_requests().len(), 1);
        assert!(cli_side.mark_request_built(&placed.id).expect("marked"));
        // The Core side reads the mark on its next look…
        assert_eq!(core_side.requests_for("knight")[0]["status"], "built");
        // …and a fresh ask from the Core side does not lose it.
        core_side
            .add_request("knight", "Alabama", "", 8)
            .expect("ask");
        let (reloaded, _) = load_requests(Some(dir.path()));
        assert_eq!(reloaded.len(), 2);
        assert!(reloaded[0].built);
        assert!(!reloaded[1].built);
    }

    #[test]
    fn slugs_take_the_shelfs_shape() {
        assert_eq!(region_slug("Florida"), "florida");
        assert_eq!(region_slug("Northern Georgia!"), "northern-georgia");
        assert_eq!(region_slug("  us--georgia "), "us-georgia");
        assert_eq!(region_slug("!!!"), "");
    }
}
