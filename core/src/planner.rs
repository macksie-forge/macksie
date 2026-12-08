//! LISTS & HABITS — the member's own planner (founder directive
//! 2026-11-29: "Macksie gets its own built-in todo lists, habits,
//! and reminders — this shit should be built into macksie too").
//! The working model is the founder's Google Tasks setup:
//! separate lists per domain, and reminders that buzz from the
//! lists.
//!
//! PRIVATE BY NATURE: a member's lists are theirs alone. They
//! are never shared, never indexed, and never enter any search
//! or another member's answer. Every road is owner-only, and
//! another member's list or item id answers with the same plain
//! 404 as an id that does not stand at all — no oracle.
//!
//! Family accounts are allowed: lists are private, and nothing
//! in the family canon bars a kid's own list, so there is NO
//! family gate here (unlike the business rooms of W3). A kid's
//! lists are the kid's alone, like anyone's.
//!
//! Storage follows the houses/work/papers idiom: the planner
//! rests in `planner.json` in the state dir (0600, tmp+rename
//! through the atomic private-file helper).
//!
//! Habits: an item in a kind=habits list carries `days` — the
//! set of day-stamps (YYYY-MM-DD) it was done on — instead of a
//! single done flag. Marking a habit done marks TODAY, and a
//! member's day is the day where they are, as their phone
//! reports it: the phone offers its local day, and the Core
//! reads habits by that day everywhere — stamps, done_today,
//! open counts, and the reminder sweep. The Core keeps the
//! last offered day as the member's anchor, so even the
//! reminder sweep reads habits by the member's day, advanced
//! by the whole UTC days elapsed since the offer; a member
//! whose phone has never offered a day reads by the Core's
//! UTC day. An offer that does not parse or stands more than
//! two days from the Core's UTC day is never an error — the
//! reading falls back silently, because a member's act must
//! never fail over a clock. The kept set is capped at
//! [`HABIT_DAYS_CAP`] stamps; the oldest are shed first.
//!
//! Repeat: a plain list item may repeat daily or weekly. When
//! a repeating item is marked done, it stands done for that
//! instance and a fresh instance is born with the next due
//! (daily +1 day, weekly +7 days, from the due — or from now
//! when the item had no due). No RRULE engine; the simple
//! honest shape.

use crate::{
    accounts::AccountsStore,
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
    server::AppState,
    wake::{self, WakePublisher},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use uuid::Uuid;

pub const PLANNER_FILE: &str = "planner.json";

pub const NAME_MAX_CHARS: usize = 60;
pub const WORDS_MAX_CHARS: usize = 200;

/// The most day-stamps one habit item keeps. A daily habit
/// reaches the cap after more than a year of days; the oldest
/// stamps are shed first, so the recent record always stands.
pub const HABIT_DAYS_CAP: usize = 400;

const DAY_SECONDS: u64 = 86_400;

/// One list of the planner: a plain list, or a habits list
/// whose items carry day-stamps instead of a done flag.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PlannerList {
    pub id: String,
    pub owner: String,
    pub name: String,
    /// `list` or `habits` — plain words on the wire.
    pub kind: String,
    pub created_at: u64,
    /// Last mutation time (unix seconds), stamped by every
    /// mutation. Defaulted so planner files from before sync
    /// stamps stood load with 0 ("never stamped").
    #[serde(default)]
    pub updated_at: u64,
}

/// One item of a list. On a plain list, `done`/`done_at` carry
/// the reading. On a habits list, `days` carries it and `done`
/// stays false forever.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PlannerItem {
    pub id: String,
    pub list_id: String,
    pub words: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub done_at: Option<u64>,
    #[serde(default)]
    pub due_at: Option<u64>,
    #[serde(default)]
    pub remind_at: Option<u64>,
    /// When the reminder knock for this item fired. Set once,
    /// by the sweep, before the knock is attempted — so a
    /// restart never re-fires a reminder that already knocked.
    #[serde(default)]
    pub reminded_at: Option<u64>,
    /// `none`, `daily`, or `weekly` — plain words on the wire.
    #[serde(default = "repeat_none")]
    pub repeat: String,
    /// Habit day-stamps (YYYY-MM-DD), oldest first. Empty on
    /// plain list items.
    #[serde(default)]
    pub days: Vec<String>,
    /// Habit weekday pattern: 0=Sunday..6=Saturday. Empty = every day.
    /// Habits only; plain items always keep it empty.
    #[serde(default)]
    pub weekdays: Vec<u8>,
    pub created_at: u64,
    /// Last mutation time (unix seconds), stamped by every
    /// mutation (edit, done/undone, habit day-stamp, rebirth).
    /// Defaulted so old planner files load with 0.
    #[serde(default)]
    pub updated_at: u64,
}

/// A deletion tombstone: proof that a list or item stood and
/// was deleted at `deleted_at`, so a stale copy arriving later
/// from another node cannot resurrect it. `list_id` names the
/// holding list for an item tombstone and is empty for a list
/// tombstone (whose `id` IS the list's id).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PlannerTombstone {
    pub id: String,
    pub owner: String,
    #[serde(default)]
    pub list_id: String,
    pub deleted_at: u64,
}

/// The planner slice carried node-to-node by same-identity
/// sync (see `crate::sync`): one owner's lists, items, and
/// tombstones changed since the puller's watermark.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct PlannerSlice {
    #[serde(default)]
    pub lists: Vec<PlannerList>,
    #[serde(default)]
    pub items: Vec<PlannerItem>,
    #[serde(default)]
    pub tombstones: Vec<PlannerTombstone>,
}

/// Tombstones younger than this are NEVER pruned: a node that
/// has been offline longer than the retention window could
/// still hold a pre-deletion copy, and a pruned tombstone
/// would let that copy resurrect the record. 90 days errs
/// large on purpose.
pub const TOMBSTONE_RETENTION_SECS: u64 = 90 * 86_400;

/// Generous per-owner tombstone cap. Only tombstones OLDER
/// than the retention window may be shed, oldest first, and
/// only past this cap — so in practice the store keeps every
/// tombstone for at least 90 days no matter what.
pub const TOMBSTONE_CAP_PER_OWNER: usize = 5_000;

/// The account -> sync-identity mapping, defined once and used
/// by both the serving and the merging side of planner sync:
/// the planner owner for a sync identity is the identity's
/// first DNS label, lowercased. Identity
/// `labmember.example` serves and accepts account `labmember`
/// — matching how planner owners are normalized account names
/// (`normalize` lowercases them). An identity with an empty
/// first label maps to no owner, and syncs no planner data.
pub fn planner_owner_for_identity(identity: &str) -> Option<String> {
    let first = identity.trim().split('.').next()?.trim().to_lowercase();
    if first.is_empty() { None } else { Some(first) }
}

/// Record (or refresh) a tombstone, then prune conservatively:
/// only past [`TOMBSTONE_CAP_PER_OWNER`] for the owner, only
/// tombstones older than [`TOMBSTONE_RETENTION_SECS`] relative
/// to `now`, oldest first.
fn record_tombstone(data: &mut PlannerData, tombstone: PlannerTombstone, now: u64) {
    match data
        .tombstones
        .iter_mut()
        .find(|standing| standing.id == tombstone.id)
    {
        Some(standing) => {
            if tombstone.deleted_at >= standing.deleted_at {
                *standing = tombstone;
            }
        }
        None => data.tombstones.push(tombstone),
    }
    prune_tombstones(data, now);
}

fn prune_tombstones(data: &mut PlannerData, now: u64) {
    let cutoff = now.saturating_sub(TOMBSTONE_RETENTION_SECS);
    let mut owners: Vec<String> = data.tombstones.iter().map(|t| t.owner.clone()).collect();
    owners.sort();
    owners.dedup();
    for owner in owners {
        let count = data.tombstones.iter().filter(|t| t.owner == owner).count();
        if count <= TOMBSTONE_CAP_PER_OWNER {
            continue;
        }
        let mut excess = count - TOMBSTONE_CAP_PER_OWNER;
        let mut candidates: Vec<(u64, String)> = data
            .tombstones
            .iter()
            .filter(|t| t.owner == owner && t.deleted_at <= cutoff)
            .map(|t| (t.deleted_at, t.id.clone()))
            .collect();
        candidates.sort();
        let mut drop_ids: Vec<String> = Vec::new();
        for (_, id) in candidates {
            if excess == 0 {
                break;
            }
            drop_ids.push(id);
            excess -= 1;
        }
        data.tombstones.retain(|t| !drop_ids.contains(&t.id));
    }
}

/// Weekday (0=Sunday..6=Saturday) of a YYYY-MM-DD stamp.
pub fn weekday_of(stamp: &str) -> Option<u8> {
    let days = parse_day(stamp)?;
    Some((((days + 4) % 7 + 7) % 7) as u8)
}

pub fn valid_weekdays(input: Option<&[u8]>) -> AppResult<Vec<u8>> {
    let Some(input) = input else {
        return Ok(Vec::new());
    };
    let mut out: Vec<u8> = Vec::new();
    for day in input {
        if *day > 6 {
            return Err("Weekdays are numbers from 0 (Sunday) to 6 (Saturday).".to_string());
        }
        if !out.contains(day) {
            out.push(*day);
        }
    }
    out.sort_unstable();
    Ok(out)
}

fn repeat_none() -> String {
    "none".to_string()
}

/// The Core's UTC day for a unix time, as a YYYY-MM-DD stamp.
/// This is the fallback day — a member's own day, when their
/// phone has offered one, stands in [`PlannerStore::resolve_day`].
pub fn day_stamp(now: u64) -> String {
    // Civil-from-days (Howard Hinnant's algorithm): days since
    // 1970-01-01 -> year, month, day, with plain arithmetic.
    stamp_from_days((now / DAY_SECONDS) as i64)
}

