//! ROOMS — the chatrooms beside the boards (EXPANSION.md §9;
//! THIRTY-THREE.md space 10): many voices in one room, talking
//! as it happens. A board is the slow room — posts, threads,
//! history. A room is the fast room: presence, live text, people
//! coming and going. Every board may carry ONE room with the
//! same name and the same host (the Plaza topic's founder).
//!
//! The room's keeping rests here, in `chatrooms.json` (0600) in
//! the state dir, a meetings-shaped file store: one
//! Mutex-guarded snapshot, written through on every change via
//! the atomic private-file helper. PRESENCE IS NOT IN THE FILE:
//! who stands in a room is a fact about now, so it lives in this
//! store's memory only (the rendezvous idiom) and is pruned by
//! the sixty-second sweep — a heartbeat keeps a name standing,
//! silence lets it go.
//!
//! DELIVERY IS PULL, never push: no socket stands open — a face
//! asks for the room's standing stretch and its presence, and
//! keeps its own name standing with a heartbeat post. What a
//! face shows is only ever as fresh as its last ask.
//!
//! Room text is EPHEMERAL by default (canon §9): a room keeps
//! only its last stretch of talk for latecomers, then lets it
//! go. Canon names no number for the stretch; the house choice
//! stands here as [`KEPT_STRETCH`] — the last 50 lines. The one
//! road from ephemeral to standing is the PIN: the host, or the
//! marks (a line carrying [`PIN_RISE_THRESHOLD`] distinct Rise
//! marks), may turn a line of room talk into a normal board post
//! with its author attached (see `routes::rooms`).
//!
//! A REPORT captures the reported stretch for the Table: the
//! room stays ephemeral, the report is not. The case rides the
//! Table's own flag machinery with the room-report id base
//! ([`ROOM_REPORT_ID_BASE`], disjoint from Talk's ids and from
//! the directory's base), exactly as a vanishing message's
//! report rides it.
//!
//! Kids' rooms do not exist at all (EXPANSION.md §9;
//! KIDS-MODE.md §2, space 10: Absent — no open rooms, no
//! exceptions): the roads refuse a family-class account whole,
//! in the family's own sentence ([`FAMILY_WORDS`]), and record
//! nothing.

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
    table::Mark,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const ROOMS_FILE: &str = "chatrooms.json";

/// The family sentence, in the house's own form (the Benevolence
/// and Fair precedents): a family member cannot use Rooms, and
/// the refusal records nothing.
pub const FAMILY_WORDS: &str =
    "A family member cannot use Rooms. The family version has no chatrooms.";

/// The stretch a room keeps for latecomers (canon §9 names the
/// shape — "its last stretch of talk" — and no number; this is
/// the house's number, standing in one place so it can be
/// changed in one place).
pub const KEPT_STRETCH: usize = 50;

/// A line of room talk may be pinned by marks when this many
/// distinct members have placed a Rise mark on it (canon §9:
/// pinning is "by the host or by marks"; canon names no count,
/// so the house's count stands here).
pub const PIN_RISE_THRESHOLD: usize = 3;

/// How long a presence stands without a heartbeat, in seconds.
/// The sweep wakes every sixty (the planner/vanishing idiom)
/// and lets go of anyone quieter than this.
pub const PRESENCE_TTL_SECONDS: u64 = 90;
pub const SWEEP_SECONDS: u64 = 60;

/// A room line's bound, in letters (the meetings thread's bound).
pub const POST_MAX_CHARS: usize = 2000;
/// A worn name's bound, in letters.
pub const WORN_MAX_CHARS: usize = 40;
/// The slowest slow mode a host may raise, in seconds.
pub const SLOW_MAX_SECONDS: u64 = 3600;

/// The Table id base for room reports: a reported stretch opens
/// its case under `ROOM_REPORT_ID_BASE + report_no`, disjoint
/// from Talk message ids and from the directory's
/// `DIRECTORY_ID_BASE` (1 << 62).
pub const ROOM_REPORT_ID_BASE: u64 = 1 << 61;

