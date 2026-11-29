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
}

pub fn load_nav_store(state_dir: Option<&Path>, config: &CoreConfig) -> NavStore {
    let packs_dir = config
        .nav_packs_dir
        .as_ref()
        .map(PathBuf::from)
        .or_else(|| state_dir.map(|dir| dir.join(PACKS_DIR_NAME)));
    match &packs_dir {
        Some(dir) if dir.is_dir() => {
            let store = NavStore {
                packs_dir: Some(dir.clone()),
                traffic: std::sync::Mutex::new(TrafficState::default()),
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
            }
        }
        None => {
            eprintln!("nav: no state directory — the road's shelf stands empty");
            NavStore {
                packs_dir: None,
                traffic: std::sync::Mutex::new(TrafficState::default()),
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
            let Ok(text) = std::fs::read_to_string(&path) else {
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
    contributions: std::collections::HashMap<(String, i64), std::collections::HashMap<String, (u64, u32)>>,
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
            let entry = salts.entry(probe.salt.clone()).or_insert((probe.bucket, probe.speed_kmh));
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
            .take_probes("florida", &[probe(7, 30, now, salt(1)), probe(7, 40, now, salt(2))], now)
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
        let batch: Vec<ProbeIn> = (1..=3)
            .map(|n| probe(9, 25, now, salt(n)))
            .collect();
        store.take_probes("florida", &batch, now).expect("taken");
        assert_eq!(store.traffic("florida", now).len(), 1);
        // Three buckets later the window has slid past them.
        assert!(store.traffic("florida", now + TRAFFIC_WINDOW_BUCKETS).is_empty());
    }

    #[test]
    fn published_traffic_carries_no_salt_and_no_names() {
        let (_dir, store) = shelf();
        let now = 100;
        let batch: Vec<ProbeIn> = (1..=3)
            .map(|n| probe(4, 33, now, salt(n)))
            .collect();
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
            probe(5, 999, now, salt(2)),        // impossible speed
            probe(5, 30, now - 5, salt(3)),     // stale bucket
            probe(-1, 30, now, salt(4)),        // impossible segment
            probe(5, 30, now + 9, salt(5)),     // future bucket
        ];
        let taken = store.take_probes("florida", &batch, now).expect("taken");
        assert_eq!(taken, 1);
        // A pack that does not stand is refused whole.
        assert!(store.take_probes("georgia", &batch, now).is_err());
        assert!(store.take_probes("nowhere", &batch, now).is_err());
    }
}