/// Render a count of days since 1970-01-01 as a YYYY-MM-DD
/// stamp (the same civil math [`day_stamp`] renders by).
pub fn day_at(days: i64) -> String {
    stamp_from_days(days)
}

/// Parse a strict YYYY-MM-DD stamp into days since
/// 1970-01-01. Strict means exactly ten characters, dashes at
/// positions 4 and 7, digits everywhere else, and a REAL
/// calendar date: the days-from-civil count (Howard Hinnant's
/// inverse of the civil-from-days math in [`stamp_from_days`])
/// must render back to the very same stamp, so a day like
/// 2026-02-30 — which the arithmetic would roll into March —
/// parses to nothing.
pub fn parse_day(stamp: &str) -> Option<i64> {
    let bytes = stamp.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    if !bytes
        .iter()
        .enumerate()
        .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
    {
        return None;
    }
    let year: i64 = stamp[0..4].parse().ok()?;
    let month: i64 = stamp[5..7].parse().ok()?;
    let day: i64 = stamp[8..10].parse().ok()?;
    let shifted = if month <= 2 { year - 1 } else { year };
    let era = if shifted >= 0 { shifted } else { shifted - 399 } / 400;
    let yoe = shifted - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    if day_at(days) == stamp {
        Some(days)
    } else {
        None
    }
}

fn stamp_from_days(days: i64) -> String {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02}")
}

/// Whether this item reads done on the day `today`:
/// a habit by its stamps, a plain item by its flag.
fn done_on(item: &PlannerItem, habit: bool, today: &str) -> bool {
    if habit {
        item.days.iter().any(|day| day == today)
    } else {
        item.done
    }
}

/// A list as the roads show it, with its open count: plain
/// items not yet done, or habits not yet done today.
pub fn list_json(list: &PlannerList, open: usize) -> Value {
    json!({
        "id": list.id,
        "name": list.name,
        "kind": list.kind,
        "open": open,
        "created_at": list.created_at,
    })
}

/// An item as the roads show it. A habit item answers its day
/// stamps and whether today stands among them; a plain item
/// answers its done flag and when it was done.
pub fn item_json(item: &PlannerItem, habit: bool, today: &str) -> Value {
    if habit {
        json!({
            "id": item.id,
            "list_id": item.list_id,
            "words": item.words,
            "days": item.days,
            "done_today": done_on(item, true, today),
            "due_at": item.due_at,
            "remind_at": item.remind_at,
            "repeat": item.repeat,
            "weekdays": item.weekdays,
            "created_at": item.created_at,
        })
    } else {
        json!({
            "id": item.id,
            "list_id": item.list_id,
            "words": item.words,
            "done": item.done,
            "done_at": item.done_at,
            "due_at": item.due_at,
            "remind_at": item.remind_at,
            "repeat": item.repeat,
            "weekdays": item.weekdays,
            "created_at": item.created_at,
        })
    }
}

/// A member's own day as their phone last reported it: the
/// day stamp the phone offered, and the Core time (`at`, a
/// unix time) of the report. The anchor lets every reading
/// that has no fresh offer — above all the reminder sweep —
/// still read habits by the member's day: the anchor's day
/// advanced by the whole UTC days elapsed since the report.
#[derive(Clone, Debug, PartialEq)]
pub struct DueReminder {
    pub owner: String,
    pub item_id: String,
    pub list_id: String,
    pub words: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct DayAnchor {
    pub owner: String,
    pub day: String,
    pub at: u64,
}

/// A standing anchor's reading of a member's day at `now`:
/// the anchor's day advanced by the whole UTC days elapsed
/// since the report (never backwards — a report from a clock
/// ahead of the Core's still reads as its own day).
fn anchored_day(anchors: &[DayAnchor], owner: &str, now: u64) -> Option<String> {
    let anchor = anchors.iter().find(|anchor| anchor.owner == owner)?;
    let anchor_days = parse_day(&anchor.day)?;
    let elapsed = (now / DAY_SECONDS) as i64 - (anchor.at / DAY_SECONDS) as i64;
    if elapsed <= 0 {
        Some(anchor.day.clone())
    } else {
        Some(day_at(anchor_days + elapsed))
    }
}

#[derive(Default, Deserialize, Serialize)]
struct PlannerData {
    #[serde(default)]
    lists: Vec<PlannerList>,
    #[serde(default)]
    items: Vec<PlannerItem>,
    /// Members' day anchors. Defaulted so planner files from
    /// before anchors stood load unchanged.
    #[serde(default)]
    day_anchors: Vec<DayAnchor>,
    /// Deletion tombstones for sync. Defaulted so planner
    /// files from before tombstones stood load unchanged.
    #[serde(default)]
    tombstones: Vec<PlannerTombstone>,
}

/// File-backed store for the planner: one snapshot file.
pub struct PlannerStore {
    path: PathBuf,
    inner: Mutex<PlannerData>,
}

fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

pub fn no_such_list() -> String {
    "No such list.".to_string()
}

pub fn no_such_item() -> String {
    "No such item.".to_string()
}

fn valid_name(name: &str) -> AppResult<String> {
    let name = name.trim().to_string();
    if name.is_empty() || name.chars().count() > NAME_MAX_CHARS {
        return Err("A list's name is 1 to 60 letters.".to_string());
    }
    Ok(name)
}

pub fn load_planner_store(base_dir: Option<&Path>) -> AppResult<PlannerStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    PlannerStore::load_from_path(dir.join(PLANNER_FILE))
}

