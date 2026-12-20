//! LOCATION SHARING — where a member is, for exactly the people
//! they chose, and for nobody else, ever.
//!
//! The consent law, as ordered by the founder (2026-11-29):
//!
//! - Sharing is **off by default**. It turns on only by the
//!   member's own hand (the app's switch, which is this store's
//!   `set_sharing(name, true)` and nothing else).
//! - While the flag is off, the phone sends nothing — and if a
//!   position arrives anyway, this store **refuses it**. The
//!   refusal is here, not just in the app, so no client bug or
//!   curious hand can make the Core hold what was not offered.
//! - Turning off **wipes the stored position**. Off means the
//!   server keeps nothing: not the last fix, not a shadow of it.
//! - The store holds the **latest position only** per member.
//!   There is no history and no track log, by construction —
//!   there is no field in which a second position could live.
//! - A position is visible to exactly one audience: the member's
//!   invite circle (their inviter and their invitees — see
//!   `accounts::AccountsStore::invite_circle`). No public surface
//!   reads this store; no anonymous read exists.
//!
//! The file is `locations.json` in the state directory, written
//! 0600 through the atomic private-file helper, on every change.

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const LOCATION_FILE: &str = "locations.json";

/// One position: where, how sure, and when. `at` is unix seconds.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Position {
    pub lat: f64,
    pub lon: f64,
    pub accuracy_m: f64,
    pub at: u64,
}

impl Position {
    /// The shape of a believable fix. Coordinates off the Earth,
    /// a negative or absurd accuracy, or a non-finite number are
    /// refused before they can be stored.
    pub fn validate(&self) -> Result<(), String> {
        if !self.lat.is_finite() || !(-90.0..=90.0).contains(&self.lat) {
            return Err("That latitude is not on this Earth.".to_string());
        }
        if !self.lon.is_finite() || !(-180.0..=180.0).contains(&self.lon) {
            return Err("That longitude is not on this Earth.".to_string());
        }
        if !self.accuracy_m.is_finite() || !(0.0..=100_000.0).contains(&self.accuracy_m) {
            return Err("That accuracy is not believable.".to_string());
        }
        Ok(())
    }
}

/// One member's standing in the store: the consent flag and —
/// only while the flag stands — the latest position.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct MemberLocation {
    #[serde(default)]
    sharing: bool,
    #[serde(default)]
    position: Option<Position>,
}

#[derive(Default, Serialize, Deserialize)]
struct LocationData {
    #[serde(default)]
    members: BTreeMap<String, MemberLocation>,
}

/// Why a publish was refused. The route maps these to status
/// codes; the store itself only knows the law.
#[derive(Debug, PartialEq)]
pub enum PublishError {
    /// The member's sharing flag is off. Nothing was stored.
    NotSharing,
    /// The position itself is not believable.
    Invalid(String),
    /// The store could not keep what was offered (a disk
    /// failure) — the caller's 500, never the member's fault.
    Store(String),
}

impl std::fmt::Display for PublishError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PublishError::NotSharing => {
                write!(f, "Sharing is off — nothing is kept while it is off.")
            }
            PublishError::Invalid(why) => write!(f, "{why}"),
            PublishError::Store(why) => write!(f, "{why}"),
        }
    }
}

/// The location store: one Mutex-guarded snapshot, written
/// through to disk on every mutation (the accounts store's
/// pattern).
pub struct LocationStore {
    path: PathBuf,
    inner: Mutex<LocationData>,
}

pub fn load_location_store(base_dir: Option<&Path>) -> AppResult<LocationStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    let path = dir.join(LOCATION_FILE);
    let data = if path.exists() {
        let bytes = crate::state_seal::read(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        serde_json::from_slice::<LocationData>(&bytes)
            .map_err(|error| format!("Could not parse {}: {error}", path.display()))?
    } else {
        LocationData::default()
    };
    // The law survives even a hand-edited file: a stored position
    // whose flag says off is no position at all. Drop it on load
    // rather than let it linger where a reader could find it.
    let mut data = data;
    for member in data.members.values_mut() {
        if !member.sharing {
            member.position = None;
        }
    }
    Ok(LocationStore {
        path,
        inner: Mutex::new(data),
    })
}