/// A room's door (canon §9, the lives' three doors): chosen in
/// advance by the host and shown on the door.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RoomDoor {
    Public,
    Members,
    Invited,
}

impl RoomDoor {
    pub fn as_str(&self) -> &'static str {
        match self {
            RoomDoor::Public => "public",
            RoomDoor::Members => "members",
            RoomDoor::Invited => "invited",
        }
    }

    pub fn parse(raw: &str) -> Option<RoomDoor> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "public" => Some(RoomDoor::Public),
            "members" | "members-only" => Some(RoomDoor::Members),
            "invited" | "invited-only" => Some(RoomDoor::Invited),
            _ => None,
        }
    }
}

/// One line of room talk: who spoke it (the member), the name
/// they wore in the room, and the words. The id is the room's
/// own sequence — it orders the stretch and names the line for
/// pinning, marking, and reporting.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct RoomMessage {
    pub id: u64,
    pub author: String,
    pub worn_name: String,
    pub body: String,
    pub at: u64,
}

/// One member's Ten Mark on one line of room talk — the toggle
/// semantics of the lives' marks, kept in the room's own list.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct RoomMark {
    pub message_id: u64,
    pub member: String,
    pub mark: Mark,
}

/// One board's room. `messages` never holds more than
/// [`KEPT_STRETCH`] lines: posting past the stretch lets the
/// oldest lines go, in the store itself, whether or not anyone
/// is reading.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ChatRoom {
    pub topic_id: String,
    pub name: String,
    pub host: String,
    pub door: RoomDoor,
    #[serde(default)]
    pub invited: Vec<String>,
    /// Whether troll costumes (`troll:<mask>` worn names, the
    /// house's costume spelling) may stand in this room.
    #[serde(default)]
    pub allow_trolls: bool,
    /// The host's slow mode: the seconds a member must wait
    /// between lines. Zero is off.
    #[serde(default)]
    pub slow_seconds: u64,
    pub open: bool,
    pub created_at: u64,
    #[serde(default)]
    pub messages: Vec<RoomMessage>,
    #[serde(default = "one")]
    pub next_message_id: u64,
    #[serde(default)]
    pub marks: Vec<RoomMark>,
    /// The lines already pinned to the board, by room message
    /// id — a line is pinned once; the board post stands after.
    #[serde(default)]
    pub pinned: Vec<u64>,
}

fn one() -> u64 {
    1
}

#[derive(Default, Deserialize, Serialize)]
struct RoomData {
    #[serde(default)]
    rooms: Vec<ChatRoom>,
    #[serde(default)]
    next_report_no: u64,
}

/// One standing presence: the member, the name they wear in the
/// room, and the clocks the sweep and slow mode read. Memory
/// only — never written to the file.
#[derive(Clone, Debug, PartialEq)]
pub struct Presence {
    pub member: String,
    pub worn_name: String,
    pub joined_at: u64,
    pub last_seen: u64,
    pub last_post_at: Option<u64>,
}

/// Whether a worn name is a troll costume: the house spells a
/// troll mask `troll:<mask>` (the pulse-follows spelling).
pub fn is_costume(worn_name: &str) -> bool {
    worn_name.starts_with("troll:")
}

/// May `member`, wearing `worn_name`, stand in `room`? The
/// doors, spoken plainly:
/// - a costume stands only where the host allows trolls, and
///   never behind a members-only or invited-only door — a
///   costume is not a member standing in the room;
/// - public admits any member;
/// - members-only admits any member standing under a member
///   name (their own name or a persona — never a costume);
/// - invited-only admits the host and the named invited.
pub fn admit(room: &ChatRoom, member: &str, worn_name: &str) -> AppResult<()> {
    let costume = is_costume(worn_name);
    if costume && !room.allow_trolls {
        return Err(
            "Troll costumes are not worn in this room — the host has barred them.".to_string(),
        );
    }
    match room.door {
        RoomDoor::Public => Ok(()),
        RoomDoor::Members => {
            if costume {
                Err("This room is for members only, and a troll costume is not a member's standing.".to_string())
            } else {
                Ok(())
            }
        }
        RoomDoor::Invited => {
            if member == room.host || room.invited.iter().any(|held| held == member) {
                Ok(())
            } else {
                Err(
                    "This room is for the invited only, and your name is not on its list."
                        .to_string(),
                )
            }
        }
    }
}