impl PlannerStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: PlannerData = if path.exists() {
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the planner store: {error}"))?
        } else {
            PlannerData::default()
        };
        Ok(Self {
            path,
            inner: Mutex::new(data),
        })
    }

    fn save(&self, data: &PlannerData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the planner store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// Found a list: the caller stands as its owner. The kind
    /// is a plain word — `list` or `habits`.
    pub fn create_list(
        &self,
        caller: &str,
        name: &str,
        kind: &str,
        now: u64,
    ) -> AppResult<PlannerList> {
        let caller = normalize(caller);
        let name = valid_name(name)?;
        let kind = kind.trim().to_ascii_lowercase();
        if kind != "list" && kind != "habits" {
            return Err("A list's kind is list or habits.".to_string());
        }
        let list = PlannerList {
            id: Uuid::new_v4().to_string(),
            owner: caller,
            name,
            kind,
            created_at: now,
            updated_at: now,
        };
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        data.lists.push(list.clone());
        self.save(&data)?;
        Ok(list)
    }

    /// Resolve the caller's day for a reading at `now`: the
    /// day where the member is, as their phone reports it.
    ///
    /// An offered day that parses and stands within two days
    /// of the Core's UTC day is honored, and stands as the
    /// caller's anchor (saved only when the anchor changed).
    /// With no usable offer, a standing anchor answers — its
    /// day advanced by the whole UTC days elapsed since the
    /// report. With no anchor, the Core's UTC day answers.
    /// An invalid or out-of-window offer is never an error:
    /// it falls back silently, because a member's act must
    /// never fail over a clock.
    pub fn resolve_day(&self, caller: &str, now: u64, offered: Option<&str>) -> AppResult<String> {
        let caller = normalize(caller);
        if let Some(offered) = offered {
            if let Some(offered_days) = parse_day(offered) {
                let utc_days = (now / DAY_SECONDS) as i64;
                if (offered_days - utc_days).abs() <= 2 {
                    let anchor = DayAnchor {
                        owner: caller.clone(),
                        day: offered.to_string(),
                        at: now,
                    };
                    let mut data = self
                        .inner
                        .lock()
                        .map_err(|_| "Planner lock failed".to_string())?;
                    match data
                        .day_anchors
                        .iter_mut()
                        .find(|standing| standing.owner == caller)
                    {
                        Some(standing) if *standing == anchor => {}
                        Some(standing) => {
                            *standing = anchor;
                            self.save(&data)?;
                        }
                        None => {
                            data.day_anchors.push(anchor);
                            self.save(&data)?;
                        }
                    }
                    return Ok(offered.to_string());
                }
            }
        }
        let data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        Ok(anchored_day(&data.day_anchors, &caller, now).unwrap_or_else(|| day_stamp(now)))
    }

    /// Every list the caller owns, oldest first, each with its
    /// open count for the member's day `today` (resolved by
    /// [`Self::resolve_day`] at the roads).
    pub fn lists_for(&self, caller: &str, today: &str) -> AppResult<Vec<(PlannerList, usize)>> {
        let caller = normalize(caller);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        Ok(data
            .lists
            .iter()
            .filter(|list| list.owner == caller)
            .map(|list| {
                let habit = list.kind == "habits";
                let open = data
                    .items
                    .iter()
                    .filter(|item| item.list_id == list.id && !done_on(item, habit, &today))
                    .count();
                (list.clone(), open)
            })
            .collect())
    }

    /// One list as its owner may know it: `None` when the list
    /// does not stand OR it is another member's — the planner's
    /// no-oracle shape, so the two are one answer.
    pub fn list_for_owner(&self, id: &str, caller: &str) -> AppResult<Option<PlannerList>> {
        let caller = normalize(caller);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        Ok(data
            .lists
            .iter()
            .find(|list| list.id == id && list.owner == caller)
            .cloned())
    }

    /// A list's items, oldest first. The caller must own the
    /// list (checked by [`Self::list_for_owner`] at the roads);
    /// this is the store's own read once ownership stands.
    pub fn items_of(&self, list_id: &str) -> AppResult<Vec<PlannerItem>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        Ok(data
            .items
            .iter()
            .filter(|item| item.list_id == list_id)
            .cloned()
            .collect())
    }

    /// Add an item to one of the caller's lists. Another
    /// member's list answers with the no-oracle sentence.
    pub fn add_item(
        &self,
        caller: &str,
        list_id: &str,
        words: &str,
        due_at: Option<u64>,
        remind_at: Option<u64>,
        repeat: Option<&str>,
        now: u64,
    ) -> AppResult<PlannerItem> {
        self.add_item_with_weekdays(caller, list_id, words, due_at, remind_at, repeat, None, now)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_item_with_weekdays(
        &self,
        caller: &str,
        list_id: &str,
        words: &str,
        due_at: Option<u64>,
        remind_at: Option<u64>,
        repeat: Option<&str>,
        weekdays: Option<&[u8]>,
        now: u64,
    ) -> AppResult<PlannerItem> {
        let caller = normalize(caller);
        let words = words.trim().to_string();
        if words.is_empty() || words.chars().count() > WORDS_MAX_CHARS {
            return Err("An item's words are 1 to 200 letters.".to_string());
        }
        let repeat = match repeat {
            None => "none".to_string(),
            Some(word) => {
                let word = word.trim().to_ascii_lowercase();
                if word != "none" && word != "daily" && word != "weekly" {
                    return Err("An item repeats never, daily, or weekly.".to_string());
                }
                word
            }
        };
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        let list = data
            .lists
            .iter()
            .find(|list| list.id == list_id && list.owner == caller)
            .ok_or_else(no_such_list)?;
        if list.kind == "habits" && repeat != "none" {
            return Err("A habit does not repeat. Its days are its record.".to_string());
        }
        let weekdays = valid_weekdays(weekdays)?;
        if list.kind != "habits" && !weekdays.is_empty() {
            return Err("Weekdays belong to habits.".to_string());
        }
        let item = PlannerItem {
            id: Uuid::new_v4().to_string(),
            list_id: list_id.to_string(),
            words,
            done: false,
            done_at: None,
            due_at,
            remind_at,
            reminded_at: None,
            repeat,
            days: Vec::new(),
            weekdays,
            created_at: now,
            updated_at: now,
        };
        data.items.push(item.clone());
        self.save(&data)?;
        Ok(item)
    }

    /// The list that holds an item, as the item's owner may
    /// know it: the item and its list, or the no-oracle
    /// sentence when the item does not stand or is not theirs.
    fn item_and_list(
        data: &PlannerData,
        caller: &str,
        item_id: &str,
    ) -> AppResult<(PlannerItem, PlannerList)> {
        let item = data
            .items
            .iter()
            .find(|item| item.id == item_id)
            .cloned()
            .ok_or_else(no_such_item)?;
        let list = data
            .lists
            .iter()
            .find(|list| list.id == item.list_id && list.owner == caller)
            .cloned()
            .ok_or_else(no_such_item)?;
        Ok((item, list))
    }

    /// Edit one of the caller's items. Only fields given are changed.
    /// Changing `remind_at` re-arms the reminder (clears reminded_at);
    /// done/days state is otherwise untouched.
    #[allow(clippy::too_many_arguments)]
    pub fn edit_item(
        &self,
        caller: &str,
        item_id: &str,
        words: Option<&str>,
        due_at: Option<Option<u64>>,
        remind_at: Option<Option<u64>>,
        repeat: Option<&str>,
        weekdays: Option<&[u8]>,
        now: u64,
    ) -> AppResult<PlannerItem> {
        let caller = normalize(caller);
        let words = match words {
            Some(w) => {
                let w = w.trim().to_string();
                if w.is_empty() || w.chars().count() > WORDS_MAX_CHARS {
                    return Err("An item's words are 1 to 200 letters.".to_string());
                }
                Some(w)
            }
            None => None,
        };
        let repeat = match repeat {
            Some(word) => {
                let word = word.trim().to_ascii_lowercase();
                if word != "none" && word != "daily" && word != "weekly" {
                    return Err("An item repeats never, daily, or weekly.".to_string());
                }
                Some(word)
            }
            None => None,
        };
        let weekdays = match weekdays {
            Some(w) => Some(valid_weekdays(Some(w))?),
            None => None,
        };
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        let (item, list) = Self::item_and_list(&data, &caller, item_id)?;
        let habit = list.kind == "habits";
        if habit {
            if let Some(r) = &repeat {
                if r != "none" {
                    return Err("A habit does not repeat. Its days are its record.".to_string());
                }
            }
        } else if let Some(w) = &weekdays {
            if !w.is_empty() {
                return Err("Weekdays belong to habits.".to_string());
            }
        }
        let stored = data
            .items
            .iter_mut()
            .find(|s| s.id == item.id)
            .expect("item stands");
        if let Some(w) = words {
            stored.words = w;
        }
        if let Some(d) = due_at {
            stored.due_at = d;
        }
        if let Some(r) = remind_at {
            if stored.remind_at != r {
                stored.remind_at = r;
                stored.reminded_at = None;
            }
        }
        if let Some(r) = repeat {
            stored.repeat = r;
        }
        if let Some(w) = weekdays {
            stored.weekdays = w;
        }
        stored.updated_at = now;
        let out = stored.clone();
        self.save(&data)?;
        Ok(out)
    }

    /// Mark an item done. On a habits list this stamps the
    /// member's day `today` (resolved by [`Self::resolve_day`])
    /// onto the item's days — stamping a day that already
    /// stands changes nothing. On a plain list the item stands
    /// done, and a repeating item also births its next
    /// instance, which is answered beside it.
    pub fn mark_done(
        &self,
        caller: &str,
        item_id: &str,
        now: u64,
        today: &str,
    ) -> AppResult<(PlannerItem, Option<PlannerItem>)> {
        let caller = normalize(caller);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        let (item, list) = Self::item_and_list(&data, &caller, item_id)?;
        let habit = list.kind == "habits";
        let mut next = None;
        let item = {
            let stored = data
                .items
                .iter_mut()
                .find(|stored| stored.id == item.id)
                .expect("item stands");
            if habit {
                if !stored.days.iter().any(|day| day.as_str() == today) {
                    stored.days.push(today.to_string());
                    // Shed the oldest stamps past the cap, so
                    // the recent record always stands whole.
                    if stored.days.len() > HABIT_DAYS_CAP {
                        let excess = stored.days.len() - HABIT_DAYS_CAP;
                        stored.days.drain(..excess);
                    }
                    stored.updated_at = now;
                }
            } else if !stored.done {
                stored.done = true;
                stored.done_at = Some(now);
                stored.updated_at = now;
                if stored.repeat == "daily" || stored.repeat == "weekly" {
                    let step = if stored.repeat == "daily" {
                        DAY_SECONDS
                    } else {
                        7 * DAY_SECONDS
                    };
                    // The next instance is due one step after
                    // this one's due — or one step after now
                    // when this one had no due. A reminder rides
                    // the same step, so it stays the same
                    // distance ahead of the due.
                    let born = PlannerItem {
                        id: Uuid::new_v4().to_string(),
                        list_id: stored.list_id.clone(),
                        words: stored.words.clone(),
                        done: false,
                        done_at: None,
                        due_at: Some(stored.due_at.map_or(now + step, |due| due + step)),
                        remind_at: stored.remind_at.map(|remind| remind + step),
                        reminded_at: None,
                        repeat: stored.repeat.clone(),
                        days: Vec::new(),
                        weekdays: Vec::new(),
                        created_at: now,
                        updated_at: now,
                    };
                    next = Some(born);
                }
            }
            stored.clone()
        };
        if let Some(born) = &next {
            data.items.push(born.clone());
        }
        self.save(&data)?;
        Ok((item, next))
    }

    /// Mark an item not done: a habit loses the member's day
    /// `today`'s stamp; a
    /// plain item's done flag clears. An instance a repeat
    /// already birthed stands as its own item — undoing the
    /// parent does not unbirth it.
    pub fn mark_undone(
        &self,
        caller: &str,
        item_id: &str,
        now: u64,
        today: &str,
    ) -> AppResult<PlannerItem> {
        let caller = normalize(caller);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        let (item, list) = Self::item_and_list(&data, &caller, item_id)?;
        let stored = data
            .items
            .iter_mut()
            .find(|stored| stored.id == item.id)
            .expect("item stands");
        if list.kind == "habits" {
            let before = stored.days.len();
            stored.days.retain(|day| day.as_str() != today);
            if stored.days.len() != before {
                stored.updated_at = now;
            }
        } else if stored.done {
            stored.done = false;
            stored.done_at = None;
            stored.updated_at = now;
        }
        let item = stored.clone();
        self.save(&data)?;
        Ok(item)
    }

    /// Remove one of the caller's items, and answer it as it
    /// stood.
    pub fn remove_item(&self, caller: &str, item_id: &str, now: u64) -> AppResult<PlannerItem> {
        let caller = normalize(caller);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        let (item, _list) = Self::item_and_list(&data, &caller, item_id)?;
        data.items.retain(|stored| stored.id != item.id);
        record_tombstone(
            &mut data,
            PlannerTombstone {
                id: item.id.clone(),
                owner: caller,
                list_id: item.list_id.clone(),
                deleted_at: now,
            },
            now,
        );
        self.save(&data)?;
        Ok(item)
    }

    /// Rename one of the caller's lists.
    pub fn rename_list(
        &self,
        caller: &str,
        id: &str,
        name: &str,
        now: u64,
    ) -> AppResult<PlannerList> {
        let caller = normalize(caller);
        let name = valid_name(name)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        let list = data
            .lists
            .iter_mut()
            .find(|list| list.id == id && list.owner == caller)
            .ok_or_else(no_such_list)?;
        list.name = name;
        list.updated_at = now;
        let list = list.clone();
        self.save(&data)?;
        Ok(list)
    }

    /// Remove one of the caller's lists and every item in it,
    /// and answer the list as it stood.
    pub fn remove_list(&self, caller: &str, id: &str, now: u64) -> AppResult<PlannerList> {
        let caller = normalize(caller);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        let list = data
            .lists
            .iter()
            .find(|list| list.id == id && list.owner == caller)
            .cloned()
            .ok_or_else(no_such_list)?;
        let item_ids: Vec<String> = data
            .items
            .iter()
            .filter(|item| item.list_id == list.id)
            .map(|item| item.id.clone())
            .collect();
        data.lists.retain(|stored| stored.id != list.id);
        data.items.retain(|item| item.list_id != list.id);
        record_tombstone(
            &mut data,
            PlannerTombstone {
                id: list.id.clone(),
                owner: caller.clone(),
                list_id: String::new(),
                deleted_at: now,
            },
            now,
        );
        for item_id in item_ids {
            record_tombstone(
                &mut data,
                PlannerTombstone {
                    id: item_id,
                    owner: caller.clone(),
                    list_id: list.id.clone(),
                    deleted_at: now,
                },
                now,
            );
        }
        self.save(&data)?;
        Ok(list)
    }

    /// The sync serving read: ONLY `owner`'s lists and items
    /// stamped after `since_unix`, plus that owner's tombstones
    /// deleted after it. Items are matched to the owner through
    /// their holding list (items carry no owner of their own).
    pub fn slice_for_owner(&self, owner: &str, since_unix: u64) -> AppResult<PlannerSlice> {
        let owner = normalize(owner);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        // A first sync (since_unix == 0) serves the owner's full
        // standing state — including records written before
        // run #8 stamps stood, whose updated_at is 0 and which a
        // strict `>` would strand on the old node forever. Later
        // pulls are strictly incremental. (Coordinator's fix on
        // lane C's flagged gap; merges are idempotent, and
        // tombstones still gate anything deleted.)
        let first_sync = since_unix == 0;
        let lists: Vec<PlannerList> = data
            .lists
            .iter()
            .filter(|list| list.owner == owner && (first_sync || list.updated_at > since_unix))
            .cloned()
            .collect();
        let owned_list_ids: Vec<String> = data
            .lists
            .iter()
            .filter(|list| list.owner == owner)
            .map(|list| list.id.clone())
            .collect();
        let items: Vec<PlannerItem> = data
            .items
            .iter()
            .filter(|item| {
                owned_list_ids.contains(&item.list_id)
                    && (first_sync || item.updated_at > since_unix)
            })
            .cloned()
            .collect();
        let tombstones: Vec<PlannerTombstone> = data
            .tombstones
            .iter()
            .filter(|t| t.owner == owner && (first_sync || t.deleted_at > since_unix))
            .cloned()
            .collect();
        Ok(PlannerSlice {
            lists,
            items,
            tombstones,
        })
    }

    /// Merge a planner slice pulled from a sibling node of the
    /// SAME identity (`own_identity` is this Core's identity).
    ///
    /// Defence in depth: the slice is only ever accepted for
    /// the one owner [`planner_owner_for_identity`] maps this
    /// identity to. Any entry naming another owner is ignored —
    /// a list directly, an item through its holding list (the
    /// list must stand in the accepted slice or already stand
    /// locally under the mapped owner), a tombstone directly.
    ///
    /// Per id, last-writer-wins on `updated_at`: an incoming
    /// record newer than the local one (or with no local rival)
    /// upserts; local newer-or-equal keeps local, so re-pulling
    /// the same slice is idempotent. Tombstones win over any
    /// record stamped at or before `deleted_at`; a record
    /// STRICTLY newer than its tombstone survives — ids are
    /// UUIDs, so a newer same-id record can only be a deliberate
    /// later edit of a copy that never saw the deletion, and
    /// keeping it (while still recording the tombstone, which
    /// keeps blocking older copies) is the conservative reading:
    /// no data is silently dropped, and nothing stamped before
    /// the deletion can ever resurrect.
    ///
    /// Habit `days` are the one exception to newer-wins: day
    /// stamps are append-only facts (a stamp IS a completion),
    /// so the merged item keeps the UNION of both sides' days,
    /// whichever side is newer — wholesale newer-wins would
    /// silently drop days marked on the other node. The price,
    /// documented and accepted: un-marking a habit day on one
    /// node does not propagate; the stamp stands as a fact.
    /// Scalar completion (`done`/`done_at`) follows newer-wins
    /// with the rest of the record, so an older not-done copy
    /// never overwrites a newer done one.
    pub fn merge_slice(&self, slice: PlannerSlice, own_identity: &str) -> AppResult<()> {
        let Some(owner) = planner_owner_for_identity(own_identity) else {
            return Ok(());
        };
        self.merge_slice_for_owner(slice, &owner)
    }

    /// Merge a planner slice for an explicitly named owner —
    /// the sync layer's served-member resolution (see
    /// `crate::sync::sync_owner_for`): on a node whose Core
    /// config names a served member (`backup_member_name`)
    /// different from the node's identity label, that member's
    /// planner is the one that syncs, and every other owner's
    /// entries are refused exactly as under the identity
    /// mapping. `merge_slice` is this same merge with the
    /// owner taken from the identity.
    pub fn merge_slice_for_owner(&self, slice: PlannerSlice, owner: &str) -> AppResult<()> {
        let owner = normalize(owner);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;

        // Defence in depth: only the mapped owner's entries.
        let inc_tombstones: Vec<PlannerTombstone> = slice
            .tombstones
            .into_iter()
            .filter(|t| t.owner == owner)
            .collect();
        let inc_lists: Vec<PlannerList> = slice
            .lists
            .into_iter()
            .filter(|list| list.owner == owner)
            .collect();
        let accepted_list_ids: Vec<String> = {
            let mut ids: Vec<String> = inc_lists.iter().map(|list| list.id.clone()).collect();
            for list in data.lists.iter().filter(|list| list.owner == owner) {
                if !ids.contains(&list.id) {
                    ids.push(list.id.clone());
                }
            }
            ids
        };
        let inc_items: Vec<PlannerItem> = slice
            .items
            .into_iter()
            .filter(|item| accepted_list_ids.contains(&item.list_id))
            .collect();

        // Standing tombstones (local + incoming, newest per id)
        // gate every record, whatever order the slice listed
        // them in: a record stamped at or before its deletion
        // never lands.
        let mut tombstone_by_id: std::collections::HashMap<String, u64> =
            std::collections::HashMap::new();
        for t in data.tombstones.iter().chain(inc_tombstones.iter()) {
            let entry = tombstone_by_id.entry(t.id.clone()).or_insert(0);
            *entry = (*entry).max(t.deleted_at);
        }
        let blocked = |id: &str, updated_at: u64| -> bool {
            tombstone_by_id
                .get(id)
                .is_some_and(|deleted_at| *deleted_at >= updated_at)
        };

        // Lists: last-writer-wins per id.
        for incoming in inc_lists {
            if blocked(&incoming.id, incoming.updated_at) {
                continue;
            }
            match data.lists.iter_mut().find(|list| list.id == incoming.id) {
                Some(local) => {
                    if incoming.updated_at > local.updated_at {
                        *local = incoming;
                    }
                }
                None => data.lists.push(incoming),
            }
        }

        // Items: last-writer-wins per id, except habit days,
        // which union across both sides.
        for incoming in inc_items {
            if blocked(&incoming.id, incoming.updated_at) {
                continue;
            }
            // An item whose holding list was deleted at or
            // before the item's stamp does not land either.
            if tombstone_by_id
                .get(&incoming.list_id)
                .is_some_and(|deleted_at| *deleted_at >= incoming.updated_at)
            {
                continue;
            }
            match data.items.iter_mut().find(|item| item.id == incoming.id) {
                Some(local) => {
                    let mut union_days: Vec<String> = local.days.clone();
                    for day in incoming.days.iter() {
                        if !union_days.contains(day) {
                            union_days.push(day.clone());
                        }
                    }
                    union_days.sort();
                    if union_days.len() > HABIT_DAYS_CAP {
                        let excess = union_days.len() - HABIT_DAYS_CAP;
                        union_days.drain(..excess);
                    }
                    if incoming.updated_at > local.updated_at {
                        let days = union_days;
                        *local = incoming;
                        local.days = days;
                    } else if union_days != local.days {
                        local.days = union_days;
                    }
                }
                None => data.items.push(incoming),
            }
        }

        // Tombstones: delete local records stamped at or before
        // the deletion, and record every tombstone so older
        // copies arriving later stay blocked. A strictly newer
        // local record survives (see the doc comment above).
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        for t in inc_tombstones {
            data.lists
                .retain(|list| !(list.id == t.id && t.deleted_at >= list.updated_at));
            data.items.retain(|item| {
                !((item.id == t.id || item.list_id == t.id) && t.deleted_at >= item.updated_at)
            });
            record_tombstone(&mut data, t, now);
        }

        self.save(&data)?;
        Ok(())
    }

    /// The reminder sweep's detailed read (owner, ids, words).
    pub fn due_reminder_details(&self, now: u64) -> AppResult<Vec<DueReminder>> {
        let today = day_stamp(now);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Planner lock failed".to_string())?;
        let kinds: std::collections::HashMap<String, (String, bool)> = data
            .lists
            .iter()
            .map(|l| (l.id.clone(), (l.owner.clone(), l.kind == "habits")))
            .collect();
        let owner_days: std::collections::HashMap<String, String> = data
            .lists
            .iter()
            .map(|l| {
                (
                    l.id.clone(),
                    anchored_day(&data.day_anchors, &l.owner, now).unwrap_or_else(|| today.clone()),
                )
            })
            .collect();
        // Clone anchors for per-item reminded-day computation.
        let anchors = data.day_anchors.clone();
        let mut due = Vec::new();
        for item in data.items.iter_mut() {
            let Some(remind_at) = item.remind_at else {
                continue;
            };
            if remind_at > now {
                continue;
            }
            let Some((owner, habit)) = kinds.get(&item.list_id) else {
                continue;
            };
            let owner = owner.clone();
            let habit = *habit;
            let day = if habit {
                owner_days
                    .get(&item.list_id)
                    .cloned()
                    .unwrap_or_else(|| today.clone())
            } else {
                today.clone()
            };
            if done_on(item, habit, &day) {
                continue;
            }
            if let Some(reminded_at) = item.reminded_at {
                if !habit {
                    continue;
                }
                // Habit: fire-once is per member-day.
                let reminded_day = anchored_day(&anchors, &owner, reminded_at)
                    .unwrap_or_else(|| day_stamp(reminded_at));
                if reminded_day == day {
                    continue;
                }
                // If reminded_day != day, fall through and fire for today.
            }
            if habit && !item.weekdays.is_empty() {
                if let Some(wd) = weekday_of(&day) {
                    if !item.weekdays.contains(&wd) {
                        continue;
                    }
                }
            }
            item.reminded_at = Some(now);
            due.push(DueReminder {
                owner,
                item_id: item.id.clone(),
                list_id: item.list_id.clone(),
                words: item.words.clone(),
            });
        }
        if !due.is_empty() {
            self.save(&data)?;
        }
        Ok(due)
    }

    /// The reminder sweep's read: every item whose remind time
    /// has passed, that does not read done, and that has not
    /// knocked yet — across all members. A habit reads done
    /// by its owner's day (see [`Self::resolve_day`]), a plain
    /// item by its flag. Each is marked
    /// reminded at `now` and saved BEFORE any knock is
    /// attempted, so a restart never re-fires a reminder that
    /// already knocked. A done item never knocks.
    pub fn due_reminders(&self, now: u64) -> AppResult<Vec<(String, String)>> {
        Ok(self
            .due_reminder_details(now)?
            .into_iter()
            .map(|d| (d.owner, d.item_id))
            .collect())
    }
}