impl LocationStore {
    fn save(&self, data: &LocationData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize location store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// The member's consent flag. Absent from the store = off:
    /// never opted in is exactly as off as opted out.
    pub fn sharing(&self, name: &str) -> bool {
        let data = self.inner.lock().expect("location store lock");
        data.members.get(name).map(|m| m.sharing).unwrap_or(false)
    }

    /// The member's own hand on the switch. Turning off wipes the
    /// stored position in the same write — there is no moment at
    /// which the flag is off and a position remains.
    pub fn set_sharing(&self, name: &str, on: bool) -> AppResult<()> {
        let mut data = self.inner.lock().expect("location store lock");
        let member = data.members.entry(name.to_string()).or_default();
        member.sharing = on;
        if !on {
            member.position = None;
        }
        self.save(&data)
    }

    /// Offer a position. Accepted **only** while the member's
    /// sharing flag stands; refused — and nothing stored — while
    /// it does not. The latest accepted fix replaces the last:
    /// the store cannot remember a journey.
    pub fn publish(&self, name: &str, position: Position) -> Result<(), PublishError> {
        position.validate().map_err(PublishError::Invalid)?;
        let mut data = self.inner.lock().expect("location store lock");
        let member = data.members.entry(name.to_string()).or_default();
        if !member.sharing {
            return Err(PublishError::NotSharing);
        }
        member.position = Some(position);
        self.save(&data).map_err(PublishError::Store)?;
        Ok(())
    }

    /// The member's own latest position — and only while they
    /// share. With the flag off this is `None` even if a position
    /// somehow stood in the file (the load pass already dropped
    /// those; this is the second lock on the same door).
    pub fn own_position(&self, name: &str) -> Option<Position> {
        let data = self.inner.lock().expect("location store lock");
        data.members
            .get(name)
            .filter(|m| m.sharing)
            .and_then(|m| m.position)
    }

    /// The positions a viewer may see: for each name in their
    /// invite circle, that member's latest position **if that
    /// member is sharing**. A circle member who is off, or who
    /// has never published, simply does not appear — absence is
    /// the whole of what the viewer learns about them.
    pub fn visible_positions(&self, circle: &[String]) -> Vec<(String, Position)> {
        let data = self.inner.lock().expect("location store lock");
        circle
            .iter()
            .filter_map(|name| {
                let member = data.members.get(name)?;
                if member.sharing {
                    member.position.map(|pos| (name.clone(), pos))
                } else {
                    None
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn fix(lat: f64, at: u64) -> Position {
        Position {
            lat,
            lon: -85.68,
            accuracy_m: 12.0,
            at,
        }
    }

    #[test]
    fn publish_is_refused_while_sharing_is_off() {
        let dir = TempDir::new().expect("tempdir");
        let store = load_location_store(Some(dir.path())).expect("store");
        // Never opted in at all.
        assert_eq!(
            store.publish("dame", fix(30.44, 100)),
            Err(PublishError::NotSharing)
        );
        assert_eq!(store.own_position("dame"), None);
        // Opted in, then back out: still refused.
        store.set_sharing("dame", true).expect("on");
        store.set_sharing("dame", false).expect("off");
        assert_eq!(
            store.publish("dame", fix(30.44, 100)),
            Err(PublishError::NotSharing)
        );
    }

    #[test]
    fn turning_off_wipes_the_position_on_disk_and_in_memory() {
        let dir = TempDir::new().expect("tempdir");
        let store = load_location_store(Some(dir.path())).expect("store");
        store.set_sharing("dame", true).expect("on");
        store.publish("dame", fix(30.4419, 100)).expect("publish");
        assert_eq!(store.own_position("dame"), Some(fix(30.4419, 100)));

        store.set_sharing("dame", false).expect("off");
        assert!(!store.sharing("dame"));
        assert_eq!(store.own_position("dame"), None);
        assert!(store.visible_positions(&["dame".to_string()]).is_empty());

        // The file itself holds nothing: the coordinates are gone,
        // not merely unlisted.
        let text = crate::state_seal::read_to_string(dir.path().join(LOCATION_FILE)).expect("file");
        assert!(
            !text.contains("30.4419"),
            "a wiped position must not linger in the file: {text}"
        );
        // And a fresh load agrees.
        let reloaded = load_location_store(Some(dir.path())).expect("reload");
        assert_eq!(reloaded.own_position("dame"), None);
        // Back on is a clean slate: no resurrection of the old fix.
        reloaded.set_sharing("dame", true).expect("on again");
        assert_eq!(reloaded.own_position("dame"), None);
    }

    #[test]
    fn only_the_latest_position_is_kept() {
        let dir = TempDir::new().expect("tempdir");
        let store = load_location_store(Some(dir.path())).expect("store");
        store.set_sharing("knight", true).expect("on");
        store.publish("knight", fix(30.0, 100)).expect("first");
        store.publish("knight", fix(31.0, 200)).expect("second");
        assert_eq!(store.own_position("knight"), Some(fix(31.0, 200)));
        let text = crate::state_seal::read_to_string(dir.path().join(LOCATION_FILE)).expect("file");
        assert!(
            !text.contains("30.0,"),
            "no history: the first fix must be replaced, not kept: {text}"
        );
    }

    #[test]
    fn unbelieveable_positions_are_refused() {
        let dir = TempDir::new().expect("tempdir");
        let store = load_location_store(Some(dir.path())).expect("store");
        store.set_sharing("knight", true).expect("on");
        assert!(matches!(
            store.publish("knight", fix(91.0, 100)),
            Err(PublishError::Invalid(_))
        ));
        assert!(matches!(
            store.publish(
                "knight",
                Position {
                    lat: f64::NAN,
                    lon: 0.0,
                    accuracy_m: 1.0,
                    at: 1
                }
            ),
            Err(PublishError::Invalid(_))
        ));
        assert_eq!(store.own_position("knight"), None);
    }

    #[test]
    fn visible_positions_show_only_sharing_circle_members() {
        let dir = TempDir::new().expect("tempdir");
        let store = load_location_store(Some(dir.path())).expect("store");
        // dame shares; knight never opted in; mabel shares but is
        // not in the circle asked about.
        store.set_sharing("dame", true).expect("dame on");
        store.publish("dame", fix(30.44, 100)).expect("dame fix");
        store.set_sharing("mabel", true).expect("mabel on");
        store.publish("mabel", fix(31.5, 100)).expect("mabel fix");

        let circle = vec!["dame".to_string(), "knight".to_string()];
        let seen = store.visible_positions(&circle);
        assert_eq!(seen, vec![("dame".to_string(), fix(30.44, 100))]);
    }
}
