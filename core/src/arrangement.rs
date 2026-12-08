//! THE ARRANGEMENT — a member's own butterfly layout (Modules
//! Plan Part 1 + Part 4 Wave 1, founder-approved 2026-12-01).
//!
//! The butterfly's shape, names, and places never change. What
//! a member arranges is what HANGS in a space, which spaces sit
//! quiet, and which are pinned. That arrangement is a small,
//! legible file in the member's own keeping: it rests in
//! `arrangements.json` in the state dir (0600, tmp+rename
//! through the atomic private-file helper — the planner/wall
//! idiom), one entry per member. Because it lives in the state
//! dir, the member backup's recursive walk of that dir carries
//! it sealed with the rest of the member's world, and the
//! member's own file sync carries the state with it — NO new
//! transport was built for it, by design.
//!
//! The shape (the plan's "one small stable contract"):
//!
//! ```json
//! { "version": 1,
//!   "spaces": { "7": { "kit": "sentry", "quiet": false, "pinned": true } },
//!   "devices": {} }
//! ```
//!
//! - `spaces` records ONLY the spaces that differ from the
//!   house set: `kit` is the hung kit's Wall id or null (null =
//!   the home room stands), `quiet` and `pinned` are plain
//!   true/false. The house set itself is the empty map.
//! - `devices` is the per-device-copies map (plan choice 2):
//!   designed here in Wave 1, EMPTY by default, filled by
//!   Wave 3 (see the WAVE 3 SHAPE DECISION below).
//! - `version` is the layout version: a write naming a version
//!   this Core does not know is refused whole, so a newer app's
//!   file is never mangled by an older Core.
//!
//! WAVE 3 SHAPE DECISION (per-device copies, 2026-12-02):
//! A device copy records ONLY its differences from the
//! member's shared arrangement — the file's standing idiom
//! (only differences are ever recorded) applied one level
//! down. A copy's `spaces` holds just the spaces where this
//! device differs: an entry replaces the shared entry for
//! that space WHOLE (an explicit default entry — `"7": {}` —
//! is a real difference: it says the house default stands on
//! this device where the shared arrangement arranged
//! otherwise). Reading with a device key applies
//! shared-then-device (`effective_arrangement`); reading
//! without one returns the shared arrangement exactly as
//! before Wave 3, byte for byte, for every existing client.
//! A kit the copy hangs in a new space leaves the space the
//! shared arrangement hung it in — on this device the kit
//! hangs where the copy says, and nowhere else. A copy
//! holds no copies of its own: its `devices` is always
//! empty. The copy KEY is the device's own identity: the
//! joined device's id (`dev-…`, derived from its device
//! key — stable per device, and meaningless outside this
//! member's own file, where the map lives) when the client
//! presents it, else a plain device name the client
//! presents (the desktop shell's `device_name`). The shared
//! arrangement stays the default truth: a copy starts from
//! it (a fresh copy records no differences, so the device
//! sees the shared butterfly whole), and dropping a copy
//! returns the device to the shared arrangement whole.
//!
//! WAVE 2 SHAPE DECISION (stacks + the picker marker, 2026-12-01):
//! Wave 2 adds two fields — a per-space `stack` (the member's
//! own grouping ids, in the member's order) and a top-level
//! `picked` marker (the member has answered the module picker).
//! BOTH ride as v1-compatible additions, and the version STAYS
//! 1. Reasoning: every field on these shapes is serde-defaulted
//! and no arrangement shape denies unknown fields, so an older
//! Core reading a file that carries `stack`/`picked` ignores
//! them and keeps the member's kit/quiet/pins exactly; a newer
//! Core reading an older file defaults them (no stack, not
//! picked). A version bump to 2 would instead make every older
//! Core refuse the WHOLE file — hangs, quiets and pins
//! included — for a member who may never use a stack at all.
//! The version number is reserved for a change that truly
//! breaks the reading of the fields that already stand.
//!
//! THE FRAME, ENCODED HERE (not just in any face):
//! - Spaces 22 (Dù's post) and 33 (the Centre) are never
//!   modules: any entry for them is refused whole. Dù lives at
//!   22; the Centre is the member themselves (plan Part 1).
//! - FRAME_SPACES [1, 13, 31, 32] carry the house frame the
//!   plan names — "Core rooms — the door, Talk, safety, the
//!   Wall itself, backup — are part of the house frame and
//!   can't be unhung": Talk is space 1; safety is the Table
//!   (13 — the Round Table: cases, the Hunt, appeals — the
//!   house's safety court); the Wall itself is 31; backup
//!   stands in Files (32 — the desktop's sync/backup face).
//!   The door and backup-as-a-service are not spaces. A frame
//!   space's home room can be QUIETED and PINNED, never unhung:
//!   a `kit` on a frame space is refused whole.
//! - A kit hangs in ONE space only, must stand on the Wall,
//!   must be held by the member (their Wall shelf), and may
//!   not be hung in its own home space (it already lives
//!   there). Hanging displaces the home room, which stays as
//!   the first card of the space's stack (decided default 1).
//!
//! FAMILY (KIDS-MODE + the plan's kids paragraph): the family
//! version keeps every kit and has no Wall (the Wall roads'
//! standing gate), so on a family member's butterfly NOTHING
//! hangs — a hang in a family write is refused whole. Quiet
//! and pins on a child's butterfly are the parent's hand: a
//! child's own write is refused, and a linked parent writes
//! the child's quiet/pins (or resets them) through the family
//! road, exactly as a parent already sets a child's pins.
//!
//! Every write is validated WHOLE before anything is saved:
//! a bad write is refused whole, in plain sentences, and the
//! standing file is untouched.

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
    wall::KitEntry,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const ARRANGEMENTS_FILE: &str = "arrangements.json";