/// File-backed store for the chatrooms, with presence in memory.
pub struct ChatRoomStore {
    path: PathBuf,
    data: Mutex<RoomData>,
    presence: Mutex<HashMap<String, Vec<Presence>>>,
}

fn load_json<T: for<'de> Deserialize<'de> + Default>(path: &Path, what: &str) -> AppResult<T> {
    if path.exists() {
        let bytes = std::fs::read(path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        serde_json::from_slice::<T>(&bytes)
            .map_err(|error| format!("Could not parse {what}: {error}"))
    } else {
        Ok(T::default())
    }
}

pub fn load_room_store(base_dir: Option<&Path>) -> AppResult<ChatRoomStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    ChatRoomStore::load_from_path(dir.join(ROOMS_FILE))
}

fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

impl ChatRoomStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: RoomData = load_json(&path, "the chatrooms store")?;
        Ok(Self {
            path,
            data: Mutex::new(data),
            presence: Mutex::new(HashMap::new()),
        })
    }

    fn save(&self, data: &RoomData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the chatrooms store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// Open the room beside a board. One room per board: a room
    /// that already stands open refuses; a closed room may be
    /// opened again (its talk was let go when it closed).
    #[allow(clippy::too_many_arguments)]
    pub fn open_room(
        &self,
        topic_id: &str,
        name: &str,
        host: &str,
        door: RoomDoor,
        invited_in: &[String],
        allow_trolls: bool,
        slow_seconds: u64,
        now: u64,
    ) -> AppResult<ChatRoom> {
        if slow_seconds > SLOW_MAX_SECONDS {
            return Err(format!("Slow mode is at most {SLOW_MAX_SECONDS} seconds."));
        }
        if door == RoomDoor::Invited && invited_in.is_empty() {
            return Err(
                "An invited-only room needs its list — name the invited, or choose another door."
                    .to_string(),
            );
        }
        let host = normalize(host);
        let mut invited: Vec<String> = Vec::new();
        for raw in invited_in {
            let member = normalize(&raw);
            if !member.is_empty() && member != host && !invited.contains(&member) {
                invited.push(member);
            }
        }
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Chatrooms lock failed".to_string())?;
        if let Some(room) = data.rooms.iter_mut().find(|room| room.topic_id == topic_id) {
            if room.open {
                return Err("This board's room already stands open.".to_string());
            }
            room.name = name.to_string();
            room.host = host;
            room.door = door;
            room.invited = invited;
            room.allow_trolls = allow_trolls;
            room.slow_seconds = slow_seconds;
            room.open = true;
            room.created_at = now;
            let room = room.clone();
            self.save(&data)?;
            return Ok(room);
        }
        let room = ChatRoom {
            topic_id: topic_id.to_string(),
            name: name.to_string(),
            host,
            door,
            invited,
            allow_trolls,
            slow_seconds,
            open: true,
            created_at: now,
            messages: Vec::new(),
            next_message_id: 1,
            marks: Vec::new(),
            pinned: Vec::new(),
        };
        data.rooms.push(room.clone());
        self.save(&data)?;
        Ok(room)
    }

    /// Close a room: the host's act. The talk is let go whole —
    /// a closed room keeps no stretch — and everyone standing
    /// in it is let out.
    pub fn close_room(&self, topic_id: &str) -> AppResult<ChatRoom> {
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Chatrooms lock failed".to_string())?;
        let room = data
            .rooms
            .iter_mut()
            .find(|room| room.topic_id == topic_id && room.open)
            .ok_or_else(|| "No open room stands beside that board.".to_string())?;
        room.open = false;
        room.messages.clear();
        room.marks.clear();
        let room = room.clone();
        self.save(&data)?;
        drop(data);
        if let Ok(mut presence) = self.presence.lock() {
            presence.remove(topic_id);
        }
        Ok(room)
    }

    /// The host raises (or lowers) slow mode, and opens or bars
    /// the door to troll costumes, while the room stands.
    pub fn set_guards(
        &self,
        topic_id: &str,
        slow_seconds: Option<u64>,
        allow_trolls: Option<bool>,
    ) -> AppResult<ChatRoom> {
        if let Some(slow) = slow_seconds {
            if slow > SLOW_MAX_SECONDS {
                return Err(format!("Slow mode is at most {SLOW_MAX_SECONDS} seconds."));
            }
        }
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Chatrooms lock failed".to_string())?;
        let room = data
            .rooms
            .iter_mut()
            .find(|room| room.topic_id == topic_id && room.open)
            .ok_or_else(|| "No open room stands beside that board.".to_string())?;
        if let Some(slow) = slow_seconds {
            room.slow_seconds = slow;
        }
        if let Some(trolls) = allow_trolls {
            room.allow_trolls = trolls;
        }
        let room = room.clone();
        self.save(&data)?;
        Ok(room)
    }

    pub fn room(&self, topic_id: &str) -> AppResult<Option<ChatRoom>> {
        let data = self
            .data
            .lock()
            .map_err(|_| "Chatrooms lock failed".to_string())?;
        Ok(data
            .rooms
            .iter()
            .find(|room| room.topic_id == topic_id)
            .cloned())
    }

    pub fn open_rooms(&self) -> AppResult<Vec<ChatRoom>> {
        let data = self
            .data
            .lock()
            .map_err(|_| "Chatrooms lock failed".to_string())?;
        Ok(data
            .rooms
            .iter()
            .filter(|room| room.open)
            .cloned()
            .collect())
    }

    /// Stand in a room under a worn name. The door decides
    /// ([`admit`]); joining again under a new name re-wears it.
    pub fn join(
        &self,
        topic_id: &str,
        member: &str,
        worn_name: &str,
        now: u64,
    ) -> AppResult<Vec<Presence>> {
        let worn = worn_name.trim().to_string();
        if worn.is_empty() || worn.chars().count() > WORN_MAX_CHARS {
            return Err(format!("A worn name is 1 to {WORN_MAX_CHARS} letters."));
        }
        let room = self
            .room(topic_id)?
            .filter(|room| room.open)
            .ok_or_else(|| "No open room stands beside that board.".to_string())?;
        admit(&room, member, &worn)?;
        let mut presence = self
            .presence
            .lock()
            .map_err(|_| "Chatrooms presence lock failed".to_string())?;
        let standing = presence.entry(topic_id.to_string()).or_default();
        if let Some(held) = standing.iter_mut().find(|held| held.member == member) {
            held.worn_name = worn;
            held.last_seen = now;
        } else {
            standing.push(Presence {
                member: member.to_string(),
                worn_name: worn,
                joined_at: now,
                last_seen: now,
                last_post_at: None,
            });
        }
        Ok(standing.clone())
    }

    pub fn leave(&self, topic_id: &str, member: &str) -> AppResult<Vec<Presence>> {
        let mut presence = self
            .presence
            .lock()
            .map_err(|_| "Chatrooms presence lock failed".to_string())?;
        let standing = presence.entry(topic_id.to_string()).or_default();
        standing.retain(|held| held.member != member);
        Ok(standing.clone())
    }

    pub fn heartbeat(&self, topic_id: &str, member: &str, now: u64) -> AppResult<Vec<Presence>> {
        let mut presence = self
            .presence
            .lock()
            .map_err(|_| "Chatrooms presence lock failed".to_string())?;
        let standing = presence.entry(topic_id.to_string()).or_default();
        let held = standing
            .iter_mut()
            .find(|held| held.member == member)
            .ok_or_else(|| "You are not standing in this room — join it first.".to_string())?;
        held.last_seen = now;
        Ok(standing.clone())
    }

    pub fn presence(&self, topic_id: &str) -> Vec<Presence> {
        self.presence
            .lock()
            .map(|presence| presence.get(topic_id).cloned().unwrap_or_default())
            .unwrap_or_default()
    }

    pub fn is_present(&self, topic_id: &str, member: &str) -> bool {
        self.presence(topic_id)
            .iter()
            .any(|held| held.member == member)
    }

    /// One pass of the presence sweep: anyone whose last
    /// heartbeat is older than the TTL is let out of every room.
    pub fn sweep_presence(&self, now: u64) -> usize {
        let mut presence = match self.presence.lock() {
            Ok(presence) => presence,
            Err(_) => return 0,
        };
        let mut let_go = 0;
        for standing in presence.values_mut() {
            let before = standing.len();
            standing.retain(|held| now.saturating_sub(held.last_seen) <= PRESENCE_TTL_SECONDS);
            let_go += before - standing.len();
        }
        let_go
    }

    /// Speak in a room. The speaker must be standing in it;
    /// slow mode holds a too-fast second line with the room's
    /// own sentence. The line joins the stretch, and the
    /// stretch is cut back to [`KEPT_STRETCH`] in the store
    /// itself — what falls off the end is gone, not hidden.
    pub fn post(
        &self,
        topic_id: &str,
        member: &str,
        body: &str,
        now: u64,
    ) -> AppResult<RoomMessage> {
        let body = body.trim().to_string();
        if body.is_empty() || body.chars().count() > POST_MAX_CHARS {
            return Err(format!("A room line is 1 to {POST_MAX_CHARS} letters."));
        }
        let worn = {
            let mut presence = self
                .presence
                .lock()
                .map_err(|_| "Chatrooms presence lock failed".to_string())?;
            let standing = presence.entry(topic_id.to_string()).or_default();
            let held = standing
                .iter_mut()
                .find(|held| held.member == member)
                .ok_or_else(|| "You are not standing in this room — join it first.".to_string())?;
            held.last_seen = now;
            held.worn_name.clone()
        };
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Chatrooms lock failed".to_string())?;
        let room = data
            .rooms
            .iter_mut()
            .find(|room| room.topic_id == topic_id && room.open)
            .ok_or_else(|| "No open room stands beside that board.".to_string())?;
        if room.slow_seconds > 0 {
            let last = self
                .presence
                .lock()
                .map_err(|_| "Chatrooms presence lock failed".to_string())?
                .get(topic_id)
                .and_then(|standing| standing.iter().find(|held| held.member == member))
                .and_then(|held| held.last_post_at);
            if let Some(last) = last {
                let waited = now.saturating_sub(last);
                if waited < room.slow_seconds {
                    return Err(format!(
                        "Slow mode: this room asks {} seconds between lines — wait {} more.",
                        room.slow_seconds,
                        room.slow_seconds - waited
                    ));
                }
            }
        }
        let message = RoomMessage {
            id: room.next_message_id,
            author: member.to_string(),
            worn_name: worn,
            body,
            at: now,
        };
        room.next_message_id += 1;
        room.messages.push(message.clone());
        if room.messages.len() > KEPT_STRETCH {
            let excess = room.messages.len() - KEPT_STRETCH;
            let fallen: Vec<u64> = room.messages.drain(..excess).map(|held| held.id).collect();
            room.marks.retain(|mark| !fallen.contains(&mark.message_id));
            room.pinned.retain(|id| !fallen.contains(id));
        }
        self.save(&data)?;
        drop(data);
        if let Ok(mut presence) = self.presence.lock() {
            if let Some(held) = presence
                .entry(topic_id.to_string())
                .or_default()
                .iter_mut()
                .find(|held| held.member == member)
            {
                held.last_post_at = Some(now);
            }
        }
        Ok(message)
    }

    /// Place or lift a Ten Mark on a line of room talk (the
    /// lives' toggle semantics): placing a mark already placed
    /// lifts it. Returns whether the mark now stands, and the
    /// line's Rise count — the count the pin-by-marks road reads.
    pub fn toggle_mark(
        &self,
        topic_id: &str,
        member: &str,
        message_id: u64,
        mark: Mark,
    ) -> AppResult<(bool, usize)> {
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Chatrooms lock failed".to_string())?;
        let room = data
            .rooms
            .iter_mut()
            .find(|room| room.topic_id == topic_id && room.open)
            .ok_or_else(|| "No open room stands beside that board.".to_string())?;
        if !room.messages.iter().any(|held| held.id == message_id) {
            return Err("No such line stands in this room's stretch.".to_string());
        }
        let standing = room.marks.iter().position(|held| {
            held.message_id == message_id && held.member == member && held.mark == mark
        });
        let placed = match standing {
            Some(index) => {
                room.marks.remove(index);
                false
            }
            None => {
                room.marks.push(RoomMark {
                    message_id,
                    member: member.to_string(),
                    mark,
                });
                true
            }
        };
        let rise = room
            .marks
            .iter()
            .filter(|held| held.message_id == message_id && held.mark == Mark::Rise)
            .count();
        self.save(&data)?;
        Ok((placed, rise))
    }

    pub fn rise_count(&self, topic_id: &str, message_id: u64) -> AppResult<usize> {
        let data = self
            .data
            .lock()
            .map_err(|_| "Chatrooms lock failed".to_string())?;
        let room = data
            .rooms
            .iter()
            .find(|room| room.topic_id == topic_id)
            .ok_or_else(|| "No room stands beside that board.".to_string())?;
        Ok(room
            .marks
            .iter()
            .filter(|held| held.message_id == message_id && held.mark == Mark::Rise)
            .count())
    }

    /// Note a line as pinned, once. The board post itself is the
    /// Plaza's — this only keeps the room from pinning it twice.
    pub fn note_pinned(&self, topic_id: &str, message_id: u64) -> AppResult<RoomMessage> {
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Chatrooms lock failed".to_string())?;
        let room = data
            .rooms
            .iter_mut()
            .find(|room| room.topic_id == topic_id && room.open)
            .ok_or_else(|| "No open room stands beside that board.".to_string())?;
        let message = room
            .messages
            .iter()
            .find(|held| held.id == message_id)
            .cloned()
            .ok_or_else(|| "No such line stands in this room's stretch.".to_string())?;
        if room.pinned.contains(&message_id) {
            return Err("That line already stands on the board.".to_string());
        }
        room.pinned.push(message_id);
        self.save(&data)?;
        Ok(message)
    }

    /// The reported stretch, captured for the Table: every kept
    /// line from `from_id` to `to_id` (the whole stretch when
    /// neither is named), spoken as one snapshot — each line
    /// under the name its author wore. Returns the stretch's
    /// first author, the snapshot, and the report number the
    /// Table case will stand under ([`ROOM_REPORT_ID_BASE`]).
    pub fn report_stretch(
        &self,
        topic_id: &str,
        from_id: Option<u64>,
        to_id: Option<u64>,
    ) -> AppResult<(String, String, u64)> {
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Chatrooms lock failed".to_string())?;
        let room = data
            .rooms
            .iter()
            .find(|room| room.topic_id == topic_id && room.open)
            .ok_or_else(|| "No open room stands beside that board.".to_string())?;
        let stretch: Vec<&RoomMessage> = room
            .messages
            .iter()
            .filter(|held| {
                from_id.map(|from| held.id >= from).unwrap_or(true)
                    && to_id.map(|to| held.id <= to).unwrap_or(true)
            })
            .collect();
        if stretch.is_empty() {
            return Err("There is no stretch of talk there to report.".to_string());
        }
        let first_author = stretch[0].author.clone();
        let snapshot = stretch
            .iter()
            .map(|held| format!("{}: {}", held.worn_name, held.body))
            .collect::<Vec<_>>()
            .join("\n");
        data.next_report_no += 1;
        let report_no = data.next_report_no;
        self.save(&data)?;
        Ok((first_author, snapshot, report_no))
    }
}