/// One pass of the reminder sweep: mark every due reminder in
/// the store, then knock once for each on its owner's own wake
/// topic. The knock is the wake machinery's content-free knock
/// (`reminder:due` — see `crate::wake::reminder_payload`): no
/// words, no list name, nothing about the item at all; the
/// member's phone comes to the Core with its session to read
/// the planner. A member with no wake secret yet draws one
/// here, the same first-need drawing the Talk knock rides.
///
/// When the house publishes no wakes at all, the pass marks
/// nothing: an unconfigured knock is not spent in silence.
pub async fn knock_due_reminders(
    planner: &PlannerStore,
    accounts: &AccountsStore,
    wake: &WakePublisher,
    http: &reqwest::Client,
    now: u64,
) -> usize {
    knock_due_reminders_with_notifications(planner, accounts, wake, http, now, None).await
}

/// Deliberate semantics: a notification is produced at exactly the
/// moment a knock would fire. When no wake server is configured the
/// sweep does not run (and this function, called with a disabled
/// publisher, marks nothing and notifies nothing) — so a reminder is
/// never spent silently and no notification spam accrues for a
/// period when the sweep was off; it fires once when the sweep runs.
pub async fn knock_due_reminders_with_notifications(
    planner: &PlannerStore,
    accounts: &AccountsStore,
    wake: &WakePublisher,
    http: &reqwest::Client,
    now: u64,
    notifications: Option<&crate::notification::NotificationStore>,
) -> usize {
    if !wake.enabled() {
        return 0;
    }
    let due = match planner.due_reminder_details(now) {
        Ok(due) => due,
        Err(error) => {
            eprintln!("planner: the reminder sweep could not read the store: {error}");
            return 0;
        }
    };
    let payload = wake::reminder_payload();
    for entry in &due {
        if let Some(store) = notifications {
            if let Err(error) = store.push(
                &entry.owner,
                "reminder".to_string(),
                entry.owner.clone(),
                format!("Reminder: {}", entry.words),
                json!({ "list_id": entry.list_id, "item_id": entry.item_id }),
                now,
            ) {
                eprintln!("planner: could not push reminder notification: {error}");
            }
        }
        if let Some(secret) = accounts.wake_secret(&entry.owner) {
            let topic = wake::topic_for_secret(&secret);
            wake.publish_payload(http, &topic, &payload).await;
        }
    }
    due.len()
}