/// The layout version this Core writes and accepts.
pub const ARRANGEMENT_VERSION: u32 = 1;

/// Spaces that are never modules: 22 is Dù's post, 33 is the
/// Centre — the member themselves, Heaven and Hell.
pub const NEVER_SPACES: [u32; 2] = [22, 33];

/// Frame spaces whose home room cannot be unhung (quiet and
/// pin still allowed): 1 Talk, 13 the Table (safety), 31 the
/// Wall itself, 32 Files (backup). See the module doc.
pub const FRAME_SPACES: [u32; 4] = [1, 13, 31, 32];

pub const FAMILY_WRITE_WORDS: &str =
    "A family member's butterfly is arranged by their parent. The family version keeps every kit.";
pub const FAMILY_HANG_WORDS: &str =
    "Nothing hangs on a family member's butterfly. The family version keeps every kit.";

pub fn is_frame_space(space: u32) -> bool {
    FRAME_SPACES.contains(&space)
}

/// Spaces that may hold a stack of the member's own groupings
/// (Wave 2): 3 Play (collections), 7 Photos (albums), 30
/// All-Apps (app groups). A stack elsewhere is refused whole.
pub const STACK_SPACES: [u32; 3] = [3, 7, 30];

/// The most cards one space's stack may hold, groupings
/// counted (the home room and a hung kit stand in front of
/// them and are not counted here).
pub const MAX_STACK_CARDS: usize = 10;

/// One space's arrangement. All-default is the house set for
/// that space: home room standing, not quiet, not pinned.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SpaceArrangement {
    /// The hung kit's Wall id, or null when the home room stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kit: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub quiet: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub pinned: bool,
    /// The member's own grouping ids stacked in this space, in
    /// the member's order (Wave 2). The groupings themselves —
    /// their names and their members — live in the groupings
    /// store (`crate::groupings`); the arrangement carries only
    /// the order the member stacked them in. A v1-compatible
    /// addition: see the module doc.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stack: Vec<String>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl SpaceArrangement {
    pub fn is_default(&self) -> bool {
        self.kit.is_none() && !self.quiet && !self.pinned && self.stack.is_empty()
    }
}

/// A member's whole arrangement: the versioned layout file's
/// contents for one member.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Arrangement {
    pub version: u32,
    #[serde(default)]
    pub spaces: BTreeMap<u32, SpaceArrangement>,
    /// Per-device copies (Wave 3): keyed by a device's key
    /// (its joined device id, or a plain name the client
    /// presents), each holding ONLY its differences from
    /// this arrangement — see the module doc. Empty by
    /// default.
    #[serde(default)]
    pub devices: BTreeMap<String, Box<Arrangement>>,
    /// The module picker's standing answer (Wave 2): true once
    /// the member has met the picker — by picking, by taking
    /// the house set, or by choosing to arrange later. It rides
    /// in the arrangement file itself so the answer syncs with
    /// the arrangement and no second marker file can disagree
    /// with it. A v1-compatible addition: see the module doc.
    #[serde(default, skip_serializing_if = "is_false")]
    pub picked: bool,
}

impl Default for Arrangement {
    fn default() -> Self {
        Arrangement {
            version: ARRANGEMENT_VERSION,
            spaces: BTreeMap::new(),
            devices: BTreeMap::new(),
            picked: false,
        }
    }
}

/// The house set: the canonical arrangement a new member gets
/// and Reset restores.
pub fn house_set() -> Arrangement {
    Arrangement::default()
}

/// What validation needs to know about the Wall: the standing
/// kits (id -> home space, when the kit binds to a space) and
/// the ids this member holds on their shelf.
pub struct HangContext {
    pub kit_home: BTreeMap<String, Option<u32>>,
    pub held: Vec<String>,
    pub family: bool,
}

impl HangContext {
    pub fn from_wall(kits: &[KitEntry], held: Vec<String>, family: bool) -> Self {
        let kit_home = kits
            .iter()
            .map(|kit| {
                let home = if kit.binding.kind == "space" {
                    kit.binding.space
                } else {
                    None
                };
                (kit.id.clone(), home)
            })
            .collect();
        HangContext {
            kit_home,
            held,
            family,
        }
    }
}