/// One pass of the presence sweep over the running Core.
pub(crate) fn sweep_presence_once(state: &crate::server::AppState, now: u64) {
    state.chatrooms.sweep_presence(now);
}

/// The presence sweep, spawned at boot beside the vanishing
/// sweep: a tokio interval over [`sweep_presence_once`]. It
/// answers to nothing but the store itself.
pub(crate) fn spawn_room_sweep(state: std::sync::Arc<crate::server::AppState>) {
    println!("rooms: the presence sweep wakes every {SWEEP_SECONDS}s");
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(SWEEP_SECONDS));
        loop {
            ticker.tick().await;
            let now = crate::accounts::now_seconds();
            sweep_presence_once(&state, now);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh_store() -> (tempfile::TempDir, ChatRoomStore) {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = ChatRoomStore::load_from_path(dir.path().join(ROOMS_FILE)).expect("store");
        (dir, store)
    }

    fn open(store: &ChatRoomStore, door: RoomDoor, invited: &[&str], trolls: bool, slow: u64) {
        store
            .open_room(
                "topic-1",
                "Time",
                "knight",
                door,
                &invited
                    .iter()
                    .map(|name| name.to_string())
                    .collect::<Vec<_>>(),
                trolls,
                slow,
                100,
            )
            .expect("open");
    }

    #[test]
    fn the_doors_admit_and_refuse_by_their_shape() {
        let (_dir, store) = fresh_store();
        open(&store, RoomDoor::Public, &[], false, 0);
        let room = store.room("topic-1").unwrap().unwrap();
        assert!(admit(&room, "dame", "dame").is_ok());
        assert!(admit(&room, "dame", "troll:bramble").is_err());

        let (_dir, store) = fresh_store();
        open(&store, RoomDoor::Members, &[], true, 0);
        let room = store.room("topic-1").unwrap().unwrap();
        assert!(admit(&room, "dame", "dame").is_ok());
        // A costume may be allowed in the room, but it never
        // stands as a member behind a members-only door.
        assert!(admit(&room, "dame", "troll:bramble").is_err());

        let (_dir, store) = fresh_store();
        open(&store, RoomDoor::Invited, &["dame"], false, 0);
        let room = store.room("topic-1").unwrap().unwrap();
        assert!(admit(&room, "dame", "dame").is_ok());
        assert!(admit(&room, "knight", "knight").is_ok());
        assert!(admit(&room, "linz", "linz").is_err());
        // An invited-only room with no list cannot open.
        let (_dir, store) = fresh_store();
        assert!(
            store
                .open_room(
                    "topic-1",
                    "Time",
                    "knight",
                    RoomDoor::Invited,
                    &[],
                    false,
                    0,
                    100
                )
                .is_err()
        );
    }

    #[test]
    fn the_stretch_is_bounded_and_the_fallen_are_gone() {
        let (_dir, store) = fresh_store();
        open(&store, RoomDoor::Public, &[], false, 0);
        store.join("topic-1", "knight", "knight", 100).unwrap();
        for index in 0..(KEPT_STRETCH + 5) {
            store
                .post(
                    "topic-1",
                    "knight",
                    &format!("line {index}"),
                    100 + index as u64,
                )
                .unwrap();
        }
        let room = store.room("topic-1").unwrap().unwrap();
        assert_eq!(room.messages.len(), KEPT_STRETCH);
        assert_eq!(room.messages[0].body, "line 5");
        assert!(!room.messages.iter().any(|held| held.body == "line 0"));
        // The store itself, reopened, holds the same truth.
        let reopened = ChatRoomStore::load_from_path(_dir.path().join(ROOMS_FILE)).unwrap();
        assert_eq!(
            reopened.room("topic-1").unwrap().unwrap().messages.len(),
            KEPT_STRETCH
        );
    }

    #[test]
    fn slow_mode_holds_a_too_fast_second_line() {
        let (_dir, store) = fresh_store();
        open(&store, RoomDoor::Public, &[], false, 30);
        store.join("topic-1", "knight", "knight", 100).unwrap();
        store.post("topic-1", "knight", "first", 100).unwrap();
        let refused = store.post("topic-1", "knight", "second", 110).unwrap_err();
        assert!(refused.contains("Slow mode"), "{refused}");
        store.post("topic-1", "knight", "second", 131).unwrap();
    }

    #[test]
    fn presence_stands_on_a_heartbeat_and_fades_in_silence() {
        let (_dir, store) = fresh_store();
        open(&store, RoomDoor::Public, &[], false, 0);
        store.join("topic-1", "knight", "Sir Knight", 100).unwrap();
        assert_eq!(store.presence("topic-1")[0].worn_name, "Sir Knight");
        assert_eq!(store.sweep_presence(100 + PRESENCE_TTL_SECONDS), 0);
        store.heartbeat("topic-1", "knight", 150).unwrap();
        assert_eq!(store.sweep_presence(150 + PRESENCE_TTL_SECONDS), 0);
        assert_eq!(store.sweep_presence(151 + PRESENCE_TTL_SECONDS), 1);
        assert!(store.presence("topic-1").is_empty());
        store.join("topic-1", "knight", "knight", 300).unwrap();
        store.leave("topic-1", "knight").unwrap();
        assert!(store.presence("topic-1").is_empty());
    }

    #[test]
    fn marks_toggle_and_rise_counts_the_pinners() {
        let (_dir, store) = fresh_store();
        open(&store, RoomDoor::Public, &[], false, 0);
        store.join("topic-1", "knight", "knight", 100).unwrap();
        let line = store.post("topic-1", "knight", "the answer", 100).unwrap();
        for member in ["dame", "linz", "maxwell"] {
            let (placed, rise) = store
                .toggle_mark("topic-1", member, line.id, Mark::Rise)
                .unwrap();
            assert!(placed);
            let _ = rise;
        }
        assert_eq!(
            store.rise_count("topic-1", line.id).unwrap(),
            PIN_RISE_THRESHOLD
        );
        let (placed, rise) = store
            .toggle_mark("topic-1", "dame", line.id, Mark::Rise)
            .unwrap();
        assert!(!placed);
        assert_eq!(rise, PIN_RISE_THRESHOLD - 1);
    }

    #[test]
    fn a_report_captures_the_stretch_and_numbers_its_case() {
        let (_dir, store) = fresh_store();
        open(&store, RoomDoor::Public, &[], false, 0);
        store.join("topic-1", "knight", "knight", 100).unwrap();
        store.post("topic-1", "knight", "first words", 100).unwrap();
        store
            .post("topic-1", "knight", "second words", 101)
            .unwrap();
        let (author, snapshot, report_no) = store.report_stretch("topic-1", None, None).unwrap();
        assert_eq!(author, "knight");
        assert!(snapshot.contains("first words") && snapshot.contains("second words"));
        assert_eq!(ROOM_REPORT_ID_BASE + report_no, (1 << 61) + 1);
        // Closing the room lets the talk go — the report stands.
        store.close_room("topic-1").unwrap();
        assert!(store.room("topic-1").unwrap().unwrap().messages.is_empty());
    }
}