/// How often the reminder sweep wakes.
pub const REMINDER_SWEEP_SECONDS: u64 = 60;

/// The reminder sweep, spawned at boot beside the Bank's
/// watcher (the Core's established periodic-work pattern): a
/// tokio interval over [`knock_due_reminders`]. When the house
/// publishes no wakes, the sweep is not spawned at all — the
/// remind times still rest on the items, ready for the day a
/// wake server stands.
pub(crate) fn spawn_reminder_sweep(state: Arc<AppState>) {
    if !state.wake.enabled() {
        println!("planner: no wake server in config — the reminder sweep sleeps");
        return;
    }
    println!("planner: the reminder sweep wakes every {REMINDER_SWEEP_SECONDS}s");
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(REMINDER_SWEEP_SECONDS));
        loop {
            ticker.tick().await;
            let now = crate::accounts::now_seconds();
            knock_due_reminders_with_notifications(
                &state.planner,
                &state.accounts,
                &state.wake,
                &state.http,
                now,
                Some(&state.notifications),
            )
            .await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn store() -> (tempfile::TempDir, PlannerStore) {
        let dir = tempdir().expect("tempdir");
        let store = PlannerStore::load_from_path(dir.path().join("planner.json")).expect("store");
        (dir, store)
    }

    fn accounts_with(names: &[&str]) -> (tempfile::TempDir, AccountsStore) {
        let dir = tempdir().expect("tempdir");
        let store = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        for name in names {
            store.seed_account(name, 100).expect("seed");
        }
        (dir, store)
    }

    /// 2026-01-01 00:00:00 UTC, a Thursday.
    const DAY_ONE: u64 = 1_767_225_600;

    #[test]
    fn day_stamps_read_as_calendar_days() {
        assert_eq!(day_stamp(0), "1970-01-01");
        assert_eq!(day_stamp(DAY_ONE), "2026-01-01");
        assert_eq!(day_stamp(DAY_ONE + DAY_SECONDS - 1), "2026-01-01");
        assert_eq!(day_stamp(DAY_ONE + DAY_SECONDS), "2026-01-02");
        // A leap day and a year turn.
        assert_eq!(day_stamp(1_709_164_800), "2024-02-29");
        assert_eq!(day_stamp(1_735_689_600), "2025-01-01");
    }

    #[test]
    fn lists_crud_and_owner_only() {
        let (_dir, planner) = store();
        assert!(planner.create_list("knight", "  ", "list", 100).is_err());
        assert!(
            planner
                .create_list("knight", &"x".repeat(61), "list", 100)
                .is_err()
        );
        let error = planner
            .create_list("knight", "Bills", "chores", 100)
            .unwrap_err();
        assert!(error.contains("list or habits"), "{error}");
        let bills = planner
            .create_list("knight", "Bills", "list", 100)
            .expect("list");
        let habits = planner
            .create_list("knight", "Habits", "habits", 101)
            .expect("habits list");
        planner
            .create_list("dame", "Dame's list", "list", 102)
            .expect("dame list");
        // Each member reads only their own lists.
        let mine = planner
            .lists_for("knight", &day_stamp(DAY_ONE))
            .expect("lists");
        assert_eq!(mine.len(), 2);
        assert_eq!(
            planner
                .lists_for("dame", &day_stamp(DAY_ONE))
                .expect("lists")
                .len(),
            1
        );
        // Another member's list is the no-oracle answer.
        assert!(
            planner
                .list_for_owner(&bills.id, "dame")
                .expect("look")
                .is_none()
        );
        let error = planner
            .add_item(
                "dame",
                &bills.id,
                "pay the light bill",
                None,
                None,
                None,
                110,
            )
            .unwrap_err();
        assert_eq!(error, "No such list.");
        let error = planner
            .rename_list("dame", &bills.id, "Taken", 103)
            .unwrap_err();
        assert_eq!(error, "No such list.");
        let error = planner.remove_list("dame", &bills.id, 103).unwrap_err();
        assert_eq!(error, "No such list.");
        // Rename, then remove: the items go with the list.
        let renamed = planner
            .rename_list("knight", &bills.id, "Bills and rent", 120)
            .expect("rename");
        assert_eq!(renamed.name, "Bills and rent");
        planner
            .add_item("knight", &bills.id, "pay rent", None, None, None, 121)
            .expect("item");
        let removed = planner
            .remove_list("knight", &bills.id, 122)
            .expect("remove");
        assert_eq!(removed.id, bills.id);
        assert!(planner.items_of(&bills.id).expect("items").is_empty());
        assert!(
            planner
                .list_for_owner(&habits.id, "knight")
                .expect("look")
                .is_some()
        );
    }

    #[test]
    fn item_life_and_validation() {
        let (_dir, planner) = store();
        let list = planner
            .create_list("knight", "Regular", "list", 100)
            .expect("list");
        assert!(
            planner
                .add_item("knight", &list.id, "  ", None, None, None, 100)
                .is_err()
        );
        assert!(
            planner
                .add_item("knight", &list.id, &"x".repeat(201), None, None, None, 100)
                .is_err()
        );
        let error = planner
            .add_item(
                "knight",
                &list.id,
                "water plants",
                None,
                None,
                Some("hourly"),
                100,
            )
            .unwrap_err();
        assert!(error.contains("never, daily, or weekly"), "{error}");
        let item = planner
            .add_item(
                "knight",
                &list.id,
                "water plants",
                Some(500),
                Some(450),
                None,
                100,
            )
            .expect("item");
        assert!(!item.done);
        // Open count reads one, then none once done.
        assert_eq!(
            planner
                .lists_for("knight", &day_stamp(DAY_ONE))
                .expect("lists")[0]
                .1,
            1
        );
        let (done, next) = planner
            .mark_done("knight", &item.id, DAY_ONE, &day_stamp(DAY_ONE))
            .expect("done");
        assert!(done.done);
        assert_eq!(done.done_at, Some(DAY_ONE));
        assert!(next.is_none());
        assert_eq!(
            planner
                .lists_for("knight", &day_stamp(DAY_ONE))
                .expect("lists")[0]
                .1,
            0
        );
        // Another member cannot touch the item at all.
        let error = planner
            .mark_done("dame", &item.id, DAY_ONE, &day_stamp(DAY_ONE))
            .unwrap_err();
        assert_eq!(error, "No such item.");
        let error = planner
            .mark_undone("dame", &item.id, DAY_ONE, &day_stamp(DAY_ONE))
            .unwrap_err();
        assert_eq!(error, "No such item.");
        let error = planner.remove_item("dame", &item.id, DAY_ONE).unwrap_err();
        assert_eq!(error, "No such item.");
        // Undone, then removed.
        let item = planner
            .mark_undone("knight", &item.id, DAY_ONE, &day_stamp(DAY_ONE))
            .expect("undone");
        assert!(!item.done);
        assert_eq!(item.done_at, None);
        planner
            .remove_item("knight", &item.id, DAY_ONE)
            .expect("remove");
        assert!(planner.items_of(&list.id).expect("items").is_empty());
    }

    #[test]
    fn repeat_births_the_next_instance() {
        let (_dir, planner) = store();
        let list = planner
            .create_list("knight", "Bills", "list", 100)
            .expect("list");
        // Daily, with a due and a reminder an hour ahead of it.
        let item = planner
            .add_item(
                "knight",
                &list.id,
                "take the tablet",
                Some(DAY_ONE + 10_000),
                Some(DAY_ONE + 6_400),
                Some("daily"),
                DAY_ONE,
            )
            .expect("item");
        let (done, next) = planner
            .mark_done("knight", &item.id, DAY_ONE + 100, &day_stamp(DAY_ONE + 100))
            .expect("done");
        assert!(done.done);
        let next = next.expect("a next instance is born");
        assert!(!next.done);
        assert_eq!(next.words, "take the tablet");
        assert_eq!(next.due_at, Some(DAY_ONE + 10_000 + DAY_SECONDS));
        assert_eq!(next.remind_at, Some(DAY_ONE + 6_400 + DAY_SECONDS));
        assert_eq!(next.repeat, "daily");
        assert_eq!(next.reminded_at, None);
        // Marking the same instance done again births nothing.
        let (_done, next) = planner
            .mark_done("knight", &item.id, DAY_ONE + 200, &day_stamp(DAY_ONE + 200))
            .expect("again");
        assert!(next.is_none());
        assert_eq!(planner.items_of(&list.id).expect("items").len(), 2);
        // Weekly with no due: the next due stands one week from now.
        let weekly = planner
            .add_item(
                "knight",
                &list.id,
                "call mom",
                None,
                None,
                Some("weekly"),
                DAY_ONE,
            )
            .expect("weekly");
        let (_done, next) = planner
            .mark_done(
                "knight",
                &weekly.id,
                DAY_ONE + 300,
                &day_stamp(DAY_ONE + 300),
            )
            .expect("done");
        let next = next.expect("born");
        assert_eq!(next.due_at, Some(DAY_ONE + 300 + 7 * DAY_SECONDS));
        // A habit refuses a repeat in plain words.
        let habits = planner
            .create_list("knight", "Habits", "habits", 100)
            .expect("habits");
        let error = planner
            .add_item(
                "knight",
                &habits.id,
                "push-ups",
                None,
                None,
                Some("daily"),
                DAY_ONE,
            )
            .unwrap_err();
        assert!(error.contains("does not repeat"), "{error}");
    }

    #[test]
    fn habit_days_stamp_today_and_count_once() {
        let (_dir, planner) = store();
        let habits = planner
            .create_list("knight", "Habits", "habits", 100)
            .expect("habits");
        let item = planner
            .add_item("knight", &habits.id, "push-ups", None, None, None, DAY_ONE)
            .expect("habit");
        // Open today, done today, still open tomorrow.
        assert_eq!(
            planner
                .lists_for("knight", &day_stamp(DAY_ONE))
                .expect("lists")[0]
                .1,
            1
        );
        let (done, next) = planner
            .mark_done("knight", &item.id, DAY_ONE + 60, &day_stamp(DAY_ONE + 60))
            .expect("done");
        assert!(next.is_none());
        assert_eq!(done.days, vec!["2026-01-01".to_string()]);
        assert_eq!(
            planner
                .lists_for("knight", &day_stamp(DAY_ONE))
                .expect("lists")[0]
                .1,
            0
        );
        assert_eq!(
            planner
                .lists_for("knight", &day_stamp(DAY_ONE + DAY_SECONDS))
                .expect("lists")[0]
                .1,
            1
        );
        // Marking twice in one day counts once.
        let (done, _) = planner
            .mark_done("knight", &item.id, DAY_ONE + 120, &day_stamp(DAY_ONE + 120))
            .expect("again");
        assert_eq!(done.days.len(), 1);
        // Undone takes today's stamp back.
        let item = planner
            .mark_undone("knight", &item.id, DAY_ONE + 180, &day_stamp(DAY_ONE + 180))
            .expect("undone");
        assert!(item.days.is_empty());
        // The next day stamps its own day.
        let (done, _) = planner
            .mark_done(
                "knight",
                &item.id,
                DAY_ONE + DAY_SECONDS,
                &day_stamp(DAY_ONE + DAY_SECONDS),
            )
            .expect("next day");
        assert_eq!(done.days, vec!["2026-01-02".to_string()]);
    }

    #[test]
    fn habit_days_shed_the_oldest_past_the_cap() {
        let (_dir, planner) = store();
        let habits = planner
            .create_list("knight", "Habits", "habits", 100)
            .expect("habits");
        let item = planner
            .add_item("knight", &habits.id, "walk", None, None, None, DAY_ONE)
            .expect("habit");
        let mut last = item.clone();
        for day in 0..(HABIT_DAYS_CAP as u64 + 5) {
            let (done, _) = planner
                .mark_done(
                    "knight",
                    &item.id,
                    DAY_ONE + day * DAY_SECONDS,
                    &day_stamp(DAY_ONE + day * DAY_SECONDS),
                )
                .expect("done");
            last = done;
        }
        assert_eq!(last.days.len(), HABIT_DAYS_CAP);
        // The first five days were shed; day six stands first.
        assert_eq!(last.days[0], day_stamp(DAY_ONE + 5 * DAY_SECONDS));
        assert_eq!(
            last.days[HABIT_DAYS_CAP - 1],
            day_stamp(DAY_ONE + (HABIT_DAYS_CAP as u64 + 4) * DAY_SECONDS)
        );
    }

    #[test]
    fn due_reminders_fire_once_and_never_for_done_items() {
        let (_dir, planner) = store();
        let list = planner
            .create_list("knight", "Bills", "list", 100)
            .expect("list");
        let due = planner
            .add_item(
                "knight",
                &list.id,
                "pay rent",
                None,
                Some(DAY_ONE - 10),
                None,
                100,
            )
            .expect("due item");
        let _future = planner
            .add_item(
                "knight",
                &list.id,
                "pay water",
                None,
                Some(DAY_ONE + 10_000),
                None,
                100,
            )
            .expect("future item");
        let done_item = planner
            .add_item(
                "knight",
                &list.id,
                "pay light",
                None,
                Some(DAY_ONE - 20),
                None,
                100,
            )
            .expect("done item");
        planner
            .mark_done("knight", &done_item.id, DAY_ONE, &day_stamp(DAY_ONE))
            .expect("done");
        let dame_list = planner
            .create_list("dame", "Dame", "list", 100)
            .expect("dame list");
        let dame_due = planner
            .add_item(
                "dame",
                &dame_list.id,
                "her thing",
                None,
                Some(DAY_ONE - 5),
                None,
                100,
            )
            .expect("dame item");
        // One pass: both members' due items, each once; the
        // done item and the future item stay silent.
        let fired = planner.due_reminders(DAY_ONE).expect("sweep");
        assert_eq!(fired.len(), 2);
        assert!(fired.contains(&("knight".to_string(), due.id.clone())));
        assert!(fired.contains(&("dame".to_string(), dame_due.id.clone())));
        // A second pass — the restart shape — fires nothing.
        assert!(
            planner
                .due_reminders(DAY_ONE + 60)
                .expect("sweep")
                .is_empty()
        );
        // The future item fires when its time comes, once.
        let fired = planner.due_reminders(DAY_ONE + 10_000).expect("sweep");
        assert_eq!(fired.len(), 1);
        assert!(
            planner
                .due_reminders(DAY_ONE + 10_060)
                .expect("sweep")
                .is_empty()
        );
    }

    #[test]
    fn the_file_is_private_and_the_planner_survives_a_reload() {
        let (dir, planner) = store();
        let list = planner
            .create_list("knight", "Bills", "list", 100)
            .expect("list");
        let item = planner
            .add_item(
                "knight",
                &list.id,
                "pay rent",
                Some(500),
                None,
                Some("weekly"),
                110,
            )
            .expect("item");
        planner
            .mark_done("knight", &item.id, DAY_ONE, &day_stamp(DAY_ONE))
            .expect("done");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join("planner.json"))
                .expect("planner file")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let reloaded =
            PlannerStore::load_from_path(dir.path().join("planner.json")).expect("reload");
        let lists = reloaded
            .lists_for("knight", &day_stamp(DAY_ONE))
            .expect("lists");
        assert_eq!(lists.len(), 1);
        assert_eq!(lists[0].0.name, "Bills");
        let items = reloaded.items_of(&list.id).expect("items");
        assert_eq!(items.len(), 2);
        assert!(items.iter().any(|stored| stored.done));
        assert!(items.iter().any(|stored| !stored.done));
    }

    #[test]
    fn parse_day_reads_only_real_calendar_days() {
        assert_eq!(parse_day("1970-01-01"), Some(0));
        assert_eq!(parse_day("2026-01-01"), Some(DAY_ONE as i64 / 86_400));
        assert_eq!(parse_day("2024-02-29"), Some(19_782));
        assert_eq!(day_at(0), "1970-01-01");
        assert_eq!(day_at(DAY_ONE as i64 / 86_400), "2026-01-01");
        // Not real dates, and not the strict shape.
        assert_eq!(parse_day("2026-02-29"), None);
        assert_eq!(parse_day("2026-02-30"), None);
        assert_eq!(parse_day("2026-13-01"), None);
        assert_eq!(parse_day("2026-00-10"), None);
        assert_eq!(parse_day("2026-01-32"), None);
        assert_eq!(parse_day("2026-1-01"), None);
        assert_eq!(parse_day("20260101"), None);
        assert_eq!(parse_day("not-a-day"), None);
        assert_eq!(parse_day(""), None);
    }

    #[test]
    fn offered_day_is_honored_for_habit_stamps_and_counts() {
        let (_dir, planner) = store();
        let habits = planner
            .create_list("knight", "Habits", "habits", 100)
            .expect("habits");
        let item = planner
            .add_item("knight", &habits.id, "push-ups", None, None, None, DAY_ONE)
            .expect("habit");
        // The Core's UTC day is 2026-01-01; the member's phone
        // says it is already 2026-01-02 where they are.
        let today = planner
            .resolve_day("knight", DAY_ONE, Some("2026-01-02"))
            .expect("resolve");
        assert_eq!(today, "2026-01-02");
        let (done, _) = planner
            .mark_done("knight", &item.id, DAY_ONE, &today)
            .expect("done");
        assert_eq!(done.days, vec!["2026-01-02".to_string()]);
        // The open counts agree with the day each reading uses:
        // none open by the member's day, one open by the UTC day.
        assert_eq!(
            planner.lists_for("knight", "2026-01-02").expect("lists")[0].1,
            0
        );
        assert_eq!(
            planner.lists_for("knight", "2026-01-01").expect("lists")[0].1,
            1
        );
        // Undone by the member's day removes that day's stamp.
        let item = planner
            .mark_undone("knight", &item.id, DAY_ONE, "2026-01-02")
            .expect("undone");
        assert!(item.days.is_empty());
        // The other direction: where the member is, the day
        // has not turned yet — the stamp is yesterday's.
        let today = planner
            .resolve_day("knight", DAY_ONE, Some("2025-12-31"))
            .expect("resolve");
        assert_eq!(today, "2025-12-31");
        let (done, _) = planner
            .mark_done("knight", &item.id, DAY_ONE, &today)
            .expect("done");
        assert_eq!(done.days, vec!["2025-12-31".to_string()]);
        assert_eq!(
            planner.lists_for("knight", "2025-12-31").expect("lists")[0].1,
            0
        );
        assert_eq!(
            planner.lists_for("knight", "2026-01-01").expect("lists")[0].1,
            1
        );
    }

    #[test]
    fn garbage_offers_fall_back_to_the_utc_day() {
        let (_dir, planner) = store();
        let habits = planner
            .create_list("knight", "Habits", "habits", 100)
            .expect("habits");
        // Garbage, a day that does not stand on the calendar,
        // and a real day ten days out: none is an error, each
        // reads as the Core's UTC day, and no anchor is planted.
        for offered in ["not-a-day", "2026-02-30", "2026-01-11"] {
            let today = planner
                .resolve_day("knight", DAY_ONE, Some(offered))
                .expect("resolve never fails over a clock");
            assert_eq!(today, "2026-01-01", "offer {offered}");
            let item = planner
                .add_item("knight", &habits.id, "walk", None, None, None, DAY_ONE)
                .expect("habit");
            let (done, _) = planner
                .mark_done("knight", &item.id, DAY_ONE, &today)
                .expect("done");
            assert_eq!(done.days, vec!["2026-01-01".to_string()], "offer {offered}");
        }
        // And with no offer at all the UTC day still answers:
        // the garbage planted no anchor.
        assert_eq!(
            planner
                .resolve_day("knight", DAY_ONE, None)
                .expect("resolve"),
            "2026-01-01"
        );
    }

    #[test]
    fn the_sweep_reads_habits_by_the_owners_anchor_day() {
        let (_dir, planner) = store();
        let habits = planner
            .create_list("knight", "Habits", "habits", 100)
            .expect("habits");
        let done_habit = planner
            .add_item(
                "knight",
                &habits.id,
                "push-ups",
                None,
                Some(DAY_ONE - 10),
                None,
                100,
            )
            .expect("done habit");
        let open_habit = planner
            .add_item(
                "knight",
                &habits.id,
                "walk",
                None,
                Some(DAY_ONE - 10),
                None,
                100,
            )
            .expect("open habit");
        // The Core's UTC day is already 2026-01-02, but where
        // the member is it is still 2026-01-01, and the habit
        // was done on the member's day.
        let now = DAY_ONE + DAY_SECONDS;
        let today = planner
            .resolve_day("knight", now, Some("2026-01-01"))
            .expect("resolve");
        assert_eq!(today, "2026-01-01");
        planner
            .mark_done("knight", &done_habit.id, now, &today)
            .expect("done");
        // The sweep at that same now knocks only for the habit
        // that is open on the member's day.
        let fired = planner.due_reminders(now).expect("sweep");
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0], ("knight".to_string(), open_habit.id.clone()));
    }

    #[test]
    fn a_standing_anchor_advances_with_the_utc_days() {
        let (_dir, planner) = store();
        let habits = planner
            .create_list("knight", "Habits", "habits", 100)
            .expect("habits");
        let item = planner
            .add_item(
                "knight",
                &habits.id,
                "push-ups",
                None,
                Some(DAY_ONE - 10),
                None,
                100,
            )
            .expect("habit");
        // Anchored on 2026-01-02 (offered while the UTC day
        // was 2026-01-01) and stamped done that member day.
        let today = planner
            .resolve_day("knight", DAY_ONE, Some("2026-01-02"))
            .expect("resolve");
        planner
            .mark_done("knight", &item.id, DAY_ONE, &today)
            .expect("done");
        // The reminder that same moment draws no knock: the
        // sweep reads the habit done by its anchor day.
        assert!(planner.due_reminders(DAY_ONE).expect("sweep").is_empty());
        // Two UTC days later, with no fresh offer, the fallback
        // reads the anchor advanced by two days — and the habit
        // stands open again on that day.
        let later = DAY_ONE + 2 * DAY_SECONDS;
        let resolved = planner.resolve_day("knight", later, None).expect("resolve");
        assert_eq!(resolved, "2026-01-04");
        assert_eq!(
            planner.lists_for("knight", &resolved).expect("lists")[0].1,
            1
        );
        // The sweep reads it the same way: open, so it knocks.
        let fired = planner.due_reminders(later).expect("sweep");
        assert_eq!(fired, vec![("knight".to_string(), item.id.clone())]);
    }

    /// The sweep's knock, end to end against a stub ntfy: one
    /// due item knocks once, with the content-free payload, on
    /// the owner's own topic — and a second pass knocks nothing.
    #[tokio::test]
    async fn the_sweep_knocks_once_for_a_due_item() {
        use axum::{Router, routing::post};
        use std::sync::Mutex as StdMutex;
        let knocks: Arc<StdMutex<Vec<(String, String)>>> = Arc::new(StdMutex::new(Vec::new()));
        let captured = knocks.clone();
        let app = Router::new().route(
            "/{topic}",
            post(
                move |axum::extract::Path(topic): axum::extract::Path<String>, body: String| {
                    let captured = captured.clone();
                    async move {
                        captured.lock().expect("capture").push((topic, body));
                        "ok"
                    }
                },
            ),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("ntfy stub");
        let address = listener.local_addr().expect("address");
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("serve stub");
        });
        let wake = WakePublisher::new(Some(format!("http://{address}")));
        let (_adir, accounts) = accounts_with(&["knight"]);
        let (_dir, planner) = store();
        let list = planner
            .create_list("knight", "Bills", "list", 100)
            .expect("list");
        planner
            .add_item(
                "knight",
                &list.id,
                "pay rent",
                None,
                Some(DAY_ONE - 10),
                None,
                100,
            )
            .expect("due item");
        let http = reqwest::Client::new();
        let knocked = knock_due_reminders(&planner, &accounts, &wake, &http, DAY_ONE).await;
        assert_eq!(knocked, 1);
        let knocked = knock_due_reminders(&planner, &accounts, &wake, &http, DAY_ONE + 60).await;
        assert_eq!(knocked, 0);
        let knocks = knocks.lock().expect("capture").clone();
        assert_eq!(knocks.len(), 1);
        let (topic, body) = &knocks[0];
        // The knock rides the owner's own topic and carries
        // nothing about the item: no words, no list name.
        let secret = accounts.wake_secret("knight").expect("secret");
        assert_eq!(topic, &wake::topic_for_secret(&secret));
        assert_eq!(body, "reminder:due");
        assert!(!body.contains("rent"));
        // A disabled publisher spends nothing and marks nothing.
        let (_dir2, planner2) = store();
        let list2 = planner2
            .create_list("knight", "Bills", "list", 100)
            .expect("list");
        planner2
            .add_item(
                "knight",
                &list2.id,
                "pay rent",
                None,
                Some(DAY_ONE - 10),
                None,
                100,
            )
            .expect("due item");
        let knocked = knock_due_reminders(
            &planner2,
            &accounts,
            &WakePublisher::disabled(),
            &http,
            DAY_ONE,
        )
        .await;
        assert_eq!(knocked, 0);
        assert_eq!(planner2.due_reminders(DAY_ONE).expect("sweep").len(), 1);
    }
    #[test]
    fn weekday_of_reads_calendar() {
        assert_eq!(weekday_of("2026-01-01"), Some(4)); // Thursday
        assert_eq!(weekday_of("2026-01-04"), Some(0)); // Sunday
        assert_eq!(weekday_of("2026-01-05"), Some(1)); // Monday
    }

    #[test]
    fn edit_item_validates_and_rearms_reminder() {
        let (_dir, planner) = store();
        let list = planner
            .create_list("knight", "Bills", "list", 100)
            .expect("list");
        let item = planner
            .add_item(
                "knight",
                &list.id,
                "pay rent",
                None,
                Some(DAY_ONE - 10),
                None,
                100,
            )
            .expect("item");
        // Fire it so reminded_at stands.
        assert_eq!(planner.due_reminders(DAY_ONE).expect("sweep").len(), 1);
        assert!(
            planner.items_of(&list.id).expect("items")[0]
                .reminded_at
                .is_some()
        );
        // Editing words only does not clear reminded state.
        let edited = planner
            .edit_item(
                "knight",
                &item.id,
                Some("pay the rent"),
                None,
                None,
                None,
                None,
                DAY_ONE,
            )
            .expect("edit");
        assert_eq!(edited.words, "pay the rent");
        assert!(edited.reminded_at.is_some());
        // Changing remind_at re-arms.
        let edited = planner
            .edit_item(
                "knight",
                &item.id,
                None,
                None,
                Some(Some(DAY_ONE + 5000)),
                None,
                None,
                DAY_ONE,
            )
            .expect("edit remind");
        assert_eq!(edited.remind_at, Some(DAY_ONE + 5000));
        assert_eq!(edited.reminded_at, None);
        // Same remind_at again does not clear a (future) state check: set then verify unchanged semantics via re-edit with same value after firing is covered above.
        // Validation mirrors creation.
        assert!(
            planner
                .edit_item(
                    "knight",
                    &item.id,
                    Some(&"x".repeat(201)),
                    None,
                    None,
                    None,
                    None,
                    DAY_ONE
                )
                .is_err()
        );
        assert!(
            planner
                .edit_item(
                    "knight",
                    &item.id,
                    None,
                    None,
                    None,
                    Some("hourly"),
                    None,
                    DAY_ONE
                )
                .unwrap_err()
                .contains("never, daily, or weekly")
        );
        // No-oracle for another member.
        assert_eq!(
            planner
                .edit_item(
                    "dame",
                    &item.id,
                    Some("sneak"),
                    None,
                    None,
                    None,
                    None,
                    DAY_ONE
                )
                .unwrap_err(),
            "No such item."
        );
        // Plain item rejects weekdays.
        assert!(
            planner
                .edit_item(
                    "knight",
                    &item.id,
                    None,
                    None,
                    None,
                    None,
                    Some(&[1, 3, 5]),
                    DAY_ONE
                )
                .unwrap_err()
                .contains("Weekdays belong to habits")
        );
        // Creation rejects weekdays on a plain item too.
        assert!(
            planner
                .add_item_with_weekdays(
                    "knight",
                    &list.id,
                    "plain",
                    None,
                    None,
                    None,
                    Some(&[1]),
                    100
                )
                .is_err()
        );
        // Habit: repeat rejected on edit, weekdays accepted.
        let habits = planner
            .create_list("knight", "Habits", "habits", 100)
            .expect("habits");
        let habit = planner
            .add_item("knight", &habits.id, "push-ups", None, None, None, 100)
            .expect("habit");
        assert!(
            planner
                .edit_item(
                    "knight",
                    &habit.id,
                    None,
                    None,
                    None,
                    Some("daily"),
                    None,
                    DAY_ONE
                )
                .unwrap_err()
                .contains("does not repeat")
        );
        let edited = planner
            .edit_item(
                "knight",
                &habit.id,
                None,
                None,
                None,
                None,
                Some(&[5, 1, 3, 1]),
                DAY_ONE,
            )
            .expect("edit weekdays");
        assert_eq!(edited.weekdays, vec![1, 3, 5]);
    }

    #[test]
    fn mwf_habit_knocks_only_on_its_weekdays() {
        let (_dir, planner) = store();
        let habits = planner
            .create_list("knight", "Habits", "habits", 100)
            .expect("habits");
        // 2026-01-01 is Thursday (4). MWF = [1,3,5].
        let item = planner
            .add_item_with_weekdays(
                "knight",
                &habits.id,
                "gym",
                None,
                Some(DAY_ONE - 10),
                None,
                Some(&[1, 3, 5]),
                100,
            )
            .expect("habit");
        assert!(planner.due_reminders(DAY_ONE).expect("thu").is_empty());
        // Friday Jan 2 (5): fires.
        assert_eq!(
            planner.due_reminders(DAY_ONE + DAY_SECONDS).expect("fri"),
            vec![("knight".to_string(), item.id.clone())]
        );
        // Saturday Jan 3 (6): no.
        assert!(
            planner
                .due_reminders(DAY_ONE + 2 * DAY_SECONDS)
                .expect("sat")
                .is_empty()
        );
        // Monday Jan 5 (1): fires again.
        assert_eq!(
            planner
                .due_reminders(DAY_ONE + 4 * DAY_SECONDS)
                .expect("mon")
                .len(),
            1
        );
        // Tuesday Jan 6 (2): no.
        assert!(
            planner
                .due_reminders(DAY_ONE + 5 * DAY_SECONDS)
                .expect("tue")
                .is_empty()
        );
    }

    #[test]
    fn daily_habit_knocks_two_days_running_and_done_today_does_not_suppress_tomorrow() {
        let (_dir, planner) = store();
        let habits = planner
            .create_list("knight", "Habits", "habits", 100)
            .expect("habits");
        let item = planner
            .add_item(
                "knight",
                &habits.id,
                "walk",
                None,
                Some(DAY_ONE - 10),
                None,
                100,
            )
            .expect("habit");
        assert_eq!(planner.due_reminders(DAY_ONE).expect("d1").len(), 1);
        assert!(
            planner
                .due_reminders(DAY_ONE + 60)
                .expect("d1 again")
                .is_empty()
        );
        assert_eq!(
            planner
                .due_reminders(DAY_ONE + DAY_SECONDS)
                .expect("d2")
                .len(),
            1
        );
        // Mark done on day 3: no knock that day; knock returns day 4.
        let today3 = day_stamp(DAY_ONE + 2 * DAY_SECONDS);
        planner
            .mark_done("knight", &item.id, DAY_ONE + 2 * DAY_SECONDS, &today3)
            .expect("done");
        assert!(
            planner
                .due_reminders(DAY_ONE + 2 * DAY_SECONDS)
                .expect("d3")
                .is_empty()
        );
        assert_eq!(
            planner
                .due_reminders(DAY_ONE + 3 * DAY_SECONDS)
                .expect("d4")
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn reminder_fire_pushes_exactly_one_notification_for_the_owner() {
        use axum::{Router, routing::post};
        use std::sync::Mutex as StdMutex;
        let knocks: Arc<StdMutex<Vec<(String, String)>>> = Arc::new(StdMutex::new(Vec::new()));
        let captured = knocks.clone();
        let app = Router::new().route(
            "/{topic}",
            post(
                move |axum::extract::Path(topic): axum::extract::Path<String>, body: String| {
                    let captured = captured.clone();
                    async move {
                        captured.lock().expect("capture").push((topic, body));
                        "ok"
                    }
                },
            ),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("stub");
        let address = listener.local_addr().expect("addr");
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("serve");
        });
        let wake = WakePublisher::new(Some(format!("http://{address}")));
        let (_adir, accounts) = accounts_with(&["knight", "dame"]);
        let (_dir, planner) = store();
        let ndir = tempdir().expect("ndir");
        let notifications = crate::notification::NotificationStore::load_from_path(
            ndir.path().join("notifications.json"),
        )
        .expect("notif store");
        let list = planner
            .create_list("knight", "Bills", "list", 100)
            .expect("list");
        planner
            .add_item(
                "knight",
                &list.id,
                "pay rent",
                None,
                Some(DAY_ONE - 10),
                None,
                100,
            )
            .expect("item");
        let http = reqwest::Client::new();
        let knocked = knock_due_reminders_with_notifications(
            &planner,
            &accounts,
            &wake,
            &http,
            DAY_ONE,
            Some(&notifications),
        )
        .await;
        assert_eq!(knocked, 1);
        let mine = notifications.list_for_owner("knight").expect("mine");
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].kind, "reminder");
        assert_eq!(mine[0].summary, "Reminder: pay rent");
        assert_eq!(mine[0].payload["list_id"], list.id);
        assert!(mine[0].payload["item_id"].is_string());
        assert!(
            notifications
                .list_for_owner("dame")
                .expect("hers")
                .is_empty()
        );
        // Second pass: no second notification.
        let knocked = knock_due_reminders_with_notifications(
            &planner,
            &accounts,
            &wake,
            &http,
            DAY_ONE + 60,
            Some(&notifications),
        )
        .await;
        assert_eq!(knocked, 0);
        assert_eq!(
            notifications.list_for_owner("knight").expect("mine").len(),
            1
        );
        // Disabled publisher: no notification, nothing marked.
        let (_dir2, planner2) = store();
        let list2 = planner2
            .create_list("knight", "Bills", "list", 100)
            .expect("list");
        planner2
            .add_item(
                "knight",
                &list2.id,
                "pay rent",
                None,
                Some(DAY_ONE - 10),
                None,
                100,
            )
            .expect("item");
        let knocked = knock_due_reminders_with_notifications(
            &planner2,
            &accounts,
            &WakePublisher::disabled(),
            &http,
            DAY_ONE,
            Some(&notifications),
        )
        .await;
        assert_eq!(knocked, 0);
        assert_eq!(
            notifications.list_for_owner("knight").expect("mine").len(),
            1
        );
        assert_eq!(planner2.due_reminders(DAY_ONE).expect("sweep").len(), 1);
    }
}