/// Validate a whole arrangement against the frame and the
/// Wall. Plain sentences, first fault wins, nothing saved on
/// any fault — the caller validates before it writes.
pub fn validate_arrangement(arrangement: &Arrangement, ctx: &HangContext) -> AppResult<()> {
    if arrangement.version != ARRANGEMENT_VERSION {
        return Err(format!(
            "This arrangement is layout version {}, and this Core knows version {}. Nothing was saved.",
            arrangement.version, ARRANGEMENT_VERSION
        ));
    }
    if arrangement.devices.len() > 16 {
        return Err(
            "Too many per-device copies in one arrangement. Nothing was saved.".to_string(),
        );
    }
    for (device, copy) in &arrangement.devices {
        if device.is_empty() || device.len() > 64 {
            return Err(
                "A per-device copy needs a plain device name. Nothing was saved.".to_string(),
            );
        }
        // A device copy obeys the same frame as the arrangement
        // it copies (validated with an empty shelf of its own —
        // hangs inside a copy are checked against the same Wall).
        validate_arrangement(copy, ctx)?;
    }
    let mut hung: BTreeMap<&str, u32> = BTreeMap::new();
    for (space, entry) in &arrangement.spaces {
        if !(1..=33).contains(space) {
            return Err("The butterfly has 33 spaces. Nothing was saved.".to_string());
        }
        if NEVER_SPACES.contains(space) {
            return Err(format!(
                "Space {space} is never arranged. Dù's post and the Centre stand as they are. Nothing was saved."
            ));
        }
        // The stack (Wave 2): grouping ids in the member's
        // order, on a stack space only. Shape only is checked
        // here — the groupings themselves are the groupings
        // store's business, and a card whose grouping is gone
        // is skipped in words by the face, never a reason to
        // refuse the member's whole butterfly.
        if !entry.stack.is_empty() {
            if !STACK_SPACES.contains(space) {
                return Err(format!(
                    "Space {space} cannot hold a stack. Stacks live in Play (3), Photos (7), and All-Apps (30). Nothing was saved."
                ));
            }
            if entry.stack.len() > MAX_STACK_CARDS {
                return Err(format!(
                    "A space's stack holds at most {MAX_STACK_CARDS} groupings. Nothing was saved."
                ));
            }
            let mut seen: Vec<&str> = Vec::new();
            for id in &entry.stack {
                if id.is_empty()
                    || id.len() > 64
                    || !id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                {
                    return Err(
                        "A stack card needs a plain grouping name. Nothing was saved.".to_string(),
                    );
                }
                if seen.contains(&id.as_str()) {
                    return Err(format!(
                        "The grouping \"{id}\" is stacked twice in space {space}. Nothing was saved."
                    ));
                }
                seen.push(id.as_str());
            }
        }
        if entry.is_default() {
            continue;
        }
        if let Some(kit) = &entry.kit {
            if ctx.family {
                return Err(FAMILY_HANG_WORDS.to_string());
            }
            if is_frame_space(*space) {
                return Err(format!(
                    "Space {space} is part of the house frame — its home room cannot be unhung. It can be quieted or pinned. Nothing was saved."
                ));
            }
            if kit.is_empty() || kit.len() > 128 {
                return Err(crate::wall::no_such_kit());
            }
            let home = ctx.kit_home.get(kit).ok_or_else(crate::wall::no_such_kit)?;
            if !ctx.held.iter().any(|held| held == kit) {
                return Err(format!(
                    "The kit \"{kit}\" is not on your shelf. Take it down from the Wall first."
                ));
            }
            if *home == Some(*space) {
                return Err(format!(
                    "The kit \"{kit}\" already lives in space {space} — it is that space's home room."
                ));
            }
            if let Some(other) = hung.get(kit.as_str()) {
                return Err(format!(
                    "The kit \"{kit}\" already hangs in space {other}. A kit hangs in one space only. Nothing was saved."
                ));
            }
            hung.insert(kit.as_str(), *space);
        }
    }
    Ok(())
}

/// The arrangement as the roads answer it: the member's saved
/// arrangement, or the house set when none stands.
pub fn arrangement_json(arrangement: &Arrangement) -> serde_json::Value {
    serde_json::to_value(arrangement).unwrap_or(serde_json::Value::Null)
}

pub const DEVICE_KEY_WORDS: &str =
    "A per-device copy needs a plain device name. Nothing was saved.";

/// Clean a client-presented device key into the key a copy
/// stands under: trimmed, non-empty, at most 64 bytes — the
/// same bounds the whole-file validation puts on the map's
/// keys, so a key the roads accept is a key the file accepts.
pub fn device_key(raw: &str) -> Option<String> {
    let key = raw.trim();
    if key.is_empty() || key.len() > 64 {
        None
    } else {
        Some(key.to_string())
    }
}

/// The effective arrangement for one device: the shared
/// arrangement with the device's copy laid over it,
/// shared-then-device. With no copy standing this IS the
/// shared arrangement. Per space, a copy entry replaces the
/// shared entry whole; a kit the copy hangs somewhere leaves
/// the space the shared arrangement hung it in (the copy's
/// hang wins, and the kit still hangs in one space only);
/// entries that land on the house default leave the map, as
/// everywhere in this file. The answer still carries the
/// shared arrangement's own `devices` map — the copies are
/// the file's business, and a face reads them from the
/// shared arrangement, never from an effective view.
pub fn effective_arrangement(shared: &Arrangement, device: &str) -> Arrangement {
    let Some(copy) = shared.devices.get(device) else {
        return shared.clone();
    };
    let mut spaces: BTreeMap<u32, SpaceArrangement> = shared.spaces.clone();
    // Where the copy hangs each kit: kit id -> the space the
    // copy hangs it in.
    let copy_hangs: BTreeMap<&str, u32> = copy
        .spaces
        .iter()
        .filter_map(|(space, entry)| entry.kit.as_deref().map(|kit| (kit, *space)))
        .collect();
    for (space, entry) in spaces.iter_mut() {
        if let Some(kit) = &entry.kit {
            if let Some(copy_space) = copy_hangs.get(kit.as_str()) {
                if copy_space != space {
                    entry.kit = None;
                }
            }
        }
    }
    for (space, entry) in &copy.spaces {
        spaces.insert(*space, entry.clone());
    }
    spaces.retain(|_, entry| !entry.is_default());
    Arrangement {
        version: shared.version,
        spaces,
        devices: shared.devices.clone(),
        picked: shared.picked || copy.picked,
    }
}

/// A copy cleaned down to its differences from the shared
/// arrangement: an entry that matches the shared entry for
/// its space (a missing shared entry reads as the house
/// default) records no difference and leaves; an entry that
/// differs stays — an explicit house-default entry
/// included, since it overrides a standing shared entry.
/// The copy's own `devices` is emptied: a copy holds no
/// copies of its own.
fn clean_device_copy(shared: &Arrangement, copy: &Arrangement) -> Arrangement {
    let mut cleaned = copy.clone();
    cleaned.devices.clear();
    cleaned
        .spaces
        .retain(|space, entry| shared.spaces.get(space).cloned().unwrap_or_default() != *entry);
    cleaned
}

#[derive(Default, Deserialize, Serialize)]
struct ArrangementsData {
    #[serde(default)]
    members: BTreeMap<String, Arrangement>,
}

/// File-backed store for the arrangements: one snapshot file
/// in the state dir, the planner/wall discipline.
pub struct ArrangementStore {
    path: PathBuf,
    inner: Mutex<ArrangementsData>,
}

pub fn load_arrangement_store(base_dir: Option<&Path>) -> AppResult<ArrangementStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    ArrangementStore::load_from_path(dir.join(ARRANGEMENTS_FILE))
}

impl ArrangementStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: ArrangementsData = if path.exists() {
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the arrangements store: {error}"))?
        } else {
            ArrangementsData::default()
        };
        Ok(Self {
            path,
            inner: Mutex::new(data),
        })
    }

    fn save(&self, data: &ArrangementsData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the arrangements store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// The member's arrangement, or the house set when they
    /// have never arranged.
    pub fn for_member(&self, member: &str) -> Arrangement {
        let data = self.inner.lock().expect("arrangements store lock");
        data.members.get(member).cloned().unwrap_or_default()
    }

    /// Write the member's whole arrangement. Validated whole
    /// by the caller-shaped context BEFORE this is called with
    /// a standing value — and validated again here, so no road
    /// can save an unvalidated arrangement. A default entry
    /// (home room, not quiet, not pinned) is dropped on save:
    /// the file records only what differs from the house set.
    pub fn set(
        &self,
        member: &str,
        arrangement: Arrangement,
        ctx: &HangContext,
    ) -> AppResult<Arrangement> {
        validate_arrangement(&arrangement, ctx)?;
        let mut cleaned = arrangement.clone();
        cleaned.spaces.retain(|_, entry| !entry.is_default());
        let mut data = self.inner.lock().expect("arrangements store lock");
        if cleaned == Arrangement::default() {
            data.members.remove(member);
        } else {
            data.members.insert(member.to_string(), cleaned.clone());
        }
        self.save(&data)?;
        Ok(cleaned)
    }

    /// The device copy standing for a member under one
    /// device key, differences only, or None when the device
    /// follows the shared arrangement.
    pub fn device_copy(&self, member: &str, device: &str) -> Option<Arrangement> {
        let data = self.inner.lock().expect("arrangements store lock");
        data.members
            .get(member)
            .and_then(|arrangement| arrangement.devices.get(device))
            .map(|copy| (**copy).clone())
    }

    /// Save one device's copy. The copy is cleaned down to
    /// its differences from the shared arrangement, then the
    /// WHOLE file (shared + every copy) is validated whole
    /// against the frame and the Wall before anything is
    /// saved — the same discipline as every write here, so
    /// the frame and family rules hold inside copies exactly
    /// as they hold in the shared arrangement. Answers
    /// (the standing shared arrangement, the cleaned copy,
    /// the device's effective arrangement).
    pub fn set_device_copy(
        &self,
        member: &str,
        device: &str,
        copy: Arrangement,
        ctx: &HangContext,
    ) -> AppResult<(Arrangement, Arrangement, Arrangement)> {
        let mut data = self.inner.lock().expect("arrangements store lock");
        let shared = data.members.get(member).cloned().unwrap_or_default();
        let cleaned = clean_device_copy(&shared, &copy);
        let mut next = shared.clone();
        next.devices
            .insert(device.to_string(), Box::new(cleaned.clone()));
        validate_arrangement(&next, ctx)?;
        let effective = effective_arrangement(&next, device);
        if next == Arrangement::default() {
            data.members.remove(member);
        } else {
            data.members.insert(member.to_string(), next.clone());
        }
        self.save(&data)?;
        Ok((next, cleaned, effective))
    }

    /// Drop one device's copy: the device returns to the
    /// shared arrangement whole. Answers (the standing shared
    /// arrangement, whether a copy stood to drop). Dropping
    /// a copy that never stood is an honest no-op, the wall
    /// remove idiom — the shared arrangement is the answer
    /// either way.
    pub fn drop_device_copy(&self, member: &str, device: &str) -> AppResult<(Arrangement, bool)> {
        let mut data = self.inner.lock().expect("arrangements store lock");
        let mut next = data.members.get(member).cloned().unwrap_or_default();
        let stood = next.devices.remove(device).is_some();
        if stood {
            if next == Arrangement::default() {
                data.members.remove(member);
            } else {
                data.members.insert(member.to_string(), next.clone());
            }
            self.save(&data)?;
        }
        Ok((next, stood))
    }

    /// Reset to the house set: the member's entry is put down
    /// whole, and the house set is the answer. The picker's
    /// standing answer survives a reset — resetting your rooms
    /// is not un-answering the picker, and the picker must
    /// never ambush a member twice.
    pub fn reset(&self, member: &str) -> AppResult<Arrangement> {
        let mut data = self.inner.lock().expect("arrangements store lock");
        let picked = data.members.get(member).map(|a| a.picked).unwrap_or(false);
        data.members.remove(member);
        if picked {
            data.members.insert(
                member.to_string(),
                Arrangement {
                    picked: true,
                    ..Arrangement::default()
                },
            );
        }
        self.save(&data)?;
        Ok(Arrangement {
            picked,
            ..house_set()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wall::{KitBinding, KitLabel, KitSource};

    fn kit(id: &str, home: Option<u32>) -> KitEntry {
        KitEntry {
            id: id.to_string(),
            name: id.to_string(),
            one_word: "kit".to_string(),
            sigil: "K".to_string(),
            version: "1".to_string(),
            maker: "lab".to_string(),
            tier: crate::wall::TIER.to_string(),
            tier_words: crate::wall::TIER_WORDS.to_string(),
            open: true,
            price: "Free".to_string(),
            binding: KitBinding {
                kind: if home.is_some() {
                    "space"
                } else {
                    "channels-door"
                }
                .to_string(),
                space: home,
            },
            label: KitLabel {
                does: vec!["A lab kit.".to_string()],
                permissions: vec![],
                talks: "Nobody.".to_string(),
                keeps: "Nothing.".to_string(),
                updates: "By hand.".to_string(),
                uninstall: "Give it back.".to_string(),
            },
            source: KitSource {
                recipe_repo_head: None,
                fingerprint: "lab".to_string(),
            },
            published_at: 1,
        }
    }

    fn ctx(family: bool) -> HangContext {
        HangContext::from_wall(
            &[
                kit("sentry", Some(27)),
                kit("road", Some(28)),
                kit("channels", None),
            ],
            vec![
                "sentry".to_string(),
                "road".to_string(),
                "channels".to_string(),
            ],
            family,
        )
    }

    fn entry(kit: Option<&str>, quiet: bool, pinned: bool) -> SpaceArrangement {
        SpaceArrangement {
            kit: kit.map(str::to_string),
            quiet,
            pinned,
            stack: Vec::new(),
        }
    }

    fn store() -> (tempfile::TempDir, ArrangementStore) {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = ArrangementStore::load_from_path(dir.path().join(ARRANGEMENTS_FILE))
            .expect("store loads");
        (dir, store)
    }

    #[test]
    fn write_read_round_trip_and_reload() {
        let (_dir, store) = store();
        let mut arrangement = house_set();
        arrangement
            .spaces
            .insert(23, entry(Some("sentry"), false, true));
        arrangement.spaces.insert(4, entry(None, true, false));
        let saved = store
            .set("lab-knight", arrangement.clone(), &ctx(false))
            .expect("set");
        assert_eq!(saved, arrangement);
        assert_eq!(store.for_member("lab-knight"), arrangement);
        assert_eq!(store.for_member("nobody"), house_set());
        let reloaded =
            ArrangementStore::load_from_path(_dir.path().join(ARRANGEMENTS_FILE)).expect("reload");
        assert_eq!(reloaded.for_member("lab-knight"), arrangement);
    }

    #[test]
    fn frame_spaces_refuse_a_hang_but_take_quiet_and_pin() {
        let (_dir, store) = store();
        for space in FRAME_SPACES {
            let mut arrangement = house_set();
            arrangement
                .spaces
                .insert(space, entry(Some("sentry"), false, false));
            let error = store
                .set("lab-knight", arrangement, &ctx(false))
                .expect_err("frame hang refused");
            assert!(error.contains("house frame"), "{error}");
            assert_eq!(
                store.for_member("lab-knight"),
                house_set(),
                "nothing half-saved"
            );
            let mut arrangement = house_set();
            arrangement.spaces.insert(space, entry(None, true, true));
            store
                .set("lab-knight", arrangement, &ctx(false))
                .expect("quiet+pin on a frame space stands");
            store.reset("lab-knight").expect("reset");
        }
        for space in NEVER_SPACES {
            let mut arrangement = house_set();
            arrangement.spaces.insert(space, entry(None, true, false));
            assert!(
                store.set("lab-knight", arrangement, &ctx(false)).is_err(),
                "space {space} refuses any entry"
            );
            assert_eq!(store.for_member("lab-knight"), house_set());
        }
    }

    #[test]
    fn a_bad_write_is_refused_whole() {
        let (_dir, store) = store();
        let mut good = house_set();
        good.spaces.insert(23, entry(Some("sentry"), false, false));
        store
            .set("lab-knight", good.clone(), &ctx(false))
            .expect("good set");
        // Unknown kit, a kit in two spaces, a kit in its own
        // home, an unheld kit, a newer version: each refused,
        // and the standing arrangement never moves.
        let mut bad = house_set();
        bad.spaces.insert(23, entry(Some("nope"), false, false));
        assert!(store.set("lab-knight", bad, &ctx(false)).is_err());
        let mut bad = house_set();
        bad.spaces.insert(23, entry(Some("sentry"), false, false));
        bad.spaces.insert(24, entry(Some("sentry"), false, false));
        assert!(store.set("lab-knight", bad, &ctx(false)).is_err());
        let mut bad = house_set();
        bad.spaces.insert(27, entry(Some("sentry"), false, false));
        assert!(store.set("lab-knight", bad, &ctx(false)).is_err());
        let mut newer = good.clone();
        newer.version = 99;
        assert!(store.set("lab-knight", newer, &ctx(false)).is_err());
        assert_eq!(store.for_member("lab-knight"), good);
    }

    #[test]
    fn a_family_arrangement_refuses_every_hang() {
        let (_dir, store) = store();
        let mut arrangement = house_set();
        arrangement
            .spaces
            .insert(23, entry(Some("sentry"), false, false));
        let error = store
            .set("lab-kid", arrangement, &ctx(true))
            .expect_err("family hang refused");
        assert_eq!(error, FAMILY_HANG_WORDS);
        let mut arrangement = house_set();
        arrangement.spaces.insert(23, entry(None, true, true));
        store
            .set("lab-kid", arrangement, &ctx(true))
            .expect("a parent's quiet+pin stands");
    }

    #[test]
    fn reset_restores_the_house_set() {
        let (_dir, store) = store();
        let mut arrangement = house_set();
        arrangement
            .spaces
            .insert(23, entry(Some("road"), false, true));
        store
            .set("lab-knight", arrangement, &ctx(false))
            .expect("set");
        let reset = store.reset("lab-knight").expect("reset");
        assert_eq!(reset, house_set());
        assert_eq!(store.for_member("lab-knight"), house_set());
    }

    #[test]
    fn wave2_stack_round_trip_and_shape_rules() {
        let (_dir, store) = store();
        let mut arrangement = house_set();
        let mut e = entry(None, false, false);
        e.stack = vec!["album-trip".to_string(), "album-cats".to_string()];
        arrangement.spaces.insert(7, e);
        let saved = store
            .set("lab-knight", arrangement.clone(), &ctx(false))
            .expect("stack set");
        assert_eq!(saved, arrangement);
        assert_eq!(store.for_member("lab-knight"), arrangement);
        // A stack on a space that cannot hold one is refused whole.
        let mut bad = house_set();
        let mut e = entry(None, false, false);
        e.stack = vec!["album-trip".to_string()];
        bad.spaces.insert(9, e);
        assert!(store.set("lab-knight", bad, &ctx(false)).is_err());
        // The same grouping twice in one stack is refused whole.
        let mut bad = house_set();
        let mut e = entry(None, false, false);
        e.stack = vec!["album-trip".to_string(), "album-trip".to_string()];
        bad.spaces.insert(3, e);
        assert!(store.set("lab-knight", bad, &ctx(false)).is_err());
        assert_eq!(
            store.for_member("lab-knight"),
            arrangement,
            "the standing stack never moved"
        );
    }

    #[test]
    fn wave2_a_v1_file_without_stack_or_picked_reads_as_the_house_shape() {
        // A file written before Wave 2: no `stack`, no `picked`.
        // It parses with the defaults — the v1-compatible ride.
        let raw = r#"{ "version": 1, "spaces": { "4": { "quiet": true } }, "devices": {} }"#;
        let parsed: Arrangement = serde_json::from_str(raw).expect("v1 file parses");
        assert!(!parsed.picked);
        assert!(parsed.spaces[&4].stack.is_empty());
        // And a file WITH the new fields parses under the same
        // version — an older Core ignores them the same way.
        let raw = r#"{ "version": 1, "picked": true, "spaces": { "30": { "stack": ["grp-games"] } }, "devices": {} }"#;
        let parsed: Arrangement = serde_json::from_str(raw).expect("wave 2 file parses");
        assert!(parsed.picked);
        assert_eq!(parsed.spaces[&30].stack, vec!["grp-games".to_string()]);
    }

    #[test]
    fn wave2_picked_alone_persists_and_survives_reset() {
        let (_dir, store) = store();
        let picked_only = Arrangement {
            picked: true,
            ..house_set()
        };
        let saved = store
            .set("lab-knight", picked_only.clone(), &ctx(false))
            .expect("picked set");
        assert_eq!(saved, picked_only);
        assert_eq!(
            store.for_member("lab-knight"),
            picked_only,
            "the marker is not dropped as a default"
        );
        let reset = store.reset("lab-knight").expect("reset");
        assert!(reset.picked, "reset keeps the picker's answer");
        assert_eq!(store.for_member("lab-knight"), picked_only);
    }

    #[test]
    fn wave3_a_copy_starts_from_shared_and_applies_only_to_its_device() {
        let (_dir, store) = store();
        let mut shared = house_set();
        shared.spaces.insert(4, entry(None, true, false));
        shared.spaces.insert(9, entry(None, false, true));
        store
            .set("lab-knight", shared.clone(), &ctx(false))
            .expect("shared set");
        // A fresh copy records no differences: the device sees
        // the shared butterfly whole — the copy starts FROM
        // the current shared state.
        let (standing, copy, effective) = store
            .set_device_copy("lab-knight", "lab-desk", house_set(), &ctx(false))
            .expect("make copy");
        assert_eq!(copy.spaces.len(), 0, "a fresh copy is differences-nothing");
        assert_eq!(
            effective.spaces, shared.spaces,
            "the device sees the shared butterfly whole"
        );
        assert_eq!(standing.devices.len(), 1);
        assert_eq!(
            store.device_copy("lab-knight", "lab-desk"),
            Some(copy.clone())
        );
        assert_eq!(store.device_copy("lab-knight", "lab-phone"), None);
        // Now a difference: quiet space 9 on this desk only.
        let mut difference = house_set();
        difference.spaces.insert(9, entry(None, true, true));
        let (_standing, copy, effective) = store
            .set_device_copy("lab-knight", "lab-desk", difference, &ctx(false))
            .expect("save difference");
        assert_eq!(copy.spaces.len(), 1, "only the difference is recorded");
        assert!(effective.spaces[&9].quiet && effective.spaces[&9].pinned);
        assert!(
            effective.spaces[&4].quiet,
            "the shared entries still stand under the copy"
        );
        // Another device — and no device at all — see the
        // shared truth untouched.
        let other = effective_arrangement(&store.for_member("lab-knight"), "lab-phone");
        assert_eq!(other.spaces, shared.spaces);
        assert!(
            !store.for_member("lab-knight").spaces[&9].quiet,
            "the shared file never moved"
        );
        // The copy survives a reload from the file.
        let reloaded =
            ArrangementStore::load_from_path(_dir.path().join(ARRANGEMENTS_FILE)).expect("reload");
        assert_eq!(reloaded.device_copy("lab-knight", "lab-desk"), Some(copy));
    }

    #[test]
    fn wave3_a_copy_records_only_its_differences() {
        let (_dir, store) = store();
        let mut shared = house_set();
        shared.spaces.insert(4, entry(None, true, false));
        store
            .set("lab-knight", shared, &ctx(false))
            .expect("shared set");
        // An entry identical to the shared entry is no
        // difference and leaves the copy; a house-default
        // entry over a standing shared entry IS a difference
        // (on this desk, space 4 stands unquieted).
        let mut copy = house_set();
        copy.spaces.insert(4, entry(None, false, false));
        copy.spaces.insert(5, entry(None, true, false));
        let (_standing, cleaned, effective) = store
            .set_device_copy("lab-knight", "lab-desk", copy, &ctx(false))
            .expect("save copy");
        assert_eq!(cleaned.spaces.len(), 2, "both real differences stand");
        assert!(
            cleaned.spaces.contains_key(&4),
            "the explicit default override is a difference"
        );
        assert!(
            !effective.spaces.contains_key(&4),
            "space 4 stands at the house default on this desk"
        );
        assert!(effective.spaces[&5].quiet);
        // Saving the shared entry back as the copy's entry
        // erases that difference — the copy shrinks to what
        // still differs.
        let mut copy = house_set();
        copy.spaces.insert(4, entry(None, true, false));
        copy.spaces.insert(5, entry(None, true, false));
        let (_standing, cleaned, _effective) = store
            .set_device_copy("lab-knight", "lab-desk", copy, &ctx(false))
            .expect("save copy again");
        assert_eq!(cleaned.spaces.len(), 1);
        assert!(cleaned.spaces.contains_key(&5));
    }

    #[test]
    fn wave3_drop_returns_the_device_to_shared_whole() {
        let (_dir, store) = store();
        let mut shared = house_set();
        shared.spaces.insert(4, entry(None, true, false));
        store
            .set("lab-knight", shared.clone(), &ctx(false))
            .expect("shared set");
        let mut difference = house_set();
        difference.spaces.insert(4, entry(None, false, true));
        store
            .set_device_copy("lab-knight", "lab-desk", difference, &ctx(false))
            .expect("save difference");
        let (standing, stood) = store
            .drop_device_copy("lab-knight", "lab-desk")
            .expect("drop");
        assert!(stood);
        assert_eq!(standing, shared, "the shared arrangement stands as it was");
        assert_eq!(store.device_copy("lab-knight", "lab-desk"), None);
        assert_eq!(
            effective_arrangement(&store.for_member("lab-knight"), "lab-desk").spaces,
            shared.spaces,
            "the device reads the shared truth again"
        );
        // Dropping again is an honest no-op.
        let (_standing, stood) = store
            .drop_device_copy("lab-knight", "lab-desk")
            .expect("drop again");
        assert!(!stood);
    }

    #[test]
    fn wave3_frame_and_family_rules_hold_inside_copies() {
        let (_dir, store) = store();
        // Space 22 in a copy: refused whole.
        let mut copy = house_set();
        copy.spaces.insert(22, entry(None, true, false));
        assert!(
            store
                .set_device_copy("lab-knight", "lab-desk", copy, &ctx(false))
                .is_err()
        );
        // A hang on a frame space inside a copy: refused whole.
        let mut copy = house_set();
        copy.spaces.insert(1, entry(Some("sentry"), false, false));
        assert!(
            store
                .set_device_copy("lab-knight", "lab-desk", copy, &ctx(false))
                .is_err()
        );
        // A family hang inside a copy: the family sentence.
        let mut copy = house_set();
        copy.spaces.insert(23, entry(Some("sentry"), false, false));
        let error = store
            .set_device_copy("lab-kid", "lab-desk", copy, &ctx(true))
            .expect_err("family hang in a copy refused");
        assert_eq!(error, FAMILY_HANG_WORDS);
        // A bad device key never reaches the store's map: the
        // key cleaner refuses it before any road saves.
        assert_eq!(device_key(""), None);
        assert_eq!(device_key("   "), None);
        assert_eq!(device_key(&"x".repeat(65)), None);
        assert_eq!(device_key("  lab-desk  "), Some("lab-desk".to_string()));
        assert_eq!(
            store.device_copy("lab-knight", "lab-desk"),
            None,
            "nothing half-saved"
        );
        // A plain hang inside a copy stands, checked against
        // the same Wall.
        let mut copy = house_set();
        copy.spaces.insert(23, entry(Some("sentry"), false, false));
        store
            .set_device_copy("lab-knight", "lab-desk", copy, &ctx(false))
            .expect("a hang inside a copy stands");
    }

    #[test]
    fn wave3_a_kit_the_copy_moves_leaves_its_shared_space() {
        let (_dir, store) = store();
        let mut shared = house_set();
        shared
            .spaces
            .insert(23, entry(Some("sentry"), false, false));
        store
            .set("lab-knight", shared, &ctx(false))
            .expect("shared set");
        // On this desk the sentry hangs in 24 instead: the
        // copy's hang wins, space 23's home room stands, and
        // the kit still hangs in exactly one space.
        let mut difference = house_set();
        difference
            .spaces
            .insert(24, entry(Some("sentry"), false, false));
        let (_standing, _copy, effective) = store
            .set_device_copy("lab-knight", "lab-desk", difference, &ctx(false))
            .expect("move the kit on this desk");
        assert!(
            !effective.spaces.contains_key(&23),
            "the home room stands in 23 on this desk"
        );
        assert_eq!(effective.spaces[&24].kit.as_deref(), Some("sentry"));
        let hangs: Vec<u32> = effective
            .spaces
            .iter()
            .filter(|(_, entry)| entry.kit.as_deref() == Some("sentry"))
            .map(|(space, _)| *space)
            .collect();
        assert_eq!(
            hangs,
            vec![24],
            "a kit hangs in one space only, on every device"
        );
    }

    #[test]
    fn wave3_an_old_file_without_the_devices_slot_still_loads() {
        // A file written before the slot existed at all: no
        // `devices` key. It parses with the empty default —
        // and one WITH a standing copy loads the copy whole.
        let raw = r#"{ "version": 1, "spaces": { "4": { "quiet": true } } }"#;
        let parsed: Arrangement = serde_json::from_str(raw).expect("pre-slot file parses");
        assert!(parsed.devices.is_empty());
        let raw = r#"{ "version": 1, "spaces": {}, "devices": { "lab-desk": { "version": 1, "spaces": { "9": { "pinned": true } }, "devices": {} } } }"#;
        let parsed: Arrangement = serde_json::from_str(raw).expect("file with a copy parses");
        let effective = effective_arrangement(&parsed, "lab-desk");
        assert!(effective.spaces[&9].pinned);
        assert_eq!(effective_arrangement(&parsed, "lab-phone").spaces.len(), 0);
    }

    #[test]
    fn default_entries_are_not_written_down() {
        let (_dir, store) = store();
        let mut arrangement = house_set();
        arrangement.spaces.insert(9, entry(None, false, false));
        arrangement.spaces.insert(10, entry(None, true, false));
        let saved = store
            .set("lab-knight", arrangement, &ctx(false))
            .expect("set");
        assert!(
            !saved.spaces.contains_key(&9),
            "a default entry is the house set, not a line in the file"
        );
        assert!(saved.spaces.contains_key(&10));
    }
}
